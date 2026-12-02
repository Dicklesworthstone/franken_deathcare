# CONTRACT — `fdcare-law`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Effective-dated jurisdictional law editions (`FMT-EDITION-1`), L1 computable statutory kernels with
  bit-exact known-answer tests (`KAT-DC-08`, `KAT-DC-09`, `KAT-DC-34` reference), non-author `DistinctReview`
  verification enforcement, L2 reserved-determination references, and L3 `Indeterminate` coverage gaps (plan §24;
  Texas primary pack first, labelled `Synthetic` until independent non-author verifier engagement per ODR-06).
- **Layer:** `K` (rank 1; plan §30.5). Depends only on `fdcare-core` (S0) and `fdcare-claim` (K rank 0); `Cx`-free,
  I/O-free, clock-free, zero floating-point types or operations, `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (`BD-002` shell; populated at `M0` by `BD-046` edition/TX kernel, `BD-048` L3 coverage map & L2
  reserved-act law projection, `BD-063` labelled TX statute rows across `preneed`/`holding`/`waiting`/`signers` and
  `audit:tx-rows`, and subsequent WP-10 beads).

## Owns and Does Not Own

- **Owns:** `edition` (`FMT-EDITION-1` canonical codec, N/N-1 reader, `DistinctReview` comparing `HumanId` across both
  direct IDs and `HumanRoleKey`s, `no_path_to_verified_without_distinctreview` compile-fail + wire guards,
  `RowCitationInput` uncited-row-stays-`Indeterminate` enforcement, `audit_m0_edition_rows`, programmatic TX M0
  `holding`/`waiting`/`signers` edition builders, `EditionSet` overlap/staleness guards, world-admission checks),
  `kernel` (`Exact` TX preneed deposit/retention/refund kernel driven by `KernelCtl`, programmatic TX Synthetic
  preneed edition builder with BD-005 `ch.154` rows, `build_all_tx_m0_editions`, and KAT verifier), `reserved` (L2
  reserved-act law projection loaded from
  real `registries/reserved_acts.toml` + `registries/interlocks.toml`, per-row `basis` + `persona` audit, `C128`
  `UNCL`-not-`LegalCited` enforcement, `GATE-RESERVED-01` dual-signoff registry diff governance requiring distinct §24
  law lead + §27 owner `HumanId`s, and per-row compile-fail guards for all 41 Appendix J acts), `coverage` (`FMT-COVERAGE-1`
  L3 coverage map projected from real editions and reserved-act registries, fail-closed `no row => Indeterminate` lookup,
  tri-state `ReqOutcome` requiring non-zero `EvidenceRef` for `Met`, unknown-jurisdiction `Indeterminate` / `113` guard,
  and canonical `registries/coverage.toml` serialization), plus planned WP-10 sibling modules `conserve` and `guard`
  (spine §S9).
- **Does not own:** S0 primitives (`fdcare-core`), claim algebra (`fdcare-claim`), world state or operations
  (`fdcare-world`), append-only storage (`fdcare-ledger`), async runtime/I/O (`fdcare-runtime`), sealed truth
  (`fdcare-sealer`), CLI argument parsing (`fdcare-cli`), or legal advice/compliance claims.

## Public Types and Formats with Versions and Determinism Class

- **Format:** `FMT-EDITION-1` (`schema = "fdcare.edition/1"`, `format = "FMT-EDITION-1"`) with canonical BLAKE3
  `[meta].digest` and backward-compatible `N-1` reader (`schema = "fdcare.edition/0"`, `format = "FMT-EDITION-0"`).
  Rejects any floating-point literal, tampered digest, bare non-country-prefixed jurisdiction, empty source list,
  inverted interval, missing/self-signed `DistinctReview`, or overlapping active periods.
- **Edition & verification types (`edition`):** `Edition`, `EditionSet`, `EditionShowCard`, `Jurisdiction`,
  `LawTopic`, `CivilInterval`, `NonEmpty<T>`, `SourceCitation` (`is_valid_cited_source`), `RowCitationInput`,
  `AuditedEditionRow`, `EditionRowsAuditReport`, `audit_m0_edition_rows`, `VerificationState` (`Synthetic`, `Assumed`,
  `Unverified { curator }`, `Verified(DistinctReview)`), `DistinctReview` (strictly private fields; `DistinctReview::new`
  and `DistinctReview::from_role_keys` refuse `curator == verifier` strictly by `HumanId`, never `HumanRoleKey`, and
  refuse all-zero `read_digest`), `no_path_to_verified_without_distinctreview` (4 pinned compile-fail doctests),
  `VerifierBasis`, `CoiDeclarationRef`, `EditionStatus` (`Draft`, `AdoptedScheduled`, `InForce`, `Superseded`),
  `AggregationGrain`, `InputGrain`, `RuleAspect`, `ReqOutcome`, `CoverageGap`, `ReservedActRef`, `EvidenceRef`,
  `ExactParamValue`, `ExactParameter`, `ExactParameters`, `ParameterStatus`, `KatRef`, `ClockSemanticsSpec`,
  `ThresholdBinding`, `WorldAdmission`, `LawRefusal`, `LawTraceEvent`, `LawTraceSink`, `VecLawTraceSink`,
  `NullLawTraceSink`, `encode_fmt_edition_1`, `decode_fmt_edition_1`, `edition_canonical_digest`,
  `build_tx_assumed_holding_edition`, `build_tx_synthetic_waiting_edition`, `build_tx_synthetic_signers_edition`.
- **Kernel types & entry points (`kernel`):** `TX_PRENEED_KERNEL_ID` (`"kernel-law-preneed-tx"`),
  `TX_SYNTHETIC_EDITION_ID` (`"US-TX-PRENEED-2026-SYNTH"`), `CancellationKind`, `TxPreneedQuery`,
  `PaymentAllocation`, `RoundingSiteTrace`, `TxPreneedComputation`, `TxPreneedEvaluation`, `evaluate_tx_preneed`,
  `build_tx_synthetic_preneed_edition`, `build_tx_synthetic_preneed_edition_from_registry`, `build_all_tx_m0_editions`,
  `verify_tx_preneed_kats`, `kat_dc_08_query`, `kat_dc_09_query`, `kat_dc_34_query`.
- **Coverage map types & format (`coverage`, `FMT-COVERAGE-1`, `BD-048`):** `FMT_COVERAGE_SCHEMA`
  (`"fdcare.coverage/1"`), `FMT_COVERAGE_FORMAT` (`"FMT-COVERAGE-1"`), `RESERVED_ACTS_TOPIC` (`"reserved-acts"`),
  `CoverageKey`, `CoverageRow`, `CoverageResolution`, `CoverageSummary`, `CoverageMap` (`build_from_registries`,
  `from_toml`, `to_canonical_toml`, `without_row`, `without_rows`, `without_topic`, `without_jurisdiction`,
  `resolve_aspect`, `evaluate_requirement`, `require_supported_jurisdiction`, `jurisdiction_summary`). Published
  deterministically at `registries/coverage.toml` with canonical BLAKE3 `[meta].digest`.
- **Reserved-act law projection & dual-signoff (`reserved`, `GATE-RESERVED-01`, `BD-048`):** `LawReservedSlot<K>`
  (plus all 41 per-act `LawSlot*` compile-fail guard aliases), `ReservedLawLookup` (`Reserved`, `IndeterminateReserved`),
  `ReservedGateAudit`, `ReservedLawRegistry` (`from_toml`, `validate_m0_gate`, `resolve_for_law`, `without_act`),
  `SignoffRole` (`LawLead`, `ReservedActOwner`), `RegistryDiffSignature`, `ReservedRegistryDiff`, `ApprovedRegistryDiff`
  (strictly private fields), `approve_registry_diff`, `audit_basis_and_persona_rows`, `audit_uncl_not_legal_cited`,
  `basis_kind_label`.
- **Determinism class:** `Exact` (`DeterminismClass::Exact`, integer minor units and exact rationals only; bit-exact
  across all targets, rounding strictly at registered edition rounding sites; `INV-P5`, `INV-LAW-4`).

## Invariants and Guards

- **INV-P5 / INV-CX-2 / ADR-DET-03:** `Cx`-free pure kernel taking `&mut KernelCtl<'_>`; zero I/O, zero ambient
  clocks, zero floats, zero `asupersync`; requires an active `Exact` row in `registries/kernels.toml` (`242` / `241`).
- **INV-P6 / INV-LAW-6 / NL-15:** Requirements (`ReqOutcome`) are tri-state (`Met`, `NotMet`, `Indeterminate`), never
  priced into a numeric fine or reward weight (`115`). `ReqOutcome::Met` requires a real non-zero `EvidenceRef` (`205`).
- **L3 Coverage Fail-Closed Invariant (`BD-048`, `GATE-RESERVED-01`):** Every `(jurisdiction, topic, aspect)` absent
  from or deleted from the coverage map resolves `Indeterminate` (never `Met`, `NotMet`, allow, or deny). Unknown
  jurisdictions resolve `Indeterminate { reason: JurisdictionUnsupported }` with actionable fix text (and refuse `113`
  on effect guards). Deleted/missing reserved-act rows resolve `Indeterminate` AND remain reserved (`ADJ-2`).
- **Reserved-Act Registry Governance (`GATE-RESERVED-01`, `C128 PARTIAL`, `BD-048`):** Every row in
  `registries/reserved_acts.toml` must declare a valid `basis` kind (`526`) and a non-empty `persona` class (`636`);
  zero `UNCL` rows may carry `LegalCited` (`526`); every registry diff requires distinct-human signatures from both
  the §24 law lead and the §27 owner (`317` / `318`), and even dual-signed diffs never admit an invalid registry.
- **INV-LAW-1 / INV-LAW-2 / INV-LAW-4:** Every computation binds a cited, dated edition digest, exact parameters,
  declared aggregation grain, registered rounding sites, and bit-exact KAT receipts (`KAT-DC-08`, `KAT-DC-09`).
- **INV-LAW-3 / ODR-06 / ADJ-9 (`BD-063`):** `VerificationState::Verified` is constructible solely through
  `DistinctReview::new` or `DistinctReview::from_role_keys`, enforcing `curator != verifier` strictly by `HumanId`
  (never by `HumanRoleKey`, `318`) and non-zero `read_digest`. `Synthetic`, `Assumed`, and `Unverified` editions render
  `Indeterminate` with verifier-route fix text outside `Sim` (never admitted to `Shadow`); `WorldKind::Real` always
  refuses `325`. At M0 (`GATE-LAW-VERIFIER-00` route `SyntheticAssumed`), zero editions or rows may enter labelled
  `Verified`. Any row lacking a read primary source citation, URL, and non-zero CAS BLAKE3 digest backed by
  `[[sources]]` stays `Indeterminate(SourceUnread)` (never a default or `Met`).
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
- `FDCARE-REF-205` (`AssertionCannotChangeState`, exit 3): attempted `ReqOutcome::Met` or `NotMet` without a real
  non-zero `EvidenceRef`; fix: `independent evidence or the named phase record (NL-18); \`claim why <id>\``.
- `FDCARE-REF-241` (`DeterminismClassInsufficient`, exit 3): kernel determinism weaker than `Exact`; fix:
  `re-run in the required class, or use stored outputs`.
- `FDCARE-REF-242` (`KernelUnregistered`, exit 3): kernel id absent from `registries/kernels.toml`; fix:
  `add the registries/kernels.toml row by bead`.
- `FDCARE-REF-317` (`Authority cannot waive a hard item`, exit 7): reserved-act registry diff missing either §24 law
  lead or §27 owner signoff, or mismatched `diff_digest`; fix: `` `fdcare act status <case>` / "a signature never erases a gap" ``.
- `FDCARE-REF-318` (`SoD violation`, exit 7): `DistinctReview` supplied `curator == verifier`, or dual-signoff registry
  diff signed by the same `HumanId` for both roles; fix: `an independent role acts (§27.10)`.
- `FDCARE-REF-325` (`RealDeploymentClosed`, exit 7): `WorldKind::Real` is closed; fix:
  `run in Sim or Shadow only (INV-P3, ODR-02)`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempted a reserved statutory act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): runtime type named in K layer; fix: `take KernelCtl`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): back-edge to a higher layer; fix: `move the type down`.
- `FDCARE-REF-526` (`ContractIncomplete`, exit 8): `UNCL` reserved-act row cited as `LegalCited` (`C128`), reserved-act
  row missing `basis` kind, or tampered/malformed `FMT-COVERAGE-1` document; fix: `the named heading`.
- `FDCARE-REF-636` (`ReservedActMissingPersona`, exit 3): reserved-act row lacks a declared persona class; fix:
  `the act stays reserved`.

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
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-RESERVED-01` (M0 clause + L3 coverage
  map), `GATE-LAW-VERIFIER-00`, `GATE-LAW-KAT-01`, `GATE-LAW-EDITION-01`, `GATE-LAW-APPLY-01`, `AUDIT-TX-ROWS` (`BD-063`).
- **E2E evidence:** `e2e:edition-tx` (`crates/fdcare-law/tests/edition_tx_e2e.rs` -> `target/test-logs/edition-tx.jsonl`),
  `e2e:law-coverage` (`crates/fdcare-law/tests/coverage_gate_e2e.rs` -> `target/test-logs/law-coverage.jsonl`), and
  `audit:tx-rows` (`crates/fdcare-law/tests/tx_rows_audit_e2e.rs` -> `target/test-logs/tx-rows.jsonl`).

## Split or Retirement Condition

- **Permanent K-layer crate:** Never retired. Jurisdictions are data editions (`FMT-EDITION-1`), never separate crates.

## Source Monitoring at M0 (BD-047)

- **Entry points:** `source_watch::LawSourceWatch::new` binds every edition citation to a
  `LawSourceRow` by exact source URL and topic. `report(as_of, sink)` returns deterministically
  ordered comparisons, and `snapshot_bytes(source_id, digest)` retains original replay bytes.
  `LawSourceSnapshot::new` authenticates successful snapshotter captures; `::archived` authenticates
  original edition evidence without manufacturing a new observation or refreshing cadence.
- **Inputs:** Decoded editions; registered source IDs, URLs and per-topic cadence in days; immutable
  content bytes with BLAKE3 identity and recorded acquisition instant; explicit observation time.
  The caller validates snapshotter manifest, source identity and successful capture status.
- **Outputs:** `LawSourceReport` contains edition/source identity, pinned and latest observed digest,
  capture instant, original availability, declared cadence, changed/overdue flags and explicit
  `OriginalUnavailable`, `Missing`, or `Overdue` diagnostics. A source change is listed even when
  original bytes are unavailable. Changed or incomplete reads are degraded; no legal state changes.
- **Invariants:** No I/O, ambient clock, floats, network fetch or higher-layer dependency. Latest
  capture selection and original availability use observations at or before `as_of`. Archive-only
  evidence never becomes a current capture. Restoration clears the changed listing without deleting
  old versions. Shared content is deduplicated while source identity is preserved. Polling becomes
  due exactly at the row's elapsed day cadence; no topic-specific interval is hard-coded.
  Duplicate sections in one edition produce one check. Conflicting same-instant captures, source
  aliases and conflicting source pins refuse. Superseded editions remain replayable but are not
  current drift targets. Every emitted trace contains IDs and digests, never source bytes.
- **Bounds:** 1,024 editions; 8,192 topic/source rows; 16,384 citation bindings; 32,768 captures;
  16 MiB per content object and 128 MiB of distinct retained content. Bounded strings and explicit
  HTTPS source URLs exclude credential-bearing URLs. Missing captures remain diagnostics.
- **Refusals:** 110 (exit 3), missing source-row/topic binding, invalid citation, conflicting edition
  identity or source pins; 250 (exit 3), capture from an unregistered source; 235 (exit 8), digest
  mismatch or conflicting captures at one instant; 251 (exit 8), malformed row/cadence, ambiguous
  source identity, empty pack or exceeded item/byte budgets.
- **No-claims and scope:** A byte change is not a legal determination. The monitor neither changes
  verification or edition status, opens a review, marks packets stale, nor supplies missing law.
  Automatic review and packet invalidation remain the separate M2 BD-149 capability.
- **Tests:** `source_watch::tests` covers source-row resolution and uncited gaps; changed, unchanged
  and restored sources; superseded replay; M0 absence of mutation; archive-only evidence; missing
  originals; historical reads; exact per-topic cadence; input permutations and duplicate sections;
  digest tampering, same-instant conflicts, invalid rows, budgets and shared-content provenance.

### Registry-backed current diagnostics

The `SourceWatchCatalog` adapter reads optional `source_url`, positive `cadence_days`, and explicit
`watched_by` edition IDs from admitted active M0 `sources.toml` rows. Inactive or later-milestone rows
cannot borrow another active row's identity. Every edition citation must resolve to a named watching row;
missing bindings refuse 250, excluded rows 257, and malformed inputs 251. URL and source identity
validation also follows the shared kernel's unambiguous source rules.

`SourceSnapshot::verify` authenticates both SHA-256 and BLAKE3 before creating a shared kernel capture;
`verify_archived` preserves historical replay evidence without creating a current observation.
`LawSourceSnapshot::missing` and `SourceSnapshot::missing` retain failed pulls as explicit observations,
so a later failure cannot silently restore an earlier healthy source. Missing observations have no content
object; their reserved zero digest is not a successful content identity.

`WatchedEdition::diagnose` delegates source selection, cadence, replayability, superseded filtering and
comparison to `LawSourceWatch`. It is a current diagnostic and refuses future observations with 251;
callers needing historical as-of queries use `LawSourceWatch::report`, which excludes later observations.
The adapter maps shared digest-conflict refusals to its existing CLI corruption code 251. The kernel's
historical API retains refusal 235. Neither path mutates legal state, upgrades terms or performs a review.
The adapter additionally bounds its registry text to 2 MiB and its per-source cadence to 1..=3650 days.
Its tests retain registry admission, explicit binding, dual-hash, future-clock and conflicting-capture
regressions and exercise missing-pull recovery and archive-only evidence through the shared implementation.
