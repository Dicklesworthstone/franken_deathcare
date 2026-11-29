# R3 dispositions: integrator I1 (§7–§12, §26–§28)

Files edited: `planning/plan_parts/P2.md` (1,443 → 1,881 lines) and `planning/plan_parts/P4.md` (1,885 → 2,307
lines), both PART-REGISTERS blocks included. `phij_refresh.py` was run because refusal rows changed.
`refusal_catalog.py --checks` raises no new finding class from these parts: P2 and P4 contribute only E022-LEGACY,
FAMILY-SPARE (217–219, 249, 499, 642, 646) and the existing EXIT-SEMANTIC-REVIEWED. `assemble.py --check` prints
no CHECK line. No line in either file is over 118 columns. Every formula, worked number and counterexample below
was recomputed with `python3 -I`.

Counts: 52 items. 44 applied, 4 adapted, 4 already present.

CC1–CC4 are the four "compact consistency corrections" at the end of R3 Part III, in order: D.9's `Compliant`,
the machinery "rejection" event, H.4's three-person rule, and the MARK-01 tolerance.

| Item | Disposition | How | Where |
|---|---|---|---|
| R05 (§7–§12 side) | adapted | §14 owns the count mechanism, so §9.4 states the rule and cites it: a count claim over a hierarchy is a coherent joint distribution of nonnegative integer draws; clipping or independent rounding breaks it; 727/726 and KA-DC-51 are §14's. Recomputed (1, 10, 0) → (4, 7, −3). §10.6 scores count validity. No second mechanism is defined. | §9.4 count-domain paragraph; §10.6 scores |
| R06 (§7–§12, §26 side) | adapted | §13.4 owns `ScenarioOverlay`, `ClaimLayer` and `AcquisitionOpportunity`. §7 adds `MeasurandFamily::Scenario { overlay, of }` and NL-20 (a Scenario never becomes factual), with G-SCEN (207). ADR-CLAIM-08 names the three layers and cites §13.4 and ADR-ATLAS-08. The draft `ScenarioSpec` was dropped as a duplicate. | §7.1, §7.2, ADR-CLAIM-02, -08; §7.4; NL-20; G-SCEN; GATE-CLAIM-01 |
| R07 | applied | `VerificationClaim` (mechanism test, sampled claim with unit, generator, event and denominator, planted-defect survival, bounded check). ADR-LEDGER-10: every gate result names the claim it licenses, and no claim kind implies another. The §26–§28 gate texts state their claims (for example GATE-SEAL-01's timing arm is a sampled claim; the attack suites are coverage). | ADR-LEDGER-10; §12.4; §7–§12 gate-semantics table; §26.18, §27.19, §28.13 semantics paragraphs |
| M01 | applied | `InferenceContract` with estimand, draw unit, conditional null, support or tail class, variance protocol, bound procedure, degeneracy and out-of-support rules, and error allocation. No clipped rare loss. Familywise wording is conditional on valid component tests. KA-DC-40: 0.999¹⁹⁵ = 0.822754. MACHINERY-01 gains least-favourable nulls. | ADR-GYM-08, -15; §26.4; §26.9; INV-GYM-14; G-INFER; 639; KA-DC-40; GATE-GYM-INFER-01; GATE-GYM-MACHINERY-01 |
| M02 | applied | `HypothesisManifest` and `WorkloadManifest` generated per request. A new endpoint or axis changes the quote, joint power and cost, and reusing the five-leg benchmark refuses 639. Union-bound n = 195 / 260 / 331 for k = 5 / 20 / 100 (SD $37,600, Δ $10,000, α₁ = 0.025). COST-01 is timed on the request's own manifest. | ADR-GYM-16; §26.4; §26.13 power and cost bullets; G-INFER; `gym manifest show`; GATE-GYM-COST-01 |
| M03 | applied | `CustodyCertificate::{Dominance, PairedNi}`. δ = hazard(candidate) − hazard(BL-2), with negative better. Passes when the paired UB at α_i is ≤ margin, or < margin if the schema says strict. Comparing with BL-2's own UB refuses 639. KA-DC-41 P(pass) at margin 0, α₁: 0.025 / 0.51597 / 0.85084 at 0 / 2 / 3 SE. OPEN-GYM-11 default updated. | ADR-GYM-09, -18; §26.4; §26.9; KA-DC-41; OPEN-GYM-11; §26.19 held-for note |
| M04 | applied | Λ = Σ_j ∫ β_j(state, history) dA_j(t) over §15.4's exposure meters, with at-risk and competing-risk rules and declared shared causes. Receipts print the maximum and subgroup exposure beside the total. KA-DC-45: Λ = 0.03 both ways, max 30 vs 300 body-h; a cumulative meter × dt fails to type. | ADR-GYM-18; `HazardChannel`; KA-DC-45 and §26.12 note |
| M08 | applied | Log score scores the realized outcome's registered mass. Registration refuses a domain below `min_mass` (228); Brier is used for bounded comparisons. A clipped score is improper: 0.000460517 vs 0.000560512. GATE-SCORE-01 KATs. | §10.6 `ScoringRule::Log`, scores bullet; GATE-SCORE-01 |
| M09 | applied | `CalibrationAssessment` has five separate fields. GATE-CAL-01 is rewritten: three hidden slots, bands [375, 425] (0.99566 per band, 0.962 for nine), regime cells, sharpness ≤ 1.5× sealed truth (OPEN-FCST-5). A slow-adapting forecaster fails S_e (7.5×10⁻⁵⁷). The foil is a comparator only. | ADR-FCST-09; §10.6; GATE-CAL-01; OPEN-FCST-5 |
| M10 | applied | `NullContract` (filtration, direction, block, transform, λ sign, scope, allocation). A rearm spends registered capital. CUSUM is descriptive. Counterexample: 1.8¹⁰ = 357.05 with probability 0.2. 247 NullContractInvalid. | ADR-FCST-08; §10.6; InvestigationCase `Rearmed`; 247; GATE-CAL-02 |
| M11 | applied | Five evidence states (`ExpectedPower` … `CalibrationAssessment`). Reaching n_req establishes nothing. 223 renamed PrecisionPolicyUnmet as a named product policy (ALIAS LanePowerInsufficient → PrecisionPolicyUnmet). | ADR-FCST-09; `LaneEvidence`; 223; §10.7 |
| M12 | applied | Suppression changes the estimand: "on eligible public cells", fixed denominators, coarser aggregates where terms allow, a bounded skill difference or an unidentified share. Revisions and withdrawals are separate processes. | ADR-FCST-10; §10.4 void slots; honesty-loop wording; GATE-SCORE-01 |
| M13 | applied | `TrialDesign` (estimand with InterferenceMap, unit, assignment, carryover, analysis by assigned policy). Whole-cluster where possible; cluster-period switchback for one shared pool; 476 removals never reused automatically. Capital and preneed designs go to OPEN-AUTH-11. KA-DC-46 and GATE-TRIAL-01 are the acceptance tests. | §7.4 `InterventionalEstimand`; ADR-AUTH-14; §27.9; INV-AUTH-17; GATE-TRIAL-01; GATE-PROMOTE; OPEN-AUTH-11; KA-DC-46 |
| M14 | applied | `NoisePlan`: primitive innovations keyed by logical identity, so histories are not shared. T = inf{t : Λ_policy(t) ≥ −ln U}. GATE-DET-01 noise fixtures. | ADR-DET-02; §12.4; INV-DET-2; GATE-DET-01; §26.13 determinism bullet |
| M15 | applied | 2 × 2 factorial S_00…S_11; I = S_11 − S_10 − S_01 + S_00 stays unallocated; Shapley split only as a labelled sensitivity. Pure synergy gives a content share of 0, 1 or 0.5 by convention, so no unique share exists. INTERACT-01 now selects a route (650). | ADR-GYM-21; KA-DC-43; DECIDE-GYM-VALUE-01 row and text; GATE-GYM-INTERACT-01; KILL-GYM-COMPOSE; GATE-DEMO-12 |
| M16 | applied | `DecisionFidelity`: top-choice regret ≤ materiality, feasible-set agreement, stress-cell regret, conservative constraints, full-rung recheck, adaptive allocation. KA-DC-42: 99.9798% of pairs and ρ = 0.999988, yet the optimum is wrong. | ADR-GYM-10, -19; §26.4; §26.14; INV-GYM-15; GATE-GYM-FIDELITY-01; GATE-DEMO-08; OPEN-GYM-15 |
| M17 | applied | Fifth lane and receipt kind. `StrategicLaneSpec` and `StrategicReceipt`; registered events and budget (645, G-STRAT); taped observations and actions; three matched arms; repeated runs and seeds. Compiled confirmation keeps zero calls. §27 authority is unchanged. DECIDE-GYM-03 uses it as its live arm. | §26.1, §26.2; ADR-GYM-17; §26.4; §26.10; INV-GYM-2; 645; GATE-GYM-STRAT-01; OPEN-GYM-16; DECIDE-GYM-03; BET-GYM-5; §27.5 |
| M18 (§12 protocol) | applied | One commit sequencer per (world, tenant) with CELL-OPJ / FMT-OPJ-1. It validates the whole read-version vector and invariant scopes before any cell publishes. Global budgets are leased from a budget sequencer in canonical order. Crash republish is idempotent. Existing fencing, anchors and §16's register stay; the sequencer composes them. | ADR-LEDGER-01, -07; §12.4; INV-LEDGER-7; G-SEQ; GATE-LEDGER-01 races; §27.11 reservation; GATE-EFFECT-01 |
| M19 | applied | Direct identifiers stay in the vault. Persistent pseudonymous keys are protected metadata, labelled with purpose and retention (INV-ID-4), and 216 MetadataUnlabelled applies. The erasure closure reaches exports, FMT-RELEASE-1 releases and R-11. GATE-ERASE-01 is the red team. OPC bulletin goes to App. L. | ADR-LEDGER-06; INV-ID-4; INV-LEDGER-5; 216; GATE-ERASE-01 |
| M20 (sealer side) | applied | The sealer bounds its channels and never claims noninterference: public worst-case estimates, padded release in quote quanta, rate-bounded status, normalized errors, family rotation on a leakage budget. The GATE-SEAL-01 timing arm passes at ≤ 222/400 correct. P(> 222 \| no leak) = 0.0122; power is 0.962 at accuracy 0.6. Sealer jobs no longer report wall-clock time. | ADR-GYM-22; GATE-SEAL-01; OPEN-GYM-14; §28.7 jobs; §26.20 |
| M21 | adapted | The round-2 `SubjectId` was extended, not duplicated: it gains `Unit`, `Units` and `Batch`. `SubjectSpec` (kind, cardinality, scope, `PhaseBinding`) replaces R3's `ActSubject`. Each row has `subject: SubjectSpec` and `distinct_person_groups`. Act kind, subject, occurrence and edition are checked separately (341 widened). Physical-remains rows take `Unit`. `EmbalmingPerformed` is added and is the only embalming clock discharge; `EmbalmingAuthorization` is capture only. | §9.4 types and subject algebra; INV-ID-5; GATE-SUP-01; §12.4 `ActRef` subject; §26.4 `HumanActRequest`; ADR-AUTH-13; §27.4; §27.7 rows, subjects-by-row, phase validation 1 and 6; §27.8; INV-AUTH-15, -16; 341; GATE-RESERVED-01 |
| M22 | applied | Outcome exits (0, 4, 9) are kept apart from refusal exits. `InvocationOutput::{Single, Stream}` and `BatchStream` with `StreamItem` and `StreamSummary` (separate counts plus `exit`). Resume after a sequence number. Protected lists are capped at 32 each with `ProtectedContinuation`. | ADR-GUARD-03, -06; §11.4; INV-ENV-4; ADR-SURF-03; §28.6; §28.7; INV-SURF-3; GATE-ENV-DC-01 stream fixtures |
| M23 | applied | FMT-SCALAR-1: finite values, no NaN, signed-zero rule, ordered quantiles, round-trip hex for hashed floats, exact i128 strings. Exact checked `DcInstant` arithmetic. 248 NonCanonicalScalar. | ADR-LEDGER-09; ADR-MONEY-01; INV-TIME-1; INV-LEDGER-9; G-SCALAR; 248; GATE-SCALAR-01 |
| M24 | applied | `MeasurandFamily::Effect { estimand }`, `InterventionalEstimand` and `Identification::{SimulatedModelDependent, ExperimentalItt, Transported}`. NL-19: identification never upgrades. An observational comparison cannot impersonate an effect (498, G-EFFECT). Counterfactual is restricted to one unit's alternate trajectory. | ADR-CLAIM-09; §7.4; family table; NL-19; G-EFFECT; 498; GATE-CLAIM-01 |
| M25 (engine side) | applied | Admitted model set, adversarial search for reversals, and the cheapest discriminator priced by EVSI (the value §13.4's `AcquisitionOpportunity` carries). `IdentificationStatus` goes on DecisionCards. Safety and outage classes are never pruned for resolver silence. | ADR-GYM-20; ADR-FCST-06; §26.4; §26.6; KA-DC-44; GATE-GYM-DISCRIM-01; `gym discriminate` |
| S03 | applied | One normative `KernelCtl` (`RegisteredKernel`, `PhiloxKey`, `DcInstant`, budget, cancel probe). Determinism class is derived from the registered kernel, never caller-set. GATE-DOCSCHEMA-01 checks generated snippets. | ADR-DET-03; §12.4; GATE-DOCSCHEMA-01 |
| S16 | applied | `Recovery { class, retryable, preconditions }`; `RecoveryClass` has nine variants. Defaults per sub-family with per-code overrides; `Terminal` has no bypass; an unknown effect's only action is `Reconcile`. GATE-REG-01 checks recovery. 6xx and 54x recovery notes are added. | ADR-GUARD-05; §11.4 sub-family table Recovery column; GATE-REG-01; §26.16; §28.11; §28.6 example |
| Req. A | applied | See M01–M03, M11. | ADR-GYM-15, -16, -18 |
| Req. C | applied | See M21. A performed record names the act actually performed, and an authorization capture never stands for a procedure. | §9.4; §27.4, §27.7 |
| Req. H (§12 side) | applied | See M18. Spent-authority, campaign-α, HumanAct-nonce, dedup and erasure cells are high-water witnessed. A restore below a witness enters 233 quarantine until it is reconciled. | ADR-LEDGER-07, -08; `HighWaterWitness`; INV-LEDGER-7, -8 |
| Req. I | applied | See M16. Also: a conformal monitor names its predictor, reference outcomes, population and cells, score, target and held-out evaluation. Simulator-calibrated coverage never validates the world. | ADR-GYM-19; §10.6 `MondrianConformal` and monitors bullet |
| Req. J | applied | Effect classes (blocks / disables / selects / records) are stated for every gate in §7–§12, §26, §27 and §28. A correct negative result is never a machinery failure. INTERACT-01 selects a route, and STRAT-01 disables only its lane. | §12 gate-semantics table; §26.18, §27.19, §28.13 paragraphs |
| T-A | applied | See M17; module of `fdcare-sealer`, M2+. | ADR-GYM-17 |
| T-B (engine, §26) | applied | See M25. §13 holds the ignorance map and §32 holds acquisition. | ADR-GYM-20 |
| Demo: rare-loss zero-mean null | applied | GATE-DEMO-07 (M1), end to end through `estimate`, `qualify` and `receipt`. | §26.18 |
| Demo: near-perfect ranks, wrong top choice | applied | GATE-DEMO-08 (M2). | §26.18 |
| Demo: high interaction between mechanisms | applied | GATE-DEMO-12 (M2). Decomposition is disabled (650), the full-company run completes, and I is printed with its interval. | §26.18 |
| CC2 (machinery event) | applied | The event is a false promotion (a rejected true null) over planted-null requests, both named. | GATE-GYM-MACHINERY-01 |
| CC3 (H.4 three-person rule) | adapted | The schema carries per-row `distinct_person_groups` over `RoleSlot`s, checked over `HumanId`s (318). The H.4 text is the lead's (below). | §27.4; phase validation 6; GATE-RESERVED-01 |
| CC4 (MARK tolerance) | applied | \|err\| ≤ abs_tol + rel_tol·\|ref\|; abs_tol is one minor currency unit at the rounding site. | GATE-GYM-MARK-01 |
| I5: §7.4 `Label` names `SourceRights` | applied | The licence component is §32.4's `SourceRights` (obligations unite; purposes and export forms intersect). | §7.4 confidentiality paragraph |
| I5: 214 cites 265 | applied | 265 is the rights component of the same join; 214 covers sensitivity and tenant. | §11.4 PII bullet |
| I5: erasure closure lists release exports | applied | The closure includes §32.4's FMT-RELEASE-1 release register and R-11. | ADR-LEDGER-06 |
| R2: GATE-ENV-DC-01 uses INV-ENV-3's keys | applied | Exact top-level keys, plus recovery and stream fixtures. | §28.13 |
| R2: GATE-SEAL-01 frame attacks | applied | Same-uid on the client socket, a client call on the admin socket, oversize and bad CRC, each refused 618. | §26.18 |
| R2: `Handle::Subject` and `HumanAct.subject` are `SubjectId` | already present | Kept. `SubjectId` was extended, not replaced. `ActPacket.subject` is §15's. | §28.4; §27.4 |
| R2: FMT-SEALER-1 names getpeereid beside SO_PEERCRED | already present | Unchanged. | §26.4 |
| R2: GATE-MCP-01 names the per-call principal | applied | Each FMT-MCPCALL-1 frame acts as its own principal. Another client's token, or none, refuses 545. | §28.9; §28.13 |
| R2: stale P4 length note | applied | Now reads body 2,012 lines and register 292. | P4 PART-REGISTERS |
| R2: §27.7 rows over 118 columns | applied | The R1, TrustWithdrawal and PostingApproved rows are shortened; their detail moved into the prose below them. | §27.6, §27.7 |
| R07/R08 claim restrictions in §26–§28 | already present | ADR-GYM-13 already exits milestones on machinery and promotes by a DECIDE record. That is kept, and requirement J's wording is added. | ADR-GYM-13 |
| ≤ 12 main crates; LabRuntime; FS and FA out of main | already present | No crate was added. The strategic lane, discrimination engine and trial designs are modules (`fdcare-sealer`, `fdcare-world::authz`). | §26.3, §27.9 |

New IDs: ADR-CLAIM-08, -09; NL-19, -20; G-EFFECT, G-SCEN; ADR-FCST-08…10; GATE-SCORE-01; OPEN-FCST-5;
INV-ID-4, -5; ADR-GUARD-05, -06; INV-ENV-4; ADR-LEDGER-07…10; ADR-DET-03; INV-LEDGER-7…9; G-SEQ, G-SCALAR;
FMT-OPJ-1, FMT-SCALAR-1; GATE-SCALAR-01, GATE-DOCSCHEMA-01, GATE-ERASE-01; FDCARE-REF-216, 247, 248, 498 (223
renamed PrecisionPolicyUnmet, with an ALIAS); ADR-GYM-15…22; KA-DC-40…46; INV-GYM-14, -15; G-INFER, G-STRAT;
FDCARE-REF-639, 645, 650; GATE-GYM-INFER-01, -FIDELITY-01, -STRAT-01, -DISCRIM-01; GATE-DEMO-07, -08, -12;
OPEN-GYM-14…16; ADR-AUTH-13, -14; INV-AUTH-15…17; GATE-TRIAL-01; OPEN-AUTH-11; reserved act EmbalmingPerformed;
types `InferenceContract`, `HypothesisManifest`, `WorkloadManifest`, `CustodyCertificate`, `StrategicLaneSpec`,
`StrategicReceipt`, `DecisionFidelity`, `IdentificationStatus`, `TrialDesign`, `RoleSlot`, `SubjectSpec`,
`RemainsUnitId`, `MondrianConformal`.

## FOR OTHER PARTS

- **Lead, App. D.**
  - D.9: `Compliant` becomes `Met` / `NotMet` / `Indeterminate`, generated from the canonical enum (CC1).
  - D.16: generate it from §10.6's log score. A clipped score is improper.
  - D.17: conditional-null wording and the λ sign rule (ADR-FCST-08).
  - D.18: δ = hazard(candidate) − hazard(BL-2), with negative better. P(pass) = Φ(−δ/SE − z₁₋α). At α₁ that is 0.025 / 0.51597 / 0.85084 at δ = 0 / −2 / −3 SE. Λ is ADR-GYM-18's.
  - D.14: cites KA-DC-51.
- **Lead, App. H.**
  - H.2: outcome exits {0, 4, 9} are separate from refusal exits, and `BatchStream` framing applies (ADR-GUARD-03, -06).
  - H.4: per-act `distinct_person_groups` replace "never one person in all three" (CC3).
  - H.18: the `licenses` field (`VerificationClaim`) and the requirement-J effect class.
- **Lead, App. I.** Regenerate it with the Recovery column (sub-family default plus overrides).
  - New codes: 216, 247, 248, 498, 639, 645, 650.
  - 223 is now PrecisionPolicyUnmet.
  - 341 is widened to act-kind and subject mismatch.
- **Lead, App. J.**
  - New row 29, `EmbalmingPerformed`: `Unit`; licensed embalmer; Licensed basis; irreversible yes; C126 row 8.
  - Row 5, `EmbalmingAuthorization`: irreversible no, authorization capture only.
  - Subject kinds for rows 2 (stage 2), 3, 6, 7 and 8 become `Unit`. Row 6 takes `Batch` where its edition allows joint disposition.
  - J.4: the subject becomes `SubjectSpec` (kind, cardinality, scope, phase binding) in place of "CaseId (or contract, space, trust id)".
- **Lead, App. L.** Add these R3 sources:
  - M01, Romano–Wolf: https://www.econ.uzh.ch/dam/jcr:ffffffff-935a-b0d6-0000-00003463ae9d/annalsRomano.pdf
  - M08: https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jasa.pdf
  - M09: https://sites.stat.washington.edu/raftery/Research/PDF/Gneiting2007jrssb.pdf
  - M10: https://academic.oup.com/jrsssb/article/86/1/1/7043257 and https://arxiv.org/abs/2010.09686
  - M13: https://pmc.ncbi.nlm.nih.gov/articles/PMC2600548/, https://arxiv.org/abs/2009.00148 and https://pubsonline.informs.org/doi/abs/10.1287/mnsc.2022.4583
  - M18: https://www.postgresql.org/docs/15/transaction-iso.html and https://wiki.postgresql.org/wiki/SSI
  - M19: https://www.priv.gc.ca/en/privacy-topics/privacy-laws-in-canada/the-personal-information-protection-and-electronic-documents-act-pipeda/pipeda-compliance-help/pipeda-interpretation-bulletins/interpretations_02/
  - R05: https://robjhyndman.com/publications/nnmint/
- **Lead, Part VI and Part VII.**
  - §34.3: reword "P(pass | planted defect) = 0" as a planted-defect survival claim (R07), and state R08's effect classes.
  - §35 rows and §41 beads:
    - GATE-DEMO-07 (M1), GATE-DEMO-08 (M2) and GATE-DEMO-12 (M2).
    - GATE-GYM-INFER-01 (M1); GATE-GYM-FIDELITY-01, -STRAT-01 and -DISCRIM-01 (M2).
    - GATE-TRIAL-01 (M2); GATE-SCORE-01, GATE-SCALAR-01 and GATE-DOCSCHEMA-01 (M0); GATE-ERASE-01 (M3).
  - §36 and §38: OPEN-GYM-14…16, OPEN-AUTH-11 and OPEN-FCST-5.
- **Lead, spine and P01.**
  - Spine §S7.4: five receipt kinds, with the strategic lane separate from class certificates.
  - P01 §1.3: DECIDE-GYM-VALUE-01 reads intervals and the interaction exposure, never a point crossing 50%.
- **I2 (§13–§16).**
  - §15 keys physical units by §9.4's `RemainsUnitId`; the physical-remains act rows take `Unit`.
  - `Storage::Embalmed` cites `EmbalmingPerformed`, not `EmbalmingAuthorization`.
  - ADR-CUST-06 cites ADR-GYM-18's Λ and its two certificate paths.
  - The expected-incidents line `Σᵢ ∫ λᵢ(load)·exposureᵢ dt` (§15) multiplies a cumulative meter by dt. Use Λ = Σ_j ∫ β_j dA_j (KA-DC-45).
  - `ActRecord`, `ActPacket`, `ObservationRecord` and `Discrepancy` subjects are `SubjectId`s, validated against the row's `SubjectSpec` (INV-ID-5).
  - §16.4/§16.10 reservations go through §12's sequencer (ADR-LEDGER-07).
  - `AcquisitionOpportunity.value` is ADR-GYM-20's EVSI.
  - GATE-DEMO-01 can reuse GATE-RESERVED-01's subject fixtures.
- **I4 (§21–§25, §29–§33).**
  - §29.6 cites §12.4's single `KernelCtl` (S03; generated snippet, GATE-DOCSCHEMA-01).
  - §21.3–§21.4 use §12.4's `NoisePlan` (M14).
  - S11's recovery drill and GATE-DEMO-10 cite `HighWaterWitness` and the 233 quarantine (ADR-LEDGER-08).
  - §23's DecisionCard shows `IdentificationStatus` (ADR-GYM-20).
- **I5 (§32, App. F).** App. F.4 classes `TenantDecedentKey`, `RemainsUnitId`, `TagDigest` and `CaseId` as `Pseudonym` fields (INV-ID-4).
- **Checker findings outside these parts** (`refusal_catalog.py --checks`), for I3 and I4:
  - NAME-COLLISION and MULTI-DEFINER 196 (P3B §17.6 vs P3C §22.6).
  - SOFT-UNDEFINED 176, 178 and 179 (P3B).
  - PROSE-NAME-MISMATCH 507 (P3C §25.5–§25.6).
