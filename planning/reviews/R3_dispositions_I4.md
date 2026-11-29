# R3 dispositions — I4 (§21–§25 in P3C.md; §29–§31, §33 in P5A.md)

Integrator I4, round 3. Every number below was recomputed with `python3 -I` before it was written. FA, FrankenSim
and dsr facts were read in the local clones with `git show`, `git rev-parse` and `git merge-base`, with no fetch.

Counts: 37 items: 28 applied, 8 adapted, 1 already present, 0 rejected.

| Item | Disposition | How | Where |
|---|---|---|---|
| D14 (§22 side) | applied | Exposure is a per-worker integral of breathing-zone concentration over time, never room hours. Each task carries a concentration interval with its basis (Measured, Modelled or Unknown) and the room's control state. `ExposureCheck` integrates the upper bounds over the 8-h TWA and every rolling 15-min STEL window, across rooms and sites. It schedules the monitoring duty at the action level. An unsupported bound is Indeterminate (197), never a guess. OSHA values enter as an Unverified §24 edition row. Six planted cases, recomputed exactly: 0.075 vs 0.45; 0.09375 TWA with a 3.0 STEL; ventilation loss; 0.675 shared worker; 0.7875 → 196; re-monitoring. The room-average WS-PREP output feeds §22 only through a measured ratio. | §22.1 FACT, table; ADR-WORK-04; §22.4 `ExposureInterval`, `ExposureCheck`; INV-WORK-5; G-WORK-EXPOSURE; 196, 197; §22.7 verb; GATE-WORK-03; OPEN-WORK-5; §21 card table, ventilation row; §31.4 WS-PREP |
| D16 | applied | `ApplicableRuleSet` per act kind, places, subject and action time. Each rule has scope, temporal trigger, transition test, overlays (instrument, permit, court order, local) and cited precedence. Conflicts stay explicit (116). `EditionStatus` separates `AdoptedScheduled` successors from `Draft`, so a known boundary is computed before it arrives (117). Ontario Reg. 373/26 is a FACT [U] with the R3 URL, entering as an edition row. The gate covers R3's seven tests: pre-change contract, post-change performance, permit, two jurisdictions, enacted-not-effective, transition formula and explicit conflict. | §24.1 FACT; §24.2 rows; ADR-LAW-04; §24.4 types; FMT-EDITION-1; aspect rows; INV-LAW-7; G-LAW-EDITION, G-LAW-APPLY; 116, 117; GATE-LAW-APPLY-01 (a)–(c), (f); OPEN-LAW-6 |
| D17 | applied | `AuthorityRule` per contest kind gives claimant priority, recognized resolvers and evidence kinds, with scope split, e.g. arrangements versus funds. `ResolutionIssued` (an observed document from the competent actor) is kept distinct from `ResolutionVerified` (a staff check). Consent revocation voids dependent packets from its effective time. An unrecognized resolver refuses 118. Florida §497.607 enters as FACT [U] with the R3 URL. The act rows stay §27's. | §24.1 FACT; ADR-LAW-05; `AuthorityRule`; aspect row; INV-LAW-8; 118; GATE-LAW-APPLY-01 (d), (g) |
| M07 | applied | `S_pre_tax` stays the invariance assay and the binding gym score. `S_after_tax_cash = S_pre_tax − Σ d(t)·tax(t) − d(H)·T_H` is computed from taxable events and adopted `TaxMethod`s, never from labels or SimFold. A declared statutory book-tax link moves only its declared timing. Unsettled treatment gives named full scenarios, never zero tax. Worked example: 100−40 = 60 vs 90−10 = 80. The binding objective is registered per task family. | §23.4 prose; §25.2 row; ADR-ACCT-05; `TaxCashPath`; tax paragraph; INV-ACCT-5; §25.7 verb; GATE-ACCT-TAX-01; OPEN-ACCT-8; §25.10 |
| S01 | applied | Full 40-character ids (FrankenSim `09fa00f3ff76…`, FA `a9b50b3e8103…`, dsr `e8c45e1f9868…`). A FACT records that neither pin is an ancestor of any remote-tracking head: a retrieval limit, not invalidity. P-9 adds source-availability receipts. FMT-CLOSURE-1 `ClosureReceipt` binds the source-tree, dependency-closure, command/env and output digests, with `xtask closure archive|rebuild`. Admission is a clean rebuild (GATE-REPRO-01, 529). `FaPin` gains its closure. Upstream asks: UA-FA-23 and UA-FSIM-27 (fetchable refs). | §29.1 FACT; §29.2 row; ADR-SUB-06, ADR-SUB-08; §29.5 ids, P-9, closure receipts; 529; GATE-REPRO-01; §33.6 `FaPin`; §31.6 UA-FSIM-27; §33.11 UA-FA-23 |
| S02 | applied | FMT-SURF-1 v2 hashes a domain-separated, versioned, length-prefixed encoding of every semantic field, excluding only the digest: header, named axes with unit, basis and coordinates, shape and order, interpolation and extrapolation, output definition, values, mask and calibration contract. Scalars follow §12's FMT-SCALAR-1; −0 and masked points are stored as +0. Outer CAS integrity and inner identity have stated, separate jobs. The reader recomputes the digest (542). The mutation suite is GATE-SURF-01. | §31.2 row; ADR-FSIM-07; §31.8 `SurfaceArtifact`, `SurfaceAxis`, `Measurand`; INV-SURF-1; G-SURF-DECODE; 542; GATE-SURF-01; GATE-DEMO-06 |
| S03 (§29 side) | adapted | §12.4 owns the one schema (ADR-DET-03), and §12 owns GATE-DOCSCHEMA-01. §29.6 now restates no field and says the runtime never chooses a determinism class. It cites the generated-snippet rule. §29 adds no second gate. | §29.6; register NOTE |
| S08 | applied | `CalibrationContract` replaces `CalSplit`: predictor, fit design, calibration population and split, target, trajectory-level time-to-bound score, finite-sample correction, coverage kind, validation and reference. ADR-FSIM-04 and §31.7 drop "fit by split conformal". Six residuals at 95% give k = 7 > 6, which is `Unbounded` (543), never clamped (6/7 ≈ 0.857). A finite radius needs n ≥ 19, stated as a minimum. The new budget is 36 fit + ≥ 19 calibration + 6 validation = 61 runs, ≈ 10 min a pin. The R3 arXiv URL is cited. | §31.2 row; ADR-FSIM-04, ADR-FSIM-08; §31.7 worker and budget; §31.8; INV-CAL-1; 543; GATE-CAL-01; §31.12 no-claim |
| S09 | applied | Cooler air, body surface, body core, lumped, room average and breathing zone are separate measurands, and each law threshold binds its measurand and location (INV-LAW-9, INV-PHYS-2, 544). An adequacy envelope applies. On GATE-PHYS-01's inputs (ASSUMED area and conductivity), Bi ≈ 0.44 > 0.1, so WS-COOLER-DC carries a two-node core/shell model. Two starts with one 7.6 °C mean must give different core forecasts. Initial-condition and common-mode uncertainty are stored. Validation is on time to bound. | §31.2 row; ADR-FSIM-09; §31.7; INV-PHYS-2; G-MEASURAND; 544; GATE-PHYS-02; OPEN-FSIM-7; §24 FMT-EDITION-1 and aspect row; INV-LAW-9 |
| S10 | applied | `CorrectionIntent` binds the predecessor key, its committed outcome and event set, the revised intent, reason, effective date, `known_at`, `PeriodTreatment` and one effect: `Delta` (default), `ReversalReplacement` (unrepresentable until OPEN-ACCT-7 admits it with a verbs row and bridge case 21) or `ZeroDelta`. The predecessor is `Superseded` only once a `CorrectionOutcome` exists. Approval binds the intent digest. Periods are never silently redated: CurrentPeriodPriorError uses an allowlisted `post --prior-period-error`, and case or closed-period routes are human (HumanRoute). Multi-slot moves commit removals first, with a transit residual. Reconciliation follows the route's identities; a half pair is Drift. FA's pin was checked: `replace`, `commit` of atomic Replace, `reverse`, FA-REF-160, `--prior-period-error`, `case` and `intent_outcome_vid`, with no IntentOutcome read verb (UA-FA-22). The key reserves the `r` suffix (61 B). | §25.2 row; ADR-ACCT-03, ADR-ACCT-04; §25.4 types; INV-ACCT-2, INV-ACCT-4; G-ACCT-CORRECT; §25.6; §25.7; GATE-DEMO-05; GATE-ACCT-CORR-01; OPEN-ACCT-7; §33.1 FACT; ADR-FA-03, -07, -08, -09; §33.4; §33.5; §33.6; INV-FA-8; 507 reasons; bridge cases (18)–(21); GATE-FA-LAB-01; UA-FA-22 |
| S11 (§29 side) | adapted | §12 owns the high-water witnesses, witnessed tombstones and quarantine refusal 233 (ADR-LEDGER-08), so §29 does not duplicate them. §29 owns fault domains, per-class objectives (OPEN-SUB-6), FMT-RECOVERY-1 signed dependency-closed checkpoints, k-of-n custodians (OPEN-SUB-7, default 2 of 3), the five-step restore, 523 and the drill. GATE-DR-01 covers R3's acceptance: disk loss, a replica from before the FA commit and custody move, one custodian absent, a damaged CAS chunk, a stale checkpoint and measured RPO/RTO. | ADR-SUB-13; §29.11; 523; GATE-DR-01; OPEN-SUB-6, -7; §29.8 verbs |
| S12 | applied | Each (lane, operation) has a locked effect class (Pure, IdempotentDurable, QueryableExternal, IrreversibleUnqueryable) with result identity, retry, timeout and evidence lookup. A Pure rerun yields a new receipt with the same output, and a mismatch is Drift. Media results are kept as recorded artifacts. Each lane has budgets and an OS-sandbox envelope (522), with the mechanism [U] until the gate passes. GATE-AIRLOCK-01 runs R3's three acceptance cases. | §29.2 row; ADR-SUB-10; §29.7 tables; 522; GATE-AIRLOCK-01; §33.9 admission record class |
| S13 | applied | One storage provider in `fdcare-runtime` owns mapping. FMT-COLUMN-1 fixes magic, schema digest, LE and 64-byte alignment, chunk digests, limits, N/N−1 readers, rebuild-not-migrate and admission copy-then-map (528). Kernels stay safe. Working set is reported in five parts; columns are shared across W = 64. Layout accounting for §13.4's 30.0 M pairs: implicit 8 B → 0.224 GiB per lane (0.447 for two); bitmap 3.58 MiB; explicit 24 B → 0.671 (1.341) GiB. GATE-STORE-01 covers measurement, mutation and fixtures. | ADR-SUB-11; §29.5 storage boundary and table; 528; GATE-STORE-01 |
| S15 | applied | FMT-TRUSTBASE-1 inventory per closure. The claim is safe kernels plus explicit native boundaries. `xtask check-profile` extends 512 to panic strategy, optimization, target and allocator. GATE-SHIP-01 runs crash, restart and boundary tests on the shipped binary. | ADR-SUB-12; §29.8 verbs; GATE-SHIP-01; §29.10 no-claim |
| S17 | applied | FACT from dsr's README at `e8c45e1f…`: fallback, uses `act`, uploads to GitHub Releases. ADR-SUB-09 makes `xtask` the gate graph, with dsr as pinned Oracle runner FD-DSR-00. Hosted Actions are not assumed (OPEN-SUB-5). GATE-BUILD-01 runs on a clean builder and produces a reviewable bundle with 0 publishes; publishing is separately authorized. | §29.1 FACT; §29.2 row; ADR-SUB-09; §29.5 FD-DSR-00; GATE-BUILD-01; OPEN-SUB-5 |
| R11 (substrate side) | adapted | `EvidenceBundle` (FMT-EVIDBUNDLE-1, `xtask evidence bundle`) holds claim → evidence, script runs, sources and schemas. Status is evidence, never a reviewer count. One scale only: §32.4's five-level `VerificationStatus`. R3's "arithmetically reproduced" becomes a `ScriptRun` attached to a `SourceInspected` claim, not a sixth level. Executable schemas are normative, enforced by §12's GATE-DOCSCHEMA-01. GATE-SUITE-01 (a) and (c) apply. | ADR-SUB-14; §29.12; GATE-SUITE-01 |
| Suite A | adapted | `BoundaryContract` wraps §32.4's `CrossingContract` (one data contract type, one maturity scale) and adds closure, binary, effect class, budget and receipts. The FA admission record is the first airlock instance; FMT-CROSS-1 is the first data instance. `fdcare suite status` added. A bump reruns only the graph its digests reach (GATE-SUITE-01 (b)). | ADR-SUB-14; §29.12; §33.9 |
| Suite C | applied | One coupled resilient-capacity envelope per outage path covers power, fuel, refrigeration, ventilation, staff, transport, space and release. It reports the binding component, the bottleneck and the cheapest intervention. Fidelity rungs rise on a flip, a common-mode role or a safety exposure, never on cost share. DECIDE-ASSET-01 and DECIDE-FSIM-02 now treat the 2% rule as sufficient, never necessary. The decision certificate lists which bounds changed the action and its flip margins. | ADR-ASSET-04; `SiteResilienceEnvelope`; INV-ASSET-5; GATE-ASSET-02; DECIDE-ASSET-01; §23 row; §31.13; DECIDE-FSIM-02 |
| Suite D | adapted | §15 already defines the offline packet (`ContinuityPacket`, FMT-CUSTODY-4), so §29 defines no second one. §29.11 supplies its signing key, offline verification and checkpoint inclusion. On reconnection, entries enter as observations at their own times and are never replayed. | §29.11 |
| Suite E | adapted | The observatory is §26's (T-B). §31.13 defines the physics side: a `PhysicsDiscrepancy` record per Shadow observation with context and missing channels. Records are observational, never causal. A domain-shift alert returns the regime to ModelledUncalibrated. Experiments need a registered estimand. | §31.13 |
| Req. E | applied | As S10: predecessor-bound, delta or atomic pair, supersession only on a committed outcome, reconciliation by the actual external outcome identity, and an identical retry leaves one outcome. | §25.3–§25.8; §33.3–§33.9 |
| Req. F | applied | As S02: full semantic identity, non-finite rejected, digest field excluded, outer and inner responsibilities stated. | ADR-FSIM-07; §31.8–§31.11 |
| Req. H (§29 side) | adapted | Checkpoints, quarantine-before-authority and reconciliation of external and physical effects are §29's. Witnesses and 233 are cited from §12. | §29.11 |
| T-D (§21, §31) | applied | As suite C plus S09: ventilation state in §21, WS-PREP bounds, and core/shell adequacy where it decides feasibility. | §21.3–§21.9; §31.4, §31.7, §31.13 |
| T-F (§25) | applied | ADR-ACCT-06 covers linked instruments, one relief per obligation, surplus as a liability to the entitled recipient (never operating cash), interim funding as a financing leg and disputes kept separate. Example: 8,500 / 10,000 / 1,500. MaturitySettlement text cites §19's surplus disposition (R3-D07). | §25.1; ADR-ACCT-06; §25.4 prose; INV-ACCT-6; GATE-ACCT-SETTLE-01 |
| T-G (§29) | applied | As S11 and S12, plus suite D. | §29.7, §29.11 |
| T-H (all) | adapted | Source closure (S01), binary identity, schema, effect class (S12), determinism (§12.4 class in `CrossingContract`), resource budget, rights (§32 label), uncertainty, and maturity on §32's five-level scale. All are modules; no crate. | §29.5, §29.7, §29.12; §30.5; §33.9 |
| Demo: 100 → 80 after lost reply | applied | GATE-DEMO-05: net 80 in both variants (landed and not landed), one correction entry and one `CorrectionOutcome`, old evidence readable, approval bound to the intent digest. | §25.8; bridge case (18) |
| Demo: same values, changed axis | applied | GATE-DEMO-06: digest changes, the prior FMT-CERT-1 certificate is stale for S′, an old digest over new fields refuses 542, and replay under S is bit-identical. | §31.11 |
| Demo: restore before committed effect | applied | GATE-DEMO-10: the FA entry is found by key with no repost, the effect outbox has no duplicate, the unit is never asserted at its old location, and 233 applies until the human reconciliation record exists. | §29.11 |
| R2-agy-17 (§30.6 workspaces) | applied | The root workspace is main. `closures/ingest` and `closures/mcp` are excluded workspaces with their own lock and toolchain. The in-repo path edge to `fdcare-core` is allowed (P-1 concerns siblings). BD-002 creates both shells, with no rider crate locked; BD-009 adds FD-FSQL-00. | §30.6; register NOTE |
| R2: P5A lines over 118 (209, 374) | applied | The ingest lane row is shortened. The S0 module list moves to prose below the layer table. | §29.7; §30.5 |
| I5: one `VerificationStatus` / `CrossingContract` | applied | Reused by name. No second maturity enum is minted. | §29.12; §30.5 |
| I5: closure record = `CrossingContract.producer` | applied | `ClosureReceipt` (FMT-CLOSURE-1) is that digest. | §29.5; §29.12 |
| I5: `rights` module in `fdcare-core`, no crate | applied | Listed among S0 modules. | §30.5; register NOTE |
| L9: 8% of EBITDA never a ceiling (R3-R01, §23) | applied | Stated as a business-case HYPOTHESIS. Enterprise value comes from whole-enterprise experiments, never from summing estimates. | §23.1 |
| ≤ 12 main crates through M1 | already present | Unchanged. Every track lands as a module of `fdcare-core`, `fdcare-runtime`, `fdcare-world` or `fdcare-acct`. | §30.3–§30.5 |

New IDs (P3C):
- **§21:** ADR-ASSET-04, INV-ASSET-5, GATE-ASSET-02, OPEN-ASSET-5.
- **§22:** ADR-WORK-04, INV-WORK-5, G-WORK-EXPOSURE, FDCARE-REF-196/197, GATE-WORK-03, OPEN-WORK-5.
- **§24:** ADR-LAW-04/05, INV-LAW-7/8/9, G-LAW-APPLY, FDCARE-REF-116/117/118, GATE-LAW-APPLY-01, OPEN-LAW-6.
- **§25:** ADR-ACCT-04/05/06, INV-ACCT-4/5/6, G-ACCT-CORRECT, GATE-DEMO-05, GATE-ACCT-CORR-01, GATE-ACCT-TAX-01, GATE-ACCT-SETTLE-01, OPEN-ACCT-7/8.

New IDs (P5A):
- **§29:** ADR-SUB-08…14; FMT-CLOSURE-1, FMT-COLUMN-1, FMT-TRUSTBASE-1, FMT-RECOVERY-1, FMT-EVIDBUNDLE-1; FDCARE-REF-522, 523, 528, 529; GATE-REPRO-01, GATE-BUILD-01, GATE-SHIP-01, GATE-STORE-01, GATE-DR-01, GATE-DEMO-10, GATE-SUITE-01; OPEN-SUB-5/6/7.
- **§31:** ADR-FSIM-07/08/09; INV-SURF-1, INV-CAL-1, INV-PHYS-2; G-SURF-DECODE, G-MEASURAND; FDCARE-REF-542/543/544; GATE-CAL-01, GATE-PHYS-02, GATE-DEMO-06; OPEN-FSIM-7; UA-FSIM-27.
- **§33:** ADR-FA-09, INV-FA-8, UA-FA-22, UA-FA-23.
- **Amended:** 507 adds the typed reasons NotHead and HumanRoute; FMT-FAKEY-1 now allows ≤ 61 B with a reserved `r` suffix; FMT-SURF-1 is now v2; GATE-AIRLOCK-01, GATE-SURF-01, GATE-FA-LAB-01, DECIDE-ASSET-01 and DECIDE-FSIM-02 are broadened.
- **Not minted:** EvidenceMaturity (it reuses §32's `VerificationStatus`); a second continuity packet (§15's is reused); GATE-DOCSCHEMA-01 (it is §12's).

Refusal sub-families are declared in-part, in the parser's `description (codes) → exit N` form:
- **§22.6:** 196 → 3; 197 → 4.
- **§24.6:** 116–118 → 3.
- **§29.8:** 522 → 7; 523, 528, 529 → 8.
- **§31.10:** 542 → 8; 543 → 4; 544 → 3.

Block 510–549 is now full (545–549 are §28's MCP codes); further substrate codes need a new block. `refusal_catalog.py --checks` shows no new finding. `phij_refresh.py` was run, and `assemble.py --check` passes with no CHECK line.

## FOR OTHER PARTS

- **I1 (§7–§12, §26–§28).**
  - §12's GATE-DOCSCHEMA-01 lists "§29.6" as a `KernelCtl` snippet site. §29.6 now shows no snippet and only cites §12.4, so the gate may drop it or keep it as vacuous.
  - ADR-LEDGER-08's "§29's recovery drill" is GATE-DR-01 / GATE-DEMO-10 (§29.11). `RecoveryCheckpoint.witnesses` cites `HighWaterWitness` receipts.
  - §26.9 and refusal 637: `S_after_tax_cash` reads §25's `TaxCashPath`, which is built from taxable events and adopted `TaxMethod`s and is not a tax view of the books. 637's scope should exempt it. §26 registers which task families bind it (OPEN-ACCT-8).
  - §26's discrepancy observatory (suite E) receives §31.13's `PhysicsDiscrepancy` records.
  - §27 act rows are needed for:
    - `ResolutionIssued` (an observed document) and `ResolutionVerified` (a staff act; §24's ADR-LAW-05);
    - the operations human's post-restore reconciliation record (§29.11 step 5).
  - `PostingApproved` binds a `CorrectionIntent` digest for generation > 0.
  - §27.4's `EffectState` appears in `RecoveryCheckpoint` beside §29.7's `EffectClass`. The effect outbox should declare each effect's class.
- **I2 (§13–§16).**
  - §16.8 and ADR-OPS-08 already consume §22's `ExposureCheck` (196/197). They could add that §31.4's WS-PREP output is a room average and reaches §22 only through a measured ratio.
  - §13.4's 0.22 GiB row can cite §29.5's layout table: 0.224 GiB implicit per lane, 0.447 GiB for two; 0.671 / 1.341 GiB explicit.
  - §15's `ContinuityPacket` signing key and checkpoint inclusion come from §29.11. GATE-CUSTODY-04 is composed into GATE-DEMO-10.
  - The power, road and surge demonstration (GATE-DEMO-09) consumes §21's `SiteResilienceEnvelope` (GATE-ASSET-02) and §31.13.
- **I3 (§17–§20).**
  - §19's ADR-PN-01 should cite §24's `ApplicableRuleSet` (ADR-LAW-04) for later acts.
  - §25.4 now names §19's `SurplusDisposition` (ADR-PN-13) and reads amount, recipient, route and rule as-is. No change is needed unless those fields are renamed.
  - D29's workbench accounting side is ADR-ACCT-06 / GATE-ACCT-SETTLE-01.
  - D24's cash and obligation decomposition should map onto `CorrectionIntent`'s predecessor and revised event sets.
- **I5 (§32).** §29.12 reuses `CrossingContract` and `VerificationStatus`. R3-R11's "arithmetically reproduced" is a `ScriptRun` on a `SourceInspected` claim. If the lead wants a sixth level, it belongs in §32.4's enum, not a second one. `CrossingContract.producer` is the FMT-CLOSURE-1 digest.
- **Lead: §35 and §41.**
  - Rows and beads for GATE-DEMO-05 (§25.8), GATE-DEMO-06 (§31.11) and GATE-DEMO-10 (§29.11).
  - New gates with their requirement-J class:
    - blocks: GATE-REPRO-01 (admission, re-pin), GATE-BUILD-01 and GATE-SHIP-01 (M1 exit, release), GATE-STORE-01 (M2 real-size replay), GATE-WORK-03 (preparation bookings), GATE-LAW-APPLY-01 (edition-backed law checks, M1–M2), GATE-ACCT-CORR-01 (M3's first correction), GATE-DEMO-05 (M2 exit);
    - disables: GATE-ASSET-02 (resilience cards), GATE-ACCT-SETTLE-01 (settlement outputs to FA), GATE-DR-01 (Shadow tenants), GATE-DEMO-10 (continuity export, Shadow tenants), GATE-DEMO-06 (surface-backed cards), GATE-CAL-01 (finite radii), GATE-PHYS-02 (core outputs, M1);
    - selects: GATE-ACCT-TAX-01 (after-tax endpoint) and GATE-SUITE-01 (rerun set).
  - GATE-FA-LAB-01 now covers cases (1)–(9) and (14)–(20).
- **Lead: App. I.4.** Add DECL rows if part-declared sub-families are to be listed:
  - 116–118 → 3;
  - 196 → 3, 197 → 4;
  - 522 → 7;
  - 523, 528, 529 → 8;
  - 542 → 8, 543 → 4, 544 → 3.
- **Lead: App. L.** R3 URLs:
  - DS15 https://www.osha.gov/laws-regs/regulations/standardnumber/1910/1910.1048
  - DS16 https://www.osha.gov/laws-regs/standardinterpretations/2005-07-08
  - DS17 https://www.ontario.ca/laws/regulation/r26373 (with DS05 https://www.ontario.ca/laws/regulation/110030)
  - DS11 https://www.flsenate.gov/Laws/Statutes/2026/497.607
  - Angelopoulos and Bates https://arxiv.org/html/2107.07511v6 (R3-S08)
  - FA, FrankenSim and dsr facts are from local clones, which have no public URL (R3-S01's retrieval limit).
- **Lead: App. H.**
  - `registries/airlocks.toml`: effect class, budgets and sandbox envelope per (lane, operation).
  - `registries/trust_base.toml` (FMT-TRUSTBASE-1).
  - Closure archive rows (FMT-CLOSURE-1).
  - `fa_verbs.toml`'s new row `post --prior-period-error --dry-run --plan-out`.
  - `franken-stack.lock` FD-DSR-00 and full-id fields.
- **Lead: spine §S9 / §S10.**
  - Modules `fdcare-core::rights`, `fdcare-runtime::{recovery, suite, storage}`; no crate.
  - Block 510–549's spares are now 545–549 only.
- **Lead: verbs (§28 `verbs.toml`).**
  - `fdcare asset resilience`
  - `fdcare workforce exposure`
  - `fdcare finance correct`
  - `fdcare finance tax-path`
  - `fdcare recovery status|drill`
  - `fdcare suite status`
  - xtask `closure archive|rebuild`, `check-profile`, `check-trust-base`, `evidence bundle`
- **Lead: Part VI OPEN table.** OPEN-ASSET-5, OPEN-WORK-5, OPEN-LAW-6, OPEN-ACCT-7, OPEN-ACCT-8, OPEN-SUB-5, OPEN-SUB-6, OPEN-SUB-7, OPEN-FSIM-7.
- **Lead: App. D formula checks.**
  - Split-conformal k = ⌈(n+1)(1−α)⌉: 6 → 7 (unbounded, 6/7); 19 → 19.
  - Bi = h·L_c/k ≈ 0.44 on the stated ASSUMED inputs.
  - Storage layout: 0.224 / 0.671 GiB; 3.58 MiB.
  - FMT-FAKEY-1 at 61 B.
  - Exposure fixtures: 0.075, 0.45, 0.09375, 0.675, 0.7875 ppm.
  - Correction chain −20, +5, 0 → 85.
  - After-tax 60 vs 80; settlement 8,500 + 1,500 = 10,000.
  - Calibration budget 61 runs.
- **Owner routing (upstream asks).**
  - UA-FA-22: IntentOutcome read verb.
  - UA-FA-23 and UA-FSIM-27: fetchable refs containing the pins.
