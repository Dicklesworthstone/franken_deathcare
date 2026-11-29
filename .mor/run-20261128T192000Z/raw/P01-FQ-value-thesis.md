RESULT_STATUS: MATERIAL_INCREMENT

# P01-FQ-value-thesis — Fermi / Quantitative operator

Run `20261128T192000Z`; assignment `P01-FQ-value-thesis`; written 2026-11-28. Read-only analysis. The only writes
were this file and two scratch files:
- `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-deathcare/efeb6a55-a7a1-40e3-9e2e-0ea3aab1c158/scratchpad/p01_fq_levers.py`
  (the model; every input carries an E### tag, a digest line or the word ASSUMPTION);
- `/Volumes/SANDISK_SSD/tmp/claude-501/-Users-jemanuel-projects-franken-deathcare/efeb6a55-a7a1-40e3-9e2e-0ea3aab1c158/scratchpad/p01_fq_levers.out.txt`
  (its output, from `python3 -I p01_fq_levers.py`).
Below, "script §n" means section n of that output.

Labels. FACT/EXTERNAL and REPORT follow MOR_CASE kinds. **DERIVATION** is arithmetic on cited facts. **ASSUMPTION** is
a range I chose because no evidence pins it. Every lever's low/central/high depends on at least one ASSUMPTION, and
each claim names the one it most depends on. None of these numbers was measured, and none should be quoted as a
finding about SCI or anyone else.

## WHAT I CHECKED

- MOR_CASE.md: Decision Contract, loss function, E200–E239, E240–E279, E280–E319, E320–E379 (as context),
  E380–E399, the owner facts, AS-01…AS-09, PU-1…PU-8, and the Part C digest corrections.
- R7 (`planning/research/R7_industry_primary_sources.md`) §1.4–1.8 (SCI KPI table, quarterly detail, preneed engine,
  operations, capital framework), §2.1 (Carriage), §6a–6c (lever map, archetypes, dossier checks), §7.
- R8 (`R8_methods_sota.md`) §5 intake, §6 dispatch, §7 capacity, §8 cemetery inventory, §9 preneed/ALM,
  §10 perpetual care, §12 equipment and fleet, §13 pricing, §14 M&A, the §16 action-class table, and §17.
- R4: the grep hits on trust measurement, state deposit rules and KAT rows, used only to confirm what MOR_CASE quotes.
- Dossier `deep-research-results-chatgpt.md` (REPORT): lines 220–275 (unit economics and sensitivities) and
  300–460 (M&A, capital allocation, the AI opportunity table and scenarios).
- Arithmetic run in the script:
  - an SCI EBITDA denominator derived from leverage;
  - a labour-cost denominator;
  - an Erlang-B cooler-pooling sweep;
  - Poisson P95 staffing buffers;
  - crematory per-case cost;
  - a trust-vs-insurance present-value grid;
  - a 17-lever SCI table and an 11-lever cluster table;
  - a measurability check of lever sizes against noise in live data.
- Not read, by rule: anything under `planning/brenner/`, `planning/idea_wizard/` or other `.mor` raw files. A file
  `P00-BASELINE.md` exists in the raw directory and was not opened.
- No web fetch, no build, and no file in the project modified.

## DENOMINATORS AND HEADLINE TABLE (script §0, §5, §6)

| Quantity | Value | Basis |
|---|---|---|
| SCI revenue 2025 / TTM to 9/30/26 | $4,309M / ≈$4,418M | E207 |
| SCI EBITDA (credit-agreement definition) | ≈$1,354M (net debt 4,997 ÷ 3.69x); ≈$1,390M (gross debt YE25 ÷ 3.67x); ≈30.7% of TTM revenue | DERIVATION from E224 and R7:278 |
| SCI wages | $1.25–1.43B = 29–33% of revenue | DERIVATION: 25,187 employees (E228) × QCEW average pay $49.5k–$56.9k (E336). ASSUMPTION: industry average pay fits SCI's mix. Cross-check: the dossier's independent home has labour at 32% of revenue (E308, REPORT) |
| Cluster, central: 11.5 homes, 3 cemeteries, 1 crematory | revenue ≈$33M (range $22.5–43.4M); EBITDA at 31% ≈$10.2M ($7.0–13.5M); ≈2,300 cases a year; wages ≈$10.5M | per-unit values from E229, E233, R7:636 (SCI $1.62M and Carriage ~$1.74M per home; $3.81M and $5.29M per cemetery). Cross-check: SCI EBITDA per location $0.68M × 15.5 sites = $10.5M |

Lever magnitudes. Central values for SCI are in $M a year, with percentages of EBITDA ≈$1,354M and of revenue
$4,309M. Cluster values are central $k a year under baseline B1 (run by a competent consolidator), with the
percentage of cluster EBITDA ≈$10.2M.

| Lever | SCI low / central / high ($M) | SCI central: % EBITDA / % revenue | Cluster B1 central ($k; % EBITDA) | Can an agent do it? |
|---|---|---|---|---|
| L0 back office, documentation, AR | 10 / 18 / 40 | 1.33% / 0.42% | 140; 1.4% | yes |
| L1 intake and first call | 0.6 / 4.0 / 15 | 0.30% / 0.09% | 57; 0.6% | yes for answering within the GPL; a human accepts custody |
| L2 dispatch, rostering, field staffing | 6 / 20 / 57 | 1.48% / 0.47% | 157; 1.5% | yes as schedules and proposals |
| L3 capacity pooling (retorts, hubs, coolers) | 1.7 / 6.9 / 17 | 0.51% / 0.16% | 169 (trade fill 135, coolers 24, retort scheduling 10); 1.7% | plans yes; capex is a human decision |
| L3b fleet right-sizing | 1.1 / 4.9 / 13 | 0.36% / 0.11% | in L9 | plans yes |
| L4 funeral pricing and mix | −10 / 6 / 21 | 0.45% / 0.14% | 49; 0.5% | propose only; a human publishes the GPL |
| L5a cemetery preneed productivity | 2.1 / 11.4 / 36 | 0.84% / 0.26% | 82; 0.8% | partly: the agent allocates leads and time, a licensed human sells |
| L5b funeral preneed (NPV per annual cohort) | 0.3 / 2.7 / 10 | 0.20% / 0.06% | — | partly; resolves in about 10 years |
| L5c funding-choice residual (trust vs insurance) | 0 / 2.4 / 24 | 0.18% / 0.06% | — | propose only; carrier contract runs to about 2034 |
| L6 trust investment and ALM | 0 / 1.8 / 11.5 | 0.13% / 0.04% | — | no: trustee and RIA acts; propose only |
| L7a cemetery development staging | 4.4 / 11.3 / 24 | 0.83% / 0.26% | 151 for L7a–c together; 1.5% | propose; capex is a human decision |
| L7b cemetery property pricing and tiering | 0 / 5.2 / 21 | 0.38% / 0.12% | (in L7) | propose only; long-dated |
| L7c records and compliance tail avoided | 1.1 / 4.5 / 13.5 | 0.33% / 0.10% | (in L7) | flag only; a human sets `saleable` |
| L8 perpetual-care spending rule | 0 / 0 / 3.7 | 0% / 0% | — | propose; trustee; mostly a shift in timing |
| L9 maintenance and growth capex | 3.5 / 8.3 / 13 | 0.61% / 0.19% | 103 (with fleet); 1.0% | propose; capex is a human decision |
| L10 M&A selection and integration (per vintage) | 0.8 / 2.5 / 5 | 0.18% / 0.06% | 100 (agent's share of tuck-ins); 1.0% | propose; a human approves deals |
| L11 capital structure and buybacks | 0 / 0 / 3.5 | 0% / 0% | — | no: board acts |
| **Naive sum** | **22 / 110 / 328** | **8.1% / 2.6%** (low 1.6%, high 24%) | **1,008 (222–2,666); 9.9% (2.2–26%)** | |

## CANDIDATE CLAIMS

### P01-01 — Denominators for "% of EBITDA" (observation)
- **Statement.** SCI's EBITDA, as implied by its credit-agreement leverage, is about $1.35–1.39B, about 31% of
  revenue, matching Carriage's 31.3% adjusted EBITDA margin. SCI wages are about $1.25–1.43B (29–33% of revenue),
  the largest controllable cost pool. A central metro cluster earns about $10M of EBITDA on about $33M of revenue.
- **Scope.** FY2025 to TTM Q3-26, consolidated. The cluster is assumed to be run at consolidator-like margins.
- **Evidence.** E207, E224, R7:278, E228, E229, E233, E336; dossier labour line E308 (REPORT).
- **Inference.** EBITDA = (debt − cash) ÷ leverage. Wages = headcount × QCEW average pay.
- **Assumptions.**
  - Credit-agreement EBITDA approximates operating EBITDA.
  - QCEW 812210/812220 average pay fits SCI, which includes part-time staff.
- **Defeater check.** Credit-agreement EBITDA may include add-backs. If true EBITDA were $1.2B, every % EBITDA
  figure here would rise by about 13%. Benefits (the 401(k) match of about $60M, group health for 9,526 associates;
  E228) are not in the wage figure, so the true labour pool is larger.
- **Reversal.** SCI's adjusted EBITDA or its compensation expense as disclosed, if outside ±15% of these values.
- **Materiality.** Every percentage below depends on these figures.
- **Uncertainty.** About ±10–15%, from definitions rather than data.

### P01-02 — Aggregate value at SCI tier; "massive" is not supported as agent-attributable (forecast)
- **Statement.** The central decision-quality value an end-to-end management system could add at SCI is about
  $110M a year as a naive sum. After removing overlaps (L0/L2/L3 share labour hours; L1 and L4 share demand; L7a
  and L9 share capex) it is roughly $90–100M. That is about 7–8% of EBITDA and 2–2.5% of revenue.
  - Low case: $22M (1.6% of EBITDA).
  - High case: $328M (24%), and it requires every lever to sit at its high assumption at once.
  - "Massive" (read here as ≥20–25% of EBITDA) appears only in that corner and is not supported as agent-attributable
    value at SCI tier.
  - The aggregate is bounded within about ×3 above the central value but not below it (central ÷ low ≈ 5).
- **Scope and horizon.** Steady-state recurring EBITDA-equivalent, measured against SCI's existing practice: wave
  pricing, care centres, a CRM, and the GA carrier deal (E225, E230, E231, E213). It is not measured against an
  unmanaged company. Long-dated levers are counted as NPV per annual cohort.
- **Evidence.** Script §5; the bases for each lever are listed in the table rows above.
- **Inference.** The total is a sum of lever-by-lever decompositions of the form base × addressable share × improvement
  × flow-through.
- **Assumptions.** Improvement percentages are ASSUMPTION ranges anchored, where possible, to the dossier's modelled
  ranges (E313, REPORT) or to observed SCI volatility. The single assumption the total depends on most is the
  realizable labour-productivity share in L0 and L2 (0.5% / 1.5% / 4% of wages, plus clerical): these two carry
  $38M of the $110M central.
- **Defeater check.** Could an agent beat SCI practice by more than 20% of EBITDA?
  - That would need about $270M+ a year.
  - The only pools of that size are trust returns (1 pp = $85M; P01-09) and funding-choice timing (P01-07). Neither
    is operating value an agent controls.
  - Agent reliability evidence points down, not up: τ-bench pass^8 below 25%, EnterpriseArena 15.4% survival,
    weaker results on admin and finance (E391, E392).
  - I did not apply an agent-reliability haircut. Applying one would lower these numbers.
- **Reversal.** Disclosure of SCI's internal cost structure (labour by role, outsourced cremation share, developed
  inventory by section) showing any single lever base more than three times my assumption.
- **Materiality.** High: this sets the thesis wording ("massive" versus single-digit-percent improvement at scale).
- **Uncertainty.** About ×5 below to ×3 above the central total; individual levers range ×4 to unbounded.

### P01-03 — Which levers dominate and which are small (observation)
- **Statement.** Labour and capacity levers (L0, L1, L2, L3, L3b) carry about 49% of central value ($54M). Cemetery
  levers (L5a, L7a, L7b, L7c) carry about 29% ($32M).
  - The levers attached to the largest balances carry about 4% of central value (about $4M) despite their size:
    trusts $8.52B, backlog $17.01B, perpetual care $2.47B, buybacks of $250–550M a year, leverage of 3.7x.
  - Small levers:
    - retort and cooler optimization at equipment level (P01-05);
    - the perpetual-care spending rule (P01-10);
    - capital structure and buybacks (no evidence of a timing edge; the high case is only a tax shield, $3.5M);
    - M&A at SCI scale: acquisitions of $75–125M are about 2.3% of revenue, so +2.5 pp IRR is $2.5M a year per
      vintage, about 1.8% of EBITDA only after ten compounding vintages.
- **Scope.** SCI tier, central case.
- **Evidence.** Script §5; E221, E217, E224, E225.
- **Inference.** The ranking follows from base × plausible edge. A large base does not imply a large lever when the
  edge is about zero or the act is fiduciary.
- **Assumptions.** L6 central edge of 3 bp with 70% operator capture. ASSUMPTION: there is no evidence of
  risk-adjusted alpha.
- **Defeater check.** If an agent could earn 25–50 bp of risk-adjusted alpha on $8.52B, L6 would be $15–38M and would
  rank among the top three. No case evidence supports alpha. SCI's returns of 16.3 / 12.3 / 15.1 / 6.2 (9M) / −0.7%
  (Q3) follow a portfolio of about 60% equities (E221).
- **Reversal.** Any audited evidence that changing trust allocation or fees adds more than 20 bp risk-adjusted.
- **Materiality.** High for gym priority (P01-16).
- **Uncertainty.** The ordering of the top four (L2, L0, L5a, L7a, each $11–20M central) is not robust to the
  assumptions. Labour-plus-cemetery being more than three-quarters of the total is more robust.

### P01-04 — The dossier's intake example overstates its base by 2.1–3.1× (observation, independently validated)
- **Statement.** The dossier's call-intake illustration has 70,000 qualified calls × 82% conversion = 57,400 cases for
  100 locations, which is 574 cases per location. Observed volumes are 187 (SCI core), 202 (national), 241 (SCI, all
  services) and 268 (Carriage), so the dossier's base is 2.1–3.1× too large.
  - Applying its own +2.44% relative lift to a realistic 20,000–26,800 cases gives 488–654 cases, $2.2–2.9M
    theoretical and $0.44–0.59M at its 20% attribution, against the $1.26M it states.
  - MOR_CASE E308 reproduces the dossier's arithmetic but does not test the base.
- **Evidence.** E308, E313, E229, E338, E362; script §1.
- **Inference.** Arithmetic consistency across independent volume sources.
- **Assumptions.** "Qualified calls" convert to cases at the stated 82%, as the dossier's text implies.
- **Defeater check.** If "calls" counted every contact (several per case), the base would be consistent. But then
  82% "conversion" would not mean cases, and the 1,400-case lift would not follow. Either way the $1.26M does not
  follow.
- **Reversal.** A dossier source defining "qualified calls" so that 82% maps to about 200–270 cases per location.
- **Materiality.** Medium. The dossier ranks intake as the highest-confidence AI opportunity (E313). Corrected and
  scaled, it is about 0.3% of EBITDA at SCI (L1 central $4.0M).
- **Uncertainty.** The overstatement factor is tight (2.1–3.1×). The true lift remains unknown (P01-17).

### P01-05 — Capacity pooling: the money is in labour buffers and trade fill, not coolers or retort tuning (forecast)
- **Statement.** For an 11.5-home cluster at about 200 cases per home:
  - **Coolers.** Erlang-B sizing at ≤1% blocking needs 69 / 92 / 115 slots if each home sizes separately (mean
    custody of 3 / 5 / 7 days) and 29 / 43 / 57 slots if pooled, saving 40–58 slots. At $2.5–7k per slot (E286
    ESTIMATE), that is about $0.1–0.4M of one-time capex, or $10–41k a year over 10 years.
  - **Retort scheduling.** Moving 20–40% of cases from cold to warm starts saves about $4–7k of gas a year at an
    assumed $1 per therm. Total refractory wear is only about $51k a year ($36 per case).
  - **Labour buffers.** Weekly P95 capacity falls 29–33% when pooled (one home's weekly CV is 51%; the cluster's is
    15%).
  - **Trade fill.** Filling spare retort capacity with 200–800 trade cases at about $270 contribution is worth
    $54–232k a year.
  - So the money in pooling is the labour buffer and retort fill. Cooler and retort optimization is a matter of
    custody and tail risk, not dollars.
- **Scope.** One metro cluster; operating steady state.
- **Evidence.** E381, E387 (Erlang-B recursion verified), E283, E284, E286, E308 ($275 contribution, REPORT);
  script §2, §3.
- **Inference.** Exact queueing identities; per-case cost arithmetic.
- **Assumptions.** Mean days in custody of 3–7 (ASSUMPTION); gas price (ASSUMPTION; E284 notes R7 gives none);
  demand for trade work exists.
- **Defeater check.** Pooling adds transport legs and custody handoffs (R8 §7: "Over-centralizing, which adds legs and
  custody risk"). Those costs offset part of the labour-buffer saving, and the case has no data on them. Licensed
  24/7 staffing floors at each location may keep the 29–33% buffer cut from turning into hours saved (P01-02's main
  assumption).
- **Reversal.** Cluster logs showing that variable prep and removal labour is under about 15% of field hours, or that
  the cost of the extra handoff legs exceeds the buffer saving.
- **Materiality.** High for build order. It indicates where pooling value lives: labour rosters, not equipment physics.
- **Uncertainty.** Cooler and retort figures are within ×3. The labour-buffer dollar value is not, since it depends
  on the variable share of labour.

### P01-06 — Crematory insourcing: large per-case gap; its size at SCI depends on an undisclosed fact (observation; partly blocked)
- **Statement.** In-house cremation costs about $83–140 per case at 1,000–3,000 cases a year:
  - variable cost about $54 (gas 12–25 therms at an assumed $1 per therm, plus $36 of wear);
  - fixed cost about $95k a year (a $325k project over 20 years, $10k a year of maintenance, one loaded operator FTE).
  - Against a trade fee of $300–500, insourcing saves about $160–400 per case.
  - At SCI the incremental value is $1.7M / $6.9M / $17M only if 5% / 15% / 30% of its about 231k cremations are
    outsourced today. That share is not disclosed.
- **Evidence.** E281, E283, E284, E309, E339; E230 and R7 §7 item 1 (crematory and retort counts OPEN); script §3.
- **Inference.** Unit-cost arithmetic.
- **Assumptions.** Operator wage loaded at 1.3× the OEWS mean; the project cost uses R7's figure, not the dossier's
  "$1.5M all-in", which is 5.6× larger (E309).
- **Defeater check.** Under the dossier's $1.5M project the fixed cost per case rises by about $50–75, and the saving
  shrinks but stays positive above about 1,000 cases.
- **Reversal.** Disclosure that SCI cremates more than 95% in-house, which would make L3 nearly zero.
- **Materiality.** Medium.
- **Uncertainty.** The SCI value is not bounded within ×3. Missing datum: SCI's count of crematories and retorts and
  the share of cremations it outsources.

### P01-07 — Trust vs insurance funding: reported earnings move a lot and at once, economics are sign-uncertain and slow (causal; magnitude blocked)
- **Statement.** Per $1 of contract, the present value of insurance minus trust funding ranges from −0.18 to +0.25.
  - Under risk-neutral valuation, insurance dominates by +0.09 to +0.25: about a 25% commission now, and the trust
    grows at the risk-free rate less 1% drag.
  - Under an 8% hurdle rate, trust wins when trust returns are ≥8% and policy growth is low.
  - On SCI's $1,198M of funeral preneed production a year, that is a −$216M to +$300M NPV swing per annual cohort.
  - Reported revenue moves at once: GA revenue rose $59.6M from 2024 to 2025 (4.4% of EBITDA) as insurance
    production rose and SCI Direct moved from trust to insurance funding.
  - SCI is party to a 10-year preferred-carrier agreement signed in July 2024 (E213); Carriage has a 10-year exclusive
    agreement from May 2023 (E233). So within the 24–36 month program an agent has only residual headroom for
    re-choosing (L5c: $0 / $2.4M / $24M).
- **Evidence.** E205, E211, E212, E213, E214, E233, E245, E246, E250, E251, E256; script §4.
- **Inference.** The economic value is a small difference between two large offsetting terms (commission now against
  trust growth over about 10 years). Which way it falls depends on the discounting convention and on contract terms.
- **Assumptions.** Commission k = 0.25 (10-K wording, E212); policy growth c 1–3% (ASSUMPTION); trust drag 1%
  (ASSUMPTION; fees and tax per E250, E251, E256); horizon 10 years.
- **Defeater check.** Management calls the blend "cash flow neutral" (E214). That is consistent with the near-zero
  spread at an 8% hurdle and r = 6%, but it is a management claim about cash, not NPV.
- **Reversal.** The carrier commission schedule and crediting terms, plus a cancellation and lapse table, narrowing the
  spread to within ±0.05 (or showing it outside the grid).
- **Materiality.** High for gym design (P01-08); low as a near-term agent lever.
- **Uncertainty.** Not bounded within ×3, and the sign is uncertain. Missing data: GA commission and policy crediting
  schedules (R7 §7 item 3) and preneed lapse (OPEN-R8-2).

### P01-08 — Score long-dated levers on NPV with terminal marks; reported EBITDA would reward pull-forward (design_option)
- **Statement.** The magnitudes require that the gym score funding choice, preneed production, cemetery recognition
  and perpetual-care spending on cohort NPV with terminal marks, not on in-episode reported EBITDA.
  - The reported pull-forward available from funding mix ($59.6M in one year, 4.4% of EBITDA) is about 3× the largest
    single operational lever's central value (L2, $20.1M).
  - Recognition-rate swings (88.8–101.3%; about $6M deferred in Q3-26) are timing, not value.
  - An agent scored on reported EBITDA would find "change the funding vehicle or recognition timing" more rewarding
    than any real efficiency. This is PX-DC-1 at a quantified scale.
- **Evidence.** E211, E215, E277, E395 (PX-DC-1, PX-DC-3); Loss function item 2.
- **Inference.** Magnitude comparison.
- **Assumptions.** The gym's reward includes reported earnings unless designed otherwise.
- **Defeater check.** If every gym score already used NPV with harness-owned terminal marks (R8 §9, §10 propose this),
  this adds magnitude, not a new mechanism.
- **Reversal.** A gym in which in-episode EBITDA cannot be raised by funding-vehicle or recognition-timing choices.
- **Materiality.** High: loss item 2.
- **Uncertainty.** The 3× ratio depends on L2's central value. Even at L2's high value ($57M) the pull-forward is still
  about equal.

### P01-09 — Trust ALM: market moves dwarf every lever, but the acts are fiduciary and capture is partial (observation)
- **Statement.** One percentage point of return on $8.52B of trusts is $85M, 6.3% of EBITDA, more than any lever's
  central value. Combined returns ran 16.3%, 12.3%, 15.1%, then 6.2% for 9M-26 and −0.7% for Q3-26.
  - This variation is market beta, not management value.
  - Independent trustees and SCI's RIA make the investment acts (E214); humans approve postings and withdrawals
    (E399).
  - The operator captures only part of excess returns: gains reclassify to deferred receipts held in trust (E270,
    E272); in New York the money "shall continue to be the money of the person making such payment", with refunds
    including interest (E251).
  - L6 central is therefore about $2M (3 bp, 70% capture).
- **Evidence.** E214, E219, E221, E251, E270, E272, E297 (NPS reference class), E302 (Carriage MLP trust taxes).
- **Inference.** Base × edge × capture.
- **Assumptions.** Edge of 0–15 bp from fee, tax and cash-drag hygiene (ASSUMPTION; fee levels not in evidence).
- **Defeater check.** Carriage's MLP trust-tax problem shows a real, non-alpha ALM lever: avoiding tax and structure
  errors. Its dollar size is not split out from the other causes of Carriage's guidance cut (E234), so it is not
  bounded here.
- **Reversal.** Trustee and adviser fee schedules and trust-level tax drag showing ≥25 bp of avoidable cost.
- **Materiality.** Medium. It belongs in the gym as a guard and exploit target (PX-DC-12), not a first value lever.
- **Uncertainty.** The edge is not bounded from evidence. Missing data: fees and tax drag per trust.

### P01-10 — Perpetual care: income recognized already ≈4.6–4.9% of fund; spending-rule headroom is timing, not value (observation)
- **Statement.**
  - Recognized perpetual-care income of $111.1M (2025) is 4.6% of YE2025 perpetual-care trust investments ($2,398.6M)
    and 4.9% of the 2024–25 average. That is already near the 5% unitrust caps (CA, VA; E255).
  - Headroom to 5% on $2.47B is about $12M a year, and it is a shift between generations. Taking it is the
    deferred-care exploit, PX-DC-3.
  - Because income is recognized "generally when we have incurred maintenance expenses" (E272), SCI's grounds and care
    spending is at least about $111M a year. That is a data-derived lower bound on the cost pool that maintenance
    efficiency (inside L2) acts on.
  - Contributions are statutory minimums (E253), so the contribution "lever" is fixed by law.
- **Evidence.** E219, E221, E253, E255, E272, E390.
- **Inference.** Ratio arithmetic; the recognition policy implies the lower bound.
- **Assumptions.** "Generally" holds for most of the $111.1M.
- **Defeater check.** If part of the recognized income is distributable regardless of expense, the lower bound
  weakens. The 4.6–4.9% ratio still stands.
- **Reversal.** Note 2 text showing recognition not tied to expense.
- **Materiality.** Medium. It removes perpetual care from the list of value levers and keeps it as a guard.
- **Uncertainty.** Ratio tight; the maintenance cost per acre is OPEN (OPEN-R8-9).

### P01-11 — Cluster tier: ≈10% of EBITDA under a consolidator; "massive" only versus independents, and that is consolidation value (forecast)
- **Statement.** Two baselines:
  - **B1, run by a competent consolidator.** The cluster gains about $1.0M a year (range $0.22–2.67M): about 10% of
    EBITDA (2–26%) and 3% of revenue. Density-specific levers carry a larger share than at SCI: crematory trade fill,
    cluster rostering, and the agent's share of tuck-in selection.
  - **B2, assembled from independents.** Moving funeral margins from 17–23% to about 31% adds $1.5–2.7M a year, +35%
    to +82% of starting funeral EBITDA. That is "massive", but it is the existing roll-up thesis that SCI and Carriage
    already realize under human management (E225, E230, E233).
  - The starting margin of 17% is REPORT-only (E307; R7 labels it ESTIMATE), so B2's upper end rests on an
    unverified number.
  - The agent-attributable share of B2 is the B1 increment plus better screening and integration. It is not the
    consolidation gain.
- **Evidence.** E229, E233, E307, E308, E317, E381; script §6.
- **Inference.** SCI lever rates scaled to the cluster, plus density-specific levers.
- **Assumptions.**
  - Cluster per-unit economics fit between SCI and Carriage.
  - The B2 starting margin.
  - The assumption the cluster total depends on most is how much spare retort capacity and trade demand exist (L3
    trade fill, $135k central).
- **Defeater check.** Owner-dependence loss after acquisition can erase B2 gains ("hundreds of thousands" per
  owner-director, E317). No public retention dataset exists (R8 §14 OPEN).
- **Reversal.** Real cluster books showing independent margins already at 25% or more, or synergies realized below
  half of the modelled gap.
- **Materiality.** High. It answers "massive at which tier": only for B2, and only as consolidation value.
- **Uncertainty.** B1 is about ×4.5 below and ×2.6 above its central value. B2 is not bounded within ×3 because of the
  REPORT starting margin.

### P01-12 — Most levers are smaller than the noise in live data; their value must be measured in simulation (observation → design consequence)
- **Statement.** SCI's 2026 year-to-date core volume decline (−3.13%) is worth about $33–47M (2.4–3.5% of EBITDA).
  That one-year noise term exceeds every lever's central value and roughly equals the whole L0–L3 group.
  - At cluster scale, a 1% relative volume lift (L1-type) is a 0.20–0.30 pp share change.
  - With 7,700–11,500 deaths a year in the catchment, detecting it at z = 2.5 takes about 19–22 years.
  - Live pilots cannot confirm intake, pricing or share levers within a 24–36 month program. Their value claims must
    come from the sealed simulator with common random numbers (E396), or from staggered designs across many
    locations.
- **Evidence.** E210, E226, E381, E383, E394, E396; script §7.
- **Inference.** Binomial standard error, the same method as E383.
- **Assumptions.** Cluster share 20–30%.
- **Defeater check.** Operational levers measured in hours or miles (L2, L3) have far less noise per observation and
  can be measured live from logs. This claim applies to demand-side levers.
- **Reversal.** A partner dataset with location-level randomization that is acceptable ethically (R8 §13 rules this
  out for price).
- **Materiality.** High: it ties honest measurement to loss item 2.
- **Uncertainty.** The detection-time figures are tight; the volume-swing figure is ±20%, from the contribution
  assumption.

### P01-13 — Legally reserved acts: about half the central value is executable by an agent, the rest is propose-only (observation)
- **Statement.** About 49% of central SCI value ($54M) is in levers an agent can carry out as scheduling, routing,
  answering within the GPL, and back-office work (L0–L3b).
  - The rest needs a licensed human, a fiduciary or a board to act:
    - preneed sales by insurance-licensed counselors;
    - outbound AI-voice calls, which need prior express consent (E261);
    - GPL publication;
    - setting `saleable`;
    - trust postings and withdrawals;
    - capex and deal approval;
    - dividends and buybacks.
  - Identity, custody, authorization and disposition acts (E399) carry no positive value lever, only tail risk
    (P01-15).
  - None of the estimates counts value from acts reserved to humans as agent-realized. L5a, for example, counts only
    the allocation of counselor time.
- **Evidence.** E214, E224, E261, E264, E399; deployment context (counselors "often insurance-licensed").
- **Inference.** Each lever mapped to the R8 action-class table.
- **Assumptions.** Dispatch assignment and rostering are not reserved acts, although who may perform a removal varies
  by state (R8 §6, OPEN).
- **Defeater check.** If state law reserves removal assignment or prep scheduling to a licensed director, part of L2
  moves to propose-only. The split would then be about 35–45% executable rather than 49%.
- **Reversal.** A per-state reserved-acts table (OPEN-R8-4) listing scheduling acts as reserved.
- **Materiality.** High for the authority model and for what "autonomous" can honestly mean.
- **Uncertainty.** ±10 pp on the split.

### P01-14 — Pricing is sign-uncertain over an incumbent who already reviews prices (observation)
- **Statement.** Against SCI's wave pricing (core average revenue per service +2.8–3.5% a year against CPI funeral
  +2.7%), the agent's increment on about $2.05B of core funeral revenue ranges from −0.5% to +1.0%: −$10M / +$6M /
  +$21M. The sign is uncertain.
  - Long-run elasticity, including heritage decay, cannot be identified from logs: positivity fails (E394), and
    per-family price randomization is ruled out (R8 §13).
  - So no backtest can certify a pricing policy, and gains in-episode can hide a heritage harvest (PX-DC-2).
  - Cemetery property tiering (L7b, $0 / $5.2M / $21M) carries a better-founded mechanism: the hedonic dispersion is
    $8.3k to $20.1k within one operator (E310, REPORT). But the payoff runs over decades.
- **Evidence.** E208, E225, E310, E340, E384, E385, E386, E394; dossier 8%-price / 3%-volume example (D:88, REPORT).
- **Inference.** Base × admissible range.
- **Assumptions.** The range itself (ASSUMPTION).
- **Defeater check.** At an independent-baseline cluster (B2) with no market price reviews, the upside could be
  larger (1–3%). That is the acquirer's "merchandising and packaging" gain (E225), already counted in B2.
- **Reversal.** A natural-experiment estimate (CA 2013, UK 2021 Order) of long-run share response to price.
- **Materiality.** Medium. Pricing should be scored by a guard first.
- **Uncertainty.** Not bounded within ×3. Missing datum: long-run price elasticity with heritage dynamics.

### P01-15 — Records and compliance tail: the expected cost is about $11M a year at SCI; the recovery upside is unbounded (forecast)
- **Statement.** SCI's own reference class over about 25 years adds to about $282M, roughly $11M a year:
  - Menorah, about $114M;
  - Eden, about $80.5M;
  - the CA AG case, $23M;
  - the Florida estimate, $64.6M.
  - Preventing 20–60% of that gives L7c of $1.1M / $4.5M / $13.5M (the high case allows for events I have not
    counted).
  - The dossier's figure for recovered inventory ($1.875M per cemetery, REPORT) is one-time. Across 506 cemeteries,
    with 10–250 spaces recovered per site at $3–7.5k, it ranges about $15–950M (×60).
  - Reconciliation can also surface liabilities rather than inventory.
- **Evidence.** E295, E298 (EXTERNAL-UNVERIFIED snippets, except the IR-deck $64.6M, which is FACT), E314, E296,
  E304, E305.
- **Inference.** Reference-class annualization.
- **Assumptions.** About 25 years of exposure; the preventable share (ASSUMPTION).
- **Defeater check.** Two or three large events make a thin reference class (Poisson n ≈ 4). The $11M a year could be
  off by ×2 either way.
- **Reversal.** State disciplinary or litigation datasets giving a different rate per site-year (E304, OPEN).
- **Materiality.** Medium in dollars. It is high under loss items 1 and 3: the value here is avoiding harm, and a
  human must verify every space.
- **Uncertainty.** The tail is within about ×3. Recovery is not bounded. Missing datum: the verified rate at which
  recorded-unavailable spaces turn out saleable.

### P01-16 — Which decision classes the gym should score first (design_option)
- **Statement.** Ranking levers by magnitude × agent-executable share × measurability:
  1. **Score first as value classes:**
     - (a) cluster field-labour rostering, dispatch and capacity pooling (L2, L3, L3b): the largest executable pool;
       measurable in hours and miles; exact baselines exist in E387 and R8 §6–7;
     - (b) cemetery development staging and inventory as a stock-flow ledger (L7a): about $11M central at SCI;
       capex-coupled; mining-like;
     - (c) cemetery preneed counselor-time allocation (L5a), scored on recognized property gross profit with
       cancellation marks;
     - (d) back-office and document work (L0).
  2. **Score as guarded classes first, value later:**
     - funeral pricing (sign-uncertain, P01-14);
     - funding choice and preneed (pull-forward, P01-07, P01-08);
     - trust ALM (P01-09);
     - perpetual-care spending (P01-10).
     These need NPV with terminal marks before any value score means anything.
  3. **Score as analysis-only classes:** capital structure, buybacks and M&A at SCI scale (small, board-reserved).
     At cluster B2, M&A selection is the dominant value decision, so a cluster acquisition episode belongs in the
     second wave.
- **Evidence.** P01-02 to P01-15; E387, E395, R8 §17.
- **Inference.** The magnitudes imply the order.
- **Assumptions.** The plan's first loop is a cluster (PU-5), not the whole company.
- **Defeater check.** If the wedge must be "useful with no data" (the precedent in E034), labour rostering needs
  partner logs. Cemetery staging (L7a) can be built from public 10-K scale priors plus synthetic sections, and may
  come first for that reason.
- **Reversal.** Evidence that labour floors make L2 non-realizable (variable labour under about 15% of field hours).
- **Materiality.** High for build order.
- **Uncertainty.** The order between (a) and (b) depends on data access, not magnitude.

### P01-17 — The data that would bound each lever within about ×3 (question)
- **Statement.** These levers are not bounded within ×3 from the available evidence. Each needs one datum:
  - L1: the first-call funnel, giving answer rate by hour and conversion by response latency and heritage status
    (E398: none public).
  - L2 and L0: the variable versus floor composition of field hours, and on-call overtime (R7:478, HR and payroll
    OPEN).
  - L3: SCI's crematory and retort count and the share of cremations it outsources (R7 §7 item 1).
  - L4 and L7b: long-run price elasticity with heritage decay (E386, E394), and hedonic demand by cemetery section
    (E398).
  - L5a and L5b: causal lift in counselor productivity. No evidence exists: Carriage's AI sales tools were introduced
    as a response to Q3-26 cemetery revenue falling 7.8%, and the $2.6M figure for its Q4-25 platform is attribution,
    not incrementality (E233, R7:328–329, D:298).
  - L5c: GA commission and policy crediting schedules, and preneed lapse (R7 §7 item 3; OPEN-R8-2).
  - L6: trustee and adviser fees and trust-level tax drag.
  - L7a: excess developed inventory by section against sales velocity.
  - L7c recovery: the verified saleable-recovery rate.
  - B2: post-acquisition volume retention and independent margins from books rather than REPORT.
- **Materiality.** These are the evidence purchases that would most narrow the thesis range.
- **Resolution.** Each item is a partner-data request, or a records request where R6 lists a route.

## NULL OR BLOCKED RESULT

The result is partly blocked, not null.
- **Bounded within about ×3 of the central value:** the denominators (P01-01); cooler, retort and trade-fill values
  (P01-05); the dossier intake correction (P01-04); perpetual-care headroom (P01-10); the records tail (P01-15).
- **Not bounded within about ×3:** L1, L3 at SCI, L4, L5a–c, L6, L7b, records recovery, and the low side of the SCI
  aggregate. P01-17 names the missing datum for each.
- **Holds anyway:**
  - at SCI, agent-attributable value is single-digit-% of EBITDA in the central case;
  - the largest balances are not the largest levers;
  - reported-earnings pull-forward exceeds any operating lever, so long-dated levers must be scored on NPV;
  - "massive" is supportable only for a cluster assembled from independents, and there it is consolidation value
    rather than agent value.
