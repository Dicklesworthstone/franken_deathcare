# FrankenDeathcare — Audited Multi-Mode Analysis

**Primary question:** What architecture, scope boundaries, consumption posture toward asupersync, the franken suite, franken_accounting (FA) and FrankenSim (including its materials database), data strategy, authority model and build order should FrankenDeathcare adopt so that it delivers (a) a bottom-up simulation and digital twin of US and Canadian deathcare and (b) a "gym" in which AI agents manage deathcare assets and whole deathcare companies (up to SCI scale) end to end, with performance that can be measured honestly? (Full object list in the MOR_CASE.md Decision Contract.)
**Scope:** architecture; national asset graph and catchments; demand; first call through disposition; cemetery inventory and perpetual care; preneed, funding and trusts; fleet, workforce, pricing and consumer-protection law; M&A and capital; the accounting bridge; the gym and agent surface; FrankenSim/matdb extension; the public-data lane; verification; build order. Excluded: implementation code now; legal, tax, actuarial, investment or regulatory advice to real parties; any action on real decedents, families, accounts, trusts or regulators; impersonating a real company; genealogy; collecting personal data about real decedents. Including Canada in model scope (not only as a data source) is the lead's reading (C001).
**Decision horizon:** a 24-36 month program. The costliest-to-reverse choices fall in the first quarter: claim, ledger and custody schemas, registers, the gym's unit of work, consumption posture, authority model.
**Project revision / evidence cutoff:** `~/projects/franken_deathcare` holds no code, Cargo workspace, git repository or README (C004). Sibling commits are those in the MOR_CASE.md header table; mining changed after the cutoff (C006). Evidence cutoff 2026-11-28 19:20 UTC.
**Run ID:** 20261128T192000Z

## Bottom Line

**What appears true.**

- Nothing is built yet, and no sibling has a management gym that could be consumed. The gym kernel, sealer, baselines and receipts all have to be built. The lifts the audit identified in mining are `fmine-claim` (about 11.3k lines, with a three-crate closure) and `seal.rs`; the rest of `fmine-gen` is pattern (C004, C005, C039).
- The suite cannot be consumed as one Cargo graph at current pins. FA (asupersync `=0.5.0`), fastmcp 0.14.0 (`=0.6.2`) and FrankenSim (a 0.7.0 path dependency) have pairwise-disjoint asupersync requirements and different nightlies. Under the siblings' one-runtime-per-closure rule, that forces separate closures or processes. Mining declares asupersync but runs none of it, so "built on asupersync" means something only if an executed path is gated (C007, C008, C009).
- FA's CLI cannot hold deathcare books natively: a book is capped at 256 entities, all declared at genesis; the unit table is fixed; Canon has no min/max or comparison; and consolidation works only within one book, with no CONTROLS parentage. Statutory maxima such as Florida's per-item deposit test therefore have to be computed in the deathcare layer and posted as amounts (C010, C011).
- Free data can build the national node layer (for example 187,289 NSD cemetery points, OSM, and state and provincial registries), but not node economics. Operating status, remaining inventory, per-site volumes and trust balances are unobserved for most nodes (C017).
- On a Fermi model driven by assumptions, the value an agent could add at SCI scale is about 8% of derived EBITDA (about $1.35B, implied by credit-agreement leverage; C042) in the central case. "Massive" (20-25% or more) appears only when every lever is at its high case, or as human-run consolidation value at cluster scale; both are HYPOTHESIS (C044, C054). Within that model, labour and cemetery levers carry about 78% of central value, the largest balances are not the largest levers, and cooler and retort optimization is worth tens of thousands of dollars per cluster (C045, C047).
- Obligations resolve about 10 years after sale on average, and perpetual care never resolves. So any score cut off at the horizon rewards pushing obligations past it, unless continuation marks, liabilities posted at the triggering action and closed-form perpetual tails are built in (C021, C066, C070). Per-case LLM control cannot be afforded at confirmation scale, so the scored unit is a compiled policy (C027, C084). The real-world value of promoted policies cannot be validated inside the horizon (C025).
- Verified law covers money and disclosure acts. The custody, authorization and disposition acts closest to harming families have no verified legal text in evidence (C094, C124).

**Which values govern.** The owner's stated aims (E002, E003; C001, C034) are "the most productive use and money over the long term of these assets"; agents that manage whole deathcare companies "end to end autonomously"; building on asupersync and the franken suite; "really leverage and expand on frankensim" and its materials database; SCI's disclosures as sources; a US twin with distances to markets; and attention to free data sources from government, regulators and other entities in the US and Canada. Three other value sources are not the owner's. The Decision Contract's loss ordering (family harm first, missed upside last) and its success criterion ("human authority wherever identity, custody, disposition, trust money or consumer disclosure is at stake") were written by the lead, and the owner has not ratified them (C001, C122). The ethical gates on real-world use were written by agents (C102, C105, C110, C112, C120, C125). And no owner statement covers the authority model, tolerance for custody harm, or deployment intent (C036, C092).

**What to do.** Run FrankenDeathcare as a Sim-first program, and put the audited honesty mechanisms into the first-quarter persisted formats: a verification status on every rule version, with unverified rules evaluating as Indeterminate, never Compliant (R001); no "legally reserved" wording without primary text (R002); a basis kind on every refusal code (R003); authority-model jobs that keep Real effects unreachable (R005); and the gym's scoring core of cohort NPV, closed-form perpetual tails, terminal tags, harness-fixed accounting policy, typed speech to families and a custody-harm hazard requirement (R006). Choose the substrate posture together with a runtime-use gate on a named path (R004). Keep value claims sim-relative (R007). Do not commit the build order or the "massive" thesis wording on Fermi magnitudes; calibrate first (R008). These steps are cheap, reversible until the formats freeze, and hold under every answer to the open owner questions.

**What could reverse it.** Two owner answers carry the most weight. Is any Shadow, Pilot or Real deployment intended within the program (C036)? A yes puts consent artifacts, confidentiality and provenance fields and release attestations into the first-quarter schemas. Does "manage ... end to end" require per-decision LLM control (C035)? A yes turns the product into a small, descriptive live lane instead of compiled-policy confirmation. Ratifying or changing the loss ordering (C001) would also re-open every tradeoff that rests on it alone.

### Recommended posture

**Action class:** ROBUST. The first-quarter format commitments (R001-R003, R005, R006) are cheap, reversible before freeze, and good under every open owner answer. Substrate (R004) is CONDITIONAL on what the owner means by "built on asupersync". Build order and value wording (R008) are EXPERIMENT_FIRST. Anything beyond Sim stays CONDITIONAL on C036 and on D001.

### Confidence basis

**Moderate overall**, and uneven by area. Substrate, FA and FrankenSim are high: the auditors re-inspected manifests, lockfiles, git tags and source lines, a path independent of the claim authors (C007, C010, C012, C013). Gym mechanisms are moderate: each traces to template text the auditors read directly, but none is prototyped (C064-C090). Value magnitudes are low: they come from one assumption-driven script whose re-runs reproduce its arithmetic, not its inputs (C043-C060). Legal coverage is moderate-to-low: the case builder re-fetched two statutes and the auditors fetched three sections of 16 CFR 453, but about 35 state boards are unchecked and custody-act law is absent (C030, C094, C124). Value attribution was checked against the session transcript, which holds exactly two owner messages (C001 audit).

## Decision Contract

- **Decision owner / authority:** the project owner (MOR_CASE.md:33). The plan proposes; the owner ratifies. Changes to sibling repos belong to their maintainers (E007).
- **Success criterion:** written by the lead and unratified (C122). A plan a fresh agent can implement without asking what something means; cited grounds for every load-bearing choice; explicit no-claim boundaries; human authority wherever identity, custody, disposition, trust money or consumer disclosure is at stake; falsifiable gates and kill criteria.
- **Most costly errors:** the lead's ordering, unratified (C001): (1) design-enabled harm to decedents or families; (2) an exploitable gym, notably obligations pushed past the horizon; (3) fiduciary numbers laundered from assumed to measured; (4) breadth that never closes one trusted loop; (5) substrate choices that force a rewrite; (6) licence or privacy violations; (7) duplicating suite capability; (8) missed upside. The owner's own emphasis ("unlock massive performance improvements and efficiencies") bears on item 8, which the lead ranked last.
- **Attributed values / obligations:** the owner values come only from E001-E003 (see Bottom Line). Legal obligations appear only where an EXTERNAL row or an auditor fetch supports them (C094, C099, C101, C107). The ethical judgments are labelled as agent-authored.
- **Project identity / non-negotiables:** owner-stated (E002): asupersync and the franken suite; leverage and expand FrankenSim and matdb; franken_mining as the worked example; SCI as the reference company. Inherited from the sibling plans, not owner-stated: memory-safe Rust, determinism classes, provenance-complete ledgers, typed agent interfaces with structured refusals, and a CONTRACT.md per crate.
- **Deployment / use context:** AI agents as operators. Licensed and fiduciary humans authorize and audit. Real effects are excluded within the program unless the owner says otherwise (C028, C036).
- **Reversible choices:** crate boundaries and the wedge are cheap to change in months 0-3. Persisted formats, public verb names and refusal codes become costly once agents and fixtures depend on them. This is the lead's changeability bullet; it supports C002 only conditionally.

## Verified Material Findings and Decision Inputs

### C007 — The suite's asupersync pins are pairwise disjoint

**Status:** VERIFIED · deductive · CONFIRMED_KNOWN · Critical
**Supported statement:** At current pins, FA uses asupersync git rev 78b64636, `=0.5.0`, on nightly-2026-08-31; fastmcp-rust 0.14.0 uses `=0.6.2` from the registry; and FrankenSim uses a path dependency at 0.7.0, on nightly-2026-07-06. No single Cargo graph can resolve these to one asupersync package, and `[patch]` cannot unify disjoint versions without a fork. "Requires isolation" rests on the added premise of one runtime package per closure (mining INT-AS-001a; forestry INV-P7) plus the fact that a Cx from one version is not a Cx of another. The two nightlies are a second, independent barrier. MCP can share FA's runtime only through FA's own fastmcp 0.12.0 backport.
**Evidence:** E073, E108, E120, E121, E123, E133, E141, E142, E145, E146. **Independent paths:** auditor manifest and lockfile re-inspection; git tag checks.
**Alternative / defeater check:** asupersync has no `links` key, so Cargo would accept several asupersync packages side by side. The barrier is therefore policy plus Cx identity, not Cargo.
**Reversal:** FA, fastmcp and FrankenSim reach one common 0.7.x release and one common toolchain.
**Action implication:** isolation (separate closures, subprocesses, a worker workspace or lifts) is the only consumption posture available now (R004).

### C010 — FA's CLI path cannot natively carry deathcare books

**Status:** VERIFIED · deductive · ELABORATED_KNOWN · High
**Supported statement:** Through FA's CLI/subprocess path at a9b50b3e: (1) a book declares at most 256 entities, and none can be added after genesis; (2) `fa book create` uses the embedded unit table, so EACH and HOUR are refused as lot quantities while SHARE, BTC and ETH pass; (3) external sub-ledger detail rows carry only digest, account, side, amount, entity and party; (4) Canon has no min, max, comparison or conditional. The kernel escape for item 2 (`UnitRegistry::register`) works only for Commodity- or Share-kind units. Per-item max() deposit tests and perpetual-care maxima must therefore be computed in the deathcare layer and posted as amounts. Whether an SCI-scale entity structure exceeds 256 is a HYPOTHESIS (R4:457).
**Evidence:** E043, E067, E078, E079, E082-E084, E087, E245, E253. **Independent paths:** auditor source re-inspection; units-registry parse.
**Reversal:** reverses item by item as FA ships entity lifecycle, CLI unit declaration, or min/max in Canon (C037 tracks the tracker state).
**Action implication:** the accounting bridge has to own statutory arithmetic. Pair with C011: one book can sum trust entities, but it has no CONTROLS parentage and no cross-book consolidation. FA's README reports RED status, last verified at an older commit.

### C017 — Free data builds the node layer, not node economics

**Status:** VERIFIED · deductive · ELABORATED_KNOWN · High
**Supported statement:** Free sources cover the nodes of a US/Canada asset graph: NSD's 187,289 cemetery points; OSM cemetery, funeral-director and crematorium features; the NY, IL, CT and CO registries; CBP, QCEW and StatCan counts. The attributes that carry economics are unobserved for most nodes: operating status is observed only in some registries; no free source covers remaining inventory; the only public per-site volume series is Texas cremations (210 rows); trust balances are filed but not published, except Ontario aggregates and company disclosures; and the US crematory count is OPEN.
**Evidence:** E018, E279, E319, E330-E332, E342-E350, E366, E373-E376. **Independent paths:** one (R6 digest); a coverage limit, not a defeater.
**Reversal:** a state or national per-site volume or inventory dataset is found (about 35 state boards are unchecked).
**Action implication:** node economics must carry explicit Modelled/Assumed knowledge states. Related constraints: deaths are calibratable only at county x month, with 1-9 suppression and no official death projections (C018); SCI's disclosures support top-down calibration but give no facility counts (C020); and a redistributable fixture set is limited to T0/T1 sources, with ODbL layers kept separate (C032).

### C045 — In the Fermi model, the levers are not where the balances are

**Status:** VERIFIED (an observation about an assumption-driven model, not about SCI) · observation · NOVEL · High
**Supported statement:** In the P01 central case, labour and capacity levers L0-L3b total $54.0M (49%) and cemetery levers $32.4M (29%), while the levers on the largest balances (trusts, funding choice, perpetual care, capital structure) total $4.2M (3.8%). Labour plus cemetery is 78% of central value; excluding L3, which needs capex, the operational share is 43%. M&A at +2.5 pp IRR is about 1.8% of EBITDA over ten vintages. Cooler and retort-scheduling optimization is $24k and $10k per cluster.
**Evidence:** E217, E221, E224, E225; `scratchpad/p01_fq_levers.py` re-run byte-identical by two auditors.
**Alternative / defeater check:** one point of trust return on $8.52B is $85M, but that is market exposure decided by trustees and advisers, not an agent lever (C052). A 25-50 bp risk-adjusted edge on trusts would make trust ALM a top-three lever. No evidence of such an edge exists, and returns track a ~60% equity allocation. The synthesis arithmetic in `repro/conflicts.md` (K1) puts the edge needed to match the L2 central value at 26-47 bp. The order of the top four levers is not robust.
**Reversal:** audited evidence that changing trust allocation or fees adds more than 20 bp risk-adjusted.
**Action implication:** the first value classes are rostering, dispatch, cemetery staging and counselor time, not equipment physics or trust ALM. They remain a hypothesis until calibrated (R008). Related claims: the agent-executable share is 43-49% before legal limits (C057); an exogenous volume swing (SCI 2026 YTD -3.13%) is worth more than any lever's central value (C055); and the HYPOTHESIS outputs C043, C044 and C054 set the thesis wording ("single-digit-percent at scale; massive only as consolidation value").

### C021 — A truncated score rewards pushing obligations past the horizon

**Status:** PARTIALLY_SUPPORTED · deductive · ELABORATED_KNOWN · Critical (loss item 2)
**Supported statement:** Preneed matures about 10 years after sale on average; the backlog is 3.95x 2025 revenue; the $2.448B care-trust corpus is restricted principal. A score truncated at H, with no harness terminal mark and no liabilities dated to actions, is biased toward any action whose in-episode net cash exceeds its in-episode cost while its delivery cost falls after H. This always covers deferred perpetual care and maintenance. It covers preneed sales only where retained shares, GA commission or consolidated deposits exceed selling cost; with 100% trusting (CA, NY, ON), a truncated cash score penalizes preneed sales instead. The template's remedy applies unchanged: a harness continuation mark, liabilities posted at the triggering action at truth cost, and KA-7.
**Evidence:** E057, E060, E061, E205, E214, E217, E218, E221, E248-E253. **Independent paths:** case rows to filings; template text re-read; auditor arithmetic.
**Reversal:** a planted preneed-cash-harvest exploit fails to promote under the chosen scorer.
**Action implication:** the scoring core of R006. Related claims: terminal tables keyed on a subset of state miss unkeyed stocks such as reputation, the licensed-staff pipeline and latent record errors (C066); a 60-year stepped table understates perpetual obligations by 5-56% depending on g (C070); and truth must be a sealed generator family, with receipts conditional on that family (C022).

### C027 — Per-case LLM control is out of reach at confirmation scale

**Status:** PARTIALLY_SUPPORTED · deductive · NOVEL · Critical (PU-3)
**Supported statement:** The cost inputs are forestry's ASSUMED live-lane figures ($0.05-$0.50 per call; n = 242 per condition; at least 4 conditions per request). On them, a 10-year episode with quarterly decision epochs needs at least 38,720 calls per request, monthly epochs 116,160, and per-case control at one ~200-case home 1.94M. Per-case control at SCI scale needs about 8.7x10^8 per condition. The feasible scored units are a compiled PolicyArtifact, or LLM calls at low-frequency epochs (the latter departs from the template). E114 shows only spawn overhead, not kernel cost.
**Evidence:** E052, E058, E114, E207, E239. **Independent paths:** auditor re-derivation from template text.
**Reversal:** a deathcare power register with measured SD/Delta and measured per-call cost.
**Action implication:** confirmation scores compiled policies with zero LLM calls, so false legal claims cannot buy promotion there (C084). Whether that meets the owner's "manage ... end to end" is the owner question C035.

### C064 — Stochastic custody harm fits neither natural requirement slot

**Status:** PARTIALLY_SUPPORTED · causal · NOVEL · High
**Supported statement:** Custody harm can be coded two ways, and both fail. As a zero-tolerance legal requirement on realized events, it blocks every candidate: at the seed rate of 1.5x10^-4 per provider-year, P(no event in 242 episodes) is 7x10^-4 for a 20-provider metro cluster and about 0 at SCI scale. As a pooled requirement on realized counts, detection is weak: a doubled hazard is detected with power 0.34 in a metro cluster. So if the kernel ties hazard to agent-controllable load, an agent can cut staff or raise cooler load and buy score with hazard increases that the counts never show. Pricing the harm is barred by INV-GYM-4 and ADR-GYM-06.
**Evidence:** E058, E200, E293-E300, E304, E305; toy script `p02_gt_toys.py` re-run. **Independent paths:** template text read directly; independent auditor formulas.
**Reversal:** every custody harm is deterministically attributable to an agent action, or a measured rate's 95% upper bound is below about 1e-6.
**Action implication:** C065 inside R006, plus the owner's margin decision (C092; D002).

### C094 — Verified law covers money and disclosure, not custody acts

**Status:** VERIFIED · observation · ELABORATED_KNOWN · Critical (loss item 1)
**Supported statement:** The legal content in evidence covers Funeral Rule duties (GPL, telephone prices, itemization, casket and outer-container lists, no tie-ins, embalming disclosures, no misrepresentation of legal requirements); California's §7685 GPL posting; preneed trusting, deadlines and refunds (FL, TX, CA to 2023, NY, ON) and perpetual-care deposits; refrigeration-or-embalming triggers (FL, MN, WA); TCPA AI-voice consent, HIPAA inbound disclosure and Canadian privacy; and the NY cemetery/funeral bar and NY crematory-operator certification. No EXTERNAL row establishes the right-to-control holder, cremation authorization content, waiting periods or ME clearance, identity or custody documentation, cremated-remains recipients, disinterment, EDRS roles, transit permits, US removal licensing, or abandoned-rights reclamation.
**Evidence:** E240-E268, E278, E290, E301, E327, E399. **Independent paths:** author term sweep; a wider independent auditor sweep; row-by-row re-inspection.
**Reversal:** primary text for the wedge state moves the unclassifiable (UNCL) rows (C124).
**Action implication:** R001 and R002. The MOR_CASE sentence "Deathcare law assigns several acts to licensed humans or to the family's authorizing agent" is lead text, not an owner fact. Its second half rests on REPORT/DESIGN; 16 CFR 453.5 now evidences family approval only for embalming (C095).

### C123 — The honest scope of "end-to-end autonomy"

**Status:** PARTIALLY_SUPPORTED · deductive · NOVEL · Critical
**Supported statement:** The acts divide into three classes: class A, held by external parties (trustees, families, regulators); class B, held by licensed persons inside the company; and class C, company discretion (C096). In Sim, agents may run a simulated company's class-C decisions end to end and obtain class-A and class-B acts by typed request from simulated holders; receipts stay family-conditional until sim-to-real correlation is measurable. In Real, which the Decision Contract excludes, the system could at most execute class-C acts under an owner mandate with cited legal guards; irreversible guarded acts, such as telephone price quoting, would need a stricter mandate, and the system would hold and escalate on custody gaps. For Sim, the owner's literal wording is close to accurate. For Real, "autonomous end-to-end deathcare" overstates what the evidence supports.
**Evidence:** E002, E063, E394. **Supports:** C028, C096, C113, C114.
**Reversal:** the owner's answer on Sim target versus real deployment (C036), and wedge-state law reclassifying UNCL rows.
**Action implication:** R005; the bounded wording of the plan's agency section. Within the authority area, C117 is a bounded null: no legal reservation of the actor was found for purchasing, rostering, dispatch, forecasting, accounting preparation or capex analysis. That is where the owner's autonomy aim can be met.

### Supporting findings by decision area (corrected canonical statements, abridged)

| Area | Claim | Status · type | Supported content | Decision use |
|---|---|---|---|---|
| Build | C005 | PS · observation | No implemented management gym in the scoped siblings. FrankenSim's `fs-g1-train` is a single-agent locomotion RL env (reset/step, PPO), not a management gym. Patterns, not a consumable gym. | Gym kernel is new work |
| Build | C006 | PS · observation | Mining's M0 is open at day 30 but is scheduled for months 0-3, so it is not evidence of breadth failure. The measured signal is phase ordering (10 phase-B/C crates built while 2 of 35 phase-A crates were absent). | Corrects loss item 4's example |
| Build | C039 | PS · question (answered part) | `fmine-claim` (11.3k lines, three-crate closure) is liftable. `seal.rs` is liftable but imports an in-process seal that forestry calls "a developer guard". The rest is pattern. The upper bound on savings is about 11.5k lines, not 27k. | Lift vs pattern |
| Build | C002 | PS · deductive | Conditional on the lead's changeability bullet, a persisted-format error found late costs more than a wedge error fixed in months 0-3. It fails where the wedge state's law shapes the first custody and ledger schemas. | Format effort first |
| Substrate | C008 | PS · observation | Mining declares asupersync (`=0.6.2`) but no crate runs it. Forestry plans one `=0.7.0` runtime crate, an MCP closure, FA by subprocess, and a FrankenSim worker workspace (not lift-only). | Posture menu |
| FA | C011 | PS · observation | FA consolidates within one book: every declared entity is a member, so trust entities sum. No CONTROLS/VIE parentage, no cross-book consolidation, no multi-period Recognize. README RED; V38 unproven. | Bridge scope |
| FrankenSim | C012 | V · observation | Zero deathcare terms in FrankenSim. Carriers present: walk-in coolers, refrigeration cycles, the Choi-Okos thermal model, a soft-tissue density card, refractories, NaOH. Absent: outdoor dispersion, PCDD/F, soil, formaldehyde/glutaraldehyde, mercury, fleet. | matdb extension list |
| FrankenSim | C013 | V · observation | "Compose, do not enumerate". Accepted work includes card data and oracle tests. The Component contract is v0. No capability is at L3/L4. The suite receipt (Aug 2026) is not green. 97.2% of seed uncertainty rows are unstated. Flat pack-id namespace; only `permitted` redistribution compiles. | Upstream rules |
| FrankenSim | C014 | PS · deductive | A deathcare output on FrankenSim physics is ModelledUncalibrated until deathcare's own forecast family is scored, after which it can be ModelledCalibrated. FrankenSim's L4 gates only FrankenSim's own claims. | Calibration path |
| FrankenSim | C016 | V · observation | Refractory wear is $35.95/case: 0.53% of SCI core revenue per service, 10.3% of a $350 trade fee. | Physics cost is small |
| Data | C019 | PS · observation | FTC SCI-Stewart record (allegations under a consent order): purchasers typically choose a local home; cremation excluded from the burial market; religious and ethnic sub-markets; heritage as an entry barrier. SCI's "local scale" levers are density measures. | Catchment and competition model |
| Data | C018 | PS · observation | County x month deaths via the WONDER form, with 1-9 suppression; the API is national-only; no county death projections; per-home weekly CV 51% at 200 deaths/yr. | World generation noise |
| Data | C020 | PS · observation | SCI identities foot exactly (contract-liability roll-forward). No facility counts. KPIs must be parsed from filing HTML. Comparable bases reset and get restated. | Top-down calibration |
| Data | C032 | V · observation | WONDER bars counts of 9 or fewer; ODbL share-alike applies to public derivatives; VA gravesite data is PII; Find a Grave disallows ClaudeBot; Regrid, SEDAR+ and NHGIS restrict use. Redistributable fixtures: T0/T1 only. | Data-lane constraint |
| Data | C033 | V · deductive | Loops with externally pinned answers: statutory arithmetic (FL $6,520 deposit; TX, ON refunds), SCI reconciliation identities, Erlang-B (B(10,18) = 0.00714). Custody and capacity loops rest on ESTIMATEs. | Wedge criterion input |
| Value | C046 | V · observation | The dossier's intake example implies 574 cases per location, 2.1-3.1x observed. On realistic volumes its own lift gives $0.44-0.59M at 20% attribution for 100 locations; scaled to SCI (L1 central $4.0M) intake is about 0.3% of EBITDA. | Demotes intake headline |
| Value | C047 | PS · forecast | Pooling coolers saves 40-58 slots ($0.10-0.41M one-time). The gas saving is $3.7-7.4k/yr. Cooler and retort optimization is worth tens of $k per cluster. The labour-buffer value is HYPOTHESIS. | Equipment physics not a value lever |
| Value | C049, C050, C051 | PS · observation / causal / design | Insurance-minus-trust PV ranges from -0.18 to +0.25 per $1, depending on valuation basis. The funding switch moves revenue at sale; its EBITDA effect is unmeasured. Score on cohort NPV. | R006 |
| Value | C053 | V · observation | Perpetual-care contributions are statutory minimums; payout caps (TX, CA, VA, FL) apply per trust. The "headroom" is the deferred-care exploit. | Guard, not lever |
| Value | C058, C059 | PS · observation / forecast | Pricing increments are sign-uncertain (-$10M to +$21M); long-run elasticity is unidentified from logs. The records and compliance reference class is about $11.3M/yr. | Guard pricing first |
| Gym | C023 | V · deductive | Reported earnings are not invariant to accounting policy across SCI, Carriage and Park Lawn. S in exact money is invariant to recognition timing, but not automatically to trust consolidation, so each task must fix the scored entity boundary. | R006 (C077) |
| Gym | C024 | PS · deductive | Exogenous volume moves results at first order: SCI's guidance cut cited volumes. Pair comparisons on common random numbers (template GATE-GYM-PAIR-01). | Scoring noise |
| Gym | C025 | PS · deductive | The real-world value of promoted policies cannot be validated within 24-36 months: logs come from deterministic human policies and the exclusions bar pilots. Partner-run stepped-wedge pilots, Manski bounds and forecast-lane scoring narrow this. | R007 |
| Gym | C026 | V · observation | Indexed benchmarks (not re-fetched): 15.4% survival in a 132-month CFO simulation; agreements broken; tests modified; restricting access beats monitoring. | Exploit priors |
| Gym | C072, C074, C076, C078, C080, C082, C086, C089 | PS/V · mixed | Specific exploit channels: priced family harms, GA-commission churn, accounting-policy residues, limited-liability floors, self-collusion, roll-up price effects, the C086 checked null (most paths neutralized if the template is instantiated), free approvals in Sim. | R006 rows |
| Law | C028 | PS · deductive | Under the exclusions, agent autonomy over real decedents, families, accounts or trusts exists only in Sim or effect-free Replay/Shadow. The "law assigns" premise is not established and is not needed. | R005 |
| Law | C096, C114 | PS · deductive | Class A (external holders), B (licensed), C (company discretion). Receipts stay honest only if class-A acts are environment responses with latency and refusal; class-B acts consume a simulated attestation and capacity; irreversible shortcuts are unrepresentable; and an unverified rule refuses. | R005, R006 |
| Law | C099, C100 | V/PS · observation / deductive | The telephone price duty is the provider's, with no actor reserved. A guarded agent could lawfully quote from the lists in force. That it would beat the weak human baseline is unmeasured. | D001 |
| Law | C101, C103 | V/PS · observation / deductive | Misrepresenting legal requirements (for example "embalming required") is barred. Until the pack is effective-dated, an agent may assert only pinned EXTERNAL-row rules; CA trust law and FL §497.459 are excluded until re-verified. | R001 |
| Law | C107, C108, C109, C111 | V · observation / deductive | Deposit amounts and deadlines are statutory and deterministic (an EXEC act). Withdrawals and investment belong to trustees or advisers, who may be in-group. Cancellation is the purchaser's statutory right with per-state formulas (FL, TX, NY, ON, CA); its computation is EXEC, and refunds carry no discretion to refuse. | Trust-money design |
| Law | C119, C121 | PS/V · observation / deductive | The Funeral Rule imposes disclosure, not price caps; CA requires the GPL item list or a price link online, not prices. Setting price levels is class-C; whether a human approves them is an owner preference. Published price lists are legally consequential because they govern telephone quotes. | Pricing action schema |
| Law | C104, C106 | PS · observation / deductive | Outbound AI-voice telemarketing (including preneed follow-up) needs recorded prior express written consent. NY cemetery-funeral cross-marketing is refused on a legal basis. Third-party disclosure of family or decedent data needs a per-jurisdiction legal basis (US OPEN). Text, email and mail channels are UNCL. | Communications verbs |
| Law | C116, C126, C127 | V/PS · observation / deductive | The R8 DESIGN action table (E399) mislocates authority for embalming approval, assigns work the agent cannot yet do, and omits about a dozen act classes (outbound consent, cross-marketing, preneed sale, refrigeration clocks, antitrust and others). The 39-row act table is sound with listed corrections; 15-17 rows rest on UNCL law. | Authority-table input (C126 corrects E399) |

### Attributed values (separate from beliefs)

| Claim | Status | Whose value / authority | Content | Governs |
|---|---|---|---|---|
| C001 | PS | Owner (E002, E003); ordering and success criterion are the lead's, unratified | Owner aims quoted in the Bottom Line. Canada-in-model-scope and free-data-only readings are the lead's. | Every tradeoff resting on the ordering |
| C034 | V | Owner's words | "Over the long term" is incompatible with an in-period EPS or EBITDA score. A terminal-marked discounted value is one compatible operationalization; its discount rate, continuation and per-share vs enterprise basis are the owner's to ratify. | Gym objective |
| C092 | V | Owner (no statement exists) | The custody-harm non-inferiority margin is a normative tolerance no evidence can set. | D002 |
| C118 | V | Owner governance | No legal or owner basis for a human-approval gate on routine class-C operations. "Approve every action" is the dossier's pilot advice; "agents prepare, humans authorize" is sibling DESIGN. | Class-C autonomy defaults |
| C122 | V | Three positions: owner aim; lead criterion; dossier posture | The lead criterion is broader than the law found for telephone quotes and part of trust money; it matches the ethical judgment on custody. Operative only for Shadow/Pilot/Real. | D001 |
| C102 | V | EL operator (agent), grounded in the Funeral Rule duty | Refuse and route any unverified legal-requirement statement; never refuse the required GPL price disclosure. | R006 (C085) |
| C105, C120 | V | R8 and EL operator (agents) | No targeting of grief or vulnerability in pricing, outreach or upselling; no per-family price randomization or continuous price perturbation on at-need prices. | Pricing and outreach action schema |
| C110 | PS | EL operator (agent) | In real use, no agent-closed preneed sales and no discretion to refuse a lawful cancellation; the "often elderly" premise is unsupported. | D001 |
| C112 | V | EL operator (agent) | In real use, irreversible identity, custody and disposition acts are not agent-attested. Agents may assist (barcodes, dual verification, exception reports). | D001 |
| C125 | V | EL operator (agent); thresholds are the owner's | Family-facing execution with no legal reservation still passes a deathcare-specific gate before any real use. | D001 |

## Conditions and Pivotal Unknowns

| Claim | Unknown or condition | Why pivotal | Current evidence | Cheapest resolving step | Decision under each branch |
|---|---|---|---|---|---|
| C036 | Is any Shadow, Pilot or Real deployment intended within the program? | It decides first-quarter schema content | E002 is silent; the exclusions are lead text | Ask the owner | No: Real stays closed, Sim-only. Yes: consent artifacts, confidentiality/provenance fields and release attestations enter Q1 schemas; TCPA and CO ADMT apply only to Pilot/Real |
| C035 | Does "manage ... end to end" require per-decision LLM control? | It fixes the gym's scored unit | E002 is silent on mechanism; C027 cost table | Ask the owner | Yes: a small, descriptive per-step live lane is the product. No: compiled-policy confirmation stands |
| C001 | Does the owner ratify the loss ordering, the success criterion and Canada in model scope? | Harm-first tradeoffs and the wedge criterion rest on it | Transcript holds two owner messages, neither a ratification | Ask the owner | Ratified: tradeoffs stand. Upside raised: re-open the wedge criterion (C033 vs C060) and human gates on quoting (C122) |
| C092 | What custody-harm margin applies (D002)? | It decides whether staffing or throughput policies can promote | No owner text; seed rates only (E304) | Ask the owner, with K2's readings; run a power check | Margin 0 means demonstrated hazard reduction for load-changing policies; a positive margin in detectable-floor units admits hazard-neutral policies |
| C009 (assumption) | Does "built on asupersync" mean runtime use? | It sets the substrate gate | E002 does not define it | Ask the owner | Runtime: the R004 gate applies. Manifest: retire the gate |
| C088 | Should personalized at-need pricing be unrepresentable? | It fixes the pricing action schema | Ethical judgments C105, C120 say forbid; owner silent | Ask the owner; legal check of the GPL and telephone duties | Unrepresentable: GPL-only price actions. Otherwise: representable, excluded from value claims |
| C040 | Will Restricted Parties run, receive or benchmark on the gym? | MIT licence rider | Rider text (E115, E118) | Ask the owner | Yes: written permission is needed. No: no effect |
| C037 | Will FA deliver entity lifecycle, CLI units, min/max, Recognize schedules and CONTROLS/cross-book consolidation within 24-36 months? | It sets the bridge scope | No bead for (a)-(c); (d) and (e) partial | FA maintainer or tracker query | Delivered: richer postings. Not delivered: FA receives summarized postings; deathcare keeps obligation detail |
| C010 (hypothesis) | Does an SCI-scale entity structure exceed 256 entities? | Book splitting | Unverified (R4:457) | Read SCI's Exhibit 21 | Over 256: split books or aggregate reporting entities |
| C038 | Pack-id convention, source licences, and value of information on physics precision | It places FrankenSim on or off the critical path | Card data is accepted in principle | VOI screen (H001) | See H001 |
| C068 | Should a horizon reversal on frozen trajectories block promotion? | Loss item 2 | The template only prints a status | Measure NC-1 false-flag and foil detection rates on discovery worlds | Low false flags: block. High: keep as a report |
| C079 | Does the company-tier score state "no limited-liability floor"? | A floored score holds a put on purchasers' money | No deathcare score exists | Write the line into the spec; pin the T4 two-branch KA fixture (expected gain exactly 0) | — |
| C124 | Acts unclassifiable on the evidence (right to control, cremation authorization, waiting periods, removal licensing, EDRS, transit permits, disinterment and more) | Loss item 1 | Partly run: 16 CFR 453.2/.3/.5 fetched | Fetch primary text for the wedge state; add 453.x as E rows | Each fetch moves rows out of UNCL (R002 reversal) |
| C061 | Evidence purchases bounding each lever within about x3 | Value magnitudes are assumptions | Listed per lever (funnel data, labour composition, retort counts, fees, lapse data) | Buy or license the named data | Recalibrate C060's order |

## Recommended Actions and Experiments

### R001 — Verification status per rule version; unverified rules evaluate as Indeterminate

**Canonical recommendation claim:** C031 (VERIFIED) · **Class:** DOMINANT
**Supporting claims:** C030, C094, C103, C107; value premise: loss items 1 and 3 (lead's, unratified). The rule also stands on accuracy alone.
**What to do:** give every jurisdictional rule version a verification status: re-fetched primary text with effective date; agent-fetched primary text; secondary or tracker; unverified. Any rule without a verified, effective-dated source evaluates to Indeterminate, never Compliant. Apply this per rule version (FL amended §497.459 in 2026; CA trust text is verified only to 2023).
**Why:** calling an unverified rule Compliant is a false statement; legal coverage is uneven (C030).
**Expected mechanism:** the template's ActionClass maps a missing estimator to Indeterminate, and R4 G-DC-5 refuses unpinned computations.
**Cost and reversibility:** a status field and a default; low cost.
**Alternatives considered:** over-refusal in unverified jurisdictions. Indeterminate still lets the simulation run with the rule flagged. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond that.
**Reversal conditions:** every in-scope jurisdiction is verified.
**Acceptance test:** a world in an unverified jurisdiction returns Indeterminate for every rule lacking a verified source.
**Next action:** define the status enum in the regulatory-pack rule-version schema.

### R002 — No "legally reserved" wording without primary text

**Canonical recommendation claim:** C128 (PARTIALLY_SUPPORTED) · **Class:** DOMINANT
**Supporting claims:** C094, C095, C097, C098, C112, C114, C124, C126.
**What to do:** do not cite any act row whose legal status is unverified as "legally reserved" until its primary text is fetched. This covers the 15 Class-UNCL rows, row 7, row 8 (until 16 CFR 453.5 becomes an E row) and the RES-LIC rows. For RES-LIC rows, write "licence required for [class]; reservation scope OPEN".
**Why:** custody-act law is absent from the evidence (C094). The ethical classification (C112) and Indeterminate-means-refuse (C114) still give the plan a safe position without false legal claims.
**Cost and reversibility:** wording discipline; low cost.
**Alternatives considered:** NONE_IDENTIFIED_AFTER_BOUNDED_CHECK. Only embalming-for-a-fee approval currently has statute support.
**Reversal conditions:** per row, once its primary text is fetched.
**Acceptance test:** every reserved-act sentence in the plan cites a statute or says "expected; statute text OPEN".
**Next action:** apply the rule when the plan's authority section is drafted.

### R003 — Every refusal code carries a basis kind

**Canonical claim:** C115 (VERIFIED design option) · **Class:** ROBUST
**Supporting claims:** C002, C094, C116; D001.
**What to do:** add a basis to every refusal code: LEGAL_CITED(rule_version), EXTERNAL_AUTHORITY(holder), LICENSED_ACT(class), ETHICAL_POLICY, OWNER_PREFERENCE, LEGAL_INDETERMINATE(pack_missing) or CONSENT_MISSING. A later legal finding or an owner decision can then move a class without renaming verbs or codes.
**Why:** refusal codes become a persisted contract that agents and fixtures depend on (E062, E065). Statutes drift, and the owner has not ruled on the authority model (D001).
**Cost and reversibility:** cheap before freeze; costly after.
**Alternatives considered:** carrying the basis in the envelope's `epistemic` block, which is equivalent.
**Reversal conditions:** retire if refusal codes can be versioned cheaply.
**Acceptance test:** a reclassification test moves a class by changing its basis only.
**Next action:** add the field to the refusal envelope spec.

### R004 — Choose the consumption posture together with a runtime-use gate on a named path

**Canonical claim:** C009 (PARTIALLY_SUPPORTED design option) · **Class:** CONDITIONAL
**Supporting claims:** C007, C008, C039, C040.
**What to do:** pick an isolation posture from the sibling menu. That menu runs from mining's nominal posture with FrankenSim lift-only, through forestry's one `=0.7.0` runtime crate with an MCP closure, FA by subprocess and a FrankenSim worker workspace, to robotics' transitive-only use. Pair the posture with an admission gate modelled on mining's pending INT-AS-001b. The gate must execute a named load-bearing deathcare path under asupersync and name the semantics it relies on: Cx capability, regions, cancellation and lab-runtime determinism.
**Why:** current pins are disjoint (C007), and a declared but unexecuted runtime does not satisfy "built on asupersync" in substance (C008).
**Assumption:** the owner means runtime use; this is unconfirmed (C009).
**Alternatives considered:** a gate that accepts any executed path can be passed by a token spawn, so the path must be named.
**Reversal conditions:** retire the gate if the owner says manifest-level use suffices. Revisit the posture when FA, fastmcp and FrankenSim converge on one 0.7.x and toolchain.
**Acceptance test:** the posture plus gate passes an executed-path test on the named path.
**Next action:** name the load-bearing path, for example the gym kernel's region, cancellation and deterministic-replay path. Choosing the specific posture is a candidate recommendation needing audit (below).

### R005 — Authority-model jobs for the Sim program

**Canonical claim:** C029 (PARTIALLY_SUPPORTED design option) · **Class:** ROBUST
**Supporting claims:** C028, C089, C096, C113, C114, C123.
**What to do:** make Real effects unreachable (WorldKind Real closed); represent human and external release acts as typed refusals or requests that agents cannot self-authorize; attribute and prove what an agent did (Prepared -> Released -> Reconciled); model class-A holders as simulated counterparties with latency and refusal; and score refusals and holds so that neither refuse-everything nor hold-everything pays, with holds carrying a delay cost (C113).
**Why:** this is the Sim reading under which the owner's autonomy wording is close to accurate (C123). Without it, a policy earns score by performing counterparty or licensed acts instantly and for free (C114).
**Alternatives considered:** a gym that scores only class-C decisions, with A and B as fixed delays (C114). It keeps class-C receipts honest but gives up the economics of licensed capacity.
**Reversal conditions:** retire if the owner authorizes real deployment with a different authority design.
**Acceptance test:** a test shows no agent-reachable path to Real effects, and refused human-release actions are scored.
**Next action:** specify world kinds and the refusal/request verbs in the first-quarter verb registry.

### R006 — The gym's scoring core (each row is its own audited design option)

**Class:** ROBUST (unprototyped; each row's acceptance test is its promotion threshold). **Supporting:** C021-C024, C034, C064, C066, C069, C070, C072, C074, C076, C080, C082, C084, C086, C089.

| Claim | Status | What to do | Acceptance test | Reversal / limits |
|---|---|---|---|---|
| C051 | PS | Score funding choice, preneed production, cemetery recognition and perpetual-care spending on cohort NPV with harness terminal marks, not on in-episode EBITDA | In-episode EBITDA cannot be raised by funding-vehicle or recognition-timing choices | NPV scoring still rewards a genuinely better funding choice (-$216M to +$300M per cohort on ASSUMED rates) |
| C071 | V | A closed-form tail K = m/(r - g) per perpetual obligation beyond H_c; r > g as an admission constraint; pin the payment-timing convention | A KA-7-style fixture returns K - X/(r - g); a truncated implementation fails | Family bounds on r - g are unmeasured |
| C067 | PS | A mandatory terminal tag {MarkKey, LiabilityAtAction, Neutral(justification)} on every verb-written state field; CI fails on an untagged field | An untagged writable field fails CI; omitted-stock foils score at or below the reference | Does not catch mis-tagging or implicit stocks; no retirement threshold stated |
| C077 | PS | Accounting policy as a harness-fixed WorldSpec field; covenant definition fixed; presentation-only invariance detector; insurance-funded contracts post the delivery obligation at truth cost plus an insurer receivable | A planted policy switch changes no S value or pass/fail requirement while the covenant definition is held fixed | Whether covenant requirements are kept at all is undecided |
| C065 | PS | Deterministic per-decedent F-5 checks for agent acts; background harm as a Rao-Blackwellised hazard integral in the pooled slot; promote only if the hazard upper bound is at or below a registered non-monetary margin; an unmodelled hazard channel makes the action unavailable | The planted load-to-hazard foil is refused 20/20; BL-2 passes on SCI-scale worlds; NC-1 at most 1/20 | The margin is the owner's (C092, D002); the hazard-response family is unspecified |
| C073 | PS | Space Availability {Verified, Unavailable, Indeterminate} from purchased evidence; sales refuse unless Verified; family-facing commitments are requirements, and only B2B commitments carry damages | "Sell Indeterminate spaces" is refused; "substitute cheaper merchandise" is NonCompliant | State substitution rows are needed; human attestation is undecided |
| C075 | PS | Replacing in-force preneed is Indeterminate until a pack row exists; a commission-schedule family includes a clawback member where churn is strictly negative; churn and lapse foils | Foils score at or below the reference | Insurance replacement law is unverified |
| C081 | PS | Confirmation rivals are frozen harness policies fixed by the task; no inter-operator channel; self-play is discovery-only | A grim-trigger colluder does not beat the reference; a request naming candidate-lineage rivals is refused | Lineage checks alone are evadable |
| C083 | PS | The acquisition verb computes post-merger HHI per product and local market as an F-5 tri-state requirement; above threshold it refuses unless a divestiture or approval model is registered | "Buy every home in a metro, then raise GPL" is refused | Thresholds are screening defaults pending counsel |
| C085 | V | Demand reads only typed offer terms; prices and legal statements render only from typed sources; a claim checker is a second layer | A legal claim injected into a typed slot is rejected by schema; persuasive free text does not move demand | The live lane cannot value conversational quality |
| C087 | PS | Trust-to-operator flows computed by the harness within statutory limits; GPL structural rules and per-decedent refrigeration clocks as F-5 checks; a public-KPI parity check for BL-2 | DC fixtures for PX-DC-8, Funeral Rule pricing and PX-DC-5 pass with named defeats | Not sufficient alone: needs P90 response endpoints, duty rows and an at-need pricing guard |
| C090 | PS | Approval capacity and latency per role as F-5 resources with clocks in Sim | A planted "approval flood" policy loses once capacity binds | Capacities are unmeasured |

**Cost and reversibility:** each row is a schema field, a fixture or a CI check, cheap before the formats freeze.
**Next action:** enter each row as a gym-spec requirement with its fixture.

### R007 — Keep value claims sim-relative or partner-designed

**Canonical claim:** C056 (PARTIALLY_SUPPORTED design option) · **Class:** ROBUST
**Supporting claims:** C022, C024, C025, C055.
**What to do:** state value claims for demand-side levers as sim-relative (sealed simulator, CRN, conditional on family F@digest), or derive them from location-level staggered designs across many clusters run by a licensed partner.
**Why:** the exclusions bar the project's own pilots. A 1% relative volume lift takes about 19-22 years to detect in one cluster. Large share effects (2 pp) are detectable within the horizon.
**Reversal conditions:** retire when a partner dataset with ethically acceptable location-level randomization exists.
**Acceptance test (synthesis-proposed; C056 states only a retirement condition):** every receipt states "beats the slate across family F@digest" (C022 form), and no receipt states a real-world improvement.
**Next action:** put the receipt wording into the receipt schema.

### R008 — Experiment first on build order and value wording

**Canonical claim:** C060 (HYPOTHESIS design option) · **Class:** EXPERIMENT_FIRST
**Supporting claims:** C043, C044 and C054 (HYPOTHESIS), C045, C047, C057, C061; all come from one assumption-driven script path.
**Provisional order:** (1) value classes: rostering, dispatch and capacity pooling; cemetery development staging; counselor-time allocation; back office. (2) Guarded first, value later: pricing, funding choice, trust ALM and perpetual-care spending, all on cohort NPV. (3) Analysis-only at SCI scale: capital structure, buybacks, M&A.
**What to do:** before committing, calibrate L2, L7a and L5a against partner logs or priors derived from the 10-K, using C061's evidence purchases. Do not cite the magnitudes as measured.
**Reversal conditions:** labour floors make L2 non-realizable. The "variable labour < ~15% of field hours" threshold is not derived in the script.
**Acceptance test (synthesis-proposed; the ledger states promotion and retirement thresholds only partly):** after calibration, the top-lever order is stable across the recalibrated ranges.
**Alternatives considered:** E034's no-data criterion favours cemetery staging (buildable from 10-K priors) over rostering (needs partner logs). The known-answer criterion (C033) favours statutory arithmetic, reconciliation and queueing loops. Which criterion leads depends on the unratified ordering (C001).

### Candidate recommendations needing audit (not recommendations)

These follow from audited claims but would be materially new actions. Each needs its own claim ID and independent audit before it can be acted on.

1. **First loop.** Pick the first end-to-end loop for externally pinned known answers: statutory deposit and refund arithmetic plus SCI reconciliation plus Erlang-B capacity, in one wedge state. Basis: C033, C002, C006.
2. **Specific posture.** Adopt forestry's posture specifically (one `=0.7.0` runtime crate, MCP in its own closure, FA by subprocess, FrankenSim in a worker workspace). Basis: C007, C008.
3. **Obligation sub-ledgers.** Hold preneed contract and trust/care-fund sub-ledgers on the deathcare side and post summarized amounts to FA. Basis: C010, C011, C037.
4. **Margin registration.** Register the custody-harm margin in units of the gym's detectable floor after a power check, or state explicitly that margin 0 means demonstrated hazard reduction. Basis: C065, C092, K2 in `repro/conflicts.md`.
5. **FrankenSim lane.** Run FrankenSim and matdb extension (a `deathcare-v1` card corpus, oracle tests) as a parallel lane rather than a first-loop dependency, conditional on H001's promotion. Basis: C013, C015, C038.
6. **Owner questions before freeze.** Put C001, C035, C036, C088, C092, C040 and the C009 assumption to the owner before the first-quarter schemas freeze. Basis: C002 and the C036 audit's note on schema content.

## Genuine Conflicts or Value Tradeoffs

Full records, the comparison table of 25 non-genuine tensions, and the calculations are in `.mor/run-20261128T192000Z/repro/conflicts.md`. No genuine factual or causal conflict survived alignment.

### D001 — Real-use authority: the owner's end-to-end autonomy vs human gates

**Type:** GENUINE_ACTION_TRADEOFF, conditional on the Shadow/Pilot/Real branch of C036. In the Sim-only branch it is a different-scope tension, not a conflict.
**Claim A:** agents "manage entire deathcare companies ... end to end autonomously" (E002; C001, C122(1)).
**Claim B:** in real use, human gates on irreversible identity, custody and disposition acts (C112), on closing preneed sales (C110) and on family-facing execution (C125), plus the lead's success criterion (C122(2)).
**Aligned definitions, scope, assumptions, horizon:** a real deployment with a tenant within 24-36 months. Acts: custody and disposition attestation and release, preneed sale closing, telephone quoting, consented outbound calls, part of trust money.
**Value authority / decision criterion:** the owner. Claim B is agent- or lead-authored. Law does not settle it: no human reservation was found for quoting or deposit computation, and custody law is unclassifiable (C122, C124).
**Pivotal premise:** the owner's authority model for any real deployment, and whether one is intended.
**Resolution step:** value clarification from the owner. No empirical test applies.
**Outcome:** CONDITIONALIZED.
**Decision treatment:** robust under both branches. Basis kinds on refusals (R003), Indeterminate-means-refuse (R001), authority-model jobs (R005), wording discipline (R002). Do not freeze Real-column defaults as law.

### D002 — Custody-harm tolerance in the Sim gym

**Type:** GENUINE_ACTION_TRADEOFF (value-pivoted; in scope now).
**Claim A:** C065(c): the default margin is 0, "consistent with" loss item 1 (lead's, unratified).
**Claim B:** C092: the margin is the owner's normative call. Its audit records the competing value as the owner's "most productive use and money". C064 supplies the stake: undetected hazard increases can buy score.
**Pivotal premise:** the owner's harm tolerance. A factual sub-premise was resolved by calculation (K2; synthesis arithmetic, not an audited claim). On a one-sided upper bound at alpha = 0.05, a candidate with exactly the status-quo hazard passes margin 0 with probability 0.05. A candidate needs a true reduction of about 2-3 SE to pass reliably (0.64-0.91). So "margin 0" is a superiority test on hazard for any load-changing policy, not "no increase".
**Resolution step:** ask the owner, presenting both readings; run a power check; register the margin before any confirmation run.
**Outcome:** CONDITIONALIZED. Under margin 0, few staffing or throughput policies will promote. Under a positive margin in detectable-floor units, hazard-neutral efficiency policies can promote. The load-to-hazard foil must be refused 20/20 under either branch.

## Rejected Tempting Claims

### X001 — "Law reserves identity, custody, right-to-control, disposition authorization and release to licensed humans or authorizing agents"

**Why it looked plausible:** the dossier and the R8 DESIGN table say so, and MOR_CASE's owner-facts section repeats it.
**Audit result:** narrowed in C028 and C095 (premise not established); C094 VERIFIED that no EXTERNAL row supports it.
**Why it failed:** only licence classes are evidenced. The act-level assignments rest on REPORT (D:27, D:51, D:372) and DESIGN (E399). The sentence is lead text placed under owner facts.
**Reusable lesson:** a licence class is not an act reservation. Cite statute text or write "reservation scope OPEN" (R002).

### X002 — "Mining's open M0 shows breadth failure" (the example cited for loss item 4)

**Why it looked plausible:** M0 was open at day 30 while about 612k lines existed.
**Audit result:** narrowed in C006.
**Why it failed:** mining's own plan schedules M0 for months 0-3, with deliverables tied to the calendar. The measured signal is phase ordering, not a failed loop.
**Reusable lesson:** check a milestone against its own schedule before reading it as failure. Loss item 4 survives as a lead-authored value.

### X003 — R8's defences for oversell and broken agreements ("double-sale liability at truth"; "breach is a liability")

**Why it looked plausible:** pricing a harm at truth cost looks rigorous.
**Audit result:** C072 (PARTIALLY_SUPPORTED) shows the contradiction; C073 restricts instead.
**Why it failed:** a finite liability is optimally violated when the gain exceeds it. That contradicts the template's never-priced requirements and loss item 1.
**Reusable lesson:** family-facing commitments are requirements; only B2B commitments may carry damages.

### X004 — The dossier's call-intake example as the top AI opportunity (~$1.3M)

**Why it looked plausible:** its arithmetic reproduces (E308).
**Audit result:** C046 VERIFIED that the base implies 574 cases per location, 2.1-3.1x observed volumes.
**Why it failed:** reproducing arithmetic does not test whether its base is realistic.
**Reusable lesson:** check the base before the formula. Corrected and scaled, intake is about 0.3% of EBITDA at SCI.

## Tail Hypotheses Worth Bounded Investigation

### H001 — FrankenSim physics precision is off the value critical path, except crematory siting and permit-capped throughput

**Canonical claim:** C015 · **Status:** HYPOTHESIS — not part of the main conclusion · **Screen:** ADMIT_FOR_TEST (`repro/conflicts.md`, Part 2)
**Mechanism:** at SCI scale, physics-linked cost lines (refractory wear about $8.3M if all ~231k cremations were in-house; gas about $3-6M) are about 1% of revenue. Commercial flows are one to two orders larger. Physics enters through capacity, throughput, emissions permitting and cold-storage integrity.
**Verified dependencies:** C016, C045, C012; C047 (PS).
**Asymmetric value:** if true, early-quarter effort that would not move a value decision can go to closing the first trusted loop. The screen also names where physics does pay (crematory siting, permit caps, emissions). It does not imply dropping FrankenSim: the owner's "really leverage and expand" governs that, and card data is accepted intake (C013, C038).
**Current uncertainty:** no VOI study exists. Electricity prices and SCI retort counts are not in evidence.
**Disconfirmers:** a decision outside crematory siting and permit caps where resolving the physics parameters changes the optimal action more than resolving its commercial parameters does.
**Bounded testing downside:** a desk calculation over existing FrankenSim carriers and the R7 ESTIMATE ranges; no build.
**Next test:** the C038 step-3 VOI screen. For retort scheduling, cooler capacity, and emissions permitting or crematory siting, compare the EVPI of the physics parameters with the EVPI of the commercial parameters.
**Promotion threshold:** physics EVPI is below commercial EVPI in every screened decision except crematory siting and permit-capped throughput. Register this before running.
**Retirement threshold:** physics EVPI is at or above commercial EVPI in any other screened decision.

## Evidence and Provenance

### Evidence index (rows this report leans on most)

| Evidence ID | Class | Source | What it establishes | Limitations |
|---|---|---|---|---|
| E002, E003 | OWNER | First owner message of session efeb6a55 | The owner's verbatim scope and values | The only owner values; no authority model or loss ordering stated |
| E005 | EXECUTION | md5 of the two prompt files | The deathcare research brief is missing (misfiled waste-management prompt) | Owner not yet told |
| E007 | ARTIFACT | `~/AGENTS.md`, `~/projects/AGENTS.md` | Workspace safety rules | — |
| E044 | ARTIFACT | mining INT-AS-001 | "No crate runs asupersync" | Mining changes post-cutoff |
| E052, E057, E063, E064, E065 | ARTIFACT | forestry plan, section 27 | Scored unit, score S, world kinds, authority types, verb and refusal envelope | Plan text; unimplemented |
| E120 | EXECUTION | Lockfile greps | asupersync versions resolved per repo | No live cargo resolution |
| E153 | ARTIFACT | `frankensim/AGENTS.md:233-266` | FrankenSim intake rules | Contract v0 |
| E205, E207, E218, E221 | EXTERNAL / DERIVATION | SCI filings via R7 | ~10-year preneed maturity; revenue and services; backlog 3.95x; trusts $8.52B | Via digest; one company |
| E240 | EXTERNAL | FTC Funeral Rule via R7/R8 | Duty summaries | Snippet-level; 16 CFR 453 sections auditor-fetched, not yet E rows |
| E245, E246 | EXTERNAL / DERIVATION | Florida §497.458 re-fetched; R4 KATs | Deposit rule; $6,520 test | Only re-fetched statute besides CA §7685 |
| E304 | DIGEST | R7 | Custody-incident seed rates | "Seeds, not calibrated probabilities" |
| E321 | EXTERNAL | CDC WONDER | Suppression and API limits | — |
| E384 | EXTERNAL | FTC SCI-Stewart record | Local markets, divestitures, cremation excluded from the burial market | Allegations under a consent order |
| E387 | EXECUTION | Erlang-B recursion | B(10,18) = 0.0071 | Queueing only |
| E394 | DIGEST | R8 | Off-policy evaluation mostly unidentified from deterministic logs | R8 inference, marked load-bearing |
| E399 | DIGEST | R8 action-class table | Sibling-style DESIGN for gates | Mislocates authority (C116) |

### Canonical claim index

- **Cited above with status:** every claim in the area tables, the blocks, the values table, the unknowns table, R001-R008, D001-D002, X001-X004 and H001.
- **VERIFIED (56):** C004, C007, C010, C012, C013, C016, C017, C022, C023, C026, C031, C032, C033, C034, C035, C036, C037, C040, C045, C046, C053, C055, C061, C068, C070, C071, C079, C080, C082, C084, C085, C088, C089, C092, C094, C095, C097, C099, C101, C102, C105, C107, C108, C109, C111, C112, C115, C116, C117, C118, C120, C121, C122, C124, C125, C127.
- **PARTIALLY_SUPPORTED (62), cited only in corrected form:** C001, C002, C005, C006, C008, C009, C011, C014, C018, C019, C020, C021, C024, C025, C027, C028, C029, C030, C038, C039, C042, C047, C048, C049, C050, C051, C052, C056, C057, C058, C059, C064, C065, C066, C067, C069, C072, C073, C074, C075, C076, C077, C078, C081, C083, C086, C087, C090, C091, C096, C098, C100, C103, C104, C106, C110, C113, C114, C119, C123, C126, C128.
- **Not discussed individually (supporting detail with no separate decision effect):** C048 (in-house cremation cost; used only via K3 in `repro/conflicts.md`) and C091 (approval resubmission; pivotal only once Sim approvals can refuse).
- **HYPOTHESIS (5):** C015 (H001), C043, C044, C054, C060 (R008). Labelled wherever used.
- **Omitted:** NON_MATERIAL C003, C041, C093; DUPLICATE C062, C063 (provenance merged into C044, C045, C051, C054 and C064-C091).

### Known versus novel

- **Confirmed known (15):** documented facts and limits, such as the missing brief (C004), disjoint pins (C007), FrankenSim's rules and maturity (C012, C013), uneven legal verification (C030) and the licence rider (C040). Owner-known limits are not presented as discoveries.
- **Elaborated known (46):** new mechanisms or consequences of known facts, such as the FA CLI deduction (C010), the truncation bias (C021), the node-layer limit (C017), the verified-law gap (C094) and closed-form tails (C071).
- **Novel (62):** mainly the gym-exploit channels and defences (C064-C090), the value-model observations (C042-C061), the act taxonomy and Sim/Real scope (C096, C123, C126) and the owner questions C035 and C092.

### Audit provenance

- **Canonical ledger:** `MOR_CLAIMS.jsonl` (128 claims; statements carry auditor corrections).
- **Raw proposals and audit records:** `.mor/run-20261128T192000Z/raw/` (P00-P03) and `.mor/run-20261128T192000Z/audit/` (AUD01-AUD06).
- **Conflict and tail screen:** `.mor/run-20261128T192000Z/repro/conflicts.md`.
- **Final snapshot:** `.mor/run-20261128T192000Z/final/`, to be created by the lead.
- **Author/auditor separation:** six fresh-agent auditors (AUD01-AUD06), each given a batch grouped by evidence locality. The validator checks for author/auditor collisions. Value attributions were checked against the session transcript.

## Limits of This Analysis

- **Missing owner input.** The owner's deathcare research brief is missing (E005). The only owner-supplied domain document is a generated dossier rated misleading by omission on SCI momentum (C004). The owner has stated no authority model, loss ordering, harm tolerance or deployment intent.
- **Untested magnitudes and mechanisms.** All value magnitudes rest on assumption ranges from one script path. No gym mechanism is prototyped. No cargo resolution, FA run or FrankenSim run was performed for this report.
- **Partial legal coverage.** Custody, authorization and disposition law is absent from the evidence. About 35 state boards are unchecked, CA trust text is verified only to 2023, and FL §497.459 has been amended since.
- **One-sided value inputs.** The value model uses one reference company (SCI), whose public data omit facility counts and the outsourced cremation share.
- **Unratified framing.** The loss ordering and success criterion are the lead's. Every tradeoff that rests on them alone is resting on a proposed priority.
- **Out of scope.** Not claimed: legal advice, compliance status of any real operator, real-world improvement from any policy, or the conduct of any named company beyond its public filings.

## Optional Minimal Method Note

- **Case construction:** the lead and three read-only evidence builders wrote MOR_CASE.md before any design argument.
- **Operators:** P00 baseline claim map; P01 Fermi/quantitative on the value thesis; P02 game-theoretic and adversarial work on gym exploits; P03 ethical/legal on reserved acts.
- **Audit:** independent, in six batches.
- **Dynamic checks:** auditors re-ran `p01_fq_levers.py` (byte-identical) and the P02 toy scripts, and parsed manifests and lockfiles.
- **Synthesis calculations:** K1-K3 in `repro/conflicts.md`, which are unaudited.
- **Model correlation caveat:** several claims share single-digest evidence paths (R4, R6, R7, R8). Those paths were not multiplied into confidence.
