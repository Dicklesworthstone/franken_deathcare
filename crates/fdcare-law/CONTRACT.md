# CONTRACT — `fdcare-law`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Effective-dated jurisdictional law editions (`FMT-EDITION-1`), L1 computable statutory kernels with
  bit-exact known-answer tests (`KAT-DC-08`, `KAT-DC-09`, `KAT-DC-34` reference), non-author `DistinctReview`
  verification enforcement, L2 reserved-determination references, and L3 `Indeterminate` coverage gaps (plan §24;
  Texas primary pack first, labelled `Synthetic` until independent non-author verifier engagement per ODR-06).
- **Layer:** `K` (rank 1; plan §30.5). Depends only on `fdcare-core` (S0) and `fdcare-claim` (K rank 0); `Cx`-free,
  I/O-free, clock-free, zero floating-point types or operations, `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (`BD-002` shell; populated at `M0` by `BD-046` and subsequent WP-10 beads).

## Owns and Does Not Own

- **Owns:** `edition` (`FMT-EDITION-1` canonical codec, N/N-1 reader, `DistinctReview`, `EditionSet` overlap/staleness
  guards, world-admission checks), `kernel` (`Exact` TX preneed deposit/retention/refund kernel driven by `KernelCtl`,
  programmatic TX Synthetic edition builder and KAT verifier), plus planned WP-10 sibling modules `conserve`, `guard`,
  `reserved`, and `coverage` (spine §S9).
- **Does not own:** S0 primitives (`fdcare-core`), claim algebra (`fdcare-claim`), world state or operations
  (`fdcare-world`), append-only storage (`fdcare-ledger`), async runtime/I/O (`fdcare-runtime`), sealed truth
  (`fdcare-sealer`), CLI argument parsing (`fdcare-cli`), or legal advice/compliance claims.

## Public Types and Formats with Versions and Determinism Class

- **Format:** `FMT-EDITION-1` (`schema = "fdcare.edition/1"`, `format = "FMT-EDITION-1"`) with canonical BLAKE3
  `[meta].digest` and backward-compatible `N-1` reader (`schema = "fdcare.edition/0"`, `format = "FMT-EDITION-0"`).
  Rejects any floating-point literal, tampered digest, bare non-country-prefixed jurisdiction, empty source list,
  inverted interval, missing/self-signed `DistinctReview`, or overlapping active periods.
- **Edition & verification types (`edition`):** `Edition`, `EditionSet`, `EditionShowCard`, `Jurisdiction`,
  `LawTopic`, `CivilInterval`, `NonEmpty<T>`, `SourceCitation`, `VerificationState` (`Synthetic`, `Assumed`,
  `Unverified { curator }`, `Verified(DistinctReview)`), `DistinctReview` (strictly private fields; `DistinctReview::new`
  refuses `curator == verifier`), `VerifierBasis`, `CoiDeclarationRef`, `EditionStatus` (`Draft`, `AdoptedScheduled`,
  `InForce`, `Superseded`), `AggregationGrain`, `InputGrain`, `RuleAspect`, `ReqOutcome`, `CoverageGap`,
  `ReservedActRef`, `EvidenceRef`, `ExactParamValue`, `ExactParameter`, `ExactParameters`, `ParameterStatus`,
  `KatRef`, `ClockSemanticsSpec`, `ThresholdBinding`, `WorldAdmission`, `LawRefusal`, `LawTraceEvent`,
  `LawTraceSink`, `VecLawTraceSink`, `NullLawTraceSink`, `encode_fmt_edition_1`, `decode_fmt_edition_1`,
  `edition_canonical_digest`.
- **Kernel types & entry points (`kernel`):** `TX_PRENEED_KERNEL_ID` (`"kernel-law-preneed-tx"`),
  `TX_SYNTHETIC_EDITION_ID` (`"US-TX-PRENEED-2026-SYNTH"`), `CancellationKind`, `TxPreneedQuery`,
  `PaymentAllocation`, `RoundingSiteTrace`, `TxPreneedComputation`, `TxPreneedEvaluation`, `evaluate_tx_preneed`,
  `build_tx_synthetic_preneed_edition`, `build_tx_synthetic_preneed_edition_from_registry`, `verify_tx_preneed_kats`,
  `kat_dc_08_query`, `kat_dc_09_query`, `kat_dc_34_query`.
- **Determinism class:** `Exact` (`DeterminismClass::Exact`, integer minor units and exact rationals only; bit-exact
  across all targets, rounding strictly at registered edition rounding sites; `INV-P5`, `INV-LAW-4`).

## Invariants and Guards

- **INV-P5 / INV-CX-2 / ADR-DET-03:** `Cx`-free pure kernel taking `&mut KernelCtl<'_>`; zero I/O, zero ambient
  clocks, zero floats, zero `asupersync`; requires an active `Exact` row in `registries/kernels.toml` (`242` / `241`).
- **INV-P6 / INV-LAW-6 / NL-15:** Requirements (`ReqOutcome`) are tri-state (`Met`, `NotMet`, `Indeterminate`), never
  priced into a numeric fine or reward weight (`115`).
- **INV-LAW-1 / INV-LAW-2 / INV-LAW-4:** Every computation binds a cited, dated edition digest, exact parameters,
  declared aggregation grain, registered rounding sites, and bit-exact KAT receipts (`KAT-DC-08`, `KAT-DC-09`).
- **INV-LAW-3 / ODR-06 / ADJ-9:** `VerificationState::Verified` is constructible solely through `DistinctReview::new`
  enforcing `curator != verifier` by `HumanId` (`318`). `Synthetic`, `Assumed`, and `Unverified` editions render
  `Indeterminate` with verifier-route fix text outside `Sim`; `WorldKind::Real` always refuses `325`.
- **G-LAW-EDITION / R3-D08:** Dates outside an edition's or parameter's active verified interval refuse `114` (exit
  `6`); future `AdoptedScheduled` editions refuse `117`; overlapping effective periods for one topic refuse `116`.
- **Conservation:** `total_deposited + total_retained == total_paid`, `trust_payout + seller_funded == refund`,
  `refund + net_seller_retained == total_paid + purchaser_earnings_share`, and `0 <= refund <= total_paid + earnings`.
- **Layer invariant (§30.5):** Never imports `fdcare-world`, `fdcare-gym`, `fdcare-ledger`, `fdcare-runtime`, or
  `fdcare-sealer`.

## Refusals with Exit and Fix

- `FDCARE-REF-110` (`RuleEditionMissing`, exit 3): requested jurisdiction/topic/date edition absent or malformed; fix:
  `Inspect topic/date, request a cited edition or declare a Sim assumption`.
- `FDCARE-REF-111` (`EditionNotAdmittedInWorld`, exit 3): non-Verified or `Draft` edition queried outside `Sim`; fix:
  `Verify the scoped edition or evaluate the declared Sim case`.
- `FDCARE-REF-112` (`AggregateWhereLawIsPerItem`, exit 3): aggregate computation attempted where law requires per-item;
  fix: `Recompute per item under the pinned formula`.
- `FDCARE-REF-113` (`JurisdictionUnsupported`, exit 3): no editions loaded for requested jurisdiction; fix:
  `Inspect the coverage map and route the affected aspect`.
- `FDCARE-REF-114` (`EditionStale`, exit 6): claim date outside active effective or `verified_to` interval, or Shadow
  bound to a superseded edition; fix: `Reload the current edition with \`rules show\`, or obtain text and re-verify`.
- `FDCARE-REF-115` (`LawPriced`, exit 3): legal requirement treated as a priceable cost; fix:
  `Make the requirement an admission bound, then recompute lawful costs`.
- `FDCARE-REF-116` (`RuleConflictUnresolved`, exit 3): overlapping effective periods or unresolved rule conflict; fix:
  `Record the cited precedence or route the conflict to counsel`.
- `FDCARE-REF-117` (`EditionNotYetInForce`, exit 3): `AdoptedScheduled` edition queried before commencement date; fix:
  `Evaluate on the in-force edition, or plan the act for the later date`.
- `FDCARE-REF-118` (`ResolvingAuthorityNotRecognized`, exit 3): unrecognized contest resolver; fix:
  `Obtain the resolution from the authority the row names`.
- `FDCARE-REF-241` (`DeterminismClassInsufficient`, exit 3): kernel determinism weaker than `Exact`; fix:
  `re-run in the required class, or use stored outputs`.
- `FDCARE-REF-242` (`KernelUnregistered`, exit 3): kernel id absent from `registries/kernels.toml`; fix:
  `add the registries/kernels.toml row by bead`.
- `FDCARE-REF-318` (`SoD violation`, exit 7): `DistinctReview` supplied `curator == verifier`; fix:
  `an independent role acts (§27.10)`.
- `FDCARE-REF-325` (`RealDeploymentClosed`, exit 7): `WorldKind::Real` is closed; fix:
  `run in Sim or Shadow only (INV-P3, ODR-02)`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempted a reserved statutory act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): runtime type named in K layer; fix: `take KernelCtl`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): back-edge to a higher layer; fix: `move the type down`.

## No-Claims

- Does not provide legal advice, legal opinions, or compliance certifications. Every M0 edition prior to independent
  non-author human `DistinctReview` sign-off is explicitly labelled `Synthetic`/`Assumed` (ODR-06) and renders
  `Indeterminate` outside `Sim`. All §S12 hard-false flags remain false.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None (std + internal workspace crates `fdcare-core`, `fdcare-claim` only).
- **Lifts:** Indirectly exercises S0 `L-01` (`fdcare-core::lift::hash::Blake3`) and `L-03` (test-only `Philox4x32`).

## Verbs and Gates

- **Verbs:** Library crate only at `BD-046` (provides `Edition::show_summary` and `evaluate_tx_preneed` backing later
  `fdcare rules show` / `rules evaluate` CLI wiring under `BD-055`).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-LAW-VERIFIER-00`, `GATE-LAW-KAT-01`,
  `GATE-LAW-EDITION-01`, `GATE-LAW-APPLY-01`.
- **E2E evidence:** `e2e:edition-tx` (`crates/fdcare-law/tests/edition_tx_e2e.rs` -> `target/test-logs/edition-tx.jsonl`).

## Split or Retirement Condition

- **Permanent K-layer crate:** Never retired. Jurisdictions are data editions (`FMT-EDITION-1`), never separate crates.
