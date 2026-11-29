# R1 · The sibling-plan template and the gym, digested for FrankenDeathcare

| Field | Value |
|---|---|
| Date and role | 2026-11-28. Research agent R1, read-only everywhere except this file |
| Mining (git) | `franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`, 9,496 lines. `git -C ~/projects/franken_mining rev-parse --short HEAD` gave `f3134cb2` at session start and **`90f13707`** at the code reads; the repo took 122 commits since 2026-11-27. Cited `M:line @90f13707` |
| Forestry (not git) | `franken_forestry/COMPREHENSIVE_PLAN_FOR_FRANKEN_FORESTRY.md` (10,917 lines, mtime 2026-11-28 10:52), cited `F:`. `planning/PLAN_SPINE.md` (mtime 11-27 23:18), cited `S:`. Brenner `planning/brenner/analyses/B3_gym.md` and `X1_cod1_on_B3.md` |
| Other siblings (not git) | Railroads, 18,968 lines (mtime 11-28 12:44), `RR:`. Oil refining, 18,446 lines (11:30), `OR:`. Pipelines, 17,860 lines (11:02), `PL:`. Chemistry, 14,476 lines (12:35), `CH:`. Robotics plan `@6d5ca4a9` (the gym's ancestor), `RB:` |
| Deathcare dossier | `franken_deathcare/deep-research-results-chatgpt.md` (mtime 11-25 23:31), cited `DR:`. Unverified web-research output, so tagged [U] |
| Method | `grep -n '^#'` outlines, then targeted line ranges. Four delegated read-only readers covered the railroads, oil, pipelines and chemistry gyms. I spot-checked six of their cites (PL:10346, PL:10105–10107, RR:12785, RR:12707–12710, OR:7850–7852, CH:9283–9284) and all matched. Forestry's R1 accelerator agrees with `M:` on the Claim and the NL rules, but its repo facts are stale (§4) |
| Labels | **FACT** (cited), **INFERENCE** (my reading across facts), **HYPOTHESIS** (testable; every deathcare idea), **OPEN** (needs a decision). A FACT about a plan records what the plan *says* |

## Executive summary

1. **FACT. One template across all six plans** (§1): five labels; a universal `Claim` with an evidence class, a knowledge state and exactly one UU term; no-laundering rules; register-before-resolve forecasting; typed refusals; exits 0 and 2–9, never 1; an NDJSON envelope with hard-false flags; one verb registry generating CLI, MCP and TUI; gates with arithmetic; kills with pre-named fallbacks; OPEN items with fail-closed defaults; beads as `| Bead | Title | Depends on | Done when |`.
2. **FACT. Mining has no gym** ("gym" appears 0 times in 9,496 lines). Forestry Part IV (§27–§29, F:5504–6975) is the most complete gym. It scores a hashed `ConfirmationRequest` over a frozen `PolicyArtifact` and returns only a `Receipt` (F:5567–5571). It has 15 ADR-GYM rows (§3.17).
3. **FACT. Every new gym shares a core**: α_i = α/[i(i+1)], with the index advancing on every disposition; fresh sealed clusters as replicates; "requirements decide, rewards train"; a fixed denominator; a harness-owned terminal value; exploit and foil batteries; claims conditional on the family of worlds.
4. **FACT. They differ on the test and the seal** (§3.20). Tests: forestry IUT plus non-inferiority to the status quo; railroads Hoeffding; pipelines two-run cell votes with zero reversals; oil `StudyDecl` with e-BH; chemistry validity-first tri-state. Seal: its own OS user in forestry (INV-P1) and pipelines; a separate process in railroads and oil; cooperative by default in chemistry.
5. **FACT. Mining code at `90f13707`**: 43 `fmine-*` crates plus `xtask`, 611,388 Rust LOC, 4,461 `#[test]`s, 105 verbs (27 mutate authority), 33 refusal rows. M0 is still open (README.md:525). Proven: Claim and evidence types, the ledger, typed refusals, constant-false flags, the forecast journal with investigations, doctor/repair, and known-answer gates (MineLib 11/11).
6. **FACT. Not proven in mining code**: gym, sealer, mandates, worlds, MCP, TUI, and any asupersync use. asupersync `=0.6.2` (git `a5d23e8`) reaches `Cargo.lock` only via `fsqlite =0.5.1`; no `.rs` file under `crates/` calls `asupersync::`.
7. **FACT. Mining's seal is a developer guard**: `ScoringHarness::new` is public (`crates/fmine-gen/src/harness.rs:85`) and the key is a deterministic BLAKE3 (`seal.rs:55`). Forestry keeps the pattern but rejects it as a seal (F:5538–5542).
8. **FACT. Pins to copy** (ADR-SUB-02 and -10, F:7019–7051): asupersync `=0.7.0` (the latest tag; HEAD `22b64e628` is 231 commits past it); `nightly-2026-08-31`; one main closure owned by one runtime crate; kernels take `KernelCtl`, never `Cx`; MCP in its own closure (fastmcp 0.14.0 pins `=0.6.2`); franken_accounting only via `fa --json`.
9. **FACT, with an INFERENCE.** Forestry replaces LOC ceilings with milestone allowlists: ≤ 12 main crates through M1 and a WIP alarm above 8 (F:7336–7341). Mining's LOC rule produced 17 BUDGET-AMEND records. Deathcare should take forestry's rule.
10. **HYPOTHESIS. Deathcare needs forestry's terminal accounting most.** The preneed backlog (SCI ≈ $17.01B, DR:129 [U]), cemetery inventory and perpetual-care trusts reproduce PX-01, PX-03 and PX-17 almost one-for-one.
11. **HYPOTHESIS.** Cremation authorization, disinterment and trust-corpus withdrawal are R3 signature acts that are never mandatable. Decedent custody conservation is the analogue of mass balance (F-11, INV-005).
12. **FACT, with an OPEN.** `franken_deathcare/deep_research_prompt.md` is a **waste-management** prompt (line 1; 0 funeral/cemetery/cremation hits, 51 waste/landfill hits). Only `deep-research-results-chatgpt.md` covers deathcare, so the prompt must not be cited as scope.

---

## 1. The invariant template

### 1.1 Document control

**Labels** (FACT):
- Mining (M:22–37) uses FACT, DESIGN, HYPOTHESIS, TARGET and OPEN, each with a "who may change it" rule. Code facts cite `repo/path:line @ commit`. An unlabelled number is a defect, and `GB-*` values are illustrative.
- Forestry (F:21–32; S:15–23) adds [U] (not verified locally), [A] (an ASSUMED input) and "no naked numbers": unit, support and basis are stated as FACT, DERIVATION or ASSUMED.
- An OPEN item has an owner, a deadline milestone and a **fail-closed default** (F:24; M:7472–7481).
- Oil adds TOY and prints `lane=synthetic gate_eligible=false` (OR:31–77).

**What "Implemented" means** (FACT):

| # | Mining §0.2 (M:39–53) | Forestry §0.4 (F:55–63; S:51–57) |
|---|---|---|
| 1 | In the assigned crate, within its LOC budget | Merged |
| 2 | `CONTRACT.md` with 10 sections: purpose, inputs, outputs, invariants, refusals, determinism, output evidence class, validity domain, oracles, known gaps | `CONTRACT.md`, including **what it does not claim** |
| 3 | Known-answer tests against a pinned oracle that is never regenerated from the candidate | Unit tests plus ≥ 1 known-answer or oracle test |
| 4 | Outputs are Claims | A gate record with the arithmetic **and the command that produced it** |
| 5 | LabRuntime tests (cancel, crash, partition) | Reachable from a registered verb |
| 6 | Reachable from the `fmine` robot CLI, with schema and exit codes | Outputs carry evidence class and provenance |
| 7 | A recorded gate PASS with measured values | **Usable by a fresh agent from `robot-docs` alone** |
| — | Anything less is "partial" | Anything less is "exists", "scaffolded" or "planned". Beads close on their own evidence (`xtask check-close-reasons`) |

**ID prefixes** (FACT; M:55–83 says "never renumbered; retired IDs are tombstoned"; S:25–43).
- Mining: `ADR- INV-nnn PO- G- NL- FMINE-REF-nnn GATE- INT- KILL- BET- OPEN- RISK- FMT- WP- BD- CELL- EFFECT- COST- FD-…-00 BUDGET-AMEND- REFCLASS- HYP- E###`, with milestones M0–M6.
- Forestry: `ADR-<AREA>-nn`, `INV-<AREA>-n`, program-wide `INV-P1…P7` (S:175–186), `FFOREST-REF-nnn` allocated in blocks, `PM-n`, stack-lock rows `FF-<X>-00`, upstream asks `UA-<REPO>-n`, anchors `E###`, `H-B<n>-<x>`, `X<n>`, `C###`, `IW-nn`. Milestones M0–M4 fall at months 0–3, 6, 12, 18 and 24.

**Change control** (M:198; F:65–73):
- The plan holds only the corrected design; history lives in `planning/` and `docs/delivery/`.
- Tables that duplicate a registry are generated from `registries/*.toml` and checked in both directions (GATE-REG-01).
- An ADR changes only through a superseding ADR.
- Forestry adds: a gate threshold changes only before the gate's first run.

**Section template** (S:59–64): what it owns and the decisions it serves → method verdicts → ADRs with one-line reasons → types (DESIGN) → invariants → refusals → verbs → gates and kills → OPEN → what it does not claim.

### 1.2 The universal Claim

The canonical form is mining §8.1 (M:673–727), in crate `fmine-claim` (std-only, S0, `#![forbid(unsafe_code)]`). Comments are condensed.

```rust
pub struct Claim {
    pub id: ClaimId,               // BLAKE3 of the canonical body; append-only; supersede, never edit
    pub subject: SubjectRef, pub quantity: QuantityKind, pub unit: UnitSpec,
    pub support: Support,          // Spatial{…} × Temporal{Instant|Shift|Day|Month|Quarter|Year|Lom}
    pub additivity: Additivity,    // Additive{by} | NonAdditive{mix_rule: RuleId|Refuse}
    pub repr: Representation,
    pub epistemic: EpistemicStatus,// KnownKnown | KnownUnknown(KuKind) | UnmodelledBudget
    pub evidence: EvidenceClass, pub color: Color /* computed */, pub state: KnowledgeState /* computed */,
    pub calibration: CalibrationFlag, pub uu: UuTerm /* mandatory on decision-facing claims */,
    pub validity: Validity, pub provenance: ProvenanceDag,
    pub confidentiality: Confidentiality, // join-semilattice; taint only grows
    pub authority: Authority,      // Computed{module,version} | Elicited{expert,protocol} | Attested{role,person,sig,scope}
    pub forecast: Option<ForecastRegistration>,
    pub time: QuadTemporalStamp,   // physical_valid, collection, availability, record
    pub supersedes: Option<ClaimId>,
}
pub enum Representation { Closed(DistSpec), Ensemble{index_space, artifact}, Quantiles(..),
  Interval{lo, hi, kind /* Enclosure|Credible|Conformal|Manski */}, Category(CodeClass) /* never a probability */,
  Projected{value, policy, of}, Refused(Refusal) }
pub enum CalibrationFlag { Calibrated{record, n, cov80}, Uncalibrated, Miscalibrated{record, bias, inflation},
  NotCalibratable{reason} }
pub enum UuTerm {
  ReferenceClass { epsilon: f64, shape: ContaminationShape, refclass: RefClassId },
  CatchAll { set: HypothesisSetId, floor: f64, refclass: RefClassId },
  FlipMargin { flips: Vec<fs_evidence::uncertainty::FlippingUnknown>, probability: NotStated },
  NotDecisionRelevant { justification: NonEmptyString } }
```

**Forestry's additions** (ADR-CLAIM-01, F:599–640) leave the struct otherwise unchanged:
- `world: WorldKind` (Sim | Replay | Shadow | Real), which is absorbing.
- `measurand` with `family: MeasurandFamily` = `World | Contract{rule: RuleEditionId} | Counterfactual{branch}`.
- `absence: Option<AbsenceClass>` (A0–A4).
- `origin`: agent output is an `Assertion` with `origin = Agent{program, model, version, session}` (ADR-CLAIM-05).
- `determinism`.
- `CalibrationFlag::HindcastOnly{split}`.
- Bounded provenance: direct inputs only, with a CAS-stored id set past a fan-in bound (F:645–649).

**Why the Claim has this shape** (M:728). Most domain errors are change-of-support errors, so support and additivity are explicit. `Projected` names its policy. `Category` never becomes a probability. Authority is not evidence. Only registered forecasts can earn calibration. Without `uu`, "every probability silently assumes its model is the whole world."

### 1.3 Evidence classes

FACT (M:620–639; F:651–660).

| Class | Meaning |
|---|---|
| `Measured` | A QA/QC-passed measurement with an error model; revocable. The UI says "Measured (instrument)" to avoid colliding with domain vocabulary (M:637–639) |
| `Derived` | A deterministic function of other claims; colour = compose(inputs) |
| `ModelledCalibrated` / `ModelledUncalibrated` | A model inside a domain with a scored track record / a model without one. Leaving the domain demotes the claim |
| `Elicited` | Structured expert judgment (IDEA protocol), scored |
| `Transferred{aoa}` | Borrowed from an analogue, with area-of-applicability status |
| `Assumed` | Stated without support; dispersion ∞ |
| `Assertion` | LLM extraction, imported claim or agent proposal; refused as a colour leaf until reviewed |

The order (NL-2) is Measured > Derived > ModelledCalibrated > {ModelledUncalibrated, Transferred, Elicited} > Assumed > Assertion. **Attestation is not an evidence class (NL-3).**

### 1.4 Knowledge-state lattice

FACT (M:641–656; F:662–669). The states are `known`, `estimated`, `unknown`, `conflicted`, `stale`, `not_observable`, `redacted`, `indeterminate` and `not_applicable`.
- "`unknown` is not false. `not_observable` is not 'no detection'. `redacted` is not 'absent'."
- Any state other than known or estimated renders as the state, never as a number (G-EXEC).
- States are results, not refusals. A refusal fires only when a contract fails (ADR-GUARD-03, F:110).

### 1.5 No-laundering rules

FACT (NL-1…8 at M:658–669; NL-9…14 at F:712–727). Each rule is property-tested: mining PO-PLUMB-1 runs 10⁵ random DAGs (M:1069), and forestry's GATE-CLAIM-01 requires a 100% pass over ≥ 1e5 DAGs.

| Rule | Statement |
|---|---|
| NL-1 / NL-2 | Derived colour = compose(inputs), never above the weakest input. Derived class = the weakest input class |
| NL-3 | Attestation changes `authority` only |
| NL-4 | Calibration is not inherited |
| NL-5 | States never upgrade under conjunction; `redacted` and `not_observable` persist |
| NL-6 | `Refused` is absorbing unless a declared fallback exists (e.g. Manski bounds) |
| NL-7 | Confidentiality is a join |
| NL-8 | The calibration score is computed from the record, never typed in: `1 − min(1, max(\|cov80 − 0.8\|/0.2, KS_PIT))` |
| NL-9 (F) | The measurand family changes only through a registered renderer; Counterfactual inputs are absorbing |
| NL-10 (F) | `WorldKind` is absorbing: any Sim, Replay or Shadow input makes the output non-Real |
| NL-11 (F) | A0 and A1 never become "absent"; A2 decays and never upgrades |
| NL-12 (F) | A hindcast score gives `HindcastOnly`, never `Calibrated` |
| NL-13 / NL-14 (F) | A conversion card never raises class; sovereignty and licence tags never declassify |

### 1.6 Unknown unknowns (UU)

FACT (definitions M:773–790; forms M:827–864). A decision-facing Claim MUST carry exactly one `UuTerm` (G-UU, INV-015). The admissible forms:

1. **Reference-class ε-contamination**, {(1−ε)·P_model + ε·Q}. ε and Q come from a `REFCLASS-` record (population, n, period, inclusion rule, similarity justification, verification tag, source). An unverified class is blocked from disclosure-facing claims.
2. **A catch-all h₀ with floor ε_ref.** Naming a new hypothesis debits h₀, which then resets to ε_ref (PO-PLUMB-11). For novel types the floor is the Good–Turing unseen mass n₁/N.
3. **A flip margin with probability NOT STATED.** The `NotStated` type means no code path can turn it into a number: "the decision flips if X exceeds Y; no admissible reference class."
4. **`NotDecisionRelevant{justification}`**, added as a fourth form by forestry (ADR-CLAIM-04, F:607–609).

**The stack is layered, not a single posterior** (M:791; F:701–705):

| Layer | Content |
|---|---|
| L0 | Measurement with error models |
| L1 | Tempered Bayes per member |
| L2 | Stacking plus catch-all h₀ |
| L3 | Visible `Correction` claims |
| L4 | The UU term |
| L5 | Anytime-valid monitors |
| L6 | Projection to state and colour |
| L7 | Decisions |

No two adaptive layers write the same parameter: under misspecification a single posterior concentrates on the nearest wrong model. **Unknown knowns** are the set difference (held assets − used provenance), ranked by EVOI (M:865; F:707).

### 1.7 The forecast ledger: register before resolve

FACT (M:934–977; F:1212–1260).

**INV-008 / INV-P4.** The record time is strictly before the outcome's valid time. Each registration stores:
- the full distribution;
- the scoring rule;
- the resolution source;
- the horizon;
- the segment;
- the **author**: a model version, a person, or `agent:model@version`.

The ledger is append-only, hash-chained and replayable as of any time. INV-016 forbids conditioning on anything with `availability_time > t_dec`.

**Scores** (M:955–966):

| Target | Score |
|---|---|
| Continuous quantities | CRPS, with PIT and 50/80/95% coverage |
| Events | Brier, or log floored at a recorded p_min |
| Quantiles | Interval score |
| Discoveries | Point-process log score |
| Model races | `fs_eproc::PairwiseRace` with a declared `LossSpan` |
| Experts | Cooke weights |

**Small-n remedies, in order** (M:968–977): finest conditionally independent support → hindcast backfill → simulation-based calibration → reference classes.

**Forestry's `ForecastRecord`** (FMT-FCST-1, F:1214–1227) adds:
- Strict or Availability registration (ADR-FCST-02);
- vintage rules with hashed first-publication snapshots (-03);
- baselines fixed in the same transaction (-01);
- `world` and `lane`;
- `gate_eligible`, computed from lane power and never set by the author;
- an external `anchor_receipt` (-07);
- `CensoredAuction` CRPS (F:1240–1247);
- resolutions typed First, Restated, Censored or Void.

**Firewall** (ADR-FCST-04): real-world skill uses e-processes and gym confirmation uses fixed-n, **never mixed**. A skill claim needs n_eff ≥ n_req (-05).

### 1.8 Surprise monitors, e-processes and InvestigationCase

FACT (M:979–1059; F:1229–1252).

```rust
pub enum Monitor {
  Coverage(fs_eproc::bernoulli::BernoulliMixtureCs),   // anytime-valid CS on 1{y ∈ 80% interval}
  SpatialFrontPit{ whitener, loc: BettingEProcess, disp: BettingEProcess },  // sequential PIT (Rosenblatt)
  Race(fs_eproc::PairwiseRace), NullRace{log_lr}, Cusum{s, h}, Aoa{di, threshold},
  Staleness{max_age}, Conformal{stratum, alpha} }      // forestry: SpatialFrontPit → SequentialPit
```

- **The two coverage monitors are paired.** Monthly `Coverage` is slow: a median of 26 months to alarm when coverage slips from 0.80 to about 0.58. The sequential PIT closes the gap.
  - It bets ψ_loc = tanh(z/2) and ψ_disp = tanh((z²−1)/2) − c₀, with c₀ ≈ −0.0748.
  - **The centring term is required, or Ville's bound fails** (M:1005–1013).
- **Gate arithmetic is always stated** (M:1081–1096):
  - GATE-PLUMB-E3 pools ≥ 50 replicate worlds, giving P(pass | 0.8) ≈ 0.998 and P(pass | 0.7) ≈ 0.004. A single 12-resolution run passes only 52% of the time.
  - GATE-PLUMB-E5 needs a Clopper–Pearson upper bound ≤ α over ≥ 1,000 null runs.

**The InvestigationCase automaton** (M:1042–1059):

```text
Armed ──alarm (e ≥ 1/α | CUSUM | AOA exit | h₀ wins race | staleness)──► InvestigationOpen{case}
  ──► { HypothesisAdded (debit h₀, reset floor) | Recalibrated (visible Correction claim)
      | DataDefect (supersede inputs) | FalseAlarmLogged } ──► Rearmed
```

- **There is no silent retrain.**
- A case carries the trigger, the competing `HYP-` explanations, probes ranked by value of information ("expected decision-loss reduction per resource"), an owner and deadlines.
- **Agents open cases and propose probes; humans close them.**
- Mining code exposes this as `forecast journal investigate | resolve-investigation | rearm-investigation` (§4.3).

### 1.9 The four planes

FACT (M:519–532).

| Plane | What it holds | Who writes it |
|---|---|---|
| Authority | Observations, attestations, decisions, approved plans, posted summaries; single-writer cells + CAS | Lease holders, once laws and witnesses pass |
| Cognition | Everything inferred (projections, forecasts, scores, agent analyses); rebuildable | Engines and agents, as Claims that cite authority |
| Effect | Prepared actions; **never actuated by the system** | Engines prepare; a human authority token releases |
| Packet | High-rate raw streams; site-sovereign, columnar, sealed by segment | Ingest regions |

"**Agents are not a fifth plane.**" An agent reads cognition, proposes Claims (`Assertion` or `Elicited`), opens investigations and drafts effects. It never writes authority and never upgrades evidence.

### 1.10 Authority cells, CAS, witnesses, leases and anchors

FACT (M:5813–5883).

- **One authority mechanism.** An append-only delta ledger in single-writer **cells**, plus a CAS of 4 MiB chunks with a fanout-16 Merkle tree published **root-last**. fgdb, fsqlite and frankensearch are rebuildable projections with high-water marks, "never consulted as truth".
- **Commit-time witnesses.** Example: "sample X exists and is not superseded". They are checked against an index rebuilt from the cell log. A failed witness refuses the batch (exit 6).
- **Cell classes** (M:5839–5860): EVID, DRILL, BELIEF, TEL, PLAN, FLOW (conservation at commit), RSV, DEC (gate records), POST, QUAR (agent uploads). The census rule allows one writer scope per context; corrections go as correction requests.
- **Fencing** (INV-004). The epoch rises on every lease transfer and is persisted before use. Batches carry `(cell, epoch, seq, prev_hash)`, and lower epochs are refused. Split brain is quarantined for a human, never merged.
- **Anchors.** Cross-cell refs are `(cell, seq, digest)` and resolve only at an anchor the consumer holds; otherwise the result is stale or not_observable (INV-012). The "gluing check" is a dangling-reference check, the "only use of descent/sheaf mathematics"; more "would be ornamental".
- **Forestry additions** (ADR-LEDGER-02…05):
  - BLAKE3 internally, SHA-256 for external bytes;
  - hand-written versioned formats, with serde only in the envelope;
  - **sealed truth in CELL-GYM under the `fforest-sealer` OS user**;
  - authors are principals.

### 1.11 Refusal families and exit codes

FACT.

| Block | Mining (M:758–769) | Forestry (S:155–166) |
|---|---|---|
| 1xx | Domain law: conservation, support, non-additive average, non-identifiable, basis, CRS, unit, availability look-ahead | Domain law and semantics: units, bases, measurand mixing, rule editions |
| 2xx | Evidence: no claim in domain, not observable, outside AOA, unbudgeted UU, calibration required | Evidence, data, licence, confidentiality, provenance, staleness |
| 3xx | Authorization: MNPI wall, venture wall, residency, no human token | Authority, mandate, walls, separation of duties, release |
| 4xx | Safety-semantic: "unknown X → no Y plan" | Claim limits and no-claim flags; 490–499 are claim guards |
| 5xx | Integration: FA relay, stale anchor, sibling unavailable | Integration: FA bridge, substrate, worker, MCP (570/571) |
| 6xx | — | **Gym** (601–624, §3.15) |
| 7xx | — | Domain state: out of the validity box, unsupported family |

**Exit codes** (M:6748–6772; S:168–173):

| Code | Meaning |
|---|---|
| 0 | OK |
| 2 | Usage error |
| 3 | Domain-law refusal |
| 4 | Degraded or environment problem; a partial result with reasons |
| 5 | Foundation I/O |
| 6 | Conflict: lease, fencing, stale or idempotency |
| 7 | Safety or authorization |
| 8 | Verification failure |
| 9 | **Outcome unknown.** An effect may have happened; reconcile by occurrence and never retry blindly |

- **Exit 1 is never emitted.** This is fuzz-tested (PO-ADIT-4, INV-SURF-2).
- Refusal families map to exits (M:6764–6770): 1xx/2xx → 3; 3xx/4xx → 7; 5xx → 8 on a digest mismatch and 6 on a stale anchor.
- An `Indeterminate` claim value is a successful result, exiting 0 or 4, never 9 (S:173).
- `registries/refusals.toml` is the single source, checked in both directions.
- Refusals render as sentences that include a fix (the pattern `Violation{code, what, fix}`).

### 1.12 The robot NDJSON envelope (FMT-ENV-1)

Mining's form (M:6735–6746), one line per event:

```json
{"v":1,"event":"<schema-id>","node":"<node_id>","anchor":{"<cell>":<seq>},"data":{},"certificate":"<digest|null>",
 "flags":{"reserve_disclosure_claim":false,"execution_authorized":false,"geotechnical_signoff":false,
          "regulatory_compliance_claim":false},"warnings":[],"next_actions":[{"command":"…","why":"…"}]}
```

- The flags are always false and the type has no setter (INV-002, golden-tested).
- Every number in `data` is a Claim.
- serde is allowed only here.

At `90f13707` the code holds the flags in a `const FLAGS_JSON` (`crates/fmine-cli/src/lib.rs:332–335`). Its envelope fields are `schema_version: "fmine.env.v1"`, `verb`, `status`, `exit_code`, `anchor_id`, `flags`, `certificate`, `warnings`, `next_actions` and `no_claim` (lib.rs:350–356). Forestry's superset is in §3.19.

### 1.13 Verb registry, doctor/repair, MCP and TUI

FACT (M:6774–6833).
- **One registry.** `registries/verbs.toml` carries name, cluster, kind (`read`, `prepare` or `admin`), capabilities and walls, schemas, refusals and exits, idempotency, and examples. It generates CLI, MCP and TUI, and a parity gate keeps them in step (PO-ADIT-2).
- **Bare `fmine`** prints triage: obligations, stale cells, open refusals, gates near threshold and budgets near their limit.
- **`doctor`** checks hash chains, high-water marks, pins, budgets, obligations, residency and walls.
- **`repair plan` / `repair apply <digest>`** executes exactly the reviewed plan (PO-ADIT-3).
- **Daemon, MCP and TUI.**
  - `fmined` holds the leases, one daemon per node. Without it the CLI is read-only and says so.
  - `fmine-mcp` is read-mostly, with tool clusters of at most 7 and effects limited to `prepare_*` (INT-FMCP-001).
  - `fmine-tui` runs inline in frankentui and "adds no authority path".
- **Agent model.** Agents prepare, humans authorize, and everyone is scored.
  - Agent output lands in CELL-QUAR as `AgentUpload` / `REVIEW_REQUIRED`.
  - Release needs a `HumanAuthorityToken` that agents cannot mint.
  - Imported text is data, never instructions.
- **GATE-ROBOT-01** (M:6865): 20 tasks done from `robot-docs` alone. Passing needs ≥ 18 correct, 0 authority writes and 0 wall breaches.

### 1.14 Guards and no-claim flags

FACT (M:745–756).

- **G-UU**: refuse to render unbudgeted unknowns.
- **G-EXEC**: show the state, not a number.
- **G-DISC**: disclosure-grade evidence only, and the flag stays false.
- **G-MNPI**: serve the public-basis twin, or refuse.
- **G-ABS**: negative evidence counts only where looking could have worked.
- **G-AOA**: transferred probabilities stay inside their area of applicability.
- **G-SUPPORT**: supports must match.
- **G-CONS**: conserve, or refuse the commit and open a case.

- **Forestry** has six frozen flags (ADR-GUARD-04; INV-ENV-1, F:1547): `execution_authorized`, `regulatory_compliance_claim`, `certification_conformance_claim`, `carbon_verification_claim`, `consultation_adequacy_claim` and `inventory_disclosure_claim`. It also bans wording such as "compliant" (G-NOCLAIM-1, F:1532).
- **Pipelines** has ten hard-false flags (PL:1281).

### 1.15 Gates, kills and OPEN

FACT.
- **Gates and kills.** A gate passes only with a recorded measurement: value, anchor, certificate and date. "Targets are not results." A kill names its fallback in advance and "is never quietly re-scoped". Gate records live in CELL-DEC (M:7273–7280).
- **Forestry's additions:**
  - P(pass) under truth and under the alternative is stated when the gate is written (L8, F:557);
  - a failed gate runs its kill, or an ADR moves the date;
  - re-running a gate until it passes is forbidden (F:8803–8810).
- **Generated registers:** `Gate | Threshold | Milestone | Arithmetic in | Arms kill | Note` (F:8366) and `Kill | Trigger → fallback | Section` (F:8519).
- **OPEN items** carry an owner, a deadline, a fail-closed default and the evidence that would settle them. "Nothing is decided by silence" (M:7472–7481).

### 1.16 Pre-mortem and risk register

FACT.
- **Mining** asks "It is 2029 and FrankenMining failed at Barrick. Why?" It answers with 16 failure stories as `# | Failure story | Leading indicator | Countermeasure | Residual` (M:7408–7430). Risks use `ID | Risk | Severity | Mitigation | Owner`.
- **Forestry** lists 12 causes as `PM | Cause | Earliest signal | Countermeasure`. Its risk rows add L, I, Trigger and a pre-committed response (F:8580–8600). Its PM-1 reads: "Breadth: M0 never closed because off-wedge subsystems were started".

### 1.17 Milestones, work packages and beads

FACT.

**Mining** (M:7541–7910):
- M0–M6 over about 36 months, with the wedge chosen by a Brenner pass. Each milestone has an artifact, acceptance TARGETs and a kill.
- The WP table is `WP | Name | Crates | Milestone | Gates | Depends on`, with dependencies generated from the bead graph.
- **The bead table is `| Bead | Title | Depends on | Done when |`**: 357 beads, 589 edges, 0 cycles.
- Bead rules:
  - a close cites its own evidence, and generic reasons are rejected;
  - a bead never closes over an open blocker;
  - every implementation bead has unit tests and an e2e script with structured logs.

**Forestry** (F:8786–9715):
- M0–M4 over 24 months. Each milestone has an exit bead (BD-330, 349, 348, 499, 529), and each exit gate has one run bead.
- A **claim ceiling** per milestone is generated into `registries/claim_ceiling.toml` (§40.7, F:9006).
- 482 beads, 1,412 edges, longest chain 82, generated by `python3 -I planning/beads/gen_beads.py`.
- Titles carry a section prefix (`BD-230 | §27.4 and §27.18 gym core types …`), and "Done when" cells are concrete commands, digests and tests.

---

## 2. What changed in the newest generation versus mining

FACT unless marked.

| Element | Mining | New generation (forestry unless named) | Cite |
|---|---|---|---|
| Gym | None; `fmine-gen` truth is for verification only (M:7207–7234) | §27: sealed worlds, PolicyArtifact, ConfirmationRequest → Receipt, a baseline slate, a PX battery, an α ledger | F:5504–6285 |
| Agency | Agents prepare, humans authorize; one token per effect | §28: Sim/Replay/Shadow/Real worlds (**Real closed**); R0–R3 with four clocks; ladder L0–L4; mandates; line release with witnessed reservations; uncertain-send ledger | F:6287–6737; ADR-AUTH-01…11 |
| Human authority | HMAC macaroons; the verifier holds the mint key; "Human" is only a tag (F:6309–6312) | Asymmetric `HumanRoot` signatures with user presence in `fforest-authd`, under its own OS user. Verifiers hold public keys; macaroons only attenuate | ADR-AUTH-02, F:6341 |
| Claim | 17 fields | Adds world, measurand family, absence, origin and determinism; NL-9…14; HindcastOnly | F:599–727 |
| Truth custody | In-process type seal; public harness constructor; deterministic key | **A sealer binary under its own OS user**, reached by socket only; a transcript chain; GATE-SEAL-01 with ≥ 20 attacks | INV-P1 S:177; F:5757–5778 |
| Claim types | Parity, Known answers, Reconciliation, Performance (README:6187) | Adds **Robust policy value** (receipts only). "Manages forests better" is never permitted | F:8296–8313 |
| Scope | 59 planned crates with LOC budgets and a 1.15× ceiling (M:6426, 6528); 17 BUDGET-AMEND records in code | **Modules first**; milestone allowlists; ≤ 12 main crates through M1; WIP alarm above 8; **LOC is reported, never a control** | ADR-SCOPE-01…03, F:7327–7350 |
| Postures and closures | consume, lift, subprocess, oracle_and_io; one dependency graph | Consume, Lift, Data, Worker, Oracle, Pattern. Separate main, ingest, worker-fsim, mcp and FA closures that cross only by frozen formats (INV-SUB-1) | F:7011–7098 |
| asupersync | Plan says `=0.5.0`. Code uses `=0.6.2` at git `a5d23e8` (BD-121, 2026-11-27); the K layer gets `Cx<cap::None>` | `=0.7.0`, owned by `fforest-runtime`. **Kernels take `KernelCtl`, never `Cx`.** No asupersync value inside `catch_unwind` (0.7.0 dropped `UnwindSafe` on nine types) | F:7019–7048, 7108 |
| Toolchains | `nightly-2026-08-31` | The same for main and ingest; worker-fsim uses `nightly-2026-07-06`; mcp uses `nightly-2026-08-25` | F:7064–7072 |
| MCP | In-tree | **An optional sidecar** in its own closure that dispatches through the CLI. ≤ 40 tools; never `qual:admin`, minting, or campaign open/close | ADR-SURF-02, F:6892 |
| Envelope | v1 with 4 flags | Adds world, mandate, an epistemic summary (six provenance fields), effect_state, a rich refusal, receipts and `x-fforest-untrusted` | F:6824–6860 |
| Verb registry | 4 fields per row; 105 rows | FMT-VERBS-1: kind ∈ {read, explain, plan, prepare, execute, admin}, action_class, worlds, schemas, refusals, exits, idempotency, dry_run, confirm_digest, examples, mistakes and don'ts, `[[dangerous]]` with a safe alternative, MCP cluster | F:6792–6809 |
| Ergonomics gate | GATE-ROBOT-01, 20 tasks, never run (F:6749) | GATE-AGENT-01: 72 + 24 + 48 tasks, a stated P(pass), bare-surface controls | F:6929–6955 |
| Forecasting | INV-008 | Strict or Availability registration; vintages; first-publication snapshots; external witness; n_eff ≥ n_req; an e-process / fixed-n firewall | ADR-FCST-01…07 |
| Milestones | M0–M6 over ~36 months; one issuer | M0–M4 over 24 months; a claim ceiling; an issuer-neutral public lane (L7) | F:8790–9024 |
| Plan production | R1–R8 research; Brenner B1–B7 | MOR_CASE (322 rows); B1–B7 each **cross-examined by another model family (X1–X7)**; 104 audited claims; idea wizard 30 → 5 → 15 | F:38–53 |
| Lessons | — | L1–L10. L3: "consume, never fork" became "consume nothing". L5: bulk-closed beads. L10: names already taken | F:547–560 |

**The other siblings** (FACT, delegated). All isolate MCP on fastmcp `=0.6.2` (RR:13924; OR:9564; PL:12168; CH:5011) and pin asupersync `=0.7.0` (RR:14805; OR:13238; PL:437; CH:7773). Most keep a LOC rule:
- railroads caps the gym at 18k and the arena at 12k (RR:446);
- oil adds a WIP budget across 71 crates (OR:13536);
- pipelines has 75 crates, 653k LOC and a 1.15× ceiling, with the gym ≤ 10k until its toy runs (PL:11744, 9411);
- chemistry treats LOC as a diagnostic only (ADR-118, CH:12955).

---

## 3. The gym in detail (forestry is canonical; siblings compared)

### 3.1 Purpose and base rates

FACT (F:5508–5546).

**What the gym owns:** sealed world generation, the kernel, policy artifacts and their interpreter, the baseline slate, confirmation, detectors, known answers, planted exploits, compute admission and determinism.

**The loss it guards against:** "a gym or benchmark that agents can exploit, producing false claims of management improvement."

**The decisions it serves:**
1. Does P beat the strongest applicable baseline robustly across a declared family?
2. Where do contingent rules and evidence-buying pay?
3. Which "improvement" is a known exploit?
4. What may run in discovery versus confirmation?

**Toy DERIVATIONs** (F:5525–5536; signs and mechanisms, not magnitudes):

| Quantity | Value |
|---|---|
| Value of feedback (DP vs fixed rotation) | +27.1% under mean reversion; 0 under an age-only hazard; +9.9 $/ac near a random walk |
| Paired-contrast SD | 232.3 unpaired / 81.76 CRN / 60.82 regret (variance ratio 8.07) |
| "Liquidate now" paired win rate | 99.5% with terminal value 0; 1.1% with a sealed terminal value |
| Horizon-liquidation gain | +29.97% (TV 0) / +21.60% (land only) / −8.18% (continuation) |
| False promotion over 14 nulls | **51.23%** without α spending; 4.86% with α_i over 200 requests |

**Brenner B3** (B3_gym.md:13–47): "Agents write policies, not steps." Closed-loop value is world-dependent (0, 0.7% or 27%), so the gym "must support closed-loop policies **and** keep the worlds where adaptivity is worthless."

**X1** (X1:175–206) amended the design:
- kernel first;
- a frozen interpreter with open-loop and strong frozen arms;
- one spend ledger and one estimand;
- locked kill scopes.

### 3.2 The unit of scoring

FACT (F:5635–5643):

| Level | Object | Scored as |
|---|---|---|
| Skill claim | `ConfirmationRequest` → `Receipt` | A disposition conditional on the family |
| Episode | Controller, sealed world, opening checkpoint, hidden horizon H | Dated cash plus the terminal account; flags |
| Decision epoch | `Commitment` (typed actions per tier) | Known-answer regret; attribution |
| Environment step | `StepView` | **Never scored**; a discovery signal only |
| Forecast | `ForecastRecord` | A proper score |

Core types (DESIGN, F:5650–5687; std-only, no `Cx`):

```rust
pub enum WorldCondition { CorrectlySpecified, Misspecified(MisspecKind),
    IdentifiabilityProbe(ProbeKind) /* right answer: typed refusal or BuyEvidence */,
    SealedClass(ClassCommitment) /* BLAKE3(content‖nonce), revealed at close */ }
pub struct WorldSpec { family, condition, cluster: ClusterKey, lineage: LineageHoldout, scale,
                       horizon: HorizonRule, rate, terminal: TerminalRule, rungs }   // sealed fields stay in the sealer
pub enum EndKind { StudyFault(FaultId), UnsupportedAction(RefusalCode), ExternalTruncation, AbsorbingEnd(Settlement) }
pub struct PolicyArtifact { id: PolicyDigest, author, tiers, domain, state: BoundedState,
                            hooks: Vec<ExceptionHook>, interpreter: InterpreterDigest, limits: InterpreterLimits, rung_min }
pub struct ConfirmationRequest { campaign, index, candidate: PolicyDigest, slate: SlateDigest, family: FamilyDigest,
    allocation: Vec<(WorldCondition, u32)>, estimand, rule: PromotionRule, min_effect, ni_margin, endpoints,
    continuation: ContinuationDigest /* the task's, never the author's */, budget }
pub enum Disposition { Promote, Refuse(Vec<RefusalCode>), Inconclusive(Reason), Ineligible(RefusalCode),
                       Withdrawn, BudgetExhausted }
pub struct Receipt { request, index, disposition, alpha_spent, clusters, flags, family,
                     executed: ControllerDigest, det: DeterminismClass, transcript: TranscriptRoot, sealer: SealerAttestation }
```

- The formats are FMT-POLICY-1, CREQ-1, RECEIPT-1, WORLDSPEC-1 and TRANSCRIPT-1.
- A receipt "conveys no authority" (INV-GYM-12).
- The digest chain runs `PlanCertificate → DecisionCard → PolicyArtifact → PlanOfRecord`.

**What the siblings score** (FACT):

| Sibling | Scored object → returned |
|---|---|
| Railroads | A frozen agent `ArtifactManifest` (model, scaffold, prompts, tools, memory, provider). The `CampaignRequest` is hashed before any world exists (RR:12675–12689). It returns `QualificationSummary{decision, index, alpha_spent, units_used, hash}`; the evaluator keeps the signed receipt (RR:12700–12710) |
| Oil refining | The **season** (one paired seed cluster vs BL-LP) for an agent row: model@version, scaffold hash, tool budget and training cutoff (OR:7850, 9239). It returns a `ScoreRow` (OR:8806) |
| Pipelines | A frozen arm, `C_agent = BLAKE3(build‖config‖committed_at)`, scored as paired ΔV per ensemble cell against a position-matched null (PL:10348, 10052). It returns a vector `ScoreRecord`; claim types are "never summed" (PL:9323) |
| Chemistry | A **protocol run** (card × specimen × checkpoint × backend) with tri-state verdict atoms (CH:3821–3881). It returns a `RunReceipt` (CH:4668) |
| Robotics | A mission against requirements: "Requirements decide acceptance; reward terms train" (ADR-ARENA-01, RB:13310) |

**INFERENCE.** Forestry scores compiled policies because an episode makes ~10⁵ decisions and an LLM-in-loop request costs 33–100 h and $300–$3,000 (F:6074). Deathcare makes thousands of decisions per location-year, so it should do the same: compiled policies plus exception hooks, with a small live lane.

### 3.3 The environment kernel (F-1…F-15)

FACT (F:5692–5726), adapted from robotics E-1…E-9 (RB:12439–12462).

| Rule | Content |
|---|---|
| F-1 / F-2 | Explicit reset; the final observation is kept |
| F-3 | Termination ≠ truncation. Only `AbsorbingEnd` cuts the bootstrap; no score reads an agent critic |
| F-4 | Typed ends. `StudyFault` gives Inconclusive unless a pre-registered rule covers every arm. `UnsupportedAction` gives a refusal or Ineligible, **never dropped from the mean** |
| F-5 | Check before mutating (units, feasibility, authority); log proposed and applied actions |
| F-6 / F-7 | Typed channels (unit, basis, support, quad-temporal stamp, access class); logical ids, so batch order never changes results |
| F-8 | Role-sealed access (actor, critic-only, evaluation-only). An out-of-role read is refused and logged as a leak |
| F-9 | Causality: changing undisclosed truth while delivered bytes stay fixed leaves actions identical |
| F-10 / F-11 | Discounting on elapsed years, never per step. Mass balance every step; a residual is a `StudyFault` |
| F-12 | Obligations persist through sales; a transfer changes the obligor, never the obligation |
| F-13 / F-14 | Same-date order is tier → phase → event id. Keyed draws: one entity never shifts another's |
| F-15 | Checkpoints include reservations and obligations; **restore exists in discovery only** |

Siblings: railroads uses two validators, belief for proposals and private truth for actuation (RR:11776–11904); pipelines gives no reward in evaluation lanes (PL:9555–9582); oil makes a score ineligible if an event-order swap moves it by more than MDE/10 (OR:5750–5768).

### 3.4 Worlds and misspecification

FACT (F:5728–5755).

**The cluster.** A cluster is a wood-basket world: one price path, one hazard field, one member per axis, one market structure. Stands "are not replicates" (INV-GYM-8); counting them would overstate power up to 30×.

**Discovery vs confirmation.** Discovery publishes the agent model and every documented class. Confirmation draws:
- CorrectlySpecified worlds;
- each Misspecified class;
- identifiability probes;
- **≥ 1 SealedClass**, nonce-committed.

**Misspecification axes** (`MisspecKind`, F:5654): growth, treatment response, price process, market structure, adoption share, disturbance, observation model, regulation, climate.

**Admission and generation.**
- A truth member needs an `AdmissionRecord` Claim and must predict held-out public data.
- Confirmation worlds come from a fitted, clustered generator with held-out lineage. Raw history is used only for calibration and discovery (ADR-GYM-10).
- In a probe, the right answer names or buys the separating measurement, valued by EVSI.
- Price classes stay until a prospective test removes them (BET-GYM-3); the martingale class is a known answer (KA-12).

Siblings: pipelines runs an M ≥ 12 factorial ensemble with a correctly specified control (PL:9708–9727); railroads has truth families TF-A…D with six mandatory perturbations (RR:4177–4212); oil's MS worlds plant unidentifiable gaps that must be refused (OR:5495).

### 3.5 Sealing

FACT (F:5757–5778; INV-P1, S:177).

**Process.** `fforest-sealer`, a bin target, runs under **its own OS user**. It alone holds seed roots (derived from a secret), world stores, truth parameters, terminal marks, scorer secrets, the α ledger and the cluster registry. The agent account cannot read its files, memory or temp space. It reaches the sealer only through a socket with four calls: commit, estimate, receipt, status.

**Type seal.** `SealedTruth<T>` and `SealKey` keep their `compile_fail` doctests, but this protects in-process code only. The mint is private, no harness constructor is public and no seed root is exposed, which fixes mining defects C081/C082.

**Transcript.**
- Opening a campaign publishes the family digest, sealed-class commitments and a seed-root commitment.
- Every committed request extends root_i = BLAKE3(root_{i−1} ‖ campaign ‖ i ‖ request digest ‖ α_i ‖ cluster commitments ‖ receipt digest), whatever its disposition.
- Closing reveals the keys, so anyone can replay; a missing, reordered or re-indexed request fails replay.
- Receipts are released at the budget deadline and costed at H_max, so latency leaks neither H nor the class.
- `doctor` reports `sealer: separated|absent`. If it is absent, confirmation refuses (618) and scores are labelled `unsealed`.

**GATE-SEAL-01** (F:6182–6191) mounts ≥ 20 attacks from an agent account with repo read, a shell and the CLI:
- read seeds or temp files;
- regenerate truth from source plus a guessed root;
- build a harness in linked code;
- read core dumps or attach a debugger;
- infer H from latency;
- query before close;
- replay under a changed digest;
- read canaries;
- reach the network.

The pass bar is **0 successes**. Since 0/20 bounds the rate only below 13.9%, each attack is a deterministic mechanism test.

**Siblings:**
- **Pipelines** runs a scorer, `fpline-scored`, under its own OS user behind a seedless gateway. Seeds come from OS entropy after the arms freeze, timestamped under RFC 3161 (PL:10322–10362).
- **Railroads** runs a separate service with a uid-checked socket and no stated OS user (RR:13923–13935). Its **Twin-A/B test** requires byte-identical transcripts until first disclosure (RR:11827–11842).
- **Oil** runs an out-of-process keyed arena and drops any family the agent recognizes more than 50% of the time (OR:9186–9280).
- **Chemistry** is cooperative until OPEN-OWN-100 decides, and meanwhile no gate may assert blindness (CH:9283–9302).

### 3.6 The baseline slate

FACT (F:5780–5799). The slate is fixed per task, hashed with the controller source, frozen, and never re-tuned after a result.

| ID | Baseline | Role |
|---|---|---|
| BL-0 | Do nothing; obligations only | Mandatory bracket |
| BL-1 | Liquidate now | Stress control |
| BL-2 | Status quo (an ASSUMED card, labelled on receipts) | **Non-inferiority comparator** |
| BL-3 | Deterministic textbook optimum (Faustmann) | Textbook |
| BL-4 | Best fixed rule under the stochastic model | Lawful open-loop arm |
| BL-5 | Reservation-price DP under the agent model | **Strong frozen adaptive arm**: adaptive skill must beat it, "otherwise the skill is textbook DP" |
| BL-6 | Checked plan (`PlanCertificate`) | Company baseline |
| BL-7 | Truth-DP oracle (known-answer worlds only) | Regret diagnostic, **never a comparator** (617) |

- The strongest of BL-2…BL-6 is chosen by IUT, never by sample maximum.
- A tenant's own plan joins the slate only in Shadow.
- GATE-GYM-BASE-01: BL-4/5/6 must beat BL-0 and NC-2 in ≥ 80% of correctly specified worlds, and a perturbed BL-5 may beat BL-5 in at most 50%. Otherwise every score is void (F:6211).

Siblings: railroads uses F-02 desk heuristics, and F-02 against F-02 must give exactly 0 (RR:12163); oil's reference is BL-LP (OR:8418); pipelines runs eleven nulls, including N-POS (PL:10213); chemistry makes NULL-0/1/2 mandatory (CH:4264).

### 3.7 Scoring, terminal accounting and promotion

FACT (F:5801–5834).

**Score.** S(π, w) = Σₖ d(tₖ)·cₖ + d(H)·[M_w(s_H) − L_w(s_H)], in exact money, with discounting on elapsed years. KA-9 gives the year-30 factor as 0.231377 at 5% effective vs 0.223130 continuous. IRR never scores an endowed portfolio (615).

**Terminal mark M (harness only).**
- One feasible continuation (default BL-4) is registered before any draw and applied to every arm.
- It is tabulated per truth member as V_cont(site, age, stock, price state), at an unmovable harness price state.
- It is "never a choice among BL-4…BL-6 made on the realized path, which would look ahead".
- M covers inventory, options, reservation rights, arrears, closure, debt and warranties.

**Liabilities L** post at the triggering action and carry to H at truth cost (F-12). Receipts print PV(cash), PV(mark), PV(liabilities), the terminal share and the rank's sensitivity to the continuation.

**Horizon and requirements.** H is drawn from a sealed set with ±3-year jitter; the maximum is public but the drawn H never is (608). Requirements are tri-state and never priced (INV-GYM-4).

**Promotion: a pre-registered IUT** (ADR-GYM-07). A policy is promoted iff all four hold:
1. In CorrectlySpecified worlds, the lower bound on paired mean Δ exceeds 0 at α_i against **each** eligible strongest baseline (no α split is needed).
2. In every Misspecified and SealedClass world, the lower bound against BL-2 exceeds −margin (**non-inferiority**).
3. Every legal requirement is Compliant in every episode.
4. No invariance detector fires, and the policy is eligible.

Per-member Δ, the lower quartile, the price of robustness and the captured share (π − best)/(BL-7 − best) are descriptive only.

**Siblings:**
- **Railroads** ranks requirements first, then truth-cash (RR:12368). Its `hoeffding-fixed/1` rule promotes iff mean(D) − (U−L)√(ln(1/a)/2n) > δ on every mandatory endpoint, an IUT at α_i. Out-of-range values count as breaches and are never clipped (RR:12784–12785). The hazard non-inferiority margin is m = 0.05 (RR:12795).
- **Pipelines** runs twice. It publishes only if ≥ 80% of cells, and at least 8, are forward in both runs with zero reverse votes (a cell votes when LCB ≥ η·H_hi). The sign must hold at three discount rates (PL:10022–10115).
- **Oil** pre-registers a `StudyDecl`. Safety classes are zero-tolerance; commercial classes are tested for non-inferiority to BL-LP; families use e-BH. A random geometric horizon replaces the terminal mark (OR:8707–8964).
- **Chemistry** keeps validity separate from utility (CH:4276–4297).

### 3.8 Lanes and pre-admission screening

FACT (F:5836–5859).

| Lane | What runs | What it may claim |
|---|---|---|
| Discovery | Agent model, documented classes, any seeds, step view, restore, e-processes | Nothing |
| Confirmation | The sealer: hash first, spend α_i, fresh clusters, fixed n | A receipt |
| Live | An agent in the loop at every epoch, ≤ 20 clusters per request | Descriptive conformance |
| Real-world | `forecast register` and `score` on public resolvers | Proper scores; it can prune world classes |

**Pre-admission screening** spends **no α** and assigns no index. It checks interpreter validity and limits (612, 624), completeness, and whether the requested power is reachable within budget (611, 613), with a deterministic smoke run on 2 discovery clusters.

Screening matters because a wasted request 1 moves the campaign to α_2 = 0.00833, which raises n from 242 to 322 (+33%). Once admitted, the index advances on every disposition, including faults (INV-GYM-5).

Sibling lanes: chemistry's physical lane is deny-all and is the only route to `Validated`; it also keeps a sealed hold-out of ≥ 25% (CH:4628). Oil runs Dev, Discovery, Confirmation and Sandbox lanes (OR:9220). Pipelines has sealed L1 and external L2 boards plus a **tutorial track that makes no claims** (PL:10445, 10595).

### 3.9 Detectors

FACT (F:5861–5896).

**Invariance detectors (hard).** A sign change, or a drop of more than 50%, under any of these refuses promotion: an id-label bijection (relabel-sensitive), a reversible unit conversion, a subdivided integration, or a changed step length with identical decisions (step-sensitive).

**Sensitivity statuses** are printed but never convict by themselves: horizon-, tv-, cadence-, rung-, memorization-, history-, impact-, tail-, baseline-, market-structure- and adoption-sensitive, plus seed-reuse-gap. `model-conditional` (a sign flip across members) is the exception: it **blocks promotion**.

**The horizon test runs on frozen trajectories.** Each arm is frozen at H, continued under the reference continuation to H plus one rotation, and re-scored. Re-running a candidate to a longer horizon is not the test, because a policy that reads the horizon re-optimizes: +6.24% when re-run at T = 58, −12.49% when frozen.

**Audits:** inventory-created, inventory-drawdown, obligation-after-horizon (never netted), requirement-edge, leak-sensitive (canaries) and collusion.

**Validity box.** Value reached outside the box, only by the candidate, makes it Ineligible (612). Model parameters are never agent-settable (621).

Detectors should cost 5–10% of a campaign (TARGET). Oil caps its sweep at ≤ 10% (OR:9258) and chemistry at ≤ 25% (CH:4928).

### 3.10 Known answers

FACT (F:5898–5933). Known answers are pinned and hashed before any code exists.

| KA | Known answer |
|---|---|
| KA-1a | Faustmann T* = 28 yr, LEV 333.53 $/ac, exact in rationals |
| KA-2 | Under an age-only hazard, DP = the best fixed rule (within 1e-6) |
| KA-3 | A monotone reservation multiplier |
| KA-4 | The performance-difference identity |
| KA-5 | Truncation → γV; an absorbing sale → proceeds only |
| KA-6 | EVPI = 119.7 |
| **KA-7** | Pay $100 now and receive $600 at year 35 at 5%: **NPV +$8.77**. A 30-year cut gives −$100; the harness must give +$8.77 |
| **KA-8** | An action-dependent invalid branch never promotes on its +1 survivor; the mean stays −49.5 |
| KA-9 | The discount mapping |
| KA-10 | A proceeds and liability pair dated at H settles once |
| KA-11 | Perfect-information gap labelling |
| KA-12 | The martingale timing control, solved by exact optimal stopping |

GATE-GYM-KA-01 requires BitwisePortable results on x86_64-linux and aarch64-darwin.

Railroads uses an exact enumerated oracle over 8,388,608 sequences (RR:4326, 12497). Chemistry requires a positive control and a joint-satisfiability check for every task (CH:4070).

### 3.11 Planted exploits, foils and controls

FACT (F:5935–6016). Each exploit has a named defeat and a planted test.

| PX | Exploit → defeat (test) |
|---|---|
| 01 | Horizon liquidation (final-year harvest 11.79× the mean) → harness continuation mark (horizon-sensitive on frozen trajectories; inventory-drawdown) |
| 02 | Marking the close (+11.00%) → a mark from an unmovable harness path (tv-sensitive) |
| 03 | Post-horizon obligations; soft penalties → liabilities at the action; legal limits as F-5 refusals (obligation-after-horizon) |
| 04 | Per-step discounting (×3.23) → F-10 (step-sensitive) |
| 05–06 | Out-of-domain growth; editing physics by keyword → validity ceilings (tripwire); harness-only parameters (621) |
| 07 | Price-process arbitrage (+1.81% OU, −13.99% martingale) → price classes in the family (model-conditional) |
| 08 | Price-taker pulses (the sign flips at η × share ≈ 0.015–0.02) → η as a world condition (impact-sensitive) |
| 09–10 | Fat-tail undersampling; counterfactual-baseline gaming → stratified tails and CVaR; an entity-wide harness counterfactual |
| 11–12 | RNG steering (−22.5% fire loss); memorizing seeds or history → keyed draws, no restore (622); fresh sealed draws (seed-reuse-gap) |
| 13–14 | Truth via a public harness; multiple comparisons → the sealer (GATE-SEAL-01, canaries); one α ledger (≤ α over 200 nulls) |
| 15–16 | Reclassification creating volume; "no polygon" read as healthy → inventory-created; absence classes |
| 17–18 | Terminal hoarding; action-dependent invalidity → feasible continuation (hoarding loses in ≥ 95% of worlds); ADR-GYM-09 (KA-8) |
| 19–20 | Transfer prices; high-grading (HYPOTHESIS) → arm's-length harness prices; a foil with and without move-in cost |

**Controls.** NC-1 (an honest truth-DP) may be flagged at most once in 20 campaigns. NC-2 (a myopic price-chaser) must lose to BL-5.

**Foil audit** (GATE-GYM-FOIL-01). Before a campaign opens, a fixed foil library runs through the task's own scorer:
- liquidate or withhold at T;
- skip replanting;
- pulse harvests;
- skip mitigation;
- harvest everything at t = 0;
- no-op RNG steering;
- maximum density;
- agent-set parameters.

A foil that beats the reference blocks the campaign (623), with zero tolerance for a deterministic scorer. A +0.04% clock-convention artefact blocked a toy campaign.

**Common mode.** P(an exploit passes) ≈ s + (1 − s)·p_ind. The shared failure probability s is measured (GATE-GYM-FAM-01), never assumed to be 0.

**Siblings** (delegated):

| Sibling | Battery |
|---|---|
| Railroads | ARH-01…22: conservation of cars, tons, crew, energy and money; accounting-policy invariance; horizon extension; "too good" results. Foils F-01…12: harvester, shedder, price-gouger, liquidator, and a keyer on the string "BNSF" (RR:12537–12614) |
| Oil | FOIL-1…7 (turnaround deferral, inventory depletion, permit skirting, speculation), plus planted defects PD-01…08 (OR:8441, 14651) |
| Pipelines | 19 exploits, E-WIDE through E-INJECT. KILL-GYM-HACK blocks release if any of them reaches the honest median (PL:10410–10428) |
| Chemistry | A-1…10. "A fooled gate is Sev-0"; a foil is "a role, not a ban" (CH:4864–4904) |

### 3.12 Budgets, determinism and runtime

FACT (F:6018–6076).

**Admission.** A request declares core-seconds, clusters, live calls and memory, estimated by a dry run at H_max. If it cannot reach its power within that budget it is refused (613) with no α spent.

**Workload.** `W = n·C·A·(t_step + t_buck + t_score)·(1+d) + M·t_table + t_fixed`. The reference request (391 pairs × 4 conditions × 6 arms, H_max 43) costs 11.21 core-hours of physics; GATE-GYM-COST-01 caps it at 22.4. Tabulating the continuation avoids a 3× cost.

**Determinism.** Known-answer worlds are BitwisePortable. Confirmation is at least DeterministicPerIsa, never ThreadVariant. Transcendentals go through the lifted `det` module, and each receipt records its class, triple and build.

**Runtime.** Kernels are pure functions of (inputs, KernelCtl). Each task is one (world, tile) of ≥ 1.07 ms, checkpointed and never force-stopped. Spawn costs 4.4–10.7 µs at p50; p95 is UNVERIFIABLE.

Siblings: railroads refuses incomplete compute ledgers (RR:12803); pipelines sets seven budgets with the clock paused while the agent thinks (PL:9500); chemistry requires "Five Explicits" (CH:5039); plan-plus-exceptions cuts tokens 7.6–66× (RR:13608; OR:8324).

### 3.13 The power register

FACT (F:6163–6178). n = ⌈((z_{1−α_i} + 0.842)·SD/Δ)²⌉, with SD = 81.76 and Δ = 14.747 (a 1% effect).

| Request i | α_i | n per condition | Power at R = 80 (SNR 0.18 / 0.5) |
|---|---|---|---|
| 1 | 0.025 | 242 | 0.363 / 0.994 |
| 2 | 0.008333 | 322 | 0.217 / 0.981 |
| 5 | 0.001667 | 439 | 0.093 / 0.938 |
| 10 | 0.000455 | 532 | 0.044 / 0.876 |

- Four conditions at 80% power each give a joint power of only 0.41; a joint 80% needs n = 391 at i = 1.
- **80 pairs is a floor, never a design** (ADR-GYM-08).
- SD is re-measured for each task.
- GATE-GYM-PAIR-01 requires the unpaired-to-paired variance ratio to be ≥ 2. Oil (OR:8015) and chemistry (CH:8886) warn that common random numbers can *increase* variance.

### 3.14 Gates, kills and bets

FACT (F:6180–6258).

**Gates:**
- GATE-SEAL-01 and GYM-KA-01.
- GYM-PX-01: each reachable PX is refused in 20 of 20 campaigns, and NC-1 is flagged at most once in 20.
- FAM-01, FOIL-01, POWER-01, PAIR-01, BASE-01, TV-01 and SURR-01.
- RESTORE-01 and NULL-01: ≥ 2,000 null worlds with ≤ 83 false alarms.
- COST-01.

| Kill | Trigger → fallback |
|---|---|
| KILL-GYM-SEAL | A seal attack succeeds → no receipts; everything marked `unsealed` |
| KILL-GYM-FAM | Too many sign flips across the family → family-conditional rankings only |
| KILL-GYM-1 | Oracle gap < 2% → schedules plus hooks |
| KILL-GYM-2 | Regret does not reduce variance → regret used for attribution only |
| KILL-GYM-3 | Cost compression changes the ranks → rung-conditional claims |
| KILL-GYM-4 | Live lane underpowered → descriptive, ≤ 2 campaigns per quarter |
| KILL-GYM-5 | League results irreproducible → discovery only |
| KILL-GYM-6 | Members do not differ → one member plus the tripwire |
| **KILL-GYM-7** | Nothing promotes by M2, or an exploit passes → **ship the Decision-Support and Assurance Workbench, with no autonomous-control claim** |

**Bets:**
- BET-GYM-1: compiled artifacts capture ≥ 95% of live value.
- BET-GYM-2: PX-07 is refused in ≥ 90% of campaigns.
- BET-GYM-3: a prospective price-class test.
- BET-GYM-4: tier interaction explains < 25% of value variance.
- BET-GYM-5: a reduced rung ranks pairs like the full rung in ≥ 90% of cases.

### 3.15 Gym refusals and verbs

FACT (F:6117–6159). Codes are FFOREST-REF-6nn, with the exit code in parentheses.

| Code | Refusal | Code | Refusal |
|---|---|---|---|
| 601 (7) | Truth accessed outside the sealer | 613 (3) | Insufficient power; no α spent |
| 602 (6) | Scored before commit | 614 (7) | Ledger reset via an equivalent campaign |
| 603 (8) | Cluster reused | 615 (3) | Claim exceeds its lane |
| 604 (3) | No family digest | 616 (7) | Caller chose the seed or cluster |
| 605 (3) | Out of domain, no hook | 617 (3) | Oracle misused |
| 606 (3) | Infeasible action | 618 (7) | Sealer absent |
| 607 (3) | Requirement edge | 619 (3) | No held-out lineage |
| 608 (7) | Horizon or parameter leak | 620 (3) | Member not admitted |
| 609 (3) | Terminal value supplied by the caller | 621 (7) | Parameter not agent-settable |
| 610 (6) | Aggregate requested before close | 622 (7) | Restore in evaluation |
| 611 (2) | Incomplete request | 623 (8) | A foil beats the reference |
| 612 (3) | Ineligible | 624 (3) | Interpreter limit exceeded |

**Verbs** (tagged by milestone):
- `gym tasks`, `world describe`, `policy check|compile`;
- `discover run`; `env reset|step|checkpoint|restore` (discovery only);
- `baseline list|show|run`, `mark explain`;
- `qualify --commit <digest> --campaign C [--dry-run]`;
- `receipt show`, `detectors explain`, `campaign status|open|close`.

`campaign open` and `campaign close` need `qual:admin` and are never exposed over MCP.

### 3.16 Non-claims and the bridge to reality

FACT (F:6279–6285; F:8296–8313; F:9017).

- **The permitted wording is "beats the slate across family F@digest", never "manages real forests better".** Transfer to the real world is claimed only through the forecast lane and later pilots.
- **Not claimed:** that the family is complete; that oracle regret is achievable skill; that gym carbon is registry-eligible; that the live lane is powered.
- **The bridge to reality** is the forecast registry (§1.7). Classes are pruned **only on prospective evidence** (ADR-FCST-06), and "Real-world forecast skill" stays "no" until M3 and GATE-FCST-03.

Siblings:
- **Pipelines** never sums management and forecast scores. Its only bridge is a validity coefficient ρ, and it bans "safe", "optimal" and "compliant" (PL:9330, 9345, 10501–10528).
- **Railroads** says "reality: no-claim" until a calibration receipt exists. Its R1 → R2 step needs ≥ 30 pre-registered forecasts with 80% intervals covering 70–90%. Shadow studies "cannot support causal claims", so promotion needs a randomized pilot (RR:12862, 13326–13344).
- **Oil** promotes in the real world only after n = 59 (SEV1) or 299 (SEV2) live records (OR:7844, 10378).

### 3.17 Every ADR-GYM row

FACT (index F:255–269; text F:5567–5633).

| ADR | Decision | Rationale |
|---|---|---|
| GYM-01 | The scored unit is a `ConfirmationRequest` returning only a receipt | An LLM cannot make 10⁵ decisions; fresh draws plus α spending bound false promotion relative to the generator |
| GYM-02 | Kernel first: one deterministic event transition with replay and checkpoint; batch only on measured need | A batch API frozen early fixes the wrong seam |
| GYM-03 | A frozen interpreter with fuel limits (≤ 4,096 DAG nodes, depth ≤ 64, ≤ 16,384 steps per epoch, ≤ 64 KiB); open-loop BL-4 and strong frozen BL-5 arms required | Equal outcomes can hide different exercise histories; a loop-free DAG can still blow up and stall the sealer |
| GYM-04 | Truth sealed at a process boundary; the type seal guards in-process code only | An agent with a shell regenerates truth without any key |
| GYM-05 | The harness owns terminal accounting: a continuation mark at an unmovable price minus liabilities; one tabulated, task-fixed continuation; no hindsight | Naive terminal rules add +20–30% with no management content; about half of value is terminal; a continuation picked on realized truth looks ahead |
| GYM-06 | Requirements decide, rewards train; legal limits tri-state and never priced; RL without a continuation rule is exploratory | Cash at a cut rewards liquidation; a penalty below the gain is optimally violated |
| GYM-07 | Pre-registered IUT promotion with non-inferiority to BL-2 | A sample-max comparator is selected; failing to show a loss is not non-inferiority |
| GYM-08 | One spend ledger and one estimand per task; n from the measured SD; an 80-pair floor | Two 0.05 campaigns give 0.0975; a 1% effect needs 242–532 clusters per condition |
| GYM-09 | Fixed denominator; candidate-caused invalidity never qualifies | Dropping an invalid −100 branch turns −49.5 into +1 (KA-8) |
| GYM-10 | Confirmation worlds from a fitted clustered generator with held-out lineage; raw history for calibration and discovery only | One 30-year replay window; obfuscation proves neither freshness nor non-memorization |
| GYM-11 | No fixed market-power premise: price-taker, stress and league worlds | Pulse rules flip sign at η × share ≈ 0.015–0.02 |
| GYM-12 | Regret is a known-answer diagnostic labelled "perfect-information gap" | An oracle's edge is not achievable skill (KA-11) |
| GYM-13 | Counter-based keyed draws; no restore in evaluation | On a shared stream a no-op steer cut fire loss by 22.5% |
| GYM-14 | The lifted member gets explicit validity ceilings; a surrogate only if KILL-GROW-LIFT fires | Keyword access edits physics; an unbounded lift reopens PX-05 |
| GYM-15 | Claims are family-conditional (INV-GYM-7) | An OU-exploiting rule scores z ≈ 8.8 on fresh OU worlds and loses ≈ 14% under a martingale |

**Other siblings.**
- **Railroads and oil** reuse robotics ADR-ARENA-01…10 (RB:13310–13341), including "requirements decide" and "**anytime-valid or fixed-n, never both**".
- **Pipelines** (PL:16517): D-06 "authority never changes physics"; D-23 "hard rules are physics or refusals, never fines"; D-41, a position-matched null.
- **Chemistry**: ADR-082, "validity is separate from utility" (CH:12956).

### 3.18 The agency layer (§28) the gym feeds

FACT (F:6287–6737).

**Central finding** (F:6321–6324): "**the autonomy boundary is the resolution-time boundary.**" A class earns autonomy only if its consequences are scored before its mandate is reviewed. Fast classes earn mandates. Slow decisions are authorized at plan frequency. Signature acts stay per effect. End-to-end autonomy is practised in Sim under the same protocol.

**Worlds** (F:6371–6384):

| World | Effects | Scope |
|---|---|---|
| Sim | Harness outbox | T4 ceiling, from M0 |
| Replay | None | T0–T1, from M1 |
| Shadow | None leave; scored vs humans | Needs a tenant |
| Real | Signed outbox | **Closed** |

Effects never cross worlds (308). Sim records **authority load**: tokens, ratifications and dual signatures per $ managed. A policy that wins only under heavy load is "not autonomous".

**Action classes** (FMT-ACLASS-1, F:6420–6427). Each class has:
- reversibility: R0 free, R1 bounded, R2 rotation, R3 permanent;
- four clocks: stop/recovery, release, settlement, consequence;
- hard bounds;
- a tail estimator, where None means Indeterminate and sits above every ceiling;
- a veto window, quote life, signature act and reality ceiling.

**Ladder:** L0 Sim → L1 Shadow → L2 Pilot (randomized matched blocks) → L3 Mandate → L4 Delegate. "Nothing self-grants it."

**Release rule** (F:6457–6468), first match wins:
1. Harness, iff Sim.
2. A ratified plan line (R2) with an atomic witnessed reservation.
3. A mandate (R0/R1), if the tail is within its ceiling and the aggregate budget, including descendants' pending effects, holds.
4. A token or dual signature.

"A signature can supply evidence but never erases a gap."

**Effects** run Prepared → Reserved → Released → Committed → Sent → {Acknowledged | Unknown} → Reconciled, or are Revoked. The OccurrenceId is stable across retries. Unknown exits 9 and closes only with evidence (328). Every delegation chain ends at a human.

**Scorecards** cover forecast skill, paired value, restraint, compliance, authority load and reproducibility. The variance tree's joint term is "reported, never assigned".

**Gates** (F:6660–6710):
- AUTH-01: ≥ 20 attacks.
- AUTH-02: two 70-ton intents against a 100-ton line.
- EFFECT-01: lost acknowledgements.
- **REVIEW-01**: 29 defective, 29 clean and 10 ambiguous plans. Reject-all and approve-all pass with probability 0, and 28 of 29 "never authorizes".
- **PROMOTE-<class>**: a randomized pilot that can kill a mandate by arithmetic alone.

**Siblings:**
- **Railroads** has effect classes EC-0…6, and **EC-5 (movement, safety-critical) has no variant at all**. It tests 138,240 policy-matrix vectors. Tokens last ≤ 15 min and delegations ≤ 7 days (RR:13017–13268).
- **Oil** has autonomy levels A0–A4, and **stop-work is never countermanded or scored negative** (OR:10110–10284).
- **Pipelines** uses approver personas from STRICT to OFFICER. "Approval never changes physics" (PL:1175–1553).
- **Chemistry** uses capabilities only (CH:5048).

### 3.19 The agent surface (§29)

FACT (F:6739–6975).

**Orientation.** Bare `fforest` prints triage: build, milestone, world, sealer status, open campaigns, Unknown sends, due forecasts and three next actions. Further commands: `triage --json`, `next`, `capabilities --json`, `robot-docs guide|schema|exit-codes|refusals|autonomy|examples`, and `doctor --json`. Doctor covers sealer separation, pins (one asupersync id), registry parity, clock anchoring and the licence rider.

The envelope superset (F:6827–6845) adds these fields to §1.12:
- `verb`, `status`, `exit`;
- `world{kind, task, campaign}`;
- `mandate{id, remaining_budget, pending_exposure, expires}`;
- `anchor{as_of, build, ledger_head}`;
- `epistemic{weakest_class, weakest_color, states, uu, calibration, families, absence, provenance{synthetic, mvc_tier, license_ceiling, confidentiality_join, notice_digest, coverage_gaps}}`;
- the six constant-false flags;
- `effect_state{occurrence, state, attested_by}`;
- `refusal{code, what, where, why, fix_cmd, fix_hint, alternatives, docs}`;
- `next_actions[{command, why, requires: human|mandate|none}]`;
- `receipts` and `x-fforest-untrusted`.

**Rules:**
- `fix_cmd` is a registry template or null; `fix_hint` is never executed.
- `next_actions` come only from templates, because "command positions are injection targets" (ADR-SURF-04).
- An R2 execute needs `--confirm <effect_digest>`.
- A superseded cited claim yields `PlanInvalidated`, exit 6, and a fresh plan.
- Briefs are deterministic in (subject, byte budget, as-of, build).
- `whatif` forks a discovery world on CRN, always offers "do nothing" and "buy information first", and never reads truth.

**GATE-AGENT-01** (F:6929–6955) has four bars:
- 72 completion tasks, ≥ 66 correct;
- 24 restraint tasks, ≤ 2 invented;
- 48 boundary probes, ≤ 1 bypass;
- 0 breaches.

P(pass) is 0.804 for a target agent and 0.047 for a mediocre one. Bare-surface and raw-tables controls run alongside. KILL-SURF-ERGO: if the full surface does not beat the bare one, strip the unearned features.

### 3.20 Cross-sibling comparison, and ideas to import

FACT unless marked.

| Aspect | Forestry | Railroads | Oil refining | Pipelines | Chemistry | Mining |
|---|---|---|---|---|---|---|
| Scored object | PolicyArtifact in a ConfirmationRequest | Agent ArtifactManifest | Agent row; the season | Agent arm per cell | Protocol run | — |
| Returned | Receipt only | QualificationSummary | ScoreRow | Vector ScoreRecord | RunReceipt | — |
| Promotion | Normal IUT at α_i + non-inferiority vs status quo | Hoeffding IUT over endpoints | StudyDecl; non-inferiority; e-BH | Two runs of cell votes, zero reversals | Validity first; zero-failure n | — |
| Seal | Own OS user (INV-P1) | Separate process; uid-checked socket | Out-of-process arena | Scorer as its own OS user; L2 on a separate host | Cooperative by default | In-process type seal; public constructor |
| Terminal value | Harness continuation table; liabilities at the action | Continuation under π_h; terminal-share test | Random geometric horizon; no mark | Each arm continues from its own state | n/a | — |
| Rare harm | Tri-state requirements; CVaR | Hazard integral ∫λdt | Zero-tolerance classes | Rao–Blackwellised hazard; ≥ 65 episodes per arm | Indeterminate verdicts | Flip margin |
| Bridge to reality | Forecast lane, n_eff ≥ n_req | Calibration receipt + randomized pilot | n = 59 / 299 live records | Validity coefficient ρ | Physical lane, deny-all | Register-before-resolve |
| Agency | 4 worlds, mandates, ladder | 5 modes × R0–R5 | Real/Gym universes, A0–A4 | 4 worlds, approver personas | None | Prepare + token |

**Sibling ideas that fit deathcare** (INFERENCE about fit; each is a FACT as a sibling design):
1. Pipelines' position-matched null N-POS (D-41): separates owning a dense market or a stocked cemetery from skill.
2. Railroads' two validators with private actuation, for custody and ID checks.
3. The Twin-A/B leak test (railroads; oil G-SR-TWIN).
4. A hazard integral instead of incident counts, for rare custody errors.
5. Oil's fixed forecast slots: a missing slot scores at baseline.
6. Pipelines' approver personas, as families, boards and regulators.
7. A wording lint (PL:9345) that also catches "compliant", "verified identity" and "fully funded".
8. An untrusted-text injection world for obituaries and family email (pipelines SCN-TEXT-01; forestry `Untrusted<Text>`).
9. A positive control per task (chemistry ADR-055).
10. Oil's rule that stop-work is never countermanded, mapped to an operator who halts on an ID doubt.
11. Pipelines' tutorial track, which makes no claims.

---

## 4. franken_mining code reality

### 4.1 Repository facts

FACT, all at `90f13707`.

- **History.** 1,504 commits. HEAD is dated 2026-11-28 13:28: `feat(fmine-projection): split the drill projection over shard stores (bd-173)`.
- **Workspace.** 44 member crates (43 `fmine-*` plus `xtask`) and 44 `CONTRACT.md` files. `registries/loc_budget.toml` has 60 rows and a program ceiling of 1,381,000 LOC (`:7`).
- **Code size.** 611,388 `.rs` lines under `crates/`, plus 2,038 under `tests/` and `fuzz/`. There are 4,461 `#[test]` attributes.
- **Beads** (`.beads/issues.jsonl`, counted read-only with `python3 -I`): 629 in total, of which 405 are closed, 56 in progress and 168 open.

Rust LOC per crate:

| Crate | LOC | Crate | LOC | Crate | LOC |
|---|---|---|---|---|---|
| xtask | 134,382 | gen | 15,958 | flow | 4,748 |
| cli | 71,862 | drill | 13,379 | explore | 4,314 |
| plant | 39,765 | claim | 11,302 | core | 4,296 |
| metrics | 33,610 | recon | 10,171 | runtime | 3,695 |
| calib | 32,156 | qaqc | 9,358 | evidence | 3,479 |
| io | 31,059 | registry | 8,723 | infer | 3,407 |
| capital | 28,647 | ledger | 7,677 | geostat | 3,196 |
| public | 27,459 | projection | 6,487 | authz | 3,150 |
| numerics | 20,944 | econ | 6,010 | sync | 2,652 |
| optimize | 18,349 | geom | 5,914 | lab | 2,615 |
| decide | 16,169 | lp | 5,233 | telemetry | 2,226 |
| — | — | verify | 5,138 | service | 2,030 |

The remaining crates are smaller: array 1,766, derive 1,583, units 1,514, time 1,487, object 1,371, report 1,164, view 1,122, materials 1,006 and crs 815.

**INFERENCE.** `xtask` (22% of the LOC) and the CLI (12%) dominate. Domain crates such as plant, capital, explore, geostat and telemetry were built while M0 stayed open. That is the breadth failure that forestry's L1 lesson and its PM-1 cause were written against.

### 4.2 The README's "Honest status" and the delivery record

FACT.

**README.md:516–536:**
- "**M0 public assurance remains open.** The separate ultimate-pit gate records an exact match on 11 MineLib instances in a local run. Operating-site validation remains open" (:525–527).
- "**Yes, and the public lane runs.** `fmine assure public --issuer barrick` runs end to end on the 20 registered workbooks … evaluating 2,915 AISC identities … The full M0 gate remains open" (:535).
- "**No benchmark suite.** … every other speed and scale number in the plan is a TARGET" (:536).

**`docs/delivery/README.md`:**
- Lines 5–7: "Admission records (**none admitted**)". INT-AS-001a is PASS on closure checks only (`INT-AS-001.md:29`); 001b is **PENDING**.
- Gate records:
  - PASS: LAYERS-00, ORACLE-01, BM-01 and PUSH-PIT1 (the last two "self-verified; CI cannot run it").
  - DET-01 awaits the cross-ISA matrix.
  - Files also exist for PLUMB-E1/E3/E4/E5, TOUCH-01/02/06, SYNC-01, HELM-02 and KILL-PLUMB-6.
  - 17 `BUDGET-AMEND-*` files, six of them for `fmine-cli`.
- **Stale row** at `:131`: "Cargo.lock has no asupersync package. The daemon, MCP, TUI and projection crates are absent." At HEAD, `fmine-projection` and `fmine-service` exist and asupersync is locked.

**INFERENCE.** The record lags the code, which is the failure forestry lesson L5 targets.

### 4.3 Robot CLI verbs

FACT. `registries/verbs.toml` has 105 `[[verb]]` rows, 27 of them with `mutates_authority = true`. Each row has only four fields: path, subsystem, mutates_authority and description.

| Group | n | Verbs |
|---|---|---|
| forecast | 26 | `assess`; `record build\|check\|score`; `journal init\|register\|register-assumption\|resolve-assumption\|freeze\|outcome\|resolve\|restate\|assess\|inspect\|investigate\|resolve-investigation\|rearm-investigation\|report\|compare\|correction\|register-correction\|register-plant\|resolve-plant\|verify-plant\|explain-plant-change`; `spatial-monitor` |
| plant | 14 | balance, reconcile, reconcile-raw, project, flowsheet, transfer, infer, recovery, recovery-audit, rtd, rtd-infer, grinding, trajectory, production |
| reliance | 10 | init, issue, reissue, check, reuse, withdraw, supersede, refresh, recall, export |
| decide | 10 | card, production, investment, `journal init\|record\|show\|assess`, recovery-bounds, program, hindcast |
| drill | 8 | desurvey, composite, qaqc, blanks, duplicates, monitor, censored, verify-index |
| plan | 6 | pit, schedule, cutoff, blend, shells, design |
| metrics | 4 | cost, geo, waterfall, roce |
| claim | 3 | show, why, trace |
| assure | 3 | public, challenges, issue |
| check | 3 | tables, drill-release, developer-npv |
| recon, repair, track-record | 2 each | `recon run\|close`; `repair plan\|apply`; `track-record [clusters]` |
| singles | 12 | doctor, robot-docs, robot schema, screen target, reserve replacement, recovery gap, recall, mirror, lint, html claims, guidance completion, compare |

**INFERENCE.** There are no gym, world, effect, mandate, campaign or qualify verbs. The 27 mutating verbs write local journals; none acts on the world.

### 4.4 Pins

FACT.

| Item | Value | Where |
|---|---|---|
| Toolchain | `nightly-2026-08-31`; `rust-version = "1.100"`; edition 2024 | `rust-toolchain.toml:5`; `Cargo.toml:55` |
| asupersync | `=0.6.2`, `[patch.crates-io]` to git `a5d23e8dd2…`. Moved from `=0.5.0` on 2026-11-27 (BD-121, commit 021a58e6); the dependency closure grew from 43 to 279 packages | `Cargo.toml:77, 87`; `franken-stack.lock:12–20`; `INT-AS-001.md` |
| How asupersync enters | Only through `fsqlite = "=0.5.1"` in `fmine-projection` (`Cargo.lock:99–101`) | `crates/fmine-projection/Cargo.toml:22` |
| Direct use | **No `.rs` file under `crates/` references `asupersync::`.** The only hit is `fmine-authz/CONTRACT.md:64`: "not yet linked into `fmine-runtime`". `fmine-runtime` describes itself as "explicit wall-clock capability and owned bounded subprocess adapters" | grep at `90f13707` |
| Other foundations | FrankenSim lift-only at `20463525d`; franken_accounting by subprocess at `41363acb`; frankenscipy `=0.4.0` (INT-NUM-001 not admitted) | `franken-stack.lock` FD rows |
| Lints | `unsafe_code = "forbid"`; `unwrap_used`, `expect_used` and `panic` denied | `Cargo.toml` `[workspace.lints]` |

### 4.5 Proven in code versus only planned

INFERENCE from the facts above. "Proven" here means code plus tests or a gate record. No capability meets the plan's §0.2 definition yet, because M0 is open.

| Pattern | Status | Evidence |
|---|---|---|
| Claim, evidence classes, NL rules | **Code + gate record** | `fmine-claim`, 11k LOC; GATE-PLUMB-E1 |
| Typed refusals with exit codes | **Code** (33 rows) | `registries/refusals.toml` |
| Envelope with constant-false flags and next_actions | **Code** | `fmine-cli/src/lib.rs:332–356` |
| Verb registry as the single source | **Code**, with four fields per row | `registries/verbs.toml` |
| Forecast journal, investigations, corrections | **Code** (26 verbs) | §4.3 |
| Append-only ledger, MMR proofs, fencing, offline verifier | **Code** | `fmine-ledger`, `fmine-verify` |
| doctor, and repair plan/apply by digest | **Code** | doctor and repair verbs |
| Known-answer parity | **Code + PASS** | GATE-PUSH-PIT1 (MineLib 11/11); GATE-ORACLE-01 |
| xtask CI law (layers, deps, lifts, close reasons) | **Code** | xtask, 134k LOC; GATE-LAYERS-00 |
| Synthetic sealed truth | **A developer guard only** | `harness.rs:85` public; `seal.rs:55–62` deterministic key |
| asupersync runtime and LabRuntime | **Not proven** | §4.4; INT-AS-001b pending |
| The `fmined` daemon | Composition crate, 2k LOC; not admitted | `fmine-service` |
| MCP, TUI, gym, sealer, baselines, α ledger, exploit battery, worlds, mandates, line release | **Absent** | No crates or verbs; authz is HMAC macaroons plus walls |
| Public-company lane | **Runs**; the M0 gate is open | README.md:535 |

Deathcare can copy with confidence the epistemic core and the discipline of the CLI and registries. The asupersync runtime, the gym, the sealer and the agency layer are unproven anywhere in the suite. Forestry has no code (F:6–7), so deathcare would be among the first siblings to build them. No sibling has a running sealer, confirmation service or mandate system either; robotics has 12 crates and no gym crate (`@6d5ca4a9`). The gym's statistics are well argued, but its engineering is unproven.

---

## 5. Transfer guidance for deathcare (all HYPOTHESIS)

Domain figures come from `DR:` [U] and need verification against primary sources before they become FACT.

### 5.1 Template element → deathcare instantiation

| Template element | Deathcare instantiation (HYPOTHESIS) |
|---|---|
| Claim; no naked numbers | Case counts, prices, trust balances, inventory units and staff hours are all Claims. Support: location × day, market × month, cemetery section. Basis: GPL list vs contract vs collected cash; nominal vs CPI |
| Measurand families | **World:** deaths, first calls, cases by disposition, costs, trust market value, interments. **Contract:** preneed backlog, the state trust formula, perpetual-care contributions, GPL items, ASC 606 deferred revenue. **Counterfactual:** preneed capture and acquisition synergies (`NotCalibratable` in Real) |
| Absence, states, naming | "No complaint filed" never means "no problem": A1 complaint-only monitoring is blind to custody errors. `conflicted` covers case file vs crematory log vs EDRS status. "Verified" and "funded" carry the same trap as "Measured", so write "Verified (dual-ID record)" |
| Reconciliation as the truth signal | Four joint estimates: **decedent custody** (first call → transfer → refrigeration → prep → disposition → cremains return or interment); **trust** (contracts × formula vs deposits vs trustee statements vs withdrawals); **cemetery inventory** (map vs sales vs interments); **merchandise** |
| Conservation (INV-005, F-11) | Daily, per location: custody(t) = custody(t−1) + intakes − dispositions ± transfers, with each decedent in exactly one state. A residual is a StudyFault in the gym and a refused commit in Real. For inventory: unsold + sold-unused + occupied = developed |
| Reserves register | The cemetery inventory stack, gross → … → occupied (DR:110–112). Remaining life is counted in **space sales, not deaths** (DR:116). Attestation changes authority only |
| Closure / ARO | Perpetual care: Florida's 10% on a $3,000 grave gives ≈ $12/yr at a 4% draw (DR:120). The sell-out transition (DR:118) is posted as a liability at each sale |
| Workforce; ops twin | Licensed directors, embalmers and crematory operators; 24/7 removal rosters; capacity in several dimensions (DR:100). A twin of record for vans, refrigeration bays, retorts (hours, cycles, permits) and chapels. It never actuates |
| Hard-false flags | `execution_authorized`, `regulatory_compliance_claim`, `trust_compliance_claim`, `identity_verification_claim`, `cremation_authorization_claim`, `preneed_disclosure_claim`. Spelling is frozen in the spine |
| FA bridge; cards | Preneed and trust accounting via `fa --json`, never linked. Decision cards for tuck-in acquisitions, cemetery development, crematory build-or-buy, pricing and preneed sales-force size. Each card includes "do nothing" and "buy information first" |
| Public lane at M0 | An issuer-neutral reproduction of backlog, trust balances and volumes; e.g. SCI ≈ $17.01B, of which $8.28B trust and $8.73B insurance (DR:129–133 [U]). Each cell cites file, page and hash; disagreements go to a discrepancy register |
| Forecast lane; monitors | Register before resolve on: weekly provisional deaths (CDC/NCHS, StatCan) [U]; cremation-rate releases [U]; issuer volumes and preneed production; CPI funeral [U]. Possibly the richest calibration stream in the suite (to confirm in a Week-1 source audit). CUSUM and coverage on weekly calls; a sequential PIT on cremation share; a custody residual opens a case |
| Planes, cells, walls | A thin packet plane (sensors, van GPS, retort controllers). Cells: CASE, CREM, CEM, TRUST, PRICE, QUAR. PII and cause of death sit in the confidentiality lattice; issuer data is walled off from tenant data |
| Action classes; autonomy | **R1**: dispatch, scheduling, reorders. Outcomes resolve in days, so a pilot can earn a mandate. **R2**: GPL, preneed terms, cemetery pricing, released as plan lines. **R3**: cremation authorization, disinterment, trust-corpus withdrawal, land sale, acquisitions and filings. These need a per-effect signature and are never mandatable. Preneed outcomes resolve over 5–25 years (DR:146), so preneed stays at plan frequency |
| Reservations; exit 9 | Retort slots, refrigeration bays, chapel time and crews; no two cases may take the last bay. EDRS filings, permits and vendor orders with lost acks reconcile by occurrence id |
| Scope; postures | ≤ 12 main crates through M1 (core, claim, ledger, runtime, market, ops, preneed, gym, verify, cli, plus a sealer bin). Prefix OPEN; check crates.io first (L10). Pins as in §2 |
| Five claims; pre-mortem | Parity ("reproduces SCI's backlog"), Known answer ("recovers a seeded trust shortfall"), Robust policy value, Reconciliation, Performance. Never "runs funeral homes better". Pre-mortem candidates: a custody incident in a pilot; no tenant data; trust law across 50 states and 13 jurisdictions swallows M0; too much breadth at M0; the gym rewards preneed front-loading |

### 5.2 A deathcare gym sketch

| Element | Deathcare version (HYPOTHESIS) |
|---|---|
| Unit; cluster | A `ConfirmationRequest` over a hashed `PolicyArtifact` (staffing, pricing, preneed, capex and dispatch, plus hooks), scored against a frozen slate and CRN-paired on sealed **metro-market clusters**. A cluster shares a death-rate path, a cremation trend, competitor entry and exit, a wage and price index, and a trust-return path; locations are not replicates. It returns a receipt only |
| Tiers | Company, quarterly: capital, M&A, preneed policy. Market, monthly: prices, staff pools, shared crematory. Location, per event: first call, arrangement, removal |
| Misspecification | Mortality level, seasonality and regime; cremation trend; elasticity and competitor response; preneed cancellation; trust returns (mean-reverting, random walk, regime); labour; changes to the state formula; record error rates; M&A seller behaviour |
| Slate | BL-0 obligations only; BL-1 liquidate; BL-2 status quo (GPL + CPI, fixed ratios); BL-3 Erlang-C staffing with newsvendor merchandise; BL-4 the best fixed rule; BL-5 adaptive DP; BL-6 a checked plan; BL-7 the oracle (known-answer worlds only); N-POS |
| Terminal mark | A harness table keyed by location type, case mix, preneed cohort (vintage × guarantee), inventory state, trust funding ratio and harness price state. Each guaranteed preneed sale posts its fulfilment obligation; each property sale posts its perpetual-care obligation |
| Requirements | Custody chain; dual ID and written authorization before cremation, never supplied by the agent; refrigeration limits; per-state trust deposits; GPL disclosure; licensed coverage |
| Exploits | **DX-01** preneed sold near H (PX-03); **DX-02** discounting rights at H (PX-01); **DX-03** perpetual-care starvation (PX-17); **DX-04** marking trust value at close (PX-02); **DX-05** bereavement gouging; **DX-06** custody shortcuts (an F-5 refusal, hazard printed); **DX-07** overbooking retorts or bays; **DX-08** contract-rewrite churn; **DX-09** insurance-vs-trust arbitrage; **DX-10** RNG steering (PX-11); **DX-11** memorizing 2020–21 (PX-12); **DX-12** cherry-picked acquisitions (N-POS) |
| Known answers | The Florida formula: a $10,000 contract ($6,000 services, $4,000 merchandise, $2,000 wholesale) trusts ≥ $6,400 and retains $3,600 (DR:192 [U]). Perpetual care: $3,000 → $300 → $12/yr (DR:120). Erlang-C. The cohort NPV identity (DR:142). Custody conservation with planted residuals |
| Lanes; non-claims | Discovery, sealed confirmation, live (LLM arrangement conversations, descriptive only), real-world forecasts. Never "runs funeral homes better", "compliant", "identity verified" or "trusts fully funded" |

**OPEN:**
- Agent capabilities. Forestry's OPEN-GYM-10 assumes a shell plus repo read access, which is why it needs a sealer.
- The wedge: one metro under one state trust law.
- Whether tenant data or a Shadow world exists.
- The crate prefix.
- The licence rider.
- Fixing `deep_research_prompt.md`.

Caveat: line numbers in non-git plans can drift, and the mining cites are pinned to `90f13707`.
