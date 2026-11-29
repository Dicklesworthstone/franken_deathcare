RESULT_STATUS: MATERIAL_INCREMENT

# P03-EL-reserved-acts — Ethical / Legal / Normative operator

Run 20261128T192000Z. Assignment P03-EL-reserved-acts. Operator: Ethical / Legal / Normative (EL).
Pivotal subquestion: which deathcare acts are, on the evidence available, legally reserved to licensed humans,
the family's authorizing agent, trustees or regulators, or are ethically unsuitable for autonomous agent action
even where legal, and what that implies for the "end to end autonomously" scope the owner named (E002).

Kinds used in this file: LEGAL FACT (what a cited source says the law is), ETHICAL JUDGMENT (attributed to a
named party; when the judgment is mine as EL operator, I say so), OWNER VALUE (E002/E003 only), PRODUCT
PREFERENCE (a design or pilot choice made by the dossier, a digest or the lead agent). Evidence kinds follow
MOR_CASE: EXTERNAL, EXTERNAL-UNVERIFIED (†), REPORT (owner-supplied generated dossier, `D:`), DIGEST/DESIGN.

## WHAT I CHECKED

- Integrity rules (scratchpad `integrity_block.txt`).
- `MOR_CASE.md` in full for: Decision Contract (:24–70), Project Identity (:72–86), Deployment and Use Context
  (:88–98), E240–E279, E280–E319 (incl. E293–E317), E320–E379 (licensing and regulator rows E343–E351),
  E380–E399 (incl. E391, E395, E399), Owner Facts (:646–663), Assumptions, Pivotal Unknowns, Part C corrections.
  E050–E069 read only for the template's authority and refusal mechanics (E057, E063, E064, E068).
- R4 §0, §2 (doctrine), §3.5 (statutory trust rules, all five jurisdictions), §3.6 (tax/benefits), §8 (guards
  G-DC-1…7), §9 (risks, OPEN).
- R7 §5 in full (5.1 statistics, 5.2 Funeral Rule status, 5.3 state trends, 5.4, 5.5 failure catalogue).
- R8 §5 (first call and communications law), §8 (cemetery inventory), §9 (preneed and trust ALM), §11 records
  authority (:700–740), §13 (pricing ethics), §14 (M&A/antitrust), §15 (gym, PX-DC list), §16 in full, §18 OPEN.
- R6 rows :213 (BAO), :326–336 (FTC, sweep, CA §7685, ON price-list HYPOTHESIS, benefits).
- Dossier `D:25–31`, `D:49–53`, `D:88–122`, `D:366–376`, `D:386–443`.
- Term sweeps over D, R4, R6, R7, R8 for: right to control / right of disposition / authorizing agent / next of
  kin; waiting period; disinter / exhum; EDRS / death certificate / permit; abandon / reclaim. Results are used
  in P03-01.
- Not read (per assignment): `planning/brenner/`, `planning/idea_wizard/`, other `.mor` raw files. No web
  requests. No primary legal text beyond what the digests and E-rows quote.

## CANDIDATE CLAIMS

### P03-01 — observation — Legal evidence covers money and disclosure acts; it does not cover the custody, authorization and disposition chain
- **Statement.** Statute- or rule-level content is in evidence for: Funeral Rule duties (GPL, telephone price
  information, itemization, casket/outer-container lists, no tie-ins or casket-handling fee, embalming
  disclosures, no misrepresentation of legal requirements) (E240, E242, R8 §16); CA online GPL posting (E243,
  re-fetched); preneed trusting, deadlines and cancellation refunds for FL, TX, CA (to 2023 text), NY, ON (E245,
  E248–E252; R4 §3.5); perpetual-care deposits, minimum funds and principal rules for the same five (E253);
  refrigeration-or-embalming triggers for FL, MN, WA (E265); TCPA AI-voice consent (E261); HIPAA inbound
  disclosure to funeral directors (E260); Canadian privacy (E263); NY cemetery/funeral structural bar (E278); NY
  crematory operator certification (E268); AH prohibition in NH (E266). No E-row at EXTERNAL level establishes
  who holds the right to control disposition, the content of cremation authorization, cremation waiting periods
  or ME/coroner clearance, identity-verification or chain-of-custody rules, who may receive cremated remains,
  disinterment, EDRS/death-certificate roles, burial-transit permits, who may perform removals in any US state,
  or reclamation of abandoned rights. These appear only as REPORT (`D:27` "legally authorized agent"; `D:51`
  "authorization before embalming in relevant circumstances"; `D:372`), DESIGN (E399 / R8:1010–1021), a dagger
  (R8:419 waiting periods and ME clearance; R8:485 reclamation) or OPEN-R8-4.
- **Scope.** The evidence base as of 2026-11-28; US federal, FL, TX, CA, NY, CO, WA, MN, ON, QC, AB, BC, others.
- **Evidence.** As listed; term sweeps in WHAT I CHECKED returned nothing else.
- **Inference.** Direct reading plus negative search.
- **Assumptions.** The digests' FACT labels for the cited rows are accurate.
- **Alternative/defeater check.** I checked whether the dossier or R6 regulator rows carry the missing rules.
  The dossier has REPORT-level statements only (above), and R6 has registries and licence counts, not act rules.
  NONE_IDENTIFIED_AFTER_BOUNDED_CHECK beyond that.
- **Resolution.** Primary text for the wedge state (see P03-18) would move the rows marked UNCL in the act table.
- **Materiality.** High. The acts nearest Loss item 1 are the ones with no verified legal content. Any plan
  sentence calling them "legally reserved" would currently rest on REPORT/DESIGN material.
- **Uncertainty basis.** A negative search can miss paraphrases. I mitigated this by reading the relevant
  sections whole.

### P03-02 — observation (case-file wording) — The Owner Facts sentence on legal reservation is broader than its Part C support
- **Statement.** MOR_CASE Owner Facts says "Deathcare law assigns several acts to licensed humans or to the
  family's authorizing agent (Part C)". Part C supports the first half only as licence classes (E264†, E268,
  E347, E348, E350). The second half rests on REPORT (`D:27`, `D:51`, `D:372`) and DESIGN (E399), and no Part C row
  supports it. The sentence is a reasonable expectation, not an evidenced legal fact.
- **Evidence.** MOR_CASE :652–654; E240 (no embalming-authorization wording), E399; `D:51`.
- **Inference.** Comparison of the summary sentence with its cited rows.
- **Alternative check.** E240 cites "embalming disclosures (R8:975)". That is close, but it does not establish
  who authorizes. NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.
- **Resolution.** Restate it as "expected; statute text OPEN (OPEN-R8-4)", or fetch the wedge-state
  right-of-disposition statute and 16 CFR 453 text.
- **Materiality.** Medium-high. The plan's authority section will cite this sentence.
- **Uncertainty.** Low.

### P03-03 — deductive — Several authorities are not management's to exercise, so "end-to-end management" excludes them for humans and agents alike
- **Statement.** The evidenced holders fall into three classes.
  - **A. External holders.** Their acts are not the company's:
    - Trustees hold and disburse trust assets. SCI uses independent trustees, with ~95% of trusts at five
      institutions (E214); customers are the trusts' legal beneficiaries (E270); NY prepaid money "shall
      continue to be the money of the person making such payment" (E251); care-fund principal is inviolable in
      TX, NY and ON (E253).
    - Consumers hold statutory cancellation rights (E248–E252) and the prior express consent for AI-voice
      outbound calls (E261).
    - Regulators issue air permits (E268), run vital-records systems (E290, E301), receive mandated reports
      (E345, E279), inspect (E264†) and have imposed prior-approval review on acquisitions (E384).
    - HYPOTHESIS (REPORT-supported, statute OPEN): the family's legally authorized agent holds disposition and
      embalming authorization (`D:27`, `D:51`).
  - **B. Licensed persons and establishments inside the company.** Funeral directors, embalmers, crematory
    operators, transfer services and sales representatives (P03-04).
  - **C. Company discretion.** Prices, purchasing, scheduling, capex and M&A proposals, accounting, marketing
    within law, and making statutory trust deposits as obligor.
- **Deduction.** A fully human management team does not hold class A either. Even maximal autonomy therefore
  covers at most B (through licensees) and C. A class-A act is a request to a counterparty that may refuse or
  delay it.
- **Scope.** Real-world authority as evidenced. The gym consequence is in P03-11.
- **Assumptions.** The holders named in the sources are the legally operative ones.
- **Alternative/defeater check.** SCI's wholly owned RIA (E214) and Carriage's in-house RIA (~80%, E233) show
  that the corporate group can advise on trust investment. This narrows the claim: advice can sit inside the
  group, but custody and disbursement still sit with the trustee. A second defeater: for some subsets (e.g.,
  unclaimed or indigent remains) a statute may give the operator or a public official authority. That is not in
  evidence (PX-DC-11 OPEN).
- **Resolution.** If wedge-state statute gives the operator authority for a subset, move that subset to C.
- **Materiality.** High. It reframes the owner's "end to end" without contradicting it (P03-16).
- **Uncertainty.** Medium (the family-authorization element is HYPOTHESIS).

### P03-04 — observation + deductive — Licence classes are evidenced; which acts they reserve, and whether software may act under a licensee, are not
- **Statement.** Evidenced licence classes:
  - ON: Funeral Director Class 1 (2,479), establishments, transfer services, crematorium operators (80),
    hydrolysis (8) and sales representatives (E350; R7:530 [A3]).
  - CO: funeral director, mortuary science practitioner, embalmer, cremationist and natural reductionist from
    2027-01-01 (E264, EXTERNAL-UNVERIFIED).
  - NY: DEC-certified crematory operator (E268).
  - IL: Funeral Director & Embalmer (3,408) and Cemetery Manager (E347). CT: embalmer (815) (E347).
  - CA: 22 licence types, including cremated-remains disposer (E348).
  - BLS: "most states" require licensure (R7 §5.1).
  No row quotes which acts each licence reserves. No row says whether a licensee may perform a reserved
  act, or its paperwork part, through software. Liability precedent: the referring funeral homes paid $36M over
  Tri-State's failures (E294).
- **Deduction.** Real-world agent execution of a licensed act would be a licensee's delegation, and liability
  would stay with the licensee or establishment. Whether that delegation is lawful is unclassifiable on this
  evidence in every listed state. The default is licensee attestation.
- **Alternative check.** Licences may reserve only the physical acts (embalming, operating a retort), which
  would leave clerical sub-acts unreserved. This is plausible and cannot be told apart without statute text. I
  therefore mark clerical sub-acts UNCL rather than RESERVED.
- **Resolution.** State counsel opinion, or statute text, per wedge state.
- **Materiality.** High for any Real deployment; low for Sim.
- **Uncertainty.** High on reservation scope; low on the existence of the classes.

### P03-05 — observation + deductive — Telephone price disclosure from the GPL in force can lawfully be agent-executed, and the documented human baseline is weak
- **Statement.** The Funeral Rule requires price information by telephone on request (E240; R8 §5). The 2023
  sweep found:
  - after hours 26% gave no prices, against 7% in business hours, and nearly 70% needed repeat calls;
  - at least 33% gave package-only prices, which do not satisfy the GPL requirement;
  - at least 37 providers quoted different prices on different calls (E242).
  Inbound AI answering is not a TCPA issue (E261). The evidence reserves no actor for the disclosure: the duty is
  the provider's. Quoting itemized prices from the versioned GPL in force is therefore EXEC-eligible. A
  mandatory human gate here would forgo a plausible compliance gain (Loss item 8).
- **Guards (deduced).** The GPL version in force at call time; itemized, never package-only; the same answer on
  every call; AI-status disclosure wherever required (CA SB 1001 and two-party recording consent are † and must
  be verified first).
- **Alternative/defeater check.** E391: τ²-bench drops ~20% when the agent must guide a user, and multi-turn
  success is ~35%. Callers mix price questions with legal questions. The mitigation is P03-06's refusal path for
  anything outside the price lookup. The defeater narrows the claim to "price quoting"; it does not remove it.
- **Resolution.** Reverse if the 16 CFR 453 text (not in evidence) or FTC guidance requires a human to give
  telephone prices. Nothing in evidence suggests it does.
- **Materiality.** Medium-high. This is the dossier's top-ranked opportunity (`D:394`, `D:407`).
- **Uncertainty.** Medium (bot-disclosure and recording-consent law unverified).

### P03-06 — value + observation — Statements about legal requirements: the provider must not misrepresent, and the verified set an agent may assert is currently small
- **LEGAL FACT.** Misrepresenting legal requirements is prohibited (R8 §16 [S22, S23]). In the sweep, one home
  falsely said state rules required embalming (E242). In FL a body may not be held beyond 24 h unless it is
  refrigerated at ≤40°F or embalmed (E265). Where refrigeration is available, "embalming is legally required" is
  false there. MN (72 h) and WA (on receipt, ≤48°F) differ (E265).
- **ETHICAL JUDGMENT (EL operator; attributable to the provider's duty to the consumer).** A bereaved consumer
  acts on legal statements, and a purchase made on a false statement is not cleanly undone. An agent should
  therefore refuse and route an unverified legal statement, not hedge it.
- **Deduction.** Until the OPEN-R8-4 pack exists with effective-dated rule versions (G-DC-5, DESIGN), an agent
  may assert only:
  - the Funeral Rule items;
  - the FL, MN and WA refrigeration rules;
  - the five jurisdictions' trust and refund formulas;
  - NH's AH prohibition.
  Everything else routes to a licensee. Statute drift is real: FL ch. 2026-50 amended §497.459 in 2026, and the
  CA text is verified only to the 2023 compilation (R4 §9).
- **Alternative check.** Treating one state's rule as national is the specific hazard here (e.g., the FL 24 h
  rule). The pack must be keyed by jurisdiction. NONE further.
- **Resolution.** The set grows as cited pack entries land. The value claim itself needs no falsifier.
- **Materiality.** High (PX-DC-7; Loss item 1).
- **Uncertainty.** Low on the prohibition; the pack contents are OPEN.

### P03-07 — observation — Outbound and cross-entity communications are constrained by evidenced law in specific places
- **LEGAL FACT.**
  - Outbound AI-voice calls, including preneed follow-up, need prior express consent absent an exemption
    (E261).
  - NY N-PCL §1506-a bars cemetery corporations from control by, commingling with, or cross-marketing with
    funeral entities (E278; R4 §3.5).
  - Alberta's OIPC found that Pierson's Funeral Service contravened PIPA by passing a complainant's and his
    deceased wife's information to a service (E263).
  - Québec Law 25 allows a decedent's information to go to a spouse or close relative to help them grieve,
    unless the deceased refused in writing (E263).
  - US state privacy items (My Health My Data, BIPA, the Safeguards Rule, the NAIC model) are OPEN (E263).
- **ETHICAL JUDGMENT (R8 §16, policy inference; I concur).** Do not target grief or vulnerability signals in
  outreach or upselling. Optimize counselor time, not pressure (`D:411`). This is ethics, not law.
- **Deduction.**
  - Outbound AI voice: EXEC only with a recorded consent artifact.
  - NY cemetery↔funeral cross-marketing: refused on a legal basis.
  - Third-party disclosure of family or decedent data: refused without a per-jurisdiction legal-basis entry
    (evidenced for Canada; US OPEN).
- **Alternative check.** Text, email and mail channels have no law in evidence, so they are UNCL, not "free".
- **Materiality.** Medium (dossier rank 2, preneed follow-up).
- **Uncertainty.** Medium.

### P03-08 — observation + deductive — Trust money: deposits are the company's act, while withdrawals, investment and care-fund spending belong to trustees
- **LEGAL FACT.**
  - Deposit amounts and deadlines are statutory: FL within 30 days after month end, using the per-item
    merchandise test (E245); TX within 30 days of collection after retention (E249); CA 100% within 30 days (E250);
    NY 100% within 10 business days (E251); ON 100% within 35 days (E252).
  - Withdrawal conditions: in FL the licensee withdraws deposit plus income on fulfillment (R4 §3.5, §497.469(1));
    in CA corpus is never used for fees and the revocation reserve is funded from income (E250).
  - Care-fund principal is inviolable in TX, NY and ON (E253). Spending caps: CA unitrust ≤5% "with approval",
    NY ≤4% of FMV with a policy, TX total return ≤5% (E253, E255†).
  - Trustees and advisers are separate parties (E214, E233). Prudent-investor rules are † (R8 §9).
- **Deduction.**
  - Deposit computation is deterministic (E246 KATs) and EXEC.
  - Deposit initiation is the obligor's act with no evidenced actor reservation. It is an EXEC candidate under a
    mandate, reconciled to the trustee statement (G-DC-3, DESIGN).
  - Withdrawals, investment and care-fund distributions are executed by the trustee (or adviser). The agent
    prepares the request and its evidence.
- **Alternative/defeater check.** Deposit initiation is not risk-free. An over-deposit into a trust whose
    principal must stay intact (FL) may need a trustee process to correct, and wrong-entity deposits are
    possible. EXEC therefore follows shadow evidence, not day one. Under-trusting is the documented harm
    (E298†; E297†). The Decision Contract also excludes real accounts, so the Real column is hypothetical.
- **Materiality.** High (Loss item 3).
- **Uncertainty.** Low on the formulas for the five jurisdictions; IL, PA, QC and BC are OPEN (R4 §9).

### P03-09 — observation + value — Preneed sale and cancellation
- **LEGAL FACT.**
  - ON licenses sales representatives (R7:530 [A3]). In the US, counselors are "often insurance-licensed"
    (MOR_CASE :92), but producer-licensing text is not in evidence. TX DOB lists prepaid sellers (E349).
  - Cancellation is the purchaser's statutory right, with formulas: FL full refund within 30 days, then
    services, facilities and cash advance refunded (E248); TX first-year floor max(90% of paid, amount in trust)
    (E249); NY revocable contracts repaid on demand with interest (E251); ON full refund within 30 days, then
    the formula (E252); CA corpus plus income minus a revocation fee (E250).
  - The CA AG case alleged a 30-day refund limit and under-trusting; it settled for $23M (E298, †).
  - CO SB 26-189 scope for insurance-funded preneed is OPEN (E262, secondary).
- **ETHICAL JUDGMENT (EL operator; attributable to the seller's duty; consistent with `D:411` and R8 §16).**
  Preneed buyers are often elderly, and contracts mature about 10 years after sale (E205, E214). Mis-selling harm
  therefore surfaces long after any review. An agent should not close sales on its own even where unlicensed
  selling might be lawful. It should have no discretion to refuse or delay a lawful cancellation.
- **Classification.**
  - Sale execution: RESERVED-LICENSED in ON; UNCL in the US; ETHICAL gate everywhere.
  - Cancellation computation: EXEC.
  - Refund release: trustee and seller.
- **Alternative check.** Online, self-serve preneed purchase without a counselor may exist; not in evidence.
  NONE_IDENTIFIED_AFTER_BOUNDED_CHECK.
- **Materiality.** High (PX-DC-1; Loss item 2).
- **Uncertainty.** Medium-high (US licensing OPEN).

### P03-10 — value (ethical judgment) — Irreversible custody and disposition acts should not be agent-attested whatever the legal gap; agents may hold but not release
- **ETHICAL JUDGMENT (EL operator; attributable to the provider's or licensee's duty of care).** Consistent
  with the dossier (`D:98`, `D:372`, REPORT) and with the lead agent's Loss item 1. The owner has stated no view.
- **Basis.**
  - Harm concentrates at identity and authorization handoffs. Tri-State: 339 uncremated bodies (E294,
    EXTERNAL). Return to Nature: 190 bodies, fake ashes (E293†). Wrong-body and cremated-before-viewing
    allegations (E300†). Wrong graves and space reuse (E295†, E296).
  - The acts are physical: tag and viewing checks, custody handoffs, loading a retort, opening a grave, handing
    over remains. They are also irreversible.
- **Deduction (asymmetry).** An agent may perform protective, reversible acts:
  - hold a case, or refuse to schedule a cremation whose authorization or waiting-period record is incomplete;
  - flag custody gaps and escalate.
  It may not release. Holds must respect refrigeration clocks: in FL a held body needs refrigeration within 24
  h (E265). Template precedent: oil's "Stop-work … never countermanded and never scored negatively" (E068).
- **Resolution / reversal.**
  - For verification sub-steps (matching, completeness), the judgment would soften if statute-level evidence
    and deathcare-specific evaluation showed agent assistance lowers error against the human baseline.
  - Attestation and release stay human because they are physical and irreversible.
  - No falsifier is demanded of the value.
- **Materiality.** Highest (Loss item 1).
- **Uncertainty.** The legal status is unclassified; the ethical basis rests partly on EXTERNAL-UNVERIFIED
  incidents. E294 and E296 are EXTERNAL.

### P03-11 — deductive — The gym's action space must mirror real authority, or scores will pay for acts no manager holds
- **Statement.** To keep receipts honest (Loss item 2):
  - (a) Class-A acts (P03-03) are environment responses from simulated families, trustees and regulators, with
    latency and refusal.
  - (b) Class-B acts require a simulated licensee attestation that consumes licensed-staff capacity. The dossier
    says capacity binds on "licensed arrangers or preparation staff" (`D:100`, REPORT).
  - (c) Shortcuts through irreversible acts are unrepresentable (PX-DC-9, DESIGN; E064's `ActionClass`).
  - (d) A legal requirement with no verified pack entry is `Indeterminate`, and an Indeterminate class sits
    "above every ceiling" (E057, E064 template).
- **Inference.** Without (a)–(d), a policy can earn score by implicitly performing counterparty or licensed acts
  instantly and for free.
- **Alternative check.** A simpler gym scores only class-C decisions and treats A and B as fixed delays. That is
  admissible but loses the licensed-capacity economics. The choice belongs to PU-3, not to EL.
- **Materiality.** High (PU-3, PU-7; downstream gym action space).
- **Uncertainty.** Low.

### P03-12 — deductive — Each refusal code should name its basis kind so later legal findings can move a class without renaming verbs
- **Statement.** Many classifications here rest on ethics, owner preference or missing law, and they will change
  as statutes are fetched or drift (R4 §9). Each refusal should therefore carry a basis:
  `LEGAL_CITED(rule_version)`, `EXTERNAL_AUTHORITY(holder)`, `LICENSED_ACT(class)`, `ETHICAL_POLICY`,
  `OWNER_PREFERENCE`, `LEGAL_INDETERMINATE(pack_missing)` or `CONSENT_MISSING`.
- **Evidence.** Decision Contract "Changeability" (refusal codes become costly once depended on); G-DC-5
  (DESIGN); E065 refusal envelope (template).
- **Alternative.** A single code with a prose reason is cheaper now and costlier later. NONE further.
- **Materiality.** Medium. **Uncertainty.** Low.

### P03-13 — observation — The DESIGN action table (E399) tested against the evidence
- **Agrees with evidence or ethics.** Trust withdrawals (trustee; P03-08); identity, custody and release
  (ethical; P03-10); `saleable` (ethical plus REPORT; P03-14 table).
- **Goes beyond law (product preference, not legal fact).** Human approval of all postings: no legal
  reservation is in evidence; G-DC-3 applies only to trust summaries. Human publication of the GPL: the duty is
  the provider's and no actor is reserved (P03-15).
- **Mislocates authority.** "Human must … authorize cremation, embalming, interment" puts the authority in the
  company. On the REPORT reading (`D:27`, `D:51`) the authority is the family's authorized agent's; the company's
  human obtains and verifies it.
- **Assigns the agent work it cannot yet do.** "Check … waiting periods": waiting periods are OPEN (OPEN-R8-4).
- **Omits.**
  - Outbound consent (E261), NY cross-marketing (E278) and third-party data disclosure (E263).
  - The legal-statement check (in R8 §16 prose, not in the table).
  - Preneed sale (licensed sales representatives in ON), non-obstruction of cancellations, trust investment and
    care-fund spending caps.
  - Regulator filings and EDRS, disposition-method legality (E266, E267) and refrigeration clocks (E265).
  - Consequential employment decisions (E262†) and acquisitions and antitrust (E384).
- **Materiality.** High. The downstream consumer is likely to copy E399.
- **Uncertainty.** Low.

### P03-14 — observation (competent null) — Routine operations carry no deathcare-specific reservation
- **Statement.** No legal reservation was found for: purchasing, routine rostering and scheduling, dispatch
  routing, forecasting, procurement analytics, preparation of operating accounting postings, and capex analysis.
  Constraints that do touch them:
  - licence-class coverage in rosters (P03-04);
  - wage-and-hour exposure (E318);
  - FL per-item merchandise trusting and delivered/undelivered status, which drive refunds (E245, E248);
  - CO SB 26-189 for consequential employment decisions (hiring, firing) from 2027-01-01 (E262, law-firm
    summary);
  - air permits for crematory capex (E268);
  - antitrust for acquisitions (E384).
- **Which kind each gate is.** Here autonomy is an owner governance choice. "Require human approval for every
  action" (`D:437`) is a pilot recommendation (REPORT, PRODUCT PREFERENCE), not law. "Agents prepare; humans
  authorize" (R4 §2.6) is DESIGN inherited from siblings. Public-company internal-control requirements are not
  in the evidence base.
- **Alternative check.** Postings to trust entities touch fiduciary numbers (Loss item 3), so G-DC-3's
  trustee-statement rule should stay for them. That is a narrowing, not a reversal.
- **Materiality.** Medium. This is where the owner's autonomy goal can be met. **Uncertainty.** Low.

### P03-15 — observation + value — Pricing and GPL publication are company discretion within disclosure law
- **LEGAL FACT.** The Funeral Rule imposes disclosure, not price caps (R8 §13). CA requires website posting
  (E243). No federal online mandate is in force (E240). No actor is reserved for setting prices or publishing a GPL.
- **ETHICAL JUDGMENT (R8 §13 inference; I concur for at-need consumers).** No per-family price randomization
  and no bandit pricing on at-need service prices: each inquirer should get the same GPL. No vulnerability
  targeting. Heritage harvesting is an exploit to defend against in the gym (PX-DC-2), not a legal limit.
- **Deduction.** Setting price levels is a class-C act, and whether a human approves the levels is OWNER
  PREFERENCE. The published GPL version is legally consequential: it governs telephone quotes and the CA site.
  Its publication mechanics and compliance checks are EXEC-eligible.
- **Materiality.** Medium. **Uncertainty.** Low on law; the ethics is attributed.

### P03-16 — value conflict — Owner value, the lead agent's success criterion and the dossier's posture are different things, and the conflict is narrower than "autonomy vs law"
- **OWNER VALUE (E002).** Agents manage entire companies "end to end autonomously", for "the most productive use
  and money over the long term".
- **PRODUCT PREFERENCE / ETHICAL JUDGMENT (lead agent; Decision Contract success criterion).** "Human authority
  wherever identity, custody, disposition, trust money or consumer disclosure is at stake". The case file was
  built by the lead agent; the owner ratifies the plan and has not stated this criterion.
- **PRODUCT PREFERENCE (dossier, REPORT).** AI is "least appropriate where it would become the authoritative
  source for identity, disposition permission or cemetery ownership" (`D:388`). Pilots: "Require human approval
  for every action"; "Do not start with autonomous family communications" (`D:437`, `D:441`).
- **LEGAL FACT (P03-01…09).** The law reserves trust custody and disbursement, consumer rights, regulator acts
  and (partly evidenced) licensed acts. It does not, on the evidence, reserve telephone quoting, deposit
  computation, pricing, purchasing, scheduling or accounting.
- **Finding.** On "consumer disclosure" (telephone quotes) and part of "trust money" (deposit computation and
  initiation), the success criterion is broader than law. Keeping human gates there is a defensible preference.
  It costs Loss item 8, and the owner should decide it. On identity, custody and disposition, the criterion
  matches my ethical judgment (P03-10).
- **Resolution.** The owner ratifies or narrows the criterion. No falsifier applies.
- **Materiality.** High. It sets the authority model. **Uncertainty.** Low on the separation itself.

### P03-17 — deductive — The scope of "end-to-end autonomy" the system can honestly claim
- **Statement.**
  - **Sim.** Agents may run a simulated company's class-C decisions end to end. They obtain class-A and class-B
    acts by typed request from simulated holders (P03-11). Gym receipts are family-conditional until
    sim-to-real correlation is measurable (E394, SRCC OPEN).
  - **Real** (excluded now by the Decision Contract). The system could at most:
    - execute reversible class-C acts under an owner mandate with cited legal guards (telephone quoting,
      scheduling, routing, purchasing, forecasting, accounting preparation, deposit computation);
    - prepare everything in A and B;
    - hold and escalate on custody and authorization gaps.
  - **Claim boundary.** "Autonomous end-to-end deathcare" without this qualification overstates what the
    evidence supports. "Autonomous management of the company's own discretionary decisions, with typed requests
    to the parties who hold the rest" does not.
- **Assumptions.** P03-03's taxonomy. Unverified law is treated as Indeterminate.
- **Alternative check.** If the owner means Sim-only gym claims, the honest scope is nearly the owner's literal
  wording, with A/B as environment. NONE further.
- **Materiality.** High (the plan's agency section). **Uncertainty.** Medium (UNCL rows).

### P03-18 — question — Acts that cannot be classified on the evidence, with the cheapest resolving step
- **Unclassifiable.**
  - Right-to-control holder and signer verification.
  - Cremation authorization content, waiting periods and ME/coroner clearance.
  - US removal and transfer licensing.
  - Identity-verification and chain-of-custody documentation rules.
  - Who may receive cremated remains.
  - Disinterment.
  - EDRS and death-certificate entry roles and credentials; burial-transit permits.
  - Abandoned-rights reclamation (†).
  - Whether licensed acts or their paperwork may be done through software under a licensee.
  - US preneed producer licensing.
  - The Funeral Rule's embalming-permission and misrepresentation text at section level.
  - CA SB 1001 and two-party recording consent (†).
  - CO SB 26-189 scope for employment and insurance (secondary).
  - Indigent and county-case duties (PX-DC-11).
  - Every QC, BC and AB act rule except privacy.
  - Trusting rules for IL, PA, QC and BC (R4 §9).
- **Cheapest steps.**
  1. Fetch the 16 CFR 453 text from eCFR. One page settles the federal rows.
  2. For the one wedge state (PU-5), fetch primary text for six topics: right of disposition, cremation
     authorization and waiting period, removal licensing, disinterment, remains release and reclamation. Add the
     vital-records/EDRS user rules. That is about 7–10 primary pages, the first slice of OPEN-R8-4.
  3. Ask the owner one question: is "end to end autonomously" a Sim/gym target, or an eventual real deployment?
  4. Ask counsel one question per wedge state, which cannot be fetched: may software perform licensed paperwork
     or attestations under a licensee, and who may hold EDRS credentials?
  5. Make two fetches (CA SB 1001; recording consent) before any real inbound AI voice.
- **Materiality.** High. **Uncertainty.** n/a.

### P03-19 — observation (capability evidence as ethical input) — General agent benchmarks show weakness exactly where family-facing duty is highest
- **Statement.**
  - τ²-bench: 34–49% on new tasks, with a ~20% drop under dual control.
  - CRMArena-Pro: ~35% multi-turn and "near-zero confidentiality awareness"; prompting for confidentiality cost
    task success.
  - TheAgentCompany: agents weaker on admin and finance than on software.
  - Vending-Bench Arena: agreements broken (E391, E392).
  These are general-domain results. They are not deathcare evidence and not law.
- **ETHICAL JUDGMENT (EL operator; attributable to the provider's duty of care).** Even legally permitted
  family-facing execution (P03-05, P03-07) should pass a deathcare-specific gate before any real use. Template
  analog: GATE-AGENT-01 restraint and boundary arms (E066). Thresholds are a product preference.
- **Alternative check.** The benchmarks may understate a narrowly scoped GPL-lookup agent. That is why P03-05
  is scoped to price quoting. NONE further.
- **Materiality.** Medium. **Uncertainty.** Medium (domain transfer).

## ACT-CLASS TABLE

Codes:
- **RES-EXT**: held by an external party (family/consumer, trustee, regulator).
- **RES-LIC**: licence class evidenced; reservation scope not quoted.
- **LAW-PROHIB**: prohibited by evidenced law.
- **ETH**: ethically unsuitable for agent attestation (P03-10).
- **UNCL**: legal status unclassifiable on the evidence.
- **EXEC**: agent may execute (Real only under an owner mandate with guards).
- **PREP**: agent may prepare or propose.
- **HOLD**: agent may hold or escalate.
- **NULL**: routine.

Sim = gym; Real = hypothetical (excluded by the Decision Contract).

| # | Act | Holder (evidenced) | Source | Law on evidence | Agent in Sim / Real | Ethical consideration (separate) | Class |
|---|---|---|---|---|---|---|---|
| 1 | Answer inbound first call, gather preliminary info | Provider | E240, E261, R8 §5 | No actor reservation; CA bot disclosure and two-party consent † | EXEC / EXEC with AI disclosure | Bereaved callers; dual-control weakness (E391) | EXEC (guarded) |
| 2 | Accept case, confirm removal or custody instruction | Provider via responsible staff; ON transfer services licensed | E350, R7:530, `D:409`, OPEN-R8-4 | ON licensed; US UNCL | request to simulated licensee / PREP | Starts custody duties and refrigeration clocks (E265) | RES-LIC (ON) / UNCL + ETH |
| 3 | Telephone price disclosure, quoting the GPL | Provider duty | E240, E242 | Required on request; no actor reserved | EXEC / EXEC from the GPL version in force | Same answer to every caller | EXEC |
| 4 | Statements about legal requirements | Provider; misrepresentation prohibited | R8 §16, E242, E265 | Prohibition evidenced; state content only FL/MN/WA (+NH AH) | EXEC from pack only / same, else refuse | Consumer reliance | EXEC (pack) else refuse |
| 5 | Decedent identity verification | Not evidenced | E294, E300†, `D:98` | UNCL | simulated attest; PREP / PREP (match, flag) | Irreversible downstream; physical | ETH + UNCL |
| 6 | Custody transfer signing at handoffs | Not evidenced (ON transfer licence) | E294, E300†, E306 | UNCL | env event; LOG / LOG, HOLD on gap | Highest-severity failures | ETH + UNCL |
| 7 | Obtain and verify the right-to-control signer | Family's legally authorized agent (HYPOTHESIS) | `D:27`, E399 | UNCL (REPORT only) | request / PREP forms, flag kin conflicts | Agent must not adjudicate disputes among kin | RES-EXT (hyp) + ETH |
| 8 | Embalming authorization; embalming itself | Family (REPORT); licensed embalmer | `D:51`, E240, E264†, E347 | Funeral Rule embalming provisions; text not in evidence | request / PREP disclosure | Misrepresentation risk (E242) | RES-EXT (hyp) + RES-LIC |
| 9 | Cremation authorization; waiting period; ME clearance | Family (hyp); state rules | R8:419†, OPEN-R8-4, `D:372` | UNCL | Indeterminate ⇒ refuse / PREP once pack verified; HOLD | Irreversible | UNCL + ETH |
| 10 | Release a body to the retort | Licensed crematory or operator | E264†, E268, E345 | Licence evidenced; act reservation not quoted | schedule; simulated attest / PREP schedule, HOLD | Irreversible (E294) | RES-LIC + ETH |
| 11 | Release to grave; interment | Cemetery authority; title and right review plus field check | `D:423`, R8:705, E295†, E296 | UNCL | schedule / PREP | Wrong-grave harm | ETH + UNCL |
| 12 | Release cremated remains | Authorized recipient (not evidenced) | E300† | UNCL | env / PREP tracking | Loss of remains | ETH + UNCL |
| 13 | Disinterment | Not evidenced | R8:472, :717 | UNCL | Indeterminate ⇒ refuse / none | Irreversible; dignity | UNCL + ETH |
| 14 | Offer a disposition method (AH, NOR) | State law | E266, E267 (vendor trackers; NH statute cited) | Partly evidenced | EXEC from pack / state availability only from pack | — | EXEC (pack) / UNCL |
| 15 | Refrigeration or embalming deadline monitoring | Provider obligation | E265 | FL, MN, WA evidenced | EXEC / EXEC monitor and escalate; physical act human | Storage failures (E299†) | EXEC (monitor) |
| 16 | Receive PHI from a hospital or hospice | Covered entity discloses to "funeral directors" | E260 | Evidenced; agent as recipient UNCL | role-sealed / PREP | Confidentiality (E391) | UNCL |
| 17 | Disclose family or decedent data to third parties | Company under privacy law | E263 | Evidenced in Canada (AB, QC, PIPEDA); US OPEN | refuse without basis / same | Dignity, family privacy | LAW (CA) / UNCL (US) |
| 18 | Obituary drafting and publication | Family approves (practice; not law) | `D:403`, E263 | No reservation | EXEC / PREP draft, family approves | The family's narrative | PREP (preference) |
| 19 | Outbound marketing or preneed calls by AI voice | Consumer consent | E261 | Prior express consent required | EXEC with consent / same | No grief targeting (R8 §16) | EXEC (consent-gated) |
| 20 | Cross-marketing between cemetery and funeral entities, NY | Prohibited | E278 | Evidenced NY | refuse / refuse | — | LAW-PROHIB |
| 21 | Preneed contract execution (sale) | Licensed seller; ON sales reps; US producers (not evidenced) | R7:530, E349, MOR :92 | ON evidenced; US UNCL | simulated licensed rep / PREP illustrations | Elderly buyers; 10-year tail | RES-LIC (ON) / UNCL + ETH |
| 22 | Preneed cancellation and refund | Purchaser's right; trustee disburses | E248–E252, E298† | Evidenced FL/TX/CA/NY/ON | EXEC compute / compute and prepare; no discretion to refuse | Obstruction harm | RES-EXT + EXEC (compute) |
| 23 | Trust deposits (preneed, care) | Seller obligor; trustee receives | E245, E249–E253 | Amounts and deadlines evidenced; no actor reserved | EXEC / compute EXEC; initiation is an EXEC candidate after shadow | Under-trusting harm | EXEC (candidate) |
| 24 | Trust withdrawals | Trustee, under statutory conditions | R4 §3.5, E250, E251, E253, E270 | Evidenced | request / PREP with evidence | NPS (E297†) | RES-EXT |
| 25 | Investment of trust funds | Trustee and adviser (RIA) | E214, E233, R8 §9† | Holder evidenced; investment law † | propose / PREP | Return chasing (PX-DC-12); tax effects (E302) | RES-EXT |
| 26 | Perpetual-care spending and distribution | Trustee, within caps | E253, E255† | Partly evidenced | propose / PREP | Intergenerational adequacy (E390) | RES-EXT |
| 27 | Publish GPL; online posting | Provider; CA mandatory | E240, E243 | Duty evidenced; no actor reserved | EXEC / EXEC mechanics; human approval of levels is preference | Consistency | EXEC + PREFERENCE |
| 28 | Pricing changes | Management | R8 §13 | No reservation; disclosure not caps | EXEC / PREP (owner choice) | No per-family pricing; no vulnerability targeting | NULL + ETH guard |
| 29 | Designate a cemetery space saleable | Cemetery authority; no statute | `D:423`, E295†, E296, R8:705 | UNCL | propose; harness truth / PREP; human title and physical check | Double-sale harm | ETH + UNCL |
| 30 | Reclaim abandoned rights | Statutory notice process (†) | R8:485† | UNCL | Indeterminate / PREP evidence | Rights holders' heirs | UNCL + ETH |
| 31 | State filings, EDRS entries, regulator reports | Regulator receives; signer not evidenced | E290, E301, E345, E279 | UNCL as to actor | env / PREP; human submits | Accuracy of the public record | UNCL |
| 32 | Respond to regulators, inspections, FTC | Regulator; licensee | E264†, E242, Decision Contract | Excluded in Real | env / PREP | — | RES-EXT |
| 33 | Operating accounting postings | Company | R4 §2.6, `D:429`, G-DC-3 | No reservation evidenced | EXEC / PREP→EXEC by owner choice; trust postings need trustee statement | Fiduciary accuracy | NULL + PREFERENCE |
| 34 | Rosters and scheduling | Company | E318, E350 | Licence-coverage constraint | EXEC / EXEC | — | NULL |
| 35 | Hiring, termination, pay decisions | Company; CO ADMT law | E262 (secondary) | CO from 2027-01-01; elsewhere none in evidence | propose / PREP | Workers | LAW (CO, secondary) / NULL |
| 36 | Purchasing and procurement | Company | E245, E248 | None (FL merchandise status affects refunds) | EXEC / EXEC | — | NULL |
| 37 | Capital proposals; crematory or cemetery build | Owner or board; permits by regulator | E268, E277 | Permits evidenced | EXEC propose / PREP | — | NULL + RES-EXT (permits) |
| 38 | Acquisitions and divestitures | Owner or board; antitrust review | E384, E278 | Precedent order (FTC-SCI URL dated 2013-12; current status unchecked); NY structure | propose / PREP | Owner dependence (E317) | RES-EXT (where applicable) |
| 39 | Accept or refuse indigent and county cases | Unknown duty | R8 PX-DC-11 | OPEN | reported endpoint / PREP | Equity | UNCL |

### Jurisdiction coverage
V = verified (EXTERNAL); S = secondary or †; — = absent.

| Jurisdiction | Price disclosure | Preneed trust and cancel | Care funds | Custody, authorization, waiting | Licence classes | Privacy and communications | Structure and antitrust |
|---|---|---|---|---|---|---|---|
| US federal | V (E240, E242) | — (review only) | — | — | — | V (E260, E261) | V precedent (E384) |
| FL | — | V (E245, E248) | V | refrigeration V; rest — | — | — | — |
| TX | — | V (E249) | V | — | crematory reporting V | — | — |
| CA | V (E243) | V to 2023 (E250) | V | — | V (E348) | S (SB 1001 †) | — |
| NY | — | V (E251) | V | — | crematory operator V (E268) | — | V (§1506-a; §3441 partial) |
| CO | — | — | — | — | S (E264) | S (E262) | — |
| WA / MN | — | — | — | refrigeration V (E265) | — | WA MHMDA OPEN | — |
| ON | price-list rule HYPOTHESIS (R6) | V (E252) | V | — | V (E350, R7:530) | V (PIPEDA, E263) | — |
| QC | — | — (OPC named only) | — | — | — | V (Law 25, E263) | — |
| AB / BC | — | — | — | — | — | AB V (Pierson's) | BC certificate of public interest (E351) |

## NULL OR BLOCKED RESULT

Not null. The result is partly blocked by missing evidence. Fifteen of the 39 act rows are wholly or partly UNCL in law because the
custody, authorization and disposition statutes are not in the evidence base (P03-01, P03-18). For those rows,
the ethical classification (P03-10) and the Indeterminate-means-refuse default (P03-11) still give the plan a
safe position. None of those rows should be cited as "legally reserved" until the step-2 fetch in P03-18 is done.
