<!-- PA-ABCDG: lead appendices A, B, C, D and G of COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md.
     Sources: PLAN_SPINE.md; LEAD_RULINGS.md (L1-L7); brenner/analyses/ADJ_lead_X1-X7.md; brenner/analyses/B1-B7
     passes and X1-X7 cross-exams; brenner/distillations/{disagreement_register,meta_synthesis}.md;
     idea_wizard/IDEA_WIZARD_30_5_15.md; MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md; MOR_CLAIMS.jsonl;
     MOR_CASE.md (E rows); plan parts P01, P2, P3A, P3B, P3C, P4, P5A, P5B. Regenerate at integration:
       python3 -I planning/plan_parts/tools/adr_index.py          (A.3)
       python3 -I planning/plan_parts/tools/alias_map.py          (A.4; --check lists flags and live uses)
       python3 -I planning/plan_parts/tools/appD_checks.py        (D arithmetic)
       python3 -I planning/plan_parts/tools/appendix_ids.py       (every cited ID exists in a source)
     This part mints no new IDs. -->

## Appendix A. Brenner register

How to read it. Section numbers follow spine §S8. Verdict codes: **S** survive, **S\*** survive amended, **DG**
downgrade, **K** kill, **pR** partial resurrect. Cross-exam codes: **U** uphold, **A** amend, **D** downgrade,
**K** kill. "Final" is the lead's adjudicated status (ADJ_lead_X1-X7 §4) and where the surviving content landed.

### A.1 Hypothesis register

**Question of record (H-000).** Claim: (i) reserved acts are unrepresentable as agent actions and appear only as
typed human-gated effects; (ii) sealed worlds with harness-owned terminal value across a misspecification family;
(iii) forecasts registered before resolution. Mechanism as written: agents get end-to-end authority over
everything reversible and commercial, "which is where most efficiency lives". Final: clause (i) as read (the
autonomy-efficiency reading) **DG** (ADJ-1), unrepresentability kept (ADJ-2, INV-P8); (ii) and (iii) **S**.
Falsifiers: > half of FS-1 oracle value needs reserved acts; a widened truth family; no forecast resolvable within
12 months. Lands in §1.2-§1.3 and DECIDE-GYM-VALUE-01.

Passes and their cross-exams: B1 substrate (X2), B2 world model (X7), B3 gym (X1), B4 coordination (X3), B5 wedge
and data (X4), B6 law and money (X5), B7 agency (X6).

| ID | Bead | Claim | Pass | X | Final: landing | § |
|---|---|---|---|---|---|---|
| H-B1-A | bb-45e | Copy mining's substrate posture | DG | X2 U | DG: pattern; =0.6.2 in ingest, MCP | §29.2-29.3 |
| H-B1-B | bb-d7b | One =0.7.0 in runtime; Cx-free | S\* | X2 A | S\*: ≤ 512 MiB to M1; authd, sealer | §29, §30 |
| H-B1-C | bb-e5x | Every capability a pinned binary | DG | X2 U | DG: airlocks for runtime tools | §29.7 |
| H-B1-D | bb-27x | Adopt the runtime late | K | X2 U | K: GATE-AS-RUN-01 runs it at M0 | §29.3 |
| H-B1-E | bb-x90 | Lift FrankenSim; nothing upstream | K | X2 U | K: Lift + Data + binary | §31.2 |
| H-B1-F | bb-pb3 | Upstream cards; twins downstream | S\* | X2 A | S\* (ADJ-11): surfaces ≤ Estimated | §31 |
| H-B1-G | bb-quq | FrankenSim hosts physics program | DG | X2 A | DG: graduation-only physics | §31.11 |
| H-B1-H | bb-8s9 | FA the sole book, by subprocess | S\* | X2 A | S\* (ADJ-4): 4 US + 1 CAD books | §25, §33 |
| H-B1-I | bb-x5e | Build our own general ledger | K | X2 U | K: never a GL; outbox if FA fails | §33.2 |
| H-B1-J | bb-jgp | Accounting as compiled projection | S\* | X2 A | S\* (ADJ-5): SimFold no edge to S | §25 |
| H-B2-A | bb-xwj | Rename the sibling world model | DG | X7 U | DG: epistemic substrate only | §7, §9 |
| H-B2-B | bb-2zj | National agent-based model | DG | X7 U | DG: events only in focal worlds | §13.2, §14.3 |
| H-B2-C | bb-mra | Aggregate stock-flow only | DG | X7 U | DG: the national demand layer | §14.2 |
| H-B2-D | bb-l2o | Ledger-first twin | S\* | X7 A | S\*: key split, dual TagDigest | §9, §12, §15 |
| H-B2-E | bb-71w | Coarse field + focal worlds | S\* | X7 A | S\* (favoured); GATE-SPAWN-01 | §13, §14 |
| H-B2-F | bb-rfa | Numeric attributes everywhere | K | X7 U | K: KILL-ATLAS-1 | §13.2, §32.2 |
| H-B3-A | bb-t73 | Copy the forestry gym | K | X1 U | K; machinery reused (24 U, 8 Ad) | §26.2 |
| H-B3-B | bb-sd7 | VecEnv step API as the interface | K | X1 U | K interface; kernel survives | §26.2 |
| H-B3-C | bb-rap | Evidence purchase is the unit | DG | X1 U | DG: action class vs hold/verify | §18.2, §26.2 |
| H-B3-D | bb-qmq | Forecast registration is the gym | K | X1 A | K as gym; lane per resolver | §10, §14.2 |
| H-B3-E | bb-w7z | Resolution-time class receipts | S\* | X1 D | DG: joint-support receipts (D10) | §26.2-26.3 |
| H-B3-F | bb-si8 | Run-off + going-concern marks | S\* | X1 A | S\*: H-state oracle; KA-DC-25 | §19.8, §26.2 |
| H-B3-G | bb-gre | Sealed human-gate service | S | X1 A | S\*: personas in the sealer | §15.2, §26.7 |
| H-B3-S | bb-osn | Sequential, partially observed | S | X1 A | S\*: world-dependent; P1 fixes | §1.3, §26.2 |
| H-B4-A | bb-pp4 | Independent site plans suffice | K | X3 A | pR as A′: register, cost rule | §16.2-16.3 |
| H-B4-B | bb-j56 | One national stochastic optimizer | DG | X3 U | DG: enterprise proposals only | §16.2, §23.2 |
| H-B4-C | bb-ks7 | Rolling subproblems, reservations | S\* | X3 D | DG: challenger lane (G03, G06) | §16.2, §16.13 |
| H-B4-D | bb-n35 | Buy evidence; keep options open | S\* | X3 U+A | S\* (low): trade-reason audit | §16.2, §23.2 |
| H-B5-A | bb-9ul | Issuer mirror first as the wedge | K | X4 U | K as wedge; M0 KAT mirror | §32.2, §23.2 |
| H-B5-B | bb-pun | National graph first | DG | X4 U | DG; tabular skeleton M0-M1 | §13.3, §32.2 |
| H-B5-C | bb-cgj | Full flagship gym in M0-M1 | K | X4 A | pR: FS-1 family at 8 homes | §5, §39 |
| H-B5-D | bb-ip1 | Single-facility kernel first | DG | X4 U | DG: KA core KA-DC-1…3 | §16.7, §26 |
| H-B5-E | bb-ism | Dual-spine wedge | S\* | X4 A | S\*, low-medium (A-1…A-13) | §5, §32, §39 |
| H-B6-A | bb-s4l | Rename the template's law layer | DG | X5 U | DG | §24.2 |
| H-B6-B | bb-w3g | Rules-as-code compliance engine | K | X5 U | K: L1/L2/L3 instead | §24.2 |
| H-B6-C | bb-zpc | FA as the obligation register | DG | X5 U+A | DG: the money lane only | §24.2, §25 |
| H-B6-D | bb-y81 | Level-split law | S\* | X5 U+A | S\*: verifier at M0; 2.5% verified | §24 |
| H-B6-E | bb-r12 | Runtime LLM legal oracle | K | X5 U | K; extended to consumer text | §17.2, §24.2 |
| H-B7-A | bb-kwd | Forestry agency by renaming | DG | X6 U | DG | §27.2, §28 |
| H-B7-B | bb-yx1 | Resolution-time boundary alone | DG | X6 U | DG | §27.2 |
| H-B7-C | bb-pf3 | Full real autonomy | K/S | X6 U | K in Real; S in Sim | §1.3, §27.2 |
| H-B7-D | bb-2zm | Reservation lattice | S\* | X6 A | S\*: one registry (ADJ-2) | §15.2, §27.7, App. J |
| H-B7-E | bb-aej | Decomposable delegated chain | DG | X6 A | DG amended | §27.2, §27.9 |
| H-B7-F | bb-4go | Hold always, never release | S\* | X6 K | partial K (ADJ-3); G-OBJECTION | §15.3, §27.8 |

Final tally over the 44 pass hypotheses: 17 DG, 13 S\*, 10 K, 2 pR (H-B4-A as A′, H-B5-C as the FS-1 family),
H-B7-C K in Real and S in Sim, H-B7-F partial K.

### A.2 Adjudications, disagreements and the meta-synthesis answer

Premises verified before ruling (ADJ §0): P1 FA has one functional currency per book; P2 FrankenSim's `system`
lacks cooling-coil components; P3 the surrogate compile covers two scenes; P4 the `fs-math` lift needs `payne.rs`
and `eft.rs`; P5 StatCan 13-10-0768 is a monthly batch; P6 retort overflow 0.5-46.1 cases/yr; P7 toy latency
×0.5 −$34,585/yr, ×2 +$67,530, ratio 0.84; P8 trade fee $350 (E281, E283), B4's $420 unsourced; P9 Ontario
§53(2) UNVERIFIABLE [U]; P10 TCPA prior express written consent.

- **ADJ-1 Value thesis.** Three tiers: operations coordination (< 1% of cluster revenue, built first for safety
  and machinery), the gate boundary (same order, toy), enterprise and obligation decisions (largest dollars,
  scored on S across families, delivered as proposals); ≈ 8% of SCI EBITDA central, 1.6-24% (C044 H). H-000 (i)
  as read DG; if reserved-content acts carry ≥ 50% of oracle value the framing is "copilot + operations
  autonomy"; BET-B7-2/BET-B6-3 re-register at M2. → §1.2-§1.3.
- **ADJ-2 One reserved-act registry**, `registries/reserved_acts.toml`, imported by reference (B2's, B4's and B5's
  lists struck): acceptance, identity, custody hand-off, authorizations, releases, interment, disinterment,
  price-list publication, `saleable`, preneed execution, refunds, trust money, escheat, posting approval, EDRS,
  regulator responses, overrides, board capital; consent capture joins the union (L4). Missing row ⇒
  Indeterminate ⇒ reserved. → §1.4, §24.3, §27.7 (28 rows), App. J.
- **ADJ-3 Holds** (X6 KILL of H-B7-F amended to partial). Standing agent blocks withdrawn; kept: typed kernel
  interlocks, advisories with delay cost (C113), self-withdrawal; held cases count against cooler capacity.
  → §15.3 ADR-CUST-05, §15.5 G-HOLD.
- **ADJ-4 Trust topology.** Obligations per cemetery always; FA entities follow the instrument; "never pooled" is
  a fail-closed default, not law; Canada its own book; B1's 216-entity book killed; FS-3 = 4 US books (≤ 192
  codes + ≥ 64 spares) + 1 CAD, 658-695 entities; master trust + `fund` + C4 a test configuration; UA-FA-02 P0;
  `fdcare1:` frozen before M3. → §20.3, §25.3, §33.3.
- **ADJ-5 Score vs books.** S on pre-tax cash plus a tax-method object; SimFold zero edge to S;
  GATE-ACCT-INVAR-01 over 11 policy objects (B1's 10 corrected); covenant fixed in the world (C077). → §25.3, §26.
- **ADJ-6 Wedge.** One FS-1 family: 8 homes, 2 cemeteries (one mausoleum phase), 1 crematory with 2 retorts +
  trade, 1 care centre; axes: legal pack {TX primary, FL with refunds Indeterminate after ch. 2026-50, a
  100%-trust member}, cooler hold, persona, trade fee ($350), homes [8, 15]; TX Synthetic until verified. → §5,
  §39, ADR-PROG-10.
- **ADJ-7 No outcome-dependent exits.** Milestones exit on machinery; agent-vs-baseline and forecast skill are
  DECIDE records (DECIDE-GYM-01, DECIDE-DEMAND-01). → §1.4 ADR-PROG-09, §14.8, §26.18, §36.
- **ADJ-8 Data clocks.** StatCan 13-10-0768 a monthly batch with `Stale` (revisions in 13-10-0783); the WONDER
  county × month TSV is the US clock; M0-week-1 snapshots a TARGET; power AR(1)-deflated; at ≈ 31 cases/week
  demand skill is a realism check. → §10.3-§10.5, §14.3, §32.3.
- **ADJ-9 Verifier at M0.** Verified needs curator ≠ verifier (INV-LAW-3); with no named verifier everything stays
  Synthetic/Assumed and Sim (GATE-LAW-VERIFIER-00; OPEN-OWNER-LAW-1). → §24.3, §24.8.
- **ADJ-10 Consumer speech.** Template ids + typed slots; `price(gpl_version, item_id)`; LLM text to staff only;
  no relationship-to-interred price attribute; outbound AI voice needs prior express written consent; no grief
  targeting, no voice cloning. → §17.3.
- **ADJ-11 Physics.** WS-COOLER killed, cooling modelled downstream; UA-FSIM-25a/25b; WS-RETORT-SHELL ±3.33 pp;
  the lift adds `payne.rs`, `eft.rs`, not `fs_obs` tests; graduation at ≥ 2% of FS-1 cost or binding safety;
  B1's 0.28-0.47% is a revenue share. → §16.3, §31.3.
- **ADJ-12 Twin phasing.** M0-M1 tabular T0/T1 skeleton + Day-1 snapshotter; OSRM at M2+, never an exit gate;
  M2+ registry graph with knowledge states; IL IDFPR ODbL, THC T1, raw FGDL T2; opaque joins; OSM/NRN and CMAs
  for Canada; FS-3 memory 26.45 GiB at W = 64. → §13.3, §32.3.
- **ADJ-13 Crates.** ≤ 12 main crates through M1; separate authd and sealer; `fdcare-law` at M0; FA bridge a
  module of `fdcare-bridge`; `fdcare-decide` and `fdcare-demand` by ADR at M2. → §30.3-§30.4.
- **ADJ-14 Names.** `fdcare-` prefix; `FDCARE-REF-nnn` in one registry; B6's 301 renumbered 340; one golden list
  of 12 hard-false flags. → §11.3-§11.4.

**Disagreement register (D1-D11).**

| D | Issue | Disposition | Lands |
|---|---|---|---|
| D1 | Trade-fee scale | 0.745 (205/275) on delta levers; 0.833 (350/420) on totals | §16.3 ADR-OPS-03 |
| D2 | When to settle the value split | DECIDE-GYM-VALUE-01: diagnostic at M1, decision at M2 | §1.3 |
| D3 | Trust topology | ADJ-4 stands; per-book packing witness, GATE-FA-TOPO-01 (OPEN-TRUST-8) | §20.9, §33.10 |
| D4 | Pooled care instruments | Verifier reads by M0 week 2 (OPEN-TRUST-1); per cemetery | §20.9 |
| D5 | Objections | G-OBJECTION interlock blocks release, no clock expiry | §3.2, §15.3, §15.5 |
| D6 | TTL soft holds | DECIDE-CUST-01 (M1): admit only if false releases −50%, 0 breaches, ≤ 0.5% blocking | §15.8 |
| D7 | Scoring advisories | Precision, delay cost, displaced review minutes, cross-case breach | §15.3, §26 |
| D8 | Legal packs in the M1 DES | TX + 100%-trust in DES at M1; FL as KATs/sign tests, DES at M2 | §19.3 ADR-PN-09 |
| D9 | Workbench | M2 base deliverable; adaptive policies must beat it (LB ≥ $25k/cluster-yr) | §1.3, §2 BET-3 |
| D10 | Class receipts | Carry joint-stress support (ADR-GYM-10) | §26.3 |
| D11 | Gate-latency value | DECIDE-GYM-GATE-01 (M1); BET-GYM-2 holds if effect ≥ 0.5× control | §1.3, §26.18 |

The register's own IDs for D3, D4 and D6 are aliases now (A.4). The 0.84 ratio is toy-conditional (premise P7)
until DECIDE-GYM-GATE-01 reads BET-GYM-2 on the real kernel (P4 §26.7).
Pairwise coverage: cc↔cod D1, D2, D11; cc↔agy D3, D6, D8; cod↔agy D4, D9; all three D5, D7, D10.

**Meta-synthesis answer to Q-001** (distillations/meta_synthesis.md). (1) The paradox resolves, but not as full
autonomy: agents run every unreserved act in Sim, prepare every reserved act as an evidence packet and propose
enterprise decisions that humans ratify; the value split is a diagnostic at M1 and a decision at M2. (2) Value:
operations < 1% of cluster revenue; the gate boundary the same order (toy); enterprise and obligation decisions
the largest, scored only on S; ≈ 8% of SCI EBITDA central; "massive" belongs to consolidation (C044). (3)
Architecture: registers with sealed truth and a Discrepancy stock; one registry with law, authority and Sim views;
interlocks incl. G-OBJECTION and advisories; A′; L1/L2/L3 with curator ≠ verifier; template-only speech; FA the
Shadow/Real book from M3; one asupersync 0.7.0 runtime; FrankenSim as data, lifts and a binary. (4) Build order
M0 spine to M4 FS-3 (§39). (5) Overturned by: reserved-content acts ≥ 50% of oracle value; the obligation mark
failing its oracle; no verifier; FA failing admission at M3 (outbox, never a GL). Method lessons: a parallel MOR
audit corrected the same seams independently; same-pane corroboration counts as one source (Ontario §53(2)).

### A.3 ADR index

<!-- Generated by `python3 -I planning/plan_parts/tools/adr_index.py`: it reads each part's section-register block,
     dedupes, sorts by area then number, and trims a decision to keep rows ≤ 118 columns (the part's register
     keeps the full text). Re-run and paste after any part changes its ADR rows. -->

| ADR | Decision | Section |
|---|---|---|
| ADR-ACCT-01 | Compile events to intents and keep score independent | §25.3 |
| ADR-ACCT-02 | Map real instruments; whole jurisdictions; packing witness; BookPlan.basis, CAD IFRS default | §25.3 |
| ADR-ACCT-03 | Freeze the fdcare1: key; principal-scoped reconcile; reviewed generations only | §25.3 |
| ADR-ASSET-01 | Record usage and maintenance on component clocks | §21.3 |
| ADR-ASSET-02 | Project asset readiness to the shared reservation calendar | §21.3 |
| ADR-ASSET-03 | Compare lifecycle strategies on matched outage paths | §21.3 |
| ADR-ATLAS-01 | Registry graph; every attribute a Claim with a knowledge state | §13.3 |
| ADR-ATLAS-02 | M0 tabular skeleton in fdcare-ingest; routing and full graph M2+; never an exit gate | §13.3 |
| ADR-ATLAS-03 | Two routing lanes (O: OSRM/OSM in ODbL store; T: TIGER, US only), never mixed | §13.3 |
| ADR-ATLAS-04 | Opaque SiteId/OriginId joins; AssetbaseCore and AssetbaseOdbl stores; no osm_id in core | §13.3 |
| ADR-ATLAS-05 | CatchmentDef (soft, hashed) distinct from MarketDef; no competition-law claim | §13.3 |
| ADR-AUTH-01 | Four worlds; Real closed | §27.3 |
| ADR-AUTH-02 | Two effect families; AgentEffects release only after positive unreserved classification | §27.3 |
| ADR-AUTH-03 | One reserved-act registry; missing row ⇒ Indeterminate ⇒ reserved; UNCL never cited as legal | §27.3 |
| ADR-AUTH-04 | HumanActs single-use, bound to one packet digest and occurrence; typed phase records | §27.3 |
| ADR-AUTH-05 | Interlocks, advisories and self-withdraw replace holds; advisories scored on D7's terms | §27.3 |
| ADR-AUTH-06 | Mandates are first-party macaroons only; ≤ 64 caveats, depth ≤ 6 | §27.3 |
| ADR-AUTH-07 | Eligibility is a conjunction; resolution time necessary, not sufficient | §27.3 |
| ADR-AUTH-08 | Accountability exact in role, joint in value; cents by variance tree | §27.3 |
| ADR-AUTH-09 | Consumer speech: template ids, typed slots, kernel-minted ConsumerDelivery; LLM text to sta… | §27.3 |
| ADR-AUTH-10 | Proof appended before scoring | §27.3 |
| ADR-AUTH-11 | Field rules: two legs per transfer, EDRS cutover times, imports stage candidates only | §27.3 |
| ADR-AUTH-12 | Kept 3xx codes; 300–349 sub-families registered as code sets | §27.3 |
| ADR-CAP-01 | Use versioned decision cards and one independent checker | §23.3 |
| ADR-CAP-02 | Consolidate incremental cash and preserve scoped restrictions | §23.3 |
| ADR-CAP-03 | Compare staged alternatives and matched service floors | §23.3 |
| ADR-CAP-04 | Model paid diligence and transfer obligations at close | §23.3 |
| ADR-CLAIM-01 | Lift fmine-claim's algebra files; re-pattern Claim, supports and UuTerm | §7.3 |
| ADR-CLAIM-02 | Four measurand families: World, Contract, Counterfactual, Requirement | §7.3 |
| ADR-CLAIM-03 | Absence class A0–A4 on every negative statement; A2 decays | §7.3 |
| ADR-CLAIM-04 | Exactly one UU term per decision-facing claim; no money in a UU term | §7.3 |
| ADR-CLAIM-05 | Agent/LLM/fuzzy output is an Assertion until adopted or reconciled; adoption is history only | §7.3 |
| ADR-CLAIM-06 | Layered epistemic stack L0–L7, not one posterior | §7.3 |
| ADR-CLAIM-07 | Requirement claims tri-state in Sim (sealed checker only), evidence states in Shadow/Real | §7.3 |
| ADR-CUST-01 | Authorization, performance and observation are separate records | §15.3 |
| ADR-CUST-02 | Bilateral legs, dual TagDigest; missing countersign → CustodyUnknown (127) to DiscrepancyCl… | §15.3 |
| ADR-CUST-03 | TenantDecedentKey vs sealer WorldDecedentKey; TransferReceipt across operators | §15.3 |
| ADR-CUST-04 | Clocks are law-pack rows as P2 LegalClocks; unverified rows Sim default, else Indeterminate | §15.3 |
| ADR-CUST-05 | Holds: typed interlocks (objection never expires, D5), advisories (D7), self-withdrawal | §15.3 |
| ADR-CUST-06 | Safety as hazard integral with non-inferiority margin; never priced | §15.3 |
| ADR-CUST-07 | Degraded modes for EDRS and authd outages; device-chained late legs | §15.3 |
| ADR-CUST-08 | Workload denominators from one versioned case trace | §15.3 |
| ADR-DATA-01 | Five licence/privacy lanes, opaque-ID Core/Odbl split; THC 4.14 internal-only L-CORE | §32.3 |
| ADR-DATA-02 | Day-1 snapshotter, per-domain clocks; WONDER wedge counties, quarter fallback; terms drift | §32.3 |
| ADR-DATA-03 | Phased national atlas, 857.6 M-pair M2+ routing budget, CA roads, and ignorance map | §32.3 |
| ADR-DATA-04 | Issuer-neutral SEC EDGAR EX-99.1 mirror with fixed comparable_base_year | §32.3 |
| ADR-DATA-05 | Access etiquette, pre-persistence PII stripping, entity resolution, and geo crosswalks | §32.3 |
| ADR-DEMAND-01 | County/CD × age × sex × month support; basis tagged; no stored BG cube | §14.3 |
| ADR-DEMAND-02 | In-house US cohort-component; StatCan CD projections as Transferred prior | §14.3 |
| ADR-DEMAND-03 | Hierarchical NB mortality; baselines BL-D0/D1/D2/D-RW; COVID shock mask; loser ships base… | §14.3 |
| ADR-DEMAND-04 | Data clocks: operator-exported WONDER TSV snapshots; StatCan monthly lane with Stale | §14.3 |
| ADR-DEMAND-05 | Suppressed cells stored [0, 9], never published | §14.3 |
| ADR-DEMAND-06 | Nested disposition choice; matured-preneed election from contract register | §14.3 |
| ADR-DEMAND-07 | Huff → nested logit share with heritage and constant outside option; cluster support | §14.3 |
| ADR-DEMAND-08 | spawn() in fdcare-world::demand; truth sealed; residence-to-occurrence map; crate by ADR… | §14.3 |
| ADR-DET-01 | Four determinism classes with deathcare assignments | §12.3 |
| ADR-DET-02 | Philox4x32-10 draws keyed by logical identity; exogenous and endogenous domains | §12.3 |
| ADR-FA-01 | FA only by subprocess, CLI first; fad by ADR | §33.3 |
| ADR-FA-02 | one pinned FA build moved only by a drift record | §33.3 |
| ADR-FA-03 | idempotency keys fdcare1:, drafted at M2 entry, frozen before the first M3 post | §33.3 |
| ADR-FA-04 | entities follow the instrument; one currency and basis per book; 4 US + 1 CAD (IFRS) by witne… | §33.3 |
| ADR-FA-05 | one summary per (book, entity, family, month) | §33.3 |
| ADR-FA-06 | evidence triple and PostingApproved (controller or trustee role by book; one per manifest) fi… | §33.3 |
| ADR-FA-07 | FA exits translated at the bridge; exit 6 split by refusal id; unknowns reconciled by key | §33.3 |
| ADR-FA-08 | the bridge expresses only allowlisted FA commands (fa_verbs.toml); no raw argv | §33.3 |
| ADR-FCST-01 | One registry; frozen slot schedule and one primary per author; shared information anchor | §10.3 |
| ADR-FCST-02 | Strict vs Availability registration rules, worded differently | §10.3 |
| ADR-FCST-03 | Resolution from our first-capture tape snapshot; revisions restated | §10.3 |
| ADR-FCST-04 | Registered bounded e-process for real-world skill; fixed-n for the gym; never both | §10.3 |
| ADR-FCST-05 | n_eff in release epochs, ρ- and AR(1)-deflated, plans power; the e-process tests | §10.3 |
| ADR-FCST-06 | Gym classes pruned only prospectively; pruning is a family revision | §10.3 |
| ADR-FCST-07 | Outside Sim the exact batch body is witnessed before its resolver cutoff | §10.3 |
| ADR-FSIM-01 | upstream only physical card data plus oracle tests, as UNCOMPILED patches | §31.3 |
| ADR-FSIM-02 | data-consume seed-v1/kitchen-v1 at a pinned commit | §31.3 |
| ADR-FSIM-03 | biological/fitted/recipe cards downstream; legal thresholds never cards | §31.3 |
| ADR-FSIM-04 | body cooling and cooler load are a downstream model in fdcare-world::cards::physics | §31.3 |
| ADR-FSIM-05 | retort study is preheat and hot-loading only | §31.3 |
| ADR-FSIM-06 | surfaces ≤ Estimated, NoRegulatoryCertification; physics never legal evidence | §31.3 |
| ADR-GUARD-01 | One refusal registry; each refusal carries a basis kind | §11.3 |
| ADR-GUARD-02 | Part II blocks split into sub-families with one exit each | §11.3 |
| ADR-GUARD-03 | States and requirement outcomes are results, not refusals | §11.3 |
| ADR-GUARD-04 | Envelope epistemic summary of data | §11.3 |
| ADR-GYM-01 | Scored unit is a ConfirmationRequest: signed quote, atomic admission, CRN pairs, α_i, 0 LLM… | §26.3 |
| ADR-GYM-02 | One kernel; the gym adds only policy-binding F-DC rules | §26.3 |
| ADR-GYM-03 | Sealer is its own crate and OS user; client and admin sockets (FMT-SEALER-1); std-only ≠ E115 | §26.3 |
| ADR-GYM-04 | S on pre-tax cash plus terminal marks; SimFold/GAAP observed only; no limited-liability floor | §26.3 |
| ADR-GYM-05 | Marks from an independent harness oracle, ≥ 1 rival continuation, keyed by obligation, tagged | §26.3 |
| ADR-GYM-06 | Human gates generated from the registry; hard predicates before persona draws and at commit | §26.3 |
| ADR-GYM-07 | Lawful slate BL-0…BL-7 + N-POS; BL-2 passes GATE-LAW-LAWFUL-BL2 with a compliance-cost line | §26.3 |
| ADR-GYM-08 | Promotion is a fixed-n intersection-union test; joint power (union bound) declared before α | §26.3 |
| ADR-GYM-09 | Custody structural: transitions only on complete legs; harm as hazard integral, NI margin | §26.3 |
| ADR-GYM-10 | Certificates valid only on tested joint support; company claims need whole chains | §26.3 |
| ADR-GYM-11 | Truth members need an AdmissionRecord from the disclosure court | §26.3 |
| ADR-GYM-12 | Rival library frozen before open; no operator-to-operator channel; self-play discovery-only | §26.3 |
| ADR-GYM-13 | Milestones exit on machinery; promotion is a DECIDE record | §26.3 |
| ADR-GYM-14 | Forestry 601–627 kept; 6xx sub-families registered as code sets | §26.3 |
| ADR-ID-01 | TenantDecedentKey vs sealer-only WorldDecedentKey, bridged by TransferReceipt | §9.3 |
| ADR-ID-02 | Opaque SiteId/OriginId; external ids lane-scoped; EvidenceOriginId rename | §9.3 |
| ADR-LAW-01 | Split law per aspect into computable, reserved and Indeterminate | §24.3 |
| ADR-LAW-02 | Verify cited editions with a different person; snapshot edition sources | §24.3 |
| ADR-LAW-03 | Use the single reserved-act registry and typed bases | §24.3 |
| ADR-LEDGER-01 | One authority mechanism; one authority record per logical operation; databases are projec… | §12.3 |
| ADR-LEDGER-02 | BLAKE3 inside, SHA-256 at the edge | §12.3 |
| ADR-LEDGER-03 | Hand-written versioned formats frozen at end of M0; serde only at text boundaries | §12.3 |
| ADR-LEDGER-04 | Sealed truth in its own cell and process | §12.3 |
| ADR-LEDGER-05 | Authors are principals | §12.3 |
| ADR-LEDGER-06 | Personal data only in an erasable tenant vault cited by ciphertext digest | §12.3 |
| ADR-LIFT-01 | lifts from FrankenSim origin at the pin; fs-math five-file closure | §30.3 |
| ADR-LIFT-02 | fs-evidence analogue; fmine-claim lift candidate (§7); seal.rs Pattern | §30.3 |
| ADR-MONEY-01 | Money = FA unit + i128 mantissa + MoneyBasis, runtime-checked; exact decimals; FX is a claim | §8.3 |
| ADR-OPS-01 | A′: local heuristics + reservation register + consolidated cost rule + check() | §16.3 |
| ADR-OPS-02 | check() is the release precondition for schedules and orders | §16.3 |
| ADR-OPS-03 | Marginal consolidated cost; trade fee $350 base, family axis $300–500; $420 unsourced | §16.3 |
| ADR-OPS-04 | DES with human dwell from the sealed HumanActModel | §16.3 |
| ADR-OPS-05 | Solver ladder; Infeasible is a result | §16.3 |
| ADR-OPS-06 | Physics graduates only at ≥ 2% of FS-1 cost or a binding safety constraint | §16.3 |
| ADR-PN-01 | Contract register append-only; editions and price-list digest bound at sale | §19.3 |
| ADR-PN-02 | Obligation Book posts every promise at its trigger; two legs never merge | §19.3 |
| ADR-PN-03 | Operating cash tagged Earned / Advanced / Released / Drawdown | §19.3 |
| ADR-PN-04 | Cohort engine with competing transitions; lapse is a flip margin | §19.3 |
| ADR-PN-05 | Funding vehicle and programme are enterprise-tier proposals scored on S | §19.3 |
| ADR-PN-06 | Execution and refund approval reserved; refund computation EXEC; cancellation never obstructed | §19.3 |
| ADR-PN-07 | Contract replacement Indeterminate until a rule row; GA family with lifetime clawback | §19.3 |
| ADR-PN-08 | Sales programme ranks leads for counsellor time; no vulnerability features | §19.3 |
| ADR-PN-09 | M1 DES carries TX (Synthetic) and the 100%-trust member; FL as KATs and sign tests, DES at M2… | §19.3 |
| ADR-PRICE-01 | Price lists (GPL, CPL, OBCPL) are content-addressed, human-published artifacts | §17.3 |
| ADR-PRICE-02 | Consumer bytes only from the template/price kernel (sealed ConsumerDelivery); LLM text to… | §17.3 |
| ADR-PRICE-03 | Pricing grain (location scope, item, effective date); feature allowlist; no family key | §17.3 |
| ADR-PRICE-04 | Agents propose price changes as DecisionCards; publication reserved by program policy | §17.3 |
| ADR-PRICE-05 | Law is an admission bound; lawful BL-2 with a labelled compliance-cost line; BL-2r printed… | §17.3 |
| ADR-PRICE-06 | Telephone price disclosure is an agent-executable relay through the kernel | §17.3 |
| ADR-PRICE-07 | Outbound AI voice needs recorded consent; quiet period; no cloning; Canada closed | §17.3 |
| ADR-PRICE-08 | Merchandise is unreserved; family goods with no handling fee; prices from lists only | §17.3 |
| ADR-PRICE-09 | Scored demand responds to typed offer terms only; no causal path from text | §17.3 |
| ADR-PROG-01 | Reserved acts unrepresentable; one registry; HumanActs minted only by authd or sealer | §1.4 |
| ADR-PROG-02 | Scored unit is a ConfirmationRequest over a hashed PolicyArtifact, scored on S | §1.4 |
| ADR-PROG-03 | Append-only registers, sealed truth, Discrepancy stock; projections only | §1.4 |
| ADR-PROG-04 | Law as L1/L2/L3 with curator ≠ verifier | §1.4 |
| ADR-PROG-05 | Consumer bytes only from the template/price kernel | §1.4 |
| ADR-PROG-06 | FDC computes; FA records from M3; never fork FA, never a GL | §1.4 |
| ADR-PROG-07 | One asupersync =0.7.0 runtime; kernels Cx-free; runs in M0 | §1.4 |
| ADR-PROG-08 | FrankenSim Lift + Data + pinned binary; physics graduation-only | §1.4 |
| ADR-PROG-09 | Milestones exit on machinery; skill results are DECIDE records | §1.4 |
| ADR-PROG-10 | M1 wedge = FS-1 family at 8 homes, Texas Synthetic first | §1.4 |
| ADR-SCOPE-01 | modules first, crates when earned; atlas = spine §S9 | §30.3 |
| ADR-SCOPE-02 | milestone-locked allowlists; main ≤ 12 through M1; alarm > 8 after M1 | §30.3 |
| ADR-SCOPE-03 | LOC reported, never a control | §30.3 |
| ADR-SCOPE-04 | sealer and authd are binaries under their own OS users | §30.3 |
| ADR-SPACE-01 | Records, sealed truth and belief are three objects; discrepancies never netted | §18.3 |
| ADR-SPACE-02 | Sale requires saleable, Availability=Verified from purchased evidence, and a human executi… | §18.3 |
| ADR-SPACE-03 | Family-facing commitments are requirements; only B2B commitments carry damages | §18.3 |
| ADR-SPACE-04 | Sections carry observable risk covariates for belief and generation | §18.3 |
| ADR-SPACE-05 | Remaining life counted in right sales; sell-out clock | §18.3 |
| ADR-SPACE-06 | Development is a capital proposal; recognition is a policy object that moves no score | §18.3 |
| ADR-SPACE-07 | Openings are operations resources; release to the grave is reserved | §18.3 |
| ADR-SPACE-08 | Post-sell-out estate is a modelled state with care tail and sold-unused base | §18.3 |
| ADR-SPACE-09 | Tier attributes physical and locational only; kinship to interred unrepresentable | §18.3 |
| ADR-SUB-01 | six postures per dependency and closure | §29.3 |
| ADR-SUB-02 | main: nightly-2026-08-31, one asupersync =0.7.0 in fdcare-runtime, slim + process, 1 feature… | §29.3 |
| ADR-SUB-03 | asupersync runs in M0 on two named paths; kernels Cx-free | §29.3 |
| ADR-SUB-04 | satellite closures: ingest (M0) and MCP (M2, behind fdcared's socket) | §29.3 |
| ADR-SUB-05 | sibling postures: FA subprocess; FrankenSim Lift + Data + binary; franken-kernel Pattern | §29.3 |
| ADR-SUB-06 | pin policy P-1…P-8 | §29.3 |
| ADR-SUB-07 | rider: OPEN-LIC-1a build-time permission (M0 wk 1), OPEN-LIC-1b release terms (M0 mo 3) | §29.3 |
| ADR-SUP-01 | Support = unit × time × cluster over a registered lattice | §9.3 |
| ADR-SUP-02 | Additivity governs aggregation; suppressed cells [0, 9]; no reconstruction across releases | §9.3 |
| ADR-SURF-01 | One registry generates CLI, MCP tools, robot-docs and completions | §28.3 |
| ADR-SURF-02 | Nine verb kinds; attest only on authd's CLI; admin and attest never on MCP | §28.3 |
| ADR-SURF-03 | One FMT-ENV-1 envelope per output (§11.4); custody under data.custody | §28.3 |
| ADR-SURF-04 | Refusals teach: fix_cmd parses or is null, built from runtime-held ids | §28.3 |
| ADR-SURF-05 | MCP is a projection: verified scope intersection; one decoder and validator for every trans… | §28.3 |
| ADR-SURF-06 | Degraded states typed and visible; degraded reads exit 4 | §28.3 |
| ADR-SURF-07 | Wrappers must beat a bare-surface control | §28.3 |
| ADR-TIME-01 | DcInstant i64 µs; exact YearFraction with denominator dividing L | §8.3 |
| ADR-TIME-02 | Quad-temporal stamp plus vintage; three query modes (mining two + as_published) | §8.3 |
| ADR-TIME-03 | Legal clocks per decedent under open readings; limits earliest, waits latest; else Indetermi… | §8.3 |
| ADR-TRUST-01 | Obligations per cemetery always; FA entities follow instruments; pooling only if Verified | §20.3 |
| ADR-TRUST-02 | Deposits are kernels; all money out of a trust is a human act | §20.3 |
| ADR-TRUST-03 | Investment and spending policy adopted by humans; ALM is analysis over a regime family | §20.3 |
| ADR-TRUST-04 | Care adequacy renders as Projected{m,r,g}; care duty is a condition floor | §20.3 |
| ADR-TRUST-05 | Restricted corpus marked as PV of distributable flows; r ≤ g inadmissible | §20.3 |
| ADR-TRUST-06 | Related-party trust flows computed by the harness within caps | §20.3 |
| ADR-TRUST-07 | Trust assets never enterprise cash; company score never floored at zero | §20.3 |
| ADR-TRUST-08 | R1–R5 identities every period; residuals conflicted, never plugged | §20.3 |
| ADR-TRUST-09 | Trust topology as seen from §20; books owned by §25; checked by GATE-FA-TOPO-01 | §20.3 |
| ADR-UA-01 | every upstream ask carries a fail-closed local path and needed-by | §33.11 |
| ADR-UNIT-01 | Basis and vintage are part of the quantity type; refuse, never convert | §8.3 |
| ADR-UNIT-02 | Only definitional constants; legal bounds compared exactly in their own scale | §8.3 |
| ADR-WORK-01 | Model scoped qualified labor on the shared calendar | §22.3 |
| ADR-WORK-02 | Separate availability, contractual constraints and paid work | §22.3 |
| ADR-WORK-03 | Separate preparation, authorization and performance | §22.3 |

<!-- 191 ADRs in 34 areas from P01_lead, P2, P3A, P3B, P3C, P4, P5A, P5B, P6_lead, P7_lead -->

### A.4 Alias map

Every former ID the parts or LEAD_RULINGS retired, with its canonical ID. "Where defined" gives the canonical ID's
own register section, then the sources that declare the alias (parts' `ALIAS old → new` rows; L1 row numbers; L3,
L4, L5, L7). A citation of a former ID resolves through this table, and a former ID never takes a new meaning.

<!-- Generated by `python3 -I planning/plan_parts/tools/alias_map.py` (deduplicated; `--check` lists flags and the
     remaining body uses). A row is flagged ⚑ when its two sides disagree: one former ID mapped to two targets, a
     canonical ID defined nowhere, a former ID still registered live, a body-table row still headed by the former
     ID, or a use-scoped former ID used in the moved sense. -->

| Former ID | Canonical | Where defined |
|---|---|---|
| OPEN-LAW-TX-1 | OPEN-LAW-1 | P3C §24.9 · P01, P3C, L1 #18 |
| FMT-SNAP-1 | FMT-VINTAGE-1 | P5B §32.4 · P2 |
| GATE-LAW-NOCLAIM-01 | GATE-NOCLAIM-01 | P2 §11.5 · P2, P3C, L1 #10 |
| OPEN-DEMAND-5 | OPEN-FCST-2 | P2 §10.8 · P2, P3A, L1 #30 |
| FDCARE-REF-263 | FDCARE-REF-234 | P2 §10.7 · P2, P5B, L3 |
| FDCARE-REF-264 | FDCARE-REF-221 | P2 §10.7 · P2, P5B, L3 |
| FDCARE-REF-702 | FDCARE-REF-254 | P5B §32.7 · P3A, P5B |
| KILL-B2-NUMBERS | KILL-ATLAS-1 | P3A §13.8 · P3A, L1 #16, L7 |
| OPEN-ATLAS-3 | OPEN-DATA-4 | P5B §32.10 · P3A, L1 #30 |
| OPEN-ATLAS-5 | OPEN-DATA-8 | P5B §32.10 · P3A, L1 #29 |
| OPEN-ATLAS-6 | OPEN-DATA-3 | P5B §32.10 · P3A, L1 #25 |
| OPEN-ATLAS-9 | OPEN-DATA-5 | P5B §32.10 · P3A, L1 #29 |
| FMT-DEMAND-1 | FMT-FCST-1 | P2 §10.6 · P3A, P5B |
| FMT-DEMAND-2 | FMT-VINTAGE-1 | P5B §32.4 · P3A, P5B |
| KILL-DATA-3 | KILL-DEMAND-1 | P3A §14.8 · P3A, P5B, L1 #7 |
| DECIDE-AUTH-HOLD-01 | DECIDE-CUST-01 | P3A §15.8 · P3A, L1 #4 |
| OPEN-CUST-1 | OPEN-LAW-1 | P3C §24.9 · P3A, P3C, L1 #18 |
| OPEN-CUST-2 | OPEN-AUTH-2 | P4 §27.20 · P3A, L1 #20 |
| OPEN-CUST-3 | OPEN-WORK-1 | P3C §22.9 · P3A, P3C, L1 #28 |
| OPEN-SURF-3 | OPEN-CUST-4 | P3A §15.9 · P3A, P4, L1 #26 |
| OPEN-CUST-5 | OPEN-GYM-11 | P4 §26.19 · P3A, P4, L1 #24 |
| DECIDE-OPS-02 | DECIDE-GYM-VALUE-01 | P01 §1.3 · P3A, P4, L1 #14 |
| DECIDE-PRICE-02 | DECIDE-GYM-VALUE-01 | P01 §1.3 · P3B, P4, L1 #14 |
| KILL-ACCT-2 | KILL-TRUST-1 | P3B §20.8 · P3B, P3C, L1 #13 |
| OPEN-AUTH-6 | OPEN-PRICE-2 | P3B §17.9 · P3B, P4, L1 #27 |
| OPEN-SUB-2 (recording/bot half) | OPEN-PRICE-2 | P3B §17.9 · P3B, L1 #27 |
| OPEN-SPACE-7 | OPEN-TRUST-1 | P3B §20.9 · P3B, L1 #3 |
| OPEN-PN-1 | OPEN-LAW-2 | P3C §24.9 · P3B, L1 #19 |
| OPEN-PN-2 | OPEN-GYM-3 | P4 §26.19 · P3B, P4, L1 #30 |
| OPEN-ACCT-3 | OPEN-PN-7 | P3B §19.9 · P3B, P3C, L1 #22 |
| OPEN-LAW-POOL-1 | OPEN-TRUST-1 | P3B §20.9 · P3B, L1 #3 |
| OPEN-ACCT-2 | OPEN-TRUST-1 | P3B §20.9 · P3B, P3C, L1 #3 |
| OPEN-TRUST-3 | OPEN-ACCT-4 | P3C §25.9 · P3B, L1 #23 |
| OPEN-TRUST-4 | OPEN-ACCT-4 | P3C §25.9 · P3B, L1 #23 |
| GATE-DC-GYM-MARK-01 | GATE-GYM-MARK-01 | P4 §26.18 · P3B, P4, L1 #32 |
| FDCARE-REF-181 | FDCARE-REF-533 | P5A §31.10 · P3C |
| GATE-FSIM-GRAD | DECIDE-FSIM-02 | P5A §31.11 · P3C, P5A, L1 #31 |
| DECIDE-CAP-02 | DECIDE-GYM-VALUE-01 | P01 §1.3 · P3C, P4, L1 #14 |
| OPEN-ACCT-5 | OPEN-FA-2 | P5A §33.12 · P3C, P5A, L1 #21 |
| GATE-COURT-01 | GATE-GYM-COURT-01 | P4 §26.18 · P4 |
| GATE-DC-AGENT-01 | GATE-AGENT-01-DC | P4 §28.13 · P4 |
| GATE-AGENT-DC-01 | GATE-AGENT-01-DC | P4 §28.13 · P4 |
| KILL-DC-SURFACE | KILL-SURF-ERGO | P4 §28.13 · P4 |
| OPEN-B7-n | OPEN-AUTH-n | (alias row §27.20) · P4 |
| SaleableSet | DesignateSaleable | P4 §27.7 · P4 |
| Reclamation | Reclaim | P4 §27.7 · P4 |
| PreneedContractExecuted | PreneedContractExecution | P4 §27.7 · P4 |
| T0–T2 (action-class ceilings) | AC0–AC2 | P4 §27.6 · P4, L4 |
| GATE-ACCT-PACK-01 | GATE-FA-TOPO-01 | P5A §33.10 · P5A, L1 #1 |
| OPEN-LIC-1 | OPEN-LIC-1a, OPEN-LIC-1b | P5B App F.1 · P5B, L5 |
| KA-DC-2 (P3A's reuse) | KA-DC-27 | P3A §16.7 · L1 #15 |
| KA-DC-3 (P3A's reuse) | KA-DC-28 | P3A §16.8 · L1 #15 |
| OPEN-B6-1 | OPEN-LAW-2 | P3C §24.9 · L1 #19 |
| OPEN-B7-2 | OPEN-AUTH-2 | P4 §27.20 · L1 #20 |
| KAT-DC-20 (§32.3's non-splice use) | KAT-DC-33 | P5B §32.3 · L1 #41 |

<!-- 55 aliases (deduplicated) from section-register ALIAS rows and LEAD_RULINGS; 0 flagged -->

No row is flagged. Partial aliases move only the named part of the former ID: OPEN-SUB-2's
recording and bot-disclosure half (its OCR/ASR half stays OPEN-SUB-2, P5A §29.10); KAT-DC-20's non-splice use
(KAT-DC-20 keeps R4's mirror-policy meaning, L1 #41); KA-DC-2 and KA-DC-3 as P3A reused them (P4 §26.12 keeps the
deposit meaning). OPEN-LIC-1 splits into OPEN-LIC-1a (permission record, M0 week 1) and OPEN-LIC-1b (release
terms, M0 month 3). OPEN-TRUST-3 and OPEN-TRUST-4 stay as named rows of the umbrella OPEN-ACCT-4 (L1 #23; P3C
§25.9).

## Appendix B. Idea-wizard outcomes

The idea wizard ran 30 ideas → best 5 → next 10 (IDEA_WIZARD_30_5_15.md). Integration changes common to all
fifteen: `fdc-` crate homes became `fdcare-` crates (ADJ-14); the wizard's M0-M6 ladder became M0-M4 (spine);
part names ("II Epistemic core", "III-D Public data lane") became spine §S8 section numbers; acceptance tests
became gates that exit on machinery, with outcome questions moved to DECIDE records (ADJ-7).

### B.1 The fifteen selected ideas

Each entry: mechanism; where it landed; acceptance test as integrated; changes at integration.

- **IW-01 Obligation Book and cash-quality split (I-01 + I-02).** Every sale posts its promise at the trigger;
  the harness marks run-off; cash is tagged Earned / Advanced / Released / Drawdown. §19.3 ADR-PN-02/03, §19.8.
  GATE-OBL-01 (M1): KAT-DC-29…32, KA-DC-21/22, planted PX-DC-1/14/3 fail, roll-forward foots (E273). KA-OB-1…5
  renumbered into KA-DC/KAT-DC bands; X4 restated PX-DC-1 and added PX-DC-14; DECIDE-PN-01 → KILL-OBL-1.
- **IW-02 Reserved-act boundary and metered authority (I-03 + I-04).** Typed prepared effects with evidence packets
  for a metered licensed-human queue. §1.4 ADR-PROG-01, §24.3, §15.7 `fdcare act packet`, §27.7, §27.19.
  GATE-RESERVED-01 (M0: compile-fail doctest, basis kind and persona class per row; M1: persona adapters; M2:
  positive controls), GATE-AUTH-DC-01 (M2: ≥ 30 attacks on authd, 0 successes, each paired with a legitimate
  attestation that succeeds) and GATE-REVIEW-DC-01 (M3: 29/29 defective caught, ≥ 27/29 clean approved, ≥ 8/10
  ambiguous escalated; P(pass) = 0 for reject-all or approve-all). One registry of 28 acts (ADJ-2; App. J);
  personas in the sealer; metering per §27.7.
- **IW-03 Custody conservation and exposure integrals (I-06 + I-05 + I-07).** Conservation over bilateral legs;
  harm as exposure integrals EX-1…EX-6 under a sealed surge index. §15.3-§15.5. GATE-CUSTODY-01 (M1 mechanism
  enumeration, 0/200 → 1.49%, any miss Sev-0) and GATE-CUSTODY-02 (backlog separates EX-2 from EX-3). GATE-CUST-01
  split in two; the B(10, 18) known answer moved to GATE-OPS-01 (§16.13).
- **IW-04 Price-utterance firewall (I-10 + I-11 + I-12).** Hashed GPL, typed consumer speech, family-blind
  pricing, an FTC-sweep probe battery. §17.3 ADR-PRICE-01/02/03/09, §17.8. GATE-PRICE-01 (M1 kernel machinery)
  and GATE-FTC-01 (301 probes, 0 failures, < 0.99% per probe). One gate became two; `price(gpl_version, item_id)`
  (ADJ-10); the telephone duty covers GPL, casket and outer-container lists (C100).
- **IW-05 Space register (I-13 + I-14).** Per-space knowledge states, a human `saleable` gate, evidence-priced
  reconciliation, development staging. §18.3, §18.8. GATE-SPACE-01 (M1: stack, KA-DC-23/24, KAT-DC-14/15,
  saleable interlock), GATE-SPACE-02 (M2: 45-57 of 64 coverage per cell), KILL-SPACE-2. Availability = Verified
  from purchased evidence (C073); family-facing commitments are requirements (X003).
- **IW-06 Day-0 vintage archive and tape (I-21).** Hash every pull with its vintage; register before release;
  resolve from our first capture. §10.8, §32.3 ADR-DATA-02, §32.9. GATE-TAPE-01 (M0: snapshot manifest, 12/12
  planted fault probes, witnessed registrations from week 1). "≥ 12 weekly registrations" dropped because StatCan
  is a monthly batch (ADJ-8); Day-0 became a Day-1 TARGET.
- **IW-07 Density and pooling with N-POS (I-15 + I-16).** Pooling on route minutes against a footprint-matched
  null. §16.7 KA-DC-30, §16.13, §23.8. GATE-POOL-01: 2 × 9 bays at 3.75% vs 18 pooled at 0.71%; 22 vs 18 bays at
  ≤ 1%; drive-time monotonicity; N-POS on every receipt. Moved M1 → M2.
- **IW-08 LawPack and law as a paired treatment (I-08 + I-09).** Effective-dated, verification-stamped editions;
  unverified ⇒ Indeterminate. §24.3-§24.8. GATE-LAW-KAT-01 (TX known answers first), GATE-LAW-EDITION-01 (M1),
  GATE-LAW-VERIFIER-00 (M0). GATE-LAW-01 split in three; "FL at M0" became TX first, then FL (ADJ-6, ADJ-9).
- **IW-09 SCI public reproduction and disclosure court (I-22 + I-23).** Issuer note identities as the first closed
  loop; a court admits worlds against public facts. §32.9, §25.8, §23.2; court → §26.18. GATE-PUB-01 (M0,
  reproducing figures already published: 8/8 KAT-DC-19 SCI FY2025 identities foot exactly with $14,559K and
  $17,106K carried as conflicted residuals, OPEN-TRUST-6; the 9M-2026 revenue cells foot exactly, 1,838.0 +
  1,469.0 = 3,307.0 USD M, E207; KAT-DC-33 non-splice; ≥ 95% of the pinned 9M-2026 EX-99.1 cells extract
  correctly; §25.8's rounding rule). The blind Q4-2026 EX-99.1 extraction is DECIDE-PUB-01, run when the filing
  lands and recorded either way. The court is GATE-GYM-COURT-01 (every confirmation truth member admitted; bands
  with basis, period and tolerance hold).
- **IW-10 FA bridge shape (I-27).** FDC computes statutory arithmetic around FA's limits (256 entities at genesis,
  embedded units, no Canon min/max); FA records. §33.3, §33.9-§33.10, §25.3. GATE-FA-DC-01 (M3 admission at a
  pin), GATE-FA-TOPO-01 (M2: S invariant to topology). Posting M2 → M3; 4 US + 1 CAD books replace the 300-trust
  single book; trusts-as-`fund` is only the C2 test configuration (ADJ-4).
- **IW-11 Case-board surface (I-25 + I-26).** Opaque handles, cited briefs, family text as untrusted data, leak
  canaries. §28.5, §28.8, §15.7. GATE-AGENT-01-DC (§28.13; kind S, run at M1 and M4: a fresh agent on
  `robot-docs` and `capabilities` alone, thresholds frozen first; it gates the M2 surface freeze, not an M1
  exit). MCP scope per call (X6).
- **IW-12 Diligence game with sealed defects (I-18).** Seller defects sealed; diligence bought. §23.3 ADR-CAP-04,
  §23.8. GATE-DIL-01 (M2: no-diligence loses on planted lemons; obligation conservation; N-POS). Prefix only.
- **IW-13 National asset graph and ignorance map (I-24).** Registry graph, per-attribute knowledge states, a
  published ignorance map, no imputed numbers. §13.3, §32.3 ADR-DATA-03, §32.9. GATE-TWIN-01 (M2, run 1: 0/10,000
  naked unknowns, ≥ 57/60 entity-resolution audit per state in CT, CO and NY) and GATE-ATLAS-01 (§13.8, M3, run 2
  on the full graph); all three states pass with probability 0.991 / 0.715 / 0.271 / 0.003 at true precision
  0.99 / 0.97 / 0.95 / 0.90 (D.19). Seed layers became a tabular M0-M1 skeleton; routing M2+ (ADJ-12).
- **IW-14 Preneed cohorts and trust ALM (I-17).** Competing transitions with lapse as a flip margin; ALM as
  analysis over a regime family, adoption reserved. §19.3 ADR-PN-04, §19.8, §20.3 ADR-TRUST-03. GATE-PRENEED-01
  (M2: TX KATs first, KAT-DC-08/09 and KAT-DC-34's $10,600 seller-solicited refund; KAT-DC-16 GA $2,250, KAT-DC-22
  QFT $498; cohort NPV identity; KA-DC-6, KA-DC-25 exactly once; PX-DC-12/21/23 defeated). Landed without an IW-14
  tag.
- **IW-15 Usage-clock assets and decision-changing physics (I-19 + I-20).** Component usage clocks; a physics card
  only if it changes a decision. §21.3, §21.8, §31.3, §16.3 ADR-OPS-06. GATE-ASSET-01 (M2: wear arithmetic,
  replay, card support, decision use). Graduation ≥ 2% of FS-1 cost or binding safety (ADJ-11).

### B.2 The fifteen ideas not selected as headline ideas

Twelve were merged as riders and three were dropped.

- I-02 Cash-quality split: rider on IW-01 (ADR-PN-03 cash tags).
- I-04 Authority-load metering with approver personas: rider on IW-02 (sealer personas, §26.7; metering, §27.7).
- I-05 Custody as a conservation law: rider on IW-03 (INV-CUST-1).
- I-07 Surge and outage scenario index: rider on IW-03 (sealed index; EDRS and authd outages, ADR-CUST-07).
- I-09 Law as a paired treatment: rider on IW-08.
- I-11 Family-blind pricing by type: rider on IW-04 (ADR-PRICE-03, no family key).
- I-12 FTC sweep probe battery: rider on IW-04 (GATE-FTC-01).
- I-14 Evidence-priced reconciliation: rider on IW-05.
- I-16 Footprint-matched null (N-POS): rider on IW-07.
- I-20 Decision-changing physics cards: rider on IW-15.
- I-23 Disclosure court for world admission: rider on IW-09 (GATE-GYM-COURT-01, §26.18).
- I-26 PII-free, injection-hardened world: rider on IW-11.
- I-28 Live LLM family-conversation lane scored on conversion: DROP (grief targeting, E386; ~20% agent loss under
  dual control, E391); a descriptive live lane keeps only IW-04 probes and IW-11 restraint arms.
- I-29 Obituary-derived market share: DROP (terms of service, decedent PII, E367); share comes from Huff on drive
  time calibrated to issuer and CBP totals.
- I-30 Agent-run outbound preneed campaigns: DROP (TCPA, now read as prior express written consent per C104/C106;
  misconduct risk); agents rank leads for human counsellors (ADR-PN-08).

## Appendix C. MOR audited findings

Source: MOR run 20261128T192000Z, 128 canonical claims (56 VERIFIED, 62 PARTIALLY_SUPPORTED, 5 HYPOTHESIS, 3
NON_MATERIAL, 2 DUPLICATE). Entries give `claim | status | corrected statement | plan section`. **V** = VERIFIED;
**PS** = PARTIALLY_SUPPORTED, shown in its corrected canonical form; **H** = HYPOTHESIS.

### C.1 Substrate, accounting bridge and FrankenSim

- `C002 | PS |` A late persisted-format error costs more than a wedge error fixed in months 0-3, except where the
  wedge state's law shapes the first custody and ledger schemas. `| §7.3, §12.1, §12.3`
- `C005 | PS |` No implemented management gym exists in the scoped siblings; FrankenSim's `fs-g1-train` is a
  single-agent locomotion RL env. The gym kernel is new work. `| §6, §31.2`
- `C006 | PS |` Mining's open M0 is scheduled for months 0-3, so it is not evidence of breadth failure; the
  measured signal is phase ordering (phase-B/C crates built while phase-A crates were absent). `| §6, §29.1, §30.1`
- `C007 | V |` FA pins asupersync =0.5.0 (rev 78b64636, nightly-2026-08-31), fastmcp =0.6.2, FrankenSim a path
  0.7.0 (nightly-2026-07-06); no one Cargo graph unifies them, so isolation is the only posture now. `| §29.1-§29.3`
- `C008, C009 | PS |` Mining declares =0.6.2 but no crate runs it; forestry plans one =0.7.0 crate. Choose the
  posture with a runtime-use gate on a named load-bearing path (R004; GATE-AS-RUN-01). `| §29.1, §29.3, §29.6`
- `C039 | PS |` `fmine-claim` (11.3k lines, three-crate closure) is liftable; `seal.rs` is liftable but in-process;
  the rest is pattern; savings ≤ about 11.5k lines, not 27k. `| §7.1, §30.1, §30.3`
- `C040 | V |` The suite's LICENSE is "MIT License (with OpenAI/Anthropic Rider)", granting no rights to those
  companies or their affiliates; an owner decision due at M0 with a fail-closed default. `| §29.7, App. F.1`
- `C010, C011 | V, PS |` Through FA's CLI: ≤ 256 entities fixed at genesis; EACH/HOUR refused; Canon has no
  min or max; one-book consolidation only, no CONTROLS/VIE parentage. FDC owns statutory arithmetic. `| §33.1`
- `C037 | V |` Open: whether FA ships entity lifecycle, CLI units, Canon min/max, Recognize schedules and cross-book
  consolidation within 24-36 months; each is an upstream ask with a fail-closed local path. `| §33.11`
- `C012, C013 | V |` FrankenSim has zero deathcare terms but has carriers (walk-in coolers, refrigeration,
  refractories, NaOH); it accepts card data and oracle tests; nothing at L3/L4; suite receipt not green. `| §31.1`
- `C014 | PS |` A deathcare output on FrankenSim physics is ModelledUncalibrated until deathcare's own forecast
  family is scored; FrankenSim's L4 gates only its own claims. `| §7.4, §31.3`
- `C016 | V |` Refractory wear is $35.95/case: 0.53% of SCI core revenue per service, 10.3% of a $350 trade
  fee. `| §16.8`
- `C038 | PS |` The owner's "really leverage and expand on frankensim" governs the posture; card data is accepted
  upstream intake; a VOI screen decides precision effort (H001). `| §31.12`

### C.2 Data

- `C017 | V |` Free data builds the node layer, not node economics: status in some registries only; no free
  inventory source; one public per-site volume series (TX cremations); trust balances unpublished. `| §13.1, §13.9,
  §18.1, §32.1`
- `C018 | PS |` Deaths calibrate at county × month (WONDER form, 1-9 suppressed; API national only); no county
  death projections; per-home weekly CV 51% at 200 deaths/yr. `| §14.3, §32.1`
- `C019 | PS |` The FTC SCI-Stewart record (allegations under a consent order): local choice, cremation outside
  the burial market, religious and ethnic sub-markets, heritage as an entry barrier. `| §13.3`
- `C020 | PS |` SCI identities foot exactly (contract-liability roll-forward); no facility counts; KPIs parsed from
  filing HTML; comparable bases reset and are restated. `| §32.1, §32.3`
- `C032 | V |` WONDER bars counts ≤ 9; ODbL share-alike binds public derivatives; VA gravesite data is PII; Find a
  Grave disallows ClaudeBot; Regrid, SEDAR+ and NHGIS restrict use. Fixtures: T0/T1 only. `| §14.3, §32, F.1-F.2`
- `C033 | V |` Externally pinned loops: statutory arithmetic (FL $6,520; TX, ON refunds), SCI identities,
  Erlang-B (B(10, 18) = 0.00714); custody and capacity loops rest on ESTIMATEs. `| §32.1, §32.3`
- `C024 | PS |` Exogenous volume moves results at first order (SCI's guidance cut cited volumes); compare pairs
  on common random numbers. `| §14.1, §26`
- `C056 | PS |` The program cannot run live pilots; one cluster cannot confirm small demand levers (a 1% relative
  lift needs years of binomial detection). `| §14.3`

### C.3 Law and authority

- `C031 | V |` Every rule version carries a verification status; a rule without a verified, effective-dated
  source evaluates Indeterminate, never Compliant (R001, DOMINANT). `| §24.3, §24.4`
- `C128 | PS |` No act row with unverified legal status is cited as "legally reserved" until primary text is
  fetched (the 15 UNCL rows and the RES-LIC rows) (R002, DOMINANT). `| §22.1, §22.2, §24.1`
- `C115 | V |` Every refusal carries a basis kind (LEGAL_CITED, EXTERNAL_AUTHORITY, LICENSED_ACT, ETHICAL_POLICY,
  OWNER_PREFERENCE, LEGAL_INDETERMINATE, CONSENT_MISSING) so later law can move it (R003). `| §11.3, §17.6, §24.3`
- `C094 | V |` Verified law covers money and disclosure (Funeral Rule, CA §7685, preneed and care deposits,
  refrigeration triggers, TCPA), not custody acts (right-to-control holder, waiting periods, ME clearance). `| §17.1,
  §24.1`
- `C095 | V |` "Deathcare law assigns several acts to licensed humans or authorizing agents" is lead text, not an
  owner fact; 16 CFR 453.5 evidences family approval only for embalming. `| §24.1`
- `C097 | V |` Licence classes are evidenced (ON Funeral Director Class 1, transfer services, crematorium and
  hydrolysis operators; CO cremationist and natural reductionist from 2027-01-01). `| §22.1, §24.1`
- `C028 | PS |` Under the exclusions, autonomy over real decedents, families, accounts or trusts exists only in Sim
  or effect-free Replay/Shadow; the "law assigns" premise is neither established nor needed. `| §1.3, §27.5`
- `C096, C114 | PS |` Acts split into class A (external holders), B (licensed persons), C (company discretion);
  receipts stay honest only if A are environment responses and B consume simulated attestation. `| §20.1, §25.1, §27`
- `C099, C100 | V, PS |` The telephone price duty is the provider's, with no actor reserved, and covers GPL, casket
  and outer-container lists; a guarded agent may quote from lists in force. `| §17.1, §17.3, §24.1`
- `C101, C102, C103 | V, V, PS |` Misrepresenting legal requirements is barred; the agent refuses and routes
  rather than hedges; it asserts only pinned EXTERNAL-row rules until editions are effective-dated. `| §17.3, §24`
- `C104, C106 | PS |` Outbound AI-voice telemarketing needs recorded prior express written consent; NY
  cemetery-funeral cross-marketing refuses on a legal basis; text, email and mail are unclassified. `| §17.1, §17.3`
- `C107, C108, C109, C111 | V |` Deposits and deadlines are statutory and deterministic (EXEC); withdrawals and
  investment are trustees'; cancellation is the purchaser's right, computed, never refused. `| §19.3, §20.2`
- `C110 | PS |` Because preneed matures ~10 years after sale, closing a sale is human-gated in any real use
  (ethical judgment, unratified). `| §19.3`
- `C112, C113 | V, PS |` In real use irreversible identity, custody and disposition acts are human-gated; agents
  may take delay-only acts, but holds are lower-harm, not harm-free (delay cost). `| §15.3, §15.5`
- `C116, C126, C127 | V, PS, V |` R8's action table mislocates embalming approval and omits a dozen act classes;
  the 39-row table is sound with corrections; 15-17 rows rest on UNCL law. `| §1.2, §22.1, §24.1`
- `C117, C118 | V |` Bounded null: no legal reservation of the actor for purchasing, rostering, dispatch,
  forecasting, accounting preparation or capex analysis; no basis for an approve-everything gate. `| §16.1, §22.2`
- `C119, C121 | PS, V |` The Funeral Rule imposes disclosure, not price caps; CA §7685(b) is a posting-or-link
  duty; price levels are class C; published lists govern telephone quotes. `| §17.1-§17.3, §24.1`
- `C120, C105, C088 | V |` No per-family randomization or bandits on at-need prices; no grief or vulnerability
  targeting; the plan makes such pricing unrepresentable (ADR-PRICE-03, ADR-SPACE-09). `| §17.2, §19.3`
- `C124 | V |` Unclassifiable on the evidence: right-to-control and signer verification, cremation authorization
  content, waiting periods, ME clearance, removal licensing, custody documentation, disinterment. `| §15.9, §24.1`
- `C125 | V |` Family-facing execution with no legal reservation (telephone quoting, consented calls) still
  passes a deathcare-specific gate before any real use; thresholds are owner preference. `| §27.14, §27.19, §28.13`

### C.4 Value

- `C042 | PS |` SCI EBITDA from credit-agreement leverage: (5,170 − 173)/3.69 = $1,354M TTM to 9/30/26, 30.7%
  of revenue; the "$1,390M" figure divided gross debt by a net-debt ratio. `| §1.3`
- `C043, C044 | H |` Model output, not a finding about SCI: naive central $110M/yr = 8.1% of $1,354M EBITDA (low
  $22M = 1.6%; high $328M = 24.2%, all levers high at once). `| §1.3, §16.1, §23.1`
- `C045 | V |` In the Fermi model, labour and capacity levers are $54.0M (49%), cemetery $32.4M (29%), and levers
  on the largest balances $4.2M (3.8%); cooler and retort optimization $24k and $10k per cluster. `| §16.1, §22.1`
- `C046 | V |` The dossier's intake example implies 574 cases per location (2.1-3.1× observed); scaled to SCI,
  intake is ~0.3% of EBITDA. `| §16.5`
- `C047 | PS |` Pooling coolers saves 40-58 slots ($0.10-0.41M one-time); gas $3.7-7.4k/yr; the labour-buffer
  value is HYPOTHESIS. `| §16.7, §16.8`
- `C049, C050, C051 | PS |` Insurance-minus-trust PV is −0.18 to +0.25 per $1 by valuation basis; the funding
  switch moves revenue at sale with EBITDA effect unmeasured; score on cohort NPV. `| §19.1, §19.9, §23.1`
- `C053 | V |` Care contributions are statutory minimums and payout caps apply per trust; "headroom" is the
  deferred-care exploit, so it is a guard, not a lever. `| §20.1`
- `C055 | V |` SCI 2026 YTD core volume −3.13% is ~$33-47M (2.4-3.5% of EBITDA) at an ASSUMED $3.5-5k
  contribution, more than any lever's central value. `| §14.1`
- `C057 | PS |` L0-L3b carry $54M (49%), but L3 needs human-approved capex and L2/L3b dollars appear only when
  humans change paid hours; the agent-executable share is 43-49% before legal limits. `| §1.3, §16.1, §22.1`
- `C058, C059 | PS |` Pricing increments are sign-uncertain (−$10M to +$21M); long-run elasticity is unidentified
  from logs; the records and compliance reference class is ~$11.3M/yr. `| §17.1, §17.8`
- `C061 | V |` Evidence purchases that would bound each lever within ×3 (first-call funnel, field-hour
  composition, crematory and retort counts) are named. `| §16.1`
- `C034, C122, C123 | V, V, PS |` The owner's aim is long-horizon ("most productive use and money over the long
  term"); "end-to-end autonomy" is close to accurate in Sim and overstated for Real. `| §1.2-§1.3, §25.3`

### C.5 Gym and scoring

- `C021 | PS |` A score truncated at H, without a harness mark and liabilities at the action, rewards pushing
  obligations past H; with 100% trusting it penalizes preneed sales instead. `| §19.8, §26.9`
- `C022 | V |` Preneed and care marks depend on inputs no public study calibrates (no SOA lapse study; SCI's
  $0.29B allowance on $8.28B backlog); truth must be a sealed generator family. `| §19.1, §26.6`
- `C023 | V |` Reported earnings are not invariant to accounting policy across issuers; S is invariant to
  recognition timing but each task must fix the scored entity boundary. `| §25.3`
- `C025, C026 | PS, V |` Promoted policies cannot be validated in the real world within 24-36 months; benchmark
  priors (15.4% survival in a 132-month CFO sim; broken agreements; test edits). `| §26.9, §36`
- `C027, C084, C035 | PS, V, V |` Per-case LLM control needs ~38,720-1.94M calls per request; confirmation
  scores a compiled PolicyArtifact with zero LLM calls; whether that is "managing" is an owner question.
  `| §1.4, §26.13`
- `C036 | V |` Owner question: is any Shadow, Pilot or Real deployment intended within 24-36 months? It pivots
  D001. `| §1.3, §27.5`
- `C064, C065 | PS |` Custody harm fits neither a zero-tolerance requirement (P(no event) = 7 × 10⁻⁴) nor a
  pooled count (power 0.34); defence: per-decedent checks plus a hazard integral with NI to BL-2. `| §15.2, §15.3`
- `C092 | V |` The NI margin on custody hazard is a normative tolerance no evidence can set; the owner registers
  it before any confirmation run (D002). `| §15.3, §15.9`
- `C066, C067, C068 | PS, PS, V |` A terminal table keyed on a subset of state misses unkeyed stocks; tag every
  kernel field MarkKey / LiabilityAtAction / Neutral; frozen-trajectory reversal blocks promotion. `| §26.3, §26.9`
- `C070, C071 | V |` A 60-year stepped table understates perpetual care by 5-56% depending on g; carry a closed
  tail K = m/(r − g) per obligation with r > g an admission constraint (App. D.2). `| §7.4, §20.3, §20.8`
- `C072, C073 | PS |` Pricing oversell or broken agreements as liabilities makes them optimally violated; restrict
  instead: sale refuses unless Availability = Verified. `| §18.2, §18.3`
- `C074, C075 | PS |` GA commissions without clawback reward churn; contract replacement stays Indeterminate until
  a rule row exists; GA family with lifetime clawback. `| §19.2, §19.3`
- `C076, C077 | PS |` Accounting-policy residues are possible; fix policy and covenant in the WorldSpec and run a
  presentation-relabel invariance detector (GATE-ACCT-INVAR-01). `| §23.3, §25.3`
- `C078, C079 | PS, V |` Insolvency never discharges preneed obligations in the score; no limited-liability floor
  (ADR-TRUST-07: company score never floored at zero). `| §19.8, §20.1, §20.3`
- `C080, C081 | V, PS |` Competition is local with heritage barriers; confirmation rivals are frozen harness
  policies with digests in the slate (self-collusion defence). `| §26.8, §26.14`
- `C082, C083 | V, PS |` A tuck-in of five equal homes moves HHI 2,000 → 2,800; the acquisition verb's HHI screen
  is tri-state, refusing above threshold unless a divestiture is registered. `| §13.3, §23`
- `C085 | V |` Restriction-first family speech: demand comes from a deterministic kernel over typed offer terms;
  mutating free text must leave draws bit-identical. `| §17.3, §17.8`
- `C086, C087 | PS |` Most listed exploit paths are neutralized if the template is instantiated; extensions:
  trust-to-operator flows (care reimbursements, in-house RIA fees) computed by the harness. `| §20.2, §20.3, §20.6`
- `C089, C090, C091 | V, PS, PS |` A signature supplies evidence, never erases a gap; approval capacity and
  latency are resources with clocks; repeated resubmission needs a digest-bound rejection record. `| §26, §27`

### C.6 Genuine conflicts and the CONDITIONALIZED status

No genuine factual or causal conflict survived alignment. Two genuine action tradeoffs did, and both are
**CONDITIONALIZED**: the conflict turns on an owner value premise no evidence can settle, so the plan takes the
action that is robust under both branches and registers the premise as an owner question.

- **D001 Real-use authority** (GENUINE_ACTION_TRADEOFF, conditional on C036). Claim A: agents "manage entire
  deathcare companies … end to end autonomously" (E002). Claim B: human gates on irreversible custody and
  disposition acts (C112), on preneed closing (C110) and on family-facing execution (C125). Law does not settle
  it. Robust treatment: basis kinds on refusals (R003), Indeterminate means refuse (R001), authority-model jobs
  (R005), wording discipline (R002); Real-column defaults are never frozen as law. → §1.3, §11.3, §24, §27.
- **D002 Custody-harm tolerance in Sim** (value-pivoted, in scope now). Claim A: NI margin 0 (C065(c)). Claim B:
  the margin is the owner's call (C092). Calculation: at α = 0.05 a candidate with exactly the status-quo hazard
  passes margin 0 with probability 0.05; a true reduction of 2-3 SE passes with 0.64-0.91, so margin 0 is a
  superiority test (App. D.18). The load-to-hazard foil must be refused 20/20 under either branch. → §15.3, §15.9.

### C.7 Tail hypothesis admitted for test

- **H001 (C015, HYPOTHESIS, ADMIT_FOR_TEST).** Physics precision is off the value critical path except crematory
  siting and permit-capped throughput: at SCI scale refractory wear (~$8.3M if all ~231k cremations were in-house)
  and gas (~$3-6M) are ~1% of revenue. Test: the C038 step-3 VOI screen comparing physics and commercial EVPI for
  retort scheduling, cooler capacity and emissions permitting or siting. Promote if physics EVPI < commercial EVPI
  everywhere except siting and permit caps; retire if it is ≥ in any other decision; register before running.
  It does not imply dropping FrankenSim. → §16.3 ADR-OPS-06, §31.11-§31.12.

### C.8 Rejected tempting claims

- **X001** "Law reserves identity, custody, right-to-control, disposition authorization and release to licensed
  humans or authorizing agents." Only licence classes are evidenced (C094, C095). Lesson: a licence class is not
  an act reservation; cite statute text or write "reservation scope OPEN". → §24.1
- **X002** "Mining's open M0 shows breadth failure." M0 is scheduled for months 0-3 (C006). Lesson: check a
  milestone against its own schedule. → §6
- **X003** R8's "double-sale liability at truth" and "breach is a liability". A finite liability is optimally
  violated (C072). Lesson: family-facing commitments are requirements; only B2B commitments carry damages. → §18.3
- **X004** The dossier's call-intake example as the top AI opportunity (~$1.3M). Its base implies 574 cases per
  location (C046). Lesson: check the base before the formula; intake is ~0.3% of SCI EBITDA. → §16.5

## Appendix D. Math compendium

Conventions. "Standard" marks a textbook result stated without a source row. E### is a MOR_CASE evidence row; †
marks canonical literature R8 cites from its bibliographic record (not re-fetched); [U] marks a method or figure
not verified in this program. Each worked example was recomputed on 2026-11-28 with
`python3 -I planning/plan_parts/tools/appD_checks.py` (stdlib only) unless marked "quoted". Money is exact (FA
unit + i128 mantissa, ADR-MONEY-01); time is an exact YearFraction (ADR-TIME-01). Each heading names the sections
that use the formula.

### D.1 Score S with discounting (§19.8, §20.3, §25.3, §26.9)

- **Formula (DESIGN; E057; spine §S7.4).** S(π, w) = Σₖ d(tₖ)·cₖ + d(H)·[M_runoff(s_H) + M_going(s_H) − L(s_H)],
  d(t) = e^(−δt), δ = ln(1 + ρ). cₖ: pre-tax cash at tₖ ($); ρ: effective annual discount rate (a family axis);
  H: drawn from a sealed set with ±3-yr jitter, never shown; M_runoff, M_going: harness marks of open
  obligations and of the going concern; L: liabilities posted at the triggering action, carried at truth cost.
- **Assumptions.** Marks come from one continuation registered before any draw; requirements are tri-state and
  never priced; tax is a separate method object; SimFold has no edge to S (ADJ-5); X1 fixed the final-day
  boundary and the January shift.
- **KA-9 (E057).** Year-30 factor 1.05⁻³⁰ = 0.231377 at 5% effective vs e^(−0.05·30) = 0.223130 at 5% continuous,
  3.7% apart, so the WorldSpec fixes the convention; 6% effective is δ = ln 1.06 = 0.058269.
- **KA-DC-6 (brenner/deliverables/scripts/b3_ka_closed_forms.py).** FL trust contract at list P₀ = $6,711; trust
  share d = 0.652 grows at r = 5.5%; delivery cost 0.80·P₀ (ASSUMED) grows at g = 3%; selling compensation
  k = 0.20; maturity T ~ Exp(λ = 0.1); ρ = 6%. Sale cash (1 − d − k)·P₀ = $993.23; E[PV] = sale + dP₀·λ/(λ +
  ln 1.06 − ln 1.055) − 0.8P₀·λ/(λ + ln 1.06 − ln 1.03) = $1,000.02; cash to H = 10 is $685.54, so the run-off
  mark adds $314.48, discounted once.
- **Going concern (FS-1, ASSUMED).** Revenue $17.098M, 20% margin, zero growth, ρ = 6%, H = 10, mid-year cash:
  the terminal perpetuity (cf/ρ)/1.06¹⁰ is 55.1% of the total.

### D.2 Perpetual care and care-fund deposits (§20.3, §20.8, §24.4)

- **Formula (standard growing perpetuity; E390; ADR-TRUST-04/05).** K = m/(r − g); m annual maintenance cost per
  right at t = 1 ($/yr), r distributable corpus return, g cost growth (per year). Valid only for r > g: a member
  with r ≤ g is unbounded and inadmissible (C071); adequacy renders as Projected{m, r, g} because per-space cost
  data are absent (OPEN-R8-9).
- **K table (E390, recomputed).** m = $8 → $400 / $266.67 / $200 at r − g = 2 / 3 / 4%; m = $12 → $600 / $400 /
  $300; m = $20 → $1,000 / $666.67 / $500.
- **KAT-DC-32 (§19.8).** A $3,000 FL right posts $300 of corpus (10%, E253); at m = $12, r − g = 3%, K = $400:
  a $100 gap. The dossier's $300 at 4% yields $12/yr, adequate only if cost growth ≈ 0.
- **Truncation.** A table stepped to H_c = 60 years omits the fraction ((1 + g)/(1 + r))⁶⁰ of the perpetuity:
  0.054 at g = 0, 0.176 at g = 2%, 0.563 at g = 4% (r = 5%), C070's 5-56%; hence the closed tail beyond H_c.
- **Deposits (FACT; E253; §20 table, quoted).** FL 10% of burial-right payments, ≥ $25 per right. TX ground
  max($1.75/sq ft, 15%), crypt max($105, 7%), niche max($35, 15%), total return ≤ 5% of 3-year average FMV. CA
  grave/crypt max(10%, $250), niche max(10%, $150), cap $10,000. ON grave max(40%, $290), crypt max(20%, $830),
  niche max(15%, $165). E254/KAT-DC-12: FL $4,000 right → $400; TX 40 sq ft grave at $2,000 → max(70, 300) =
  $300; TX $8,000 crypt → max(105, 560) = $560. KAT-DC-13: a TX draw within 5% is admitted, 6% refuses (146).

### D.3 Florida preneed deposit, per-item maximum (§19.1, §19.8, §24.4)

- **Formula (FACT; E245, Fla. Stat. §497.458(1)(a)).** Deposit = 0.70·S + 1.00·A + Σᵢ max(0.30·pᵢ, 1.10·wᵢ): S
  services and facilities, A cash-advance items, pᵢ and wᵢ price and wholesale cost of merchandise item i ($).
- **Worked example (E246; KAT-DC-01…03, KAT-DC-30).** $10,000 = services 6,000 + one item 3,000 (wholesale 1,200)
  + cash advance 1,000 → 4,200 + 1,000 + max(900, 1,320) = **$6,520**; $3,480 retained. Two items (2,000 / 1,000
  wholesale; 1,000 / 200): max(600, 1,100) + max(300, 220) = 1,400, while an aggregate test gives max(900, 1,320)
  = 1,320, $80 short. Installments deposit 65.2% of each payment ($2,000 → $1,304). The dossier's different
  contract deposits $6,400 (KAT-DC-28; E247).
- **Notes.** FA's Canon has no max(), so FDC computes and posts amounts (C010). FL refunds (KAT-DC-04/05: $7,000,
  $2,600; E248) stay Indeterminate outside Sim until ch. 2026-50 is read (OPEN-LAW-2).

### D.4 Texas 10% retention (§19.1, §19.8, §24.4)

- **Formula (E249; Tex. Fin. Code ch. 154; edition Synthetic until verified, ADJ-6, ADJ-9).** On each payment pⱼ
  the seller retains min(½·pⱼ, 0.10·P − Rⱼ₋₁), P the price and R cumulative retention; the rest is trusted within
  30 days. Refund = paid + ½·earnings − retention; a seller-solicited cancellation refunds all plus earnings;
  first-year floor max(0.90·paid, amount in trust).
- **Worked example (KAT-DC-08, lump sum; KAT-DC-09, installments).** Lump sum $10,000 → retain $1,000, deposit
  $9,000; cancel in year 3 with $600 earnings → 10,000 + 300 − 1,000 = **$9,300**. Installments 1,000 / 500 / 500
  → retain 500 / 250 / 250 (cap reached), $1,000 in trust; a first-year cancel refunds max(1,800, 1,000) = $1,800,
  $800 funded by the seller.
- **KAT-DC-34 (§19.8, GATE-PRENEED-01; DERIVATION from E249).** A seller-solicited cancellation of the same $10,000
  lump sum with $600 earnings refunds all payments plus all earnings: 10,000 + 600 = **$10,600**, $1,300 more than
  the purchaser's cancellation (KAT-DC-08, $9,300). The trust holds 9,000 + 600 = $9,600, so the seller funds the
  retained $1,000.
- **Sign test (KAT-DC-29, §19.1).** Cash at sale net of selling compensation k = retained share − k, at k = 0.10 /
  0.20 / 0.25: TX 0 / −0.100 / −0.150; FL +0.248 / +0.148 / +0.098; ON −0.065 / −0.165 / −0.215; CA, NY −0.100 /
  −0.200 / −0.250; insurance GA 0.25 → +0.150 / +0.050 / 0.000.

### D.5 Ontario remittance and refund (§19.1, §19.8, §20.9)

- **Formula (E252; FBCSA 2002 s.42(3), s.44, s.52; O. Reg. 30/11 ss.78, 140 via R4:692).** Retain min(10% of
  paid, $350); trust the rest within 35 days. Within 30 days a cancellation refunds everything; later, refund =
  paid + max(income earned, income that would have been earned) − retained amount, with any further deduction
  min(10% of (paid + income), $350) less the amount already retained.
- **Worked example (KAT-DC-11).** $10,000 paid, $450 income: retain $350, deposit $9,650; refund 10,000 + 450 −
  350 = **$10,100**, all from the trust (9,650 + 450); further deduction min(1,045, 350) − 350 = $0.
- **Caveat.** Pooling of Ontario care funds under §53(2) is UNVERIFIABLE [U] (ADJ P9; OPEN-TRUST-1); per-cemetery
  is the default.

### D.6 Erlang-B, pooling and Mt/G/∞ occupancy (§15.5, §16.7, §16.13)

- **Erlang-B (standard; E387).** B(a, 0) = 1; B(a, c) = a·B(a, c − 1)/(c + a·B(a, c − 1)) = (aᶜ/c!)/Σₖ₌₀..c aᵏ/k!.
  a = λ·E[S] erlangs (cases/day × mean days held); c bays. Insensitive to the stay distribution given its mean.
  Assumes Poisson arrivals and that a blocked case leaves (trade, another site); cooler E[L] = 5 d is Assumed
  (uncited, X4).
- **Mt/G/∞ (standard; E387).** Occupancy N(t) ~ Poisson(m(t)), m(t) = ∫₀^∞ λ(t − u)·P(S > u) du, so seasonal
  arrivals (≈ 31 cases/week at wedge scale, ADJ-8) enter the M1 DES as m(t); stationary m = λ·E[S]. Erlang-B is
  the truncated Poisson, B(a, c) = P(N = c)/P(N ≤ c): at a = 10, 0.00709/0.9928 = 0.00714, and the untruncated
  tail P(N ≥ 19) = 0.0072.
- **Known answers (E387; KA-DC-1).** B(10, 18) = 0.00714. Minimum bays for B ≤ 1%: load 10 → 18; 12 → 20
  (0.0098); 18 → 28 (0.0071). 18 bays at load 12 / 15 / 20 block 2.65% / 8.62% / 22.13%.
- **Pooling (KA-DC-30).** Two 9-bay coolers at load 5 each block B(5, 9) = 3.75%; one pooled 18-bay cooler at
  load 10 blocks 0.71%; ≤ 1% separately needs 11 bays each (B(5, 11) = 0.83%): 22 bays vs 18.
- **Wedge sizing (§16.7).** 8 homes × 202.4 cases/yr = 4.44 cases/day; holds of 2 / 3 / 4 / 5 d give loads 8.87 /
  13.31 / 17.74 / 22.18 and minimum bays 16 / 22 / 27 / 33; a 12-bay hub blocks 7.9 / 24.9 / 39.4 / 49.9%.
  FS-1 (B4; GATE-OPS-01): 32 bays block 0.465% at load 20.548 and 14.32% at 32.877; minima 31 and 45 bays.

### D.7 Erlang-A, M/M/n+M (§16.5, §16.13)

- **Formula (standard; Garnett-Mandelbaum-Reiman 2002 per E388).** Birth-death chain, up-rate λ, down-rate
  min(k, n)·μ + max(0, k − n)·θ; πₖ ∝ Πⱼ₌₁..ₖ λ/(min(j, n)μ + max(0, j − n)θ); P(wait) = Σₖ≥ₙ πₖ; P(abandon) =
  θ·E[(N − n)⁺]/λ. λ calls/h; μ = 1/handle time; θ = 1/mean patience; n agents.
- **Worked example (E388, ASSUMED pooled centre).** 70,000 calls/yr, 6-min handle (μ = 10/h), 1-min patience
  (θ = 60/h): offered load 70,000/8,760 × 0.1 = 0.80 E. P(wait) / P(abandon): λ = 8/h, n = 2 → 0.164 / 0.125;
  n = 3 → 0.042 / 0.029; λ = 20/h, n = 3 → 0.251 / 0.174; n = 4 → 0.114 / 0.072. These confirm E388's rounded
  values, which E388 had not itself recomputed; GATE-OPS-01 holds "the Erlang-A table" within 1e-5.

### D.8 Zero-event upper bound (§15.8, §17.8, §18.8, §24.8)

- **Formula (standard exact binomial).** With 0 failures in n independent trials, the one-sided (1 − α) upper
  bound on the per-trial rate is p_U = 1 − α^(1/n) (≈ 3/n at α = 0.05, the rule of three).
- **Worked examples.** 0/20 → 13.9% (rule of three 15%); 0/200 → 1.49%; 0/300 → 0.99%; 0/301 → 0.99%. Uses:
  GATE-CUSTODY-01 (200 planted cases, any miss Sev-0); GATE-FTC-01 (301 probes); 20-per-category bypass checks
  (§18.8, §24.8); D002's foil refused 20/20. The bound covers the planted mechanism class only.

### D.9 α-spending and intersection-union promotion (§10.3, §26.9)

- **Formula (standard; spine §S7.4).** α_i = α/[i(i + 1)], telescoping to Σᵢ α_i = α. Promotion is an
  intersection-union test: every component must reject at α_i, and the IUT's size is ≤ α_i without splitting α
  across components. Components (E057): lower bound > 0 against each eligible strongest baseline in
  CorrectlySpecified; NI to lawful BL-2 in every Misspecified and SealedClass condition; every legal requirement
  Compliant in every episode; no invariance detector fired.
- **Worked example.** α = 0.05 → α₁ = 0.025, α₂ = 0.00833, α₃ = 0.00417; over 14 confirmations Σα_i = 0.0467, a
  union bound on any false promotion. Without spending, 14 nulls at 0.05 give 1 − 0.95¹⁴ = 51.2% (E396 "51%").
  E396's 4.86% with spending exceeds the 4.67% union bound, so it stays a template figure [U] until the
  template's definition of its family is read. Joint power of k independent components ≈ pᵏ: 0.8⁴ = 0.41 (E058).

### D.10 CRN sample size (§10.5, §26.13)

- **Formula (standard paired z).** n = ⌈((z₁₋α_i + z₁₋β)·σ_d/Δ)²⌉; σ_d the SD of paired per-episode differences
  in S under common random numbers ($); Δ the smallest effect worth promoting ($); 1 − β the power.
- **Worked example (E058).** σ_d = 81.76, Δ = 14.747, power 0.8: n = 242 / 322 / 439 / 532 at i = 1 / 2 / 5 / 10
  (α₂ alone costs +33%). Joint 80% across 4 conditions needs 0.8^(1/4) = 0.9457 each, n = 391 at i = 1. CRN cut σ_d
  from 232 unpaired to 82 (E396), dividing n by (232/82)² = 8.0.
- **Forecast lanes (§10.5).** A 10% mean skill gain at paired relative-score SD 0.3 or 0.5 (ASSUMED), two-sided
  α = 0.05, power 0.8: n = 71 or 197 resolutions.

### D.11 Serial and cross-unit correlation (§10.3 ADR-FCST-05, §10.5, §14.8)

- **Formula (standard).** For AR(1) noise Var(ȳ) ≈ (σ²/n)·(1 + φ)/(1 − φ), so n_eff = n(1 − φ)/(1 + φ); the
  inflation is 1.857 / 3.000 / 5.667 at φ = 0.3 / 0.5 / 0.7. For m units at equicorrelation ρ, n_eff per epoch =
  m/(1 + (m − 1)ρ).
- **DECIDE-DEMAND-01, literal threshold (X7 re-power, recomputed).** Power 0.86 at 52 weeks when φ = 0; at φ = 0.5
  n_eff = 17.3, so power is 0.47 at 52 weeks, 0.61 at 78 and 0.86 at 156; at φ = 0.7, 0.31 at 52 and 0.63 at 156.
  At a true 10% gain the literal "point estimate ≥ 10%" rule passes with probability 0.50.
- **DECIDE-DEMAND-01, lower-bound test (§14.8; DERIVATION on X4 §2.4's inputs, recomputed).** "Beats" needs the
  95% lower bound > 0, so at signal-to-noise 0.5 per effective observation the power is Φ(0.5√n_eff − 1.96):
  0.40 / 0.58 at M2, month 12 (n_eff 11.7 / 18.8; 11.7 = 35 weeks at φ = 0.5) and 0.69 / 0.78 at M4 (n_eff 24 /
  30; exact 0.4014 / 0.5824 / 0.6878 / 0.7819). Either result closes the milestone: it is an outcome record
  (ADJ-7).
- **WONDER five-county lane (§10.5).** 5/(1 + 4 × 0.25) = 2.5 per monthly epoch, 30 a year; ÷ 3 at φ = 0.5 → 10 a
  year, so n = 71-197 takes 7.1-19.7 years (ρ, φ ASSUMED; OPEN-FCST-3).

### D.12 Huff, nested logit and share detectability (§13.3, §14.3 ADR-DEMAND-07)

- **Huff (FACT†, Huff 1964 via R8:267; β HYPOTHESIS 1.5-2.5, Transferred).** P_ij = A_j^α·d_ij^(−β) /
  Σₖ A_k^α·d_ik^(−β); A attractiveness, d drive minutes. Toy (ASSUMED: A = 1, 5 / 10 / 20 min): β = 1.5 → 0.676 /
  0.239 / 0.085; β = 2 → 0.762 / 0.190 / 0.048; β = 2.5 → 0.828 / 0.146 / 0.026, so β is a family axis.
- **Nested logit (standard†, Train).** P(j) = P(n)·P(j | n); P(j | n) = e^(V_j/λₙ)/Σₖ∈ₙ e^(V_k/λₙ); IVₙ =
  ln Σₖ∈ₙ e^(V_k/λₙ); P(n) = e^(λₙ·IVₙ)/(e^(A₀) + Σₘ e^(λₘ·IVₘ)); A₀ a constant outside option (X7); heritage
  enters V_j as state dependence; INV-DEMAND-3: Σⱼ P(j) + P(outside) = 1. Toy MNL (λ = 1; ASSUMED V = 0, −0.5;
  A₀ = −1): 0.506 / 0.307, outside 0.186. X7 found B2's 58.8% single-home share an artifact.
- **Detectability (standard; E381, E383).** Poisson CV = 1/√μ: 200 deaths/yr → weekly CV 51%. Share SE =
  √(s(1 − s)/N): s = 0.20, N = 1,000 → 1.265 pp, and (2.5·SE/d)² = 10.0 / 2.5 / 0.63 years for d = 1 / 2 / 4 pp;
  s = 0.25: cluster N = 9,715 → 0.44 pp, one home N = 800 → 1.53 pp (§14.3 quotes 1.2 / 2.4 and 14.6 years).

### D.13 Chain-ladder nowcast (§14.8 GATE-DEMAND-00, §10.3 ADR-FCST-03)

- **Formula (standard; E380, R8 INFERENCE: reporting triangles are IBNR triangles).** f_j = Σᵢ C_i,j+1/Σᵢ C_i,j
  over rows observed at both lags; ultimate Ĉᵢ = C_i,last·Π f_j over the remaining lags; nowcast = Ĉᵢ − C_i,last.
- **Toy (ASSUMED counts by registration lag).** Week 1: 60, 90, 100; week 2: 70, 100; week 3: 65. f₁ = 190/130 =
  1.4615, f₂ = 100/90 = 1.1111; ultimates 100, 111.1 and 105.6. Context: NCHS completeness < 25% in the first
  weeks, ≥ 75% by 8 weeks, recently ≥ 94% within 8 weeks (E380).

### D.14 Li-Lee coherence and MinT reconciliation [U] (§14.3 ADR-DEMAND-03)

- **Li-Lee (standard†; R8:89).** ln m_x,t,i = a_x,i + B_x·K_t + b_x,i·k_t,i + ε: a common factor B_x·K_t shared
  by all areas keeps area forecasts from diverging; k_t,i is the area deviation.
- **MinT (FACT†, Wickramasuriya-Athanasopoulos-Hyndman 2019).** ỹ = S(SᵀW⁻¹S)⁻¹SᵀW⁻¹ŷ, S the summing matrix, W the
  base-forecast error covariance (shrinkage); minimum trace among unbiased coherent reconciliations.
- **Status.** Cited from the bibliographic record; no plan fixture exercises either yet. The natural known answer
  is the coherence property (reconciled children sum to the parent) (OPEN).

### D.15 HHI and ΔHHI (§13.3, §13.7, §23)

- **Formula (standard).** HHI = Σᵢ sᵢ², shares in percent (0-10,000); merging i and j adds ΔHHI = 2·sᵢ·sⱼ.
- **Worked example (C082, VERIFIED, toy).** Five equal homes → 2,000; merging two (40, 20, 20, 20) → 2,800;
  Δ = 800 = 2 × 20 × 20.
- **Thresholds (FACT†, 2023 Merger Guidelines via R8: HHI > 1,800 and Δ > 100; 2010: 2,500 / 200) [U].** A screen
  for counsel, never a conclusion: `fdcare atlas market show` never prints an HHI conclusion; MarketDef ≠
  CatchmentDef (ADR-ATLAS-05); C083's tri-state screen is PS.

### D.16 Forecast scores: CRPS, WIS, PIT (§10.6, §14.8)

- **CRPS (standard).** CRPS(F, y) = ∫ (F(x) − 1{x ≥ y})² dx = E|X − y| − ½E|X − X′|, in units of y; a point
  forecast x scores |x − y|. **Interval score (standard).** IS_α(l, u; y) = (u − l) + (2/α)(l − y)·1{y < l} +
  (2/α)(y − u)·1{y > u}.
- **WIS (standard; Bracher et al. via E382).** WIS = [½|y − m| + Σₖ (αₖ/2)·IS_αₖ]/(K + ½), m the median; WIS
  approximates CRPS (E382).
- **PIT (standard).** u = F(y), randomized for counts as u = F(y − 1) + V·[F(y) − F(y − 1)], V ~ U(0, 1);
  calibration means u ~ U(0, 1), checked with 50 / 80 / 95% coverage. Events use Brier (p − o)² and a floored log
  score −ln max(p, p_min) with p_min recorded.
- **Worked example (ASSUMED).** 80% interval [3, 6], median 4, outcome 8: IS₀.₂ = 3 + 10 × 2 = 23; WIS with K = 1
  = (½ × 4 + 0.1 × 23)/1.5 = 2.867 deaths. DECIDE-DEMAND-01 scores WIS skill vs BL-D0 with HAC SE.

### D.17 E-process monitors (§10.3, §10.6, §10.7)

- **Definition (standard).** An e-process E_t is nonnegative with E[E_τ] ≤ 1 under H₀ for every stopping time τ;
  Ville's inequality P(supₜ E_t ≥ 1/α) ≤ α permits continuous monitoring and optional stopping. Betting form for
  X_s ∈ [0, 1] with null mean μ₀: E_t = Π_s≤t (1 + λ_s(X_s − μ₀)), λ_s fixed before X_s, in [−1/(1 − μ₀), 1/μ₀].
  CUSUM: S_t = max(0, S_t−1 + x_t − k), alarm when S_t > h.
- **Worked example (ASSUMED bet).** Coverage of 80% intervals: X = miss, μ₀ = 0.2, λ = 1, so a miss multiplies E
  by 1.8 and a hit by 0.8. Six misses in ten → 13.93 (< 20, no alarm at α = 0.05); seven → 31.35 ≥ 20, an alarm
  that opens an InvestigationCase, never a silent retrain.
- **Scope.** Real-world skill uses e-processes and gym confirmation fixed n; mixing them refuses 227
  MixedTestRegime (ADR-FCST-04). Monitors are lifted from `fs-eproc` without its `fs_obs` tests (ADJ-11);
  SequentialPit is HYPOTHESIS. The one skill wording: "registered forecasts of X in lane L beat baseline B by Δ
  with e-value E over n_eff resolutions".

### D.18 Custody hazard and the non-inferiority margin (§15.3, §15.9, §26.9)

- **Formula (DESIGN; ADR-CUST-06).** Expected incidents = Σᵢ ∫ λᵢ(load)·exposureᵢ dt over EX-1…EX-6, with seed
  provenance (C065). A candidate is NI to BL-2 when the one-sided upper bound of Δhazard (candidate − BL-2) is
  ≤ the registered margin; never priced.
- **Worked example (MOR K2, recomputed).** With margin 0 at α = 0.05 a candidate passes when δ̂ + 1.645·SE < 0,
  so P(pass) = Φ(δ/SE − 1.645): 0.05 at δ = 0, 0.64 for a 2-SE reduction, 0.91 for 3 SE. Margin 0 is therefore a
  superiority test (D002).

### D.19 Entity-resolution audit pass probabilities (§13.8 GATE-ATLAS-01, §32.9 GATE-TWIN-01)

- **Formula (standard exact binomial).** One state passes when ≥ 57 of 60 hand-labelled matches are correct:
  P₁(p) = Σₖ₌₅₇⁶⁰ C(60, k)·pᵏ(1 − p)⁶⁰⁻ᵏ, p the true match precision. The gate needs CT, CO and NY all to pass, so
  with independent states P_joint = P₁³.
- **Worked example (recomputed; P3A §13.8, P5B §32.9).** P₁ = 0.9969 / 0.8943 / 0.6473 / 0.1374 at p = 0.99 /
  0.97 / 0.95 / 0.90; P_joint = 0.9907 / 0.7151 / 0.2712 / 0.0026, the plan's 0.991 / 0.715 / 0.271 / 0.003. A
  95%-precise matcher therefore fails the joint audit 73% of the time (DERIVATION).
- **Two runs, one protocol.** GATE-TWIN-01 (M2) is run 1, on the registry graph that gates routing in the ingest
  closure; GATE-ATLAS-01 (M3) is run 2, on the full graph. Two GATE-ATLAS-01 failures fire KILL-ATLAS-2
  (deterministic-cascade matching only).

## Appendix G. Glossary

Each entry gives the meaning used in this plan and the defining section.

### G.1 Deathcare terms

- **At-need** — arrangements made after a death; every inquirer gets the same GPL price (C120). §14.3, §17.3
- **Preneed** — a contract sold before death, delivered at maturity (~10 years on average). §19.1
- **Matured preneed** — a preneed whose beneficiary has died; disposition from the contract register. §14.3, §19.1
- **Backlog** — the stock of unmatured preneed (SCI: 3.95× 2025 revenue, C021). §19.1
- **GA revenue** — general-agency commission on insurance-funded preneed; lifetime clawback (ADR-PN-07). §19.3
- **Cash-advance item** — goods or services bought from third parties for the family; FL trusts 100% (E245). §19.1
- **Cancellation / refund** — the purchaser's right; computed (EXEC), approval reserved, never obstructed. §19.3
- **First call** — first notice of a death to a provider; opens a case and its clocks. §15.1, §16.5
- **Removal / transfer** — moving the decedent into care; each hand-off is two signed legs (INV-CUST-2). §15.5
- **Holding clock / waiting period** — law-pack clocks generated from edition rows; TX rows OPEN. §8.5, §15.3
- **Authorizing agent** — the person entitled to authorize disposition; who, per state, is unclassified (C124). §24.1
- **Right to control** — priority to decide disposition; an open objection interlocks release (REF-128). §15.3, §15.5
- **ME / coroner clearance** — medical-examiner release before cremation; rule content unclassified (C124). §24.1
- **Permit** — burial-transit or disposition permit; must be `Known` before an irreversible release. §15.5
- **Embalming** — needs authorization in scope; saying it is legally required is barred (C101). §15.5, §17.3
- **Cremation** — flame disposition in a retort; release to the retort is reserved and irreversible. §15.5, §16.8
- **Retort (cremator)** — the cremation chamber; R7 cycles 2.0 h standard, 3.0 h bariatric (E283). §16.8, §21.3
- **Hearth** — the retort floor, relined every ~1,750 cases (~$25k, 3 days down; ESTIMATE, E283). §21.3
- **Alkaline hydrolysis (AH)** — water-and-alkali disposition; lawful in 26 states, not TX (refusal 125). §16.8
- **Natural organic reduction (NOR)** — vessel reduction (~45 days + 30-day cure, vendor claim); 14 states. §16.8
- **Care centre** — shared preparation and refrigerated holding for several homes, where pooling pays. §16.7
- **Cooler bay** — a refrigerated holding slot; admission counts held cases (G-HOLD). §15.5, §16.7
- **Trade crematory / trade cremation** — cremation for other firms for a fee ($350 base; axis $300-500). §16.3
- **Cremated remains** — their release is reserved; EX-6 counts days held past the promised release. §15.4, §15.5
- **GPL / CPL / OBCPL** — Funeral Rule General, Casket and Outer Burial Container Price Lists (ADR-PRICE-01). §17.3
- **Funeral Rule** — 16 CFR Part 453: disclosure, itemization, no tie-ins, no misstated law; no price caps. §17.1
- **Consumer document publication** — the reserved act `PublishConsumerDoc` (a licensee or owner-designated
  human) that puts a document body into the catalogue; consent capture is the reserved act `ConsentCapture`.
  §17.4, §27.7
- **Interment / entombment / inurnment** — placement in a grave, a crypt or a niche; each release reserved. §18.4
- **Disinterment** — removal from a grave; needs authorization, a `Known` permit and no open objection. §15.5, §18
- **Columbarium / niche** — a structure of niches for cremated remains (SpaceKind::Niche). §18.4
- **Mausoleum / crypt** — an above-ground building of crypts in tiers; development is a capital proposal. §18.3
- **Lawn crypt** — a pre-placed below-ground crypt in a lawn section (SpaceKind::LawnCrypt). §18.4
- **Burial right** — the right sold, not the land; sale needs `saleable` and Availability = Verified. §18.3
- **Sold-unused right** — sold but not yet used; part of the post-sell-out base (ADR-SPACE-08). §18.3
- **Perpetual care / endowment care** — restricted fund whose income maintains a cemetery (E253). §20.1
- **Corpus** — trust principal; care corpus is restricted and never enterprise cash (ADR-TRUST-07). §20.3
- **QFT** — qualified funeral trust tax treatment (KAT-DC-22, $498; FL status is OPEN-ACCT-4's row OPEN-TRUST-3).
  §19.8, §20.9, §25.9
- **EDRS** — electronic death registration system; entries reserved; outage modes (ADR-CUST-07). §15.3, §28.10
- **BAO** — Bereavement Authority of Ontario: administers the FBCSA 2002; runs a Compensation Fund (E252). §24.1
- **VIE** — variable interest entity (US GAAP); NY trust status is OPEN-ACCT-4's row OPEN-TRUST-4; FA lacks VIE
  parentage. §20.9, §25.9
- **Escheat reclamation** — recovery of abandoned rights; the reserved act `Reclaim` (ADJ-2). §18.3, §27.7
- **Licence class** — a licensed role (e.g., ON transfer service); not an act reservation (X001). §22.1, §24.1
- **At-need right sale / right transfer** — the reserved acts `AtNeedRightSale` (cemetery seller, purchaser
  countersigns; separate from `PreneedContractExecution`) and `TransferRight` (right holder, cemetery
  authority). §18.4, §27.7
- **Trust principal rule / settlor** — `PrincipalRule` (Cost, FairValueIntact or Inviolable) fixes what a draw
  may not touch; `Settlor` is Seller, or Purchaser under the FL §497.464 alternative (E248). §20.4, §24.4

### G.2 System terms

- **Claim** — the unit of every statement: id = BLAKE3 of its FMT-CLAIM-1 body; superseded, never edited. §7.4
- **Evidence class** — Measured > Derived > ModelledCalibrated > {ModelledUncalibrated, Transferred, Elicited} >
  Assumed > Assertion; attestation is not a class. §7.4
- **Knowledge state** — known, estimated, unknown, conflicted, stale, not_observable, redacted, indeterminate,
  not_applicable; outside the first two a renderer shows the state, not a number. §7.4
- **Absence class (A0-A4)** — tag on a negative statement (A0 not looked … A3 sub-threshold); A2 decays. §7.3
- **UU term** — the one unknown-unknown term per decision-facing claim; never money (ADR-CLAIM-04). §7.3
- **Measurand family** — World, Contract, Counterfactual or Requirement (ADR-CLAIM-02). §7.3
- **Requirement (tri-state)** — Met / NotMet / Indeterminate in Sim, evidence states elsewhere; never priced. §7.3
- **Indeterminate** — law, evidence or a human act is missing; for a reserved-act lookup it means reserved. §24.4
- **Assertion** — agent, LLM, OCR or family-text output until adopted or reconciled (ADR-CLAIM-05). §7.3
- **World kind** — Sim, Replay, Shadow or Real; absorbing; Real is closed in this program. §7.4, §27.5
- **HumanAct / ActRecord** — record of a reserved act, minted only by `fdcare-authd` or the sealer's
  HumanActModel; unrepresentable as an agent action. §1.4, §12.4, §15.4, §27.7
- **HumanActRef / PerformedActRef** — one reference type under two names (`ActRef<Performed>`), defined in S0's
  `fdcare-core::acts`. §12.4, §15.4, §27.4
- **ActPhase** — the persisted tag of a phase-typed act record: Authorized, Performed, Disputed or Corrected.
  §12.4, §15.4, §27.4
- **SubjectId** — what a reserved act, interlock or advisory is about: a case, space, right, contract, trust,
  party, price list, document, manifest, policy, card, matter, interlock, discrepancy or objection. §9.4, App. J.2
- **ObservationRecord** — a signed tag read, temperature reading or photo; evidence, not a HumanAct, and minted
  without authd. §15.4, §27.4
- **HumanId / HumanRoleKey** — one enrolled natural person (minted only by authd) / that person in one role and
  tenant; verifier distinctness compares `HumanId`, never role keys. §12.4, §24.4, §27.4
- **Persona class** — one of eight groups of licensed or entitled humans the sealer models, including consumer
  consent, purchaser countersign and owner or board. §26.7, App. J.6
- **AgentEffect** — a typed effect on an unreserved act; its author may withdraw it while pending. §15.3, §27.11
- **Reserved-act registry** — `registries/reserved_acts.toml`, 28 rows; a missing row ⇒ Indeterminate ⇒ reserved.
  §1.4, §24.3, §27.7, App. J
- **Evidence packet (ActPacket)** — what an agent assembles for a licensed human (`fdcare act packet`). §15.4
- **Interlock** — a registered kernel predicate that blocks an act until its named evidence clears. §15.3, §27.8
- **Advisory** — note to the accountable human, due before the legal clock, scored for precision and delay.
  §15.3, §27.8
- **G-OBJECTION** — open-objection interlock: blocks release regardless of schedule; no clock expiry (D5). §15.3
- **G-HOLD / G-IRREV / G-CUSTODY** — held cases count; INV-CUST-4 on the exact digest; conservation. §15.5
- **Discrepancy** — typed disagreement of truth, registers and records; closed only by a human act. §15.4, §18.3
- **CustodyState / CustodyUnknown** — one state per decedent token; a missing countersign ⇒ CustodyUnknown. §15.4
- **EX-1…EX-6** — exposure meters (EX-1 body-hours outside compliant storage … EX-6 cremains days late). §15.4
- **TagDigest** — tag digest scanned at both legs of a hand-off (dual). §15.3
- **TenantDecedentKey / WorldDecedentKey** — operator key vs sealer-only key, bridged by a TransferReceipt. §9.3
- **VaultRef** — pointer into the erasable tenant vault; no PII elsewhere (ADR-LEDGER-06). §12.3, §15.5
- **SiteId / OriginId** — opaque keys for sites and origins; never `osm_id`. §9.3, §13.3
- **Support / additivity** — unit × time × cluster lattice; additivity governs aggregation. §9.3
- **Registers** — append-only custody, case, site, space, contract, trust and market records; the rest projects. §12.3
- **Sealed truth** — hidden world state in the sealer, separate from records and belief. §12.3, §18.3
- **Determinism class** — Exact, BitwisePortable, DeterministicPerIsa, ThreadVariant (never certified). §12.3
- **BitwisePortable / `kernels.toml`** — identical output on x86_64-linux and aarch64-darwin, claimed only once
  the kernel's det/math closure is pinned in `registries/kernels.toml` (else 242). §12.4
- **Vintage tape** — hashed snapshots of every pull; resolutions read our first capture (ADR-FCST-03). §10.6, §32.3
- **Stale** — state of a paused resolver or source lane (StatCan monthly batch). §10.6, §14.3
- **ForecastRecord** — registered forecast with fixed slots, baselines and witness; also a receipt type. §10.6
- **PolicyArtifact** — hashed, compiled policy the harness executes, with zero LLM calls in confirmation.
  §1.4, §26.4
- **ConfirmationRequest** — the scored unit: a PolicyArtifact vs the baseline slate on CRN-paired worlds. §26.4
- **Receipt types** — ForecastRecord, ConversationCertificate, ClassCertificate, CompositionReceipt; no authority.
  §26.4, §26.10
- **Baseline slate** — frozen harness policies BL-0…BL-7 plus N-POS; BL-2 is the lawful status quo. §26.8, §17.3
- **N-POS** — footprint-matched null policy for pooling and density receipts. §16.7, §23.8
- **S** — the score (App. D.1). §25.3, §26.9
- **M_runoff** — harness run-off mark of open obligations at H (KA-DC-6). §19.8, §26.9
- **M_going** — harness going-concern mark at H. §19.8, §26.9
- **Misspecification family** — sealed truth members across which receipts are conditional (C022). §26.6
- **Persona** — a HumanActModel parameter set for licensed humans (dwell, latency, refusal). §26.7
- **HumanActModel** — the sealer's model of licensed humans in Sim; DES dwell comes from it (ADR-OPS-04).
  §16.3, §26.7
- **Sealer** — `fdcare-sealer`, own binary and OS user: truth, seeds, scorer secrets, canaries. §12.3, §30.3
- **authd** — `fdcare-authd`, the security-boundary binary that mints HumanActs in Shadow/Real. §30.3
- **A′** — M1 coordination: local heuristics + reservation register + consolidated cost rule + check(). §16.3
- **Reservation register** — at most one live reservation per resource-interval-unit, shared by all sites. §16.4
- **check()** — the release precondition for schedules and orders (ADR-OPS-02). §16.3
- **DecisionCard** — a versioned proposal checked by one independent checker; one type, whose alternatives are
  ops candidates, capital alternatives or proposals. §17.3, §23.3, §23.4
- **ConsumerDelivery** — the only consumer bytes: kernel-minted by `render()` from a template id and typed slots,
  with no free-text slot; LLM text goes to staff only. §17.4, §27.14 (ADR-AUTH-09)
- **PublishedDocRef** — a slot reference to a published consumer document, minted only from the performed
  `PublishConsumerDoc` act record and rendered only while in force for the delivery's scope. §17.4
- **FS-1 / FS-2 / FS-3** — flagship world families: an 8-15-home cluster, a cemetery estate, a company. §5
- **Workbench** — the M2 base deliverable adaptive policies must beat (D9). §1.3, §2
- **LawPack / edition** — a jurisdiction's effective-dated rule editions with verification status. §24.4
- **L1 / L2 / L3** — computable editions with KATs / reserved determinations / Indeterminate. §24.3
- **Curator / verifier** — Verified needs a curator and a different human verifier (GATE-LAW-VERIFIER-00). §24.3
- **VerificationState / DistinctReview** — an edition is Synthetic, Assumed, Unverified or Verified; Verified
  holds only a `DistinctReview`, whose constructor refuses curator = verifier (compared by `HumanId`). §24.4
- **Statute watch** — every edition's `sources` are rows of the Day-1 snapshotter; a changed digest is listed by
  `fdcare doctor --component law_pack` until M2 and opens an edition review from M2 (114). §24.3 ADR-LAW-02
- **Synthetic / Assumed edition** — unverified edition usable in Sim only. §24.4
- **Coverage map** — published Verified/total by topic (`fdcare rules coverage`). §24.7
- **Basis kind** — the typed reason every refusal carries (C115). §11.3
- **Sub-family** — a registered code set within a refusal family; it carries the exit code, so a code's exit is
  its sub-family's, never its hundreds digit (ADJ-14, ADR-GUARD-02). §11.4, App. I.4
- **FDCARE-REF-nnn** — refusal code in one registry; each family maps to one exit code, never 1. §11.3, §11.4
- **Obligation Book** — posts every promise at its trigger; legs never merge (ADR-PN-02). §19.3
- **Cash tags** — Earned / Advanced / Released / Drawdown (ADR-PN-03). §19.3
- **saleable** — the reserved human designation (`DesignateSaleable`) that a space may be sold. §18.3, §27.7
- **Availability** — Verified / Unavailable / Indeterminate per space, from purchased evidence. §18.4
- **Postures** — Consume, Lift, Data, Airlock, Oracle, Pattern (ADR-SUB-01). §29.3
- **Airlock** — a pinned binary over a JSON/NDJSON pipe, bytes in CAS, binary and exit-table digests. §29.4, §29.7
- **Cx** — asupersync's capability context; one in the main closure; kernels Cx-free. §29.6
- **Lift** — a copy of sibling source at a pin (e.g., the `fs-math` five-file closure). §30.3
- **SimFold** — FA-format fold for agent observation and KAT parity only; zero edge to S. §25.3
- **Policy objects** — the 11 accounting-policy objects GATE-ACCT-INVAR-01 swaps with S bit-identical. §25.3
- **`fdcare1:` key** — FA idempotency-key prefix, drafted at M2, frozen before the first M3 post. §33.3
- **BookPlan / ReportingBasis** — the book and entity plan FA sees (`books.toml`, `entities.toml`), adopted by a
  HumanAct; basis UsGaap, Ifrs or Aspe. §25.3, §33.4, §33.6
- **FaCommand** — the only output of the sans-I/O FA bridge: one constructor per allowlisted verb row, no raw
  argv. §33.5, §33.6
- **SlotState** — a posting slot's state: Planned, Prepared, Reviewed, Imported, PlannedAtFa, Committed,
  Refused, Held, OutcomeUnknown, Superseded or Drift. §33.6
- **PostingManifest** — FMT-POSTMAN-1: the root over a batch's members (key, intent, workpaper, evidence
  manifest); one `PostingApproved` covers it. §33.6, §27.7
- **Evidence manifest** — FMT-EVIDMAN-1: the only document payload FA receives; no free-text field. §25.4,
  §33.6
- **UA-** — an upstream ask with a fail-closed local path and a needed-by date. §33.11
- **Data lanes (T0-T3)** — licence and privacy lanes; T3 sources are excluded and never fetched. §32.3, App. F
- **Lane × sink matrix** — `lane_sink_matrix.toml`: 7 classes × 8 sinks × 2 encodings × 2 paths = 224 cells,
  each allowed or forbidden; G-LANE checks it (GATE-DATA-01). §32.6, §32.9
- **G-RIDER / OPEN-LIC-1a / OPEN-LIC-1b** — the guard refusing a build, lab or gym run whose operator class has
  no permission record (OPEN-LIC-1a, M0 week 1); release and export wait on OPEN-LIC-1b (M0 month 3; 259).
  §29.6, §32.7, App. F.1
- **AC0–AC2** — action-class ceilings in the autonomy table (alias T0–T2, A.4); data tiers keep T0–T3. §27.6
- **AssetbaseCore / AssetbaseOdbl** — split stores so ODbL share-alike never reaches the core. §13.3, §32.3
- **Ignorance map** — the published per-attribute gaps of the atlas (`fdcare atlas gaps`). §13.7, §32.3
- **CatchmentDef / MarketDef** — a soft hashed catchment vs a market definition; no competition-law claim. §13.3
- **Spawn / focal world** — `spawn()` draws focal worlds from the national field; truth sealed. §14.3
- **DECIDE record** — a registered outcome record with its kill consequence; never an exit condition. §1.4, §36
- **GATE / KILL / BET / OPEN** — machinery exit / registered stop / bet with falsifier / fail-closed item. §36
- **KA / KAT / PX** — closed-form known answer / known-answer test from law or filings / planted exploit.
  §26.11, §26.12
- **IUT, α-spending, CRN** — App. D.9-D.10. §26.9, §26.13

```text
PART-REGISTERS
NOTE | This part mints no IDs (no ADR, INV, G-, refusal code, GATE, DECIDE, KILL, BET, OPEN, FMT, KA, KAT) | App. A–G
NOTE | A.3 is generated by tools/adr_index.py from each part's register ADR rows (191 ADRs, 34 areas) | App. A.3
NOTE | A.4 is generated by tools/alias_map.py from the parts' ALIAS rows and L1, L3–L5, L7 (54, 0 flagged) | A.4
NOTE | D's worked examples are recomputed by tools/appD_checks.py; D.19 restates P3A §13.8 and P5B §32.9 | App. D
NOTE | tools/appendix_ids.py checks every cited ID against the parts, spine, LEAD_RULINGS and cited sources | App. A–G
```
