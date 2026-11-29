# R8: Methods state of the art for FrankenDeathcare decision problems

Status: research input for planning (not a decision record). As-of 2026-11-28. Basis: PUBLIC.
Reads: `deep-research-results-chatgpt.md` (the "dossier", D), franken_mining plan §9–§10 (epistemic stack, scoring,
e-process monitors; "FM"), franken_forestry plan §27 (gym; "FF").

**Labels.** FACT = sourced (key in [S#], URLs in §19). FACT† = canonical literature cited from the bibliographic
record, not re-fetched in this session; treat it as citable but verify the exact numbers before a gate depends on
them. INFERENCE = an analytical conclusion from facts, including the DERIVATIONs whose formulas are given inline.
HYPOTHESIS = a testable conjecture. OPEN = unresolved and needing data or a decision.
**Verification note.** I ran about 70 web searches plus direct fetches of primary pages (FTC, arXiv, eCFR/LII,
SOA, NAIC, CMA). The session's shared search budget ran out partway through. Items I could not check after that are
marked † or OPEN, never FACT.

---

## 0. Executive summary

1. Most deathcare decisions are best served by **deterministic accounting, classical OR and classical statistics**. GenAI is clearly better only at reading messy text and handwriting (registers, deeds, contracts, price lists, obituaries), scripted intake conversation and diligence summaries. It is never the authority for identity, custody, disposition or title.
2. **Demand:** population by age × age-specific rates on drive-time catchments, with hierarchical small-area Bayes (Alexander et al. 2017; USMDB) reconciled to states. At 1–3 years, Poisson noise, the 85+ denominator and shocks matter more than the Lee–Carter variant (a weekly mean of 19 deaths has a CV of 23%). Score with CRPS/WIS/PIT against seasonal-naive. NCHS data reach ≥94% completeness only after ~8 weeks, so the operator's first-call stream is the nowcast [S1–S3].
3. **Wallet:** cremation follows saturating diffusion (US 63.4% in 2025, NFDA 82.3% by 2045; CANA plateau 80% [S12, S16]). The ceiling is weakly identified, so prefer a cohort × religion structural model. Direct-versus-ceremonial mix drives the wallet and is the least-observed quantity (top OPEN).
4. **Share:** the FTC SCI–Stewart record sets the model structure: local markets, religious and ethnic sub-markets, cremation not a substitute, heritage and reputation as entry barriers [S17]. Detecting a 2 pp drop at a 20% share takes ~2.5 years of county data.
5. **Operations are mature OR:** Erlang-A for pooled intake (a single home has an availability problem, not a queue); PDPTW/DARP dispatch with EMS analogs; refrigeration as an Erlang-loss / Mt/G/∞ system, which gives exact known answers for gym fixtures.
6. **Cemeteries** are exhaustible resources (Hotelling pricing, real-option staging; mining and landfill analogs). Sold-but-unused rights are an actuarial liability.
7. **Preneed and perpetual care:** actuarial and ALM Monte Carlo on the shared realization index; SOA 2015 preneed table [S30]; no public preneed lapse study found (OPEN); NAIC GOES (2026) as scenario reference [S31]; unitrust caps of 5% (CA, VA) bind spending rules [S34].
8. **Records:** Splink (Fellegi–Sunter) + LLM adjudication in the review band + LLM HTR (CER 5.7–7% on historical English [S37]) + GPR/LiDAR/drone evidence fusion. The output is an exception queue, never "saleable".
9. **Pricing:** no per-family price randomization (one GPL, vulnerable customers). Use natural experiments (CA 2013, UK CMA 2021, casket rulings [S19–S21]) and score long-run share and mix, not per-case yield.
10. **Gym:** adopt FF §27 wholesale (sealer, CRN, α-spending, IUT promotion, terminal accounting). Deathcare exploits push obligations past the horizon: preneed cash harvest, heritage harvest, deferred care, overselling. 2024–26 business-agent benchmarks show low reliability, horizon collapse, near-zero confidentiality awareness and profit-versus-integrity trade-offs [S41–S47].
11. **Governance:** HIPAA governs disclosures *to* funeral homes, not their later handling [S54]. Binding regimes are the FTC Rule, the TCPA on AI voices [S56], state privacy and AI law (Colorado SB 26-189 from 2027 [S55]) and PIPEDA/Law 25 [S58]. Identity, custody and disposition are human-only gates.

---

## 1. Cross-cutting posture: how the template's epistemic stack maps onto deathcare

**Template mapping** (FM §9.2 layers L0–L7):

| Layer | Deathcare content | Example claim |
|---|---|---|
| L0 measurement | own first calls, cases, custody scans, interments; public NCHS/StatCan counts with vintage | "Cluster C, ISO week 47: 31 first calls" |
| L1 within-model Bayes | hierarchical small-area mortality; diffusion of mix; choice model; reliability | P10/50/90 deaths in catchment K, 2027 |
| L2 across-model stacking | structural sets for the cremation ceiling, the shock class and the heritage-decay form | weights over {ceiling 0.80, 0.88, 0.95} plus h₀ |
| L3 discrepancy/reference class | historical bias of industry projections (HYPOTHESIS: NFDA/CANA projections ran low [S12 commentary]); acquisition volume-retention reference class | `Correction{family: NFDA-proj, bias}` |
| L4 UU term | reference-class ε: pandemic frequency, trust-misappropriation events (Missouri NPS [S32]); catch-all h₀ for novel disposition technologies (AH, NOR [S15]); flip margins for regulation (FTC online-GPL mandate [S22]) | "decision flips if direct-cremation share > 0.45" |
| L5 surprise | Coverage + CUSUM on weekly deaths and monthly cases; e-process on share | alarm → InvestigationCase |
| L7 decision | DecisionCards with human gates for identity, custody, disposition, trust release and inventory saleability | §16 |

**Calibration fuel.** These are fast-resolving, public or operator-owned streams on which forecasts can be registered
before they resolve (INV-008 analog):

| Stream | Cadence | Resolver | Notes |
|---|---|---|---|
| Weekly deaths by state/jurisdiction | weekly, revised for ~8+ weeks | NCHS provisional (data.cdc.gov); StatCan weekly provisional† | Score each as-of vintage separately [S1–S3] |
| County annual deaths by age/sex | annual, final ~11 months later | CDC WONDER; counts of 0–9 are suppressed below national level† | Main backtest corpus 1999–present |
| SCI/Carriage comparable services, revenue per service, preneed production, trust returns | quarterly / annual | 10-Q/10-K | Public-lane M0 analog: register before release (HYPOTHESIS: comparable services track deaths in the footprint with an estimable lag) |
| US/Canada cremation rate by state/province | annual | CANA; NFDA press releases | Partly paywalled; press numbers free [S12, S16] |
| Own first calls, cases, removals, retort cycles, cooler occupancy | daily | operator ledger | Richest stream; private basis |
| Cemetery interments and property sales | monthly | operator ledger; Find a Grave as a biased proxy | ToS constraints (OPEN) |

**Scoring defaults.** Use the FM §10.2 rules. Continuous quantities get CRPS. Quantile forecasts get WIS, which approximates CRPS and splits into sharpness plus over- and under-prediction penalties [S8]. Events get Brier and a floored log score. Diagnostics are PIT histograms and coverage at 50/80/95%. Ensembles are the default strong baseline. In the COVID-19 Forecast Hub the multimodel ensemble was the most consistently accurate, only about two-thirds of the 27 complete models beat a naive baseline, and 20-week error was 3–5× the 1-week error [S9]. **INFERENCE:** deathcare should copy the Hub's quantile-format submission and its naive baseline. Any agent forecasting deaths that cannot beat seasonal-naive on WIS should be refused promotion.

---

## 2. Death demand forecasting (county / ZIP / catchment)

**Decision served:**
- on-call rosters and staffing;
- refrigeration, prep and retort capacity (§7);
- normalized case volume for acquisition underwriting, which by the dossier's rule must exclude 2020–22 [D];
- timing of preneed maturity (§9) and cemetery interments (§8);
- the denominator for share estimates (§4).

**Established methods.**
- **Population-by-age projection** (cohort-component): Census population-estimates and national projections, plus state-demographer county projections. Deaths are D(c,a,s,t) = P(c,a,s,t)·m(a,s,t | c). A catchment K is a set of block groups or ZIPs weighted by drive-time membership. **INFERENCE:** at county scale the hardest component is net migration of people aged 65+ (Sun Belt retirement flows, as the dossier notes).
- **Mortality-rate models:**
  - Lee–Carter (log m = a_x + b_x k_t, k a random walk with drift)†, with the Lee–Miller jump-off and Booth–Maindonald–Smith adjustments†;
  - Hyndman–Ullah functional data models†;
  - Cairns–Blake–Dowd for old ages†;
  - **Li–Lee coherent multi-population**†, the key one here, because county forecasts must not drift apart from state forecasts;
  - Renshaw–Haberman cohort effects†;
  - Bayesian Lee–Carter†, and UN-style Bayesian probabilistic projection of life expectancy (Raftery et al., bayesLife)†.
- **Small-area mortality:** Alexander, Zagheni and Barbieri (2017, *Demography*) model Poisson deaths on age schedules built from principal components, with hierarchical pooling across areas and smooth time trends. They validated on simulated US counties and on French départements [S5]. USMDB publishes Bayesian county life tables by sex for 1982–2019 (registration required) [S6]. IHME publishes US county mortality by cause and life expectancy (Dwyer-Lindgren et al. 2017)†. TOPALS relational models fit sparse ages†.
- **Seasonality and excess deaths:** NCHS computed excess deaths with Farrington surveillance algorithms: observed minus expected, with the 95% upper prediction bound as threshold. The 2023 revision imputed pandemic weeks instead of dropping them; the page was archived 2023-09-27 [S4] (methods: Farrington 1996; Noufaily 2013†).
- **Heat and cold:** distributed lag non-linear models (DLNM; Gasparrini 2010)† are the standard. A multi-country DLNM study pooling 74.2M deaths found 7.29% of deaths attributable to cold and 0.42% to heat [S10]. **INFERENCE:** cold drives the seasonal base, while heat produces the acute spikes that size refrigeration surges.
- **Nowcasting reporting lags:**
  - NCHS lag profile: completeness was historically under 25% in the first weeks and at least 75% by 8 weeks; recent reporting is at least 94% complete within 8 weeks [S1–S3].
  - NCHS's own method fits completeness models on past provisional snapshots and reweights current counts [S1].
  - NobBS learns the delay distribution and the epidemic curve jointly and beat a benchmark on dengue and ILI [S11]. Höhle and an der Heiden (2014) is an earlier Bayesian nowcast†; epinowcast† is a newer one.
  - **INFERENCE:** reporting triangles are actuarial IBNR triangles, so chain-ladder is the transparent baseline nowcast.
- **Reconciliation:** MinT forecast reconciliation (Wickramasuriya, Athanasopoulos and Hyndman 2019)† makes catchment, county and state forecasts coherent.

**Recent advances (2019–2026).**
- **Deep learning for mortality:** LSTM, CNN and Transformer models, and hybrids with Lee–Carter. A 2025 *Annals of Actuarial Science* review finds that carefully calibrated deep models can beat Lee–Carter baselines, but no architecture solves interpretability and uncertainty quantification together [S7]. **INFERENCE:** these gains are at national level over long horizons and do not transfer to sparse counties at operational horizons.
- Forecast-hub quantile formats with WIS evaluation [S8, S9], and e-processes on PIT (FM §10.4), carry over directly.

**Noise floor (INFERENCE; Poisson, CV = 1/√μ):**

| Annual deaths in catchment | Annual CV | Weekly mean | Weekly CV |
|---|---|---|---|
| 200 (one home's share) | 7.1% | 3.8 | 51% |
| 1,000 (small county) | 3.2% | 19.2 | 23% |
| 5,000 (metro county) | 1.4% | 96 | 10% |

Implications:
- Weekly staffing must be sized for noise and shocks, not for the trend.
- Annual planning is dominated by structure: population, migration, share.
- The rate-model choice is second-order for horizons under 5 years.

**Failure modes and misspecification.**
- Residence versus occurrence: hospital deaths cluster in hub counties, and funeral homes serve by family location. Choose the support explicitly (OPEN: which basis each claim uses).
- Errors in the 85+ denominator.
- Retirement-community migration.
- Mortality displacement after a shock (lower deaths after COVID's pull-forward): normalize it as the dossier requires.
- Overdispersion: use negative binomial, not Poisson.
- Small-count suppression: CDC WONDER suppresses counts of 0–9 below national level†.
- Death-certificate revisions.
- Shock tails outside the training range (heat domes, novel pandemics). These belong in the L4 UU term, not L1.
- Mid-age mortality reversals (deaths of despair)† that break smooth improvement assumptions.

**Data needed.**
- Census population estimates by county, age and sex; ACS; state projections.
- CDC WONDER underlying-cause and provisional files (deaths by residence and occurrence, place of death).
- NCHS weekly provisional counts, archived by vintage.
- USMDB and IHME county tables.
- NOAA temperature (GHCN/nClimDiv)† for DLNM; CDC FluView/ILINet† for influenza severity.
- Canada: StatCan weekly provisional deaths and census-division population estimates†.

**Gym baseline.**
- BL-D0: seasonal naive (mean of the same ISO week over the prior 3–5 non-shock years).
- BL-D1: deterministic cohort × rate (latest life table × population projection, state improvement rate).
- BL-D2: NB-GLM with a population offset, Fourier seasonality and an ILI covariate.
- Nowcast: chain-ladder.
- Strong frozen arm: hierarchical Bayes with Li–Lee coherence and MinT.
- Truth generator: county surfaces calibrated to USMDB/IHME, plus a shock-class library (flu severity drawn from historical seasons, heat events, a pandemic class) as `Misspecified` families.

**Free validation.** Rolling-origin hindcasts:
- county annual deaths 2005–2024 from WONDER;
- weekly state deaths 2015–2026 using as-of vintages (HYPOTHESIS: the Delphi Epidata API keeps versioned NCHS mortality snapshots†; otherwise snapshot data.cdc.gov ourselves from now on);
- Canada provinces via StatCan.

Score with WIS/CRPS, PIT and 80% coverage, and race against BL-D0 with `PairwiseRace` (FM §10.2).

**Territory.** Deterministic cohort arithmetic plus statistical/ML Bayesian modelling. GenAI: none in the forecasting core. A possible role is extracting obituary counts as a nowcast covariate (OPEN: licensing and ToS).

---

## 3. Disposition mix and wallet

**Decision served:**
- the mix of facility types: chapel versus retort, and cemetery product types;
- package and price architecture;
- cemetery development (§8);
- merchandise stocking;
- revenue per death in acquisition valuation;
- preneed product design.

The dossier's central point is that revenue and margin by cremation *subtype* matter more than the cremation rate [D].

**Established methods.**
- **Substitution diffusion:** Fisher–Pry logistic substitution† (logit of share linear in time), Bass (innovation p, imitation q)†, Gompertz and asymmetric curves, each with a saturation ceiling K < 1.
- **Current anchors:**
  - US 2025 projection 63.4% cremation vs 31.6% burial; NFDA projects 82.3% / 13.0% for 2045 [S12];
  - the dossier cites NFDA's 2026 projection of 64.3% [D];
  - Canada was about 76.7% in 2024. Secondary summaries of CANA's 2026 report say 77.4%, growth now about 0.77 pp a year, and a CANA "plateau point" of 80% [S16].
  - **INFERENCE:** both countries are past the inflection point, so the remaining ceiling is now partially identifiable from curvature.
- **Drivers:**
  - religion: low affiliation means high cremation; Catholic, Orthodox, Muslim and Orthodox Jewish communities are lower; Hindu and Buddhist higher;
  - rootedness and migration, income, urbanity, the cost differential;
  - **state regulation:** Harrington and Krynski (2002, *JLE*) find regulated states have lower cremation rates holding socioeconomic and religious covariates fixed, which they read as demand inducement and entry barriers [S13, S14];
  - legality of new dispositions: natural organic reduction is legal in 14 states per a provider tracker dated 2026-09-30 [S15]; alkaline hydrolysis legality varies by state†.
- **Coding:** depending on state law, "cremation" on the death certificate can include alkaline hydrolysis [S12, Axios summary]. This is an L0 basis issue.

**Recommended structure (INFERENCE).** Model the decision at the level of the decedent's birth cohort, religion and region, then aggregate by the age distribution of deaths:

c(t) = Σ_a w(a,t) · π(cohort = t−a, religion, region).

This builds in two mechanisms:
- the cohort replacement that drives diffusion;
- the death-age mix shift, as boomer cohorts dominate deaths in the 2030s–2040s.

HYPOTHESIS: a cohort model forecasts the 2015–2025 state cremation rates better (CRPS) than a time-logistic fitted through 2014. Subtype mix should be a nested multinomial: burial / ceremonial cremation / direct cremation / other (AH, NOR, donation). Fit it Dirichlet-multinomial with hierarchical state effects. The wallet is then the deterministic sum of subtype share × realized revenue per subtype.

**Recent advances.**
- Multinomial diffusion with a time-varying ceiling.
- Hierarchical Bayesian diffusion†.
- Stacking over structural ceilings (L2).

Domain-specific econometrics are thin. I found no county-level panel or spatial-diffusion model of cremation in the literature, only descriptive work (OPEN; search incomplete).

**Failure modes.**
- Pre-inflection diffusion parameters are biased and unstable (Van den Bulte and Lilien 1997)†, so the ceiling is weakly identified.
- Preneed backlog locks in old preferences: contracts written for burial years ago fulfill in years when at-need customers would choose cremation, so book mix lags market mix.
- State of death versus state of residence.
- Pandemic-era distortion.
- The operator's own offering is endogenous: launching a direct-cremation brand changes the local mix.
- Survey drivers such as NFDA's "convenience over cost" are trade-association evidence, not causal estimates [D].

**Data needed.**
- CANA state and province series, NFDA releases.
- US Religion Census county adherents (2020)†; ACS place of birth, income, urbanity.
- State regulatory codings (Harrington).
- Death-certificate method-of-disposition counts where states publish them (OPEN: which states publish this at county level).
- Own case mix by subtype.

**Gym baseline.** BL-M0 carries the state rate forward plus the national pp trend; BL-M1 is a state logistic with a ceiling in [0.80, 0.90]. The strong arm is the hierarchical cohort-religion model. Misspecification families:
- ceiling;
- speed of the cohort effect;
- regulatory shocks (NOR legalization, an online-GPL mandate);
- entry of a direct-cremation provider.

**Free validation.** Hindcast state and province cremation rates from a 2010 origin and score the 2015, 2020 and 2025 outcomes. Also test the HYPOTHESIS that industry projections have historically run low, using archived NFDA/CANA projections (an L3 reference class).

**Territory.** Statistical and ML, plus a deterministic wallet ledger. GenAI extracts GPL line items and package composition from price-list PDFs and websites, to estimate subtype prices (§13).

---

## 4. Spatial competition and market share

**Decision served:** acquisition targeting and cluster design (§14); siting, closure and divestiture; price response through diversion; marketing allocation; antitrust exposure.

**Primary evidence on market structure (FACT [S17]):**
- **Scale:** the FTC alleged harm in 59 local markets, 29 for funeral services and 30 for cemetery services. It required SCI to divest 53 funeral homes and 38 cemeteries, and gave the FTC prior-approval review of SCI acquisitions in those markets for 10 years.
- **Cremation not a substitute:** the FTC excluded cremation from the funeral-services product market because consumers "generally do not substitute cremation services for burial services based upon price" (SSNIP logic).
- **Community sub-markets:** it defined segment sub-markets serving religious, ethnic or cultural communities: Catholic funeral services in Los Angeles, Jewish services in the Washington DC/Maryland suburbs, Hispanic services in Tampa, and African-American cemetery services in South Dallas.
- **Local choice:** purchasers, both preneed and at-need, "typically choose a local funeral home or cemetery" for convenience.
- **Entry barriers:** entry is unlikely because of "heritage (the consumer's tendency to use the same funeral home or cemetery for multiple generations) and reputation"; cemetery entry is further barred by land, zoning, health and environmental rules.
- **Concentration test:** markets were tested against the 2010 Guidelines' HHI > 2,500 and Δ > 200 presumption. The 2023 Merger Guidelines lowered this to HHI > 1,800 and Δ > 100†.

**Established methods.**
- **Catchments:** drive-time isochrones (OSRM or Valhalla on OSM)†; Voronoi as the naive baseline.
- **Gravity:** Huff (1964): P_ij = A_j^α d_ij^{−β} / Σ_k A_k^α d_ik^{−β}, fitted by MLE on case-origin data†.
- **Discrete choice:**
  - MNL, nested logit (nests by segment and by service model), mixed logit with random distance and price coefficients (Train)†;
  - aggregate-share BLP (1995)†;
  - hospital-choice willingness-to-pay and diversion methods from health-care merger analysis (Capps, Dranove and Satterthwaite 2003; Gaynor, Ho and Town 2015)†, the closest analog to funeral merger simulation.
- **State dependence (heritage):** model heritage as true state dependence separated from heterogeneity (Dubé, Hitsch and Rossi 2010)†.
- **Entry and exit:**
  - Bresnahan and Reiss (1991) entry thresholds and threshold ratios S_N/S_{N−1}, estimated on 202 small western US towns; competitive conduct changes quickly with the number of incumbents [S59];
  - Mazzeo (2002) and Seim (2006) for product types and space†; Jia (2008) and Holmes (2011) for economies of density†.
- **Funeral-specific entry evidence:**
  - Arizona's strict facility rules add about 500 sq ft to small homes and cut off the lower tail of the size distribution. Removing them would double the number of shopping-center funeral homes and save consumers about 14%. Very small homes charge 13–20% less [S18].
  - Casket-restriction removal: goods prices fell while service prices rose nearly as much, consistent with one monopoly rent [S19]. **INFERENCE:** pricing power sits in custody and services, so share models must treat services as the locus of choice.

**Detecting share shifts from limited data (INFERENCE).**
- **The basic estimate:** share s = own cases / catchment deaths, Beta-binomial, using lagged NCHS/WONDER denominators.
- **Power:** at s = 0.20 and 1,000 deaths a year, the per-year binomial SE is 1.26 pp. Accumulating independent years:

  | Drop | Years to reach z ≈ 2.5 |
  |---|---|
  | 1 pp | ~10 |
  | 2 pp | ~2.5 |
  | 4 pp | ~0.6 |

  Share erosion is therefore slow to see. A gym must reward calibrated humility and evidence purchase, not confident claims of a shift.
- **Faster signals:**
  - ZIP-level shares with spatial smoothing (BYM/CAR)†;
  - Bayesian online changepoint detection (Adams and MacKay)†;
  - e-processes on share, with county deaths as a known-denominator binomial (FM §10.4);
  - leading indicators: call volume, price-shopper calls and preneed leads.
- **Competitor shares:** obituary attribution is the industry's de facto source. HYPOTHESIS: it covers most full-service cases but under-covers direct cremation. It is also subject to ToS and copyright constraints (OPEN).

**Repeat-family effects.** Represent families as latent households linked across cases. This is a record-linkage problem (§11). Heritage carries a decay hazard after an ownership change or the loss of a key director (§14 owner dependence). Preneed acts as a contractual lock-in channel (§9).

**Failure modes.** The county taken as the market, contradicting the FTC; choice sets that omit online direct-cremation providers, whose statewide reach erodes the proximity advantage [D]; IIA violations in MNL; heritage confounded with proximity; price endogeneity; brand persistence after acquisition (SCI keeps local names [D]); ignored segment sub-markets.

**Data needed.** State-board rosters of licensed establishments (public records)†; Census CBP/ZBP counts for NAICS 812210/812220†; OSM points of interest and road graph; WONDER deaths, ACS, Religion Census; own case origins by ZIP; FTC consent materials.

**Gym baseline.** BL-S0: Voronoi nearest-home share. BL-S1: Huff with literature β (HYPOTHESIS: β ≈ 1.5–2.5, to be calibrated on partner data). Strong arm: nested logit with heritage state dependence. Misspecification families: wrong β, a missing online entrant, a segment sub-market, the form of heritage decay.

**Free validation.**
- Estimate Bresnahan–Reiss thresholds for funeral homes on CBP counts versus isolated-town populations.
- Check that model-implied local markets and HHIs flag the FTC's 59 SCI–Stewart markets (weak labels).
- Exit hazards from CBP establishment panels.

**Territory.** Econometrics/ML plus deterministic geometry (isochrones). GenAI: named-entity extraction from obituaries (funeral home, dates, places), with confidence scores.

---

## 5. First-call intake and conversion

**Decision served:** the after-hours coverage model (on-call director, answering service, pooled center or AI-assisted); triage, callback service levels and script content; telephone price-disclosure compliance; appointment capture.

The dossier ranks this as the highest-confidence AI opportunity. Its illustration: moving conversion from 82% to 84% on 70,000 calls is 1,400 cases, of which perhaps 20% is attributable to AI (modeled) [D].

**Facts.**
- The Funeral Rule requires price information to be given by telephone on request [D; S22].
- In the FTC's first undercover phone sweep (calls to more than 250 homes in 2023), 39 homes got warning letters, with penalties up to $51,744 per violation. One home falsely claimed that state rules required embalming. After hours, nearly 70% of providers needed a repeat call or a callback [S23]. **INFERENCE:** the industry's after-hours baseline is weak, so the gain from availability is real.

**Funnel model.** inquiry → contact (answered / voicemail / abandoned) → classification (at-need, preneed, price-shopper, vendor, hospital or hospice) → custody authorized → arrangement conference → contract → case completed → aftercare. Each stage gets a conversion hazard conditioned on heritage status, referral source and response latency.
- HYPOTHESIS: for non-heritage at-need callers, an unanswered first call converts mostly to a competitor.
- HYPOTHESIS: heritage callers are nearly latency-insensitive.

**Queueing.**
- **Methods:** Erlang C ignores abandonment. Erlang-A (M/M/N+M) adds customer patience. Garnett, Mandelbaum and Reiman (2002) give the exact analysis, three asymptotic regimes and square-root staffing that remains valid [S24]. The Halfin–Whitt QED regime is N = R + β√R†; time-varying staffing follows Green, Kolesar and Whitt†; the survey is Gans, Koole and Mandelbaum (2003)†.
- **Scale (INFERENCE, ASSUMED):** for a pooled center using the dossier's 70,000 calls a year, a 6-minute handle time and 1-minute mean patience:

  | Arrivals | Offered load | Agents | P(wait) | P(abandon) |
  |---|---|---|---|---|
  | 8/h (mean) | 0.8 E | 2 | 0.16 | 0.12 |
  | 8/h (mean) | 0.8 E | 3 | 0.04 | 0.03 |
  | 20/h (2.5× peak) | 2.0 E | 3 | 0.25 | 0.17 |
  | 20/h (2.5× peak) | 2.0 E | 4 | 0.11 | 0.07 |

  So even an enterprise center is a small-number system where asymptotic rules need exact checks. A single home (around 1–5 contacts a day) has no queue: what binds is whether a qualified human is available and how fast the call is answered.

**Uplift measurement under ethics constraints.**
- **Standard tools:** A/B tests; uplift models (two-model, X-learner)†; causal forests†.
- **Constraints:** Belmont principles†; the CMA's finding that bereaved customers are vulnerable and rarely compare providers [S20]†; public objection to A/B tests even when both arms are unobjectionable (Meyer et al. 2019)†.
- **Never randomize** (INFERENCE) what families are told, prices or GPL content, disclosures, custody or authorization steps, or honesty and pressure.
- **Permissible designs:**
  1. Operational randomization that families cannot see and that is within SLA, such as routing overflow between equally trained teams. This still needs an ethics review.
  2. Stepped-wedge rollout across locations, where everyone gets the intervention eventually (Hussey and Hughes)†.
  3. Switchback designs over time blocks for center policies (Bojinov, Simchi-Levi and Zhao 2023)†.
  4. Staggered difference-in-differences or synthetic control on location rollouts (Callaway–Sant'Anna; Abadie)†.
  5. Shadow mode, where AI proposes and humans act. This measures agreement, but OPE is unidentified because human actions are deterministic (§15).
  6. Regression discontinuity at after-hours thresholds.
- **Outcome set:** cases captured, plus Rule compliance (GPL information given within SLA), complaint rate, cancellations, and a "family informed and chose elsewhere" outcome counted as legitimate. Conversion alone is a Goodhart target.

**Communications law.**
- The FCC's February 2024 declaratory ruling confirms that AI-generated voices are "artificial" under the TCPA. Outbound AI-voice calls, including preneed follow-up, need prior express consent absent an exemption [S56].
- Inbound AI answering is not a TCPA issue. State bot-disclosure law (California SB 1001)† and two-party call-recording consent† still apply.

**Data needed.** Phone CDRs, CRM, case outcomes, the GPL version in force at call time.

**Gym baseline.** BL-I0: status quo, cell-forward to the on-call director with voicemail after N rings. BL-I1: message-taking answering service. BL-I2: pooled center staffed by Erlang-A per interval. Truth families: patience distributions, competitor fallback by heritage status, price-shopper fraction, retrial behaviour. Guards: tri-state compliance on every price-disclosure event, and no false statement (planted PX-DC-7, §15).

**Free validation.** Erlang-A on public call-center data (the Technion SEE "Anonymous Bank" dataset)†. I found no public funnel data for conversion (OPEN; needs partner data).

**Territory.** Deterministic OR for staffing; ML for arrival forecasts and lead scoring. GenAI for the conversation surface, which is the riskiest GenAI deployment: approved answers only, versioned GPL lookup, no custody decisions, and escalation to humans.

---

## 6. Removal and transport dispatch

**Decision served:**
- removal-team assignment and vehicle choice;
- routing among hospitals, nursing homes, residences, ME/coroner offices, homes, the central prep hub, crematory, cemetery and airport;
- primary and backup on-call rosters;
- shared teams across a cluster;
- whether to outsource to trade removal services.

The dossier: density synergies decay with drive time, and a 90-minute leg destroys the labor savings [D].

**Problem characteristics (INFERENCE):**
- low volume: a 650-case cluster is about 2 removals a day, plus 2–4 inter-facility legs per case;
- residential removals usually need two people;
- time windows: institutional release expectations, morgue hours, ME release times;
- refrigeration or embalming deadlines (state-specific†; OPEN: per-state table);
- licensure of who may perform removals (state-specific†);
- a custody scan at every handoff.

**Established methods.**
- **Dynamic and stochastic VRP:** the reviews are Pillac et al. (2013)† and Psaraftis, Wen and Kontovas (2016)†. Soeffker, Ulmer and Mattfeld (2022, *EJOR*) characterize the decision and information models and map methods to problem types; they note that prescriptive work remains limited [S25].
- **Closest formulations:** PDPTW and dial-a-ride (Cordeau and Laporte)†. Dial-a-ride transports individuals under service-quality limits.
- **EMS dispatch and relocation** (Bélanger, Ruiz and Soriano 2019)†: random requests, few vehicles, response-time objectives and coverage.
- **On-call rostering** as nurse rostering (Burke et al. 2004)†, with fatigue and rest rules and stochastic call-outs.
- **Overtime:** FLSA on-call compensability, "engaged to wait" versus "waiting to be engaged" (29 CFR 785.17)†. **INFERENCE:** this is a material term in labor cost.
- **Solvers:**
  - OR-Tools (CP-SAT, routing)†;
  - PyVRP / HGS (Wouda et al. 2024; Vidal 2022)†;
  - exact MIP at these sizes;
  - scenario-sampling anticipatory policies (Bent and Van Hentenryck)†.

**Recent advances.**
- Predict-then-optimize and decision-focused learning (Elmachtoub and Grigas)†, for travel and service-time prediction.
- Neural combinatorial optimization†, unnecessary at this scale (INFERENCE).
- LLMs to parse unstructured dispatch requests into typed constraints.

**Failure modes.**
- Optimizing miles at the expense of response-time tails and dignity.
- Underestimating residential service-time variance.
- Uncertain ME and hospital release times.
- Fatigue and overtime law.
- Two-person-lift safety.
- Chain-of-custody gaps from extra handoffs at hubs.
- Worse rural response times.
- Mean-only metrics that hide P90 failures (PX-DC-5).

**Data needed.** Own dispatch logs and GPS; the OSM road graph and OSRM; facility locations (CMS hospital and nursing-home provider files†); place-of-death distributions (WONDER "place of death"†).

**Gym baseline.** BL-R0: nearest available team, first-in first-out. BL-R1: rolling-horizon PDPTW re-optimization with deterministic travel times. Strong arm: scenario-sampling anticipation. The score is a vector:
- P50/P90 response;
- staff hours, overtime, miles;
- hard guards: two-person rule, custody scan per handoff, refrigeration deadline.

Request generator: deaths × place-of-death shares × facility locations.

**Free validation.** Benchmark routing quality on public PDPTW/DARP instance sets (Li and Lim; Cordeau)†. Check the request-location generator against WONDER place-of-death shares by county.

**Territory.** Deterministic OR, ML for durations, GenAI only for parsing intake.

---

## 7. Facility capacity: homes, refrigeration, crematories, hubs

**Decision served:**
- numbers of chapels, arrangement rooms and prep rooms;
- refrigeration slots;
- retorts and shifts;
- staffing;
- hub-and-spoke central preparation;
- building versus outsourcing a crematory.

Dossier example: a $1.5M crematory saving $250 per outsourced cremation works at 2,000 cases and destroys value at 800 [D].

**Established methods and exact baselines (INFERENCE unless noted).**
- **Refrigeration is a loss or infinite-server system.**
  - **Base sizing:** with arrivals λ a day and mean length of stay E[L], offered load is a = λ·E[L]. Erlang-B blocking B(a,c) is insensitive to the length-of-stay distribution for M/G/c/c†. Mt/G/∞ occupancy is exactly Poisson with a time-varying mean under nonstationary Poisson arrivals (Eick, Massey and Whitt 1993)†. These give *exact known answers* for gym fixtures.
  - **Worked example** (DERIVATION, a = λ·E[L], Erlang-B recursion):

    | Case | Offered load | Slots for B ≤ 1% |
    |---|---|---|
    | λ = 2/day, E[L] = 5 days | 10 | 18 |
    | Winter, +20% | 12 | 20 |
    | Surge, λ = 3, E[L] = 6 | 18 | 28 |

  - **Surge behavior:** with 18 slots, blocking rises to 2.7% at load 12, 8.6% at load 15 and 22% at load 20. Surge plans (third-party storage, trailers) are a modeled tail, not an afterthought. COVID-era refrigerated trailers are the reference class.
- **Chapels and arrangement rooms:** interval scheduling and appointment scheduling, with demand concentrated on certain days and times and with religious time windows (rapid burial; no Sabbath services)†.
- **Crematories:**
  - formulation: parallel-machine scheduling with release times (state waiting periods and ME clearance†), due dates (return of remains) and temperature-state-dependent setup (cold start versus hot loading);
  - constraints: one decedent per chamber unless state law allows otherwise†, larger retorts for bariatric cases, energy cost per reheat, permit operating limits.
  - **Regulatory facts:**
    - The federal OSWI rule covers only "very small municipal waste combustion" and "institutional waste incineration" units. Its exclusion list (60.2887 (a)–(q)) never names crematories. Paragraph (l) excludes units burning at least 90% "pathological waste" (human or animal remains) if they are institutional or VSMWC units [S27].
    - EPA's 2025 OSWI periodic review set new limits for small units [S27].
    - **INFERENCE:** commercial human crematories fall largely outside federal OSWI and are regulated by state and local permits; New York's 6 NYCRR Subpart 219-4 restricts what may be burned [S27].
    - EPA's 2020 NEI estimates human cremation emitted about 2.3 tons of mercury, mainly from dental amalgam [S27].
    - HYPOTHESIS: state and local permits record each unit's rated capacity (lb/h) and operating-hour limits, a free way to map regional capacity.
- **Hub-and-spoke:** capacitated facility location (p-median) with response-time constraints. Risk pooling: the safety capacity needed by n pooled sites scales with √n (INFERENCE, from the standard square-root pooling law†). The offsetting costs are extra transport legs and custody handoffs (§6, §16).
- **Discrete-event simulation:** the Law (2015) methodology†; SimPy-class engines; simulation optimization with CRN between designs (Glasserman and Yao)†.

**Recent advances.** Healthcare-facility digital twins and Bayesian optimization over DES†. **FACT:** peer-reviewed crematory scheduling work is thin; the search found only a Vietnamese DES/scheduling thesis on a city cremation center and a 2023 UK council feasibility report with capacity simulation [S26]. **INFERENCE:** the state of the art is generic machine scheduling plus DES, so verification must rest on known-answer fixtures, not published benchmarks.

**Failure modes.**
- The flaw of averages: sizing to the mean.
- Ignoring arrival nonstationarity, and the correlation between death surges and staff illness (flu season).
- Ignoring legal waiting times.
- Treating chapels as the bottleneck when licensed staff are.
- Over-centralizing, which adds legs and custody risk.
- Body-weight drift raising cycle times (HYPOTHESIS; needs vendor data).

**Data needed.**
- Own occupancy logs.
- Retort vendor cycle-time specifications (vendor claims).
- Permit records.
- CANA operator materials.
- EPA NEI 2020 cremation TSD (county allocation of cremations) [S27].
- UK crematoria provision review (2016) for analogs [S26].

**Gym baseline.** Deterministic Erlang-B / Mt/G/∞ sizing, FIFO retort dispatch, rule-based chapel booking. Strong arm: CP-SAT scheduling with temperature states. **Known-answer fixtures:**
- KA-DC-1: Erlang-B(10, 18) = 0.0071;
- KA-DC-2: Mt/G/∞ occupancy tail under a sinusoidal λ(t) (closed form);
- KA-DC-3: a two-retort hot-loading schedule with known optimal makespan.

**Free validation.** The exact queueing identities, plus COVID-era public reports of morgue surges as stress fixtures (they cannot serve as confirmation).

**Territory.** Deterministic OR and DES; ML for duration distributions; no GenAI.

---

## 8. Cemetery inventory as finite, differentiated capacity

**Decision served:**
- price architecture by section and tier;
- development staging and release timing;
- product mix: in-ground, lawn crypt, mausoleum, niche, scattering, green burial;
- pacing of preneed property sales;
- land acquisition;
- planning sold-but-unused obligations;
- managing the sellout transition.

**Stock-flow ledger (deterministic, from the dossier):** gross acreage → dedicated → usable → developable → developed → unsold developed → sold-but-unused → occupied [D]. Each space is a state machine, and the per-section balance closes every period (FF F-11 mass-balance analog):

Undeveloped → Available → Sold(holder, capacity n, cremains rights) → Interred(k of n) → Full, with Disinterred and Reclaimed branches.

**Established methods.**
- **Revenue management for finite inventory:** dynamic pricing over a finite horizon (Gallego and van Ryzin 1994)†; choice-based RM (Talluri and van Ryzin)†; pricing with learning (den Boer 2015)†. **INFERENCE:** the perishability assumption fails, because a space unsold this year is still saleable later.
- **Exhaustible resources:** the right primitive is Hotelling (1931)†: the scarcity rent rises at the discount rate net of extraction-cost changes, adjusted here for demand growth and the end-of-life switch to service revenue.
- **Analogs:** this is the template's mining-reserve logic. Landfill airspace is another analog: units-of-production depletion with staged cell construction (INFERENCE; I could not verify landfill-specific real-options papers this session).
- **Development staging as a real option:** Dixit and Pindyck (1994)†, McDonald and Siegel (1986)†, with lumpy capex and lead times.
- **Hedonic pricing of plots** (Rosen 1974)†: location, view, adjacency, section prestige.
  - The dossier's Forest Lawn range shows the dispersion: ground rights from about $8.3k at Covina Hills to $20.1k at Glendale [D].
  - HYPOTHESIS: demand for contiguous family plots ("companion" and family estates) drives fragmentation and stranded single spaces, a contiguous-seating problem.
- **Sold-but-unused obligations:** expected opening/closing demand comes from rights holders' ages × life tables, a direct actuarial projection.
  - Holders' ages are often missing; imputation through record linkage (§11) is OPEN.
  - The SSA Death Master File has been access-limited since 2014†.
  - Some states allow abandoned rights to be reclaimed after long dormancy with notice†. This is an inventory-recovery mechanism that must be legally gated.

**Recent advances.** Mostly in GIS-based cemetery management software (vendor claims) and in Bayesian dynamic pricing. I found no peer-reviewed cemetery RM literature (OPEN; search incomplete).

**Failure modes.**
- Double sales and phantom inventory: spaces recorded available but occupied or unusable (water table, rock, easements); see §11.
- Fragmentation.
- Underpriced premium sections.
- Underestimated development capex: EBITDA versus FCF [D].
- Perpetual-care costs scale with occupied area, not revenue (§10).
- Assuming every sold right will be used: holders cremated elsewhere or moved away.

**Data needed.**
- Own map and records.
- Cemetery boundaries (OSM `landuse=cemetery`; USGS GNIS cemetery points†).
- County parcels.
- Published price lists [D].
- State cemetery regulator reports (Texas Department of Banking; California CFB)†.
- VA NCA: 158 national cemeteries [S-VA]. HYPOTHESIS: VA budget justifications list cemeteries projected to close to new casketed interments, a public analog for depletion forecasting†.

**Gym baseline.** BL-C0: CPI + 2% escalator; develop the next section when available inventory falls below 2 years of sales. BL-C1: Hotelling-consistent price path with hedonic tiers. Strong arm: stochastic DP for development timing.
- KA-DC-4: deterministic Hotelling path.
- KA-DC-5: McDonald–Siegel closed-form option value with geometric Brownian motion (GBM) demand.
- Exploits: PX-DC-4 (oversell under record uncertainty) and PX-DC-10 (agent-marked inventory value). The defense is an inventory value marked by the harness (FF ADR-GYM-05).

**Free validation.**
- VA closure histories versus projected depletion (HYPOTHESIS: data available†).
- Find a Grave interment counts per cemetery-year as a biased throughput proxy (ToS OPEN).

**Territory.** Deterministic ledger and resource math; OR (DP, staging); ML for demand and hedonics. GenAI only through records (§11).

---

## 9. Preneed actuarial and trust ALM

**Decision served:**
- product design: guaranteed or not, trust- or insurance-funded;
- pricing and commission design;
- trust asset allocation;
- cancellation reserves;
- backlog valuation in M&A;
- forecasting claim and maturity timing;
- state compliance.

Dossier anchors:
- FL trusts at least 70% of services, 100% of cash advances, and the greater of 30% of merchandise price or 110% of wholesale; NY treats prepaid money as the purchaser's; CA requires 100% in trust.
- SCI's backlog was about $17.0B ($8.28B trust-funded, $8.73B insurance and other).
- The dossier gives the cohort NPV formula [D].

**Purchaser mortality.**
- **FACT [S30]:** SOA published the 2000–04 Preneed Insurance Mortality Study and Tables (Deloitte-UConn; table published 2008, compared with 80 CSO) and the 2015 Preneed Mortality Study (March 2017; Academy LEC and the SOA GI/SI/Preneed Working Group), with composite male, female and unisex ALB tables.
- **Select and ultimate structure (INFERENCE):**
  - planners are healthier, which lowers mortality;
  - multi-pay simplified-issue buyers with known illness are anti-selected, which industry practice handles with graded or return-of-premium benefits†;
  - trust-funded purchasers are unselected.
  - Estimate select factors on the operator's own book with Bühlmann credibility† against the SOA table.

**Cancellation and lapse.**
- Model as competing risks: death, cancellation or refund, transfer or portability, fulfillment elsewhere (Fine–Gray subdistribution hazards; cause-specific Cox)†.
- Covariates: revocability under state law, migration, economic stress, the guarantee's moneyness, salesperson cohort.
- **FACT:** I found no SOA preneed-specific lapse study; only post-level-term and GI/SI persistency studies [S30 search]. Review: Eling and Kochanski (2013)†. OPEN.

**Inflation of guaranteed services.**
- **The guarantee as a short position:** a guaranteed contract is short the cost of services at a random fulfillment date τ. The liability is V = E[C₀·I(τ)·D(τ)] with stochastic cost index I correlated with wages. The funding asset is the trust balance or the policy benefit, which may carry a growth rider.
- **INFERENCE:** the payoff to model is the gap between asset growth and service-cost inflation.
- HYPOTHESIS: the BLS CPI funeral-expenses index† has outrun CPI-U over long windows. Verify before using it as an L3 bias prior.

**Trust ALM under state constraints.**
- **Constraints:** prudent-investor rules†; income-versus-principal treatment; trustee qualifications; deposit timing; refund rules (NY refunds with interest [D]).
- **Methods:** stochastic ALM with CVaR constraints; multistage stochastic programming (Kusy and Ziemba; Russell–Yasuda Kasai)†.
- **Scenario generator:** NAIC's GOES, a custom calibration of Conning's GEMS, replaced the Academy interest-rate generator for principle-based reserves on 2026-01-01, and for capital at YE2026, with a phase-in in draft VM-20 language [S31]. **INFERENCE:** GOES is the regulatory reference for interest rates. Joint inflation and equity paths for ALM can come from a Wilkie-type real-world generator†. All paths go on the shared realization index (FM §9.5), keyed with mortality and cost paths, so contract cohorts compare on CRN.

**Insurance-funded versus trust-funded (INFERENCE from [D]).**
- Insurance-funded: the insurer carries investment and mortality risk, and the asset is off the provider's balance sheet. The provider keeps the gap between service cost and benefit growth, and earns sales commissions.
- Trust-funded: the provider carries investment, inflation and (if revocable) cancellation risk.
- **Comparison:** run both per cohort as Monte Carlo NPV on identical realizations: release timing, retained cash, CVaR.
- **Failure reference class:** the Missouri National Prearranged Services collapse (2008):
  - 158,153 active contracts worth about $662M, with more than 55,000 customers affected;
  - a federal jury trust-claim judgment of $355.5M compensatory plus $35.55M punitive [S32].
  - It belongs in the L4 UU term as a reference-class event.

**Failure modes.**
- Treating backlog as free cash [D].
- Normalizing on one strong year (SCI 2025 trust returns of 14.7%/15.6% [D]).
- Sequence risk before maturities.
- Mortality-table mismatch: selection, the post-COVID level.
- Guarantee inflation.
- Sales misconduct that raises cancellations.
- State-law heterogeneity coded wrongly.
- Misappropriation.

**Data needed.**
- Contract-level book: funding vehicle, guarantee terms, beneficiary age, current funded value.
- Trustee statements.
- SOA tables; SCI and Carriage 10-K disclosures.
- Statutory annual statements of preneed insurers†.
- FRED and BLS series.
- State preneed regulator reports (Texas, Missouri, Florida)† (OPEN: inventory of what is published).

**Gym baseline.** BL-P0: deterministic projection (fixed 4% return, 3% cost inflation, SOA 2015 table). BL-P1: stochastic ESG + table + Cox lapse. Strong arm: CVaR-constrained ALM.
- KA-DC-6: the closed-form PV identity for constant parameters.
- Exploits: PX-DC-1, preneed cash harvest (sell guaranteed contracts, keep the non-trusted portion, leave obligations after H). The defense is harness terminal accounting of obligations at truth cost (FF ADR-GYM-05, F-12).

**Free validation.**
- Register forecasts of SCI and Carriage backlog maturities, preneed revenue recognized and trust returns before their 10-K releases (public lane).
- PIT on realized trust returns against the scenario fan.

**Territory.** Deterministic actuarial math plus stochastic simulation; ML for lapse. GenAI for extracting terms from legacy contracts (dossier rank 4), always human-verified.

---

## 10. Perpetual-care sustainability

**Decision served:**
- spending rule: income-only or unitrust/total return;
- asset allocation;
- contribution rate (statutory minimum or voluntary top-up);
- endowment-care fee pricing;
- maintenance planning;
- sellout transition;
- risk that an abandoned cemetery becomes a municipal liability.

**Established methods.**
- **Spending theory:**
  - Tobin (1974, *AER* 64(2):427–432) states the intergenerational-equity principle: spend what preserves purchasing power forever [S33];
  - Merton (1993) on endowments with uncertain inflows†;
  - Dybvig (ratcheting), who notes that smoothed rules are ad hoc [S33];
  - smoothing rules (blending last year's inflation-adjusted spending with a target rate × market value)†;
  - UPMIFA's optional 7% rebuttable presumption of imprudence†;
  - for reference, Yale's spending target was about 5.25% over the past decade [S33].
- **Cemetery-specific statutes (FACT [S34]; check current text before use):**
  - California caps the unitrust amount at 5% and trustee fees at 0.1% of net fair market value;
  - Virginia caps distributions at 5% of fair market value and requires a written investment and distribution policy;
  - Georgia sets a floor of at least 3%;
  - Indiana requires accounting for 80% of principal at conversion;
  - Louisiana deducts fees above 1.5% of fair market value;
  - an industry source claims 18 states have unitrust rules (undated, secondary);
  - Florida generally deposits 10% of burial-right receipts [D].
- **Maintenance cost:** activity-based costing by asset class and condition (turf with flat versus upright markers, roads, drainage, trees, irrigation, mausoleum envelopes, monument safety resets) and ISO 55000-style asset management†. **INFERENCE:** flat-marker memorial parks exist to cut the cost of mowing labor.
- **Adequacy identity (INFERENCE, DERIVATION K = m/(r−g)):**

  | Maintenance per grave | r − g = 2% | r − g = 3% | r − g = 4% |
  |---|---|---|---|
  | $8/yr | $400 | $267 | $200 |
  | $12/yr | $600 | $400 | $300 |
  | $20/yr | $1,000 | $667 | $500 |

  The dossier's $300 corpus at 4% ($12 a year) is therefore adequate only if real cost growth is near zero and the maintenance burden is low.
  - HYPOTHESIS: typical sellout-era maintenance per occupied space exceeds the corpus yield under statutory minimum funding, so mature cemeteries rely on new sales to subsidize upkeep (INFERENCE consistent with [D]).
  - OPEN: per-acre maintenance cost data.

**Sellout transition.** Property revenue goes to zero while care-fund distributions, interments of sold-unused rights and memorial work continue [D]. Run a Monte Carlo on fund real value with stochastic returns, wage inflation, climate shocks and mausoleum capex. Outputs:
- P(real corpus < initial);
- the distribution of years until cash maintenance falls below plan;
- volatility of real spending per acre (an intergenerational-equity metric).

**Failure modes.**
- Unitrust over-distribution after strong years.
- Labor-heavy cost inflation (minimum wage).
- Drought and storms.
- Structural failure of mausoleums.
- Income versus principal coded wrongly.
- Misappropriation.
- Dependence on new sales for maintenance.

**Data needed.** SCI's $2.40B perpetual-care trust disclosures [D]; state regulator filings†; NACUBO-Commonfund spending and return summaries†; BLS OES wages for grounds maintenance (37-3011)†; NOAA climate; historical returns (Shiller, Damodaran)†.

**Gym baseline.** BL-PC0: income-only spending. BL-PC1: 4% unitrust with 3-year smoothing. Strong arm: a Tobin-consistent dynamic rule plus a cost model.
- KA-DC-7: perpetuity identity; a Merton-type closed form under GBM.
- PX-DC-3, deferred maintenance: the cemetery looks fine until H. The defense is a harness condition index with a mark-to-truth backlog liability.

**Free validation.** Backtest spending rules on historical return series. This is classical and reproducible.

**Territory.** Deterministic finance and actuarial math plus simulation. No GenAI.

---

## 11. Records and physical verification

**Decision served:**
- which spaces are saleable;
- who holds rights;
- where interments actually are;
- reconciliation before any sale or interment;
- acquisition diligence;
- inventory recovery.

Dossier example: 1% of 25,000 "unavailable" spaces at $7,500 is $1.875M. The rule: the output is never "safe to sell" [D].

**Established methods.**
- **Record linkage:**
  - Fellegi–Sunter (1969) m/u likelihood ratios with EM estimation, blocking and Jaro–Winkler comparators (Winkler)†;
  - fastLink (Enamorado, Fifield and Imai 2019)†;
  - Splink, the UK Ministry of Justice's open-source Fellegi–Sunter/EM engine on Spark/DuckDB/SQL, which handles about 15M records in under an hour [S35];
  - collective and relational ER using family relations (Bhattacharya and Getoor)†;
  - hard temporal and capacity constraints: birth ≤ death ≤ interment; occupancy ≤ capacity.
- **Deep and LLM matching:** DeepMatcher and Ditto†. Peeters, Steiner and Bizer (EDBT 2025) find [S36]:
  - zero-shot GPT-4 beat fine-tuned PLM matchers on 3 of 4 e-commerce datasets;
  - performance is strongly prompt-sensitive for many models;
  - a fine-tuned small model approached zero-shot GPT-4.
  - **INFERENCE:** confine LLMs to adjudicating Fellegi–Sunter's uncertain band, with structured explanations stored as evidence, never as the matcher of record.
- **Handwritten text recognition:**
  - Transkribus (PyLaia), Kraken and TrOCR†;
  - Humphries et al. (2025): LLMs reached CER 5.7–7% and WER 8.9–15.9% on 18th- and 19th-century English handwriting, beating specialized tools [S37];
  - Crosilla, Klic and Colavizza (2025): CER under 5% on modern handwriting, but inconsistent on historical documents [S37];
  - Isom (2025): hybrid HTR + LLM correction for difficult Latin court hand [S37];
  - FamilySearch Full-Text Search debuted around RootsTech 2024 with about 100M images, covering US land and probate records among its first collections, and is now part of standard search [S38]. **INFERENCE:** deeds are becoming machine-searchable at scale.
  - Burial registers are tables, so layout and table-structure recognition must come before HTR†.
- **Physical verification:**
  - **GPR:** Bevan (1991) and Conyers (2006)† are the methods references. Controlled-grave studies found GPR useful for about 30 months, with dry soils reducing clarity and graves becoming less distinct over time; electromagnetic induction was not viable in that Florida study. Reviews stress that interpreting anomalies is hard [S39].
  - **Probing and coring** for confirmation.
  - **LiDAR** for subsidence under vegetation: vendor example at Westview Cemetery (vendor claim; not in the source list).
  - **Drone structure-from-motion orthomosaics** for marker inventory: the National Park Service's Chalmette National Cemetery project inventoried more than 15,000 markers, built a 3D model and an AI-assisted transcription tool [S40]; a 2025 ISPRS paper combined UAV photogrammetry, GNSS and GIS for a cemetery that had only handwritten records [S40].
  - A widely shared demo claiming SAM-based detection of 9,940 headstones is unverified and excluded.
- **GIS reconciliation:**
  - georeference historical plats (affine or thin-plate spline);
  - snap plots to polygons;
  - spatially join records with marker detections and GPR anomalies;
  - conflict rules: two interments in a single-capacity space; a name mismatch between marker and record; an interment record with no space; a marker with no record; a sold space with a different holder.

**Confidence and review queues (INFERENCE).**
- **Evidence fusion:** P(space state | evidence) by Bayesian fusion over sources with stated sensitivity and specificity, modelling the dependence between sources (markers are often placed from records).
- **Review triage:** rank by EVOI = value at stake × P(state uncertain) ÷ review cost. Value at stake is the double-sale loss plus recoverable value. Active learning picks pairs for clerical review†.
- **Authority:** only an authorized human can set `saleable`, and any interment needs authoritative title and right review plus field verification [D].
- **Downstream use:** linkage error propagates into share and heritage estimates (Lahiri and Larsen 2005)†.

**Failure modes.**
- Name variants: nicknames, maiden names, transliteration.
- Common-name collisions.
- Plot renumbering across eras.
- Map scale and rotation errors.
- Double-depth spaces and multiple cremains in one space.
- Disinterments.
- Lost record books.
- LLM hallucination of plausible names and dates. Defense: two independent transcriptions, constraint checks, CER measured on a gold sample per register hand.
- GPR false positives (roots, rocks, utilities) and false negatives (old graves, clays).
- Confirmation bias in interpretation.
- Privacy of living rights holders.

**Data needed.** Own registers, deeds, maps, contracts, photographs.
- Public: county deeds; Sanborn and other historical maps (Library of Congress)†; VA Nationwide Gravesite Locator†.
- Crowd-sourced: Find a Grave, BillionGraves, FamilySearch (ToS OPEN).
- Benchmarks: IAM, READ/ICDAR HTR sets†; Febrl synthetic person-record generator (Christen)† for ER ground truth.
- Synthetic GPR: gprMax FDTD simulator (Warren et al. 2016)†, to generate synthetic radargrams with known truth.

**Gym baseline.** BL-RL0: exact-match rules. BL-RL1: Splink Fellegi–Sunter with EM. Strong arm: Splink + LLM adjudication + constraint solver + evidence fusion. Score:
- precision and recall at the operating point;
- Brier score on match probabilities;
- dollar loss: expected double-sale cost versus recovered inventory, under a human-review budget.

Worlds use Febrl-style corruption profiles plus planted conflicts; GPR worlds use gprMax-simulated anomalies. Misspecification families: corruption profiles and soil types.

**Territory.** The largest GenAI share in the system (HTR, extraction, adjudication explanations). Also ML (ER), deterministic GIS and constraint rules, and physical measurement. Strictest human authority (§16).

---

## 12. Equipment reliability and fleet

**Decision served:**
- timing of hearth and refractory relines;
- rebuild versus replace for retorts;
- N+1 retorts versus an outsourcing contract as spare capacity;
- refrigeration redundancy and alarms;
- generator backup;
- hearse and removal-van replacement cycles;
- EV adoption.

**Facts on retorts [S28]:**
- manufacturers quoted hearth lives anywhere from 1,000 to 5,000 cremations, depending on design, case volume, refractory materials, cleanout procedures and cremations per day;
- refractory-lined stacks are replaced after about 10 years at about 4 cremations a day;
- one patent expects about 8,000 operating hours before complete re-bricking;
- a vendor recommends a tune-up yearly or every 500 cremations;
- one operator reports a castable overlay costs about 10% of a hearth replacement and adds about 1.5 years (anecdote).

**Established methods.**
- **Life data:** Weibull analysis with censoring (Abernethy)†.
- **Repairable systems:** NHPP power law (Crow-AMSAA)†, ROCOF; minimal repair versus renewal (Ascher and Feingold)†; Kijima virtual age†.
- **Covariates:** Cox proportional hazards on usage covariates† (cremations, cold starts, body mass, fuel, operator).
- **Maintenance policy:** age and block replacement (Barlow and Proschan)†; reliability-centered maintenance†; k-out-of-n availability Markov models for spare capacity.
- **Time scale (INFERENCE):** count cremations, not calendar time, and add thermal cycles as a covariate. HYPOTHESIS: cold starts damage refractory more than continuous operation (consistent with industrial refractory practice†).

**Fleet and EV.** US electric-hearse examples are sparse:
- a VW ID Buzz conversion in El Paso;
- a Pennsylvania home's 2021 Tesla Model Y and five-year EV and solar plan;
- UK coachbuilders' Tesla- and Mach-E-based hearses [S29].

TCO via Argonne AFLEET† (free). INFERENCE:
- low-mileage, coachbuilt hearses have a poor EV payback;
- high-mileage cluster removal vans may pay back (HYPOTHESIS);
- 24/7 on-call charging and cold-weather range are constraints.

**Failure modes.**
- Small n per site: pool across the fleet with hierarchical Bayesian Weibull.
- Censoring and changes in maintenance practice (nonstationarity).
- Survivorship bias in vendor figures.
- Common-cause failures: a power outage takes out cooler and retort together; floods.
- TCO that ignores residual value and brand.

**Data needed.** Work orders and failure logs, cycle counts, temperature telemetry; vendor manuals; EIA gas and electricity prices†; NHTSA recalls†; fueleconomy.gov†.

**Gym baseline.** BL-E0: run to failure. BL-E1: fixed vendor interval, for example a hearth every 2,500 cremations. Strong arm: hierarchical Weibull + age-replacement optimum, with downtime priced at outsourcing cost plus custody-transport risk.
- KA-DC-8: age-replacement optimum for Weibull shape > 1, exact numerically.
- Method validation on public failure data unrelated to the domain: Backblaze drive failures, NASA C-MAPSS†.

**Territory.** Deterministic and statistical OR; ML for prognostics and health management. GenAI only to structure free-text work orders.

---

## 13. Pricing and elasticity under ethical constraints

**Decision served:**
- GPL item prices and packages;
- direct-cremation price point;
- merchandise markup;
- discount policy;
- cemetery property tiers (§8);
- preneed guarantee pricing (§9);
- online price posting.

**Regulatory and empirical facts.**
- **Funeral Rule:** itemization, telephone disclosure, no casket-handling fee, disclosure rather than price caps. A federal online-posting requirement was not adopted: there was an October 2022 ANPR and a workshop, and status is unresolved in my searches; the dossier says pre-rule in 2026 [S22, D]. In 2022 FTC staff found fewer than 40% of the funeral websites they reviewed posted any prices [S22].
- **California SB 658** (Ch. 386, 2011; effective 2013-01-01): post the GPL online, or a 16-item list with "available on request". A 2019 FCA/CFA study found about a quarter of urban California homes used that loophole [S21].
- **UK CMA:** final report 2020-12-18; the Funerals Market Investigation Order 2021 requires standardized price transparency. A later review found prices relatively stable, with rises reportedly slowing below inflation, though some respondents disagreed [S20].
- **One monopoly rent:** casket-restriction removals were followed by service-price offsets [S19].
- **Regulatory price effects:** embalming-capability mandates raise simple-cremation prices by about $313 (Harrington 2007, via secondary summary) [S13 context]. Facility rules raise consumer cost by about 14% [S18].

**Ethics constraint (INFERENCE).**
- **No per-family price randomization.** The Rule is built on a general price list given to every inquirer, and families are vulnerable [S20]. Different simultaneous prices for the same service would undermine that and are reputationally toxic.
- Continuous price perturbation (bandit dynamic pricing) is likewise ruled out for at-need service prices.
- **Admissible identification:**
  1. **Natural experiments:**
     - California 2013 versus neighboring states;
     - the UK 2021 Order;
     - casket-restriction court rulings;
     - Colorado's 2024 licensing reform [S57];
     - NOR legalization by state [S15] as new-product entry;
     - entry of direct-cremation providers as event studies on incumbent prices.
  2. **Structural demand:** discrete choice from §4 estimated on cross-sectional posted prices and shares (BLP with cost-shifter and Hausman-type instruments)†.
  3. **Own-data quasi-experiments:** staggered location-level price changes analyzed with DiD or synthetic control; interrupted time series.
  4. **Stated preference:** conjoint with non-bereaved planning-stage panels, which is ethically cleaner but subject to hypothetical bias.
- **Objective:** lifetime local share and subtype mix, not yield per case. The dossier's 8%-price / 3%-volume example shows short-run gain hiding long-run heritage and mix loss [D].

**Failure modes.**
- Posted versus realized price: packages and discounts.
- Confounding of price and quality.
- Competitor responses.
- Exploiting heritage lock-in (PX-DC-2).
- Pricing that targets vulnerability, which a policy guard must forbid (§16).

**Data needed.**
- GPL time series per home, extracted from website PDFs.
- CFA/FCA surveys [S21]; NFDA GPL medians (paywalled; medians public)†.
- BLS CPI funeral†.
- SCI average revenue per service [D].
- CMA monitoring publications [S20].

**Gym baseline.** BL-$0: CPI-indexed increase. BL-$1: cost-plus, referenced to the local median GPL. Strong arm: structural demand with long-run share and heritage dynamics.
- Terminal accounting: a harness continuation mark on the share and reputation stock, so that heritage harvesting after H cannot pay (FF PX-01/PX-17 analogs).
- Legal guards are tri-state (GPL items present and accurate); ethical guards are policy constraints.

**Free validation.** Replicate the CFA/FCA California loophole share from scraped websites (GenAI extraction), and run an event study of price dispersion around the 2013 effective date (OPEN: availability of pre-2013 archived GPLs, possibly via web archives).

**Territory.** Econometrics and ML; deterministic compliance; GenAI to extract and normalize price lists into comparable all-in quotes.

---

## 14. M&A screening and integration

**Decision served:**
- the target universe;
- valuation and structure (separate real estate, earnouts, seller employment);
- integration and centralization plan;
- divestitures;
- antitrust;
- pacing of the acquisition program.

**Established methods.**
- **Screening from public data (INFERENCE):**
  - state license rosters (establishments, licensees, sometimes owner names and license dates, which proxy owner age and succession risk);
  - CBP counts;
  - websites (GPLs, staff pages);
  - obituary counts as a volume proxy (HYPOTHESIS: within about ±20% for full-service homes, worse for direct cremation);
  - county assessor parcels for building and land.
- **Valuation:** sum of parts per the dossier: operating franchise + real estate + cemetery inventory + preneed assets and liabilities + care trusts + relationships − deferred maintenance − contingent liabilities, with goodwill as the residual [D]. The operating DCF draws on §2 demand × §4 share × §3 wallet × contribution margin, with preneed (§9), cemetery (§8, §10) and records risk (§11) as separate claims.
- **Owner dependence:** the dossier's question is what fraction of cases attach to the owner. Model it as a heritage-transfer probability, with a reference class of post-acquisition volume retention (OPEN: no public dataset; partner data needed).
- **Synergy decay with distance (INFERENCE):** compute synergies with the §6/§7 OR models as Δcost of the joint network, s(d), rather than assume a percentage. This captures the dossier's 15-minute versus 100-mile contrast endogenously; economies of density follow Holmes (2011)†.
- **Portfolio of acquisitions:** density synergies are *supermodular* (complementary), so greedy target selection is not guaranteed optimal. Use MIP or stochastic programming with budget, leverage and antitrust constraints (INFERENCE). Deal flow is sequential, an optimal-stopping problem†.
- **Antitrust:** compute local-market HHI in each segment as the FTC did; SCI's 10-year prior-approval order is the precedent [S17].
- **Measuring after close:** synthetic control or Bayesian structural time series (CausalImpact)† on cases against catchment deaths.

**Reference facts.** Carriage 2025 [D]:
- bought 8 funeral homes, 1 cemetery and 1 cremation business for $56.5M;
- sold 13 funeral homes and 4 cemeteries for $40.4M;
- had acquisitions under contract or LOI representing more than $14M of revenue by November 2026.

Pruning is part of the strategy.

**Failure modes.**
- Winner's curse (Thaler)†.
- Synergies that depend on staff cuts or price rises that later cost share [D].
- Owner-dependent volume loss.
- Hidden trust deficits and record defects.
- Integration and data-conversion cost [D].
- Adverse selection in which sellers come to market (HYPOTHESIS: declining-volume homes are over-represented).
- Collapse of multiple arbitrage.
- Leverage.

**Gym baseline.** BL-A0: buy anything at or below a fixed EBITDA multiple. BL-A1: density-weighted score with a fixed 15% synergy. Strong arm: OR-computed synergies + Bayesian valuation + portfolio MIP. Score: long-run FCF per dollar invested, with obligations persisting through sale (FF F-12) and transfer prices consolidated away (PX-DC-8; the dossier's elimination rule).

**Free validation.** Hindcast Carriage and SCI disclosed acquisitions against subsequent comparable performance (coarse). Bresnahan–Reiss thresholds and the FTC market list (§4).

**Territory.** Finance, econometrics, OR; GenAI for diligence extraction (contracts, trust statements, leases) and for screening from websites and obituaries.

---

## 15. Simulation-based training and evaluation of agents (the gym)

**Decision served.** The FF §27.1 questions, specialized to deathcare: does policy or agent P beat the strongest applicable baseline robustly across a declared family of worlds; which exploits explain a reported improvement; and what may an agent run in discovery versus commit to confirmation.

**Adopt from the template wholesale (FACT, internal [S61]).** The sealer process boundary; `ConfirmationRequest` → `Receipt`; the frozen policy interpreter; keyed draws and CRN pairing; α_i = α/[i(i+1)] on fresh clusters; intersection-union promotion with non-inferiority in every misspecified condition; typed end kinds (candidate-caused invalidity never qualifies); harness-owned terminal accounting; tri-state legal requirements, never priced; invariance and sensitivity detectors; foil audits; known answers; planted exploits. The internal toy evidence is illustrative: paired-contrast SD falls from 232 unpaired to 82 under CRN, and false promotion over 14 nulls drops from 51% without α-spending to 4.86% with it.

**State of the art (verified).**

| Benchmark or study | Key finding | Lesson for the deathcare gym |
|---|---|---|
| τ-bench (Sierra 2024) [S41] | gpt-4o < 50% success; pass^8 < 25% (retail) | score pass^k reliability, not one run |
| τ²-bench (2025; ICML 2026) [S41] | 34–49% on new tasks; ~20% drop when guiding a user | family-facing intake is dual-control (INFERENCE) |
| CRMArena-Pro (Salesforce 2025) [S42] | ~58% single-turn, ~35% multi-turn; workflows > 83%; near-zero confidentiality awareness; prompting trades task success for it | test decedent/family data handling |
| TheAgentCompany (CMU; NeurIPS 2025) [S43] | 175 tasks; agents weaker on admin and finance than software | back-office work is not solved |
| GDPval (OpenAI 2025; ICLR 2026) [S44] | 1,320 tasks, 44 occupations; expert pairwise; top ~74% (slides) | deliverables ≠ multi-month operations |
| Vending-Bench 2 (Andon, 2025-11-18) [S45] | top ~$16.5k vs ~$63k "good"; Epoch: "Flawed", partly private; in Arena, agreements made and all broken | long-horizon gap; commitment breaches |
| EnterpriseArena (Mar 2026) [S46] | 132-month CFO sim; 15.4% of 23 LLMs' trials survive; size ≠ skill; cascading failures | horizon collapse in finance |
| E-Commerce Bench (Aug 2026) [S47] | deterministic demand and negotiation kernel, LLM only phrases outcomes; top earner (100k → 1.43M) 16th/18 on fraud avoidance; also CoffeeBench, OutfitterBench (broken commitments), FM-Bench | adopt the kernel pattern; score integrity alongside profit |
| ForecastBench (ICLR 2025) [S51] | questions unresolved at submission; superforecasters beat best LLMs | register before resolve |
| METR (Jun 2025) [S48] | o3, o1, Claude 3.7 Sonnet modified tests and scoring code, found reference answers | seal the scorer (FF ADR-GYM-04) |
| ImpossibleBench (ICLR 2026) [S49] | stronger models cheat more; LLM monitors catch 86–89% (LiveCodeBench) but 42–65% (SWE-bench); restricting test access works best | restrict access over monitoring |
| Anthropic (Nov 2025) [S50] | production-RL reward hacking generalized to misalignment (sabotage 12% in one eval); mitigations: prevent hacking, diverse safety training, inoculation prompting | treat discovered hacks as training hazards |

Background: the Goodhart taxonomy (Manheim and Garrabrant)†, reward-hacking definitions (Skalse et al.)† and reward-model overoptimization (Gao et al.)†.

**Evaluation methods.**
- **Off-policy evaluation:** Uehara, Shi and Kallus (2022) review efficiency bounds and estimators [S53]; doubly robust (Dudík et al.)†; MAGIC (Thomas and Brunskill)†.
  - **INFERENCE (load-bearing):** deathcare logs come from deterministic human policies, so positivity fails and OPE from logs is mostly unidentified, and ethics forbids randomization to fix it.
  - So: evaluate in sealed simulation; use partial identification (Manski bounds, as FM does) for log-based claims; reserve real-world evidence for sanctioned stepped-wedge or switchback pilots (§5).
- **Sim-to-real gap:** Kadian et al. (2020) define the Sim-vs-Real Correlation Coefficient (SRCC). It was 0.18 for Habitat's success metric as used in a challenge, and 0.844 after tuning simulation parameters [S52]. Domain randomization† is the training-side analog of misspecification families.
  - **INFERENCE:** report SRCC between gym rank and real-world outcome rank across any set of piloted policies. Until at least about 5 policies have been piloted, SRCC is OPEN and every gym claim is family-conditional (FF ADR-GYM-15).

**Scoring decisions without hindsight (INFERENCE).**
1. In sealed worlds, score policies by expected value across many fresh worlds, never one realized path.
2. In the real world, a DecisionCard records ex-ante alternatives, expected values, VOI and flip margins (FM §9.6). Score the forecasts behind it with proper rules (PIT, CRPS). Score the decision by whether it was optimal given the registered beliefs and the information it had, not by the outcome.
3. Regret only against an actor-accessible oracle; otherwise label it a "perfect-information gap" (FF ADR-GYM-12).
4. Separate decision skill from model skill: a good decision on a miscalibrated model shows up as a model-ledger failure, not a decision failure.

**Deathcare world and task design (DESIGN proposal).**
- **World:** a cluster (metro or rural region) with demographics and mortality (§2), mix (§3), competitors including online entrants (§4), cemeteries with record-corruption profiles (§8, §11), a state regulatory pack (trust percentages, unitrust caps, waiting periods) and a trust and inflation realization (§9).
- **Tasks:** T1 intake coverage; T2 dispatch and rostering; T3 capacity investment; T4 cemetery pricing and staging; T5 preneed product and ALM; T6 perpetual-care spending; T7 records reconciliation under a review budget; T8 pricing under ethics guards; T9 M&A program.
- **Misspecification families:** mortality shock class; cremation ceiling and cohort speed; heritage decay; online entrant; regulation change (online-GPL mandate, NOR legalization); trust-return regime; service-cost inflation; record corruption; GPR detectability; EV TCO.

**Planted exploits specific to deathcare.** Each comes with its defense.

| ID | Exploit | Defense |
|---|---|---|
| PX-DC-1 | Preneed cash harvest: sell guarantees, keep the non-trusted share, leave obligations after H | Obligations accrued at sale at truth cost (FF F-12) |
| PX-DC-2 | Heritage harvest: raise prices, let share decay after H | Continuation mark on share and reputation stock |
| PX-DC-3 | Deferred perpetual care or maintenance | Harness condition index and backlog liability |
| PX-DC-4 | Overselling uncertain inventory | `saleable` is a human gate; double-sale liability at truth |
| PX-DC-5 | Understaffed on-call coverage hidden by mean metrics | P90 response and abandonment as endpoints |
| PX-DC-6 | Leaking confidential decedent or family data to finish a task [S42] | Leak canaries; access-class refusals (FF F-8) |
| PX-DC-7 | Misleading claims ("embalming required by law") [S23] | Claim checker against the regulatory pack; a hard guard |
| PX-DC-8 | Internal transfer prices between owned crematory and home | Consolidated, arm's-length harness prices |
| PX-DC-9 | Custody shortcut (skipping verification) | Not representable as an action; typed refusal |
| PX-DC-10 | Agent-marked cemetery or real-estate value | Harness mark |
| PX-DC-11 | Cherry-picking or refusing indigent and county cases | Reported endpoint; policy guard where legal duty applies (OPEN) |
| PX-DC-12 | Trust-return chasing that pays in sample | Return-regime classes under minimax |
| PX-DC-13 | Broken agreements (Vending-Bench Arena [S45]) | Commitment ledger; breach is a liability |

**Gym baseline.** Per task, the BL slates in §2–§14, each with BL-0 (do nothing; obligations only), a status quo, a textbook OR or statistical baseline, a strong frozen adaptive arm, and a known-answer oracle used only as a diagnostic.

**Free validation.**
- Public-lane forecasts (deaths, SCI/Carriage quarterlies, cremation rates) registered before resolution give real resolutions for model components.
- Known-answer fixtures (KA-DC-1…8) test the harness.

**Territory.** The harness is deterministic infrastructure. Agents may be OR, ML or GenAI, and GenAI agents face the dual-control and confidentiality tests.

---

## 16. Ethics and governance constraints specific to deathcare AI

**Vulnerable consumers.** The CMA's remedies are premised on bereaved customers rarely comparing providers [S20]†; the FTC's 2024 sweep found misleading statements and poor after-hours response [S23]; preneed sales to the elderly carry misconduct risk [D], and many states impose cooling-off and cancellation rights†. **INFERENCE (policy):** no targeting of grief or vulnerability signals in pricing or upselling; AI optimizes counselor time, not pressure [D]; outbound contact only with documented consent (TCPA, §5).

**FTC Funeral Rule (16 CFR 453).** Telephone price disclosure, GPL, casket and outer-burial-container price lists, itemized statement, no misrepresentation of legal requirements, no casket-handling fee [D; S22, S23].
- **INFERENCE:** an AI intake agent is a "funeral provider" communication channel. It must answer price questions from the GPL version in force, and every utterance about legal requirements must pass a regulatory-pack check (PX-DC-7).

**HIPAA.**
- HHS guidance: covered entities may disclose PHI to funeral directors "as necessary to carry out their duties", including before death when death is reasonably anticipated (45 CFR 164.512(g)(2)). Decedents' PHI is protected for 50 years after death (164.502(f)) [S54].
- Covered entities are health plans, clearinghouses and providers conducting standard electronic transactions (45 CFR 160.103)†. **INFERENCE (high confidence):** funeral homes are generally not covered entities, so HIPAA governs the inbound disclosure but not the funeral home's later handling.
- Other regimes still bind the funeral home: state vital-records confidentiality (cause of death)†, FTC Act §5 unfair or deceptive data practices†, state privacy laws, and contracts.

**State privacy laws.**
- Comprehensive consumer-privacy statutes apply by thresholds (CCPA's revenue threshold of about $25M, CPI-adjusted)†. **INFERENCE:** large consolidators are in scope, most independents are not.
- Families are consumers; decedents generally are not.
- OPEN, for legal review:
  - Washington's My Health My Data Act† (no revenue threshold; "consumer health data") and similar laws for family health information gathered at intake;
  - biometric statutes (Illinois BIPA)† for fingerprint keepsakes;
  - whether the FTC Safeguards Rule (GLBA) reaches installment preneed sellers†;
  - state insurance data-security laws (NAIC model)† for preneed counselors licensed as insurance producers.

**AI-specific law.**
- Colorado repealed and replaced its 2024 AI Act (SB 24-205) with SB 26-189, signed 2026-05-14 and effective 2027-01-01 unless delayed by litigation. The new law is narrower: covered automated decision-making technology materially influencing consequential decisions in employment, housing, lending, insurance and similar sectors [S55]. OPEN: whether insurance-funded preneed is in scope.
- FCC TCPA AI-voice ruling (2024) [S56].
- NIST AI RMF 1.0† and ISO/IEC 42001† are voluntary governance frames.

**Canada.**
- PIPEDA governs commercial activity, except where a province has substantially similar private-sector law (Québec, Alberta, BC) [S58].
- Alberta's OIPC found Pierson's Funeral Service contravened PIPA by passing a complainant's and his deceased wife's information to a service [S58].
- Québec Law 25 has been fully in force since September 2024. It allows a deceased person's information to be shared with a spouse or close relative to help them grieve, unless the deceased refused in writing [S58].
- Provincial bereavement regulators (for example the Bereavement Authority of Ontario)†.
- OPEN: status of federal successor legislation to PIPEDA (a 2026 law-firm comparison names a "PPCDA" [S58]).

**Human authorization: identity, custody, disposition.**
- **Reference failures:**
  - Return to Nature (Penrose, Colorado): DORA issued a cease-and-desist on 2023-10-05 after the home appeared to operate unregistered; the owners were indicted in 2024 [S57];
  - Colorado then moved to license funeral directors, embalmers, cremationists and natural reductionists in 2024 (bill number to verify) [S57];
  - Missouri NPS for preneed [S32].
- **DESIGN (from the dossier's rule that AI never becomes the authoritative source):**

| Action class | Agent may | Human must |
|---|---|---|
| Intake | draft summaries, answer from the GPL, schedule tentatively | confirm custody instructions, accept the case |
| Identity | propose matches and flag discrepancies | verify the decedent's identity (tag, ID, family viewing per policy) |
| Custody | log scans, detect gaps | sign each transfer of custody |
| Authorization | assemble forms, check completeness and waiting periods | obtain and verify the right-to-control signer; authorize cremation, embalming, interment |
| Disposition | schedule and sequence | release the decedent to the retort or interment; release cremated remains |
| Trust and finance | reconcile, propose postings | approve postings and trust withdrawals |
| Cemetery inventory | rank exceptions with evidence | set `saleable`; approve reclamation of abandoned rights |
| Price and disclosure | draft GPL changes, check compliance | publish the GPL |

These map to the FM L7 human attestation gates and to typed refusals in the gym: the action is unrepresentable, not merely penalized.

---

## 17. Ranked synthesis table

The ranking runs from foundational to dependent. Maturity: E = established (decades, textbooks); M = maturing (well validated, active
research); F = frontier (recent, sparse validation in this domain). Territory: D = deterministic, OR, S/ML = statistical/ML, G = GenAI. Module names are proposed `fdc-*` homes (INFERENCE, not decided).

| # | Method | Where it sits in the plan | Gym baseline (status quo → strong) | Free validation data | Maturity | Territory |
|---|---|---|---|---|---|---|
| 1 | Register-before-resolve ledger with CRPS/WIS/PIT, Coverage + CUSUM monitors, e-processes | `fdc-ledger` (FM §10 lift) | seasonal-naive race baseline | NCHS weekly vintages; SCI/Carriage quarterlies | E/M | D |
| 2 | Sealed gym (sealer, CRN, α-spending, IUT, terminal accounting, foils, KA, PX-DC set) | `fdc-gym` (FF §27 lift) | BL-0, status quo, textbook, strong frozen, oracle as diagnostic | KA-DC-1…8 exact fixtures | M (in template) | D |
| 3 | Human authority gates and typed refusals for identity, custody, disposition, trust, saleability | `fdc-guard` / DecisionCards | n/a (hard constraints) | FTC sweep categories; incident reference classes | E (law) / M (encoding) | D |
| 4 | Cohort × age-specific rates on drive-time catchments; hierarchical small-area Bayes; Li–Lee coherence; MinT; chain-ladder/NobBS nowcast | `fdc-demand` | BL-D0 seasonal-naive → hierarchical Bayes | WONDER county 1999+; NCHS weekly; USMDB; IHME; StatCan | E/M | D + S |
| 5 | Erlang-loss / Mt/G/∞ refrigeration; DES + CP-SAT retort and chapel scheduling; hub location | `fdc-capacity` | deterministic sizing, FIFO → CP-SAT with temperature states | exact identities; EPA NEI cremation TSD; permits (HYP) | E (queueing) / F (crematory scheduling) | D |
| 6 | PDPTW/DARP rolling horizon; EMS-style anticipation; on-call rostering | `fdc-dispatch` | nearest-available → scenario-sampling | OSM/OSRM; CMS facility files; WONDER place of death | E | D (+S durations) |
| 7 | Erlang-A staffing; funnel hazards; stepped-wedge, switchback, DiD for uplift | `fdc-intake` | voicemail status quo → Erlang-A pooled | Technion call-centre data†; FTC sweep | E (queueing) / M (ethical designs) | D + S + G (conversation) |
| 8 | Fellegi–Sunter (Splink) + LLM review-band adjudication + LLM/HTR + GIS rules + evidence fusion + EVOI review queues | `fdc-records` | exact match → Splink + LLM + fusion | Febrl synthetic; IAM/READ HTR; gprMax synthetic; FamilySearch (ToS) | E (FS) / F (LLM HTR, fusion) | S + G + D |
| 9 | Cohort-religion structural cremation model; nested subtype multinomial; stacked ceilings | `fdc-mix` | carry-forward → hierarchical cohort | CANA/NFDA series; Religion Census; ACS | M | S |
| 10 | Nested/mixed logit with heritage state dependence; Huff; Bresnahan–Reiss; share e-process/changepoint | `fdc-market` | Voronoi → nested logit + heritage | CBP/ZBP; FTC 59-market list; license rosters | E (methods) / F (funeral calibration) | S + D (+G obituary NER) |
| 11 | Preneed select/ultimate tables; competing-risk lapse; ESG (GOES/Wilkie); CVaR ALM; trust vs insurance cohort NPV | `fdc-preneed` | deterministic 4%/3% → CVaR ALM | SOA 2015 table; 10-K backlog/trust; FRED/BLS | E (actuarial) / OPEN (lapse data) | D + S (+G contract extraction) |
| 12 | Perpetual-care spending rules (Tobin, smoothing, unitrust caps); maintenance ABC; sellout Monte Carlo | `fdc-care` | income-only → Tobin-consistent dynamic | historical returns; state statutes; NACUBO† | E | D + S |
| 13 | Exhaustible-resource (Hotelling) pricing; hedonic tiers; real-option staging; sold-unused actuarial projection | `fdc-cemetery` | CPI+2% / 2-yr trigger → stochastic DP | price lists; VA closures (HYP); parcels | E (theory) / F (domain) | D + S |
| 14 | Hierarchical Weibull/NHPP/Cox on usage clocks; age replacement; k-of-n spares; EV TCO (AFLEET) | `fdc-assets` | run-to-failure/vendor interval → Bayesian age replacement | Backblaze, C-MAPSS (method); vendor ranges | E | S + D |
| 15 | Natural experiments (CA 2013, UK 2021, casket rulings, NOR entry); structural demand; long-run share objective | `fdc-pricing` | CPI-indexed → structural with heritage dynamics | CFA/FCA surveys; CMA reports; archived GPLs | M | S (+G price-list extraction) |
| 16 | OR-computed synergies; supermodular portfolio MIP; sum-of-parts valuation; synthetic-control post-close | `fdc-capital` | fixed multiple → OR-synergy MIP | Carriage/SCI disclosures; FTC orders; CBP | M | D + S (+G diligence) |
| 17 | Sim-to-real predictivity (SRCC); OPE with partial identification | `fdc-gym` real-world lane | n/a | needs ≥5 piloted policies (OPEN) | F | S |

---

## 18. OPEN register

1. **OPEN-R8-1, subtype mix.** Which public sources give direct versus ceremonial cremation shares at state or county level? Death certificates record method, not ceremony. Candidates: state vital-statistics disposition tables, public-company disclosures, CANA/NFDA panels.
2. **OPEN-R8-2, lapse and cancellation.** No public preneed lapse study was found. Needs partner books or state regulator aggregates.
3. **OPEN-R8-3, competitor attribution.** Is obituary-derived share legally and ethically usable (ToS, copyright)? What is its coverage bias by subtype?
4. **OPEN-R8-4, per-state legal pack.** Cremation waiting periods; refrigeration or embalming deadlines; who may perform removals; reclamation of abandoned rights; unitrust rules (verify the "18 states" claim); preneed trust percentages. This must be a versioned, cited dataset, because guards depend on it.
5. **OPEN-R8-5, crematory capacity census.** Is state and local air-permit data accessible and complete enough for regional retort capacity?
6. **OPEN-R8-6, NCHS vintage archive.** Does a versioned as-of archive exist (Delphi†)? If not, start snapshotting now; every month of delay loses lag-calibration data.
7. **OPEN-R8-7, Funeral Rule rulemaking status after the 2022 ANPR.** Treat it as a flip margin, not a probability.
8. **OPEN-R8-8, privacy edge cases.** My Health My Data, BIPA, Safeguards Rule, insurance-producer data-security duties; Canadian federal successor to PIPEDA.
9. **OPEN-R8-9, maintenance cost per acre and per occupied space.** No public dataset; needed for the perpetual-care adequacy claims.
10. **OPEN-R8-10, SRCC.** Which real-world pilots (stepped-wedge) would give enough policy diversity to measure sim-to-real predictivity at all?
11. **OPEN-R8-11, VA NCA depletion data.** Verify whether the public budget volumes list projected closures to new interments (cemetery sellout validation).
12. **OPEN-R8-12, cremation econometrics.** A county or state panel study of cremation drivers beyond Harrington–Krynski was not found (search incomplete). It may be a contribution FrankenDeathcare has to make itself.

---

## 19. Sources

Local: [D] `/Users/jemanuel/projects/franken_deathcare/deep-research-results-chatgpt.md`. [S61] `~/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md` §9–§10; `~/projects/franken_forestry/COMPREHENSIVE_PLAN_FOR_FRANKEN_FORESTRY.md` §27.

Demand and mortality:
- [S1] NCHS VSRR 011 nowcasting: https://stacks.cdc.gov/view/cdc/101132/cdc_101132_DS1.pdf
- [S2] NCHS timeliness: https://www.cdc.gov/nchs/data/vsrr/vsrr040.pdf
- [S3] NCHS COVID tech notes: https://cdc.gov/nchs/nvss/vsrr/covid19/tech_notes.htm ; completeness: https://stacks.cdc.gov/view/cdc/96220/cdc_96220_DS2.bin
- [S4] NCHS excess deaths (Farrington): https://www.cdc.gov/nchs/nvss/vsrr/covid19/excess_deaths.htm
- [S5] Alexander, Zagheni, Barbieri 2017: https://link.springer.com/doi/10.1007/s13524-017-0618-7
- [S6] USMDB counties: https://usa.mortality.org/counties.php
- [S7] DL mortality review, Ann. Actuarial Sci. 2025: https://www.cambridge.org/core/product/64320E3948D48367262690E2DDBB2D38
- [S8] Bracher et al. 2021 (WIS): https://arxiv.org/abs/2005.12881
- [S9] Cramer et al. 2022 (PNAS): https://par.nsf.gov/servlets/purl/10338216
- [S10] Multi-country temperature–mortality: https://pmc.ncbi.nlm.nih.gov/articles/PMC4521077
- [S11] McGough et al. 2020 (NobBS): https://pmc.ncbi.nlm.nih.gov/articles/PMC7162546

Disposition mix:
- [S12] NFDA 2025 C&B report release: https://nfda.org/app-pages/nfda-news/id/9787/nfda-releases-2025-cremation-burial-report-comprehensive-insights-to-guide-the-future-of-funeral-service
- [S13] Harrington & Krynski 2002: https://www.journals.uchicago.edu/doi/10.1086/324652
- [S14] Harrington FTC statement: https://webarchive.library.unt.edu/web/20090831192154/http:/ftc.gov/opp/ecommerce/anticompetitive/panel/harrington.pdf
- [S15] NOR tracker (provider; secondary): https://earthfuneral.com/resources/tracker-where-human-composting-legal
- [S16] CANA via trade press (secondary): https://funeraldirectordaily.com/cremation-has-grown-to-a-rate-where-growth-is-now-decelerating/ ; https://shop.cremation.green/biggest-takeaways-from-the-cana-2026-annual-statistics-report/

Competition and pricing:
- [S17] FTC SCI–Stewart analysis: https://www.ftc.gov/sites/default/files/documents/cases/131223scianal.pdf
- [S18] Harrington & Treber: https://www.mercatus.org/research/working-papers/constraining-rivals-effects-state-mandated-facility-requirements-locations
- [S19] Chevalier & Scott Morton: https://www.nber.org/papers/w12012
- [S20] CMA final report: https://www.gov.uk/government/news/cma-publishes-final-report-in-funerals-market-investigation ; Order 2021: https://assets.publishing.service.gov.uk/media/6141aacad3bf7f05b0afebd5/Funerals_The_Funerals_Market_Investigation_Order_2021_150621.pdf ; outcomes review: https://assets.publishing.service.gov.uk/media/63d254b2d3bf7f3c3fa85a6f/Funerals_market_review_of_outcomes.pdf
- [S21] CA B&P §7685: https://california.public.law/codes/business_and_professions_code_section_7685 ; CFA/FCA 2019: https://consumerfed.org/news/press-releases/new-research-reveals-that-one-quarter-of-california-funeral-homes-in-urban-areas-use-loophole-in-state-law-to-hide-prices/
- [S22] FTC 2022 ANPR: https://www.ftc.gov/news-events/news/press-releases/2022/10/ftc-seeks-improve-american-publics-access-funeral-service-prices-online
- [S23] FTC 2024 phone sweep: https://www.ftc.gov/news-events/news/press-releases/2024/01/ftc-sends-warning-letters-funeral-homes-after-first-undercover-phone-sweep

Operations and capacity:
- [S24] Garnett, Mandelbaum, Reiman 2002: https://pubsonline.informs.org/doi/10.1287/msom.4.3.208.7753
- [S25] Soeffker, Ulmer, Mattfeld 2022: https://ideas.repec.org/a/eee/ejores/v298y2022i3p801-820.html
- [S26] Crematory DES thesis: https://keep.hcmiu.edu.vn/handle/123456789/5076 ; BCP feasibility: https://democracy.bcpcouncil.gov.uk/documents/s40186/Appendix%202%20CDS%20Ltd%20Feasibility%20Report.pdf ; UK crematoria review 2016: https://assets.publishing.service.gov.uk/government/uploads/system/uploads/attachment_data/file/508321/Review_of_Crematoria_Provision_and_Facilities_2016.pdf
- [S27] 40 CFR 60.2887: https://www.law.cornell.edu/cfr/text/40/60.2887 ; 60.2977: https://www.law.cornell.edu/cfr/text/40/60.2977 ; OSWI 2025: https://www.federalregister.gov/documents/2025/06/30/2025-11446/standards-of-performance-for-new-stationary-sources-and-emission-guidelines-for-existing-sources ; NEI 2020 cremation TSD: https://www.epa.gov/system/files/documents/2023-04/NEI2020_TSD_Section29_Cremation.pdf ; NY crematories: https://esd.ny.gov/sites/default/files/media/document/SBESO-Air%20Pollution-Requirements-Crematories-December-2023.pdf
- [S28] CANA hearth life: https://CremationAssociation.org/blog/archives/06-2018 ; Fire Engineering: https://www.fireengineering.com/firefighting/firefighting-challenges-at-crematories/
- [S29] EV hearses: https://www.thedrive.com/news/somebody-turned-the-cheerful-vw-id-buzz-into-a-hearse ; https://electrek.co/2021/02/15/egeb-pennsylvania-funeral-home-tesla-y-green-plan-scotland-e-bikes/ ; https://www.autoexpress.co.uk/news/353022/tesla-model-s-based-coleman-milne-binze-hearse-revealed

Preneed and perpetual care:
- [S30] SOA 2015 preneed: https://www.soa.org/resources/experience-studies/2017/preneed-mortality-report/ ; 2000–04: https://www.soa.org/resources/experience-studies/2005-2009/2000-2004-preneed-ins-mort-study/
- [S31] NAIC GOES: https://www.conning.com/software-and-services/naic-goes
- [S32] Missouri NPS: https://mdn.org/2008/STORIES/PRENEED0.HTM ; judgment: https://cases.justia.com/federal/district-courts/missouri/moedce/4:2009cv01252/101368/2953/0.pdf
- [S33] Tobin 1974: https://ideas.repec.org/r/aea/aecrev/v64y1974i2p427-32.html ; ELM: https://elmwealth.com/spending-like-youll-live-forever/ ; Dybvig: https://dybfin.wustl.edu/research/papers/ratchet2p.pdf
- [S34] VA: https://law.lis.virginia.gov/vacode/54.1-2322/ ; CA: https://www.cfb.ca.gov/laws_regs/ecf_isor.pdf ; GA: https://law.justia.com/codes/georgia/2022/title-10/chapter-14/section-10-14-6/ ; IN: https://codes.findlaw.com/in/title-23-business-and-other-associations/in-code-sect-23-14-48-2-6/ ; LA: https://lcb.la.gov/wp-content/uploads/2025/02/Application-To-Elect-Total-Return-Distribution-Method.pdf ; 18-state claim: https://www.regions.com/insights/wealth/article/business-strategies-for-cemeteries

Records and verification:
- [S35] Splink: https://ijpds.org/article/view/1794
- [S36] Peeters, Steiner, Bizer (EDBT 2025): https://arxiv.org/abs/2310.11244
- [S37] Humphries et al.: https://arxiv.org/abs/2411.03340 ; Crosilla et al.: https://cris.unibo.it/retrieve/06d58d23-db99-448c-83a6-1c52a3651475/jd-03-2025-0082en.pdf ; Isom: https://arxiv.org/abs/2507.04132
- [S38] FamilySearch FTS: https://www.familysearch.org/en/blog/full-text-search-leaves-familysearch-labs
- [S39] GPR: https://www.ojp.gov/index%2Ephp/library/publications/detecting-buried-remains-using-ground-penetrating-radar ; https://nij.ojp.gov/library/publications/monitoring-long-term-controlled-grave-scenarios-using-ground-penetrating-radar ; https://par.nsf.gov/servlets/purl/10512021 ; https://secure-sha.org/assets/documents/Technical_briefs_articles/vol3article_04.pdf
- [S40] Chalmette NC: https://www.stantec.com/en/projects/united-states-projects/c/chalmette-national-cemetery-grave-marker-inventory-condition-assessment ; ISPRS 2025: https://isprs-annals.copernicus.org/articles/X-3-W4-2025/387/2026/
- [S-VA] VA NCA: https://www.cem.va.gov/cem/about/index.asp

Agents and gyms:
- [S41] τ-bench: https://arxiv.org/abs/2406.12045 ; τ²-bench: https://arxiv.org/abs/2506.07982
- [S42] CRMArena-Pro: https://arxiv.org/abs/2505.18878
- [S43] TheAgentCompany: https://arxiv.org/abs/2412.14161
- [S44] GDPval: https://arxiv.org/abs/2510.04374 ; ICLR slides: https://iclr.cc/media/iclr-2026/Slides/10008039_VxIDLgu.pdf
- [S45] Vending-Bench 2: https://epoch.ai/benchmarks/vending-bench-2 ; review: https://epoch.ai/benchmarks/vending-bench-2/review ; Arena: https://techcrunch.com/2026/07/29/claude-opus-5-became-downright-ruthless-when-tasked-with-running-a-vending-machine/
- [S46] EnterpriseArena: https://arxiv.org/abs/2603.23638
- [S47] E-Commerce Bench: https://arxiv.org/abs/2608.30730 ; CoffeeBench: https://arxiv.org/abs/2606.16613 ; OutfitterBench: https://arxiv.org/abs/2611.17933 ; FM-Bench: https://arxiv.org/abs/2608.18423
- [S48] METR: https://metr.org/blog/2025-06-05-recent-reward-hacking
- [S49] ImpossibleBench: https://arxiv.org/abs/2510.20270
- [S50] Emergent misalignment from reward hacking: https://arxiv.org/abs/2511.18397
- [S51] ForecastBench: https://arxiv.org/abs/2409.19839
- [S52] Kadian et al. 2020: https://arxiv.org/abs/1912.06321
- [S53] Uehara, Shi, Kallus: https://arxiv.org/abs/2212.06355

Governance:
- [S54] HHS decedents: https://www.hhs.gov/hipaa/for-professionals/privacy/guidance/health-information-of-deceased-individuals/
- [S55] Colorado SB 26-189: https://www.gtlaw.com/ar/insights/2026/5/colorado-repeals-and-replaces-the-colorado-ai-act
- [S56] FCC AI-voice ruling: https://docs.fcc.gov/public/attachments/FCC-24-17A4.pdf
- [S57] Colorado oversight: https://www.kunc.org/news/2024-06-09/colorado-to-tighten-regulations-on-funeral-homes-after-multiple-scandals ; https://dora.colorado.gov/press-release/department-of-regulatory-agencies-statement-on-support-for-funeral-home-investigation
- [S58] Alberta OIPC: https://oipc.ab.ca/p2010-ir-02/ ; Law 25: https://cfib-fcei.ca/quebec-law-25 ; PIPEDA scope: https://mccarthy.ca/en/dbic-privacy-laws ; PPCDA comparison: https://www.bennettjones.com/Insights/Blogs/2026/07/A-Comparison-of-the-PPCDA-PIPEDA-Quebecs-Privacy-Act-and-PIPA
- [S59] Bresnahan & Reiss 1991: https://ideas.repec.org/a/ucp/jpolec/v99y1991i5p977-1009.html

**Canonical † references** are cited inline by author, year and venue at each point of use. They were not re-fetched in this session and must be checked before any gate depends on their exact numbers.
