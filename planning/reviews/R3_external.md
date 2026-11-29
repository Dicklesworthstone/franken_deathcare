# FrankenDeathcare: comprehensive design review and proposed revisions

**Review date:** November 28, 2026 (America/New_York)

**Source:** `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md`, 13,538 lines, approximately 165,621 words. Source SHA-256: `d11f02018b44d77f711b87de1266d4b4eb1c8d0332d987ac117f676a2d9efc2a`.

## Executive assessment

The project should retain its full ambition. Its most promising destination is a complete enterprise decision and operations system: it represents physical care, family promises, rights, capital and long-lived obligations; learns where the evidence is insufficient; obtains better evidence; proposes useful interventions; and evaluates those interventions without confusing simulation success, human authority or accounting presentation with real economic value.

The plan already contains much of the architecture needed for that destination. The main revisions concern several incorrect factual claims, a small number of exact mathematical and format contradictions, and contracts whose strength currently exceeds the detail needed to implement or verify them. There is also an unnecessary ceiling in the opening economic thesis. Small coordination probes are useful evidence about those probes, not a bound on the entire enterprise opportunity.

This review contains **82 numbered revision proposals** across strategy/demand/delivery (R01–R11), domain/law/operations (D01–D29), mathematics/gym/agency (M01–M25), and substrate/data/integration (S01–S17), followed by an expanded capability roadmap and proposed replacement clauses. These are not 82 demonstrated implementation bugs: the source is a plan. Each proposal identifies whether it is a factual correction, internal contradiction, missing implementation contract, qualification or new capability. Several proposals address different consequences of the same architectural boundary and are cross-referenced accordingly.

### What is already right and should remain

- Separate sealed world truth from operator records and beliefs; preserve discrepancies rather than manufacturing clean history.
- Distinguish human authorization, physical performance and observation, with actual authority enforced by the runtime.
- Use exact contractual money, dated cash flows, restricted assets and outstanding obligations; retain terminal marks that prevent horizon gaming.
- Keep a lawful status-quo baseline, prospective registration, independent sealing, paired simulation and explicit limits on what simulation results establish.
- Keep deterministic domain kernels free of runtime context, exercise the actual runtime, and isolate incompatible sibling closures through admitted interfaces.
- Preserve explicit source editions, uncertainty, provenance, private-data compartments, refusal states, durable outboxes and unknown-effect reconciliation.
- Retain the entire national, enterprise, preneed, cemetery, trust, physics and agent scope. Early integration work should accelerate that scope, not replace it.

### Highest-priority revision clusters

| Revision cluster | Why it matters | Principal proposals |
|---|---|---|
| Inference before error guarantees | Correct spending algebra cannot rescue an invalid individual confidence interval | M01–M03, M09–M13 |
| Physical identity and authority subjects | One person can have several remains units; not every reserved act concerns a CaseId | D09–D10, M21 |
| Care-fund law and valuation | Texas total-return exceptions and the distinction between funding capital and liability PV change feasible strategies | D01, M05–M07 |
| Accounting corrections | Superseding a local summary must correspond to an actual economic adjustment in FA | S10, D24 |
| Complete artifact identity | Surface coordinates and units are part of the function being certified | S02, M23 |
| Composite rights and identifiers | Organizational identity, physical site identity, confidentiality and license obligations require distinct semantics | S04–S07 |
| Factual source corrections | Historical preneed lapse data exist; GPR's study duration is not an expiry; some Texas fund data are public on request | D02–D04 |
| Domain completeness | Surplus recipients, insurance instruments, preservation facts and device hazards need explicit operational treatment | D05–D08, D13–D21 |
| Cross-record consistency and recovery | Existing atomicity and crash-safety requirements need a concrete composition and off-host recovery contract | M18–M20, S11–S12 |
| Decision-valid approximations | Rank agreement and average calibration do not establish safety or low regret at the selected decision | M09, M16, S08–S09 |
| Economic ambition | Discover large mechanisms and evaluate strategic agents instead of hard-coding a value ceiling | R01, R03, M15, M17, M25 |
| Delivery and reproducibility | Keep the verified DAG, add phase-admission semantics and early complete integration traces | R07–R11, S01, S17 |

### How to interpret priority and confidence

**P0** means resolve before freezing an affected durable format or relying on the affected certificate. **P1** means resolve before the relevant credible economic claim, integration admission or operational workflow. **P2** means a worthwhile extension or delivery refinement. These priorities concern dependencies, not permission to hide known errors until a later milestone. A one-line factual correction can be made immediately even when its architectural consequence belongs to P1.

**High confidence** in a specification gap means the plan does not yet establish a necessary contract; it does not mean a future implementation must fail. A numerical counterexample demonstrates the scope of an inference or an implementation the present wording fails to exclude. New feature value remains a hypothesis until measured.

## Review coverage and verification

All sections and appendices were read across four complementary passes. The strategy/demand/delivery pass covered §§0–6, 13–14, 34–41 and Appendices A–C/G; the domain pass covered §§15–25 and Appendix J; the mathematics/agency pass covered §§7–12, 26–28 and Appendices D/H; the integration pass covered §§29–33 and Appendices E/F/I/K. Important interfaces were reread across passes, and the strongest criticisms received an adversarial reread against the plan's existing caveats.

Primary legal, regulatory, statistical and data documentation was checked for consequential claims. GitHub source inspection covered asupersync, FrankenSQLite, FrankenSim, franken_accounting, franken_mining and doodlestein_self_releaser. Exact observed source revisions and inspected paths appear in the integration section. Source inspection is not a successful build, test run or runtime certification. Internal Brenner/MOR scripts and dossier files cited by the plan were not supplied; their quoted experimental results were analyzed as reported, not represented as independently rerun.

The bead graph was independently parsed: **217 nodes, 548 edges, no cycles, longest path 40 nodes**. Small mathematical counterexamples were independently recalculated. Current source and published releases were kept distinct. Two short sibling refs did not resolve through the accessible remote; this is a reproducibility limitation, not evidence that the revisions never existed.

### Findings deliberately narrowed after checking existing safeguards

The plan already separates physical and legal space state and supports partial occupancy; D11 repairs the mixed-axis conservation equation. It already has breach recovery mechanisms; D15 asks for recovery reachability tests. It already has reservation fencing and all-or-none bundles; M18 specifies their cross-cell composition. It already has privacy labels, a vault and erasure work; M19 qualifies the claim that all remaining metadata is nonpersonal. Appendix J already acknowledges non-case act subjects; M21 aligns the normative schemas. Outer CAS hashes may protect full surface bytes; S02 repairs the narrower surface identity. Existing reviewed Adjusting entries could implement corrections; S10 specifies the required economic algebra and recovery identity.

The introductory 128-claim count is also reconcilable: Appendix C explains three non-material and two duplicate records beyond the 123 listed substantive classifications. It is not evidence of five missing audits.

## Revision index

The index below links each proposal to its detailed diagnosis, revision, rationale and acceptance criteria. Source labels DS01–DS18 in the domain section identify primary sources, not integration revision IDs.


### Strategy, demand, verification and delivery

| ID | Proposal |
|---|---|
| [R01](#r01) | Reopen the economic thesis; do not turn local probes into a ceiling |
| [R02](#r02) | Calibrate the world generator to the right entities and denominators |
| [R03](#r03) | Measure forecast value through decisions, not its share of unconditional variance |
| [R04](#r04) | Version the complete CDC adapter, including reliability, revisions and suppression semantics |
| [R05](#r05) | Make reconciliation preserve valid count distributions |
| [R06](#r06) | Make ignorance actionable while preserving factual unknowns |
| [R07](#r07) | Restrict deterministic and probabilistic verification claims to what was actually established |
| [R08](#r08) | Make diagnostic gates and alternative capability outcomes executable |
| [R09](#r09) | Preserve the verified dependency graph and make phase admission and calendar feasibility explicit |
| [R10](#r10) | Add an early complete integration path alongside the full program |
| [R11](#r11) | Make the evidence package and normative contracts independently reproducible |

### Domain, law and operations

| ID | Proposal |
|---|---|
| [D01](#d01) | Replace the unconditional Texas care-principal invariant with a regime-specific distribution rule |
| [D02](#d02) | Correct the claim that no SOA preneed lapse study exists |
| [D03](#d03) | Correct the “GPR is useful for about 30 months” interpretation |
| [D04](#d04) | Add public-on-request evidence; Texas care-fund balances are not categorically unobservable |
| [D05](#d05) | Model Ontario retention as a dated cash transition, not cash available at sale |
| [D06](#d06) | Restrict guaranteed/non-guaranteed product variants by jurisdiction and vintage |
| [D07](#d07) | Give maturity surplus an explicit statutory recipient and route |
| [D08](#d08) | Update the FTC penalty datum and maintain a truly dated statutory constants registry |
| [D09](#d09) | Separate decedent identity from physical remains units and from cases |
| [D10](#d10) | Preserve opaque beneficiary and purchaser identity links; demographics are not identity |
| [D11](#d11) | Define a disjoint inventory projection over the existing physical and legal state axes |
| [D12](#d12) | Define `Availability::Verified` as a scoped evidence decision, not a boolean upgrade |
| [D13](#d13) | Add material and device hazard clearance to disposition eligibility |
| [D14](#d14) | Model worker exposure in concentration-time space, not as prep-room hours |
| [D15](#d15) | Prove remediation reachability and incident ingestion across existing interlocks |
| [D16](#d16) | Model legal applicability by act, place, subject and transition date |
| [D17](#d17) | Expand authority resolution beyond “a licensed human resolves” |
| [D18](#d18) | Separate current public prices, contract prices and settlement amounts |
| [D19](#d19) | Define a published assistance and third-party payment mechanism compatible with the pricing policy |
| [D20](#d20) | Fix trust scope and explicitly distinguish insurance policy from funeral contract |
| [D21](#d21) | Make observation-compatible state axes for preservation, location and process |
| [D22](#d22) | Replace “1–5 calls per day implies no queue” with the actual service-availability model |
| [D23](#d23) | Add priority-aware coordinated replanning and bounded reservation lifetimes |
| [D24](#d24) | Make cash quality and obligation decomposition orthogonal, with unique economic coverage |
| [D25](#d25) | Build a family-service specification and reliability model |
| [D26](#d26) | Turn perpetual care into a spatial estate-stewardship model |
| [D27](#d27) | Add insurer, trustee, bank, seller and compensation-fund failure states |
| [D28](#d28) | Add cross-border transport, donation, unclaimed-remains and disaster journeys as first-class scenario families |
| [D29](#d29) | Add an end-to-end lawful benefits and settlement workbench |

### Mathematics, gym, agency and API

| ID | Proposal |
|---|---|
| [M01](#m01) | Specify the finite-sample test behind the alpha guarantee |
| [M02](#m02) | Price the actual joint hypothesis family, not the five-leg example |
| [M03](#m03) | Repair the custody NI sign, alpha and equality rules |
| [M04](#m04) | Give the hazard integral a dimensional and causal definition |
| [M05](#m05) | Separate funding capital from the economic PV of care obligations |
| [M06](#m06) | Keep adverse perpetual-care worlds computable as distress analyses |
| [M07](#m07) | Add an economic after-tax objective while retaining the pre-tax invariant assay |
| [M08](#m08) | Remove the contradictory clipped log score |
| [M09](#m09) | Strengthen calibration beyond a random post-shift slot |
| [M10](#m10) | Make the e-process null and reset discipline executable |
| [M11](#m11) | Do not confuse pre-study power with validity of live sequential evidence |
| [M12](#m12) | Common suppressed slots remove differential missingness, not selection bias |
| [M13](#m13) | Make real recommendation trials respect interference and carryover |
| [M14](#m14) | Couple primitive randomness, not policy-dependent outcomes |
| [M15](#m15) | Report the factorial interaction in the reserved-content value diagnostic |
| [M16](#m16) | Replace rank-only surrogate admission with decision regret and critical-tail tests |
| [M17](#m17) | Add bounded strategic live-agent confirmation |
| [M18](#m18) | Supply the protocol that makes cross-cell atomicity true |
| [M19](#m19) | Treat persistent pseudonymous event metadata as potentially personal information |
| [M20](#m20) | Bound timing disclosure rather than claiming coarse status reveals nothing |
| [M21](#m21) | Repair the HumanAct subject algebra before schema freeze |
| [M22](#m22) | Reconcile envelope cardinality, exit schema and byte limits |
| [M23](#m23) | Complete the numerical canonicalization contract before hand-written formats freeze |
| [M24](#m24) | Add a real causal-evidence contract instead of forcing every intervention effect into Sim |
| [M25](#m25) | Turn observational equivalence into an active model-discrimination engine |

### Substrate, data, physics and accounting integration

| ID | Proposal |
|---|---|
| [S01](#s01) | Archive reproducible source and dependency closures |
| [S02](#s02) | Hash the full semantics of a physics surface |
| [S03](#s03) | Give one kernel context one authoritative definition |
| [S04](#s04) | Separate physical sites from organizations in entity resolution |
| [S05](#s05) | Encode rights as a product, not one mutually exclusive lane |
| [S06](#s06) | Opaque IDs do not prove ODbL independence |
| [S07](#s07) | Correct Overture's theme-level license classification |
| [S08](#s08) | Define the statistical job of conformal calibration precisely |
| [S09](#s09) | Establish when a lumped thermal model may predict core temperature |
| [S10](#s10) | Make correction generations correspond to real accounting corrections |
| [S11](#s11) | Add disaster recovery beyond torn-write recovery |
| [S12](#s12) | Classify airlock operations by effect semantics |
| [S13](#s13) | Specify the storage boundary and measure the full working set |
| [S14](#s14) | Qualify the public routing lane for its actual decision use |
| [S15](#s15) | Treat the transitive runtime/storage implementation as an explicit trust base |
| [S16](#s16) | Make refusal recovery a typed protocol |
| [S17](#s17) | Give dsr an explicit role rather than assuming it is CI |

# Part I — Strategy, demand, verification and delivery

<a id="r01"></a>

## R01 — Reopen the economic thesis; do not turn local probes into a ceiling

**Priority/type:** P1 strategic inference correction. **Confidence:** high that the upper-bound inference is unsupported; the magnitude of additional value is unmeasured. **Location:** §§1.3, 2, 14, 16, 23, 36; Appendix C.

The operations probes and Fermi decomposition are useful starting hypotheses. They do not establish that massive gains are possible only through consolidating independent homes, or that the project should organize itself around a fixed roughly 8%-of-EBITDA central opportunity. Several small models sharing a narrow action space remain narrow evidence, even if their code and authors are independent. A range of assumptions is also not automatically a statistical confidence interval.

The plan already gives enterprise decisions and human ratification a substantial role. Preserve that. Human authority over an act does not erase the economic value of discovering, analyzing and preparing the decision. A useful agent may change which acquisition is made, which development phase proceeds, how an endowment is funded, or whether a service promise can be kept, while a human remains the sole actor authorized to approve it. Attribution requires the factorial analysis in M15, not a categorical exclusion.

**Revision:** replace the numerical ceiling with an opportunity register. For each lever record the baseline, controllable mechanism, information available to the proposed policy, evidence strength, incremental implementation/review/compute/change cost, adoption constraint, overlap with other levers, downside, and an experiment that could establish net value. Treat coordination, labor redesign, administrative work, working capital, capital options, evidence acquisition, service reliability, perpetual stewardship and compound-risk resilience as distinct hypotheses. Combine them through a whole-enterprise experiment before adding dollars. Retain gross and net views, and show what is a scenario range rather than an inferred population interval.

**Suggested replacement clause:** “The existing probes establish outcomes for their stated models and action spaces. They do not identify an upper bound on agent-enabled enterprise value. Economic claims will expand only with declared mechanisms and evidence, including decision preparation under human authority. The program will actively search for large, lawful improvements in operations, capital, obligations, information and service reliability.”

**Acceptance:** an opportunity can enter the research program without first fitting the old percentage ceiling; no aggregate business-case dollar is reported without an overlap and implementation-cost bridge. A negative coordination result redirects investigation toward other mechanisms while preserving the machinery and the larger project.

<a id="r02"></a>

## R02 — Calibrate the world generator to the right entities and denominators

**Priority/type:** P1 model-support correction. **Confidence:** high. **Location:** §§13–14, GATE-SPAWN-01, §35.

The mean 150–300 calls per home and tail-shape checks should not silently define the whole admissible deathcare world. CBP employee-size classes measure employment at establishments; Texas crematory throughput measures another service stage. Neither directly identifies funeral-home case-volume dispersion. Census also classifies combination establishments by their primary activity, so funeral and cemetery establishment totals do not automatically partition the actual provider network. One death can legitimately produce a funeral-home case, a trade cremation and a cemetery service; those are linked activities, not three deaths.

**Revision:** define a measurement model from deaths to service episodes, establishments, brands, legal entities and equipment. Each external benchmark states its denominator, coverage, date and selection mechanism. Calibrate a joint distribution over volume, service mix, footprint, ownership, throughput, staffing and outsourcing, with uncertainty where these relationships are unknown. Use ordinary-world posterior-predictive checks separately from deliberately extreme, high-volume, rural, specialized, public and disaster worlds. High-volume firms should not be rejected merely for being outside a national-average band.

**Why right:** a simulator can reproduce each marginal total while having the wrong assignment of work to capacity and therefore the wrong queue, consolidation and investment effects. The causal links and joint tails are the decision-relevant part.

**Acceptance:** one multi-site operator remains several sites; a combined establishment is not automatically counted twice; an outsourced cremation creates two linked service episodes but one decedent; high-volume and low-volume supported cases survive; deliberately stressed worlds are labeled rather than deleted.

**Primary source:** [Census CBP glossary](https://www.census.gov/programs-surveys/cbp/about/glossary.html). Its definitions support the denominator objection; the proposed calibration model is a design recommendation.

<a id="r03"></a>

## R03 — Measure forecast value through decisions, not its share of unconditional variance

**Priority/type:** P1 unsupported economic conclusion. **Confidence:** high. **Location:** §§14.1, 14.2, 32.5; ADJ-8.

The weekly variance arithmetic is a useful sanity check. The conclusion that demand skill therefore cannot be a wedge value claim is stronger than that calculation permits. A forecast that barely changes total mean-squared error can still identify which night crosses a cooler or staffing threshold. Conversely, a statistically much better forecast can have zero decision value if the action never changes. Nonlinear congestion, fixed costs, tail constraints and available recourse break a direct conversion from variance reduction to value.

**Revision:** retain seasonal-naive and other demand baselines, then add a decision-value assay. Under the same scenario draws, action set, resource budget and controller class, replace only the forecast information. Measure action changes, cost, feasibility, service delay, exposure and tail outcomes. Separate perfect-information value, value of the proposed forecast, value of improving the decision policy, and the cost of obtaining/operating the forecast. Use held-out simulation support and eventually the real intervention framework in M13/M24. Preserve the existing prohibition on claiming real-world dollars from a simulator result alone.

**Acceptance:** include a capacity-threshold example where a small aggregate error change matters and an example where better forecasts change no decisions. A “no value” conclusion is scoped to the tested policy, action set, forecast and support. Calibration or skill alone never earns a dollar claim, but neither is the possibility prohibited in advance.

<a id="r04"></a>

## R04 — Version the complete CDC adapter, including reliability, revisions and suppression semantics

**Priority/type:** P1 factual and internal-consistency correction. **Confidence:** high. **Location:** ADR-DEMAND-04/05, §§9, 14.3, 32.6–32.7, Appendices D.13, H and I.

The cited current CDC WONDER help states a relative 95% confidence-interval-width criterion for unreliable rates and identifies the older fewer-than-20-deaths rule as preceding the February 2026 release of 2024 final data. It also explicitly says provisional counts may increase or decrease on revision. Therefore the current reliability attribution and a purely monotone reporting-development model need revision. A conservative local fewer-than-20 rule can remain as a named program policy.

There is an additional internal conflict: ADR-DEMAND-05 mentions state-minus-county backfill of suppressed cells as a Derived Claim, while §9 kills reconstruction and G-SUPP refuses narrowing; §32 also bars back-solved releases. A Derived label does not resolve this. If “backfill” means an unsuppressed coarser aggregate, say so and retain that coarser support; if it means recovering a protected cell, remove it.

**Revision:** implement a source-edition adapter with distinct fields for released count, suppressed interval, unreliable rate, population vintage, reporting delay, recoding/revision, and invalid/withdrawn observations. Preserve the plan's conservative interval representation where intended, but do not call it the source's exact original count support. Separate delayed-report additions from signed corrections or support a revision-aware nowcast directly. Freeze each snapshot and retain its earlier published interpretation. Make suppression protection a property of derivation and release, including combinations across vintages, not just a rendering choice.

**Acceptance:** a count goes 12→11 without a negative-incidence hack; a reliability rule changes at its source version; a released zero is distinct from a suppressed cell; infant and all-age rules remain distinct where the source differs; two apparently harmless complements cannot recover a protected cell; a coarser published total remains usable at its own support.

**Primary sources:** [CDC provisional mortality help](https://wonder.cdc.gov/wonder/help/mcd-provisional.html) and [CDC data-use restrictions](https://wonder.cdc.gov/datause.html). This review does not attempt reconstruction of any real protected count.

<a id="r05"></a>

## R05 — Make reconciliation preserve valid count distributions

**Priority/type:** P1 mathematical specification gap. **Confidence:** very high. **Location:** ADR-DEMAND-03, Appendix D.14.

MinT's linear coherence does not generally preserve nonnegativity. In a hierarchy with total = child 1 + child 2, take nonnegative base forecasts `(1, 10, 0)`. Equal-weight least-squares reconciliation, the identity-covariance special case, returns `(4, 7, −3)`. It is coherent and unusable as a mortality count mean. Clipping the last entry to zero breaks coherence; independently rounding or clipping simulated children and totals creates another inconsistency.

**Revision:** distinguish point forecast reconciliation from a coherent joint predictive distribution. Options include constrained nonnegative reconciliation, modeling positive latent intensities and drawing coherent counts from them, or an explicitly supported sample-based reconciliation. Specify which hierarchy, population exposure, aggregation and dependence laws each sample obeys. If a fitted coherent-intensity model already removes the need for a second MinT step, state that architecture instead of applying both by name. Evaluate proper predictive scores and count-domain validity in addition to marginal mean accuracy.

**Acceptance:** the `(1,10,0)` case never emits a negative count/intensity; every sampled parent exactly equals the relevant sampled children; uncertainty intervals arise from the coherent draws; rounding is performed through the declared count mechanism. Population/exposure vintage mismatches refuse the operation.

**Primary source:** [Wickramasuriya, Turlach and Hyndman, Optimal non-negative forecast reconciliation](https://robjhyndman.com/publications/nnmint/). The small example above is independently derived.

<a id="r06"></a>

## R06 — Make ignorance actionable while preserving factual unknowns

**Priority/type:** P1/P2 capability expansion. **Confidence:** high as architecture, empirical value to be measured. **Location:** §§13, 14, 23, 32; INV-DATA-8.

The honest ignorance map is one of the plan's best decisions. Its strongest form is a map that explains which decision is blocked, what range of answers remains possible, and what observation could change the action. “Unknown in this public artifact” must not become “impossible to learn,” and a ban on factual imputation must not suppress clearly labeled scenario analysis. The plan already has archetype intervals and EVOI; connect them explicitly to acquisition and decision sensitivity.

**Revision:** keep three separate layers: observed/source claims; model assumptions and hypothetical scenarios; and acquisition opportunities. Access states include bulk online, individual public document, public on request, operator-controlled, licensed, not collected and unknown availability. Each acquisition action carries expected cost, lead time, observation quality, rights, purpose and the decision it may change. D04 supplies a concrete Texas public-on-request example; D02 supplies an overlooked historical insurance source.

A decision view should offer an uncertainty range for “capacity under declared assumptions” without overwriting the factual capacity field. It should also identify the least expensive evidence capable of changing a near-tied decision. A new record can increase, decrease or leave decision certainty unchanged; more bytes are not automatically more evidence.

**Acceptance:** an unknown retort capacity stays Unknown in the atlas, a hypothetical scenario can vary it, and a newly acquired authenticated operating log can update the factual record through provenance and review. A forbidden source remains forbidden; the system may explain the gap without silently acquiring it.

<a id="r07"></a>

## R07 — Restrict deterministic and probabilistic verification claims to what was actually established

**Priority/type:** P1 assurance-language correction. **Confidence:** high. **Location:** §34.3 and the gate register.

The statement that a deterministic gate has P(pass | planted defect)=0 is defensible for a specific enumerated mutation whose failing assertion is mechanically established. It is not a universal property of finite fuzzing or of every future defective implementation. Similarly, a binomial upper bound over a sampled planted-defect distribution is about that distribution and test procedure, not every possible adversarial defect. Curated examples are valuable, but do not become an independent random sample by being numerous.

**Revision:** split verification evidence into exact finite-fixture assertions, mutation-corpus sensitivity, property testing under a declared generator, exhaustive/model-checked bounded state spaces, and genuinely proved invariants with assumptions. For probabilistic claims, record the sampling unit, generator, dependence, measured event, denominator and confidence procedure. For adversarial attacks, state the attack budget and class covered. Use the strongest valid claim in each category without implying one category subsumes the others.

**Acceptance:** every gate's output names the claim it licenses. A new mutation class changes the coverage record instead of inheriting a universal zero-miss assertion. A curated suite can certify all its known cases were caught without attaching an unsupported population probability. Arithmetic correctness and test sensitivity remain separately reported.

<a id="r08"></a>

## R08 — Make diagnostic gates and alternative capability outcomes executable

**Priority/type:** P1 internal lifecycle conflict. **Confidence:** high. **Location:** GATE-GYM-INTERACT-01, §39 M2 exit, §41 BD-175; ADR-PROG-09.

The plan correctly says milestones exit on machinery and an honest negative skill result must not hold them open. Yet GATE-GYM-INTERACT is called diagnostic while its interaction threshold also appears as a required passing condition and a bead completion criterion. The stated fallback to whole-company receipts is sensible, but it needs to be a machine-readable alternative outcome. A world with strong genuine interactions should disable a misleading decomposition, not make the entire implementation unfinished.

**Revision:** define a gate outcome algebra such as `Passed`, `PassedWithCapabilityDisabled`, `BlockedOnPrerequisite`, `FailedMachinery` and `DiagnosticRecorded`, with explicit downstream admission effects. Encode the interaction test as either validated compositional claims or mandatory whole-company full-rung evaluation. Use the same pattern for absent law coverage, unavailable siblings, insufficient statistical power and unmarkable tails, while preserving the genuinely blocking safety/authority rules. A capability disabled by evidence is a visible result with a recovery route.

**Acceptance:** a correct high-interaction simulator can complete the machinery milestone and produce a valid whole-company receipt; it cannot emit a decomposed certificate. A failed machinery test remains blocking. The bead, gate registry and milestone evaluator agree on these outcomes.

<a id="r09"></a>

## R09 — Preserve the verified dependency graph and make phase admission and calendar feasibility explicit

**Priority/type:** P2 delivery-contract refinement. **Confidence:** high for the graph results and conditional readiness gap. **Location:** §§40–41.

I independently parsed the table: **217 beads, 548 dependency edges, an acyclic graph, and a longest path of 40 beads are correct.** These are worth preserving. The 40-node path is a graph fact, not a six-month calendar calculation. Durations, worker concurrency, scarce verifier availability, shared build capacity and integration rework determine the schedule.

Five M2 beads—BD-156, BD-169, BD-176, BD-177 and BD-185—do not have M1 exit BD-136 as an ancestor. That need not be wrong: implementing independent M2 work early may be desirable. It does mean a scheduler that uses only “all listed dependencies done” cannot also infer that milestone admission has occurred. The distinction should be explicit rather than silently fixed by adding unnecessary serial edges.

**Revision:** distinguish implementation readiness from capability/release admission. Allow parallel development when dependencies permit it; require the appropriate milestone state when admitting a surface or action. Add duration ranges, reviewer needs, native worker constraints and anticipated integration tasks to the schedule model. Report resource-constrained critical-path ranges and which assumptions drive them. Track external evidence availability and independent law verification as resources, not invisible zero-duration steps.

**Acceptance:** the five beads can be intentionally developed early while their guarded capabilities remain unavailable; the planner cannot accidentally promote an M2 API from dependency completion alone. A verifier absence or constrained build worker changes the forecast completion range. The existing DAG counts remain independently reproducible.

<a id="r10"></a>

## R10 — Add an early complete integration path alongside the full program

**Priority/type:** P1 delivery improvement with preserved scope. **Confidence:** high as a risk-reduction strategy; exact effort is a target. **Location:** §§39–41.

The M0 specification is large, with many gates and foundational crates before the first full M1 confirmation. That makes format and boundary errors expensive to discover. The solution is an early complete synthetic path through the intended architecture while the broader work proceeds in parallel. It must not become an excuse to remove enterprise, cemetery, preneed, trust or national-twin ambitions.

**Revision:** target a small synthetic integration trace early in M0: first call, resource reservation, actual runtime work, modeled human authorization/performance, custody movement, service completion, cash and obligation event, immutable replay and a receipt. Add one amended contract, one split-remains example and one uncertain-effect recovery as the corresponding formats mature. Use explicit synthetic law and no real-world authority. Keep all final machinery gates; the trace supplies early feedback, not a substitute for them.

Maintain three progress records: machinery works; the tested policy improves a declared decision; an operator can actually use the workflow. Each needs its own evidence. A perfect grammar with no useful decision and a useful simulation with an unusable human review flow are different gaps.

**Acceptance:** a new field, source-label or runtime-boundary change is exercised in a real end-to-end trace before numerous downstream formats freeze. The full work-package atlas remains intact. Early traces are labeled demonstrations until their requisite gates are met.

<a id="r11"></a>

## R11 — Make the evidence package and normative contracts independently reproducible

**Priority/type:** P1 reproducibility and document-maintenance improvement. **Confidence:** high. **Location:** §0, Part VI, Appendices C/H/I/K, sibling pin references.

The attached plan cites a substantial internal dossier, probe scripts and prior adjudications. Those cited files were not attached, and the accessible GitHub connection did not expose a FrankenDeathcare repository containing them. This review can check the plan's internal reasoning, current primary sources and accessible sibling code; it cannot claim to have rerun those internal probes. S01 also records two short sibling refs that did not resolve remotely.

**Revision:** deliver a versioned evidence bundle alongside the plan: source snapshots or permitted retrieval manifests, exact script bytes, inputs, outputs, full source revisions, command/environment record and a claim-to-evidence map. Mark whether each claim was source-inspected, arithmetically reproduced, executed on an admitted closure, fault-tested or operationally observed. Separate claim status from the number or variety of reviewers who previously agreed.

Use executable schemas and registries as the normative home for field names, units, enum variants, refusal outcomes and algorithm versions; generate their prose tables and examples. Keep rationale and decisions in the narrative. This directly addresses KernelCtl drift, HumanAct subject drift, log-score drift and envelope drift without turning the entire plan into boilerplate.

**Acceptance:** a clean independent reader can retrieve the exact evidence needed for each strong claim and reproduce selected probes without private working directories. A schema change regenerates every affected example. The introductory claim count should state the three non-material and two duplicate records explicitly: Appendix C already explains the apparent 128-versus-123 discrepancy, so it is a clarity issue, not five missing audits.

# Part II — Domain, law, operations and obligations

## Overall assessment

The strongest existing decisions should survive: bilateral custody; separation of authorization, performance and observation; per-item statutory arithmetic; rights-sales rather than interment volume for cemetery sell-out; restricted assets separate from enterprise cash; statutory cancellation as a right; funding and obligation legs kept distinct; source-edition evidence; incremental consolidated costs; scope-limited human acts; and family vulnerability excluded from pricing. A review that simply demands these would repeat the plan.

The most consequential shortcomings are more specific. Several categorical factual claims are false; a few fundamental entity types cannot represent ordinary deathcare situations; some hard requirements need explicit reconciliation with incident ingestion and remediation paths; and parts of the economic model remain too coarse to support the larger enterprise ambition. Correcting these expands the achievable product.

## A. Corrections supported by primary sources

<a id="d01"></a>

### D01 — Replace the unconditional Texas care-principal invariant with a regime-specific distribution rule

**Classification / priority / confidence:** verified legal correction; P0; high.

**Plan anchors:** §20.1 lines 3601–3605; ADR-TRUST-04/05/06; INV-TRUST-2 and INV-TRUST-6 (§20.5); refusal 142; KAT-DC-13; §24.4 `PrincipalRule` and Appendix D.2.

The plan combines a Texas total-return draw with an unconditional prohibition on invading principal. Texas HSC §712.021(b) begins with an exception for other provisions of the chapter. Sections 712.0351–.0357 establish the total-return regime, including a distribution-source waterfall whose last source is principal unless the instrument provides otherwise. Section 712.0355 describes regulatory orders following notice/hearing for specified adverse fund conditions. These provisions cannot be implemented as “every draw leaving principal below the protected amount is automatically illegal.” An owner may adopt a stricter policy, but it must be labeled policy.

**Revision:** model net-income or elected total-return method, instrument restrictions, regulator orders, qualifying FMV calculation, original required principal, accounting principal, current FMV, eligible draw amount, and care cash need separately. `PrincipalRule::Inviolable` must be parameterized by legal regime and exception evidence. Exogenous market losses must always be recordable even when they cause a breach or advisory. A forbidden withdrawal is different from a valuation loss.

**Why this matters:** the existing rule can reject lawful care funding, distort ALM strategies, and manufacture an infeasible cemetery when a lawful method exists. Conversely, the simple “≤5%” test omits the conditions for entering the regime.

**Tests:** same fund under net-income and elected total-return; restrictive trust instrument; regulatory limitation order; draw partly sourced from principal; market loss without distribution; average-FMV adjustment after contributions. Law verification remains required before operational use.

**Sources:** DS01. Do not describe this as permission for arbitrary principal invasion: method, instrument and order conditions remain essential.

<a id="d02"></a>

### D02 — Correct the claim that no SOA preneed lapse study exists

**Classification / priority / confidence:** verified factual correction and new data opportunity; P0/P1; high.

**Plan anchors:** §19.1 line 3311, C022 VERIFIED; ADR-PN-04; OPEN-GYM-3; data catalog and family admission rules.

The SOA/LIMRA *2005–2009 Guaranteed Issue and Simplified Issue Life Persistency Study* explicitly reports lapse experience for pre-need insurance. Its landing page describes data from 40 life insurers and supplies a report plus exposure/lapse spreadsheet. The universal absence statement is false.

**Revision:** replace it with “No contemporary operator-specific funeral-contract cancellation dataset has been verified for this program; historical preneed life-insurance lapse experience exists.” Add the study as an external historical insurance prior, with product, premium mode, duration, issue age, calendar era and population support. Distinguish insurance policy lapse, surrender, cancellation of a funeral contract, cancellation of an insurance-funded arrangement, replacement and provider transfer.

**Why this matters:** this creates an empirical foothold for an otherwise arbitrary family axis. It does not justify copying old insurance rates into modern trust contracts. The ambitious response is transportability modeling plus a prospective operator evidence lane.

**Tests:** reproduce selected exposure/rate cells; show old insurance data cannot certify a trust-cancellation model; stress era/product shifts; permit calibration only at the supported population.

**Source:** DS02.

<a id="d03"></a>

### D03 — Correct the “GPR is useful for about 30 months” interpretation

**Classification / priority / confidence:** verified source-interpretation correction; P1; high.

**Plan anchors:** §18.1 line 3027; §18.4 lines 3145–3147; E397; OPEN-SPACE-2 and GPR physics workstream.

The NIJ study followed controlled graves for 30 months and says many scenarios remained detectable at its end. Thirty months is the monitoring horizon, not an established detection expiry. A follow-up study also reports that seasonal moisture can make previously invisible targets visible again.

**Revision:** preserve the observation window and experimental support explicitly. Use burial age, soil texture/conductivity/moisture, burial depth, target materials, antenna frequency, acquisition geometry, processing and operator effects. Evidence establishes an anomaly, not a particular person's identity and not automatically a free legal right.

**Why this matters:** a mistaken expiry would discard promising surveys of older burial grounds and bias evidence-buying choices. It would also invite an inappropriate universal age-decay calibration from one controlled site.

**Tests:** no discontinuity at month 30; observations beyond study support labeled extrapolation; no-negative-GPR→“vacant” shortcut; simulated old graves can remain detectable with the declared physics.

**Sources:** DS03–DS04.

<a id="d04"></a>

### D04 — Add public-on-request evidence; Texas care-fund balances are not categorically unobservable

**Classification / priority / confidence:** verified availability correction and product expansion; P1; high.

**Plan anchors:** §20.1 lines 3607–3608; §20.10 “per-entity balances ... not_observable”; §13/§32 source states.

Texas HSC §712.041 requires an annual statement for each cemetery covering fund principal, investment/cash information and specified conveyed-property figures; subsection (d) makes a copy available to the public upon request. Section 712.010 preserves confidentiality of other financial information, with an exception for a published statement. Thus broad online absence and blanket confidentiality do not imply zero accessible evidence.

**Revision:** add source-access states such as `BulkDownload`, `PublicIndividualDocument`, `PublicOnRequest`, `RestrictedPartner`, `NotCollected`, `UnknownAvailability`. Make public-record acquisition a costed evidence action with request scope, fees if any, delivery delay, date, redaction and reuse rights. Store only what was obtained and what the statement actually measures. A search or request should be prepared for the appropriate authorized person; this review does not authorize sending requests.

**Why this matters:** a public-on-request corpus can improve cemetery funding intelligence, acquisition screening, and coverage measurement without inventing remaining inventory. It turns an asserted permanent ignorance into an explicit acquisition frontier.

**Tests:** one retrieved report with source and period; forbidden attempt to infer contract-level balances from cemetery totals; separate confidentiality and public-statement fixtures.

**Source:** DS01, §§712.010 and .041.

<a id="d05"></a>

### D05 — Model Ontario retention as a dated cash transition, not cash available at sale

**Classification / priority / confidence:** verified timing correction; P1; high.

**Plan anchors:** §19.1 table correctly says “after day 30,” but the subsequent cash-at-sale table treats the $350 as retained at time zero; Appendix D.5.

Ontario Regulation 30/11 §78(1) permits the relevant retention election on or after day 30. The deposit deadline and the legal status of the money before deposit are separate matters. For the $10,000, k=10% example, the timing is not simply day-zero +$350−$1,000.

**Revision:** model receipt, restricted holding, day-30 retention eligibility/election, deposit deadline, refund exposure and actual transfer. Label the existing table as a simplified post-retention cash position if retaining it as a toy. Apply discounting and liquidity constraints to the dated legs.

**Why this matters:** a 35-day deposit window is not permission to use all received cash as working capital. A plan optimizing end-of-period liquidity could exploit this ambiguity even while eventual deposit totals pass.

**Tests:** cancellation on days 29, 30 and 31; collection after initial contract date; late installment; holding account versus remitted trust; full refund before retention eligibility.

**Sources:** DS05.

<a id="d06"></a>

### D06 — Restrict guaranteed/non-guaranteed product variants by jurisdiction and vintage

**Classification / priority / confidence:** legal/product specification correction; P1; high for Ontario example.

**Plan anchors:** §19.1 product proposals; `Guarantee { Guaranteed | NonGuaranteed }` (§19.4); program family axes and MaturitySettlement.

The Ontario regulator states that prepaid contracts made from July 1, 2012 must be guaranteed, while older contract terms can differ. The plan's generic product-choice enum and family grammar do not state this admissibility restriction. A law pack may eventually supply it, but it needs an explicit row and test before a simulation treats non-guaranteed modern Ontario contracts as a meaningful alternative.

**Revision:** add product-admissibility predicates bound to place, issue date, funding, product and contract scope. Preserve lawful legacy cohorts without offering prohibited new products. Treat additional family-selected supplies separately from a shortfall on guaranteed original supplies.

**Tests:** pre/post July 2012 cohorts; price increases; current-list decreases; additional selected services; an invalid modern Ontario nonguaranteed proposal is excluded for a stated legal predicate, not ranked financially.

**Source:** DS06 (BAO regulatory guidance); exact operative statutory text must join the verified edition.

<a id="d07"></a>

### D07 — Give maturity surplus an explicit statutory recipient and route

**Classification / priority / confidence:** verified legal correction to a type; P0/P1; high.

**Plan anchors:** `MaturitySettlement.excess_refund_to_payer` (§19.4 lines 3439–3448), §25.4 mature settlements, irrevocable-refund refusal 143.

New York GBL §453 distinguishes revocable arrangements, whose specified excess goes to the payer or estate, from Medicaid/SSI irrevocable arrangements, whose disclosure directs leftover funds to the county. Its abandoned/dormant-account rules also have specified recipients and deadlines. Florida §497.459(6)(a) routes unexpended irrevocable-contract money to AHCA after disposition. A single “excess refund to payer” field is therefore insufficient.

**Revision:** replace it with `SurplusDisposition { amount, entitled_recipient, route, rule, due, status }` and distinguish refund, reimbursement, provider transfer, payment of remaining eligible expenses, estate distribution and public-fund remittance. Keep the prohibition on ordinary purchaser withdrawal from an irrevocable arrangement; do not make it erase legally required post-disposition distribution paths.

**Why this matters:** the current combination can either misdirect the excess or strand it because every outward route appears to be a forbidden refund.

**Tests:** NY revocable, NY irrevocable, FL irrevocable, dormant account, change of provider and separate purchaser/beneficiary/estate; balance conservation through each recipient.

**Sources:** DS07–DS08.

<a id="d08"></a>

### D08 — Update the FTC penalty datum and maintain a truly dated statutory constants registry

**Classification / priority / confidence:** verified factual correction; P2; high.

**Plan anchor:** §17.1 line 2737 gives $51,744 as the maximum.

FTC's 2025 update increased the relevant amount to $53,088; the September 2026 notice says 2025 levels remain unchanged during 2026. The plan's number is stale for its stated date.

**Revision:** set $53,088 with date, covered provision and source; or state the amount is historical to the cited sweep. Continue excluding fines from the eligibility objective. Use this as a regression case for source-date/claim-date consistency.

**Sources:** DS09–DS10.

## B. Domain model and safety specification repairs

<a id="d09"></a>

### D09 — Separate decedent identity from physical remains units and from cases

**Classification / priority / confidence:** demonstrable representational gap; P0; high.

**Plan anchors:** §15.4 `CaseRecord`, `CustodyState`, `CremainsHeld`, `Released`; INV-CUST-1 (§15.5) puts every decedent token in exactly one custody state; §18 Inter/Inurn events.

One decedent may yield separately held physical portions: divided cremated remains in multiple urns, anatomical-donation material returned later, retained samples or parts. Florida law explicitly contemplates division of cremated remains and cremation of parts. The current one-token/one-location model cannot express two authorized recipients without either duplicating the person or pretending all portions share a holder.

**Revision:** introduce `DecedentIdentity`, `CaseEpisode`, `PhysicalRemainsUnit`, `Container`, `DispositionProcess` and an append-only lineage DAG. A transform consumes input units and creates typed output units; a split creates child units with authorization and destination constraints. Custody uniqueness applies to each physical unit. Person identity remains one; neither mass nor a count of bodies is naively conserved across cremation/AH/NOR. Use declared process accounting for outputs, identified losses and residue; prohibit unauthorized merge/commingling.

**Why this matters:** this is foundational to AH/NOR, donation, family lots, later returns and unclaimed remains—not a rare exception to bolt on after custody formats freeze.

**Tests:** one decedent/two urns/two recipients; rejected unauthorized split; parts later reunited; container reassignment without person duplication; AH/NOR product chain; transformed input can never be cremated a second time.

**Source for real scenario:** DS11, §497.607(2),(4). Design is original proposal.

<a id="d10"></a>

### D10 — Preserve opaque beneficiary and purchaser identity links; demographics are not identity

**Classification / priority / confidence:** explicit schema-contract gap; P0/P1; high that the binding must be specified, medium that a separate field is necessary.

**Plan anchors:** §19.1 and §19.4 beneficiary is only `Demog`; INV-PN-5; maturity to §15's CaseId; §15 already permits a vault.

The shown contract type has no beneficiary key or VaultRef, and INV-PN-5 describes the beneficiary as demographics only. Two persons with the same age band and sex are indistinguishable from that field alone. The existing tenant vault could legitimately maintain an authoritative mapping keyed by ContractId, so this is an omitted binding contract rather than proof that matching is impossible anywhere in the architecture. A beneficiary may differ from purchaser, insured, policy owner, refund recipient and person authorized over remains; those distinctions must survive the operational-to-cohort projection.

**Revision:** specify an authoritative beneficiary-binding path, either opaque tenant-scoped subject keys in operational contracts or a versioned tenant-vault relationship keyed by ContractId, backed by authorized evidence. Build age-band/sex cohort projections for modeling. Keep raw identifiers out of the public/gym/shared accounting paths. Bind maturity through an attested `MaturityMatch` referencing beneficiary key, case key, supporting evidence, occurrence and confidence/status; never fuzzy-link as authority.

**Tests:** same-age same-sex pair; purchaser buys for relative; beneficiary substitution where lawful; transfer between providers; policyowner versus authorizing-person separation; no identity material in aggregate release.

<a id="d11"></a>

### D11 — Define a disjoint inventory projection over the existing physical and legal state axes

**Classification / priority / confidence:** conservation-equation under-specification; P1; high. The broader entitlement extension is a design proposal, not proof that all partial occupancy is unsupported.

**Plan anchors:** §18.4 `PhysicalState`, `LegalState`, `Right`; INV-SPACE-1 and INV-SPACE-6.

The plan already separates physical from legal state, and `Right.n`, `Right.used`, `InUse { k }` and occupancy slots explicitly support partial occupancy. Those are strengths to retain. The narrower problem is the equation `developed = unsold + held + sold-unused + in-use + unusable`: it mixes counts of legal states with physical unusability without specifying the disjoint projection used for the count. A sold-unused right can remain legally sold while its space becomes physically unusable after flood. That condition is representable by the existing product of states, but naive counting puts the same space in both sold-unused and unusable. Excluding it from sold-unused could instead hide the outstanding legal obligation unless the two views are kept separately.

**Revision:** define the precise units, denominators and mutually exclusive buckets for INV-SPACE-1. For example, partition developed physical capacity by condition, then subdivide each condition by legal state; sum the cross-product cells exactly once. Maintain a separate legal-rights/obligations reconciliation that continues to include damaged sold capacity. Specify whether multi-capacity spaces are indivisible rights covering several slots or can contain independently issued entitlement slices; the latter would need an extension beyond the single `RightId` in each legal-state variant. A full entity rewrite is unnecessary if a documented disjoint projection plus explicit entitlement policy suffices.

**Tests:** sold-unused space becomes unusable; occupied space becomes damaged while occupancy and rights survive; partially used multi-capacity right; disinterment and restoration. Each test must conserve both physical inventory and legal obligations independently without double-counting or silently deleting a right. Add separately sold entitlement fixtures only if that product form is supported.

<a id="d12"></a>

### D12 — Define `Availability::Verified` as a scoped evidence decision, not a boolean upgrade

**Classification / priority / confidence:** under-specification; P1; high.

**Plan anchors:** ADR-SPACE-02; §18.4 `Availability::Verified { evidence, at }`; G-AVAIL; evidence method ErrorModel.

The plan already recognizes records versus truth, false negatives and physical/legality evidence. The remaining gap is the admission policy turning noisy, stale, conflicting evidence into `Verified`. GPR does not establish title; an old deed does not establish physical vacancy; one timestamp does not define evidence freshness after an unrecorded event.

**Revision:** make availability a query-scoped certificate with geometry revision, legal right revision, occupancy evidence, method support, uncertainty, reviewer, checks performed, known conflicts, maximum evidence age or invalidating events. Use `EvidenceSufficientUnderPolicy` as the internal meaning. Verify vacancy and legal entitlement independently. Include sensor failure/absence mechanisms and correlated errors in evidence choices.

**Tests:** stale survey after interment; legal/physical agreement and disagreement; false negative GPR; moved map origin; incorrect section-to-space join; two evidence sources sharing one erroneous map.

<a id="d13"></a>

### D13 — Add material and device hazard clearance to disposition eligibility

**Classification / priority / confidence:** substantive missing domain path; P0; high.

**Plan anchors:** §15 release preconditions, §16.8 retort compatibility, Appendix J row 6; materials appendix lists implants but no release predicate.

The plan checks identity, authorization, waiting, permits, size class and clocks, but lacks an explicit implanted battery/device, radiological-treatment and other process-incompatible material clearance path. New York's crematory guidance requires relevant implant removal attestation; CDC supplies separate guidance for radioactive decedents. Generic materials research does not replace this workflow.

**Revision:** add `DispositionEligibility` with device/material declarations, evidence provenance, unresolved hazards, authorized assessment/removal acts and equipment-specific permitted envelope. Keep health information limited to service/safety purpose, barred from pricing and commercial targeting. Unknown hazards route to a named specialist/authority rather than become a numeric fuel parameter. Include relevant chemical/biological handling and decontamination requirements by verified jurisdiction/process.

**Tests:** identity-perfect case with unknown battery status; contrary declarations; verified removal evidence; radioactive decedent with scoped clearance; new evidence arriving after schedule freeze; trade provider receives hazard evidence without unrelated private data.

**Sources:** DS12–DS14. Do not generalize every implant as forbidden or repeat obsolete universal radiation guidance; use current scoped rules and specialist determinations.

<a id="d14"></a>

### D14 — Model worker exposure in concentration-time space, not as prep-room hours

**Classification / priority / confidence:** technical/legal specification correction; P1; high.

**Plan anchor:** §16.8 says formaldehyde limits “are constraints on prep-room hours”; §22 calendar model.

The cited OSHA limits are worker exposure concentrations over specified averaging windows: 8-hour TWA and 15-minute STEL. A room-hour ceiling alone cannot enforce either. Two equal-duration jobs with different ventilation, procedures or concentration have different exposure; a short peak can violate the STEL while daily exposure remains modest.

**Revision:** add task/worker/room ventilation-linked concentration intervals, exposure measurements, monitoring duties, action-level triggers and an exposure integral plus rolling short-window check. Use bounded uncertainty and engineering-control state. Scheduling consumes the exposure budget only on supported models; absent data triggers measurement/control checks rather than invented concentration.

**Tests:** identical hours/different concentrations; low daily average/high short peak; ventilation outage; shared staff across rooms; cumulative exposures across tasks; monitoring status change.

**Sources:** DS15–DS16.

<a id="d15"></a>

### D15 — Prove remediation reachability and incident ingestion across existing interlocks

**Classification / priority / confidence:** safety/liveness acceptance gap; P1; high that an explicit test is needed, not a demonstrated universal deadlock.

**Plan anchors:** §15.3 ADR-CUST-01/02/05/07; INV-CUST-3/4/5; Appendix J.5; §27.7 phase admission; §27.8 interlock table.

The plan already supports observations, discrepancies, late countersignatures, paper fallback, human closure and named clearing evidence. In particular, §27.8 explicitly clears a legal-clock interlock with continuous refrigeration or embalming evidence and preserves the historical breach. It would be incorrect to say the plan contains no remediation path or treats a past breach as permanently unfixable.

The remaining issue is executable completeness: §27.7's generic “no interlock is active” phase-admission rule must be reconciled with the specific evidentiary acts needed to clear that interlock, and the plan should demonstrate how a noncompliant real event enters the incident record without falsely becoming an authorized transition. For example, an overdue unsigned transfer needs late evidence even while the missing-leg predicate is active; a warm-held arrival needs safeguarding and observation even though ordinary acceptance is blocked. Existing mechanisms may already handle these cases, but the exact permitted path and authoritative current-state projection should be specified and tested rather than inferred.

**Revision:** give every interlock a small recovery-transition table referencing its existing clearing predicate: which observations may append, which human review/evidence acts may occur, which safeguarding actions remain lawful, and which actions remain blocked. Ensure the generic phase guard applies to the relevant unsafe effect rather than accidentally refusing the proof needed to clear it. Keep history immutable and distinguish reported facts, attested actual events and authorized/compliant transitions. Add new types only where the existing `ObservationRecord`, discrepancy and corrected-act schemas cannot express that distinction.

**Tests:** expired holding clock before provider arrival; signed wrong movement; overdue missing receipt followed by authentic late evidence; authd outage followed by paper-leg reconciliation; cooler failure while an objection prevents disposition. Require a path to lawful safeguarding and resolved current custody or a demonstrated physical/legal infeasibility. A test must also show that remediation never retroactively certifies the historical breach or supplies a disposition permission.

<a id="d16"></a>

### D16 — Model legal applicability by act, place, subject and transition date

**Classification / priority / confidence:** under-specification; P1; high.

**Plan anchors:** ADR-PN-01 immutable law at sale; §24 Edition with single jurisdiction and effective interval; current-law checks and source diffs already exist.

Binding original contract terms and sale-time deposit logic is valuable. It is not a universal rule that every later performance, withdrawal, disclosure, authority or tax event uses sale-time law. The applicable rule can depend on grandfathering, instrument election, event date, location, product class and specific transitional text. Concurrent federal, state/provincial, local, permit, court-order and instrument obligations also need composition, not selection of one “strictest” result.

**Revision:** add `ApplicableRuleSet` with rule scope, temporal trigger, grandfathering/test, precedence/conflict determination, instrument/permit/order overlays and the action-specific justification. Preserve both law in force at action time and binding legacy contractual rights. Model future-effective adopted law as scheduled successor editions, distinct from draft proposals.

**Concrete example:** Ontario Regulation 373/26, supplies an example of phased commencement in 2027 and later years. It includes authorization/record-retention changes. An existing source digest watcher does not by itself handle a known future boundary.

**Tests:** contract predates change; performance after change; new permit restriction; two geographic jurisdictions; enacted-but-not-effective successor; transition provision selects a legacy formula; legal conflict remains explicit.

**Sources:** DS17; DS08 has express contract-vintage clauses. Avoid the opposite error of indiscriminately applying current law to grandfathered promises.

<a id="d17"></a>

### D17 — Expand authority resolution beyond “a licensed human resolves”

**Classification / priority / confidence:** semantic under-specification; P1; high.

**Plan anchors:** §27 `AuthorizingAgentRecord { holder, conflicts }`, Appendix J row 27 `ObjectionResolved`, §15 objection interlock.

The plan correctly says an authorizing agent need not be family and refuses unresolved objections. A licensee's role is often to verify and record the legal resolution, not to adjudicate a contest. For example, Florida explicitly assigns disputes over division of cremated remains to a court. A generic licensed-human resolution capability needs a scoped legal basis and permitted evidence classes.

**Revision:** represent competing claimants, priority, scope, conditions, objection status, withdrawal, court orders and recognized resolving authorities. Distinguish `ResolutionIssued` by a competent actor from `ResolutionVerified` by operational staff. Capture consent revocation and effective time, and invalidate packets that depend on it.

**Tests:** objector withdrawal; court order; unsupported licensee assertion; disputed division of remains; priority change; one person's authority limited to arrangements and another to trust funds.

**Source:** DS11 for the concrete court-controlled example; broader graph is a design proposal.

<a id="d18"></a>

### D18 — Separate current public prices, contract prices and settlement amounts

**Classification / priority / confidence:** internal tension; P1; high.

**Plan anchors:** §17 ADR-PRICE-01/03 and INV-PRICE-3 require current-list prices for every later quote; `ItemizedStatement` uses list references; §19 keeps historical list guarantees and matured settlements.

A family asking about a guaranteed contract purchased years earlier needs a faithful statement of that contract, not a current-list quote substituted for its binding economics. Current public disclosure still matters, including new additions. The same dollar type should not erase the distinction.

**Revision:** define `PublicOfferPrice`, `ContractedPrice`, `SettlementAmount` and `ThirdPartyPassThroughEstimate` with separate constructors and rendering contexts. Current-list lookups remain caller-independent. Historic contract terms require contract authority, lineage and no commercial repricing. Display current disclosed additions separately. Avoid enabling arbitrary family-based pricing to solve this.

**Tests:** current GPL changes between arrangement and service; matured guarantee; partial cancellation; service addition; estimated third-party fee later known; quote expiry versus binding contract acceptance.

**Source support:** DS06 and DS18 discuss pre-need/current disclosure and guaranteed obligations. The precise contract semantics are a specification proposal.

<a id="d19"></a>

### D19 — Define a published assistance and third-party payment mechanism compatible with the pricing policy

**Classification / priority / confidence:** internal policy/type mismatch; P1; high.

**Plan anchors:** ADR-PRICE-03 forbids payer/channel/case inputs but permits published assistance programs; `price(list,item)` takes no eligibility proof; INV-PRICE-5 blocks vulnerability taint in commercial decisions; §14 indigent/unclaimed stream.

The plan needs a path for uniformly priced services plus public subsidies, county contracts, veteran benefits, hardship assistance and legally bound preneed terms. Otherwise the ethical safeguard can unintentionally prohibit delivering assistance it explicitly permits, or can create an unchecked alternate-price escape hatch.

**Revision:** keep the public item price independent of person. Add a separate eligibility-and-payment allocation engine that consumes narrowly authorized evidence and applies published assistance rules, external benefit commitments or a human-adopted charitable grant. Itemize subsidy, payer share and family balance; never let commercial optimization access hardship details or infer willingness to pay. Validate B2B government/trade schedules separately from consumer price schedules.

**Tests:** equal public prices for two households, differing documented benefit coverage; assistance cannot increase price; ineligible subsidy refused; expired award; missing payer commitment; commercial models receive no vulnerability-derived signal.

<a id="d20"></a>

### D20 — Fix trust scope and explicitly distinguish insurance policy from funeral contract

**Classification / priority / confidence:** schema gap; P1; high.

**Plan anchors:** §20.4 every Trust has `cemeteries: NonEmpty<SiteId>` even `PreneedFuneral`; §19.4 `Funding::Insurance` has carrier/face/growth/GA but no policy identity or parties.

A funeral-only preneed trust need not serve any cemetery. Meanwhile cancellation of an insurance-funded funeral arrangement does not necessarily cancel the underlying insurance policy; the Ontario regulator explicitly flags this. Two linked instruments with different owners, beneficiaries, rights, clocks and statuses should not collapse into one `ContractStatus`.

**Revision:** make trust scope a typed union (funeral contracts/sites; cemetery services; cemetery care; construction project) and model insurance policy separately with opaque party links, assignment, premium state, beneficiary, claims status, surrender/paid-up rights, carrier and commission schedule. Link the service contract through a funding agreement and versioned assignment.

**Tests:** funeral trust with zero cemeteries; one carrier policy changing assigned funeral provider; funeral cancellation without policy lapse; unpaid premium with a still-open service promise; claim denied/delayed; reassignment dispute.

**Source for independence of cancellation:** DS06.

<a id="d21"></a>

### D21 — Make observation-compatible state axes for preservation, location and process

**Classification / priority / confidence:** schema refinement; P1/P2; high.

**Plan anchors:** §15.4 `Storage` is None/DryIce/Embalmed/Refrigerated; `CustodyState::InProcess` has no concurrent custody/storage/condition fields.

An embalmed decedent can also be refrigerated; a physical unit in a vehicle remains in somebody's custody and may have a preservation state; a storage compartment's temperature and the body's thermal state are distinct quantities. The current enum presents these as exclusive current-state alternatives. Append-only act/observation history could retain both facts, and the generic packet/intent machinery could carry the transitions, so the issue is not an inability to authorize or record a preservation change. It is the missing specified projection that makes the concurrent facts available to readiness, capacity and clock checks without incorrectly losing a durable embalming fact when the storage mode changes.

**Revision:** define a projection with independent holder/location, preservation interventions, current environmental exposure, physical process stage and legal readiness. It may be derived from the existing append-only records rather than require a new intent family. Maintain a continuous temperature/exposure history and trace to sensor location, calibration and freshness. Keep body-cooling physics distinct from the law's environmental temperature test. Preserve custody through every process stage. The separate act-kind ambiguity in `Embalmed.act` pointing to the `EmbalmingAuthorization` row requires explicit evidence of the embalming procedure, not merely performance of the consent-capture act.

**Tests:** embalmed and refrigerated; vehicle refrigeration loss; removal from cooler for viewing and return; sensor in wrong compartment; two sensors disagree; process start changes neither person identity nor incident history.

<a id="d22"></a>

### D22 — Replace “1–5 calls per day implies no queue” with the actual service-availability model

**Classification / priority / confidence:** mathematical/modeling overstatement; P2; high.

**Plan anchor:** §16.5 says “A single home sees about 1–5 first calls a day: no queue, so pooling is the only intake lever.”

A low daily mean does not imply zero overlapping calls or zero waiting. Staff vacations, off-hours response, other call types, simultaneous removals, callback retries and long arrangements can create waiting without a large steady-state traffic intensity. Section 22 already recognizes some of these streams; the conclusion in §16 should be reconciled with it.

**Revision:** model the full multi-class contact workload and server availability, with first-call arrivals one component. Compare routing, callback reliability, staffing vacations, immediate information relay, escalation completion and pooled staffing. Use Erlang-A as a specified comparator, not a factual model for every home.

**Tests:** two calls during an off-site removal; retry burst after outage; staff occupied by an arrangement; holiday schedule; different abandonment behavior for price inquiry versus imminent removal.

<a id="d23"></a>

### D23 — Add priority-aware coordinated replanning and bounded reservation lifetimes

**Classification / priority / confidence:** operational liveness/efficiency gap; P1; medium-high.

**Plan anchors:** INV-OPS-8 only author's own replan may supersede its reservation; another plan cannot preempt; §27 another principal's effect cannot be withdrawn. The atomic checker itself is strong.

Without an explicit coordination path, an abandoned or low-priority plan can retain scarce capacity while an urgent custody-safe alternative is deemed infeasible. Repeated hold/renewal is also a potential starvation mechanism. This should not be solved by allowing arbitrary agents to cancel others' commitments.

**Revision:** distinguish tentative holds, operational commitments and irrevocable physical work. Give tentative holds bounded lease/renewal policy. Add a priority-aware replan coordinator that proposes a jointly checked successor bundle, obtains the required owner/authority acknowledgments, and atomically swaps reservations. Preserve committed family promises and record displaced work/exposure.

**Tests:** planner crash; expired tentative hold; urgent cooler failure; two agents competing; refusal to relinquish; a multi-resource cycle; no family commitment silently preempted; system either finds an allowed joint replacement or produces a real infeasibility witness.

<a id="d24"></a>

### D24 — Make cash quality and obligation decomposition orthogonal, with unique economic coverage

**Classification / priority / confidence:** accounting specification gap; P1; medium-high.

**Plan anchors:** §19 ADR-PN-02/03, `ObligationKind`, INV-PN-6; §25 summaries.

`Earned`, `Advanced`, `Released` and `Drawdown` mix economic earning status with source and asset depletion. Preneed cemetery-right cash can be both advance-related and a depletion of finite rights; a trust release is a cash source, while whether value was earned is another question. Similarly `PreneedFulfilment`, `MerchandiseDelivery`, `PropertyDelivery` and `OpeningClosing` can describe overlapping portions of one promise unless a decomposition policy assigns each unit of cost exactly once.

**Revision:** keep cash source, restriction, fulfillment status and depletion character as separate dimensions; derive any four-way dashboard by a documented partition. Use obligation parent/child links with unique service-unit coverage and distinct contingent alternatives. A full contract obligation must not be added again to its itemized subobligations in the score.

**Tests:** prepaid cemetery right plus opening/closing; partial merchandise delivery; cancellation replaces fulfillment with refund; trust release and sale cash; subsidy; asset disposal; refunds negative against the original source; all views reconcile without losing the independent attributes.

## C. Ambition-expanding additions

<a id="d25"></a>

### D25 — Build a family-service specification and reliability model

**Classification:** new feature building on existing safety/price protections; P1.

The family appears chiefly as protected counterparty, synthetic demander, authorizer and source of gate delay (§3, §15, §17, §26). Introduce a consented `ServiceSpecification` expressing ritual, language, accessibility, viewing, timing, geographical and budget constraints, as well as acceptable substitutions and preferences. Service selections may determine goods, services and quantities at applicable published or contracted prices. Protected personal characteristics and service constraints must not alter unit prices or be repurposed for sales targeting.

The simulator should test whether operational optimization preserves the service the family actually selected: travel burden, continuity of contact, promised timing, accessibility, unnecessary repeated information requests and unplanned substitutions. Hard promises remain hard; softer preferences get an explicit service-quality vector rather than hidden dollar penalties. A readable plan and completion record can materially reduce family administrative burden while fitting the typed speech architecture.

**Acceptance examples:** funeral delay due to legal clearance communicated through a valid template; consented language and interpreter capacity; permitted religious timing windows; family-provided merchandise; access needs; no “best” plan that is cheap only because the family's chosen service disappeared.

<a id="d26"></a>

### D26 — Turn perpetual care into a spatial estate-stewardship model

**Classification:** new feature and necessary scaling refinement; P1.

The m-per-space perpetuity is an excellent analytic test, but site economics have fixed common infrastructure, developed and undeveloped land, roads, drainage, slopes, trees, walls, roofs, irrigation, snow/vegetation work and periodic capital restoration. These do not scale linearly with new right sales. A sale can fund the existing estate without creating all of its duty, and damage can create a major nonlinear repair need unrelated to the number of interments.

Add a spatial maintenance asset graph with common-area allocation, work packages, observed condition, intervention cost, climate hazards and long-horizon service requirements. Retain the scalar formula as a controlled reduction of the richer model. Link proposed surfaces to FrankenSim and the relevant structural/sitework/material modules; do not pretend a materials database alone supplies validated cemetery lifecycle physics.

**Acceptance examples:** two cemeteries with identical sold-space counts but different acreage/slopes; road replacement after sell-out; flood/erosion remediation; damaged mausoleum with existing entitlements; new land phase changes maintenance costs before its first sale.

<a id="d27"></a>

### D27 — Add insurer, trustee, bank, seller and compensation-fund failure states

**Classification:** new feature; P1.

The existing ALM stress family covers returns, liquidity ladders, capital calls and cancellation surges. Extend it to payment and legal-recovery failures: insurer claim delay/denial, carrier failure, trust-administrator fraud, failed bank/custodian, operator insolvency and limited compensation/guaranty remedies. A funding asset can have attractive expected value yet miss the funeral's immediate cash need.

Represent claim priority, eligibility, recovery amount, timing, legal costs, assignment restrictions and the beneficiary who bears any residual. Avoid treating every fund, policy or compensation scheme as a sovereign guarantee. Agency proposals should compare economic value, liquidity-to-service and explicit distress paths.

**Acceptance examples:** service tomorrow, insurance proceeds delayed; correlated market drawdown and provider closure; trust assets intact but access blocked; compensation fund applies to licensed funeral contract but not an excluded product. BAO's published description of its compensation fund is one initial real evidence anchor, DS06.

<a id="d28"></a>

### D28 — Add cross-border transport, donation, unclaimed-remains and disaster journeys as first-class scenario families

**Classification:** new feature extending the plan's geographic and end-to-end ambition; P1/P2.

The plan names indigent/unclaimed demand and donation in the mix but does not carry their operational depth through §§15–25. Define source→release authority→carrier→border→receiving institution→final disposition chains, with multiple case episodes and physical-unit lineage. Support US/Canada transfers first; represent outside-scope handoffs explicitly rather than silently assuming foreign law.

Add a coordinated surge mode with medical examiner/hospital/public-agency queues, identification uncertainty, temporary storage, fuel/power failure and external resources. Report service exposure and feasible recovery under compound stress, even when the normal world generator would exclude an infeasible episode. Unclaimed remains need notice/search, veteran-benefit checks where applicable, storage and final disposition—not just lower-margin arrivals.

**Acceptance examples:** cross-border permit delayed during refrigeration outage; whole-body donor material returned months later; unclaimed veteran remains; simultaneous surge and scarce staff; identity unresolved but safeguarded custody continues. Florida's unclaimed cremains provisions supply a concrete initial law row (DS11), without implying the same rule everywhere.

<a id="d29"></a>

### D29 — Add an end-to-end lawful benefits and settlement workbench

**Classification:** new feature; P2, potentially high user value.

Build a human-supervised packet engine for benefits, insurer claims, employer/union death benefits, government or county burial programs and estate reimbursement. Track authoritative eligibility, requested evidence, application deadline, payer commitments, payment status and the residual family balance. Distinguish the person who can make arrangements from the person who can claim or receive funds.

This directly reduces uncompensated work and family burden without needing manipulative pricing, and it provides clear measurable outcomes: complete-packet rate, time to funds, missing-document rework, benefit realization and unreimbursed authorized spend. It shares evidence/authority infrastructure with the core while preserving purpose restrictions and requiring explicit user/operator authorization for submissions.

## Recommended order of revision

Before freezing custody/contract/space formats: D09–D13, D15–D17 and D20–D21. Before trusting financial scenario rankings: D01–D07, D18–D19, D24, D26–D27. Before expanding source-acquisition programs: D02–D04. D08 is a simple correction and a test for the evidence pipeline. D22–D23 improve the initial operational wedge. D25 and D28–D29 should appear as explicit capability tracks, not vague later possibilities.

## Primary source register

- **DS01 — Texas Health and Safety Code, Chapter 712:** [statutory text](https://tcss.legis.texas.gov/resources/HS/htm/HS.712.htm). Relevant provisions: §§712.010, .021, .025, .0352–.0357 and .041. These support the regime-specific distribution correction and public-on-request statement finding.
- **DS02 — SOA/LIMRA persistency study:** [2005–2009 Guaranteed Issue and Simplified Issue Life Persistency Study](https://www.soa.org/resources/experience-studies/2013/2013-gisi-study/). The primary landing page links the report and exposure/lapse spreadsheet. Historical insurance evidence only.
- **DS03 — NIJ controlled-grave GPR study:** [study summary](https://nij.ojp.gov/library/publications/detecting-buried-remains-using-ground-penetrating-radar) and [original report](https://www.ojp.gov/pdffiles1/nij/grants/238275.pdf).
- **DS04 — NIJ GPR monitoring, years 2 and 3:** [follow-up study](https://nij.ojp.gov/library/publications/long-term-sequential-monitoring-controlled-graves-representing-common-burial). Supports study-specific moisture and visibility qualifications.
- **DS05 — Ontario Regulation 30/11:** [current consolidation](https://www.ontario.ca/laws/regulation/110030). Relevant §78 text and future-effective notes were available through indexed official-source excerpts; direct opening returned HTTP 403. This is not a claim to have read the complete current consolidation through direct access.
- **DS06 — Bereavement Authority of Ontario:** [Pre-plan & Prepay](https://thebao.ca/pre-plan-prepay/). Relevant guidance on modern guaranteed contracts, insurance-policy cancellation and compensation arrangements.
- **DS07 — New York General Business Law §453:** [statutory text](https://www.nysenate.gov/legislation/laws/GBS/453). Relevant subsections: 1(d), 2, 3, 5 and 11.
- **DS08 — Florida §497.459 (2026):** [statutory text](https://www.flsenate.gov/Laws/Statutes/2026/497.459). Relevant cancellation, irrevocable-residual and contract-vintage rules.
- **DS09 — FTC 2025 penalty update:** [official notice](https://www.ftc.gov/news-events/news/press-releases/2025/02/ftc-publishes-inflation-adjusted-civil-penalty-amounts-2025).
- **DS10 — FTC 2026 penalty notice:** [Federal Register notice](https://www.govinfo.gov/content/pkg/FR-2026-09-15/html/2026-18853.htm). The 2025 levels remain unchanged during 2026.
- **DS11 — Florida §497.607 (2026):** [statutory text](https://www.flsenate.gov/Laws/Statutes/2026/497.607). Division of remains, dispute resolution, unclaimed remains and cremation of parts.
- **DS12 — New York Department of State:** [crematory FAQ](https://dos.ny.gov/crematory-frequently-asked-questions). Implant declarations and operational roles.
- **DS13 — Ohio Revised Code §4717.29:** [statutory text](https://codes.ohio.gov/ohio-revised-code/section-4717.29). Hazardous-device inquiry and precautions.
- **DS14 — CDC:** [Clinical Guidelines for Handling Radioactive Decedents](https://www.cdc.gov/radiation-emergencies/hcp/clinical-guidance/medical-examiner.html). Use the scoped guidance and linked current documents rather than a universal categorical assumption about every implant or treatment.
- **DS15 — OSHA 29 CFR 1910.1048:** [formaldehyde standard](https://www.osha.gov/laws-regs/regulations/standardnumber/1910/1910.1048). Exposure concentration, averaging periods and monitoring.
- **DS16 — OSHA:** [funeral/embalming interpretation](https://www.osha.gov/laws-regs/standardinterpretations/2005-07-08). Engineering-control and exposure context.
- **DS17 — Ontario Regulation 373/26:** [amending regulation](https://www.ontario.ca/laws/regulation/r26373), with scheduled changes also visible in [Regulation 30/11](https://www.ontario.ca/laws/regulation/110030). Example of phased commencement and action-specific applicability; exact operative editions still need the plan's verification process.
- **DS18 — FTC:** [Complying with the Funeral Rule](https://www.ftc.gov/business-guidance/resources/complying-funeral-rule). The plan's ban on personalized unit pricing is a program policy and should not be misattributed as a universal requirement of this guidance.

# Part III — Mathematics, gym, agency and API

<a id="m01"></a>

## M01 — Specify the finite-sample test behind the alpha guarantee

**Priority/type:** P0 specification gap. **Confidence:** high. **Location:** §§26.3, 26.9, 26.13, 26.18; Appendix D.9–D.10.

The telescoping spending rule is correct, and the intersection-union test does not need Bonferroni allocation among its component nulls. Neither result establishes that an unspecified lower confidence bound has the claimed size. The plan supplies a paired-z *power formula*, but does not name a finite-sample inference method and its valid distribution class for the unfloored economic score. Preregistering a statistic or using fresh clusters does not make a normal approximation exact. Terminal marks and rare liabilities are particularly capable of producing skewed score differences.

**Counterexample.** Let an independently drawn candidate-minus-baseline difference be +$1 with probability .999 and −$999 with probability .001. Its expectation is exactly zero. At n=195, the probability of observing only +$1 is .999^195 = **0.822754**. A plug-in normal or Student interval based on that sample has zero variance and would declare a positive lower bound. This is not a claim that the plan explicitly orders that implementation; it demonstrates why the present specification permits an implementation that destroys its advertised FWER. A known, correct variance or a valid bounded-mean method would behave differently.

**Revision.** Add an `InferenceContract` to each task: exact estimand, independent draw unit, conditional null given prior campaigns, admissible score support or tail assumptions, variance-estimation protocol, CI construction, degeneracy rule, and what happens when a bound is exceeded. Use a finite-sample bounded-mean construction when score support is genuinely bounded before sampling; or supply a justified parametric/null simulator and label any approximation honestly. Do not clip catastrophic negative outcomes to manufacture a bound. Use rare-event stratification/conditional integration where the generator permits it, retaining its weights and uncertainty.

**Acceptance.** Replay spending against a family of least-favourable nulls including rare negative tails, mixture distributions, zero observed variance, near-singular paired differences and adaptively chosen policies. Empirical null tests are diagnostics; the formal guarantee remains conditional on the test's stated assumptions. If only asymptotic inference is available, change the exact FWER wording accordingly.

Primary support: Romano and Wolf, *Finite Sample Nonparametric Inference and Large Sample Efficiency* (2000), [primary source](https://www.econ.uzh.ch/dam/jcr:ffffffff-935a-b0d6-0000-00003463ae9d/annalsRomano.pdf). The paper explicitly distinguishes finite-sample coverage from normal/bootstrap asymptotics and shows why informative uniformly valid mean intervals need distribution-class restrictions, and develops a known-bounded-support construction. The numerical counterexample above is independently derived.

<a id="m02"></a>

## M02 — Price the actual joint hypothesis family, not the five-leg example

**Priority/type:** P1 under-specified resource contract. **Confidence:** high. **Location:** §§26.6, 26.9, 26.13; GATE-GYM-COST-01.

The power arithmetic for five legs is correct. The actual promotion rule ranges over every misspecification class, sealed class, registered discount rate and non-monetary endpoint. That can be considerably more than five inferential conditions. The 11,730-episode and 22.4-core-hour benchmark uses five conditions and an older 12-home workload, while the family spans 8–15 homes and additional permanent axes. It is an illustrative workload, not a demonstrated bound for every eligible request.

**Revision.** Generate a `HypothesisManifest` and `WorkloadManifest` before a quote: one row per test, class, rate, margin and dependence block; identify conditions sharing simulation output; allocate beta so the declared joint power is valid; calculate the episode and transition counts from the versioned case trace. Attach the exact workload to the 22.4-hour gate. Report separate scaling curves for all mandatory challenge sets. For the plan's SD=$37,600 and delta=$10,000 at alpha_1=.025, union-bound planning needs n=195 for five legs, n=260 for twenty, and n=331 for one hundred, before accounting for how many distinct scenario draws each leg requires. This increases the computational ambition honestly rather than silently dropping conditions.

**Acceptance.** A newly added endpoint or family axis automatically changes the manifest, quote, joint-power calculation and cost estimate. A task cannot reuse the old five-leg benchmark as its own estimate.

<a id="m03"></a>

## M03 — Repair the custody NI sign, alpha and equality rules

**Priority/type:** P0 confirmed mathematical/specification inconsistencies. **Confidence:** very high. **Location:** §15.3 ADR-CUST-06, §26.9, OPEN-GYM-11, Appendix C.6/D.18.

D.18 defines delta as candidate minus BL-2 hazard, then writes P(pass)=Phi(delta/SE−1.645). For the stated upper-bound test it is **Phi(−delta/SE−z_(1−alpha_i))**. A negative delta is an improvement. The quoted .64/.91 powers use alpha=.05, whereas first confirmation spends alpha_1=.025: at equality the rejection probability is .025; improvements of 2 SE and 3 SE give **.51597** and **.85084**, respectively. The old numbers are fine only as a separately labelled alpha=.05 illustration.

There are also three distinct tests that the prose currently blurs: comparing the *upper bound of the paired difference* with a margin; comparing a candidate with “BL-2's UB”; and strictly requiring `delta_hat+z SE<0` versus the main `UB <= margin` wording. Comparing separate UBs is not the paired test. Exact pathwise equality with zero paired variance is also not the same case as equal means with positive sampling variance: a proven identical exposure path can establish nonincrease directly, while a noisy mean-zero NI test at zero margin effectively demands superiority.

**Revision.** Freeze delta orientation, strictness and alpha source in the task schema. Add two clearly different certificate paths: a deterministic coupling/dominance proof allowing identical hazards, and a statistical paired NI test with its registered margin. Keep the owner's normative zero-tolerance default if desired; do not falsely describe every equal-risk policy as statistically certifiable or every exact equality as failing.

**Acceptance.** Fixtures cover positive/negative delta, alpha_1 versus later alpha indices, identical paired paths, same means with nonzero variance and wrongly comparing separate marginal UBs.

<a id="m04"></a>

## M04 — Give the hazard integral a dimensional and causal definition

**Priority/type:** P1 specification gap. **Confidence:** high. **Location:** §§15.3–15.4, 26.3, Appendix D.18.

EX-1, EX-2, EX-3, EX-5 and EX-6 are already cumulative exposures in body-hours, case-days or bay-hours; EX-4 is a count. The current formula `sum integral lambda_i(load) * exposure_i dt` does not say whether `exposure` means an accumulated meter or an instantaneous at-risk population. Multiplying a cumulative body-hour meter by dt integrates time twice. A single hazard curve also should not silently equate a cumulative hazard, probability of at least one event and expected number of repeated events.

**Revision.** Define cumulative exposure processes A_j(t) with units and use Lambda= sum_j integral beta_j(state, history) dA_j(t), where beta's units are incidents per exposure unit. For a single absorbing event use at-risk indicators/survival and the appropriate competing-risk probabilities; for recurrent incidents use a counting-process intensity. Declare whether channels overlap and how shared causes are represented. The “seed” uncertainty belongs to a causal-model family, not merely a numeric coefficient interval.

**Acceptance.** Unit tests catch time-squared mistakes, duplicate exposures and hours-versus-days changes. Simulate two schedules with the same expected total hazard but different concentration in one case or night shift; report maximum/subgroup exposure and tail endpoints in addition to the total. Existing deterministic interlocks remain hard requirements.

<a id="m05"></a>

## M05 — Separate funding capital from the economic PV of care obligations

**Priority/type:** P0 valuation ambiguity with a concrete wrong implementation permitted. **Confidence:** high. **Location:** §20 ADR-TRUST-05, §26.9, Appendix D.1–D.2.

Appendix D.2 defines r as the *distributable corpus investment return* and K=m/(r−g). Section 20 then uses that K as the tail of each perpetual obligation, whereas S discounts at separately registered rates rho=3%,6%,9%. These are different objects. The deterministic capital needed to finance a growing payment stream from a corpus earning r is m/(r−g). The economic PV of that same liability at a valuation discount rate rho is m/(rho−g), under the same discrete annual timing convention. They coincide only with an explicit reason to equate r and rho.

**Counterexample.** With m=$12, g=2%, r=5% and rho=6%, required deterministic funding capital is $400 but the liability PV is $300. Increasing the assumed portfolio return must not mechanically reduce the economic value of an unchanged care obligation.

**Revision.** Introduce separate `FundingCapitalProjection`, `CareLiabilityPV` and `SponsorSupportCashFlows`. Carry investment return, valuation discount curve, distribution restrictions, taxes/fees and inflation as distinct typed inputs. For stochastic portfolios, project permissible distributions and sponsor top-ups jointly; expected returns are not a risk-free funding guarantee. The independent lifetime oracle must reconcile those cash flows with terminal tails under the same discount convention as S.

**Acceptance.** Holding physical care payments fixed while changing portfolio expected return does not change the liability PV merely by changing its discount rate. It can change projected distributions, capital requirements, shortfalls and risk. Test both equality and inequality of r and rho.

<a id="m06"></a>

## M06 — Keep adverse perpetual-care worlds computable as distress analyses

**Priority/type:** P1 confirmed cross-section conflict and ambition expansion. **Confidence:** high. **Location:** §20 ADR-TRUST-05 versus §26.6/26.9 and Appendix D.2.

Section 20 and D.2 call r<=g members “inadmissible”; §26 says they are never dropped and instead yield a registered bound or Unmarkable, which prevents a claim on that support. The latter is the better statement, but these are among the most useful worlds for a cemetery-estate system. An unsustainable self-funding perpetuity under the stationary return/growth rule is a finding about that funding model, not a reason the system cannot analyze rescue plans. It is also distinct from liability PV, which can remain finite when its separate valuation discount rate exceeds cost growth.

**Revision.** Make the world admissible and the unsupported self-sustaining funding-capital result unavailable. Calculate the liability PV separately under its declared valuation assumptions. Produce finite-horizon liquidity/condition paths, earliest support shortfall, bounded lower obligations, and minimum sponsor contribution or revenue covenant required under stated continuation regimes. Test lawful changes to technology, cost growth, endowments, development and support contracts. Never manufacture a finite infinity by a hidden cap; identify precisely which change makes a continuation financially supportable.

**Acceptance.** A distressed r<=g estate remains visible and compares lawful restructuring proposals; no finite self-sustaining corpus under the unchanged return/growth funding rule or “adequate” claim appears. Liability PV may separately be finite when its valuation discount/growth assumptions support it: with next-year cost $12, investment return 1%, growth 2% and liability discount 6%, the unchanged self-funding rule is unsustainable while liability PV is $300. Promotion on an unresolved support remains ineligible, while the decision workbench remains informative.

<a id="m07"></a>

## M07 — Add an economic after-tax objective while retaining the pre-tax invariant assay

**Priority/type:** P1 consequential objective limitation, explicitly intentional in v1. **Confidence:** high. **Location:** §§8.3, 25.3, 26.9, refusal 637.

The pre-tax score is a sensible way to prevent a change of accounting presentation from creating economic value. It is insufficient as the only objective for tax-sensitive capital, trust/insurance, funding, asset disposition and corporate-structure decisions. Genuine tax cash is not an accounting presentation choice. A policy yielding $100 before $40 tax loses to $90 before $10 tax for an owner evaluating after-tax cash, although the current S ranks it first.

**Revision.** Retain `S_pre_tax` as the canonical presentation-invariance assay and add a separate, law-versioned `S_after_tax_cash` for applicable decision tasks. Derive taxes from taxable events and adopted tax-method inputs, never from a report label. Display both, policy differences, and uncertainty in unsettled tax treatment. Keep raw journal/GAAP presentation out of the economic scoring kernel.

**Acceptance.** Reporting-only swaps leave both scores unchanged. A real change in tax liability changes only the appropriate cash-tax path. Unknown treatment yields scenario comparisons, not silently zero taxes.

<a id="m08"></a>

## M08 — Remove the contradictory clipped log score

**Priority/type:** P0 confirmed contradiction. **Confidence:** very high. **Location:** §10.6 versus Appendix D.16.

The core explicitly says log scores never clip and distributions with insufficient minimum mass are refused at registration. D.16 instead specifies `−ln max(p,p_min)`. On unrestricted forecasts that is not proper. With true p=.0001 and floor=.01, reporting q=0 gives expected clipped loss .000460517, while reporting the truth gives .000560512. The forecaster is rewarded for dishonesty.

**Scope of this finding.** Both q=0 and the illustrative true probability are outside the core's admitted minimum-mass domain. This is therefore a contradiction between scorer specifications and a warning against independently reusing the appendix formula on unrestricted inputs, **not an exploit of the correctly enforced core**. If the core's domain restriction is applied everywhere, clipping is redundant and gives identical scores on all admitted distributions. The revision should remove that ambiguity rather than claim an existing exploitable implementation.

**Revision.** Keep the core's admissible-domain rule: score the probability of the *realized outcome* exactly as registered, with no post-resolution clipping. For binary forecasts enforce both p and 1−p bounds if bounded log loss is required. Otherwise use Brier for bounded event comparisons. State that properness is relative to the admitted forecast domain, which can exclude true distributions at its boundary. D.16 must be generated from the same scorer definition.

**Acceptance.** Binary and multi-outcome KATs distinguish probability of event from probability of observed outcome; extreme probabilities are rejected before resolution or score exactly, and the counterexample cannot pass as a proper unrestricted score.

Primary support: Gneiting and Raftery, *Strictly Proper Scoring Rules, Prediction, and Estimation*, [primary source](https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jasa.pdf). The particular clipping counterexample is independently derived.

<a id="m09"></a>

## M09 — Strengthen calibration beyond a random post-shift slot

**Priority/type:** P1 scientific validation gap. **Confidence:** high. **Location:** §7 calibration flags; GATE-CAL-01 in §10.8; Appendix D.16.

The random hidden post-shift slot prevents choosing favourable times after seeing results, but its target is average coverage over periods 13–24. It does not establish recovery speed or conditional calibration. Coverage .4 in the first four post-shift periods and 1.0 in the next eight averages exactly .8 and passes the nominal target while failing the early period where operations may need the forecast most. Uniform marginal PIT likewise does not establish conditional calibration in operational subgroups. A deliberately weak single-posterior foil failing coverage is not sufficient evidence of a useful calibrated competitor.

**Revision.** Keep the hidden-slot assay, then add predeclared early/late windows and decision-relevant regime cells with suitable multiplicity accounting or a vector certificate; include proper-score/width constraints and baseline comparators. Separate `MarginalCoverage`, `ConditionalCoverageOnRegisteredCells`, `Sharpness`, `SkillVsBaseline` and `DecisionValue` fields rather than allowing one Calibrated flag to imply them all. A perfectly useful revision can pass without forcing an arbitrarily selected foil to be bad.

**Acceptance.** The .4/.4/.4/.4/1/1/1/1/1/1/1/1 coverage design is detected as slow adaptation; uniformly huge intervals cannot earn a useful-forecast claim. Preserve the distinction between performance in sealed worlds and live calibration.

Primary support: Gneiting, Balabdaoui and Raftery, *Probabilistic Forecasts, Calibration and Sharpness*, [primary source](https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jrssb.pdf), for the separate concepts; the temporal counterexample is our derivation.

<a id="m10"></a>

## M10 — Make the e-process null and reset discipline executable

**Priority/type:** P1 specification consistency. **Confidence:** high. **Location:** §10.3 ADR-FCST-04/06, §10.6 InvestigationCase, Appendix D.17.

The core correctly demands a conditional null and predictable weights. D.17's shorter phrase “null mean mu_0” can be misimplemented as a marginal mean. If X_t is the same Bernoulli(.2) variable at every time, each marginal mean is .2, yet the lambda=1 wealth becomes 1.8^10 with probability .2: the advertised .05 alarm guarantee does not follow. The negative and positive lambda interval is valid for an equality conditional-mean null; a one-sided mean null also constrains the betting direction. The lifecycle `alarm → ... → Rearmed` needs an explicit error-budget treatment across repeated restarts, channels, authors and investigated hypotheses.

**Revision.** Store a typed `NullContract` with filtration, direction, update block, loss transform and allowed lambda sign. Define whether each sequence's guarantee is per campaign, per alarm episode, per lane lifetime or global. Recalibration and new hypotheses receive registered capital/error allocation; resetting E to 1 cannot silently reset the long-run alarm budget. Keep descriptive CUSUM alarms separate from inferential certificates.

**Acceptance.** The fully dependent Bernoulli example is rejected by a construction whose conditional assumptions it violates; wrong-sign betting for an inequality null is rejected; repeated alarm/rearm simulations report their actual family error measure.

Primary support: Waudby-Smith and Ramdas, *Estimating means of bounded random variables by betting*, [primary source](https://academic.oup.com/jrsssb/article/86/1/1/7043257) , and [primary source](https://arxiv.org/abs/2010.09686) .

<a id="m11"></a>

## M11 — Do not confuse pre-study power with validity of live sequential evidence

**Priority/type:** P1 internal eligibility ambiguity. **Confidence:** high. **Location:** §10 ADR-FCST-05 versus refusal 223, G-FCST, KILL-FCST-1.

ADR-FCST-05 correctly says n_eff plans power and never substitutes for the e-process test. The refusal table nevertheless treats an underpowered lane as a gate error, and KILL-FCST-1 says no lane reaching n_req leaves every real-world claim uncalibrated. A valid e-process can cross its evidential boundary before a planning target based on assumed SD and effect size; insufficient planned power is not invalid type-I error control. Conversely, reaching n_req does not establish calibration.

**Revision.** Separate `ExpectedPower`, `InformationAccrued`, `ValidSequentialEvidence`, `EstimationPrecision` and `CalibrationAssessment`. A minimum precision or exposure requirement can be a product policy, but name its reason. A sequential skill certificate should be controlled by its valid confidence sequence/e-process and explicit representativeness conditions, not an approximate effective sample-size target masquerading as validity.

**Acceptance.** A strong lawful early result and a weak late result receive different evidence states consistent with their actual tests. All reports show actual blocks/epochs; n_eff remains a model-dependent diagnostic, not an observed independent sample count.

<a id="m12"></a>

## M12 — Common suppressed slots remove differential missingness, not selection bias

**Priority/type:** P1 estimand omission. **Confidence:** high. **Location:** §10.4 suppressed outcomes, §10.7 denominators, Appendix D.13.

The statement that a void cannot select between authors because they share slots is too strong. Common masking prevents one author from hiding its own bad forecasts. Suppression is still outcome-dependent: skill measured only where the count is released is a different population estimand, and one author can perform well in high-count cells but badly in exactly the small cells that disappear.

**Revision.** Declare the eligible-public-cell estimand explicitly and provide all fixed denominators. Where terms allow, score coarser unsuppressed aggregates. For unresolved cells give bounded skill differences if the loss and cell interval permit them; otherwise report the unidentifiable part rather than treating it as no selection. Never reconstruct protected counts. Keep revisions and withdrawn data as distinct missingness processes.

**Acceptance.** A synthetic model winning only above the suppression threshold cannot earn an all-county skill statement. Bounds and conditional wording persist when every author shares the same void mask.

<a id="m13"></a>

## M13 — Make real recommendation trials respect interference and carryover

**Priority/type:** P1 causal design gap. **Confidence:** high. **Location:** §9 cluster replicate, §27.9 per-removal sample sizes, §27.19 Shadow matched-block pilots.

The plan correctly treats a gym cluster as a replicate. A real dispatch/roster recommendation changes shared queues, role availability, cooler occupancy and trade capacity for other cases. Case-level random assignment can estimate the effect of offering a recommendation at partial treatment saturation; it does not automatically estimate deployment of the policy across the whole pool. Shared staff can also learn the policy and alter later control decisions.

**Revision.** Each trial names a causal estimand, intervention unit, interference graph and carryover window. Use whole-cluster randomization where enough clusters exist; for a single shared operation, evaluate a justified cluster-period switchback design, with explicit carryover sensitivity and washout only where plausible. Long-lived capital and preneed policies need another design. Analyze by assigned policy, retain human override and capacity spillovers, and report total-system effects including controls affected by treatment.

**Acceptance.** Run a zero-direct-effect but positive-spillover fixture and show that the estimator identifies the specified total/saturation effect, not a fictitious per-case effect. Recompute real trial duration from the actual randomization units; do not reuse 476 independent removals automatically.

Primary sources: Hudgens and Halloran, [primary source](https://pmc.ncbi.nlm.nih.gov/articles/PMC2600548/); Bojinov, Simchi-Levi and Zhao, [primary source](https://arxiv.org/abs/2009.00148) , published [primary source](https://pubsonline.informs.org/doi/abs/10.1287/mnsc.2022.4583) .

<a id="m14"></a>

## M14 — Couple primitive randomness, not policy-dependent outcomes

**Priority/type:** P1 crucial implementation specification. **Confidence:** high. **Location:** §12 ADR-DET-02, §§21.3–21.4, §26.13.

The keyed Philox design is strong. The example classification of “equipment failures” as exogenous needs precision because maintenance, operating hours and load affect failure probabilities. Sharing a random primitive across arms is correct; freezing the realized failure calendar across different maintenance policies would erase the policy's causal benefit. The same issue applies to approval time when packet quality affects review time, cancellations when service quality changes, and customer selection under price changes.

**Revision.** Add a structural noise plan per process. Share U for asset j, component epoch and event index; derive its failure time from the policy-dependent cumulative hazard or physical exposure clock. Separate external common-cause outage shocks from wear failures. Keep event identity stable through rescheduling, repairs and replacement with explicit epoch rules. A CRN promise says shared exogenous innovations, not identical endogenous histories.

**Acceptance.** Identical policies produce identical paths; inserting an unrelated action leaves unrelated innovations unchanged; improving a component hazard changes failure time under the same U; swapping policy arm labels swaps results. Report achieved pairing variance, which is not guaranteed to improve for every coupling.

<a id="m15"></a>

## M15 — Report the factorial interaction in the reserved-content value diagnostic

**Priority/type:** P1 causal attribution ambiguity. **Confidence:** high. **Location:** DECIDE-GYM-VALUE-01 in §26.18, §§1.3, 16.13, 17.8, 23.8.

The proposed four-arm experiment is already the right starting point. Its single ratio `(S_free−S_frozen)/(S_free−S_BL2)` leaves ambiguous which packet arm is used and allocates the content/packet interaction implicitly. Value from changing a tariff may exist only when a prepared packet clears a queue quickly; neither isolated factor deserves all that interaction. Values from separate domains can also overlap.

**Revision.** Name S_00, S_10, S_01, S_11; print both main contrasts and interaction `S_11−S_10−S_01+S_00`. Either keep the joint term explicitly unallocated, consistent with §27.10, or present a clearly conventional Shapley allocation as a sensitivity. Use the same information boundary, optimization budget and feasible action set in the compared arms; distinguish a full-information upper bound from an implementable policy. Use ratio uncertainty or set-valued results when the denominator is near zero. Aggregate domains through one whole-chain experiment, not by adding overlapping standalone percentages.

**Acceptance.** A pure synergy toy where only S_11 gains cannot be described as a uniquely identified share attributable to reserved content. The final product framing is based on intervals and interaction exposure, not a noisy point estimate crossing 50%.

<a id="m16"></a>

## M16 — Replace rank-only surrogate admission with decision regret and critical-tail tests

**Priority/type:** P1 validation gap. **Confidence:** very high. **Location:** §26.14, GATE-GYM-INTERACT-01, RISK-22; related DECIDE-PN-01.

A surrogate can preserve virtually every rank and still reverse the chosen action. Swapping only the top two of 100 alternatives preserves **99.9798%** of pairwise orderings and yields Spearman rho **.999988**, but chooses the wrong optimum; the value gap can be material. Ninety percent pair agreement is much weaker. Reporting tail disagreements is useful but does not prevent certifying a policy whose failures occur precisely in the rare capacity or obligation cases that matter. The same caution applies to interpreting a low fraction of ANOVA sum of squares as low decision interaction: globally small variation can dominate a near-tied optimum.

**Revision.** Keep rank diagnostics, then add top-choice regret against the full rung, feasible-set agreement, worst registered stress-cell regret, endpoint errors and conservative constraint-preservation requirements. Recheck the actual selected candidate on the full rung before whole-company certification. Use adaptive full-fidelity allocation to close uncertain decision boundaries, which can be more efficient than uniformly increasing fidelity.

**Acceptance.** The top-two swap fails whenever its regret exceeds the declared materiality; a surrogate cannot hide every critical-tail reversal inside a permitted average error fraction.

<a id="m17"></a>

## M17 — Add bounded strategic live-agent confirmation

**Priority/type:** P1 ambition-increasing feature. **Confidence:** high as design rationale; empirical value remains a test. **Location:** §§26.2, 26.10, 26.14, DECIDE-GYM-03.

Rejecting event-by-event LLM execution is sensible. The estimated 4.7e5–1.4e6 calls do not establish that every useful live-agent policy costs that much: a reasoning agent need not act at every DES transition. The current Conversation lane tests template/slot routing only. Compiled artifacts therefore leave an evidence gap around the agent's actual strategic reasoning, novel evidence interpretation and plan revision, precisely where the plan locates large enterprise value.

**Revision.** Keep the deterministic compiled lane and add a strategic lane: a compiled executor handles routine event scheduling; a frozen model/system/tool configuration is called only at registered decision events or bounded review epochs, with a declared call/token budget. The sealer gives permitted observations, records exact observation/action bytes, enforces the same typed action kernel, and treats the model's stochasticity as part of the evaluated policy distribution. Use repeated independent agent runs and environment seeds. Replay the action tape to diagnose environment correctness without pretending the model is bitwise reproducible. An experimental shadow orchestrator can operate inside this lane before any real execution authority opens.

**Acceptance.** Compare compiled-only, strategic-live and documented human/reference arms under matched information, compute and review budgets. Measure incremental net value per expensive agent call, generalization to new legal/economic scenarios, and authority load. This is a new evidence lane, not an exception that allows LLM output to mint reserved acts.

<a id="m18"></a>

## M18 — Supply the protocol that makes cross-cell atomicity true

**Priority/type:** P1 protocol-composition specification gap, not a demonstrated implementation bug. **Confidence:** high. **Location:** §§12.3–12.5, 16.4/16.10, 27.11.

A dependency-closed anchor ensures readers have dependencies and a durable home record can make one operation's effects visible together. One fenced writer per cell alone does not enforce serializable validation across different cells. The plan promises atomic reservation of all resources and ancestor exposures and rechecks requirements at one cut, but does not say who serializes a custody update, role-licence update, resource reservation and budget debit that touch different home cells. Two operations can each read a valid old cut and write different cells, producing write skew while every cell's chain remains valid.

**Existing safeguards explicitly acknowledged.** Section 12 already supplies the home-cell authority record, fenced writer and dependency-closed anchors. Section 16 explicitly uses **one shared reservation register**, stale-snapshot refusal and all-or-none reservation bundles. Section 26 defines an atomic tick, and §27 serializes dispatch claim/revoke/expiry and requires atomic resource/ancestor reservations. The simple two-reservations-on-one-capacity problem is already addressed conceptually and by a gate. The missing detail is the concrete protocol that composes these requirements across independently written custody, licence, resource and effect state; it may be as simple as documenting that all critical mutations pass through one commit sequencer. Do not present this as absence of atomicity safeguards or an actual reproduced race.

**Revision.** Choose and document the linearization protocol before freezing formats: e.g. one world/tenant commit sequencer with an atomic operation journal, validating the entire read-version vector and invariant scopes; or a specific cross-cell prepare/commit protocol with canonical lock ordering and recovery. Name the authority for global corporate budgets spanning tenants/world partitions. Make projection lag and independent cell publication subordinate to the committed operation's visibility, not an informal dependency convention.

**Acceptance.** In addition to same-cell “two 70-unit reservations on 100” tests, race transactions whose writes live in different cells but whose invariant depends on both; race licence revocation and disposition commit; crash between decision and publication; ensure only a serializable outcome is acknowledged. Existing no-duplicate-send and committed-prefix corruption tests should remain.

Primary technical support for the distinction, not a recommendation to adopt PostgreSQL: official transaction-isolation documentation [primary source](https://www.postgresql.org/docs/15/transaction-iso.html)  and write-skew examples [primary source](https://wiki.postgresql.org/wiki/SSI) .

<a id="m19"></a>

## M19 — Treat persistent pseudonymous event metadata as potentially personal information

**Priority/type:** P0 overclaim/retention design gap. **Confidence:** high. **Location:** §12 ADR-LEDGER-06/INV-LEDGER-5; §§9, 15, 27.4; Appendix F.4.

The erasable tenant vault is good design. “Personal data never enters the hash chain” is nevertheless too strong: stable decedent keys, HumanId, role, site, exact occurrence time, consent events, rare dispositions and contract events can identify or reveal information about a person when combined with other data. A persistent pseudonym is not proof of anonymization. Deleting a document encryption key does not erase every identifying fact in the event graph or every exported/reconstructed association.

**Existing safeguards explicitly acknowledged.** The plan already provides purpose-bound labels, tenant segregation, vault-erasure tests, OPEN-LEDGER-2 on retention and erasure, OPEN-PRIV-1's privacy audit, and a fail-closed bar on real tenant data until those matters close. This finding does **not** say privacy, retention or erasure work is absent, and it identifies no current data disclosure. The narrow repair is to distinguish the implemented exclusion of direct identifiers from the broader legal/technical claim of no personal information, then include pseudonymous metadata in the already planned assessment.

**Revision.** Replace the absolute claim with a field-level minimization and retention contract: direct identifiers in the vault; necessary pseudonymous operational metadata under protected labels, purpose and retention policy; genuinely anonymized aggregates only after an explicit re-identification assessment. Consider erasable encrypted event payloads with minimal opaque immutable commitments where legal retention permits it. Track erasure as a closure over ciphertexts, key wrappers, replicas, caches, exports and downstream materialized views, including authorized retention exceptions. Preserve audit proof of an erasure event without retaining the identifying content merely to prove it existed.

**Acceptance.** Red-team re-identification using released obituaries, unique times and small sites; erase a test subject, restore an old backup and verify tombstones prevent resurrection; separately check audit records that legitimately must be retained. The recovery protocol is covered by the substrate review.

Primary source: Canada's OPC interpretation bulletin states that de-identified data is not anonymous if there is a serious possibility of linkage, [primary source](https://www.priv.gc.ca/en/privacy-topics/privacy-laws-in-canada/the-personal-information-protection-and-electronic-documents-act-pipeda/pipeda-compliance-help/pipeda-interpretation-bulletins/interpretations_02/). Applicability and retention duties still require the plan's jurisdiction-specific work; the architectural point does not assume a universal erasure right.

<a id="m20"></a>

## M20 — Bound timing disclosure rather than claiming coarse status reveals nothing

**Priority/type:** P1 security specification overstatement. **Confidence:** high. **Location:** §26.13 budgets, GATE-SEAL-01; §28.7 jobs.

The plan already includes timing attacks in GATE-SEAL-01, which is valuable. The claim that `queued/running/done` progress reveals nothing world-specific is not justified merely by coarsening status. Time to completion, reported wall-clock duration, policy-dependent interpreter work, faults and output size can correlate with a sealed horizon or world family. Costing a quote at H_max is not the same as equalizing the observable work path. Fresh cohorts prevent some reuse attacks but not learning persistent sealed-class parameters.

**Revision.** Define the sealer leakage threat model and permitted observables. Ensure estimates are based on public worst-case work, not a sampled hidden cohort. Quantize/pad release timing where needed, bound status polling, normalize error paths, prevent artifact-controlled early exits from disclosing hidden values, and rotate sealed challenge families on an evidence-based budget. Do not promise absolute noninterference if the deployed architecture only tests a bounded channel.

**Acceptance.** A malicious artifact attempts to encode a protected branch into runtime or failure status; held-out attackers cannot recover the named secret above a preregistered advantage threshold within the allowed observation budget. This is distinct from ordinary filesystem isolation.

<a id="m21"></a>

## M21 — Repair the HumanAct subject algebra before schema freeze

**Priority/type:** P0 confirmed type/schema conflict. **Confidence:** very high. **Location:** §15.4 ActRecord, §27.4 HumanAct, §27.7 registry, Appendix J.4.

`HumanAct.subject` is a `CaseId`, yet the registry includes price-list publication, trust policy, trust distribution, posting manifests, capital approval, cemetery-right transfer and other acts that are not case-scoped. Appendix J.4 silently broadens the subject to “CaseId (or contract, space, trust id)”. Implementers will otherwise introduce a dummy case, raw string or unchecked escape hatch that defeats the intended typed boundaries.

**Existing safeguards explicitly acknowledged.** Appendix J already recognizes non-case subjects; the revision must promote that recognition into the normative `HumanAct`, `ActRecord` and `ActPacket` type definitions. Section 27.7 also explicitly rechecks act row, exact role, scope, world, edition, digest and occurrence. Thus this is a type/schema reconciliation problem, **not** a claim that an arbitrary performed token bypasses the existing runtime act checks.

**Revision.** Use a discriminated `ActSubject`/associated subject type: Case, DispositionBatch where lawful, Contract, Space/Right, TrustInstrument, PostingManifest, PriceList, ConsumerDocument, PolicyObject, CapitalDecision. The act registry defines admissible subject kind and cardinality, world/tenant scope, and the digest to which each phase binds. Preserve phase typing and separately validate act kind, subject, occurrence and edition.

**Acceptance.** A correctly performed PostingApproved cannot satisfy a DispositionReleased slot; a trust act cannot bind a different instrument; a manifest that legitimately spans multiple summaries carries one typed subject and its exact member set. No dummy CaseId is needed.

**Related act-kind repair (see D21):** §15.4 line 2132 defines `Storage::Embalmed { act: PerformedActRef /* EmbalmingAuthorization row */ }`. The general authorization/performance phase distinction is already present, but performing an act named EmbalmingAuthorization is semantically ambiguous: a completed consent/authorization is not evidence that the physical procedure occurred. The registry should either explicitly define a multistage embalming-procedure act with typed consent and physical-performance phases, or use separate `EmbalmingConsentRecorded`/`AuthorizationVerified` and `EmbalmingPerformed` kinds. Only the physical-performance record may discharge a preservation clock. A generic performed phase alone is insufficient; validate act kind as well as phase.

The existing family/authorized-agent-to-embalmer row may already intend this complete multistage procedure. Accordingly, state this as a naming/payload semantics repair, not as a proved ability to discharge a clock with consent alone.

<a id="m22"></a>

## M22 — Reconcile envelope cardinality, exit schema and byte limits

**Priority/type:** P1 confirmed protocol inconsistencies. **Confidence:** very high. **Location:** §§28.7, 28.11; Appendix H.2.

There are three implementability conflicts. (1) INV-SURF-3 says exactly one envelope per invocation; batches emit one per item plus a summary. (2) H.2 allows exits only from refusal families plus {0,4}, but `Unknown` is a non-refusal state that must produce exit 9. (3) Under the 32,768-byte cap, refusal, holds and deadlines “stay whole”; an arbitrarily large batch/case view can have more protected fields than fit. These are not security features if clients must guess which instruction wins.

**Revision.** Define `SingleEnvelope` versus a framed `BatchStream` with item envelopes, terminal summary, item occurrence keys and reconnect semantics. Add outcome exits separately from refusal exits. Limit protected top-level fields per envelope with a typed required continuation handle; ensure truncation never hides the fact that urgent items remain. A batch summary can report separate maximal safety/error and unknown-outcome statuses rather than force a single misleading total order.

**Acceptance.** Test an interrupted batch, mixed Unknown and hard-refusal items, and more than 32 KiB of deadlines/interlocks. Every client can discover all omitted required items and distinguish an incomplete stream from a completed one.

<a id="m23"></a>

## M23 — Complete the numerical canonicalization contract before hand-written formats freeze

**Priority/type:** P1 specification gap. **Confidence:** high. **Location:** §§7.4, 8.4, 12.3–12.4; Appendix H.1/H.15.

The plan rightly hashes full claims, uses exact money, checks temporal arithmetic and pins deterministic math. It does not yet state how f64-bearing distributions/intervals represent NaN, infinities, negative zero, noncanonical quantile ordering, subnormal behaviour, or values exceeding registered support. Hashing a body is not a semantic canonicalizer. `Unmarkable` should be a typed state, never an IEEE infinity that can silently slip through a comparison. Cross-language registry serialization of i128 money also needs a declared encoding rather than an implementation-dependent TOML integer assumption.

**Revision.** Add a scalar wire contract: finite model numerics unless a typed bound explicitly denotes infinity; reject NaN; canonicalize or reject −0 according to the quantity semantics; validate ordered/proper distributions and quantiles; specify round-trip hexadecimal/binary float encoding inside canonical bodies; exact decimal strings for arbitrary i128 registry quantities; checked overflow and bounded allocation in decoders. Clarify that “no float enters a digest” in INV-TIME-1 means no floating timestamp arithmetic, since model claims legitimately contain canonical floating representations.

**Acceptance.** Golden cross-ISA and cross-decoder fixtures cover every exceptional scalar and semantically equivalent representation; malformed bounds cannot become `Met` because a NaN comparison returned false on the wrong branch.

<a id="m24"></a>

## M24 — Add a real causal-evidence contract instead of forcing every intervention effect into Sim

**Priority/type:** P2 ambition/epistemic architecture improvement. **Confidence:** high as conceptual distinction. **Location:** §7.4 Counterfactual restriction, §27.19 real randomized recommendation pilot.

The statement that a Counterfactual has a value only as a CRN-paired sealed branch is defensible for an individual's unobserved alternate trajectory. It should not prevent estimates of population average treatment effects from an actual randomized recommendation pilot. Those are not directly observed alternate lives, but neither are they merely elicited guesses. The plan already authorizes such pilots, so its claim algebra should have an explicit home for their causal estimands.

**Revision.** Add `InterventionalEstimand` metadata, or a rigorously specified World claim type for an effect estimate: treatment policy, population, assignment mechanism, interference mapping, potential-outcome target, identification assumptions and estimator. Keep individual counterfactual claims restricted. Distinguish model-dependent simulation effects, experimentally identified ITT effects and transported effects to another support.

**Acceptance.** An eligible randomized pilot can produce a qualified causal effect claim with a valid CI; an observational comparison cannot impersonate it merely by reusing the representation. A claim transported to another market or operating regime is explicitly conditional.

<a id="m25"></a>

## M25 — Turn observational equivalence into an active model-discrimination engine

**Priority/type:** P2 ambitious feature that extends existing misspecification families and EVOI. **Confidence:** high as opportunity, untested value. **Location:** §§7.3, 10.3, 26.6, GATE-GYM-COURT-01.

The disclosure court admits members by matching public bands and the gym already includes misspecification families. Matching a few public aggregate moments cannot identify local dynamics or intervention response. Many worlds can match annual cases, backlog/revenue and trust shares while implying opposite decisions under pooling, pricing or investment.

**Revision.** Maintain an explicit set of observationally admissible model families. Search within it for models that reverse the proposed decision, then identify the cheapest lawful measurement or experiment that separates them. A DecisionCard should show whether its ranking is identified by available evidence, robust across the admitted set, or flips only under a specified unresolved mechanism. Add adversarial model generation, constrained by public and tenant evidence, rather than only a hand-selected challenge list. Keep permanent safety/outage classes even when prediction scores improve elsewhere.

**Acceptance.** Two models with identical published totals but different bunching/hold-time dependence produce a visible ranking ambiguity and a specific proposed discriminator. A prediction lane cannot prune a decision-relevant failure mechanism merely because that mechanism has no identifiable signal in its resolver.

## Compact consistency corrections to bundle with the larger revisions

- Appendix D.9 still uses the retired `Compliant` outcome even though §§7/11 explicitly replace it with `Met/NotMet/Indeterminate`. Generate the appendix from the canonical enum so the invalid name does not return.
- GATE-GYM-MACHINERY-01 says “rejection” CP bound on planted-null requests. If null is “no improvement”, the controlled error is **false promotion/rejection of the null**, not rejection of a submitted candidate. Name the event and denominator in its schema.
- H.4 says authorizer, performer and observer are “never one person in all three”, whereas the core distinguishes roles and requires distinct HumanIds only where a rule calls for separation of duties. Encode per-act `distinct_person_groups`; do not infer a universal three-person staffing rule from different phase types.
- GATE-GYM-MARK-01's relative tolerance is undefined for a zero-valued truth term. Use `abs_error <= abs_tol + rel_tol*abs(reference)` with currency/rounding-aware absolute tolerance. The current explicit mention of zero-valued terms makes this necessary before implementation.

# Part IV — Substrate, data, physics and accounting integration

## Executive assessment

The plan has unusually good architectural instincts: Cx-free deterministic kernels; actual named runtime work rather than decorative dependencies; satellite processes for incompatible dependency closures; explicit uncertainty and no-authority semantics for physics/media outputs; reviewed accounting outboxes with stable identities; source vintages and lane restrictions; and precise, inspectable refusal states. These should remain. The strongest revisions concern the contracts that connect those pieces. Some are exact defects (surface hash omits axes; conflicting KernelCtl definitions). Others are missing composition, operational or statistical contracts that must be supplied before the claimed outcomes follow.

The correct ambition increase is to turn the plan's boundaries into reusable, independently checkable contracts across the suite, while making the national twin progressively more informative through permissioned operational evidence, measured physical models and decision-directed data collection. That improves the project's distinctive value without weakening its epistemic discipline.

## GitHub findings and reproducible evidence

### Source inspection and observed revisions

The following current heads were obtained through the GitHub connector; important files were fetched as source, not inferred from project descriptions. “Current” means observed on this review date, not a promise the branch remains there.

| Project | Observed head | Source inspected and conclusion |
|---|---|---|
| asupersync | `f6389e8fbe5fd755164860d2463d8d7a99b902d4` | Also inspected the plan's `v0.7.0` tag. `Cargo.toml`, `src/lib.rs`, real `src/cx/cx.rs`, and `src/lab/runtime.rs`. The slim feature and lab-test caveats in §29 are substantially correct. The source's `is_quiescent` requires state quiescence, an empty spawn mailbox and no pending obligation posts. |
| frankensqlite | `e3a95b0abae4e2acce0a7672cec1208bbe70e0ea` | `Cargo.toml` explicitly distinguishes current main using asupersync 0.7 from published fsqlite 0.5.1 using 0.6.2. The unchanged package version on main is explicitly not a published runtime migration. Preserve the distinction. |
| frankensim | `db95cb1ebe85185c152da2b4fe60094a82100f46` | Workspace manifest, toolchain, `crates/fs-cli/src/system_command.rs`, actual `crates/fs-rand/src/philox.rs`. System scenes explicitly distinguish numerical ledger behavior from physical validation. Philox is a pure integer 128-bit-counter/64-bit-key function with scalar/batched paths. |
| franken_accounting | `f32c64a610fc1a3ab19f950d4f98057927ee29f9` | Workspace manifest, `crates/fa-model/src/ids.rs`, `registries/exit_codes.toml`, and `registries/verbs.toml`. Principal scope really participates in entry identity. Exit table and reviewed-plan semantics broadly support the plan. Current source additionally has an explicit atomic reversal/replacement route and a separate common intent-outcome identity. |
| franken_mining | `75d00217decca08ba9d0e71ea8013404cec1b496` | Manifest and `crates/fmine-runtime/src/region.rs`. The latter explicitly says it is the compile-time half and that its region declarations do not run, supervise or cancel anything. This supports the plan's concern about runtime integration without proving its historical LOC or build claims. |
| doodlestein_self_releaser (`dsr`) | `e8c45e1f9868736cc862c7914b4105d62b09e773` | README source. Direct local build/release, local `act`, and native SSH builders are documented; the README explicitly calls it a fallback rather than a complete CI/CD replacement. Treat broader CI orchestration as a capability to establish. |

Specific sources:

- [asupersync v0.7.0 manifest](https://github.com/Dicklesworthstone/asupersync/blob/v0.7.0/Cargo.toml)
- [asupersync v0.7.0 Cx implementation](https://github.com/Dicklesworthstone/asupersync/blob/v0.7.0/src/cx/cx.rs): actual struct at approximately 433; budget at 2686; cancellation at 2834. It holds shared inner/capability/handle state; it is not merely a marker type.
- [asupersync v0.7.0 lab runtime](https://github.com/Dicklesworthstone/asupersync/blob/v0.7.0/src/lab/runtime.rs)
- [asupersync current fixed-head lab runtime](https://github.com/Dicklesworthstone/asupersync/blob/f6389e8fbe5fd755164860d2463d8d7a99b902d4/src/lab/runtime.rs)
- [FrankenSQLite fixed-head manifest](https://github.com/Dicklesworthstone/frankensqlite/blob/e3a95b0abae4e2acce0a7672cec1208bbe70e0ea/Cargo.toml), particularly its asupersync comment and declaration around 204–218.
- [FrankenSim fixed-head scene source](https://github.com/Dicklesworthstone/frankensim/blob/db95cb1ebe85185c152da2b4fe60094a82100f46/crates/fs-cli/src/system_command.rs)
- [FrankenSim fixed-head Philox implementation](https://github.com/Dicklesworthstone/frankensim/blob/db95cb1ebe85185c152da2b4fe60094a82100f46/crates/fs-rand/src/philox.rs)
- [FA fixed-head identity source](https://github.com/Dicklesworthstone/franken_accounting/blob/f32c64a610fc1a3ab19f950d4f98057927ee29f9/crates/fa-model/src/ids.rs)
- [FA fixed-head command contract](https://github.com/Dicklesworthstone/franken_accounting/blob/f32c64a610fc1a3ab19f950d4f98057927ee29f9/registries/verbs.toml)
- [Mining fixed-head runtime region source](https://github.com/Dicklesworthstone/franken_mining/blob/75d00217decca08ba9d0e71ea8013404cec1b496/crates/fmine-runtime/src/region.rs)
- [dsr fixed-head README](https://github.com/Dicklesworthstone/doodlestein_self_releaser/blob/e8c45e1f9868736cc862c7914b4105d62b09e773/README.md)

<a id="s01"></a>

### S01 — Archive reproducible source and dependency closures

**High confidence; reproducibility gap; §§29.5, 30.7, 31, 33.** The connector returned “No commit found for ref” for `frankensim@09fa00f3ff` and `franken_accounting@a9b50b3e` while their repositories and current source were accessible. This does not establish that those revisions never existed: they may be local, unpushed, rewritten, inaccessible or otherwise outside the remote's visible history. It does mean I could not independently verify their exact interfaces, lifted bytes, line counts or build closure. Current head is informative but is not a substitute for the pinned evidence.

**Revision.** Store full 40-character commit IDs and a source-availability receipt for every Git pin. Archive the entire dependency closure required to reproduce a binary, including path-based sibling trees, Cargo.lock, toolchain, target, features, build scripts, environment constraints and license digests. A binary's record should bind source-tree digest, dependency-closure digest, command/environment digest and output digest. Admission requires retrieving the archived bytes on a clean machine, rather than merely finding a short commit string or copying a locally built binary. Preserve the plan's distinct source/published-release provenance.

**Why right.** A content-addressed output provides integrity of the output received, not the ability to reproduce it or audit its source. The plan already identifies the FrankenSim path-manifest problem; this proposal supplies its concrete artifact and acceptance contract. Test by reconstructing an admitted artifact without the developer's sibling directories or working tree.

## Semantic and integration revisions

<a id="s02"></a>

### S02 — Hash the full semantics of a physics surface

**Exact artifact-identity defect; high confidence; §31.8, FMT-SURF-1.** `SurfaceArtifact` contains `header`, `axes`, `values`, and `digest`, but its digest is defined as BLAKE3(canonical header || 0x00 || LE values). The axes are omitted. The same values can therefore be mapped to different temperatures, masses, idle gaps or coordinate ordering under an unchanged `SurfaceArtifact.digest`. The broader CAS/crossing digest can still protect the complete encoded bytes; this is not a demonstrated bypass of that outer integrity check. The defect is that the separately defined surface identity is incomplete, and references that use that identity alone cannot distinguish these functions. No specified invariant requires axes to be rederived and checked against a header input.

**Revision.** Hash a domain-separated, versioned canonical encoding of the complete artifact excluding only the digest field: header; named input/output axes; coordinate arrays; units and unit basis; shape and strides/order; interpolation/extrapolation policy; output schema; values; validity/missingness mask; and calibration references. Reject nonfinite values unless an explicit canonical representation is supported; do not use NaN as an informal unknown. Use length prefixes or a proven self-delimiting encoding rather than assuming one delimiter disambiguates arbitrary inputs.

**Acceptance.** Holding `values` fixed, mutate one coordinate, unit, axis name/order, shape, interpolation rule or mask bit. Every semantic mutation must change the artifact digest and invalidate the prior certificate. An unsupported mutation must refuse decoding. Round trips must preserve the canonical byte representation.

<a id="s03"></a>

### S03 — Give one kernel context one authoritative definition

**Exact internal inconsistency; high confidence; §§12.4 and 29.6.** §12.4 defines `KernelCtl.now: DcInstant` and includes `determinism: DeterminismClass`. §29.6 defines `now: CivilInstant` and omits determinism. They both claim to define the sole context a kernel receives. This is not just cosmetic because time semantics and determinism class determine certificate interpretation.

**Revision.** Establish one normative schema in `fdcare-core::kernelctl`, with one unambiguous choice of instant type and determinism ownership; generate both document snippets from it. If determinism is derived from a registered kernel rather than caller supplied, represent that explicitly instead of retaining a caller-set field. Compile representative examples and add a documentation-schema drift gate. This is a small repair that prevents expensive divergent implementations.

<a id="s04"></a>

### S04 — Separate physical sites from organizations in entity resolution

**Subject-type ambiguity in the matching contract; high confidence; §§9, 13.4, 32.3 ADR-DATA-05.** The cascade `state_licence -> EIN/CRA_BN -> FRS -> GNIS/NSD` makes every match a `SameAs{a:SiteId,b:SiteId}` claim. An EIN identifies a business entity, not a unique geographic site; the IRS explicitly documents one employer number for multiple businesses. A chain can operate several funeral homes and a crematory under one entity. The plan already has OperatorIds/OperatorEdges, requires recorded reversible merges, and permits agents only to propose matches. Those are real safeguards: it would overstate the text to claim that agents automatically merge every equal-EIN pair. The unresolved error is the cascade's unqualified subject typing and its missing prohibition against treating an organization match as a site-identity match.

**Revision.** Introduce scoped `ExternalIdentifier{issuer, namespace, subject_kind, value, valid_from, valid_to}` and distinct relations `SameSite`, `SameLegalEntity`, `OperatesAt`, `CoLocatedWith`, `SuccessorTo`, and `PermitAppliesTo`. Keep a physical site's identity stable across operator changes. Use EIN/BN to resolve organizations, then establish their site relationships; never let it alone merge SiteIds. Scope each deterministic license match to its issuing jurisdiction, license class and subject kind. Keep the existing `OperatorEdge` and make it the destination of organization matches.

**Acceptance.** One entity with five locations remains five SiteIds and one organization; one location with funeral and crematory licenses preserves both capabilities; ownership transfer preserves the place; a reused/reissued identifier does not collapse time-separated subjects. Publish precision separately for identity and relation types.

**Primary sources.** [IRS valid EINs](https://www.irs.gov/businesses/small-businesses-self-employed/valid-eins); [IRS Publication 4485](https://www.irs.gov/pub/irs-pdf/p4485.pdf).

<a id="s05"></a>

### S05 — Encode rights as a product, not one mutually exclusive lane

**Incomplete rights encoding and join semantics; high confidence; §32.3, §32.4, INV-DATA-1, App F.2/F.4.** Every artifact must carry exactly one `LicenceLane`, yet natural-person IL rows must be `InternalT2` and retain ODbL obligations. The §7 product label already represents sensitivity separately, NL-14 forbids license declassification, and source terms/provenance can preserve the underlying obligations. It would therefore overstate the finding to say retaining both restrictions is logically impossible or privacy labels are absent. The specified enum, SourceManifest and lane-sink matrix nevertheless have no explicit composite obligation representation or join rule for Internal×ODbL: enforcement depends on an unstated source-provenance lookup/exception. That is the contract gap to close, including for derived moments allowed out of InternalT2 under INV-DATA-5.

**Revision.** Use orthogonal fields: confidentiality; tenant/compartment scope; `BTreeSet<LicenseObligation>` with source-specific attribution; allowed purposes; storage/export rights; retention rules; provenance. The join of input confidentiality and obligations must never weaken them, and permitted purposes intersect. A physical storage lane can still be derived from this label. `Excluded` should be a policy disposition, not a mutually exclusive license. Natural-person IL data can then be internal, tenant/subject restricted where relevant, and ODbL simultaneously.

**Acceptance.** Cross all combinations already appearing in the source catalog, including Internal×ODbL and restricted-purpose×share-alike. The correct allowed sinks must be computed; removing one component must fail. Extend the existing lane gate rather than replacing it with an unstructured exception list.

<a id="s06"></a>

### S06 — Opaque IDs do not prove ODbL independence

**Unsupported compliance inference; high confidence on the design gap, actual legal result depends on transformations; §§13.3, 32.3, App F.2.** Separate directories and the absence of `osm_id` are useful engineering controls. They are not by themselves sufficient to establish a Collective Database. A core value or membership set can depend on OSM even if its identifier is opaque: for example, filling missing cemetery coordinates from OSM, or building a “non-OSM cemeteries” layer by subtracting OSM matches. The OSM horizontal-layer guidance uses a cemetery example directly relevant here. Also, public use of certain Produced Works from a Derivative Database can trigger the license's offer obligations; App F.2's sole trigger of database distribution is incomplete.

**Revision.** Track transformation-level dependencies and independence proofs, including selection, deduplication, entity matching, coordinate corrections and routing outputs. Define which exports are databases, derivative databases, collective databases or produced works based on source lineage and use. Require a dated policy ruling for uncertain cases. Provide a first-class, useful ODbL release bundle with attribution and the required database/alteration access, so share-alike is an enabled product route rather than only a quarantine concern.

**Acceptance.** Two stores with opaque join keys must still reject an incorrectly untagged core layer if its selection or values were derived from OSM. A public map produced from the derivative lane must receive the corresponding notice and access treatment. Independent public-domain records remain independently usable if their provenance supports that conclusion.

**Primary sources.** [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/) definitions and §§4.4/4.6; [OSMF horizontal map layers guidance](https://osmfoundation.org/wiki/License/Community_Guidelines/Horizontal_Map_Layers_-_Guideline); [OSMF Collective Database guidance](https://osmfoundation.org/wiki/Licence/Community_Guidelines/Collective_Database_Guideline_Guideline).

<a id="s07"></a>

### S07 — Correct Overture's theme-level license classification

**Factual correction; high confidence; §32.3 and App F.2.** “Overture non-places themes” is too broad as an ODbL category. Overture's current attribution documentation lists Addresses under permissive per-source terms, while Base, Buildings, Divisions and Transportation are ODbL. Places itself can carry multiple permissive licenses.

**Revision.** Register theme×source×region×release terms, with a default refusal for unrecognized changes, instead of a Places/non-Places binary rule. The existing terms digest and drift hold remain useful. This makes more legally reusable address data available and avoids both overrestriction and incorrect attribution.

**Source.** [Overture attribution](https://docs.overturemaps.org/attribution/) and [Places guide](https://docs.overturemaps.org/guides/places/).

<a id="s08"></a>

### S08 — Define the statistical job of conformal calibration precisely

**Methodological error/omission; high confidence; §§31.3, 31.7–31.8 and OPEN-FSIM-3.** “Without [the worker] FDC fits surfaces by split conformal” assigns conformal prediction a job it does not perform. It calibrates prediction sets around an existing predictor using reference outcomes; it does not supply missing physics or physical truth. The 36 grid runs plus six held-out runs also leave calibration roles and target coverage undefined. If six are the calibration set, a standard deterministic split-conformal 95% interval has infinite radius because `ceil((6+1)*0.95)=7>6`; its largest finite order statistic gives 6/7 rank coverage in the continuous-score exchangeable setting. If the six are final validation, the separate calibration set is unspecified. The plan does not explicitly promise 95% for these surfaces, so this should be described as a missing contract, not a fabricated broken 95% promise.

**Revision.** State separately: source predictor/model; training/fit design; calibration population and independent split; target coverage; score; finite-sample correction; and final validation. Separate interpolation error against a reference solver from real-world model discrepancy, population variation and sensor noise. A fixed DOE grid is useful numerical evidence but is not automatically exchangeable with adaptively selected deployment queries. For hours-to-bound and thermal safety planning, choose a trajectory-level or decision-functional score and explicitly state whether coverage is marginal, per regime or simultaneous. Conformal coverage against a simulator remains a statement about that simulator.

**Acceptance.** The implementation must return the unbounded/insufficient-calibration state for six calibration residuals at 95%, never silently clamp the quantile to the observed maximum. At least 19 calibration observations are necessary for a finite conventional 95% quantile, but this is only a theoretical minimum, not a recommended sample size for reliable regime-specific performance. Calibration provenance must identify its reference outcomes and assumption checks.

**Source.** [Angelopoulos and Bates, A Gentle Introduction to Conformal Prediction](https://arxiv.org/html/2107.07511v6), Appendix D explicitly gives the infinite-quantile case. The arithmetic here is a direct derivation, not a claimed study result.

<a id="s09"></a>

### S09 — Establish when a lumped thermal model may predict core temperature

**Model adequacy gap; high confidence as a required check, no claim the model must fail everywhere; §31.7.** A single lumped heat capacity plus wrap/tray/air conductance predicts one body temperature. Calling it “core temperature” presumes internal spatial gradients can be ignored over the operating range. The plan does not state that assumption's validity test. Body mass/composition, geometry, wrapping, placement, door cycling and initial conditions can affect it. Existing NoRegulatoryCertification and sensor-proof restrictions are correct and should remain.

**Revision.** Bind the thermal model to an explicit adequacy envelope, with a geometry/conductance timescale check and comparison against measured curves or a spatial/multinode reference. Where unsupported, implement core/shell or a bounded higher-fidelity surrogate. Keep cooler air, surface and core as separate measurands. Each law's threshold must bind the required measurand and measurement location, rather than being fed to whichever thermal output is convenient. Store initial-condition uncertainty and common-mode power/refrigeration failures.

**Acceptance.** Two states with the same mean body temperature but different initial core/shell distributions must not receive falsely identical confident core forecasts. Door-failure trajectories and pull-down cases near the card boundary must preserve Indeterminate tails. Validate timing-to-bound, not only kWh or average temperature.

<a id="s10"></a>

### S10 — Make correction generations correspond to real accounting corrections

**High-impact underspecified protocol; high confidence; §§25.3–25.6 and 33.5–33.6.** The plan says a reviewed correction advances the generation and marks the predecessor `Superseded`, but does not specify how the already-committed FA economic legs are reversed or adjusted. In a counterexample implementation, replacing a 100-unit summary with an 80-unit summary by posting the latter under a new key yields 180, not 80. This is not a claim that the plan explicitly orders that incorrect implementation: `PostingIntent.legs`, reviewed generation>0 exceptions and approved Adjusting entries could accommodate a correct delta. FDC's slot state nevertheless cannot erase an immutable FA entry, and “the same event cannot enter two active summaries” does not supply the missing accounting algebra or predecessor binding.

**Revision.** Add an explicit `CorrectionIntent` or equivalent normative correction contract that binds the committed predecessor entry/outcome, old and revised economic event sets, correction reason, effective/knowledge dates, period treatment, and either an exact −old+new atomic pair or a governed delta. A delta could use the existing reviewed `post` route; choosing FA's native replacement route instead requires an additional typed planning command and its outcome-aware reconciliation. Preserve the approval manifest and no-raw-argv rule. Mark a predecessor Superseded only once the corresponding correction outcome is known committed. For period locks and prior-period changes, carry the intended accounting treatment rather than silently redating to an open period.

**Repository evidence.** Current FA already exposes `replace` / `reverse --replace-with`, planning an atomic Reversal+Replacement pair, with native `commit` accepting that exact pair; its `intent_outcome_vid` covers corrections and batches separately from `entry_vid`. This is promising reuse, not proof the inaccessible plan pin offers it. Inspect/admit the chosen pin and add contract fixtures before enabling it. Sources are the fixed-head FA verbs and ids links above.

**Acceptance.** Commit 100, correct to 80, lose the response, retry/reconcile: final balance is 80, exactly one correction outcome exists, prior evidence remains auditable and each approval binds the chosen correction payload, whether delta or atomic pair. Repeat correction chains, a correction whose net delta is zero, changed periods, closed periods, and, if the atomic-pair route is selected, loss between the pair's components; that last case must be atomic or impossible. See D24 for the related cash and obligation decomposition requirements.

## Operational and architecture additions

<a id="s11"></a>

### S11 — Add disaster recovery beyond torn-write recovery

**Material omission; high confidence; §§12, 29.6, 33.** Per-cell prefix recovery, fsync failures, ENOSPC and process kills are valuable. They do not define recovery after destruction of the host/storage, lost vault keys, restoration from a stale backup, or loss of the site that also houses the backup. Searching the plan found operational equipment backup and simulation restore, but no software RPO/RTO, off-host backup or restore-drill contract.

**Revision.** Define fault domains and recovery objectives per artifact class; make the objective explicit rather than inventing an arbitrary universal RPO. Establish signed, dependency-closed recovery checkpoints spanning journal heads, CAS objects, outboxes, principal and policy epochs, external-effect identities and key states. Maintain a nonrollbackable high-water witness for facts whose replay would spend authority twice, including campaign alpha/admissions, HumanAct use and external-effect deduplication. A stale restore enters a recovery/quarantine state until external effects and physical custody facts are reconciled. Restore procedures must preserve erasure tombstones and avoid resurrecting destroyed keys; see M19 for the full erasure analysis.

**Acceptance.** Destroy the primary disk; restore a replica from before a successful FA commit and before a custody move; recover without reposting the accounting effect, reusing spent authority, or claiming an outdated physical location. Repeat with one unavailable key custodian and a damaged CAS chunk. Measure achieved RPO/RTO under load. A hash-valid but stale checkpoint must not silently resume action authority.

<a id="s12"></a>

### S12 — Classify airlock operations by effect semantics

**Overgeneralized recovery rule; high confidence; §29.7, refusals 516/506.** Treating every worker death after request transmission as an unretryable unknown is appropriately conservative for an external write. It is incomplete for a pure deterministic physics run or OCR transform whose worker has no durable query service: “reconcile by request digest” does not say where an absent result can be found. A vanished pure computation can safely rerun under the same input/binary identity; an accounting effect needs durable reconciliation.

**Revision.** Add a locked operation class: pure/recomputable, idempotent durable command, queryable external effect, or irreversible/unqueryable effect. Each class supplies its result identity, retry rule, timeout semantics and evidence lookup. A pure replay may return a new execution receipt but must reproduce the same admitted output semantics; nondeterministic media results retain the chosen original output as an artifact and never silently replace it. Keep stdout/schema/size budgets, explicit CPU/memory deadlines and a per-lane filesystem/network capability envelope. “On-host/offline” should be an enforced sandbox property for media parsers, not merely documentation.

**Acceptance.** Kill a pure worker after send: a legitimate rerun can complete. Kill FA after commit: only a durable query can release the hold. Attempt an unlisted filesystem read or network request from a media lane: its actual OS capability boundary refuses it. This strengthens existing isolation without weakening approval or reconciliation.

<a id="s13"></a>

### S13 — Specify the storage boundary and measure the full working set

**Engineering incompleteness; medium-high confidence; §§13.4, 29.5, 30.5, 32.3.** The custom immutable mmap layout is not yet a complete interface. Kernels are std-only/forbid-unsafe, and mapping requires an admitted safe wrapper or an external runtime/storage provider whose lifetime and immutability guarantees are explicit. Do not infer this is impossible in safe application code; supply the missing provider. The routing storage estimates also need full layout accounting: 30 million pairs at 0.22 GiB is approximately 8 bytes per pair before separately represented 64-bit SiteIds, distances, indices, validity, lane/vintage metadata and alignment. Dense implicit indexing could avoid some overhead, but must be specified; two separate lanes can double parts of the estimate.

**Revision.** Define the on-disk schema, stable endian/alignment, index layout, page ownership and lifetime, object-size limits, version migration and corruption behavior. Place mapping and file immutability enforcement behind the E-layer storage boundary. Distinguish mapped address space, page-cache residency, anonymous RSS, per-world mutable state and shared columns. Budget ingestion peak memory, sorting/indexing, rebuild disk space, cold reads and all W=64 simultaneous worlds. State which geometry/routing arrays are shared rather than replicated.

**Acceptance.** Construct the national-scale sparse layouts from real-size synthetic counts, report measured bytes per edge and peak RSS, and replay a representative random-access workload cold and warm. Mutate/truncate backing files during admission and mapping lifetime; the contract must prevent unsafe access or reject the artifact before use. Test N/N−1 readers against frozen binary fixtures.

<a id="s14"></a>

### S14 — Qualify the public routing lane for its actual decision use

**Source fitness limitation; high confidence; §§13.3–13.4, 32.3 and OPEN-DATA-4.** StatCan's 2025 Road Network File guide explicitly says it lacks such information as one-way streets, dead ends and other street obstacles and is not recommended for emergency dispatch. A permissive license plus road lines is not a routable operational network. The plan correctly marks the Canadian public lane unresolved; close that question on topology and use fitness, not source availability alone. The US class-speed lane has an analogous need for qualification, though this review did not separately audit TIGER's turn connectivity.

**Revision.** Give a routing artifact a use qualification: exploratory market access, strategic catchment, or operational dispatch. Validate reachability, turn/direction rules, ferries, seasonal closure, bridges and time-dependent travel where needed. Incorporate border transfer, permits, jurisdictional constraints and real handoff latency separately from network distance. Evaluate drive-time tails, top-K candidate recall and decision-ranking stability, not only average differences in catchment shares. An aggregate average can conceal a badly wrong isolated service area.

**Source.** [StatCan 2025 RNF guide](https://www150.statcan.gc.ca/n1/pub/92-500-g/92-500-g2025001-eng.htm), use limitations at its opening data-quality section.

<a id="s15"></a>

### S15 — Treat the transitive runtime/storage implementation as an explicit trust base

**Qualification/addition, not a claim current code is unsafe; high confidence; §§29–30 and App K.** `forbid(unsafe_code)` in FDC kernels does not imply a zero-unsafe process. The inspected fsqlite manifest explicitly uses a separate safe wrapper for stack introspection; asupersync's native profile includes OS/native components. The slim profile itself disclaims a no-thread/no-allocation/process-memory guarantee. Feature equality between lab and production is excellent, but identical features do not ensure identical panic strategy, optimization, target ISA, allocator, filesystem or scheduling behavior.

**Revision.** Record a small trust-base inventory for each admitted closure: native/unsafe dependency capsules, build scripts, platform interfaces, clocks/entropy, threading and object-lifetime boundaries. Add a production-artifact test path alongside LabRuntime tests, particularly release panic=abort behavior and actual durable storage. Use safe kernel code and explicit native boundary contracts as the claim; reserve stronger claims for evidence that establishes them.

**Acceptance.** The exact shipped binary and target configuration undergo the named crash/restart and boundary tests. Check closure/features in the shipped receipt, not only cargo test. Do not expand test matrices without a concrete risk: start with the actual supported targets and the differences named above.

<a id="s16"></a>

### S16 — Make refusal recovery a typed protocol

**Product/contract omission acknowledged by the plan; high confidence; App I.3 and §28.** The generated catalog reports 85 codes without a fix command or hint. This is disclosed, so the review should not call it a hidden contradiction. It is nevertheless substantial for a system whose agent interface is supposed to turn refusals into useful next steps. Some refusals are deliberately terminal; inventing a command for them would be worse.

**Revision.** Add structured recovery classes: retry identical bytes; refresh read snapshot; produce missing evidence; request reserved human act; propose a reviewed amendment; unavailable capability; and terminal policy refusal. Include retryability and preconditions; terminal refusals should explicitly have no bypass action. Make the registry authoritative and generate prose tables and robot docs from it, rather than relying indefinitely on reconstructing semantics from hundreds of prose definitions. Keep an import/check tool for the plan, but let executable schemas own executable behavior.

**Acceptance.** Every live refusal has a recovery class, and every offered action is authorized, exists at the milestone and can address the cause. For an unknown-effect refusal, the sole next action remains reconciliation. A terminal refusal never suggests weakening the rule.

<a id="s17"></a>

### S17 — Give dsr an explicit role rather than assuming it is CI

**Integration addition; high confidence about inspected README, no execution validation; §§29–30, release plan.** No `dsr` or GitHub Actions entry was found in the plan. If the owner's intended build/release route is dsr with no hosted Actions, that must be an explicit policy rather than an inferred property of a fallback tool. The current dsr README documents direct builds but also says the tool is a fallback and not a full CI replacement.

**Revision.** Make canonical `xtask` commands and their machine-readable receipts executable through a pinned dsr/local-worker configuration. Register native target builders, artifact/signature/SBOM outputs and availability. If hosted Actions are prohibited, disable remote workflow triggers and do not rely on queued hosted jobs to initiate work; workflow YAML may still be an inert local recipe if supported. Add a clean-builder acceptance exercise that proves dsr can run the actual gate graph, collect receipts and create a reviewable release bundle. Publishing remains a separately authorized action.

## Additional suite-wide opportunities

### A. A suite-wide contract and evidence exchange

Use FDC's frozen crossings as the first instance of a reusable protocol: source closure, build receipt, input/output schema digest, operation-effect class, resource budget, determinism class, rights label, uncertainty claim and independent verification receipt. FA, FrankenSim, FrankenSQLite, mining and future siblings can then compose through a stable contract even while runtime versions differ. A compatibility dashboard should show which claims are source-inspected, compiled, contract-tested, fault-tested or operationally observed. A version bump need only rerun the impacted proof/fixture dependency graph, while previously admitted artifacts remain reproducible. This is more ambitious than simply waiting for every sibling to converge to one dependency graph.

### B. A rights-aware decision information market

Connect the atlas ignorance map to §23's value-of-information machinery. A data request is a typed action with cost, lead time, allowed purpose, privacy scope, expected observation model and a link to the decision it may change. Examples: request an operator's capacity logs, commission a credential roster verification, instrument a cooler, license a permitted operational dataset, or validate a routing bottleneck. Resolve new evidence into updated claims and recompute decision regret. Distinguish sources forbidden by policy from sources unavailable until a negotiated license; preserve no-fetch defaults until lawful terms are admitted. This can close critical capacity/throughput gaps far faster than adding more low-information national public layers.

### C. Multiresolution site twins with evidence-priced physical fidelity

Keep simple network models, but let fidelity increase where decision sensitivity, model discrepancy or irreversible-risk exposure justifies it. Couple cooler thermal reserve, generator fuel, staff dispatch, transport options, building power and equipment recovery into one resilient-capacity calculation. Use FrankenSim for admitted physical closures, FDC for operational state and FA for certified economic effects. A decision certificate should show which physical bounds actually changed the chosen action and which inputs would reverse that choice. Avoid a simplistic cost-share threshold: a cheap component can control feasibility or common-mode resilience.

### D. A recovery-ready operations product

Make continuity a first-class product capability: an offline signed operational packet with current custody, immutable identity references, outstanding reserved acts, latest known equipment/space availability, external effects awaiting reconciliation and explicit expiry/authority boundaries. On reconnection, reconcile records as observations with event/recorded times, never rewrite history or auto-replay uncertain effects. Combine this with off-host recovery drills. It gives operators useful continuity during the very outages that the simulation studies, connecting analytical ambition to practical trust.

### E. A model discrepancy and intervention observatory

Every live Shadow observation can compare forecast, observed outcome and physical/institutional context without turning observational differences into causal claims. Maintain discrepancy surfaces, domain-shift alerts, instrument health and missingness patterns; select safe prospective experiments or explicitly observational updates with registered estimands. This creates a compounding empirical asset for cooling, service-time, equipment-recovery and demand-response models, while retaining the plan's distinction between simulations and real management skill.

## Existing decisions retained

- Do not recommend linking FrankenSim or FA into main merely because one current branch has moved runtime versions. Published artifacts and source heads differ, and every closure requires admission.
- Do not call the absent conventional `#[lab_test]` macro a defect: the plan correctly identifies its feature/test-internals problem and deliberately constructs LabRuntime directly.
- Do not claim the plan confuses all physics with regulatory proof; INV-PHYS-1 explicitly prevents that. The gap is adequacy of the planning forecast and the hashing/calibration contract.
- Do not present “add privacy labels,” “add entity merge provenance,” “add fault injection,” or “add an outbox” as new: they already exist. The revisions above repair composition, identity semantics, disaster scope and correction effects.
- Do not claim that six held-out runs explicitly promised 95%: the confidence target is absent. State the mathematical implication conditionally and request the missing calibration contract.
- Do not call unresolvable short pins fabricated or inaccessible repositories nonexistent. State the exact retrieval limitation.
- Do not infer runtime maturity or successful builds from source comments, test names, manifests, or a current commit's message.

## Suggested integration priority

Before freezing formats: S02 surface semantics hash; S03 canonical KernelCtl; S04 subject-typed identity; S05 product rights; S10 accounting correction/outcome contract. These alter durable identities or state transitions.

Before first meaningful numerical certificate: S01 reproducible closures; S08 calibration contract; S09 thermal adequacy; S13 actual layout/resource accounting; S15 shipped-runtime tests.

Before operational Shadow deployment and externally useful atlas release: S06 semantic license treatment; S07 exact theme terms; S11 disaster recovery; S12 effect-class recovery/sandbox; S14 qualified routing; S16 typed refusal recovery; S17 declared build/release runner.

The ambitious additions can begin with typed contracts and one end-to-end vertical example, then grow through evidence and proven reuse. None requires shrinking the project's long-term scope.

# Expanded capability roadmap

The revisions should culminate in a more capable system, not an ever-larger list of refusal conditions. The following tracks combine existing mechanisms with the new contracts proposed above. Their economic effects are hypotheses to be tested; their structural usefulness follows from the gaps identified in this review.

## 1. An enterprise agent that reasons at the right timescale

Retain compiled routine execution and add bounded strategic reasoning at high-value decision events: equipment failure, major evidence arrival, a new legal edition, a financing decision, a forecasted service shortfall or a material family-plan change. The same typed action kernel enforces authority in every lane. A live agent must demonstrate that its interpretation and replanning improve outcomes after its own compute, review and latency costs.

The distinctive experiment compares three policies with matched information: compiled execution alone, compiled execution plus strategic live reasoning, and a documented reference decision process. Measure economic value, family promises kept, reviewer effort, exposure, useful action frequency and regret against admissible alternatives. The action tape gives reproducible environment evaluation; repeated agent runs characterize policy stochasticity. This directly tests the enterprise intelligence the plan wants to create.

**First concrete demonstration:** an asset failure and new evidence invalidate a previously attractive retort/cooler plan. The agent identifies the binding constraints, buys or requests one useful observation in simulation, proposes a revised schedule and capital response, and produces the exact human approval packet. Routine movement remains compiled.

## 2. A system that discovers which evidence is worth obtaining

Connect the ignorance map to a model-discrimination engine. Generate alternative worlds consistent with observed evidence, search for those that reverse the decision, and propose the observation most likely to distinguish them at acceptable cost and delay. The output can be “all admissible worlds prefer A,” “the choice turns on cooldown time,” or “the decision cannot be identified before this deadline; use the robust feasible policy.”

The acquisition catalog should include public records, historical studies, operator logs, trustee statements, surveyed cemetery records, sensor measurements, routing validation and permitted licensed sources. A request or measurement is an explicit action with rights and provenance. The Texas statement and SOA findings demonstrate why this is more useful than treating all current gaps as permanent.

**First concrete demonstration:** two plausible cooler models fit the same coarse public facts but imply opposite trade-versus-expansion choices. The system proposes a particular pull-down measurement, specifies the expected decision change and updates the card when the authorized measurement arrives. Success is reduced decision regret per acquisition dollar, not the number of sources collected.

## 3. A complete service specification for the family

Represent the service the family actually chose: ritual, language, accessibility, viewing, timing, travel, merchandise, disposition, division of remains and acceptable substitutions. This information has a declared service purpose. Selected services, merchandise and quantities determine the itemized bill at applicable published or contracted prices; protected personal characteristics and service constraints do not alter unit prices or become sales-targeting features. The public price function remains separate from subsidies, third-party coverage and lawful contract entitlements.

Optimization should preserve hard promises and expose soft tradeoffs explicitly. A schedule that saves staff time by making an agreed accessible viewing impossible is not a better schedule. A review screen should show the intended service, changed elements, required consent, missing evidence and what the family needs to do next. Measure avoided rework, promises met, continuity of contact and administrative burden alongside money.

**First concrete demonstration:** a multilingual family with an accessibility requirement, a guaranteed preneed contract and a divided-remains request receives a feasible service plan. A later delay produces a clear amendment with only the necessary new consent and an updated itemized settlement.

## 4. Coupled site resilience and regional mutual aid

Couple power, generator fuel, refrigeration reserve, transport, staffing, retort recovery, physical space and legal release into one feasible-capacity model. Use detailed physics only where it changes a decision or narrows a critical bound. A cheap component may control the feasibility of the whole site, so component revenue share is a poor criterion for excluding physical detail.

Extend from individual firms to a governed regional resource network under compound stress: mortality surge plus power outage, blocked roads, absent staff and an equipment failure. Model actual transfer authority, bilateral custody and capacity commitments. Include public institutions and temporary storage where supported. Evaluate the system's ability to maintain care and family promises under correlated failures, including how to allocate scarce capacity fairly under declared rules.

**First concrete demonstration:** two neighboring operators and a hospital lose different capabilities during a regional outage. The system finds a legally and physically feasible mutual-aid plan, identifies the remaining bottleneck and shows which investment most improves resilience. This is broader than optimizing trade fees.

## 5. A century-scale cemetery stewardship engine

Combine a spatial estate asset graph with funding and legal obligations. Roads, drainage, trees, retaining walls, mausoleums, irrigation and access need maintenance independent of the next right sale. Condition changes can impair sold rights and create remediation duties. Returns, permissible distributions, costs, climate hazards and sponsor support are separate processes.

Keep the scalar perpetuity as an analytic reduction and a known-answer test. Use the richer model for finite-horizon condition and liquidity trajectories, intervention timing, restoration planning, new development, distress and intergenerational burden. When a self-sustaining funding-capital result cannot be supported, keep useful rescue and funding analysis available rather than deleting the stressed world; calculate any liability PV separately under its own valuation assumptions.

**First concrete demonstration:** two cemeteries have the same number of sold rights and the same care-fund balance but different drainage, acreage and structural condition. The system explains why their funding needs differ, what interventions are necessary and how each lawful financing policy performs through sell-out and afterward.

## 6. An end-to-end benefits, funding and settlement workbench

Model the funeral contract, insurance policy, trust, authorized claimant, benefit application and actual payment as linked but distinct instruments. Track the evidence needed to obtain funds, delivery timing, disputed amounts, insurer/trustee failures, surplus recipients and the remaining family balance. Reuse the packet engine to prepare complete claims under human authority.

This can create measurable value without requiring differentiated consumer pricing: fewer missing documents, faster collection of legitimate benefits, less unfunded authorized service and clearer obligations. Keep operator working capital distinct from beneficiary assets and statutory restrictions.

**First concrete demonstration:** a service must occur before insurance proceeds arrive. The system identifies authorized interim funding, prepares the claim, tracks a delayed payment, and distributes remaining funds to the correct legally entitled party. No fulfilled obligation is counted twice in either economics or FA.

## 7. Operations that remain coherent through outages and recovery

Turn the existing paper/offline fallback and append-only evidence architecture into a fully tested continuity product. A signed offline packet contains the latest known custody facts, remains-unit identity, active interlocks, required human acts, actual service promises, commitments and uncertain external effects, with expiry and authority limits. Later evidence is ingested at its real occurrence and knowledge times.

Off-host recovery must restore dependency-closed artifacts and reconcile subsequent physical and accounting events. A hash-valid old backup cannot establish that no later movement, approval or payment occurred. Keep nonrollbackable witnesses and erasure tombstones for the relevant protected state.

**First concrete demonstration:** the primary host fails after an FA commit and a physical transfer but before both acknowledgments arrive. Recovery finds the actual external effects, restores the current custody view and produces a complete audit trail without reposting the accounting effect or representing the decedent at the old location.

## 8. A reusable evidence and compatibility exchange across the Franken suite

Make each admitted boundary carry source/dependency closure, binary identity, schema digest, effect class, determinism, resource budget, rights, uncertainty contract and verification status. These are reusable contracts for FA, FrankenSim, FrankenSQLite and other suite components. Source inspection, compilation, contract tests, fault tests and observed operations should have distinct status.

The long-term result is controlled composition despite asynchronous upstream evolution. An unchanged component keeps its evidence; a changed dependency invalidates only the affected claims and fixtures. A physics result becomes useful when its supported quantities and uncertainty fit the decision; a newer source branch becomes admissible only when its actual closure passes the required contract.

**First concrete demonstration:** replace a satellite physics binary with a new admitted revision. The system shows exactly which surface identities, uncertainty claims, decisions and receipts must be recomputed, while unrelated economic and custody evidence remains intact.

# Proposed replacement requirements

These clauses are intended for incorporation into the next plan revision. They specify behavior and proof obligations, not production-ready Rust implementations. They should be mapped to the existing ADR, invariant, format, gate and bead registries, with schema snippets generated from the eventual normative definitions.

## A. Inference contract

Every confirmation request MUST bind an `InferenceContract` containing its estimand, independent draw unit, conditioning history, admissible score/tail class, confidence-bound procedure, handling of degeneracy and out-of-support observations, and campaign error allocation. A finite-sample familywise-error claim MUST be conditional on valid component tests. A power approximation MUST NOT be treated as the component inference procedure. Rare losses MUST NOT be clipped out of the economic estimand to manufacture a bound.

## B. Physical remains identity

One decedent identity MAY relate to multiple physical remains units through attested split and transformation events. Every active physical unit MUST have exactly one custody-accountability state and a transformation lineage. An unresolved state MUST retain its last attested holder/location, subsequent observations and active investigation; a confirmed current holder/location requires matching evidence. Per-decedent reconciliation MUST aggregate those units without duplicating the person. A consumed input unit MUST NOT be reused as an intact input to another disposition. Split, merge and release authority MUST bind the relevant physical units and recipients.

## C. Human-act subject and kind

Each reserved-act registry row MUST define its admissible subject kind, cardinality, scope and binding digest. The normative record and packet schemas MUST express that subject algebra. Authorization, performance and observation phases MUST remain distinct. A performance record MUST identify the physical or institutional act actually performed; completing an authorization-capture act MUST NOT constitute evidence that the authorized physical procedure occurred.

## D. Care funding and valuation

The system MUST represent contractual/legal principal, market value, permitted distribution, projected funding capital, economic liability PV and sponsor-support cash flows separately. Distribution admissibility MUST depend on the applicable regime, valid election, instrument and order. A change in expected asset return MUST NOT by itself change the discount rate of an unchanged liability. A world with an unsupported infinite-horizon mark MUST remain available for appropriately qualified finite-horizon distress and recovery analysis.

## E. Accounting correction

A correction MUST bind the predecessor economic event set and committed external outcome, the revised set, the exact delta or atomic reversal/replacement effects, effective and knowledge dates, period treatment and human approval. Local supersession MUST occur only in correspondence with the committed economic correction. A lost acknowledgment MUST reconcile against the operation's actual external outcome identity. Retrying an identical correction MUST leave one economic correction, not two.

## F. Artifact identity and numeric validity

A physics surface identity MUST cover every semantic input to interpreting the surface: header, axes, units, coordinates, shape, ordering, interpolation/extrapolation policy, output definition, values, validity mask and calibration provenance. Canonical encoding MUST reject unsupported nonfinite values and ambiguous numeric encodings. The digest field itself is excluded from its hash. Outer CAS integrity and inner semantic identity MUST have separately stated responsibilities.

## G. Composite rights and subject-typed identity

Every admitted artifact MUST retain confidentiality, tenant scope, purposes, license obligations and export/retention constraints as independently enforceable attributes. Derivation MUST preserve obligations and intersect allowed purposes. Opaque identifier substitution MUST NOT erase transformation lineage. An identifier whose subject is an organization MUST NOT alone establish identity between physical sites. Storage location MAY be derived from the complete policy label; it is not itself proof of independence or lawful reuse.

## H. Recovery and atomicity

The implementation MUST specify how cross-record invariants are serialized, including read-set versions, revocation races, commit visibility and crash recovery. Existing per-cell fencing and atomic reservation requirements remain binding. Recovery from a stale checkpoint MUST reconcile subsequent external effects and physical facts before restoring action authority. The recovery design MUST preserve relevant spent-authority, campaign, effect-deduplication and erasure witnesses.

## I. Decision fidelity

An approximate model MAY earn a descriptive rank-agreement result without earning decision certification. Decision admission MUST additionally establish the selected action's full-model feasibility, bounded regret on the registered support and the required critical-tail behavior. Conformal calibration MUST identify a predictor, reference outcomes, calibration population, score, coverage target and independent evaluation. Calibration against a simulator MUST NOT be presented as validation of the physical world.

## J. Gate semantics and capability admission

Every gate MUST state whether its result blocks machinery, disables a capability, selects an alternative evaluation route, or records a diagnostic. A correct negative scientific result MUST NOT be converted into a machinery failure unless the milestone explicitly requires that positive result. Implementation readiness MAY precede milestone exit; admission of guarded capabilities MUST satisfy the appropriate milestone and evidence requirements.

# Implementation sequence and decisive demonstrations

The first wave should repair shared semantics before they multiply through durable artifacts: unit-level remains identity and contract binding; act subjects; care-law regimes and valuation quantities; surface identity; numeric canonicalization; composite rights; and accounting correction identity. Resolve the small factual corrections at the same time. The existing sibling-isolation architecture can remain.

The second wave should establish valid decision evidence: component inference, NI semantics, actual hypothesis/workload manifests, coherent count sampling, decision-regret validation, causal noise coupling and precise calibration claims. Add the strategic live-agent lane as a separate capability with explicit cost and randomness, not as an exception to sealed-world or authority rules.

The third wave should connect operations and empirical learning: family service specifications, interference-aware pilots, active evidence acquisition, model-discrepancy monitoring, qualified routing, recovery drills and benefits settlement. The century-scale estate and regional resilience tracks can grow from the same typed contracts while the national atlas expands.

| Demonstration | Required result | Main revisions exercised |
|---|---|---|
| Two authorized urns, two recipients | One decedent; two accountable units; no duplicated person or lost custody | D09–D10, M21 |
| A damaged sold cemetery space | Physical impairment is counted once; legal right and remedy obligation remain | D11–D12, D26 |
| Texas elected total-return draw | Applicable election/instrument/order determine the draw; lawful principal source is represented | D01, M05–M06 |
| Preneed maturity with residual | Beneficiary bound correctly; insurance distinct; residual reaches its entitled recipient | D05–D07, D10, D20 |
| Accounting 100 corrected to 80 after lost reply | Final net 80; one correction outcome; retained old evidence | S10, D24 |
| Same values, changed physics axis | Changed semantic surface identity; prior certificate invalidated | S02, M23 |
| Rare-loss zero-mean null | No unjustified promotion from an all-positive sample | M01–M03 |
| Near-perfect ranks, wrong top choice | Decision-regret gate catches the material wrong selection | M16 |
| Power failure plus road closure and surge | Feasible safeguards or explicit real infeasibility; useful recovery plan | D13–D15, D28, S09/S11/S14 |
| Restore before committed external effect | Reconciliation finds effect; no duplicate publication or stale custody assertion | M18–M20, S11–S12 |
| Unknown fact with valuable measurement | Factual Unknown preserved; scenario analysis available; measurement improves the decision | R06, M25 |
| High interaction between mechanisms | Full-company evaluation succeeds; unsupported decomposition stays disabled | R08, M15–M16 |

These demonstrations would make the plan more persuasive than additional broad assurances. Each forces several of the project's strongest ideas to work together under a concrete counterexample. They also expose useful product capabilities early while keeping the full enterprise and national ambition intact.
