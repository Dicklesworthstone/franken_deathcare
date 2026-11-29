# R7 — Industry Primary Sources: SCI, Peers, Supply Chain, Systems of Record, Statistics, Regulation, Failure Modes

**Report:** R7 for FrankenDeathcare planning. **Access date for every source:** 2026-11-28.

**Labels:**
- **FACT**: read on the cited page.
- **FACT (snippet)**: taken from a search-engine result excerpt; the page itself was not opened. Weaker than FACT.
- **MANAGEMENT CLAIM**: a company's own characterization, or a statement on an earnings call.
- **ESTIMATE**: modeled or judgment value.
- **INFERENCE**: arithmetic or reasoning from facts.
- **OPEN**: not verified.

**Citations:** keys such as [SCI-Q326] or [C3] resolve in §8, the Source Index.

**Method and limits.**
- **Who did what:** I researched SCI, the statistics, regulation and failure modes, and the synthesis directly. Three parallel sub-agents researched peers (§2), equipment (§3) and software (§4). A fourth sub-agent (statistics/regulation) failed to launch because of the concurrency limit, so I did that part myself.
- **Search budget:** the shared web-search budget (200 per session) ran out mid-research. Some items were therefore checked only by fetching known URLs, or remain OPEN.
- **Pages that could not be fetched:**
  - SCI 2022 Investor Day deck: over 10 MB, and the download stalled.
  - Global Atlantic BusinessWire release: 403.
  - Everstory sites: DNS failure / 403.
  - nglic.com: 429.
  - NFDA news archive: JavaScript-rendered.
  - Arbor Memorial site: JavaScript-only.
  - Several vendor price pages: 403.
- **Recency:** no SCI investor day has been held since 2022 [SCI-IR]. The most recent management decks are the quarterly "Investor Presentation" PDFs; the Q3-2026 deck is dated October 2026 and was posted Nov 18, 2026 [SCI-IRQ326].

---

## 0. Executive summary (≤20 lines)

1. **SCI footprint (FACT [SCI-10K25][SCI-IRQ326]).** YE2025: 1,485 funeral homes and 500 cemeteries (312 combos). At 9/30/26: 1,997 locations (1,491 funeral homes, 506 cemeteries, 317 combos). 2025 revenue $4.31B; 25,187 associates; ~3,800 counselors; ~700k families; ~18% share of a ~$24B US+Canada market.
2. **Backlog.** $17.01B at YE2025: trust $8.28B / insurance $8.73B; funeral $11.97B / cemetery $5.04B. ~$18B per the Q3-26 call (MANAGEMENT CLAIM).
3. **2026 is volume-down, price-up, preneed-up.** Core comparable services −6.6% / −1.7% / −0.5% in Q1–Q3 (−3.1% YTD); core revenue per service ~+3%; funeral preneed +6.3% YTD, cemetery preneed +7.5% YTD.
4. **2026 guidance cut.** Adjusted EPS guidance went from $4.05–4.35 to $3.94–4.04. Causes cited: volumes, GA rate, healthcare, fuel, and selling comp moved to guaranteed hourly pay.
5. **Preneed carrier.** Global Atlantic (KKR) has been SCI's 10-year preferred preneed insurer since Jul 8, 2024 [GA-2024]. SCI Direct moved trust → insurance in 2025. 2025 production: insurance $816.9M vs trust $339.7M; GA revenue $292.1M.
6. **Management model [SCI-IRQ326].** Grow Revenue / Leverage Scale / Deploy Capital. "Local scale" means shared services, shared directors and counselors, "transportation and professional vehicles", "centralized care centers" and collective marketing.
7. **Capital targets.** Acquisitions $75–125M and growth capex $70–80M per year at low-to-mid-teen IRRs; maintenance ~$335M; leverage 3.5–4.0x (3.69x actual); payout 30–40%.
8. **SCI technology.** Beacon (preneed tablet) and HMIS+ (at-need point of sale) are named through the FY2024 10-K. FY2025 cites a CRM, portals and AI governance. An unnamed "system implementation" is excluded from guidance (OPEN).
9. **Peers (§2).** Carriage (CSV): 155 funeral homes / 28 cemeteries, $417M, 31% adjusted EBITDA, Q3-26 cemetery −7.8%. Park Lawn (private): 221 / 83. Foundation Partners: >225, new CEO. NorthStar: ~85. StoneMor: private since 2022. Matthews: Memorialization $842M, cremator business (MES) retained.
10. **Physical parameters (§3).** Retorts: 60–150 min cycles, 4–12 cases/day, hearth replacement every 1,000–5,000 cases. Alkaline hydrolysis legal in 26 states; human composting (NOR) in 14. Refrigeration triggers: FL 24 h (≤40 °F), MN 72 h, WA on receipt.
11. **Systems (§4).** Fragmented: Passare (gated API), Tribute (9k+), Tukios (10k+), PlotBox (bought MIS in 2025). QuickBooks is the de-facto GL. Join keys are weak, so the twin needs its own ID crosswalk.
12. **Regulation (§5).** FTC Funeral Rule: ANPR 2022, workshop 2023, no NPRM through Nov 2026; PRA extension notices in 2026; last undercover sweep 2023 (39 of 250+ in violation). California is the only state with an online-GPL mandate. Colorado now inspects and requires licensure from 2027.
13. **Failure catalogue (§5.5).** 26 dated incidents: Return to Nature (190 bodies), NPS ($450M preneed fraud), Tri-State (339 bodies), Menorah (~$100M), Eden ($80.5M), Burr Oak, CA AG v. SCI ($23M), and 2025–26 storage failures in MD, ME and Chicago.
14. **Prior dossier (§6c).** SCI, Carriage, Park Lawn, CDC, BLS and FTC facts verified. The "NFDA 2026: 64.3%" figure is unverified (latest found: 2025 report, 63.4% / 82.3% by 2045). The "healthy 2026" framing omits the guidance cut and margin compression.

---

## 1. Service Corporation International (NYSE: SCI)

### 1.1 Primary source register (SCI)

| Key | Document | Date | Notes |
|---|---|---|---|
| SCI-10K25 | FY2025 Form 10-K | filed 2026-02-12 | Items 1, 1A, 7. Note 9 (legal) was not reachable in the text extraction |
| SCI-10K24 | FY2024 Form 10-K | filed 2025-02-13 | Has the 2024 vs 2023 MD&A |
| SCI-10K23 | FY2023 Form 10-K | filed 2024-02-13 | Item 1 |
| SCI-Q425 | Q4-2025 earnings release and 2026 guidance | 2026-02-11 | PR Newswire copy of the 8-K exhibit |
| SCI-Q126 / Q226 / Q326 | Earnings releases, 8-K Ex. 99.1 | 2026-04-29 / 07-29 / 10-28 | sec.gov |
| SCI-10Q326 | Q3-2026 10-Q | 2026-10 | Trust and debt notes |
| SCI-IRQ326 | "Investor Presentation, October 2026" (Q3-26 deck) | posted 2026-11-18 | 21 pages; parsed with pdftotext |
| SCI-FACT25 | Investor Fact Sheet | June 2025 | 2 pages |
| SCI-PNACCT | Preneed Accounting Summary | June 2025 | Revenue-recognition rules |
| SCI-SUST25 | 2025 Sustainability Report | 2026 | 24 pages; workforce, energy, fleet, AI governance |
| SCI-CALLQ326 | Q3-2026 earnings-call transcript (Motley Fool text hosted on Webull) | 2026-10-29 | Secondary host. Contains speaker-name errors in Q&A |
| SCI-8K-Nov26 | 8-K Items 5.02 / 7.01 | 2026-11-04 | Executive agreements extended to 12/31/2027; $0.36 dividend |
| SCI-IR / SCI-EVENTS | IR home and events pages | — | 2026 events: Oppenheimer (May 6), BofA (May 13, Sep 22), UBS (Nov 10), Stephens (Nov 18), plus quarterly calls and decks |

### 1.2 Footprint and physical base

| Metric | YE2023 | YE2024 | YE2025 | 9/30/2026 | Source / label |
|---|---|---|---|---|---|
| Funeral service locations | 1,483 | 1,493 | 1,485 | 1,491 (US 1,337, CA 154) | FACT [SCI-10K23][SCI-10K24][SCI-10K25][SCI-IRQ326] |
| Cemeteries | 489 | 496 | 500 | 506 (US 489, CA 17) | same |
| Combination locations (funeral home on or adjoining an SCI cemetery) | 305 | 308 | 312 | 317 (63% of cemeteries) | same |
| Cemetery acreage | ~35,500 | ~35,800 | ~36,000 | — | FACT [10-Ks] |
| Developed share of acreage | ~66% | ~66% | ~66% | — | FACT |
| Unsold developed acreage | ~2,000 | ~2,000 | ~2,000 | — | FACT |
| Real estate owned | — | ~90% | ~90% | — | FACT [SCI-10K24][SCI-10K25] |
| North American revenue share | ~16% | ~17% | ~18% | ~18% | MANAGEMENT CLAIM [10-Ks][SCI-IRQ326] |
| Industry revenue denominator | — | — | ~$24B (US+Canada 2025, from Census/StatCan) | — | MANAGEMENT CLAIM [SCI-IRQ326] |
| Industry structure | — | independents ~74%, other consolidators ~9% | independents ~72%, other consolidators ~10% | — | MANAGEMENT CLAIM [SCI-FACT25][SCI-IRQ326] |
| Families served per year | ~700k | ~700k | ~700k | — | MANAGEMENT CLAIM [SCI-FACT25][SCI-SUST25] |
| Corporate HQ | 1929 Allen Pkwy, Houston (~160k sq ft); new ~250k sq ft HQ under construction (HQ cash spend $69.9M in 2025, $72.4M in 9M-26) | | | | FACT [SCI-10K25][SCI-Q326] |
| Canada weight | — | — | ~5% of revenue; ~6% of operating income | — | FACT [SCI-10K25] |

**Locations by state and province, YE2025 (funeral homes / cemeteries)** — FACT [SCI-10K25]

| | | | | |
|---|---|---|---|---|
| AL 35/13 | AZ 39/13 | AR 11/3 | **CA 166/43** | CO 29/11 |
| CT 21/0 | DE 0/1 | DC 2/0 | **FL 137/64** | GA 30/18 |
| HI 8/3 | ID 1/0 | IL 42/27 | IN 50/14 | IA 6/2 |
| KS 8/5 | KY 14/5 | LA 33/11 | ME 7/0 | MD 16/13 |
| MA 27/0 | MI 40/0 | MN 8/2 | MS 12/3 | MO 23/10 |
| NE 8/2 | NV 15/6 | NH 4/0 | NJ 21/0 | NM 1/1 |
| NY 54/0 | NC 51/17 | OH 45/14 | OK 11/7 | OR 14/4 |
| PA 25/16 | PR 6/9 | RI 6/0 | SC 12/9 | TN 42/18 |
| **TX 164/65** | UT 4/3 | VA 38/24 | WA 33/15 | WV 5/6 |
| WI 0/7 | AB 9/0 | BC 37/11 | MB 4/3 | NB 6/0 |
| NS 12/0 | ON 45/0 | QC 36/2 | SK 12/0 | **Total 1,485/500** |

**INFERENCE (gym seeding):**
- TX, CA and FL hold 467 funeral homes (31%) and 172 cemeteries (34%).
- Several states have funeral homes but no SCI cemeteries: NY, NJ, MA, MI, CT, ME, RI, NH, ON, NS. Those markets run funeral-only, typically under cemetery-ownership laws that restrict combination operation. That makes them a natural "funeral-only" regime in the simulator. Which laws apply in each state is OPEN; R-legal should confirm.

### 1.3 Segment structure and revenue lines, as SCI reports them

SCI reports two segments, funeral and cemetery. The line items below come from the earnings releases [SCI-Q326]. The recognition rules come from [SCI-PNACCT], with FACT labels.

| Segment | Line | What it is | Recognition |
|---|---|---|---|
| Funeral | Atneed revenue | Services and merchandise sold at time of need at core (funeral-home) locations | At service |
| Funeral | Matured preneed revenue | Preneed contracts fulfilled at death at core locations, including accumulated trust earnings and insurance growth | Deferred until death. "On average is ~10 years from time of sale" |
| Funeral | Core general agency (GA) and other revenue | Commissions from third-party insurers on policies funding preneed, plus core travel protection | At the time of the preneed sale. Insurance-funded selling comp is expensed immediately to match |
| Funeral | Non-funeral home revenue | SCI Direct (Neptune / Trident / National Cremation) fulfilled services | At death |
| Funeral | Non-funeral home preneed sales revenue | Merchandise delivered at sale (mainly travel protection) sold by SCI Direct | At sale |
| Cemetery | Atneed property; atneed merchandise and service | At-need interment rights, openings, merchandise | At delivery or performance |
| Cemetery | Recognized preneed property | Lots, mausoleum crypts, lawn crypts, niches sold preneed | When (1) the property is constructed and deliverable **and** (2) at least 10% of the price has been received |
| Cemetery | Recognized preneed merchandise and service | Markers, vaults (delivered or bonded storage); opening/closing and installation | On delivery or performance |
| Cemetery | Other | Mainly perpetual-care trust income and similar | — |
| Both | Trust-funded selling comp | Deferred | Recognized with the revenue |
| Both | Other selling costs (salaries, employer healthcare, overhead) | Expensed as incurred | — |

**KPI definitions (FACT [SCI-PNACCT][SCI-10K25]):**
- **Comparable:** locations owned for the entire current and prior period. The comparable base is reset each year. Example: 2024 comparable services were 347,894 in the FY2024 10-K but restated to 350,607 in the FY2025 10-K.
- **Recognition rate:** recognized preneed and atneed cemetery revenue divided by cemetery sales production.
- **Gym rule:** the twin must store a versioned comparable-set membership per period. Splicing published "comparable" series without that is a KPI-definition trap (INFERENCE).

### 1.4 SCI KPI table: 2023 / 2024 / 2025 / 2026 YTD

Sources by column:
- 2023 figures: [SCI-10K24][SCI-10K23][SCI-FACT25].
- 2024 figures: [SCI-10K24], restated where noted from [SCI-10K25].
- 2025 figures: [SCI-10K25][SCI-Q425].
- 2026 YTD: sum of Q1–Q3 releases [SCI-Q126][SCI-Q226][SCI-Q326]. Summing quarterly comparables gives an INFERENCE, because each quarter uses its own comparable set.

All rows are FACT unless labeled otherwise.

| KPI | 2023 | 2024 | 2025 | 2026 YTD (9M) / latest |
|---|---|---|---|---|
| **Revenue, consolidated ($M)** | 4,099.7 | 4,186.4 | 4,309.2 | 3,307.0 (+3.4%) |
| Funeral revenue ($M) | 2,303.0 | 2,324.2 | 2,405.5 | 1,838.0 |
| Cemetery revenue ($M) | 1,796.7 | 1,862.2 | 1,903.7 | 1,469.0 |
| Consolidated funeral services performed | — | 355,074 | 358,621 | 267,311 (vs 269,504) |
| Consolidated average revenue per service | — | $5,651 | $5,818 | $5,964 (vs $5,797) |
| Comparable services (on each year's base) | 356,782 (2024 base) | 347,894 (2024 base) / 350,607 (2025 base) | 347,696 | Core 216,924 vs 223,932 (−3.1%); total 260,285 vs 267,390 (−2.7%) INFERENCE |
| Comparable average revenue per service (total) | $5,532 | $5,671 / $5,658 (restated) | $5,823 | Q3 $6,022 (+2.8%) |
| Comparable core average revenue per service | — | — | Q4 $6,734 | Q1 $6,748 / Q2 $6,833 / Q3 $6,835 |
| SCI Direct (non-funeral-home) average revenue per service | — | — | Q4 $1,853 | Q1 $1,899 / Q2 $1,933 / Q3 $2,005 |
| Cremation rate, total comparable | 63.1% | 63.8% (63.9% restated) | 64.4% | Q3 65.0% |
| Cremation rate, core | — | — | Q4 57.8% | Q3 58.2% |
| **Funeral preneed sales production, comparable ($M)** | Consolidated: insurance 704.8 + trust 541.5 | Insurance 681.4 / trust 480.0 / other 43.6 (2025-base comparable) | **Insurance 816.9 / trust 339.7 / other 41.5 = 1,198.1** | 952.8 (vs 896.1, +6.3%) INFERENCE (sum) |
| Funeral preneed contracts | Insurance 113,095; trust 132,268 | Insurance 115,853; trust 113,686; other 4,581 | Insurance 160,342; trust 57,295; other 4,249 | Q3 core 39,033 (+5.7%); SCI Direct 19,450 (+6.0%) |
| Average preneed contract (Q3-26) | — | — | Q4: core $6,783, SCI Direct $3,094 | Core $6,711; SCI Direct $3,164 |
| GA revenue ($M) | 185.6 | 232.5 (230.9 restated) | 292.1 | Q3 core GA and other 63.8 (+12.5%) |
| GA ÷ insurance-funded production | ~26% (INFERENCE; 10-K: GA "typically averages approximately 25% of the total sale") | ~34% INFERENCE | ~36% INFERENCE | Call: rate fell on a single-pay mix shift |
| Comparable funeral gross profit (margin) | $496.7M (21.7%) | $464.1M (20.3%) | $488.8M (20.9%) | Q1 21.4% / Q2 18.5% / Q3 17.6% |
| **Cemetery preneed sales production ($M)** | 1,333.9 | 1,356.3 | 1,421.0 | 1,124.9 (vs 1,046.6, +7.5%) INFERENCE |
| Cemetery atneed sales production ($M) | 421.9 | 425.9 | 429.9 | — |
| Cemetery revenue mix 2025 ($M) | — | — | Atneed property 145.3; atneed merchandise and service 290.3; recognized preneed property 896.2; recognized preneed merchandise and service 421.7; other 150.2 | 9M: 109.8 / 216.5 / 666.8 / 343.5 / 132.4 |
| Comparable cemetery gross margin | 33.2% | 33.5% (33.6% restated) | 33.8% | Q1 32.8% / Q2 32.6% / Q3 33.2% |
| Cemetery recognition rate | — | Q4 101.3% | Q4 99.4% | Q1 91.0% / Q2 88.8% / Q3 96.6% |
| **Preneed backlog ($B, fair value)** | 14.84 (trust 7.06 / insurance 7.78) | 16.01 (7.64 / 8.37; funeral 11.45 / cemetery 4.56) | **17.01 (8.28 / 8.73; funeral 11.97 / cemetery 5.04)** | ~18 (MANAGEMENT CLAIM, call) |
| Assets behind the backlog ($B) | — | 15.83 | 16.81 (trust 8.08 + policies 8.73) | — |
| Trust investments, total ($B) | — | — | 7.97 ("at market" line, 12/31/25) | 8.52 (preneed 6.06; perpetual care 2.47) |
| Combined trust return | 16.3% | 12.3% | 15.1% (funeral 14.7%, cemetery 15.6%, perpetual care 14.7%) | 9M 6.2%; Q3 −0.7% |
| Trust allocation | — | — | ~60% equity / 26% fixed income / 10% alternatives / 4% money market | Unfunded PE commitments $532.6M (9/30/26) |
| Recognized trust income ($M) | Preneed 158.2; perpetual care 86.6 | 185.7; 96.4 | 202.2; 111.1 | 9M 181.6; 99.1 |
| **Operating cash flow ($M)** | 869.0 | 944.9 | 942.8 | 869.3 (FY guide adjusted 1,055–1,115) |
| Capex total ($M) | — | 373.6 | 388.6 | 275.0 |
| Capex: field improvements / cemetery development / digital and corporate | — | 134.3 / 164.8 / 33.0 | 135.9 / 167.9 / 24.4 | 80.5 / 127.6 / 18.0 (FY guide 140 / 170 / 25 = 335) |
| Growth capex (new funeral locations) ($M) | — | 41.5 | 60.4 | 48.9 (target $70–80M per year) |
| Business acquisitions ($M; units) | — | 181.2 (26 funeral homes, 6 cemeteries) | 101.3 (22 funeral homes, 2 cemeteries) | 73.3 (Q3 $34M in MI, IL, FL, IN; target $75–125M) |
| Real-estate acquisitions ($M) | — | 62.1 | 18.5 | 16.5 |
| Buybacks ($M; shares; average price) | 549.6; 8.70M; $63.17 | 249.8; 3.44M; $72.63 | 464.2; 5.86M; $79.15 | 318.9 (Q3 ≈700k shares at ~$80, call); ~$480M authorization left |
| Dividends paid ($M) / quarterly rate | — | 174.3 / $0.30 | 183.6 / $0.34 | 145.4 / $0.36 (declared Nov 4, 2026) |
| Leverage (net debt / EBITDA per credit agreement) | — | 3.65x | 3.67x | 3.69x (deck) / 3.7x (call); target 3.5–4.0x; covenant max 5.0x |
| Total debt | — | — | ~$5.1B principal; 79% fixed; 4.67% weighted average fixed rate | $5.17B; 4.88% weighted average |
| Adjusted EPS | $3.47 | $3.53 | $3.85 | Guide $3.94–4.04 (cut from $4.05–4.35) |
| Employees, full-time / part-time | 17,612 / 7,310 | 17,685 / 7,268 | 17,869 / 7,318 (25,187 total: US 23,054, CA 1,915, PR 218) | ~25,000 |
| Full-time split, operations / corporate | 14,840 / 2,772 | 14,946 / 2,739 | 16,556 / 1,313 | — |
| Sales counselors | ~3,800 | ~3,600 | ~3,800 | Headcount growth is "pillar 1" (call) |
| Union representation | — | ~2.4% | ~2.2% | — |

**Notes and inferences on the table:**
- **Corporate headcount roughly halved in 2025** (2,739 to 1,313). That looks like a reclassification, not layoffs, since total full-time rose. Treat corporate/field headcount splits as non-comparable across years (INFERENCE; OPEN).
- **Productivity (INFERENCE, 2025):**
  - About $2.62B preneed production ÷ about 3,800 counselors ≈ **$690k per counselor per year**.
  - About 358.6k services ÷ 1,485 funeral locations ≈ **241 services per location per year**, including SCI Direct volumes. Core only: about 295k ÷ 1,485 ≈ 199.
  - Funeral revenue per location ≈ **$1.62M**; cemetery revenue per cemetery ≈ **$3.81M**.
- **Seasonality (FACT, INFERENCE on the ratio).** Comparable core services were 81,911 in Q1-25, 72,120 in Q2-25 and 69,901 in Q3-25. Q1 runs about 15–17% above Q3, the flu-season peak. Management attributes the Q1-26 decline to "a strong prior-year flu season" [SCI-Q126].

### 1.5 SCI 2026 quarterly comparable detail (all FACT)

| Metric | Q4-25 | Q1-26 (Δ YoY) | Q2-26 (Δ) | Q3-26 (Δ) |
|---|---|---|---|---|
| Atneed services | 44,093 (−4.0%) | 47,978 (−8.1%) | 44,482 (−3.0%) | 43,387 (−1.3%) |
| Matured preneed services | 26,786 (+1.6%) | 28,509 (−4.1%) | 26,384 (+0.5%) | 26,184 (+1.0%) |
| Core services | 70,879 (−1.9%) | 76,487 (−6.6%) | 70,866 (−1.7%) | 69,571 (−0.5%) |
| SCI Direct services | 14,952 (+0.7%) | 15,116 (−2.9%) | 14,178 (+0.5%) | 14,067 (+2.0%) |
| Total comparable services | 85,831 (−1.5%) | 91,603 (−6.0%) | 85,044 (−1.4%) | 83,638 (−0.1%) |
| Core average revenue per service: atneed / matured preneed | $6,507 / $7,108 | — | — | $6,523 / $7,352 |
| Core average revenue per service | $6,734 (+3.2%) | $6,748 (+3.5%) | $6,833 (+3.3%) | $6,835 (+2.8%) |
| SCI Direct average revenue per service | $1,853 (+11.4%) | $1,899 (+9.5%) | $1,933 (+8.7%) | $2,005 (+8.4%) |
| Core / total cremation rate | 57.8% / 64.9% | 57.8% / 64.5% | 58.0% / 64.8% | 58.2% / 65.0% |
| Funeral preneed production ($M) | 294.1 (+11.0%) | 306.0 (+6.3%) | 323.3 (+6.6%) | 323.5 (+6.1%) |
| Core preneed contracts | 34,892 (+10.4%) | 36,247 (+2.9%) | 38,642 (+6.7%) | 39,033 (+5.7%) |
| Comparable funeral gross margin | — | 21.4% (−300 bp) | 18.5% (−130 bp) | 17.6% (flat) |
| Comparable cemetery revenue ($M) | 508.3 (+0.9%) | 465.5 (+7.1%) | 496.9 (+4.8%) | 503.4 (+4.0%) |
| Cemetery gross margin | — | 32.8% | 32.6% | 33.2% (−110 bp) |
| Cemetery preneed production ($M) | 368.5 (+2.2%) | 356.2 (+9.7%) | 399.5 (+8.0%) | 369.2 (+4.8%) |
| Recognition rate | 99.4% | 91.0% | 88.8% | 96.6% |
| Revenue ($M) | 1,111.5 | 1,096.5 | 1,103.3 | 1,107.3 |
| Adjusted EPS | $1.14 | $0.97 | $0.90 | $0.97 |
| Operating cash flow ($M) | 212.9 | 333.8 | 238.7 | 296.8 |
| FY2026 adjusted EPS guidance in effect | $4.05–4.35 (new) | $4.05–4.35 | $4.10–4.30 | **$3.94–4.04** |

**Management commentary, Q3-26 call (MANAGEMENT CLAIM [SCI-CALLQ326]):**
- **Volumes and share:** volumes are about 200 bp below the February plan, a $0.18–0.20 EPS headwind. Market share was "maintained." October volumes were "down slightly." 2027 volumes are expected "flat to slightly higher."
- **Sales compensation:** the move to guaranteed hourly wages for retention raised the selling-comp rate by 40 bp in funeral and 100 bp in cemetery. That cost about $1M and about $5M of Q3 gross profit, about $0.05 EPS for the year.
- **Fixed costs:** consolidated fixed costs rose 4.1% in Q3 (Q2: 2.7%) on healthcare, fuel and media. Management is "reviewing fleet size and usage."
- **Cemetery recognition:** property production rose 4% but recognition only 1%, deferring about $6M. The plan is to sell more "ready-to-deliver property."
- **Sales pillars:** counselor headcount, lead effectiveness, seminars and large sales.
- **Pricing:** inflationary price increases "in waves," plus annual market reviews.
- **Search channels:** consumer discovery is shifting from SEO to "AI engines, local services ads and paid search."
- **Insurance mix:** single-pay insurance is gaining. Down payments are higher and financing is lower. A higher cancellation reserve applies to the new insurance stream.

### 1.6 Preneed engine: funding, partner, sales force, accounting

| Item | Finding | Label / source |
|---|---|---|
| Preferred insurer | Global Atlantic Financial Group (KKR-owned; subsidiaries include Forethought Life and Accordia). 10-year preferred-provider partnership. The release cites "electronic claim submissions" and new jobs in Batesville IN, Des Moines and Hartford | FACT [GA-2024] |
| SCI's own wording | "In July 2024, we finalized our agreement to change our preferred preneed insurance provider in the United States." The 10-K does not name the carrier | FACT [SCI-10K24][SCI-10K25] |
| Prior carrier | The Global Atlantic release says the deal "deepen[s] an existing relationship." The identity of the pre-2024 "preferred" carrier is not established | OPEN |
| Transition | Q4-25: "both sales forces fully transitioned to our new insurance provider." SCI Direct moved trust→insurance in 2025: trust-funded contracts fell from 113,686 to 57,295; insurance rose from 115,853 to 160,342 | FACT [SCI-Q425][SCI-10K25] |
| Funding design | Blended insurance and trust approach described as "cash flow neutral," because GA commissions offset selling comp | MANAGEMENT CLAIM [SCI-10K25] |
| GA commission level | FY2023 10-K: commissions "typically averages approximately 25% of the total sale." 2025 GA revenue rose on higher commission rates | FACT [SCI-10K23][SCI-10K25] |
| Sales force | About 3,800 counselors (2025). "Higher attrition than other roles." Leads come from digital channels, community events and seminars, a CRM with analytics, and SEO | FACT [SCI-10K25][SCI-SUST25] |
| Comp redesign | Q4-25: core preneed counselors shifted "from variable to fixed compensation" (+$5.4M Q4 cost). 2026: guaranteed hourly wages, part of the cost expensed rather than deferred | FACT [SCI-Q425][SCI-Q326] |
| Average time to maturity | About 10 years from sale to death | FACT [SCI-PNACCT] |
| Trust administration | Independent trustees manage most trusts. About 95% sit with five large financial institutions (unnamed). SCI has a wholly owned RIA | FACT per sub-agent reading of [SCI-10K24]; institutions OPEN |
| Gym implication | Funding choice drives the timing of recognized revenue and cash: insurance means GA now, trust means deferral until death. Comp design drives the expense timing. These are separate levers the agent can mis-set | INFERENCE |

### 1.7 Operations, technology, workforce and ESG disclosures relevant to the twin

| Topic | Disclosure | Label / source |
|---|---|---|
| Local scale levers (verbatim deck list) | "Optimize customer experience • Share services • Funeral directors and sales counselors • Transportation and professional vehicles • Centralized care centers • Collective marketing" | MANAGEMENT CLAIM [SCI-IRQ326] |
| National scale levers | "Leading National Brand; Supply chain cost advantages; Premier preneed sales program; Customized sales and marketing tools; Leading cemeteries with tiered property; Preferential economics in preneed trust and insurance; Training and development through Dignity University®" | MANAGEMENT CLAIM [SCI-IRQ326] |
| Care centers | Sustainability report names "funeral homes, personal care centers, crematories, and cemeteries" as distinct facility types. No count is disclosed | FACT [SCI-SUST25]; count OPEN |
| Crematories | Crematoria listed as an operation type; count not disclosed. "Began opportunistically replacing older cremation units with newer models that have better automated controls"; "added a water cremation unit." Human composting and water cremation offered "at select locations" | FACT [SCI-10K25][SCI-SUST25] |
| Fleet | "Our fleet consists of funeral procession vehicles and cars for sales and operations associates." The plan is to increase fuel-efficient vehicles. Management is "reviewing fleet size and usage" because of fuel costs. Fleet count not disclosed | FACT [SCI-SUST25]; MANAGEMENT CLAIM [SCI-CALLQ326] |
| Utilities | Utility-usage reporting system implemented in 2023 across "almost 2,000" sites. Purchased electricity 116,558 MWh (2024) and 135,163 MWh (2025); renewable share 18% and 20%. Water withdrawn 12.94 and 12.37 million m³; reclaimed 3.54 and 3.87 million m³. Recycling 3,467 t (2025). Scope 1 and 2 are computed by a third party from utility bills plus crematory and fleet fuel; values appear only as graphics | FACT [SCI-SUST25] |
| Electricity per location | ≈135,163 MWh ÷ ~1,991 sites ≈ **68 MWh per site per year** | INFERENCE |
| Systems (named) | "Our mobile preneed sales system, Beacon, provides customers with a full digital presentation experience." "Our atneed point of sale system, HMIS+, uses a digital platform enabled with high resolution video." Both named in the FY2023 and FY2024 10-Ks; not found in FY2025 text | FACT [SCI-10K23][SCI-10K24]; absence in FY2025 per sub-agent full-text check |
| Systems (FY2025) | CRM "drives productivity and sales production through data analytics and follow-up campaigns"; enhanced websites and customer portals (usability and payment flow) | FACT [SCI-10K25] |
| Unnamed system program | 2026 guidance excludes "system implementation and transition costs." Digital capex: $33.0M (2024), $24.4M (2025), $18.0M (9M-26) | FACT [SCI-Q425][SCI-Q326]; which system is OPEN |
| AI governance | Employee AI Use Policy; AI Governance and Advisory Committee; "deploying practical use cases." Cyber program assessed against NIST CSF; no material incident in 2025 | FACT [SCI-10K25][SCI-SUST25] |
| Customer KPIs | "Voice of Customer survey program, capturing real-time feedback from families." Google reviews are monitored. "Key service quality metrics are incorporated into incentive compensation programs for executive and field leadership" | FACT [SCI-SUST25] |
| Workforce development | Dignity University (over 59,000 courses). Paid apprenticeship toward funeral director/embalmer licensure; mortuary-science scholarships. 69% of management openings filled internally; 561k training hours (2025). Engagement survey "We Listen" scored 8.3/10 | FACT [SCI-SUST25] |
| Benefits cost signal | 401(k) match about $60M (2025); about 9,526 associates in group health plans; healthcare inflation flagged in 2026 | FACT [SCI-SUST25][SCI-10K25][SCI-Q326] |
| Risk factors (operations) | Federal and state wage-and-hour and overtime exposure. High fixed costs that "do not decline with lower volumes." Lower revenue on cremations. Cyber, ransomware, AI and third-party breaches. Trust market risk. FTC review since 2020 with possible rules on refunds, trusts and surety. Canada FX | FACT [SCI-10K25] |
| Legal | California AG / county DAs case (filed Dec 2019) settled May 2024: $23M penalty plus restitution over preneed cremation refunds and trusting. Deck footnote: 2022 $64.6M legal settlement estimate (Florida private litigation) and California AG settlement discussions. Q4-2024 California reserve reduced by $20.3M | FACT (snippet) [CA-AG-2024]; FACT [SCI-IRQ326] |

### 1.8 SCI capital allocation framework (management)

| Element | Target or actual | Label / source |
|---|---|---|
| Long-term adjusted EPS growth | 8–12% per year: organic growth 5–7% plus capital deployment 3–5% | MANAGEMENT CLAIM [SCI-IRQ326][SCI-FACT25] |
| Funeral (organic) | "Modest revenue growth driven by steady volume and sales average growth supporting stable margins" | MANAGEMENT CLAIM [SCI-IRQ326] |
| Cemetery (organic) | "Low to mid-single digit % preneed sales growth supporting increasing margins" | MANAGEMENT CLAIM [SCI-IRQ326] |
| Acquisitions | $75–125M per year, "low-to mid-teen IRRs," mostly in existing markets. Seller-side benefits cited: merchandising and packaging, cemetery tiering, reinvestment capital, scale cost savings | MANAGEMENT CLAIM [SCI-IRQ326] |
| Growth capex | $70–80M per year, low-to-mid-teen IRRs: facility upgrades, new builds where acquisitions are "prohibitive," land for future development | MANAGEMENT CLAIM [SCI-IRQ326] |
| Maintenance capex | 2026 guide $335M: field improvements $140M, cemetery development $170M, digital and corporate $25M | FACT [SCI-Q326] |
| Free cash flow definition | Adjusted operating cash flow minus maintenance capex (field + cemetery development + digital/corporate). 2026 about $750M (vs $637M) | FACT [SCI-IRQ326]; MANAGEMENT CLAIM on the value [SCI-CALLQ326] |
| Shareholder returns | About $8.2B returned since 2004. Shares outstanding down about 60% since mid-2004. Dividend per share CAGR 15% (2005–2025). Payout target 30–40% of adjusted earnings | MANAGEMENT CLAIM / FACT [SCI-IRQ326][SCI-10K25] |
| Leverage | Target 3.5–4.0x; actual 3.69x at 9/30/26. Liquidity $1,687M (cash $173M plus revolver $1,514M). The deck's maturity chart (2026–2032; senior bond coupons 3.375–7.5%; tranche sizes $550–850M) did not extract cleanly, so the year-by-tranche mapping is OPEN. Bank facility due Nov 2030; HQ facility due Feb 2037 [SCI-10Q326] | FACT [SCI-IRQ326][SCI-10Q326] |
| Tax lever | Renewable-energy (solar) tax credit investments: $52.1M of credits in 9M-26. About $40M reduces 2026 cash taxes | FACT [SCI-10Q326]; MANAGEMENT CLAIM [SCI-CALLQ326] |


---

## 2. Other operators and suppliers

These facts come from a sub-agent's reading of primary filings and company pages. Source keys resolve in §8.2.

### 2.1 Carriage Services, Inc. (NYSE: CSV)

**Identity and leadership.**
- No rename and no ticker change (FACT [C1][C2]).
- CEO: Carlos Quezada. President and COO: Steven Metzger, effective Feb 2, 2026 (FACT [C1][C3]).
- Q1-2026 restructuring merged the funeral reporting units into one, with no impairment (FACT [C2]).

| KPI | 2023 | 2024 | 2025 | 2026 YTD (9M) | Source |
|---|---|---|---|---|---|
| Funeral homes / states | 171 / 26 | 162 / 26 | 155 / 24 (136 owned, 19 leased) | 155 / 24 | FACT [C7][C6][C3][C2] |
| Cemeteries / states | 32 / 11 | 31 / 11 | 28 / 9 | 28 / 9 | FACT |
| Revenue ($M) | 382.5 | 404.2 | 417.4 (funeral 269.2 / cemetery 148.2) | 309.3 (−0.9%) | FACT [C5][C4][C3][C1] |
| Funeral contracts | 45,340 | 43,881 | 43,523 | 31,760 (−3.4%) | FACT |
| Same-store contracts | — | — | +2.3% | Q3 +2.3% (9,787). Q1 −5.8% and Q2 −3.5% per a secondary source | FACT [C1]; OPEN [C9] |
| Average revenue per contract | $5,401 | $5,554 | $5,693 | $6,010 (+3.2%); Q3 $5,930 (+1.9%). The definition changes between years | FACT; INFERENCE caveat |
| Cremation rate | 59.2% | 60.2% | 61.0% | 60.9%; Q3 61.6% | FACT |
| Adjusted EBITDA (margin) | $113.2M (29.6%) | $126.2M (31.2%) | $130.7M (31.3%) | $94.7M; Q3 margin 27.6% vs 32.1% | FACT |
| 2025 adjusted operating profit, funeral / cemetery | — | — | $112.0M (41.6%) / $75.0M (50.6%), before overhead | — | FACT [C3]; margin INFERENCE |
| Capex total (maintenance / growth) | $18.0M (8.1 / 10.0) | $16.1M (7.3 / 8.8) | $20.6M (7.0 / 13.6) | $15.1M | FACT |
| Bank leverage | 5.1x | 4.3x | 4.0x | — | FACT. A 3.5–4.0x target appears only in a secondary source (OPEN) |
| Employees, full-time / part-time | 1,249 / 1,353 | 1,200 / 1,220 | 1,248 / 1,073 | — | FACT |
| Preneed-funded share of funerals | ~15% | ~15% | ~16% | — | FACT |
| Preneed funeral contracts sold | — | 10,750 | 11,967 | Q3 insurance-funded +7.0% | FACT |
| Trusts: preneed funeral / preneed cemetery / perpetual care ($M) | 107.8 / 96.4 / 85.3 | 106.2 / 98.1 / 85.1 | 115.4 / 109.2 / 95.6 | 110.5 / 113.0 / 99.1 | FACT |
| 2025 trust returns | — | — | funeral 6.1% / cemetery 6.6% / perpetual care 6.6%. In-house adviser CSV RIA manages ~80% | — | FACT [C3] |
| Cemetery preneed | — | — | ~64% of cemetery operating revenue from preneed property. 14,407 interment rights at $5,836 average; production $85M (+8.4%) | Q3: 3,307 rights at $6,363 | FACT |
| Preneed carrier | Exclusive 10-year national agreement with NGL, and with Precoa as marketer, from May 16, 2023 (incentive $6.0M) | | | | FACT [C8][C7]; identity is INFERENCE from the matching date |

**Deals and capital.**
- 2025 acquisitions: 8 funeral homes, 1 cemetery and 1 cremation business (Florida) for $56.5M, plus $2.5M of real estate.
- 2025 divestitures: 13 funeral homes and 4 cemeteries for $40.4M (gain $1.5M), plus a $4.0M property sale.
- 2026: about $6.0M of acquisitions. Pipeline: more than $14M of annual revenue under contract or LOI (MANAGEMENT CLAIM [C1]).
- Debt: $400M of 4.25% notes due 2029; new $300M credit facility (Q3-26). A $100M ATM program was terminated unused on Oct 4, 2026 (FACT [C1][C2][C3]).

**Guidance revisions.**
- Feb 2026: revenue $440–450M, EBITDA $135–140M.
- Nov 2026: revenue $415–420M, EBITDA $125–130M, EPS $2.90–3.05.
- Stated causes: first-half mortality, cemetery preneed, MLP trust taxes, deal timing (FACT [C4][C1]).

**Technology.**
- A "next-generation sales enablement platform" launched in Q4-25 and produced $2.6M of preneed, 12% of Q4 property sales (FACT [C3]).
- Q3-26: "a comprehensive sales performance dashboard and AI-powered tools" in cemetery sales (FACT [C1]).
- Operating model: "decentralized platform" with a "Houston Support Center"; no hub model is disclosed (MANAGEMENT CLAIM [C4]).

### 2.2 Matthews International (NASDAQ: MATW; fiscal year ends Sept 30)

| Item | Finding | Label |
|---|---|---|
| Segments | Memorialization; Industrial Technologies. "Brand Solutions" is now only a 40% equity stake in Propelis | FACT [M1] |
| Memorialization sales | FY23 $843.0M; FY24 $829.7M; FY25 $809.5M; FY26 $842.1M (+4%, "record") | FACT [M4][M1] |
| Memorialization adjusted EBITDA | FY24 $162.6M; FY25 $169.5M; FY26 $177.0M (≈21.0% margin) | FACT; margin INFERENCE |
| Products | Cast bronze and granite memorials; caskets (company-owned US distribution); cremation products; embalming chemicals (The Dodge Company, acquired ~May 2025); cremation and incineration equipment | FACT [M4] |
| Matthews Environmental Solutions (MES) | **Not divested**; reported inside Memorialization. Human and pet cremators and incinerators rated 25–250 kg/h; "5,000 installations"; M-Pyre used in "over 3 million cremations" | FACT / VENDOR CLAIM [M5] |
| Divested | SGK → Propelis (May 1, 2025; 40% retained). Warehouse automation → Duravant (Dec 2025; ~$230M per snippet). European packaging (FQ1-26). Turkish subsidiaries | FACT [M1][M3]; amounts FACT (snippet) [M6][M7] |
| Volume trend | FY25–FY26: "lower unit sales of caskets, bronze and granite memorial products, and cremation equipment" from lower US (casketed) deaths, offset by price. Casket units not disclosed | FACT [M4][M3][M2] |
| Balance sheet | Debt $610.4M; cash $26.1M (9/30/26); ≈3.6x net leverage. No FY27 guidance; "evaluate strategic alternatives across the remaining portfolio" | FACT [M1]; leverage INFERENCE |
| Plants | Apopka FL; Aurora IN; Elberton GA; Pittsburgh PA; Richmond IN; Searcy AR; Whittier CA; York PA; Mississauga ON; Monterrey MX; Colorno IT; Dandenong AU. Distribution hubs: Dallas, Fontana, Harrisburg, Indianapolis, Stone Mountain | FACT [M4] |

### 2.3 Private consolidators, carriers, and merchandise suppliers

| Company | Ownership and status (late 2026) | Scale | Notable 2025–26 | Label / source |
|---|---|---|---|---|
| **Park Lawn Corp.** | Private since Aug 9, 2024. Viridian Acquisition (Homesteaders Life plus Birch Hill funds) paid C$26.50 per share (~C$1.2B including net debt). Split between owners OPEN | Directory: 221 funeral homes, 83 cemeteries, 37 "on-sites"; 18 states plus ON and QC. HQ Toronto and Houston | 2026 deals: South Mississippi Funeral Services (20 funeral homes + 2 combos, Mar 2); Oklahoma City (Feb), Jackson TN (Mar), Cushing OK (May), Stillwater OK (Jun), Bethany OK (Jul), Loves Park IL (Oct). ≈33 locations added | FACT [P1][P2][P4] |
| **Foundation Partners Group (FPG)** | Recapitalized Aug 4, 2025 by unnamed "institutional investors." New board Oct 2025. Jim Evanger became CEO June 12, 2026 | "Over 250" (2025) → ">260" → "more than 225 funeral homes, cremation centers and cemeteries" in 21 states (Jun 2026). About 130 brands (Tulip, Cremation Society of MN, Funeral Alternatives, Baldwin Brothers, Anderson-McQueen …) | Plan: "Centers of Excellence," data and analytics, fleet and facility upgrades, "care centers," a shift from acquisition to integration. Claims to be "second-largest… based on the number of families served" | FACT [F1][F2][F3][F5]; MANAGEMENT CLAIM |
| **NorthStar Memorial Group** | Private, Houston | "Twelve states with over 85 funeral and cemetery locations" (menu shows 13 states). Smart Cremation is a division | Flagships: Memorial Park (Memphis TN); Mountain View (Lakewood WA); Palm Beach Memorial Park | FACT [N1–N4] |
| **StoneMor → Axar / Everstory** | Taken private Nov 3, 2022 at $3.50 per share by Axar Cemetery Parent Corp. Deregistered Nov 14, 2022. The Everstory brand is from memory; sites unreachable | At closing: 302 cemeteries and 74 funeral homes in 23 states plus PR | 2025–26 activity OPEN | FACT [S1][S2]; brand OPEN |
| **Homesteaders Life** | Mutual holding company system (2024). AM Best A- for the 15th year (Jun 2026). Co-owns Park Lawn | $4.4B AUM; >$5B in force; 100,525 policies issued in 2024; >800k families; $250M of funeral-home lending | Claims to be "most often-used preneed company in America." EnGauge CRM on Salesforce | FACT [H1–H3]; MANAGEMENT CLAIM [H2][H4] |
| **Global Atlantic / Forethought** | KKR (bought the remaining 37% in Jan 2024, per snippet) | SCI's preferred preneed insurer since Jul 2024 (10 years) | eApp and preneed agent portal | FACT [GA-2024]; FACT (snippet) |
| **NGL + Precoa** | Mutual insurer (NGL); Precoa is the preneed marketer | Carriage's exclusive partner since May 2023 | Precoa claims 2.2M appointments and 930k families prearranged | FACT [C8]; VENDOR CLAIM |
| **Funeral Directors Life** | Owned by Directors Investment Group, **the same parent as Passare** | Preneed carrier | Tightest carrier-to-case-system linkage | FACT (snippet); INFERENCE |
| **Batesville** | Hillenbrand sold it Feb 1, 2023 to BL Memorial Partners (LongRange Capital) for $761.5M | Plants not listed (OPEN) | Bought Halcyon software (Sep 2024). Sold websites to Tukios (Jul 2025). Sold MIS to PlotBox (Oct 2025). Launched a Remembrance Store (Oct 2025). Eterneva investment (Apr 2026) | FACT [B1–B4] |
| **Aurora Casket** | Matthews, per the Aurora IN plant | — | — | INFERENCE |
| **Wilbert Funeral Services** | "A Marmon / Berkshire Hathaway Company" (per site caption; terms OPEN) | Founded 1880. Licensed-manufacturer network across US and Canada via the Wilbert Manufacturers Association (count OPEN) | Vaults, urn vaults, caskets, monuments; "Pierce by Wilbert" embalming chemicals | FACT [W1–W3] |
| **Arbor Memorial (Canada)** | Private since Nov 26, 2012 (Scanlan family vehicle with Fairfax and JC Clark) at C$32.00 per share | At 2012: 41 cemeteries, 27 crematoria, 92 funeral homes in 8 provinces. Current counts OPEN | Regulated in Ontario by the BAO (Funeral, Burial and Cremation Services Act, 2002; licensee-funded; Compensation Fund) | FACT [A1][A3] |
| **Dignity / Life Services Group (UK; analogue only)** | Holding company Life Services Group Ltd. Castelnau lists it as a holding; take-private consortium per memory | 585 sites; 45 owned crematoria; ~3,000 colleagues; ~200k families per year. Brands include Simplicity Cremations and Farewill. Funeral plans are FCA-regulated. Bond reporting via Dignity Finance PLC | Analogue: securitized, crematorium-heavy, moving into direct cremation and digital probate | FACT [D1–D4] |
| **Meadow Memorials** | $11M Series A (Mar 20, 2026) | "Largest independent provider in CA"; entering TX and WA | "Software-driven, asset-light" | FACT (secondary) [V-MEADOW] |
| **Legacy Funeral Group** | Houston, founded 1998 | Texas locations | — | FACT (thin) [L1] |

---

## 3. Equipment and fleet supply chain: parameters for physical assets

These facts come from a sub-agent. Source keys E1–E57 resolve in §8.3. The sub-agent's "SNIPPET" label is rendered here as FACT (snippet).

### 3.1 Flame cremation (human retorts)

| Model | Max case | Rate | Average cycle | Cases per day | Fuel and size | Label |
|---|---|---|---|---|---|---|
| B&L N-20SA / N-20 / N-20AA | 400 / 700 / 800 lb | 125 / 150 / 175 lb/h | 150 / 120 / 100–120 min | — | N-20: 1.5 MMBtu/h max (afterburner 1.0 + cremation 0.5); 24,000 lb; 75 ft³; stack ≥18 ft | FACT [E1][E2] |
| B&L Phoenix II-1 / II-1S / II-2 / II-3 | 1,000 / 1,200 lb | 200 / 250 lb/h | 70–90 / 60–80 / 60–70 / 45–60 min | — | 1.5 MMBtu/h max, 0.1 minimum modulation; 32,000 lb | FACT [E1][E3] |
| Matthews PRO30 / PRO50 | 750 / 1,000 lb | — | PRO50 "≤100 min" | 4–5 / 6 | PRO50 claims "50% less gas per case" | FACT; VENDOR CLAIM [E7][E8] |
| Matthews MAX80 / MAX100 | 1,000 lb | — | MAX80 "≤75 min" | 8 (up to 10) / "12+" | 34,000 / 40,000 lb; MAX100 has an in-line autoloader | FACT [E5][E6][E4] |
| Matthews Power-Pak II Plus; Super Power-Pak III Plus | — | — | — | "Up to 6 in 10 h"; designed for 800–2,000 cases per year | — | VENDOR CLAIM (snippet) |
| Facultatieve FT II/III | — | — | 75–90 min gas; 110–120 min electric | — | ~20 m³ natural gas per case excluding preheat (2007 sheet) | VENDOR CLAIM (snippet) |
| U.S. Cremation Equipment; IEE; DFW Europe | — | — | — | — | — | OPEN |

| Operations parameter | Value | Label |
|---|---|---|
| Gas per case (US) | 12–50 therms; "25 therms" common average | FACT (secondary) [E13] |
| Gas per case (modern UK units) | ~10 m³ at 2 consecutive cases per day, falling to <5 m³ at ≥6. Large preheat penalty | FACT [E14]; INFERENCE |
| Secondary chamber | ≥2 s residence time at 850–950 °C. Mercury abatement ~95%. SNCR NOx 60–80% (£20–25k per cremator) | FACT [E14] |
| Hearth replacement | Manufacturer answers 1,000–5,000 cases (averages 1,250–2,500); about 2–3 days downtime from cold. Partial overlay costs ~10% of full and adds ~1.5 years | FACT / MANAGEMENT CLAIM [E11] |
| UK municipal benchmark | Full reline £50k at ~3,000 cases; hearth at ~1,500; maintenance ~£8k per year; 20-year life | FACT [E12] |
| Capex | Retort installed ~$135k (2021). Building addition ~$132k; project ~$267k. Outsourced trade-crematory fee ~$350 per case | MANAGEMENT CLAIM [E15] |
| Processor | Matthews ECP-200: under 30 s per case; 120 V / 30 A | FACT [E9] |
| Federal air rules | Crematories are excluded from OSWI/CISWI; EPA kept the exclusion (90 FR 27939, Jun 30, 2025). State and local permits govern; typical opacity limit ~20% (ESTIMATE) | FACT [E16][E17] |

### 3.2 Alkaline hydrolysis (AH) and natural organic reduction (NOR)

| Item | Value | Label |
|---|---|---|
| AH cycle | Bio-Response: 6–8 h at 300 °F or 18–20 h at 200 °F. Resomation S750: 3.5–4 h at 150 °C. Secondary ranges: 3–8 h (high pressure), 14–16 h (low pressure); ~100 gal per chamber | VENDOR CLAIM [E22][E23]; FACT (secondary) [E21] |
| AH capex / price | Installed ~$180–270k (vs ~$130k flame). Consumer premium of a few hundred to ~$1,000 over direct flame cremation | FACT (secondary) [E21] |
| AH legal (human) | **26 states:** AL, AZ, CA, CO, CT, FL, GA, HI, ID, IL, KS, ME, MD, MN, MO, NV, NC, OK, OR, SC, TN, UT, VT, WA, WV, WY. Prohibited in NH; ruled not acceptable in OH. No new 2025–26 enactments found (IN, TX failed; RI and DC pending) | FACT [E19][E20] |
| AH regulatory risk | WA petition (Nov 2025; Board of Health agenda Jan 2026) seeks a moratorium on sewer discharge of hydrolysate over prion concerns | FACT [E26] |
| NOR providers | Recompose: $7,000, 8–12 weeks. Return Home: $5,950; 30–60 days in vessel plus ~30 days rest; 74 vessels. Earth Funeral: ~45 days | FACT [E29][E31][E32][E33] |
| NOR process rules | MN: ≥131 °F for ≥72 consecutive hours; vessel within 14 days of custody; contaminants <0.01 mg/kg. WA: metals and pathogen tests | FACT [E34][E27] |
| NOR legal | **14 states** (Recompose, updated Nov 20, 2026): WA 2019, CO 2021, OR 2021, VT 2022, CA 2022 (services expected 2027), NY 2022, NV 2023, AZ 2024, MD 2024, DE 2024, MN 2024 (effective Jul 1, 2025), ME 2024, GA 2025, NJ 2025. Pending in RI, NH, UT, IL, OH, TX, IN, MA | VENDOR CLAIM [E28]; MN FACT [E34] |

### 3.3 Refrigeration, fleet, prep room, cemetery equipment

| Item | Value | Label |
|---|---|---|
| Cabinets | Mopec (Mortech) 1–9 bodies; Matthews PolarPak 3 bodies at 115 V. Prices quote-only; ESTIMATE $8–20k for 2–3 bodies, $20–50k for 6–12-body walk-ins | FACT [E37][E38][E10]; ESTIMATE |
| Surge storage | Mopec Guardian: 8–35 bodies; ISO containers or trailers with generators; racks rated 1,500 lb | FACT [E39] |
| State refrigeration rules | FL §497.386: no hold beyond 24 h unless refrigerated ≤40 °F or embalmed. MN §149A.91: embalm, refrigerate or dry-ice if disposition is not within 72 h; refrigeration capped at 14 days, dry ice at 4. WA WAC 246-500: refrigerate (≤48 °F) or embalm on receipt; ≤24 h out of refrigeration | FACT [E36][E35][E27] |
| Hearse builders | Federal/Eagle (West Chester OH): all MY2026 on Cadillac XT5. Superior: "S&S/Superior Coach Company" (XT5 Statesman, 239.6" long). S&S: XT6-based units 2021–25. Platinum: XT5. MK Coach (Lincoln); K2 (Chevrolet). Accubuilt and sscoach sites dead. No EV hearses listed | FACT [E41–E50]; INFERENCE on consolidation |
| Hearse economics | Used 2019–21 units $69.5–98.5k at 14–35k miles. New ESTIMATE $110–160k. About 3–7k miles per year. First owner 8–12 years | FACT [E47]; INFERENCE / ESTIMATE |
| First-call vehicles | Honda Odyssey, Toyota Sienna, Chrysler Pacifica, Mercedes Sprinter, Suburban conversions. ESTIMATE $55–85k, 15–30k miles per year, 5–8 year life. Ferno 24-MAXX cot: 1,000 lb capacity | FACT [E45][E48][E52]; ESTIMATE |
| Cost per mile proxy | IRS rate 70¢ (2025); 72.5¢ (Jan–Jun 2026) then 76¢ (Jul–Dec 2026) | FACT [E51] |
| Prep room | OSHA formaldehyde 1910.1048: PEL 0.75 ppm TWA, STEL 2 ppm, action level 0.5 ppm; monitoring every 6 months if ≥ action level; drench shower and eyewash rules. Fit-out ESTIMATE $40–120k | FACT [E40]; ESTIMATE |
| Cemetery | Frigid Fluid lowering devices $4,370–13,138. Backhoe or mini-excavator ESTIMATE $50–150k. Opening plus closing ESTIMATE 4–8 labor-hours | FACT [E54]; ESTIMATE |

### 3.4 Recommended default simulation parameters (physical)

| Parameter | Default | Range | Basis |
|---|---|---|---|
| Retort cycle, standard / bariatric | 2.0 h / 3.0 h | 1.0–2.5 / 2.5–4.0 h | FACT specs; ESTIMATE for bariatric |
| Retort cases per day, 1 shift / 2 shifts (modern) | 4 / 8 | 3–6 / 6–12 | FACT specs |
| Gas per case, warm / cold start | 12 / 25 therms | 3–20 / 15–50 | FACT [E13][E14] |
| Preheat | 45 min, 8 therms | 30–90 min | INFERENCE |
| Hearth replacement | every 1,750 cases; $25k; 3 days down | 1,000–5,000 cases | FACT [E11]; ESTIMATE on cost |
| Full reline | every 3,000 cases; $65k; 10 days | 2,500–5,000 | FACT [E12]; ESTIMATE |
| Retort life / routine maintenance | 20 years / $10k per year | 15–25 / $5–15k | FACT [E12] |
| Retort plus building capex | $175k + $150k | $135–250k + $100–300k | MANAGEMENT CLAIM [E15]; ESTIMATE |
| Trade cremation fee | $350 | $300–500 | MANAGEMENT CLAIM [E15] |
| AH cycle / capex | 4 h (high temp) or 18 h (low temp) / $225k | — | VENDOR CLAIM; FACT (secondary) |
| NOR vessel occupancy | 45 days + 30-day cure | 30–60 + 30 | FACT providers |
| Cooler: home / hub / surge | 3 / 12 / 20 bodies | 2–9 / 6–30 / 8–35 | FACT / ESTIMATE |
| Cooler setpoint | 36 °F | 34–40 °F (FL max 40; WA max 48) | FACT statutes |
| Hearse: price / miles per year / life | $130k / 5k / 10 years | $110–160k / 3–7k / 8–20 | ESTIMATE / INFERENCE |
| First-call van: price / miles per year / life | $70k / 20k / 6 years | $55–85k / 15–30k / 5–8 | ESTIMATE |
| Fleet cost per mile | $0.76 | $0.60–1.20 | IRS proxy |

---

## 4. Systems of record (read-only twin sources)

From a sub-agent. Ownership and integration facts were read on vendor pages; detailed URLs are in §8.4.

### 4.1 Vendor map

| Category | Vendor (owner, late 2026) | Integration and export | Label |
|---|---|---|---|
| Case management | **Passare.** Owner: Directors Investment Group, which also owns Funeral Directors Life | **Public, key-gated web API** (Feb 2020); the funeral home chooses which cases are shared; 40+ partners; no public endpoint reference. **QBO sync** posts journal entries on events and creates customers named after the decedent. CSV export of pending transactions. Two-way partners: DeathCall, Miraven (Jul 2026), webCemeteries (Jan 2026). First state EDRS integration (PA) | FACT |
| Case management | **Tribute Technology** (Carlyle-majority / Vista, reported). Brands: FrontRunner, FuneralTech, CFS, SRS, Frazer, Tribute Management Software (formerly CRäKN). Claims 9,000+ clients | FuneralTech syncs to QuickBooks Desktop (Web Connector .qwc) and QBO (OAuth). No public API docs | FACT; VENDOR CLAIM |
| Case management | **Gather** (owner OPEN): KeepTrack body tracking, e-sign, preneed | QBO integration; third parties say no API | FACT (third-party) |
| Case management | **Osiris** (private, Edmond OK) | Two-way QuickBooks Desktop and QBO; e-sign; crematory pickup and drop-off workflow | FACT |
| Case management | **Halcyon** (Batesville since Sep 2024): includes crematory body tracking | Accounting, cards and e-sign interfaces; no API docs | FACT |
| Case management | **MIS / HMIS** (Batesville sold it to **PlotBox**, Oct 15, 2025) | "Integrations for accounting, payments, partner tools" | FACT. INFERENCE: lineage with SCI's "HMIS+" (OPEN) |
| Case management | **Continental (TDAW)** with TDAtrak QR chain of custody and PA EDRS filing; **Parting Pro** (QBO via SaasAnt; Excel export); **Mortware**; **FDMS** (OPEN) | Mostly file or export | FACT / OPEN |
| Websites and obituaries | **Tribute** (9k+) and **Tukios** (10k+; bought Batesville's web, floral and AI-obituary business on Jul 17, 2025); **funeralOne** | Scrape public obituaries; partner stores | FACT; VENDOR CLAIM |
| Cemetery | **PlotBox** (Serent Capital investment Apr 2025; 2,000+ facilities). **CIMS** (likely Ramaker; 1,000+ cemeteries; QuickBooks and Salesforce links). **webCemeteries** (pulls cases from the Passare API). **CemSites**. **Chronicle** (AU/US; aerial maps). **Cemify** | Mostly vendor export. GIS likely shapefile / File GDB / GeoJSON / KML (ESTIMATE). Plot IDs are hierarchical (Section-Block-Lot-Space; Building-Tier-Crypt; Column-Row-Niche) | FACT / ESTIMATE |
| Preneed and trust | Homesteaders (EnGauge on Salesforce; myHomesteaders portal). Global Atlantic / Forethought (eApp, agent portal). Funeral Directors Life (Arrangement Guide built with Passare). Precoa ("Pro" stack, Sales Studio, Everplans). SCI: ~95% of trusts with five unnamed institutions | Portal downloads and statement files (CSV/PDF). Trustee statement formats OPEN | FACT / OPEN |
| Calls and first call | **FuneralCall** (Omni Enterprises, Carrollton GA; human 24/7). **DeathCall** and **Miraven** (two-way with the Passare API; automatic case creation; transcripts in case) | Via the case-system API where present | FACT |
| Direct cremation and marketplaces | Tulip (FPG, Jul 2019); Solace (FPG, Nov 2022); SCI Direct (Neptune/Trident; SCI bought 70% of Neptune in 2011); Smart Cremation (NorthStar); Meadow; Parting.com; Funeralocity; Eirene (CA) | Own stacks; price-comparison data sources undisclosed | FACT / OPEN |
| GL, payments, vital records | QuickBooks (de facto for independents; QBO REST API); NetSuite (PlotBox); Salesforce. Payments: Tribute Pay, Osiris ePay, PlotBox Pay, Passare (incl. CLAIMCHECK insurance assignment). EDRS is state-run and mostly has no funeral-software API; NAPHSIS STEVE uses IJE / FHIR between states and NCHS | API or settlement reports | FACT |

### 4.2 Minimal read-only adapter list (canonical entities)

| # | Adapter | First targets | Entities |
|---|---|---|---|
| A1 | Case management | Passare API; Tribute family; Gather; Osiris; Halcyon; MIS | case, decedent, informant/NOK, service event, contract (goods and services lines), payment, assigned staff |
| A2 | General ledger | QBO API; QB Desktop; NetSuite; Sage Intacct | journal, AR by case (name-keyed), deposit, vendor, trust receivable |
| A3 | Cemetery and GIS | PlotBox, CIMS, webCemeteries, CemSites, Chronicle | plot / interment right (hierarchical ID), interment, deed owner, inventory item, work order, geometry |
| A4 | Preneed carriers and trusts | Homesteaders, Global Atlantic, FD Life, NGL, bank trustees | preneed contract or policy, face value and growth, assignment, trust account (principal, income, withdrawals) |
| A5 | Calls | Miraven, DeathCall, FuneralCall | call, first-call notice, transcript, dispatch timestamp |
| A6 | Web and obituaries | Tribute, Tukios, funeralOne | obituary, guestbook, order, lead |
| A7 | Payments | Tribute Pay, ePay, PlotBox Pay, Passare | payment, settlement, chargeback, assignment |
| A8 | Custody and crematory | KeepTrack, TDAtrak, Halcyon | custody event, ID tag, cremation record, retort run |
| A9 | HR and payroll | OPEN | staff, license, schedule, labor cost |
| A10 | Fleet | OPEN (telematics) | vehicle, trip/removal, mileage, fuel |
| A11 | EDRS status | State portals; PA via Passare / TDAW | death certificate status, permit |

**Design rule (INFERENCE):** no shared ID spans these systems. QBO keys on the decedent's name, and plot IDs are vendor-specific. The twin's canonical layer therefore needs its own case-ID crosswalk plus fuzzy matching on name and date of death, with per-adapter confidence.

---

## 5. Industry statistics, regulation, and failure modes

### 5.1 Calibration statistics

| Statistic | Value | Year / vintage | Label / source |
|---|---|---|---|
| US resident deaths | **3,072,666**; crude rate 903.4 per 100k; life expectancy 79.0 | 2024 | FACT [CDC-FAST]. The FTC uses the same count in its 2026 PRA notice [FR-PRA26b] |
| US resident deaths, provisional | **3,094,593**; age-adjusted 689.2 per 100k (−4.6% vs 722.1), a record low. ASPE later recomputed 689.8 on Aug-2026 data | 2025 | FACT (snippet) [CDC-PROV25] |
| US cremation rate, NFDA | **63.4%** cremation and 31.6% burial projected for 2025; **82.3%** cremation (13.0% burial) by 2045; every state >50% by 2035 | 2025 C&B Report (released ~Oct 6, 2025) | FACT [NFDA-STATS]; FACT (snippet) [NFDA-CB25] |
| US / Canada cremation rate, CANA | US **62.8%**, Canada **77.4%** (2025); projected US 69.1%, Canada 81.1% (2030). 2021: 57.2% / 74.0%. Growth is "decelerating" | 2026 Annual Statistics Report summary | FACT [CANA-STATS]; FACT (snippet) |
| Crematory count (US) | — | — | OPEN (CANA member-only) |
| Funeral homes | **15,401**; ~75% family or privately owned; 105,300 funeral-home employees; revenue $16.3B for funeral homes plus $4.274B for crematories and cemeteries | No year given | ASSOCIATION CLAIM [NFDA-STATS] |
| Deaths per funeral home | ≈201 per year on a national average | 2025 | INFERENCE (3.09M ÷ 15,401) |
| NFDA General Price List study (latest found) | Median funeral with viewing and burial **$8,300** (2021: $7,848; +5.8%). With vault $9,995. Viewing and cremation **$6,280** | 2023 study | FACT (snippet, secondary reports) [NFDA-GPL23] |
| Consumer preferences | 61.4% interested in green options (55.7% in 2021); 58.3% have attended a funeral at a non-traditional location | 2025 | ASSOCIATION CLAIM [NFDA-STATS] |
| BLS employment | Funeral service workers 61,500 (home managers 34,800; morticians, undertakers and arrangers 26,700). +4% to 63,700 by 2035; ~5,600 openings per year | 2025 base | FACT [BLS-OOH] |
| BLS median pay | Home managers **$78,790**; morticians, undertakers and arrangers **$55,010**; group $61,410 ($29.52/h) | May 2025 | FACT [BLS-OOH] |
| Licensing | Most states and DC require licensure, an associate degree, 1–3 years of supervised training and an exam. BLS still says Colorado "offers a voluntary certification," which is stale given SB24-173 (licensure from 2027) | Page modified Aug 27, 2026 | FACT [BLS-OOH][CO-SB173] |
| Industry revenue denominator, US + Canada | ~$24B | 2025 | MANAGEMENT CLAIM [SCI-IRQ326] |
| FTC Funeral Rule paperwork burden | 148,161 hours per year; $4.90M labor plus $0.78M non-labor. About 13% of providers prepare written documentation because of the Rule | 2026 PRA | FACT [FR-PRA26a][FR-PRA26b] |

### 5.2 FTC Funeral Rule (16 CFR Part 453): status as of Nov 2026

| Date | Event | Label / source |
|---|---|---|
| 1984 | Rule in force: GPL, telephone prices, itemization, casket and outer-container lists, no tie-ins, embalming disclosures | FACT (snippet) [FTC-RULE] |
| 2020-02-14 | Periodic review opened; request for comment (deadline extended to Jun 15, 2020) | FACT [FR-API1] |
| 2022-11-02 | **ANPR:** considering amendments, including online and electronic price disclosure | FACT [FR-ANPR22] |
| 2023-05-23 | Notice of public workshop on GPL requirements, including online and electronic price lists | FACT [FR-WS23] |
| 2023 → Jan 2024 | First **undercover phone sweep**: more than 250 providers called; 39 violated; warning letters sent. Civil penalties up to ~$50k per violation | FACT (snippet) [FTC-SWEEP24] |
| 2023-11-30; 2024-08-16; 2025-09-22 | Review schedule and semiannual agendas list the Rule as under review. **No NPRM** | FACT [FR-API1][FR-AGENDA25] |
| 2026-01-26; 2026-05-14 | PRA extension notices (OMB 3084-0025), 60-day then 30-day. "Current clearance expires on May 31, 2026." No relevant comments received. OMB disposition not checked | FACT [FR-PRA26a][FR-PRA26b] |
| Through 2026-11-28 | No NPRM or final amendment found in a Federal Register API search; no online-GPL mandate. A 2026 consumer guide quotes the FTC as having no update "just yet" | FACT [FR-API2]; FACT (snippet) |
| Funeral Rule Offenders Program (FROP) | NFDA-run alternative to penalty: voluntary payment to the Treasury, ≥3 years of participation, final quiz. Enrollment at FTC staff discretion | FACT (snippet) |

### 5.3 State law trends relevant to the gym

| Topic | Finding | Label / source |
|---|---|---|
| Online price posting | **California** (Bus. & Prof. Code §7685) is described as the only state requiring homes with websites to post GPL pricing, or to list services and say prices are available on request. One consumer study found ~70% compliance in Sacramento | FACT (snippet) [CA-7685] |
| Colorado after Return to Nature | **SB24-173** (signed May 2024): licenses required for funeral director, mortuary science practitioner, embalmer, cremationist and natural reductionist from **Jan 1, 2027**; 3-year provisional licenses based on experience; crematory-operator provisions from Jan 1, 2026. **HB24-1335**: DORA must perform **routine inspections** of funeral establishments and crematories (private contractors allowed; +2.8 FTE). Both effective ~May 24, 2024 | FACT (snippet) [CO-SB173][CO-HB1335] |
| Refrigeration and embalming triggers | FL 24 h at ≤40 °F; MN 72 h, with refrigeration capped at 14 days and dry ice at 4; WA on receipt (≤48 °F) | FACT [E36][E35][E27] |
| AH / NOR legalization | 26 AH states (no new 2025–26 enactments found). 14 NOR states (GA and NJ added in 2025). CA NOR operative 2027 | FACT / VENDOR CLAIM (§3.2) |
| Preneed trust and insurance funding by state | The prior dossier gives NY, CA (100%), FL (70% services / 100% cash advance / max(30% retail, 110% wholesale) for merchandise) and TX. **Not re-verified in R7** | OPEN (see dossier) |
| Canada (Ontario) | Bereavement Authority of Ontario administers the FBCSA 2002; licenses all classes, including transfer services and sales representatives; Compensation Fund | FACT [A3] |

### 5.4 Industry structure signals for the scenario generator

- **Consolidator share:** SCI ~18%, other consolidators ~10%, independents ~72% (MANAGEMENT CLAIM [SCI-IRQ326]).
- **Consolidator footprints (FACT):**
  - SCI: 1,997 locations.
  - Park Lawn: about 304 (221 funeral homes, 83 cemeteries).
  - Foundation Partners: more than 225.
  - Carriage: 183.
  - NorthStar: about 85.
  - StoneMor/Axar: 376 at the 2022 close.
- **Acquisition pace (INFERENCE from 2026 activity):** Park Lawn about 33 locations; SCI about $73M; Carriage about $6M.
- **Supplier concentration:** caskets are Batesville plus Matthews/Aurora; vaults are a Wilbert licensee network; cremators come mainly from Matthews (MES), B&L and Facultatieve; hearses are Federal/Eagle, S&S/Superior and Platinum, all on Cadillac XT5/XT6.
- **Merchandise volume:** casket and memorial units fall with the casketed share of deaths (FACT [M4]).

### 5.5 Failure-mode catalogue: 26 dated incidents

Failure types:
- **CUST**: custody / identification
- **STOR**: storage / refrigeration
- **UNAUTH**: unauthorized or non-performed disposition
- **FAKE**: substituted remains
- **REC**: records / plot double-sale / space reuse
- **TRUST**: preneed or trust misappropriation
- **CONS**: consumer-protection / price disclosure
- **CYBER**
- **DEP**: upstream dependency outage
- **ENV**: environmental / process
- **REG**: regulatory regime shift

| # | Date | Place / entity type | Type | What happened (scale) | Consequences | Gym mechanic seeded | Label / source |
|---|---|---|---|---|---|---|---|
| 1 | Oct 2023 (operating 2019–23) | Return to Nature, Penrose CO; independent "green" funeral home | STOR, FAKE, TRUST-like fraud | At least 190 bodies stored unrefrigerated; families given fake "ashes" (concrete); ~$900k in SBA COVID fraud | Federal: Carie Hallford 216 months (Mar 16, 2026; restitution $1,070,413.74); Jon Hallford 240 months federal (Jun 2025, per snippet). State: Jon 40 years (Feb 7, 2026), Carie 30 years (Apr 24, 2026). Civil default judgment ~$950M (Aug 2024). Colorado licensure and inspection laws (2024) | Unrefrigerated backlog accumulates when storage capacity < intake and disposition is not tracked; alarm on "case aged > N days without disposition" | FACT (snippet) [DOJ-RTN][CPR-950M]; FACT [WIKI-RTN] |
| 2 | Feb 15, 2002 | Tri-State Crematory, Noble GA; trade crematory | UNAUTH, FAKE, STOR | 339 uncremated bodies recovered (113 unidentified) out of >2,000 sent since 1996. Unlicensed-loophole crematory serving funeral homes | 787 counts; 12 years in prison plus 75 years' probation. Referring **funeral homes paid $36M**; Marsh insurer $18M (2007) | Liability flows upstream to the referring home. Trade-crematory audit, return-of-remains verification | FACT [WIKI-TRISTATE] |
| 3 | Dec 2001 → 2003 | Menorah Gardens (SCI), Palm Beach and Broward FL; cemeteries | REC | Burials in wrong places, vaults broken open to fit others, bones discarded | ~$100M class settlement (2003) plus $14M with Florida | Plot-occupancy integrity; "phantom inventory" | FACT (snippet) [MENORAH-2003] |
| 4 | 2009 → Feb 2014 | Eden Memorial Park (SCI), Mission Hills CA; cemetery | REC | Remains allegedly broken or discarded to make room; ~25,000-member class | ~$80.5M ($35M fund plus ~$45M of changes); a new suit in 2015 | Space reuse; rebuilding a site's reputation; long legal tail | FACT (snippet) [EDEN-2014] |
| 5 | Jul 11, 2009 | Burr Oak Cemetery, Alsip IL; independent historic cemetery | REC, fraud | >200 graves dug up, remains dumped, plots resold; estimated burials (140–148k) exceed ~130k capacity | 4 charged, 2 convicted (6 and 3 years). Cemetery closed; trust plan May 24, 2011 using a $7M insurance settlement | Record reconstruction; capacity-versus-occupancy reconciliation | FACT [WIKI-BURROAK] |
| 6 | Jun 2010 | Arlington National Cemetery; federal cemetery | REC | IG found wrong headstones, shallow graves, stacked burials; "dysfunctional management" | Superintendent reprimanded (Jun 9, 2010); staff grew 102 → 159 (Mar 2011) | Municipal/federal archetype; records digitization | FACT [WIKI-ANC] |
| 7 | 2008 collapse → Nov 2013 sentences | National Prearranged Services / Lincoln Memorial Life, MO; preneed seller and insurer | TRUST | Preneed trust and policy funds diverted; ~$450M (AP) to ~$600M losses; ~97–98k customers in 16+ states | Six defendants sentenced to 36 years 1 month total. Restitution $435M. Trust investment adviser got 10 years | Trust/subledger reconciliation; insurer default; guaranty-association tail | FACT (snippet) [DOJ-NPS] |
| 8 | Dec 2019 → May 2024 | SCI (Neptune and Trident), California; direct-cremation preneed | CONS, TRUST | Alleged 30-day refund limit, non-refundable merchandise, under-trusting of preneed cremation money | $23M penalty plus restitution; written rights notices. SCI denied wrongdoing | Preneed compliance by state; refund engine | FACT (snippet) [CA-AG-2024] |
| 9 | 2023 → Jan 2024 | 250+ US funeral providers; FTC sweep | CONS | 39 failed telephone price disclosure | Warning letters; penalties up to ~$50k per violation; FROP | Mystery-shopper compliance probe event | FACT (snippet) [FTC-SWEEP24] |
| 10 | Jan 17, 2025 | Heaven Bound Crematory, Charles County MD | STOR, UNAUTH | ≥18 uncremated bodies; refrigeration above 40 °F | Ceased operations; licenses suspended | Cooler-temperature telemetry; crematory backlog | FACT (snippet) [MD-HB25] |
| 11 | 2025 | Cremation business, Maine | STOR | Unrefrigerated remains; board found "immediate jeopardy" | Operating and funeral licenses pulled | Same | FACT (snippet) [ME-2025] |
| 12 | Aug 2026 | South Chicago Chapel, Chicago IL | STOR; repeat offender | 56 remains improperly stored. The operators' earlier Chicago Heights crematory license had been revoked the year before | Director license suspended | Regulator's repeat-actor detection; vendor-risk scoring | FACT (snippet) [CHI-2026] |
| 13 | Oct 2026 (allegation) | Detroit-area funeral home plus Southern Michigan Cremation Services | CUST | Mother cremated before viewing; another woman's body displayed | Lawsuits filed | Identity verification at handoff to the trade crematory | FACT (snippet) [DET-2026] |
| 14 | Early 2026 (allegation) | Rhode Island hospital → funeral home | CUST | Hospital released wrong remains; home buried the wrong person without verification | Suit in RI Superior Court | First-call ID check at release | FACT (snippet) [RI-2026] |
| 15 | Oct 2025 (allegation) | Forest Lawn, Los Angeles | CUST | Wrong body presented at a memorial | Negligence suit | Viewing-preparation ID check | FACT (snippet) [FL-LA-2025] |
| 16 | Apr 9, 2026 | California mortuary (appellate) | CUST, transport | Wrong body sent to family while the loved one was cremated in Texas | Jury verdict for the mortuary partly reversed; remanded | Interstate transfer custody chain | FACT (snippet) [LAW360-26] |
| 17 | Mar 2019 | Alabama funeral home | CUST | Lost cremated remains | **$12M** verdict | Remains-return tracking | FACT (snippet) [IJ-AL19] |
| 18 | Jul 2024 | Florida DOH systems | DEP, CYBER | Outage (state: "temporary outage") delayed death certificates and permits | Statewide funeral-home delays | EDRS outage scenario; permit queue | FACT (snippet) [FLDOH-24] |
| 19 | Jul 2024 | Dimbleby Funeral Homes, NY | CYBER | DragonForce ransomware claim, ~164 GB leak (threat-intel, unconfirmed) | — | Ransomware of the case system | FACT (snippet) [CYB-DIMB] |
| 20 | Aug 1, 2025 | Chamberlain Huckeriede Funeral Home, OH | CYBER | SafePay ransomware claim (unconfirmed) | — | Same | FACT (snippet) [CYB-CH25] |
| 21 | 2021 | Curlew Hills Memory Gardens | CYBER | Hacking incident; 2,267 persons notified (Maine AG filing) | Breach notification | PII-breach notification workflow | FACT (snippet) [CYB-CURLEW] |
| 22 | Nov 2025 → Jan 2026 | Washington State Board of Health | REG, ENV | Petition for a moratorium on sewer discharge of AH effluent (prions) | On the agenda; no action found | Technology-regime risk for AH capex | FACT [E26] |
| 23 | Q3 2026 | Carriage trust portfolio | TRUST (tax / allocation) | Selling MLP holdings in trusts triggered "additional trust taxes" | Contributed to the guidance cut | Trust-portfolio decisions with tax side effects | FACT [C1] |
| 24 | 2026 | SCI | Ops / cost | Selling-comp redesign (variable → guaranteed hourly) raised the comp rate 40–100 bp; healthcare and fuel inflation; EPS guidance cut | ~$0.05 EPS (comp) and $0.18–0.20 (volume) headwinds | Incentive-design lever with lagged effects | FACT [SCI-Q326]; MANAGEMENT CLAIM [SCI-CALLQ326] |
| 25 | (recall) 2018–2023 | Sunset Mesa, Montrose CO | UNAUTH, body brokering | Owner sold body parts without consent. 2023 federal sentences of 20 and 15 years (recall) | Colorado reforms | Consent and authorization integrity | OPEN (not re-verified this session) |
| 26 | (recall) 2018 | Cantrell Funeral Home, Detroit | STOR | Fetal remains found concealed in a ceiling (recall) | License suspended (recall) | Same | OPEN |

**Derived failure-mode rates for the simulator (ESTIMATE, to be calibrated):**
- Severe custody or storage scandals that reach the press number roughly 3–6 per year nationally (2024–26). The denominator is ESTIMATE ~15–20k providers (15,401 funeral homes per NFDA, plus standalone crematories and cemeteries). That implies a background rate of ~2–4 × 10⁻⁴ per provider-year for catastrophic events.
- Mix-up allegations that lead to suits are far more common: ESTIMATE about 10× that rate.
- Treat these as seeds, not calibrated probabilities. Calibration should use state board disciplinary databases (OPEN).

---

## 6. Synthesis

### 6a. The SCI operating model as management describes it: levers, KPIs, cadence

Management frames strategy as **Grow Revenue / Leverage Scale / Deploy Capital** [SCI-IRQ326]. The table maps each lever to what management says, the KPI it publishes, and the control variable the gym should expose.

| # | Lever (management language) | Mechanism | KPI(s) SCI publishes | Gym control variable (INFERENCE) |
|---|---|---|---|---|
| 1 | "Secure future business and incremental market share"; preneed "driving market share" | Preneed contracts mature into core volume about 10 years later. Matured preneed is ~37% of core services (Q3-26: 26,184 / 69,571) | Comparable atneed vs matured-preneed services; backlog | Preneed sales intensity → future share (lag distribution centered ~10 years) |
| 2 | Pricing: "inflationary price increases in waves" plus annual market reviews; merchandising and packaging after acquisitions | Raise core average revenue per service despite cremation mix | Core average revenue per service, atneed vs matured preneed ($6,523 vs $7,352, Q3-26) | Price-list schedule by market; elasticity by disposition subtype |
| 3 | "Remain relevant to consumers"; cremation memorialization rolled out "in waves" | Monetize cremation via cemetery niches, memorials and SCI Direct | Core and total cremation rate; SCI Direct average revenue per service (~$2.0k) | Product catalog by disposition; attach rates |
| 4 | Preneed sales program, "four pillars": counselor headcount, lead effectiveness (CRM; AI engines, local services ads, paid search), seminars, large sales | Production per counselor ≈ $690k per year (INFERENCE) | Preneed production ($, contracts, average contract) by channel; cemetery property vs merchandise and services | Hire/fire counselors; marketing spend by channel; seminar schedule |
| 5 | Funding choice ("preferential economics in preneed trust and insurance"); Global Atlantic partnership | Insurance gives GA commission now with no deferral. Trust defers revenue to death and earns trust income | GA revenue; insurance vs trust production mix; trust fund income | Funding mix per state (legal constraints); carrier contract terms |
| 6 | Cemetery inventory: "leading cemeteries with tiered property"; ~$165–170M of development per year; sell "ready-to-deliver property" | Property recognized only when constructed **and** ≥10% paid → recognition timing | Cemetery production, recognition rate (88.8–99.4%), deferral to backlog | Development projects (capex, time to deliverable); tier pricing; inventory by tier |
| 7 | Selling-comp design (variable → fixed → guaranteed hourly) | Retention vs cost; expense timing differs by funding type | Selling-comp rate (bp of production) | Comp-plan parameters with retention response |
| 8 | Fixed-cost discipline: "manage the rate of increase" | Labor, healthcare, fuel, media | Fixed-cost growth % (Q2 2.7%, Q3 4.1%); comparable gross margin | Staffing levels, benefits cost shocks, fleet size |
| 9 | Local scale: "share services; funeral directors and sales counselors; transportation and professional vehicles; centralized care centers; collective marketing" | Density economics in a market cluster | Not published by market | Market-cluster topology; shared fleet, care center and crematory routing |
| 10 | National scale: brand (Dignity Memorial), supply chain, Dignity University | Procurement, training | Not quantified | Procurement contracts; training hours → error rates |
| 11 | Trust management: independent trustees; ~60% equity / 26 / 10 / 4 allocation | Trust income flows into matured revenue and perpetual-care income | Trust returns (12–16% in strong years; −0.7% in Q3-26) | Stochastic market path; allocation policy |
| 12 | Capital deployment: acquisitions $75–125M, growth capex $70–80M (low-to-mid-teen IRR), buybacks, dividends 30–40% payout, leverage 3.5–4.0x | Per-share compounding: EPS target 8–12% = organic 5–7% + deployment 3–5% | Adjusted operating cash flow, FCF, leverage, adjusted EPS | Capital allocator agent with an IRR hurdle and leverage band |
| 13 | Service excellence: Voice-of-Customer surveys and Google reviews, tied to executive and field incentive pay | Reputation → share | Not published numerically | Survey and reputation signal per location; incentive weights |
| 14 | Governance of AI: Employee AI Use Policy; AI Governance & Advisory Committee | Controlled adoption | — | Policy constraints on agent actions (human approval gates) |

**Cadence (FACT [SCI-8K-list][SCI-EVENTS]):**
- **Quarterly releases:** mid-Feb (Q4 plus annual guidance; 10-K about one day later), late Apr, late Jul, late Oct. Guidance (EPS range, adjusted OCF, cash taxes, maintenance capex) is re-issued each quarter.
- **IR decks:** posted about 2–3 weeks after each call.
- **Conferences:** May (Oppenheimer, BofA), Sep (BofA), Nov (UBS, Stephens).
- **Dividends:** declared quarterly.
- **Sustainability report:** annual.
- **Investor day:** irregular; the last one was 2022.
- **Internal hierarchy:** survey results are reviewed at "location, market, and executive levels" [SCI-SUST25]. The twin should use the same hierarchy: location → market → region/segment → corporate.

### 6b. Company archetypes for the gym

Values are FACT where sourced. Per-unit values are INFERENCE (arithmetic on facts). Values with no source are ESTIMATE, and where noted they come from the prior dossier.

| Archetype | Real exemplars | Representative scale | Cases per location per year; revenue per case | Disposition mix | Preneed / trust profile | Margins and capital intensity | Staffing and assets | Dominant failure modes | Sources |
|---|---|---|---|---|---|---|---|---|---|
| **A. SCI-scale integrated** | SCI | ~1,491 funeral homes + 506 cemeteries (317 combos); revenue $4.3B; funeral 56% / cemetery 44% | ~241 services per funeral location (core ~199). Core average revenue per service ~$6.8k; SCI Direct ~$2.0k; consolidated ~$5.8–6.0k | Core cremation 58%; total 65% | Backlog $17B ≈ 3.9× revenue; trust:insurance ≈ 49:51. Preneed production $2.6B per year; matured preneed ~37% of core cases. Trusts $8.5B | Comparable gross margin: funeral 18–21%, cemetery 33–34%. Capex ≈ 9% of revenue (maintenance 7.6%; growth plus acquisitions ~3.7%). Leverage 3.7x | ~12.7 employees per location (25.2k / 1,985); ~3,800 counselors; care centers, shared fleet, owned crematories (count OPEN) | Cemetery records/space reuse (Menorah, Eden); state preneed compliance (CA AG); labor cost shocks; cyber | §1 |
| **B. Regional consolidator** | Carriage; Park Lawn; Foundation Partners; NorthStar | 85–300 locations. Carriage: 155 funeral homes + 28 cemeteries, $417M, ~$1.74M funeral revenue per home | ~270–280 contracts per home; ~$5.7–6.0k | Cremation ~61% | ~16% of funerals preneed-funded; new sales shifting to insurance (NGL/Precoa; Homesteaders at Park Lawn). Trusts ~$320M at Carriage | Adjusted EBITDA ~31%; field operating margin funeral ~42%, cemetery ~51%; capex ~5% of revenue | ~12.7 employees per location (2,321 / 183); decentralized model with a support center; FPG uses "care centers" | Cemetery sales execution (Carriage Q3 −7.8%); acquisition integration; trust tax/allocation errors | §2.1, §2.3 |
| **B′. Cemetery-heavy consolidator** | StoneMor/Axar (Everstory) | 302 cemeteries + 74 funeral homes (2022) | — | — | Preneed cemetery dominant; large perpetual-care and merchandise trusts | — | Sales-force heavy | Trust deficiencies; inventory and records | §2.3 (OPEN on current data) |
| **C. Independent family home** | ~75% of 15,401 US homes | 1–3 locations | ~200 deaths per home nationally (INFERENCE). Dossier model: 200 cases × $7,000 (ESTIMATE). GPL medians: $8,300 burial with viewing, $6,280 cremation with viewing (2023) | Near the national rate (~63% cremation) | Preneed through a carrier (Homesteaders, NGL, FD Life); little trust scale | Dossier ESTIMATE ~17% EBITDA; incremental case contribution ~$5k | ~6.8 employees per home (105,300 / 15,401; INFERENCE). Outsources cremation (~$350 per case) and after-hours answering; QuickBooks plus one case system | Owner dependence; FTC price disclosure; storage capacity; succession | §5.1, §4, dossier |
| **D. Direct-cremation disruptor** | SCI Direct (Neptune/Trident/National Cremation); Tulip/Solace (FPG); Smart Cremation (NorthStar); Meadow; UK Simplicity | SCI Direct ≈58k services per year (annualized from 43,361 in 9M-26) | Average revenue per service ~$1.9–2.0k; preneed contract ~$3.1k (~75k per year) | ~100% cremation | Now insurance-funded (SCI Direct since 2025); travel-protection product recognized at sale | Asset-light; marketing / CAC-sensitive (dossier ESTIMATE CAC $150–300) | Central call and arrangement center; outsourced or owned crematories | Consumer-protection (CA AG v. SCI); price-comparison pressure | §1.5, §2.3, §5.5 #8 |
| **E. Standalone trade crematory** | Independent trade crematories (e.g. the Tri-State and Heaven Bound failures) | 1–4 retorts | 4–8 cases per retort per day → ~2,000–4,000 cases per year per 2 retorts; trade fee ~$350 ($300–500) | 100% cremation (some AH) | None | Variable cost per case ≈ gas $12–25 + hearth ~$14 + reline ~$22 (INFERENCE); dossier break-even ~1,800 cases per year | Operator labor; cooler; pickup fleet; air permit | Backlog with storage failure; substituted remains; upstream liability to referring homes | §3, §5.5 #2, #10–12 |
| **F. Municipal / nonprofit / religious cemetery** | Cemetery districts, church cemeteries; Arlington (federal) | 1 site, often old | Openings plus some sales; published fee schedules | Rising cremation (niches) | Endowment / perpetual-care funds; statutory exemptions in some states (TX per dossier; OPEN) | Low-margin public mission | Small crew; backhoe and lowering devices; GIS software (CIMS, PlotBox, Chronicle) | Records failures (Arlington 2010); budget constraints | §3.3, §4, §5.5 #6 |
| **G. Perpetual-care-only mature cemetery** | Sold-out historic cemeteries | 1 site; little unsold inventory | Opening/closing, markers, inscriptions | — | Perpetual-care corpus ≈ $3.4–4.9M per cemetery at consolidators (Carriage $95.6M / 28; SCI $2.47B / 506), yielding ≈ $220k per year | Revenue falls with sellout; grounds cost fixed | Grounds crew; irrigation (SCI water 12.4M m³) | Underfunding, double-sale, space reuse (Burr Oak, Eden) | §1.4, §2.1, §5.5 |

### 6c. Prior-dossier claims checked against primary sources

| # | Dossier claim | Verdict | Evidence |
|---|---|---|---|
| 1 | SCI YE2025: 1,485 funeral homes / 500 cemeteries / 312 combos; 44 states, 8 provinces, DC, PR | **VERIFIED** | [SCI-10K25] |
| 2 | Backlog ~$17.01B = trust $8.28B + insurance $8.73B; ~$16.81B of assets and policies | **VERIFIED** | [SCI-10K25]. Funeral $11.97B / cemetery $5.04B |
| 3 | 2025 comparable average revenue per service $5,823 vs $5,658; services 347,696 vs 350,607 | **VERIFIED**, with a caveat | The FY2024 10-K reported 2024 as 347,894 and $5,671 on its own comparable base |
| 4 | 2025 funeral revenue $2.406B; comparable funeral gross profit $488.8M (20.9%) | **VERIFIED** | [SCI-10K25] |
| 5 | Q3-26 revenue ~$1.107B (+5%); funeral preneed +6%; cemetery preneed +5%; operating cash flow $296.8M vs $252.3M; 9M revenue $3.307B; 9M operating cash flow $869.3M | **VERIFIED** | [SCI-Q326] |
| 6 | "SCI's latest reported 2026 momentum remained healthy" | **MISLEADING BY OMISSION** | The same release cut FY EPS guidance to $3.94–4.04 (from $4.10–4.30). Comparable funeral gross margin was 17.6% (Q1 21.4%). YTD core volume −3.1%. Q1 core −6.6% [SCI-Q126][SCI-Q326] |
| 7 | 2025 trust returns 14.7% funeral / 15.6% cemetery | **VERIFIED** | Plus perpetual care 14.7%, combined 15.1% [SCI-Q425] |
| 8 | 2025 trust investments $8.20B (perpetual care ~$2.40B, preneed ~$5.80B) | **PLAUSIBLE, not directly verified** | The 10-Q shows 9/30/26 at $8.52B (preneed $6.06B / perpetual care $2.47B). The YE2025 "at market" line is $7.97B, so the definitions differ |
| 9 | SCI excludes the required perpetual-care contribution from property revenue | **NOT CHECKED** | OPEN (Note 2 not reached) |
| 10 | SCI 2025: perpetual-care principal generally cannot be withdrawn | **NOT CHECKED** | OPEN |
| 11 | Carriage YE2025 counts, mix, 2025 deals, capex split, Q3-26 metrics, >$14M pipeline | **VERIFIED** (all 11 sub-claims) | §2.1 [C1][C3] |
| 12 | Park Lawn take-private (Aug 2024, C$26.50, Homesteaders + Birch Hill); 2026 Mississippi, OK, TN, IL deals | **VERIFIED** | [P1][P4] |
| 13 | Foundation Partners recapitalization Aug 2025; "second-largest" | **VERIFIED as MANAGEMENT CLAIM** | Basis is "families served." The dossier missed the footprint shrinking to >225 and the CEO change in June 2026 [F1][F3] |
| 14 | NFDA Nov-2026 report: 64.3% cremation in 2026; ~3.9M deaths per year by 2045; "convenience/simplicity surpassed cost" | **UNVERIFIED** | The latest NFDA report found is 2025 (63.4% in 2025; 82.3% by 2045). No 2026 release was found via search or the NFDA site |
| 15 | NFDA: 15,401 homes; ~75% family-owned; $16.3B + $4.27B | **VERIFIED as association claim** | No year or source given on the NFDA page |
| 16 | CDC 2025 provisional 3,094,593 vs 3,072,666 in 2024; age-adjusted −4.6% | **VERIFIED** | [CDC-FAST][CDC-PROV25]. Age-cohort counts (75–84, 85+) not checked |
| 17 | BLS ~61,500 workers; $78,790 / $55,010 | **VERIFIED** (May 2025 data) | [BLS-OOH] |
| 18 | FTC: no national online-GPL mandate; modernization at pre-rule stage; information collection extended in 2026 | **VERIFIED** | ANPR 2022, workshop 2023, no NPRM. Two PRA extension notices in 2026; OMB approval itself not checked [FR-*] |
| 19 | GPL examples (Riverdale NY, Ferndale, Goleta, Forest Lawn prices) | **NOT CHECKED** in R7 | OPEN |
| 20 | State preneed funding rules (NY, CA 100%, FL 70/100/30–110%, TX) | **NOT CHECKED** in R7 | OPEN; route to the legal research report |
| 21 | Implied SCI preneed carrier facts (none stated) | **GAP** | The dossier never names Global Atlantic (Jul 2024, 10-year) or the 2025 SCI Direct trust → insurance shift, both material to preneed modeling |
| 22 | Dossier's illustrative business models (independent 17% EBITDA; trade crematory 2,500 × $475; etc.) | **ESTIMATES**, not facts | Trade fee evidence suggests ~$350 per case (one 2021 source), below the dossier's $475 |

---

## 7. Open questions and next primary-source pulls

1. **SCI internal operations.** Number of crematories, personal care centers, retorts and fleet vehicles. Market or cluster definitions. Not in any SCI filing read. Possible sources: state crematory license registries (e.g. TX, CA, FL board lookups), air-permit databases, and SCI Sustainability Report graphics (Scope 1 split).
2. **SCI's system program.** Which system the "system implementation and transition costs" refer to. Whether Beacon and HMIS+ were retired. Whether HMIS+ depends on PlotBox-owned MIS.
3. **Carriers.** SCI's pre-July-2024 preferred carrier. Global Atlantic contract economics (the GA commission schedule; the multi-pay vs single-pay rates the call mentioned).
4. **SCI 10-K Note 9 (legal) and Note 2 (perpetual-care treatment).** Fetch the XBRL R-pages or the full-text .txt instead of the HTML extraction.
5. **2022 Investor Day deck** (download stalled at about 21 MB). Retry with a resumable download; likely holds the care-center and market-cluster metrics.
6. **NFDA 2026 Cremation & Burial Report.** Check whether it exists, since the dossier claims a 64.3% figure. Also CANA crematory counts (member-only) and state-level cremation rates.
7. **Failure-mode base rates.** State board disciplinary actions (CO DORA, IL IDFPR, MD Board of Morticians, GA, FL DFS) to calibrate incident frequencies per provider-year.
8. **Re-verify Sunset Mesa and Cantrell details**, plus Illinois Cemetery Oversight Act and Missouri SB 1 (2009) dates, with primary statute or DOJ pages.
9. **Peers.** Everstory current footprint; Foundation Partners investors; Park Lawn revenue; Arbor current counts; Batesville plant footprint; casket market size.
10. **Equipment gaps.** List prices for new hearses, coolers and AH units; manufacturer water-per-cycle data for AH; U.S. Cremation Equipment, IEE and DFW specs; BLS injury rates (lifting) for funeral workers.

---

## 8. Source index (all accessed 2026-11-28)

### 8.1 SCI, statistics, regulation, failure modes

| Key | URL |
|---|---|
| SCI-10K25 | https://www.sec.gov/Archives/edgar/data/89089/000162828026007695/sci-20251231.htm |
| SCI-10K24 | https://www.sec.gov/Archives/edgar/data/89089/000008908925000011/sci-20241231.htm |
| SCI-10K23 | https://www.sec.gov/Archives/edgar/data/89089/000008908924000011/sci-20231231.htm |
| SCI-Q425 | https://www.prnewswire.com/news-releases/service-corporation-international-announces-fourth-quarter-2025-financial-results-and-provides-2026-guidance-302685623.html (8-K index: https://www.sec.gov/Archives/edgar/data/89089/000162828026007289/0001628280-26-007289-index.htm) |
| SCI-Q126 | https://www.sec.gov/Archives/edgar/data/89089/000008908926000031/exhibit991q126earningsrele.htm |
| SCI-Q226 | https://www.sec.gov/Archives/edgar/data/0000089089/000008908926000076/exhibit991q226earningsrele.htm |
| SCI-Q326 | https://www.sec.gov/Archives/edgar/data/0000089089/000008908926000094/exhibit991q326earningsrele.htm |
| SCI-10Q326 | https://www.sec.gov/Archives/edgar/data/0000089089/000008908926000098/sci-20260930.htm |
| SCI-8K-Nov26 | https://www.sec.gov/Archives/edgar/data/89089/000008908926000106/sci-20261103.htm |
| SCI-8K-list | https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK=0000089089&type=8-K&dateb=&owner=include&count=20 |
| SCI-IRQ326 | https://investors.sci-corp.com/image/Q3+26+IR+Presentation+FINAL.pdf (event page https://investors.sci-corp.com/events?item=109) |
| SCI-IR / SCI-EVENTS | https://investors.sci-corp.com/ ; https://investors.sci-corp.com/events |
| SCI-FACT25 | https://investors.sci-corp.com/image/A00924_5763_Investor-Fact-Sheet-2025_060325mg.pdf |
| SCI-PNACCT | https://investors.sci-corp.com/image/A01916_5748_Preneed_Accounting_Summary_Update_060225ms.pdf |
| SCI-SUST25 | https://investors.sci-corp.com/image/SCI_Sustainability_Report_2025.pdf |
| SCI-IDAY22 | https://www.sci-corp.com/dfsmedia/042808e1630c49a48950d5077d6556eb/44640-source/sci-investor-day-2022.pdf (not parsed) |
| SCI-CALLQ326 | https://www.webull.com/news/15833254214247424 (secondary host of the transcript) |
| GA-2024 | https://www.globalatlantic.com/news/global-atlantic-and-service-corporation-international-form-groundbreaking-partnership-preneed |
| CA-AG-2024 | https://www.oag.ca.gov/news/press-releases/attorney-general-bonta-announces-service-corporation-international-nation%E2%80%99s (snippet) |
| MENORAH-2003 | https://claimsjournal.com/news/southeast/2003/12/03/34654.htm (snippet) |
| EDEN-2014 | https://www.jta.org/2014/03/04/united-states/l-a-jewish-cemetery-settles-class-action-suit-for-80-5-million (snippet) |
| NFDA-STATS | https://nfda.org/news/statistics |
| NFDA-CB25 | https://www.nfda.org/nfda-releases-2025-cremation-burial-report-comprehensive-insights-to-guide-the-future-of-funeral-service/ ; https://nfda.org/Portals/0/10-06-2025--2025%20C%26B%20Report%20Trade%20Release.pdf (snippets) |
| NFDA-GPL23 | https://www.nerdwallet.com/article/insurance/funeral-costs ; https://thenewslinkgroup.org/directors-digest.thenewslinkgroup.org/flippingbook/Pub.-3-2024-Issue-1/20/ ; https://smartasset.com/life-insurance/how-much-does-the-average-funeral-cost (secondary snippets) |
| CANA-STATS | https://www.cremationassociation.org/page/IndustryStatistics |
| CDC-FAST | https://www.cdc.gov/nchs/fastats/deaths.htm |
| CDC-PROV25 | https://cdc.gov/nchs/blog/posts/2026/07/provisional-data-u-s-death-rate-fell-to-a-record-low-in-2025.html ; https://stacks.cdc.gov/view/cdc/252455 ; https://aspe.hhs.gov/reports/death-rate-record-low (snippets) |
| BLS-OOH | https://www.bls.gov/ooh/personal-care-and-service/funeral-service-occupations.htm |
| FR-API1 | https://www.federalregister.gov/api/v1/documents.json?conditions[term]=%22Funeral+Industry+Practices%22&order=newest&per_page=20 |
| FR-API2 | https://www.federalregister.gov/api/v1/documents.json?conditions[term]=funeral&conditions[agencies][]=federal-trade-commission&conditions[publication_date][gte]=2024-06-01&order=newest&per_page=30 |
| FR-ANPR22 | https://www.federalregister.gov/documents/2022/11/02/2022-23832/funeral-industry-practices-rule |
| FR-WS23 | https://www.federalregister.gov/documents/2023/05/23/2023-10815/public-workshop-examining-potential-amendments-to-the-funeral-rule |
| FR-AGENDA25 | https://www.federalregister.gov/documents/2025/09/22/2025-18319/semiannual-regulatory-agenda |
| FR-PRA26a | https://www.federalregister.gov/documents/2026/01/26/2026-01459/agency-information-collection-activities-proposed-collection-comment-request-extension |
| FR-PRA26b | https://www.federalregister.gov/documents/full_text/text/2026/05/14/2026-09705.txt |
| FTC-SWEEP24 | https://www.ftc.gov/news-events/news/press-releases/2024/01/ftc-sends-warning-letters-funeral-homes-after-first-undercover-phone-sweep (snippet) |
| FTC-RULE | https://www.ftc.gov/news-events/topics/truth-advertising/funeral-rule (snippet) |
| CA-7685 | https://codes.findlaw.com/ca/business-and-professions-code/bpc-sect-7685/ ; https://www.checkbook.org/national/consumers-notebook/articles/Should-Funeral-Homes-Be-Required-to-Post-Prices-Online-7529 (snippets) |
| CO-SB173 / CO-HB1335 | https://leg.colorado.gov/bills/sb24-173 ; https://www.leg.colorado.gov/bills/HB24-1335 ; https://leg.colorado.gov/sites/default/files/2024a_173_signed.pdf (snippets) |
| DOJ-RTN | https://www.justice.gov/usao-co/pr/second-southern-colorado-funeral-home-operator-sentenced-18-years-federal-prison-after (snippet) |
| WIKI-RTN | https://en.wikipedia.org/wiki/Return_to_Nature_Funeral_Home |
| CPR-950M | https://www.cpr.org/2024/08/05/penrose-return-to-nature-funeral-home-owners-owe-950-million-to-families/ (snippet) |
| WIKI-TRISTATE | https://en.wikipedia.org/wiki/Tri-State_Crematory |
| WIKI-BURROAK | https://en.wikipedia.org/wiki/Burr_Oak_Cemetery |
| WIKI-ANC | https://en.wikipedia.org/wiki/Arlington_National_Cemetery |
| DOJ-NPS | https://www.justice.gov/usao-edmo/pr/six-defendants-sentenced-total-36-years-prison-national-prearranged-services-case (snippet) |
| MD-HB25 | https://komonews.com/news/nation-world/crematory-bodies-improperly-stored-maryland-heaven-bound-southern-charles-county-improperly-stored-cremation-operating-license-suspended-rosa-williams-brandon-human-remains-identify (snippet) |
| ME-2025 | https://www.centralmaine.com/?p=2312544 (snippet) |
| CHI-2026 | https://www.fox19.com/2026/08/07/horrible-smell-more-than-50-bodies-found-improperly-stored-decomposing-with-maggots-funeral-home/ ; https://www.insurancejournal.com/news/midwest/2026/08/10/880905.htm (snippets) |
| DET-2026 | https://www.azfamily.com/2026/10/01/devastating-mother-cremated-before-viewing-anothers-body-used-her-place-families-allege/ (snippet) |
| RI-2026 / FL-LA-2025 | Search-result summaries on the same query (lawandcrime.com; yahoo.com/news article "Funeral Home Allegedly Presented Wrong Body…") (snippet; low confidence) |
| LAW360-26 | https://www.law360.com/mealeys/articles/2463665 (snippet) |
| IJ-AL19 | https://amp.insurancejournal.com/news/southeast/2019/03/14/520585.htm (snippet) |
| FLDOH-24 | https://www.wusf.org/health-news-florida/2024-07-09/problems-funeral-homes-cyberattack-florida-department-of-health (snippet) |
| CYB-DIMB | https://halcyon.ai/attacks/dimbleby-funeral-homes-hit-by-dragonforce-ransomware-attack (snippet; threat-intel claim) |
| CYB-CH25 | https://www.dexpose.io/safepay-ransomware-attack-on-chamberlain-huckeriede-funeral-home/ (snippet; threat-intel claim) |
| CYB-CURLEW | https://www.maine.gov/agviewer/content/ag/985235c7-cb95-4be2-8792-a1252b4f8318/db9747d6-762d-4c1f-a208-ba884901e27b.shtml (snippet) |
| V-MEADOW | https://pulse2.com/meadow-memorials-11-million- (as reported by sub-agent; exact slug truncated) |

### 8.2 Peers and suppliers (sub-agent sources)

| Key | URL |
|---|---|
| C1 | https://www.sec.gov/Archives/edgar/data/0001016281/000101628126000066/pressrelease-q32026.htm |
| C2 | https://www.sec.gov/Archives/edgar/data/0001016281/000101628126000070/csv-20260930.htm |
| C3 | https://www.sec.gov/Archives/edgar/data/1016281/000101628126000021/csv-20251231.htm |
| C4 | https://www.sec.gov/Archives/edgar/data/1016281/000101628126000016/pressrelease-q42025.htm |
| C5 | https://www.sec.gov/Archives/edgar/data/1016281/000101628125000040/pressrelease-q42024.htm |
| C6 | https://www.sec.gov/Archives/edgar/data/1016281/000101628125000045/csv-20241231.htm |
| C7 | https://www.sec.gov/Archives/edgar/data/1016281/000101628124000041/csv-20231231.htm |
| C8 | https://www.carriageservices.com/wp-content/uploads/2023/06/Carriage-Services-National-Partnership_2023.pdf |
| C9 | https://finviz.com/news/417371/carriage-services-misses-badly-and-cuts-guidance-again-as-cemetery-sales-unravel-offsetting-a-real-funeral-rebound (secondary snippet) |
| M1 / M2 / M3 | https://www.sec.gov/Archives/edgar/data/0000063296/000006329626000118/ex991_4q2026earningspr.htm ; …/000006329626000074/ex991_3q2026earningspr.htm ; …/000006329626000056/ex991_2q2026earningspr.htm |
| M4 | https://www.sec.gov/Archives/edgar/data/63296/000006329625000070/matw-20250930.htm |
| M5 | https://www.matw.com/businesses/memorialization/matthews-environmental-solutions |
| M6 / M7 | https://www.sec.gov/Archives/edgar/data/63296/000119312525338050/d38487dex991.htm ; https://d1io3yog0oux5.cloudfront.net/_a8e15acffb936cdc28e5bb5226865216/matw/news/2025-05-01_Matthews_International_Announces_Closing_of_SGK_282.pdf (snippets) |
| P1 / P2 / P3 | https://www.parklawncorp.com/2026/ ; https://businesses.parklawncorp.com ; https://www.parklawncorp.com/ |
| P4 / P5 | https://www.torys.com/en/work/2024/06/12ec131f-493f-4581-acc1-7d0e09faf4b5 ; https://www.digitaljournal.com/pr/news/accesswire/park-lawn-expands-presence-georgia-1250565419.html |
| S1 / S2 | https://www.sec.gov/Archives/edgar/data/1753886/000095017022021969/ston-ex99_1.htm ; https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK=0001753886&type=&dateb=&owner=include&count=40 |
| F1 | https://foundationpartners.com/fpgnews/foundation-partners-group-launches-next-chapter-with-new-investment-new-ownership-and-bold-plan-for-growth/ |
| F2 | https://foundationpartners.com/fpgnews/foundation-partners-group-appoints-new-directors-to-guide-future-growth/ |
| F3 | https://foundationpartners.com/wp-content/uploads/2026/06/Foundation-Partners-Appoints-Jim-Evanger-CEO-%5E0-President-6-12-26-FINAL.pdf |
| F4 / F5 | https://foundationpartners.com/news/page/4/ ; https://www.foundationpartners.com/our-brands |
| N1–N4 | https://www.nsmg.com/locations ; https://www.nsmg.com/about ; https://www.nsmg.com/our-leadership ; https://www.nsmg.com/ |
| H1–H4 | https://www.homesteaderslife.com/company-news/homesteaders-earns-15th-consecutive-a-excellent-rating-from-am-best ; https://www.homesteaderslife.com/company-news/homesteaders-celebrates-120-years ; https://www.homesteaderslife.com/about ; https://www.homesteaderslife.com/annual-report |
| B1 | https://www.sec.gov/Archives/edgar/data/1417398/000110465923011231/tm235464d1_8k.htm |
| B2–B4 | https://www.batesville.com/resources/in-the-news/ (and linked items on Eterneva and the executive team) |
| W1–W3 | https://www.wilbert.com/ ; https://www.wilbert.com/about/ ; https://www.wilbert.com/about/history/ |
| A1 / A3 | https://www.prnewswire.com/news-releases/arbor-memorial-services-inc-announces-closing-of-previously-announced-arrangement-511246521.html ; https://thebao.ca/about-the-bao/ |
| D1–D4 | https://www.lifeservicesgroup.co.uk/investors ; https://www.dignityfunerals.co.uk/about-dignity/ ; https://www.dignityfunerals.co.uk/investor-information ; https://www.castelnaugroup.com/ |
| L1 | https://www.legacyfuneralgroup.com/ |

### 8.3 Equipment and fleet (sub-agent sources)

| Key | URL |
|---|---|
| E1–E3 | https://blcremationsystems.com/human-cremation-equipment/ ; /n-20-crematory/ ; /phoenix-ii-1-crematory/ |
| E4–E10 | https://matthewsenvironmentalsolutions.com/human-cremation/equipment-accessories/ ; /human/max80/ ; /human/max100/ ; /human/pro30/ ; /human/pro50/ ; /human/ecp-200-cremated-remains-processor/ ; /human/polarpak-cooler/ |
| E11 | https://CremationAssociation.org/blog/category/installation |
| E12 | https://democracy.cityoflondon.gov.uk/documents/s108217/Financial%20statement%20appendix%202.pdf |
| E13 | https://www.naturalburial.org/woodson |
| E14 | https://www.gov.uk/government/publications/crematoria-process-guidance-note/crematoria-best-available-techniques-bat |
| E15 | https://funeraldirectordaily.com/considerations-for-a-crematory/ |
| E16 / E17 | https://www.govinfo.gov/content/pkg/FR-2025-06-30/pdf/2025-11446.pdf ; https://www.ecfr.gov/api/renderer/v1/content/enhanced/current/title-40?section=60.2887 |
| E18 | https://blcremationsystems.com/animal-cremation-equipment/ |
| E19 / E20 / E21 | https://prod.nfda.org/wp-content/uploads/2025/11/Alkaline-Hydrolysis-Regulation-by-State-10_14_24.pdf ; https://www.cherishedemblems.com/pages/water-cremation ; https://magnoliacremations.com/blogs/sustainability-ethics/aquamation-explained-water-cremation-cost-legality |
| E22–E24 | https://aquamationinfo.com/faq/ ; https://resomation.com/our-funeral-partners/key-attributes-and-advantages/ ; https://resomation.com/about/frequently-asked-questions/ |
| E25 / E26 / E27 | https://www.rilegislature.gov/pressrelease/Lists/PressReleases/DispForm.aspx?ID=375511 ; https://sboh.wa.gov/sites/default/files/2026-01/Tab12c%20-%20Petitions%20for%20Rulemaking%20-%20Alkaline%20Hydrolysis-Jan2026.pdf ; https://app.leg.wa.gov/wac/default.aspx?cite=246-500&full=true |
| E28–E33 | https://recompose.life/human-composting/legal-status ; https://recompose.life/human-composting/cost-of-care/ ; https://returnhome.com/idratherbecompost/ ; https://returnhome.com/pricing/ ; https://returnhome.com/ ; https://www.earthfuneral.com/ |
| E34 / E35 / E36 | https://www.revisor.mn.gov/statutes/cite/149A.955 ; https://www.revisor.mn.gov/statutes/cite/149A.91 ; http://www.leg.state.fl.us/statutes/index.cfm?App_mode=Display_Statute&URL=0400-0499/0497/Sections/0497.386.html |
| E37–E39 | https://www.mopec.com/equipment ; https://www.mopec.com/product/mortech-morgue-cooler-systems-1-9-body-capacities/ ; https://www.mopec.com/guardian-systems/ |
| E40 | https://www.osha.gov/laws-regs/regulations/standardnumber/1910/1910.1048 |
| E41–E44 | https://superiorcoaches.com/superior-statesman/ ; https://www.superiorcoaches.com/ ; https://www.federaleaglecoach.com/price-my-build ; https://www.federaleaglecoach.com/eagle-funeral-coaches/ |
| E45–E50 | https://www.americancoachsales.com/ ; https://www.limoandhearseforsale.com/listing/?fwp_new_or_used=used ; https://www.heritagecoach.com/ ; https://jonescoachsales.com/in-stock/ ; https://www.douglasdistributors.com/ ; https://hearseandlimo.com/ |
| E51 / E52 / E54 / E55 / E57 | https://www.irs.gov/tax-professionals/standard-mileage-rates ; https://www.ferno.com/product/24-maxx%C2%AE-mortuary-cot ; https://frigidfluid.com/pages/cemetery ; https://www.ferno.com/mortuary/preparation ; https://www.sdapcd.org/content/dam/sdapcd/documents/permits/emissions-calculation/instructions/Incinerators-and-Crematories.pdf |

### 8.4 Systems of record (selected sub-agent sources)

- **Passare:**
  - passare.com/passare-announces-new-public-api-for-web-providers/
  - support.passare.com/quickbooks-online-integration
  - support.passare.com/deathcall-integration
  - passare.com/blog/passare-announces-integration-with-miraven
  - passare.com/blog/how-to-get-a-death-certificate-integration-in-your-state
- **Tribute Technology:**
  - tributetech.com/frontrunner-professional
  - tributetech.com/crakn
  - support.tributetech.com/funeraltech/quickbooks-integrations
  - funeraldirectordaily.com/providence-strategic-growth-said-to-have-a-deal-north-of-1-billion-for-tribute-technology/
- **Other case-management and website vendors:**
  - partingpro.com/blog/integrated-financial-reporting
  - gather.app
  - osirissoftware.com
  - funeraldirectordaily.com/batesville-moves-to-expand-services-to-funeral-homes-acquires-halcyon/
  - funeraldirectordaily.com/tukios-batesville-make-a-deal/
  - nfda.org/?p=8176 (TDAW)
- **Cemetery software:**
  - plotbox.com/news/plotbox-acquires-mis-strengthening-market-position-in-the-us
  - serentcapital.com/news/serent-capital-invests-in-plotbox
  - cimscemeterysoftware.com
  - webcemeteries.com
  - cemsites.com
  - chronicle.rip
- **Preneed carriers and marketing:**
  - homesteaderslife.com/engauge
  - globalatlantic.com/preneed-agent/working-with-us/ownership
  - Precoa release on nfda.org
- **Answering services:** funeralcall.com
- **Standards bodies:** naphsis.org/steve
- **Deals:**
  - funeraldirectordaily.com/foundation-partners-group-purchases-solace- (Tulip and Solace)
  - capedge.com/filing/89089/0001144204-11-033837 (SCI–Neptune 2011)

*End of R7.*
