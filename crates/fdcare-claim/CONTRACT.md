# CONTRACT — `fdcare-claim`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Epistemic spine implementing `Claim`, `ClaimView`, `Color`, `ClaimConfidentiality`, evidence classes,
  knowledge states, measurand families (`World`, `Contract`, `Counterfactual`, `Requirement`, `Effect`, `Scenario`),
  absence classes (`A0`–`A4`), unpriced uncertainty/unknown (`UuTerm`) forms, `FMT-CLAIM-1` content-addressed identity
  and anti-forgery wire decoding, `FMT-SCALAR-1` validation, `NL-1…NL-20` no-laundering composition laws, all eleven
  §7.5 claim guards, and the L-05 verbatim lifted algebra from `franken_mining @ 0647adfd258ee9e36b2fdb3eae538a5edd8bbd53`
  (plan §7, §9.4, §11, §30.7).
- **Layer:** `K` (rank 0; plan §30.5). Depends only on S0 (`fdcare-core`); Cx-free, std-only, and `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; populated by BD-027; `noclaim` module added by BD-028).

## Owns and Does Not Own

- **Owns:** `claim`, `measurand`, `absence`, `uu`, `guards`, `support`, `refusal`, `lift` (L-05: `label`, `refclass`,
  `repr`, `cone`, `cone::replay`, `evidence_origin`, `epistemic`), `noclaim` (BD-029), and the pure §11.4 `FMT-ENV-1`
  envelope codec, computed `EpistemicSummary` (`NL-1`, `NL-2`, `NL-5`, `NL-15`), `ProtectedContinuation`, and
  `BatchStream` core (`envelope`, BD-054, re-exported by `fdcare-cli::envelope`).
- **Does not own:** S0 primitives (`fdcare-core`), append-only ledger storage (`fdcare-ledger`), law editions
  (`fdcare-law`), world registers (`fdcare-world`), async runtime (`fdcare-runtime`), or I/O.

## Public Types and Formats with Versions and Determinism Class

- **Core claim types (`claim`):**
  - `Claim` (all fields private; no public constructor or field setters for `color`, `evidence`, `state`, `calibration`,
    `confidentiality`, `rights`, `id`; derived strictly via `Claim::derive_leaf` and `Claim::derive`),
  - `ClaimView` (borrowed read-only view citing `fdcare_core::ids::AnchorRef`, never `fdcare_ledger::Anchor`),
  - `Color` (`Green`, `Amber`, `Red`, `Black`), `ClaimConfidentiality`, `SensitivityTier`,
  - `Validity`, `ProvenanceNode`, `Producer`, `Authority`, `CalibrationFlag`, `NotCalibReason`, `ForecastLedger`,
  - `LeafClaimInput`, `DerivedClaimInput`, `LeafEvidenceSource`,
  - `FmtClaim1Wire` (`FMT-CLAIM-1`, domain tag `FMT_CLAIM_1_DOMAIN = "fdcare:fmt-claim-1:v1\0"`; decodes only by
    re-deriving computed fields and verifying BLAKE3 digest, refusing caller-set fields with `238`).
  - `Claim::decode_fmt_claim_1(body, &dyn ClaimDecodeContext)` (BD-058, `claim/codec.rs`): the bytes-to-Claim
    decoder. It parses the canonical body strictly (bounded counts, strict tags, no trailing bytes; `238` naming
    the field), resolves what the body only references through `ClaimDecodeContext` (leaf evidence source, parent
    claims, transform `TransformSpec`, assignment records, human acts, walls; unresolved ->
    `ClaimDecodeError::Unresolved`), and rebuilds the claim through `Claim::leaf` / `Claim::derive`. Any forged
    evidence class, colour, state, confidentiality or id refuses `238` naming the field. `Projected`
    representations and terminal-ended `ContractLife` supports are `NotInvertible`.
  - `Claim::derive` folds every order-sensitive step (the confidentiality join, whose lineage is a pairwise hash
    and so not associative; NL-19 identification; the first refused parent; the class, colour, state and
    epistemic meets) over its parents sorted and deduplicated by id, as the body records them. Argument order
    never reaches a derived claim's bytes or id (BD-058).
- **Measurands & representations (`measurand`):**
  - `MeasurandFamily` (`World`, `Contract`, `Counterfactual`, `Requirement`, `Effect`, `Scenario`),
  - `InterventionalEstimand` (private derived `Identification`, constructed only via `InterventionalEstimand::new`;
    observational comparisons refuse `498`), `AssignmentMechanism`, `AssignmentRecord`, `PotentialOutcomeTarget`,
    `InterferenceMap`, `IdentAssumption`, `Identification`,
  - `Representation`, `DistSpec`, `Bound`, `IntervalKind`, `ReqView`, `Tri`, `IndetReason`, `EvidenceState`,
  - `RegisteredRenderer` (enforces NL-9 qualification, NL-15 `Refused` preservation, and NL-20 Scenario labelling).
- **Support, absence, UU (`support`, `absence`, `uu`):**
  - `Support`, `SupportUnit` (27 variants), `TemporalSupport` (10 variants including `MmwrWeek` and `ContractLife`),
    `Additivity`, `ExtBy`, `WeightKind`, `QtySpec`,
  - `AbsenceClass` (`A0`–`A4` with A2 90-day / register-event decay),
  - `UuTerm` (strictly non-monetary; zero `Money` fields).
    Historical decoding and `validate` preserve the four structural terms. G-UU
    (`guard_uu`, 491/7) admits only a nonempty flip margin by default under
    OPEN-CLAIM-2. An isolated Sim control can explicitly supply a decision
    registry. Its verified row must match both the ID and the weight in
    1..=10,000 basis points. Inspection and disclosure have no such authority.
- **Guards (`guards`):** All 11 §7.5 guards (`g_ev`, `g_sup`, `g_time`, `g_abs`, `g_cal`, `g_uu`, `g_ext`, `g_ref`,
  `g_act`, `g_exec`, `g_scn`), `enforce_consumer_sink_barrier` (`INV-CLAIM-5`), `evaluate_temperature_bound_nl16`,
  and `guard_register_state_transition` (NL-18).
- **L-05 lifted algebra (`lift`):** `label`, `refclass`, `repr`, `cone` (with `replay`), `evidence_origin`, `epistemic`.
- **Refusal migration (`refusal`, BD-028):** `ClaimRefusal` (`23` variants across exits `3`, `7`, `8`) converts
  losslessly onto `fdcare_core::refusal::Refusal` via `to_refusal` / `into_refusal` / `From<ClaimRefusal>`, inheriting
  its family, exit, and `Recovery` strictly from `RefusalCatalog`.
- **Envelope core (`envelope`, `FMT-ENV-1` v `"1.0"` + N−1 `"0.9"`, BD-054):** `Envelope`, `EnvelopeBuilder`,
  `EpistemicSummary` (real computed `NL-1`/`NL-2`/`NL-5`/`NL-15` fold; compile-fail proof of zero setters),
  `EnvelopeClaim`, `EnvelopeWorld`, `EnvelopeAnchor`, `EnvelopeCertificate`, `EnvelopeRefusal`, `HoldKind`, `HoldItem`,
  `DeadlineItem`, `EffectState`, `ProtectedContinuation`, `ProtectedPager`, `InvocationOutput`, `BatchStream`,
  `StreamItem`, `StreamSummary`, `BatchExecutor`, `exit_severity_rank`, `combine_stream_exit`, `VerifyOptions`,
  `run_fmt_env_1_decoder_fuzz` (`fuzz:fmt-env-1`), enforcing `INV-ENV-1..4`, `G-ENV-1` (`237`), `G-NAKED` (`494`),
  tamper verification (`235`), summary-vs-body verification (`238`), and 32,768-byte / 32-item protected-list caps.
  `ProtectedPager::for_snapshot` binds offsets to the selected world and data bundle, tenant, verb,
  normalized arguments, anchor heads and ordered holds and deadlines. A later read can advance
  `as_of` while these inputs are unchanged. Changed inputs or invalid offsets refuse `346`.
  If no protected item fits alongside a required continuation the builder refuses `526` to avoid
  returning the same page indefinitely. The cursor grants no access to the underlying records.
- **Determinism class:** `BitwisePortable` pure kernel functions (INV-P5).

## Invariants and Guards

- **INV-P2:** Every numerical claim carries units (`QtySpec`), `Support`, `TemporalStamp`, `EvidenceClass`,
  `KnowledgeState`, `EpistemicStatus`, `Validity`, `SourceRights`, and `ClaimConfidentiality`.
- **INV-P5 / INV-CX-2:** Cx-free pure kernel; zero I/O, zero ambient clocks, zero `asupersync` dependency.
- **INV-CLAIM-1..INV-CLAIM-5:** Content-addressed `FMT-CLAIM-1` identity; private derived fields (compile-fail enforced);
  wire re-derivation (`238`); `Assertion` never corroborates (`205`); consumer sinks refuse `ModelledUncalibrated`,
  `Assumed`, `Assertion`, `Scenario`, and `Refused`.
- **INV-SCOPE-3:** All 7 L-05 lifted files under `src/lift/` remain byte-identical to their pinned `franken_mining`
  origin blobs plus audited mechanical import/doctest adaptation, enforced by `xtask check-lifts` (`527`).
- **Layer invariant (§30.5):** Public types name only S0 types from `fdcare-core`; never imports `fdcare-law`,
  `fdcare-world`, `fdcare-gym`, `fdcare-ledger`, or `fdcare-runtime`.
- **No-laundering (`NL-1…NL-20`):** Composition never upgrades colour (`NL-1`), evidence class (`NL-2`), calibration
  (`NL-3`), extrapolation/AoA (`NL-4`), knowledge state (`NL-5`), support/additivity (`NL-6`), confidentiality (`NL-7`),
  provenance (`NL-8`), renderer qualification (`NL-9`), reference-class discipline (`NL-10`), `Refused` absorption
  (`NL-11`), temporal monotonicity (`NL-12`), human-act provenance (`NL-13`), rights/licence monotonicity (`NL-14`),
  renderer `Refused` preservation (`NL-15`), statutory temperature-bound straddle (`NL-16`), UU non-monetisation
  (`NL-17`), register-state transition & non-corroboration (`NL-18`), causal identification composition (`NL-19`), or
  Scenario separation (`NL-20`).

## Refusals with Exit and Fix

- `FDCARE-REF-200` (`NoClaimInDomain`, exit 3): `names the validity edge; fdcare claim why <id>`.
- `FDCARE-REF-201` (`NotObservable`, exit 3): `names the effort that would observe it`.
- `FDCARE-REF-202` (`NonIdentifiable`, exit 3): `names the separating measurement; fdcare claim why <id>`.
- `FDCARE-REF-203` (`OutsideAoa`, exit 3): `a reference class whose area covers the case: fdcare refclass list`.
- `FDCARE-REF-204` (`CalibrationRequired`, exit 3): `calibration comes only from the forecast record (NL-8): fdcare forecast ledger`.
- `FDCARE-REF-205` (`AssertionCannotChangeState`, exit 3): `independent evidence or the named phase record (NL-18); claim why <id>`.
- `FDCARE-REF-206` (`RedactedInput`, exit 3): `use a coarser aggregate: fdcare support check … --to <support>`.
- `FDCARE-REF-207` (`MeasurandFamilyMix`, exit 3): `keep the families apart; only a registered renderer changes family (NL-9)`.
- `FDCARE-REF-208` (`ClaimWorldMismatch`, exit 3): `use a claim from the verb's world; fdcare world show`.
- `FDCARE-REF-209` (`AbsenceNotEvidence`, exit 3): `fdcare claim absence <id> shows the extent, q_min and decay`.
- `FDCARE-REF-235` (`DigestMismatch`, exit 8): `never repaired in place; fdcare ledger verify --cell <cell>` (tampered sealed `FMT-ENV-1` envelope).
- `FDCARE-REF-237` (`EnvelopeFlagViolation`, exit 8): `output quarantined (G-ENV-1)`.
- `FDCARE-REF-238` (`ForgedComputedField`, exit 8): `colour, state, calibration or eligibility arrived caller-set`.
- `FDCARE-REF-240` (`ConflictedSources`, exit 3): `opens a reconciliation case; fdcare claim trace <id> lists the sources`.
- `FDCARE-REF-244` (`CrossWorldMerge`, exit 3): `worlds never merge (INV-P3)`.
- `FDCARE-REF-248` (`NonCanonicalScalar`, exit 3): `names the field and FMT-SCALAR-1 rule: NaN, infinity, order, signed zero, support`.
- `FDCARE-REF-257` (`ExcludedSourceT3`, exit 7): `excluded T3 source stays refused (registries/excluded_sources.toml)`.
- `FDCARE-REF-325` (`RealClosed`, exit 7): `fdcare world list` (Real world kind rejected in `FMT-ENV-1`).
- `FDCARE-REF-346` (`UnknownVerbFlagOrId`, exit 2): `edit-distance-1 non-mutating command` (invalid page limit or `--protected-after` cursor).
- `FDCARE-REF-490` (`NoClaimWording`, exit 7): `fdcare robot-docs lexicon`.
- `FDCARE-REF-491` (`UnbudgetedUnknowns`, exit 7): `attach one UuTerm; each ε cites a RefClassId (fdcare refclass list)`.
- `FDCARE-REF-493` (`IndeterminateRenderedAsNumber`, exit 7): `render the state; fdcare claim why <id> names what would resolve it`.
- `FDCARE-REF-494` (`NakedNumber`, exit 7): `emit a Claim with unit, support, as-of and class; fdcare claim show <id>`.
- `FDCARE-REF-495` (`CategoryAsNumber`, exit 7): `render the Category as its typed value, never a number or score`.
- `FDCARE-REF-496` (`CounterfactualAsObserved`, exit 7): `a CRN-paired SealedWorld branch, or Elicited with a FlipMargin`.
- `FDCARE-REF-497` (`RequirementAsNumber`, exit 7): `render the outcome as Met, NotMet or Indeterminate`.
- `FDCARE-REF-498` (`ObservationalAsInterventional`, exit 7): `cite the assignment record, or render an observational association`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): `take KernelCtl`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): `move the type down`.
- `FDCARE-REF-526` (`ContractIncomplete`, exit 8): `envelope must satisfy FMT-ENV-1 schema and INV-ENV-3 invariants`.

## No-Claims

- Never asserts regulatory compliance, identity verification, custody attestation, disposition authorization, remains
  release, trust funding, care-fund adequacy, consumer disclosure, legal requirement, inventory saleability, financial
  statement, or execution authorization (hard-false flags enforced in `noclaim`, BD-028).
- Never equates `AbsenceClass::A0..A4` with zero (`209`), never attaches a price to `UuTerm` (`491`), never permits
  `Assertion` to corroborate (`205`), never turns observational differences into causal `Effect` (`498`), and never
  allows a `Scenario` overlay to overwrite or masquerade as a factual claim (`207`).
- A decoded claim (BD-058) is only as good as the context that resolved its references: the decoder proves the
  stored bytes re-derive under that context, not that the resolved source or parents are true.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None.
- **Lifts & analogues (never edited in place per `INV-SCOPE-3`):**
  - `L-05` (`FD-MINE-00`, `admitted` @ `0647adfd258ee9e36b2fdb3eae538a5edd8bbd53`, 7 files, 5,573 origin lines):
    `fmine-claim/src/{label,refclass,representation,dag,dag/replay,origin}.rs` -> `src/lift/{label,refclass,repr,cone,cone/replay,evidence_origin}.rs`
    and `fmine-evidence/src/epistemic.rs` -> `src/lift/epistemic.rs`. Excluded: `dag/tests.rs`, `reliance.rs`, `inspection.rs`.
    Receipt: `origin_archive/receipts/FD-MINE-00.toml`. Golden: `origin_archive/goldens/l05_claim_algebra.toml`.
  - `A-01` (Pattern, no code): `fs-evidence` colour algebra analogue.

## Verbs and Gates

- **Verbs:** None directly (library crate; surfaced by `fdcare-cli` verbs at M0+).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-CLAIM-01`, `GATE-LIFT-01`,
  plus `GATE-NOCLAIM-01` (BD-028).

## Split or Retirement Condition

- **Permanent K-layer crate:** Never retired. No split planned through M4.
