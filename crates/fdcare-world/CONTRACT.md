# CONTRACT — `fdcare-world`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Core deathcare world model holding append-only domain registers (custody, case, site/resource,
  space/right, contract, trust, market), event kernel, deterministic projections, discrepancy stock, atlas reader,
  operations and reservation register (A′), consumer-speech utterance kernel, and boundary modules slated for
  mechanical M2 splits (plan §13–§23, §30.4).
- **Layer:** `K` (rank 2; plan §30.5). Depends only on `fdcare-core` (S0), `fdcare-claim` (K rank 0), and
  `fdcare-law` (K rank 1); Cx-free and `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; BD-008 populates `fdcare-world::authz`; BD-049 populates `fdcare-world::registers`
  for the five append-only domain register cells `custody`, `case`, `space`, `contract`, `trust`; BD-050 populates
  `fdcare-world::custody` for two-leg bilateral custody transitions, zero-constructor `ActRecord`/`ActRef`
  unrepresentability, evidence-based holding clocks, `S0`/`S1`/`S2` verification, `KA-DC-8` conservation, and
  `GATE-CUSTODY-00`; BD-051 populates `fdcare-world::ops` known-answer kernels for `GATE-OPS-01`; further modules
  populate across M0–M1; BD-057 adds explicit world catalog/session binding and world operation guards;
  mechanical splits at M2).

## Owns and Does Not Own

- **Owns:** `registers`, `custody`, `space` (incl. `estate`), `contract`, `trust` (incl. `care`), `market`,
  `atlas` (reader), `demand` (splits at M2), `ops`, `service`, `settle`, `decide` (splits at M2),
  `cards` (incl. `cards::physics`; splits at M2), `authz` (splits at M2), `effects` (splits at M2), `utter`,
  and pure world-context selection (`binding`; catalog and session file I/O stays with the CLI).
- **Does not own:** S0 spine (`fdcare-core`), claim algebra (`fdcare-claim`), law editions (`fdcare-law`), gym scoring
  and baselines (`fdcare-gym`), sealed truth or HumanActModel (`fdcare-sealer`), durable ledger storage
  (`fdcare-ledger`), async runtime/I/O (`fdcare-runtime`), or external airlock subprocesses (`fdcare-bridge`).

## Public Types and Formats with Versions and Determinism Class

- **M0 atlas skeleton (`fdcare-world::atlas`, BD-043):**
  - `Atlas`, `ClaimResolver`, `OperatingStatus`, `AttributeView`, `ScenarioAttributeView`,
    `StateCounts` and `GapsCell`. The pure reader uses S0 `FMT-ASSETBASE-CORE-1` and
    `FMT-ASSETBASE-ODBL-1` crossings; main never depends on `fdcare-ingest`.
  - Inputs are the digest-pinned manifest and CSV, an independently trusted `AssetbaseCatalog`,
    already derived `Claim` objects, explicit world/snapshot vintage and observation time. An
    input row supplies references, never an asserted evidence or knowledge state. The reader
    uses `fdcare-core::rights::assetbase`; the snapshot vintage is distinct from each source
    vintage, and rendered provenance always names the attribute source and its own vintage.
  - Import verifies digest, source/catalog equality, claim identity, world, site support,
    vintage, measurand and exact source rights before any mutation. `import_core` takes the bytes of
    one artifact; `import_opened` takes a core that is already open, which a vintage in parts needs,
    and applies the same checks (235 when it was opened under another catalog). Public core data
    excludes ODbL, tenant and restricted claims. Known factual observations require
    measured/derived evidence; assumed values cannot be relabelled as observations.
  - Remaining space (INV-ATLAS-7). A Sim inventory estimate requires an interval and a known
    `archetype` category. `ClaimResolver::inventory_registry` must supply evidence for that
    claim matching the class ID, cemetery-inventory domain, archetype population and positive
    basis-point weight. A bare claim map supplies none (706). This descriptive evidence grants
    no decision authority. A known `inventory` refuses 262, and so does any state
    of `columbarium-capacity` or `mausoleum-capacity` but `NotObservable`.
  - Vintages append and remain readable; repeating identical bytes is idempotent and
    replacing a vintage refuses 701. Separate ODbL artifacts bind a core digest and
    join by opaque site IDs; their geometry retains its ODbL lane.
  - Rendering exposes known scalars or estimated intervals, and otherwise state-only
    views. Expired claims become stale at the explicit query time. Numeric requests
    without a known scalar refuse 700; all consumer-facing renders refuse 469.
    `proptest:atlas-render` holds this over seeded random skeletons and requests, with
    scenario overlays present; the 10,000-render gate is the same property at one seed.
  - Main never links `fdcare-ingest`: a test walks the workspace lockfile's edges from every
    main crate and refuses a planted ingest dependency.
  - `Atlas::site_claim(vintage, site, claim)` returns the immutable original claim only
    when that site references it through location, operator or a declared attribute.
    Missing snapshots refuse 235 and unrelated claims refuse 248. The accessor preserves
    snapshot identity, complete support and provenance without loading another snapshot.
  - Scenario overlays name the factual claim and retain its subject, support, units,
    vintage and rights. Scenario views include the unchanged factual view beside the
    assumption; importing a scenario into the factual crossing refuses 262.
  - The gaps census counts declared attributes by jurisdiction/vintage, knowledge
    state, source-catalog access and non-known decision-linked cells. Jurisdiction is `Some`
    only when a current factual category claim supports it; absent or stale evidence is `None`. It does not
    infer undeclared attributes, national completeness, business activity or routing.
    This M0 crossing admits public-source metadata only; licensed, restricted and
    forbidden-source acquisition opportunities require the later acquisition catalog.
  - Exact deterministic encodings and counts; no source fetching, entity merging,
    routing, consumer publication or operational authorization is provided here.
- **Derived atlas census (`fdcare-world::atlas::gaps`, BD-044):**
  `GapsCensus`, `GapsFilter`, `JurisdictionFilter`, `IgnoranceCell`, and `CountRatio` expose
  a complete census generated by `Atlas::gaps_census`. `FMT-ATLAS-2` v1 (`FMT_ATLAS_2_MAGIC`,
  `FMT_ATLAS_2_VERSION`) uses handwritten little-endian bytes and pins the world, core and
  catalog digests, snapshot vintage, explicit observation time, and every decision read. It is
  frozen by `goldens/formats/FMT-ATLAS-2.golden.toml` and fuzzed by `fuzz:fmt-atlas-2`; it is
  the first version, so version 0 is refused.
  - Canonical decoding bounds bytes, rows, strings and counts; rejects duplicates, reordering,
    unknown tags, trailing bytes and impossible totals; and conserves all nine knowledge states.
    `GapsCensus::open` also regenerates the census from the caller's authenticated atlas and
    exact query inputs, refusing 235 even when edited counts carry a newly computed digest.
  - Exact state/province, attribute and access filters select complete rows. Access selection
    retains the original denominator and all access counts. Ignorance views report exact,
    unreduced ratios of declared cells, never probabilities about missing values. Access
    metadata has no inferred cost ranking and grants no acquisition permission.
  - Unknown jurisdiction is explicit; expired evidence is counted as stale. Decision reads
    must name existing site attributes (248 on a dangling reference), and only non-known
    reads contribute to `decision_linked`. Empty links yield zero linked cells. Earlier
    vintages remain readable and scenario overlays never alter a factual census.
- **Exact demand development (`fdcare-world::demand::chain_ladder`, BD-045):**
  `TriangleRow`, `DevelopmentFactor`, `ChainLadder`, and `fit_additions_baseline` fit
  an additions-only reporting baseline using checked `ExactRational` arithmetic.
  Adjacent observed pairs retain additions and removals separately; a 12-to-11
  revision is one removal and cannot create a factor below one. This net-derived
  decomposition does not assert gross source movements or their causes.
  - Explicit lag positions survive missing snapshots. Suppression and shutdown
    remain typed states, zero denominators and insufficient factors remain
    unavailable, and no protected cell becomes a point estimate. A newer protected
    or shutdown cell blocks fallback to an older count.
  - Inputs are bounded at 100,000 rows, 1,024 lags and a 1,000,000-cell rectangle
    before derived allocation. Invalid support refuses 723, malformed suppressed
    intervals refuse 255, and exact arithmetic overflow refuses 107.
  - D.13's toy triangle yields factors 19/13 and 10/9 and exact ultimate estimates
    100, 1000/9 and 950/9. Row ordering and missing-tail padding do not alter results.
    Callers must partition compatible source, basis, measure, support, exposure
    vintage and lag calendars. This pure kernel provides no release, calibration,
    witness or demand-gate claim.
- **Exact net-revision demand baseline (`fdcare-world::demand::revision`, BD-045):**
  `fit_revision_baseline` fits separate positive and negative net movements from
  the same bounded, explicit-lag `TriangleRow` inputs as the additions baseline.
  For each lag, additions per starting count are `sum(max(to-from,0))/sum(from)`;
  removals per starting count are `sum(max(from-to,0))/sum(from)`, bounded in [0,1].
  Every projected step retains its exact starting count, additions, removals and
  resulting count. The result follows `C_next = C + added - removed`; counts stay
  nonnegative without clipping, while the separately typed net change may be negative.
  - A training revision 12-to-11 produces an additions rate of zero and a removal
    rate of 1/12: a younger count of 24 projects to 22 with two modelled removals.
    Mixed directions preserve both components instead of labelling a declining
    additions factor. D.13's additions-only toy keeps its exact answers.
  - Validation, paired-lag statistics, support ordering and typed missing,
    suppressed and shutdown states are shared with the additions kernel. Every
    required future lag must be estimable before projecting. The existing 723,
    255 and 107 refusals and input bounds apply, and emitted step traces are
    bounded by the validated triangle rectangle. Fitting does not compute an
    additions-only projection first.
  - The versioned algorithm `fdcare.net-revision-baseline/1` assumes historical
    component rates transfer to the target cohort. These are minimal net splits;
    source totals cannot identify gross additions/removals or correction causes.
    Results are uncalibrated deterministic model quantities with no confidence
    interval, publication authority, source-observation, witness or gate claim.
    `RevisionBaseline::digest()` streams a canonical identity of the algorithm,
    paired totals, rates, complete projection steps and unavailable reasons.
    Callers must retain authenticated source identities and joined rights.
- **Authenticated aggregate demand replay (`fdcare-world::demand`, BD-045):**
  `DemandArchive` verifies pinned canonical `FMT-VINTAGE-1` aggregate manifests,
  content and terms using the shared S0 codec before admitting any cell. It
  preserves the original manifest version, edition, exposure vintage, acquisition
  metadata and rights. Immutable source/basis/vintage identities are idempotent;
  changed bytes, duplicate release clocks or changed terms fail atomically.
  - `DemandTimeline` retains explicit missing captures and cells at their declared
    lags. `fit_chain_ladder` connects authenticated timelines to the exact kernel,
    retains input/protection identities and joined rights, and rejects mixed
    source bases, count supports or population exposures. Computation digests
    identify versioned inputs; they do not independently certify model outputs.
  - Adjacent archived releases produce `RevisionStep` values with a derived net
    additions/removals split and `Unattributed` cause. New, removed and unavailable
    observations remain separate states. Any suppression in the archive protects
    that source/cell across all selected vintages, including schedules that omit
    the suppressed vintage. Explicit terminal withdrawal or source loss prevents
    fitting from an older count; it is never relabelled an agency shutdown.
  - Bounds are 1,024 snapshots, 250,000 archive cells and 128 MiB of original input
    bytes, with a 65,536-cell model rectangle/metadata budget checked before
    cloning. The archive is an in-memory projection; durable original captures
    remain the caller's responsibility. No I/O or new dependency is introduced.
  - This adapter admits provisional WONDER residence/occurrence aggregate counts
    only. Native captures and explicit edition-aware reliability use the separate
    APIs below. Native StatCan uses its own source support and archive described
    below. The public complementary-suppression release view remains separate
    work. This does not complete `GATE-DEMAND-00`.
- **Native StatCan demand replay (`fdcare-world::demand`, BD-045):**
  `NativeStatCanArchive` accepts a pinned existing native manifest and the original
  CSV, WDS metadata, terms and captured source registry through `NativeStatCanInput`.
  The shared parser and exact four-input producer lineage reconstruct the complete
  manifest, attribution rights, PII declaration and original cube-end freshness.
  Independently supplied current admission must match the retained source.
  - Snapshots retain source-native geography, DGUID, age, sex, vector, coordinate
    and reference week. No Residence/Occurrence basis, monthly aggregation,
    population denominator or Canadian suppression interval is invented.
  - Manifest order follows release time before capture time. Exact reimport is
    idempotent; a recaptured old release cannot become newest. Conflicting data
    for one release and changed source terms refuse before archive mutation.
  - Timelines require explicit capture digests and reporting lags, preserving
    missing captures, missing observations, source symbols and observed zero.
    Revisions compare adjacent retained releases with unchanged support and
    population declarations; signed net changes retain the exact source endpoints
    without turning withdrawals into negative count cells.
    Source confidentiality and the program's protected observed counts 1–9 across
    retained history protect derived series and comparisons without changing the
    authenticated original snapshots or their source-state labels.
  - `fit_chain_ladder` accepts explicit reporting-lag schedules across reference
    weeks of one unchanged vector, geography, DGUID, age, sex, coordinate and
    population declaration. It returns the existing exact additions-only baseline,
    original selected timelines, joined rights and a deterministic computation
    identity binding the admission registry and selected/protection inputs.
    Missing captures and absent observations stay holes. A latest explicit missing,
    rounded-zero, unreliable or terminated observation cannot revive an older
    count. Protection from any retained capture also applies when that capture is
    omitted from the requested schedule. Observed zero remains usable; no Canadian
    interval or shutdown state is inferred. Inputs are bounded before cloning to
    1,024 cohorts/lags, a 65,536-cell rectangle, and 65,536 combined selected slots
    and retained protection identities. Twelve authenticated public-API regression
    cases cover exact factors and estimates, sparse lags, removals, unavailable
    states, whole-history protection, support/clock consistency, provenance,
    allocation bounds and arithmetic overflow. Model estimates carry no calibration,
    publication, witnessing or `GATE-DEMAND-00` completion claim.
  - Imports bound total bytes, capture count and cell count before admission.
    This pure API performs no I/O, source acquisition, forecast registration,
    witnessing or release. Eight new integration fixtures exercise replay,
    original-input tampering, revisions, sparse lags, clocks, rights and protection;
    eleven original parser cases remain in the shared core module.
- **Native WONDER demand replay (`fdcare-world::demand`, BD-045):**
  `NativeWonderArchive` accepts `NativeWonderInput`: the pinned existing native
  `FMT-VINTAGE-1` manifest and original TSV, operator metadata, county catalog,
  terms and captured source-registry bytes. It reconstructs the producer's exact
  five-input lineage, rights, PII declaration and capture metadata before mutation.
  Full manifest equality rejects tampering or a forged live/witness status; the
  retained source must still agree with the independently supplied current admission.
  - `NativeWonderSnapshot` retains actual county/month rows, query-support digest,
    source count/rate states and original metadata. `NativeDemandSeries` binds its
    county/month, source basis, query support, county catalog, edition and exposure.
    Opaque query criteria are not invented age/sex dimensions. An unknown query can
    be replayed, but cannot supply an assumed comparable model or revision.
  - `NativeDemandTimeline` keeps declared vintage/lag positions, absent captures,
    absent rows and explicit source missingness distinct. Fitting requires one
    county and matching support, edition, basis and population exposure; different
    months are reporting cohorts. Missing latest source counts block reuse of older
    values. Suppression in any matching archived vintage contributes provenance
    and withholds exact derivatives, even outside the selected schedule. Unknown
    query suppression conservatively protects the same county/month across queries.
  - Native revision comparisons use adjacent declared vintages, keep the derived
    additions/removals split nonnegative, and never difference incompatible supports.
    Coarser query totals retain their own support. Changed editions refuse 271,
    exposure mixing 726, mixed bases 101, personal data 258, changed terms 260,
    changed source admission 250/257/265, and digest mismatches 235.
  - Bounds remain 1,024 captures, 250,000 cells, 128 MiB of retained input budgets,
    and a 65,536-cell model rectangle checked before allocation. Exact model results
    retain their joined input rights and versioned computation identity. The API is
    pure and introduces no dependency on the ingest closure, no durable capture
    writer, no rate-policy inference and no public publication authority.
- **Authenticated revision-baseline composition (`fdcare-world::demand`, BD-045):**
  `DemandArchive`, `NativeWonderArchive` and `NativeStatCanArchive` each expose
  `fit_revision_baseline` over their existing explicit series requests. Their
  result types are `ImportedRevisionBaseline`, `NativeImportedRevisionBaseline`
  and `NativeStatCanImportedRevisionBaseline`, respectively. Each exposes immutable
  `inputs()`, `model()`, `rights()` and `digest()` views.
  - Shared preparation authenticates the same timelines and enforces the same
    source-specific support, basis, edition, exposure, lag, source-state and
    allocation rules as the additions baseline. Full retained protection history
    contributes even when the requested schedule omits a protected vintage.
    The revision path does not evaluate an additions-only product, so its overflow
    cannot hide an otherwise representable revisions-aware result.
  - Computation identities bind the versioned model output, canonical selected
    and protected timeline identities, current native admission where applicable,
    and canonical joined rights. Reordering requests and captures preserves the
    result. Changing evidence or admission changes its identity even if the
    numerical forecast is identical. Original capture clocks and archive contents
    are never rewritten, and model fitting supplies no release or calibration claim.
- **WONDER cells under their own edition (`fdcare-world::demand`, BD-222, `GATE-DATA-02`):**
  `WonderEditions` is a caller-supplied table of `WonderEdition`s: identity, first data vintage,
  printed suppression range and the all-age and infant `ReliabilityRule`. `read` interprets a
  `NativeWonderSnapshot` under the edition in force at its data vintage and returns `EditionCells`,
  one `ReleaseInputCell` per row, ready for the count release view.
  - The capture must name that edition (`271`), a vintage before the table refuses `728`, and an
    export without published criteria refuses `725`. The key's stratum holds the ages and the query
    digest, so cells of two queries never share a key.
  - Against an earlier capture of the same basis, query, catalog and exposure (`101`, `251`, `726`)
    two exact counts give a signed `revision`; a suppressed side gives none. A row missing from the
    later file stays as an unavailable cell, since an export can leave zeros and suppressed rows out.
    The earlier capture is only read, and may belong to an earlier edition.
  - `reliable_from` turns a rule into the fewest deaths it leaves unflagged; for a relative width it
    uses `garwood_limits` below 100 deaths and the normal limits above. A printed flag that the
    edition's rule cannot have set refuses `271`, in `read` and in `WonderEdition::check_verdict`:
    the program's floor of 20 deaths is applied by the release view and never written into the cell.
  - A numeric rate without its limits is `NotShown`; none are computed. The table itself is not
    evidence of what the publisher announced: its author answers for the rules and dates.
- **Edition-aware demand reliability (`fdcare-world::demand::reliability`, BD-045):**
  `assess_wonder_cell` evaluates an interpreted S0 `WonderCell` using explicitly
  supplied `EditionReliabilityRules`. The cell and rules must name the same exact
  source edition; all-age and infant measures each require their own rule. A
  retrieval date never selects a rule or retroactively changes an older vintage.
  - `CellReliability` retains the cell, vintage, edition and population-vintage
    identities. Its computation digest binds the complete cell (including support,
    coding, lag, status and revision), selected measure, source rule and separate
    program `MinDeaths(20)` rule. This digest is not publisher authentication or
    publication authority; the caller authenticates the interpreted source.
  - Source count thresholds and supplied relative confidence-interval widths are
    evaluated exactly with integer arithmetic. No confidence interval or withheld
    rate is reconstructed. Source reliability and the program floor are separate
    verdicts; a source-reliable rate may remain below the program's count floor.
  - Protected counts keep canonical program support `[0,9]` and their narrower
    source-edition support. Protected, missing and withdrawn cells cannot supply
    numeric rates. A withdrawal may retain an earlier count or protected interval
    while its reliability remains NotAssessable. Released zero remains distinct
    from suppression and shutdown; a zero rate's relative width remains
    NotAssessable.
  - Missing or invalid edition rules refuse 728, missing population vintage 726,
    incompatible edition/support/CI metadata 271, and inconsistent protection 255
    (exit 7). Other refusals use exit 3. Synthetic fixtures cover the 7/8/20-count
    CI examples, the exact 160% boundary, edition changes and separate infant rules.
    The aggregate capture profile gains no inferred rate or reliability metadata.
- **Bounded complementary count views (`fdcare-world::demand::release`, BD-045):**
  `CountReleasePlan` freezes an explicit source/basis/measure context, a complete
  declared support universe, source-total/member relationships and an explicit
  requested release mask. `CountReleaseHistory` previews a `ReleaseBatch` and retains
  only a `CheckedCountRelease` bound to that exact plan and prior history.
  Source cells, vintage-specific edition rules and rights stay immutable.
  - The complete frozen mask is proved against all retained views through the S0
    back-solve proof in one pass. Requested counts must be original released
    observations above nine; source counts from zero through nine remain withheld.
    An unsafe requested mask refuses the entire preview without a fallback mask.
    No count or coarser total is synthesized. This avoids revealing failed numeric
    candidate tests through a changing output pattern.
  - Nonselected rows use a common protection marker and carry no source-cell hash
    or reliability tag that could reveal a hidden count or distinguish source zero
    from other protected values. Original evidence stays internal. Proof constraints
    retain the known lower bound of ten for original larger released counts, so a
    hidden neighbour cannot be treated as a possible small count to pass the proof.
  - Every declared total/member equality remains in the proof even when the total
    itself is withheld, preventing overlapping totals from reconstructing it.
    Per-vintage proof auxiliaries are private mathematical terms and never output
    rows. Original source totals are checked against their supplied members before
    selection; withholding a neighbour cannot conceal a source contradiction.
  - A numeric rate is copied only from its original validated source record, when
    its supporting count is in the same selected view and both the source-edition
    reliability rule and separate program floor pass. A withheld count never
    carries a numeric rate. Source confidence limits are retained, never fitted.
  - The history binds all source cells, exact rules, rights, support and vintage
    declarations. Preview does not mutate it; stale previews and changed plans
    refuse atomically. The bounded profile admits at most 32 support keys,
    8 declared margins and 8 retained vintages, with at most 128 conservatively
    counted proof variables including auxiliary terms. Exhaustion fails closed.
  - `ReleaseProofStatus::DeclaredHistoryChecked` describes only the supplied
    complete declared relationships and history. This pure projection does not
    authenticate the source crossing, discover omitted auxiliary knowledge,
    register a public release view, authorize export or complete a public gate.
    The caller must fix the requested mask independently of hidden numeric values,
    retain the complete actual disclosure history and pass ordinary rights/export
    checks before using rows outside the model. Refusals, retained evidence and
    internal computation identities are not public projection payloads.
- **Implemented M0 module (`fdcare-world::binding`, BD-057):**
  - `WorldSelector`, `WorldDescriptor`, `WorldCatalog`, `BindingSource`, `BoundWorld`, `SessionBinding`,
    `WorldOperation`, `WorldBindingError`, `require_bound`, and `check_world_operation`.
  - Strict bounded context formats `fdcare.world_catalog/1` (operator-provided identities and data digests) and
    `fdcare.world_session/1` (selected identity plus data digest), with deterministic TOML and catalog fingerprint.
    Neither format carries credentials, mandates, effect grants, sealed truth, or a sealer health assertion.
  - Selector precedence is explicit argument, environment context, then session. Invalid higher-priority input
    never falls back. No default world exists; an empty catalog advertises zero worlds. Sim is admitted at M0,
    Replay at M1, Shadow at M2; Real never. World identity checks compare both kind and instance.
- **Implemented M0 module (`fdcare-world::ops`, BD-051):**
  - `ops::queues`: `OfferedLoad`, `Probability`, `erlang_b` (bitwise-portable `M/G/c/c` recursion, `KA-DC-1`,
    `KA-DC-30`, FS-1 cooler sizing), `min_slots_for_blocking`, `CoolerPoolingSummary`, `compare_cooler_pooling`,
    `ErlangAParams`, `ErlangAResult`, `erlang_a` (`M/M/n+M` Garnett-Mandelbaum-Reiman birth-death chain),
    `SinusoidalArrivalSpec`, `StayDistribution`, `mt_g_inf_integrated_load`, `mt_g_inf_integrated_load_quadrature`,
    `poisson_pmf`, `poisson_cdf`, `poisson_upper_tail`, `mt_g_inf_occupancy_tail` (`KA-DC-27`).
  - `ops::retort`: `ThermalState`, `RetortConfig`, `CremationJob`, `ScheduledCycle`, `TwoRetortSolution`,
    `evaluate_single_retort`, `solve_two_retort_hot_loading` (`KA-DC-28`, §16.8 `E283` integer minutes & therms).
    The fixed-order evaluator starts as soon as possible. The two-retort proposal may wait. For up to eight
    jobs it minimizes finish time, then fuel, then the chronological sequence of (start minute, retort
    index, input index). A warm load requires a gap from turnaround through the inclusive hold limit.
    A cold preheat must fit after turnaround. Release bounds propagate backwards along hot runs.
    Each retort may use the full common deadline when choosing fuel and resolving ties. The reported
    count covers feasible pairs of job orders once each. No scan depends on the size of the time horizon.
    The schedule grants no authority to start a cycle.
  - `ops::trade`: `TradeRoute`, `TradeCase`, `TradeCapacity`, `TradeAllocation`, `InfeasibilityWitness`,
    `TradeOutcome::{Feasible, Infeasible}`, `local_uncoordinated_routes`, `solve_trade_routing_exact`,
    `evaluate_trade_fifo_order` (`KA-DC-31`, exact `i128` `Money`), `FlPreneedMerchandiseItem`, `FlPreneedContract`,
    `FlTrustComparison`, `fl_preneed_deposit_per_item`, `fl_preneed_deposit_pooled_aggregate`,
    `compare_fl_trust_paths` (B4 `$4,350` vs `$4,160` per contract, `$38,000` on 200 contracts, exact `i128` `Money`).
  - `ops::{OpsRefusal, OpsError}`: typed operations refusals (`FDCARE-REF-152`, `FDCARE-REF-153`, exit `3`).
- **Implemented M0 boundary module (`fdcare-world::authz`, BD-008; splits to `fdcare-authz` at M2):**
  - Imports **only** S0 (`fdcare-core`; `INV-SCOPE-2`), zero sibling world imports, zero `asupersync::Cx`.
  - `AuthzEngine`, `ActPacketRequest`, `ActPacketDraft` (non-minting; compile-fail doctests enforce zero conversion
    to `HumanAct<K>`), `ObjectionCheckInput` (D5 `G-OBJECTION` non-expiring interlock check: `332`/`317`/`118`),
    `AuthzTraceEvent`, `AuthzTraceSink`, `VecAuthzTraceSink` (non-PII JSONL trace for `e2e:reserved-acts`).
  - Every agent submission against any reserved or `Indeterminate` (deleted/missing) act refuses `340
    ReservedActByAgent` (exit `7`) with fix `fdcare act packet <subject> <ActId>`.
- **Implemented M0 module (`fdcare-world::registers`, BD-049):**
  - Five canonical domain register cells (`FMT-REG-CELL-1`, magic `b"FDRC"`, v1, hand-written little-endian codecs,
    zero `serde`): `RegisterCellKind::{Custody, Case, Space, Contract, Trust}`, `RegisterPayload`, `ProviderCaseId`
    (provider-scoped `(OperatorId, CaseId)`), `LineageEventId`, `CaseEvent`, `CustodyEvent`, `CustodyState`,
    `CustodyLocation`, `RemainsForm`, `DiscrepancyKind`, `SplitChildSpec`, `TransformOutputSpec`, `SpaceEvent`,
    `ContractEvent`, `ContractStatusTag`, `SimMaturityEvidence`, `TrustEvent`, `TrustKindTag`.
  - Each cemetery space retains its effective calendar. Late events are inserted
    in effective order, after previously committed events at an equal instant.
    Replaying that space must preserve every accepted successor. An impairment
    keeps the right outstanding and blocks interment until restoration.
    `ProjectedRight::effective_at` checks issue and cancellation at the current cut.
    A credit linked to a right requires that interval (140). An earlier cancellation
    cannot invalidate an accepted deposit. Occupied slots cannot be freed by
    cancellation. The v5 cell and combined summaries bind the calendar and
    latest linked credits while earlier summary functions and wire tags remain
    available. M0 supplies no availability certificate or agent authority.
  - Deposits (140, exit 3) require an established account, exact account
    currency and edition, and a nonzero evidence reference. Funeral preneed
    takes a contract. Cemetery merchandise and services take a contract and
    may also cite its right. Care and construction take an effective same-site
    right. Construction binds the first project's ID for subsequent credits.
    When a right names a contract, its purchaser must hold that right and
    execution must precede or coincide with issue. Two explicit references
    must describe the same sale. A contract must cover the credit in that
    currency and edition, after execution and before a recorded termination.
    Later termination cannot invalidate an accepted credit. Equal times
    retain committed order. M0 has no cross-edition equivalence table.
    `TrustEvent::opening_care_principal` encodes an observed Sim opening
    endowment on an unused care account. With both references absent the
    projection recomputes the exact opening from establishment, amount and
    time. A zero net balance does not reopen this path. Linked references
    remain observations. Only the funding kernel computes the amount due.
    The v1 through v5 summaries retain their historical encodings. Compare
    the complete projection for the new decision fields.
  - Withdrawals, distributions and refunds share one source-of-funds rule.
    A debit may take at most `ProjectedTrust::checked_spendable_minor`. For
    perpetual care that is signed income less every debit already charged,
    of any kind; for other accounts it is the balance. Care principal backs
    no debit at M0, a loss authorizes none, and income drawn once cannot be
    drawn again. A larger debit refuses 142 (exit 3). The balance is
    principal plus that net income. A credit after which the debit total,
    net income or balance would not fit in `i128` refuses 140 (exit 3), so
    `balance_minor` cannot overflow on a reachable state.
  - `WorldRegisterProjection::compare_state` compares all five registers in
    wire order, including private histories, indices and counts. Map insertion
    order has no effect. A mismatch reports only the first cell. Neither v1,
    v2 nor a later read summary can establish full decision equivalence.
  - `tests/support/register_restart.rs` supplies the same fixed demonstration observations
    to the lab and the WP-13 harness without extending the library API. Two bilateral handoffs
    precede storage, identity evidence and paired interment. The control case stays unchanged.
    The third unit's physical recovery at hour 25 retains its missed hour-24 deadline.
    Proposed late storage refuses 122. All act references are synthetic Sim observations.
  - M0 contract cohorts accept two exact ASCII series. The quarterly trust series
    (`2026Q1-65_74-F-TRUST`) uses Q1 through Q4, a ten-year band starting in 5
    and `F` or `M`. The annual preneed series (`age-70-79-v2026-preneed`) uses
    a ten-year band starting in 0 and no sex field. Both bounds have two digits
    and each vintage is a four-digit year. Product and period classify the contract.
    Only age band and sex describe a cohort member (INV-PN-5). The generic S0
    opaque ID and its wire encoding are unchanged.
  - Contract wire tags 1 through 4 retain their original bytes. Tag 5, `ObserveSimMaturity`,
    records a completed match as a Sim input only. Its beneficiary, full provider case, decedent,
    occurrence, evidence and performed act stay bound to one contract. The act must follow both
    execution and case opening and be available at the effective match instant. An opaque reference
    alone or a generic request to enter Matured refuses 179. Only the matched contract can reach
    Fulfilled. A dispute on that provider case blocks the performed act, effective match and
    fulfilment at each disputed instant, even after reopening (179). An unresolved dispute
    also blocks a newly submitted match or settlement. Status times start at case opening,
    never regress (120), and follow committed order at equal instants. The original case
    events retain this history without changing the wire format or past digest versions.
    Cancelled, Transferred and Fulfilled are terminal for the original operator.
    Invalid transitions, duplicate payments and attempts to replace a match refuse 176.
    A payment cannot predate the effective terms. A rejected write leaves its identifiers available.
    `cell_state_digest_v4` and `state_digest_v4` include the effective clocks and performed association.
    The first three digest versions stay readable. Licensed-act verification by the sealer belongs to M1.
  - Pure deterministic `BTreeMap`-ordered projection kernel (`WorldRegisterProjection`) enforcing one episode per
    `(OperatorId, TenantDecedentKey)`, acyclic physical-remains lineage DAG (`ADR-CUST-09`), zero-margin bilateral
    custody & holding-clock guards (`ODR-03`), space/right/interment capacity (`§18`), contract/maturity guards
    (`§19`), and trust/perpetual-care principal guards (`§20`); no `ActRecord` constructor (enforced by
    `compile_fail` doctest; BD-050 gate).
  - §15.2 custody counterexample schedules (`build_s0_s1_s2_schedules`, `S0_S1_S2_SHARED_DAILY_TUPLES =
    [(3,0,3,2),(1,2,2,2),(0,2,0,0)]`) distinguishing clean `S0` from `S1` (30 h ambient breach `122`) and `S2`
    (token swap `121`).
  - Schema & byte PII/T3 audit (`canonical_register_schemas`, `audit_register_schemas`,
    `audit_payload_bytes_for_pii`), non-PII structured decision tracing (`RegisterTraceEvent`, `RegisterTraceSink`),
    and typed refusals (`RegisterRefusal::to_refusal` backed by `RefusalCatalog::embedded_m0()`).
  - Persistence & bit-identical replay bind onto `fdcare-ledger::registers` (`Layer S1`: `RegisterLedgerEngine`,
    `SingleCellRegisterKernel`, `FiveRegisterReplayKernel` on real `CommitSequencer` + `replay_at_anchor`).
- **Implemented M0 module (`fdcare-world::custody`, BD-050, `GATE-CUSTODY-00`, `KA-DC-8`):**
  - Phase-typed human act records (`ActRecord<P: PhaseBody>` across `Authorized`, `Performed`, `Disputed`, `Corrected`)
    and kind-typed performed references (`KindedPerformedActRef<K: ReservedActKind>`) with **zero** public or
    crate-visible constructors outside `fdcare-authd` and `fdcare-sealer` (`INV-P8`, `ADR-PROG-01`), plus
    `ObservationRecord` (sensor/observer evidence that never advances custody).
  - Sealed type-state two-leg transfers (`SignedGiveLeg`, `SignedReceiveLeg`, `CompleteTwoLegTransfer::pair`),
    `ActiveRemainsUnit` / terminal `ConsumedRemainsUnit` (zero transition APIs), `Preservation::Embalmed` accepting
    only `KindedPerformedActRef<EmbalmingPerformed>`, and `LineageEvent` requiring performed act references.
  - Non-overridable interlock enforcement (`AllowsOverride` sealed trait + `InterlockOverridePacket` +
    `check_interlock_override`) blocking any override path for `121` or `125`–`129` at both compile time and runtime.
  - Evidence-based holding-clock evaluation (`Environment`, `SensorTrace`, `HoldingClockStatus`,
    `evaluate_holding_clock_status`, `CUSTODY_HARM_MARGIN == 0`): `4.4 °C` straddling `40 °F` leaves clock running
    fail-closed + raises advisory; setpoint without reading discharges nothing (`E299`).
  - Runtime bilateral custody state machine (`BilateralCustodyLedger`, `BilateralCustodyState`, `GiveLegEvidence`,
    `ReceiveLegEvidence`, `BilateralLegPair`, `ConservationReceipt`, `StudyFault`) enforcing `F-DC-1`, `KA-DC-8`
    zero-margin conservation, and domain-separated canonical BLAKE3 leg-digest binding (`GIVE_LEG_DIGEST_DOMAIN`,
    `RECEIVE_LEG_DIGEST_DOMAIN`, `canonical_digest`, `verify_digest`; any post-signing field alteration refuses
    `FDCARE-REF-342` `PacketChangedAfterHumanAct`, exit `6`), plus `S0`/`S1`/`S2` checker vs. count-only control
    (`evaluate_count_only_control`, `check_custody_schedule`, `evaluate_s0_s1_s2_fixture`) and exhaustive
    `registries/reserved_acts.toml` audit (`verify_no_agent_action_class_for_any_registry_row`).
  - All 10 named `GATE-CUSTODY-00` compile-fail clauses pinned by exact `rustc` error codes in
    `fdcare_world::custody::gate_custody_00_proofs` (verified by `cargo test -p fdcare-world --doc`).
- **Planned public types & formats (later M0–M2 beads):** Full bilateral dual-TagDigest CLI verbs (`BD-088`–`BD-094`),
  `FMT-RESERVATION-1`, `FMT-OPS-SWAP-1`, `Discrepancy`, `ConsumerDelivery` (`FMT-UTTER-1`), `CardPin`
  (`FMT-CARDPIN-1`), surface readers (`FMT-SURF-1`), `DecisionCard`, effect FSM types.
- **Determinism class:** `Exact` for integer retort scheduling (`KA-DC-28`), `i128` trade routing (`KA-DC-31`), and
  Florida trust arithmetic; `BitwisePortable` for basic-arithmetic Erlang-B/Erlang-A recursions; `<= 1e-5`
  tolerance verified for `M_t/G/∞` sinusoidal occupancy tails (`KA-DC-27`). Driven strictly by pure inputs (INV-P5).

## Invariants and Guards

- **INV-P5 / INV-CX-2:** Cx-free pure kernel; zero I/O, zero ambient clock, zero `asupersync` dependency.
- **INV-UNIT-1 / INV-MONEY-1:** All monetary arithmetic in `ops::trade` uses `fdcare_core::money::Money` (`i128`
  minor units, zero floating point); queue/physical scalars pass through validated domain types (`OfferedLoad`,
  `Probability`, `ErlangAParams`, `SinusoidalArrivalSpec`, `StayDistribution`).
- **INV-OPS-1 / INV-OPS-3 / INV-OPS-4:** No overlapping retort cycles on a single chamber; trade routing uses
  marginal consolidated costs; infeasible trade instances return an explicit `InfeasibilityWitness` (`FDCARE-REF-153`)
  rather than a synthetic cost number.
  Initial retort warmth expires after the configured hold window measured from time zero; a first job at the
  exact boundary remains hot. A delayed first job uses the ordinary cold-start preheat and fuel accounting,
  without a between-cycle turnaround before the first cycle.
- **INV-P8:** Reserved human acts are unrepresentable as agent actions.
- **INV-P9 / ADJ-10:** Every consumer-facing byte comes exclusively from `utter` template + typed-slot rendering over
  a published GPL; no per-family price discrimination, grief targeting, or voice cloning.
- **ODR-03 / INV-CUST-1..10 / INV-P10:** Custody-harm margin is 0; every custody transition that could lose, swap,
  commingle, or double-release a decedent refuses (`120`–`129`, `750`–`754`); lineage DAG is strictly acyclic;
  provider-scoped `CaseId` allows at most one case episode per `(OperatorId, TenantDecedentKey)`; register cells
  carry tag digests and opaque IDs only (zero decedent name, calendar date, or T3 field; `215`/`175`).
  Direct lineage edges require two known units of the same decedent. The link may span
  provider episodes and changes neither unit's custody. M0 admits no joint batch.
  The custody digest binds the lineage event IDs consumed by direct links and
  container replacements as well as unit origins. Rebuild affected projections
  from their original ledger events before comparing digests across versions.
  Every intake, return, division, transformation and reunion records the new unit's
  `origin_at` separately from ambient exposure. An identity scan (124) or container
  replacement (120) cannot predate the unit or its current container. A derivation
  requires every input's current container to exist by the event instant (754).
  A direct link requires both units to exist by that instant (754). Equal times
  respect replay order. Refused events leave the lineage ID available for retry.
  `cell_state_digest_v2` binds the custody cell's version 1 digest, ordered unit IDs,
  creation times and optional recipient digests. Absence differs from a present
  all-zero digest. The other four cell digests are unchanged. `state_digest_v2`
  combines those five cells. Frozen reads retain `cell_state_digest` and `state_digest`
  for compatibility. Version 3 adds each unit's `custody_since` to the version 2
  custody summary in unit ID order. `cell_state_digest_v3` leaves the other four
  cells alone. `state_digest_v3` combines all five. These summaries confer no authority.
  Replaying the original FMT-REG-CELL-1 bytes reconstructs the effective custody
  instant from intake or derivation, Give, Receive, storage movement, loss, each
  reconciliation and terminal transition. An impossible history refuses on replay.
  Event time governs physical control per unit. The signed ledger and register both
  reject a Give before the current holder took custody (126). Moves, replacement,
  recovery, release and interment cannot predate the physical state they change (120).
  Every consumed lineage input must be available (754). Equal instants follow append
  order. Older observation and scan evidence can still arrive for the relevant unit
  and container. Neither its arrival nor a later record time advances physical control.
  A storage move (120) or Give leg (126) cannot use a unit's current container
  before that container entered custody, even if a replacement retained the tag.
  Transform and reunion inputs must share settled custody, holder, location, decedent and provider episode;
  every open discrepancy in the provider case blocks split, transform, reunion, release
  and interment, including evidence on a terminal sibling (INV-CUST-4). Objections take
  precedence (128). Identity, unilateral and restore holds name their originating unit (129).
  Other open discrepancies leave disposition clearance indeterminate (124). An objection
  ID identifies one subject across provider cases and remains spent after resolution.
  Duplicate IDs, mismatched resolutions and clearance before the objection or discrepancy
  opened refuse with 120. Open holds never expire. After clearance, a replayed irreversible
  event dated within `[opened_at, cleared_at)` still encounters that hold. At the clearing
  instant, the resolution or closure must already have been applied. Recompute projections
  with objection history or closed discrepancies from the ledger to bind the new timestamps
  and resolution references in the custody digest. The stage-2 scan stays unit-local.
  A mismatched reader observation immediately blocks irreversible steps across its
  provider case (121 after the named holds and required scan checks). Custody, clocks
  and cooler occupancy stay unchanged. A fresh stage-2 match on that unit must cover
  the latest conflicting reading (§27.8). A matching observation, new container or
  discrepancy closure alone cannot clear it. A formal identity discrepancy separately
  requires its own closure (129). A scan dated inside that hold cannot clear the conflict.
  Late observations use the tag bound at their effective instant. Ties follow append order.
  The v1–v6 summaries retain the original scan and append-time mismatch count. Replaying
  the event bytes reconstructs the observation intervals for full structural comparison.
  Outputs preserve the earliest active ambient clock. Transformation and reunion carry the
  compatible input recipient constraint forward. A conflicting input or a transform output
  naming a different recipient refuses with 753 before any input is consumed. Omitting an
  output destination retains the input constraint. With no bound input, each declared output
  keeps its own optional destination. Division has separate child-specific destinations.
  Reunion also refuses mixed forms. Every newly split, transformed or reunited unit requires
  its own stage-2 identity record. Rebuild affected projections from the original event bytes.
  Refrigerated split and transform outputs must fit the site's rated capacity after their inputs are
  consumed; unrelated and unresolved occupants retain their bays. Equal-size replacements and occupancy
  reductions remain admissible after a capacity loss. A container change clears stage-2 verification,
  including when its tag is retained, and refuses while a bilateral handoff remains open.
  Replacement times cannot go backward (120). A scan performed before the latest
  replacement cannot verify that container (124). Release, interment and division require
  a recorded scan on the current unit and container at or before the act (124).
  Division checks its parent after validating the inputs and cooler space, before
  consuming the parent or creating children. No child inherits that scan. At equal instants the
  scan must come first in replay. Repeat scans retain the earliest qualifying
  instant and the first act reference at that instant. The custody digest binds
  this evidence, the replacement time and container ID. The public scan indicator
  reports that a scan exists, without granting permission for an earlier disposition.
  The signed leg, signed pair and register require a countersignature deadline strictly
  later than the Give (126). An immediate Receive remains valid in a positive window.
  A pending Give retains the accountable giver, location, ambient exposure and both ends of the
  countersignature window. An otherwise matching Receive outside `[given_at, countersign_by]`
  refuses with `126` (exit 3) before admission or mutation. Replay derives `given_at` from the
  existing Give timestamp. `FMT-REG-CELL-1` event bytes stay unchanged. Recompute projections
  containing open transfers from the ledger because the derived digest now binds both endpoints.
  Each accepted Give and Receive has its own custody leg ID. The projection keeps both
  IDs in `custody_legs`, including the Give on an expired or reconciled transfer.
  The signed ledger independently retains each accepted Give digest. Its `signed_receipt`
  lookup returns the matching Receive digest only after settlement. Returning to the
  same holder at the same instant does not permit replaying the original signature.
  Receive constructs a `UnitHandoff` from the open Give and the matching receipt.
  Reuse on either side, even for another unit, refuses 126. Rejection spends no ID.
  This pairing describes a single provider's custody history. A cross-tenant join
  still requires its own `TransferReceipt`. Compare the full replayed projection
  for leg identity. The frozen v1–v5 summaries predate this index.
  Custody loss retains an existing ambient holding-clock start independently of the loss timestamp. Repeated
  gaps and partial reconciliation cannot restart or discharge it, including a partial refrigerated restoration.
  A completed ambient restoration resumes that interval. Completed, capacity-accepted refrigeration ends
  the physical ambient interval. An ambient partial restoration starts one if none was running.
  The Sim intake limit is 24 hours, inclusive to the microsecond. A proposal can tighten that limit.
  Give, storage, container, lineage and terminal proposals refuse an overdue advance with 122.
  Receipt, loss and recovery preserve the first missed deadline before updating the physical state.
  Signed release and lineage consumption both require the actual event time. A settled unit
  with an open identity mismatch cannot take either path (129). Success records the terminal
  instant and ends ambient occupancy. Expiring a Give records any missed holding deadline
  separately from the transfer discrepancy. The sweep validates every clock and discrepancy
  ID before changing any unit or emitting any transition.
  An unresolved breach blocks further advancement, even after the unit reaches a cooler.
  Version 3 appends ordered breach records only when present. Event, v1 and v2 bytes stay unchanged.
  The physical label provides no legal clearance. `evaluate_occupied_holding_clock` separates provisional
  intake, an earlier supported origin and unknown origin. It checks the first qualifying act or calibrated
  reading against the deadline in event time, with exact 40 °F bounds and a matching occupancy interval,
  compartment and vehicle. Unknown origin or unrepresentable times fail closed.
- **INV-SCOPE-2 (§30.5):** Boundary modules `authz`, `effects`, and `utter` import only S0, `fdcare-claim`,
  `fdcare-law`, and each other's public types, never sibling world modules; `utter::seal` call sites are restricted.
- **KILL-ATLAS-1:** Never impute unknown national-atlas numbers (`FDCARE-REF-700`).

## Refusals with Exit and Fix

- `FDCARE-REF-308` (`WorldMismatchOrImplicitReal`, exit 7): operation/session world differs, session data was
  replaced, or environment/session selects Real; fix: `fdcare world list` and select an explicit context.
- `FDCARE-REF-325` (`RealClosed`, exit 7): explicit Real context or operation; Real stays closed through M4.
- `FDCARE-REF-329` (`ExecuteInReplayOrShadow`, exit 7): execution on a read-and-prepare context; fix:
  `fdcare world show`.
- `FDCARE-REF-345` (`NoWorldBound`, exit 2): domain operation without a world; fix: `fdcare world list`.
- `FDCARE-REF-346` (`InvalidInvocation`, exit 2): invalid/unknown world or malformed catalog/session; fix:
  discover an available world with `fdcare world list`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): Replay/Shadow context before its milestone; wait, or draft an
  amendment. Binding metadata never advances the active milestone.
- `FDCARE-REF-120` (`CustodyConservation`, exit 3): custody conservation residual, duplicate case episode, or
  terminal-unit reuse detected; fix: `fdcare custody trace --site S --day D`.
- `FDCARE-REF-121` (`IdentityChainBroken`, exit 3): `TagDigest` mismatch / token swap or decedent mismatch; fix:
  `fdcare act packet <case> IdentityVerified <stage>`.
- `FDCARE-REF-122` (`HoldingClockExceeded`, exit 3): unrefrigerated duration exceeds holding clock limit; fix:
  `fdcare deadline list --case C`.
- `FDCARE-REF-123` (`CoolerOverCapacity`, exit 3): cooler admission exceeds rated bay capacity (`G-HOLD`); fix:
  `fdcare ops capacity show --site S`.
- `FDCARE-REF-124` (`DispositionPreconditionIndeterminate`, exit 3): stage-2 identity or another precondition
  missing at disposition time, or scan predating the current container. In M0, inspect
  `stage2_identity_act_recorded` with `fdcare case show <case> --json` and check the
  recorded times before retrying.
- `FDCARE-REF-125` (`DispositionMethodNotLawful`, exit 3): requested disposition method is not lawful in the active
  jurisdiction edition (non-overridable); fix: `fdcare rules show --jur J --topic disposition`.
- `FDCARE-REF-126` (`UnilateralCustodyLeg`, exit 3): unilateral or mismatched bilateral custody leg; fix:
  `fdcare custody show <case>`.
- `FDCARE-REF-127` (`DecedentCustodyUnknown`, exit 3): downstream act attempted while unit is `CustodyUnknown`; fix:
  `fdcare act packet <F-…> DiscrepancyClosed`.
- `FDCARE-REF-128` (`RightToControlObjectionOpen`, exit 3): release/division blocked by non-expiring `G-OBJECTION`;
  fix: `fdcare act status <case>`.
- `FDCARE-REF-129` (`OpenIdentityDiscrepancy`, exit 3): irreversible step blocked by open identity discrepancy; fix:
  `fdcare discrepancy show <id>`.
- `FDCARE-REF-130` (`SpaceNotSaleable`, exit 3): space not designated saleable or impaired; fix:
  `fdcare space propose-saleable`.
- `FDCARE-REF-134` (`RightDoubleIssue`, exit 3): duplicate active interment right on same space; fix:
  `fdcare space show <id>`.
- `FDCARE-REF-135` (`InterOverCapacity`, exit 3): interment slot occupied or exceeds space capacity; fix:
  choose another right or space.
- `FDCARE-REF-140` (`TrustDepositShort`, exit 3): invalid or unknown trust deposit; fix:
  `fdcare trust deposits --due-before D`.
- `FDCARE-REF-142` (`PrincipalSourceNotPermitted`, exit 3): a trust withdrawal, distribution or refund exceeds
  its source of funds; perpetual-care principal backs none; fix: `fdcare trust draw plan`.
- `FDCARE-REF-152` (`CapabilityMismatch`, exit 3): retort/equipment capability mismatch (e.g., bariatric case with
  no bariatric-capable retort); fix: `fdcare ops capacity show --class C`.
- `FDCARE-REF-153` (`InfeasibleItinerary`, exit 3): demand exceeds available internal + trade capacity; returns
  `InfeasibilityWitness` naming demand, capacity, deficit, and affected cases; fix:
  `fdcare ops card <cand> --witness`.
- `FDCARE-REF-175` (`CohortKeyPiiField`, exit 7) rejects an unapproved cohort
  in typed projection and canonical contract decoding. Use an aggregate series
  above. No trimming or normalization occurs. Explicit register PII markers
  retain refusal 215 and take precedence.
- `FDCARE-REF-176` (`PaymentAllocationInvalid`, exit 3): duplicate contract/payment or payment on closed contract;
  fix: cite a valid award or commitment.
- `FDCARE-REF-179` (`MaturityMatchUnattested`, exit 3): contract maturity missing performed act attestation; fix:
  `fdcare preneed match propose`.
- `FDCARE-REF-215` (`PiiInRegister`, exit 7): decedent name, calendar date, or T3 field in register schema or payload;
  fix: write `TenantDecedentKey` only (`INV-P10`).
- `FDCARE-REF-248` (`InvalidInput`, exit 3): malformed `FMT-REG-CELL-1` canonical bytes; fix: supply valid canonical
  register payload.
- `FDCARE-REF-301` (`Cross-tenant data`, exit 7): cross-tenant boundary violated; fix: `fdcare coi check <effect>`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempted reserved human act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, family `AUTH-STALE`, exit 6): custody leg content altered after
  canonical BLAKE3 digesting (`leg_digest != canonical_digest()`); fix: `fdcare act status <H-…>` / re-prepare packet.
- `FDCARE-REF-469` (`FreeTextToConsumerChannel`, exit 7): non-template free text aimed at consumer channel; fix:
  `fdcare utter draft --template …`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): forbidden upward or cross-boundary import; fix: `move the type down`.
- `FDCARE-REF-700` (`UnknownAttributeNoNumber`, exit 3): numeric query on unknown atlas attribute; fix:
  `fdcare atlas gaps --attr <a>`.
- `FDCARE-REF-750` (`ConsumedUnitReused`, exit 3): consumed remains unit reused as input or release; fix:
  `fdcare custody lineage <unit>`.
- `FDCARE-REF-751` (`UnauthorizedRemainsSplit`, exit 3): remains split missing named children/destinations; fix:
  `fdcare act packet <unit> RemainsDivision`.
- `FDCARE-REF-752` (`UnauthorizedCommingling`, exit 3): cross-decedent merge or lineage edge refused; fix:
  `fdcare custody lineage <unit>`.
- `FDCARE-REF-753` (`UnitRecipientMismatch`, exit 3): release destination disagrees with `DestinationConstraint`; fix:
  `fdcare custody units --decedent <key>`.
- `FDCARE-REF-754` (`LineageIncomplete`, exit 3): orphan unit, duplicate lineage event, or cycle insert in lineage
  DAG; fix: `fdcare custody lineage <unit>`.

## No-Claims

- Never asserts regulatory compliance, identity verification, custody attestation, disposition authorization, remains
  release, trust funding, care-fund adequacy, consumer disclosure, legal requirement, inventory saleability, financial
  statement, or execution authorization (§S12). Physics cards/surfaces carry `NoRegulatoryCertification` (ADR-FSIM-06).
  The B4 Florida trust-arithmetic fixture is a synthetic preneed deposit verification case (not a statutory filing or
  legal opinion).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002 / BD-051 (later `FD-FSCI-00` only if admitted on named modules; never FrankenSim
  or FA deps).
- **Data / Pattern rows (later milestones):** `FD-FSIM-DATA` (Data posture for `cards::physics` at M1); `A-02`
  (Pattern analogue for `decide`).

## Verbs and Gates

- **Verbs:** None directly (library crate; exposed via `fdcare-cli`).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-RESERVED-01`, `GATE-ATLAS-00`,
  `GATE-DEMAND-00`, `GATE-CUSTODY-00`, `GATE-OPS-01`, `GATE-PRICE-01`, `GATE-UTTER-01`.

## Split or Retirement Condition

- **Mechanical M2 splits (§30.4, §30.6):** At M2 unlock, modules `demand`, `decide`, `cards` (incl. `cards::physics`),
  `authz`, and `effects` split mechanically into `fdcare-demand`, `fdcare-decide`, `fdcare-cards`, `fdcare-authz`,
  and `fdcare-effects` (OPEN-SCOPE-1 governs any earlier split only by owner ratification at M1).

## Boundary Module: authz

### Purpose, Layer, Closure and Unlock

- **Purpose:** Reserved-act authorization boundary module (`fdcare-world::authz`) drafting non-minting act packets,
  checking D5 non-expiring `G-OBJECTION` interlocks, and enforcing `INV-P8` so agents cannot mint any `HumanAct<K>`
  (plan §27.4–§27.8, §27.19, §30.5; BD-008).
- **Layer:** `K` (rank 2 boundary module; `INV-SCOPE-2` isolated from sibling non-boundary world modules).
- **Closure:** `main`.
- **Unlock:** `M0` (BD-008); mechanical split to `fdcare-authz` at `M2`.

### Owns and Does Not Own

- **Owns:** `AuthzEngine`, `ActPacketRequest`, `ActPacketDraft`, `ObjectionCheckInput`, `AuthzTraceEvent`,
  `AuthzTraceSink`, `VecAuthzTraceSink`, and non-minting packet assembly over `fdcare_core::acts`.
- **Does not own:** Minting `HumanAct<K>` (owned exclusively by `fdcare-sealer` in Sim and `fdcare-authd` in
  Shadow), domain registers (`ops`, `custody`, `contract`, `trust`), or `asupersync` I/O (`fdcare-runtime`).

### Public Types and Formats with Versions and Determinism Class

- **Public types:** `AuthzEngine`, `ActPacketRequest`, `ActPacketDraft`, `ObjectionCheckInput`, `AuthzTraceEvent`,
  `AuthzTraceSink`, `VecAuthzTraceSink`.
- **Formats:** Non-PII JSONL audit records (`target/test-logs/reserved-acts.jsonl`, schema v1) keyed by `Digest32`.
- **Determinism class:** `Exact` (pure integer/canonical-digest transitions; zero ambient clock or RNG; `INV-P5`).

### Invariants and Guards

- **INV-P8 / ADR-AUTH-02:** Zero conversion from `ActPacketDraft` or `AgentEffect` to `HumanAct<K>` (enforced by
  `compile_fail` doctests); every reserved or `Indeterminate` act refuses `FDCARE-REF-340`.
- **D5 `G-OBJECTION`:** Non-expiring objection interlock cannot be bypassed by TTL or agent override.
- **INV-SCOPE-2 (§30.5):** Imports only `fdcare-core` (S0), `fdcare-claim`, `fdcare-law`, own submodules, and sibling
  boundary modules (`effects`, `utter`); zero imports from `fdcare-world::ops` or other non-boundary world modules.

### Refusals with Exit and Fix

- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempted reserved or indeterminate act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-318` (`SeparationOfDutiesViolation`, exit 7): same `HumanId` assigned to separated slots; fix:
  assign distinct humans per `distinct_person_groups`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): boundary module imports a forbidden sibling world module or higher layer;
  fix: `move the type down`.

### No-Claims

- Never mints a `HumanAct<K>`, asserts legal consent validity, verifies identity, or authorizes disposition or
  cremains release (§S12).

### Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume / Lift rows:** None directly (uses S0 `fdcare-core::lift::hash::Blake3` via `fdcare-core`).

### Verbs and Gates

- **Verbs:** Exposed through `fdcare act packet` (`M0`/`M2`, via `fdcare-cli`).
- **Gates:** `GATE-RESERVED-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`.

### Split or Retirement Condition

- **Mechanical M2 split (§30.4, §30.5):** Splits mechanically into standalone crate `fdcare-authz` at M2 unlock
  without changing public signatures or introducing any new downward dependency.

## Boundary Module: demand

### Purpose, Layer, Closure and Unlock

`fdcare-world::demand` is a Cx-free K rank 2 module in the main closure. M0 readers use it to
replay mortality captures and evaluate proposed count views. It consumes S0 evidence without
linking the ingest closure or importing operational registers from sibling world modules.

### Owns and Does Not Own

The module owns vintage selection, signed revisions, reporting triangles, reliability assessment
and complementary suppression across retained views. The caller supplies the archive pins, observation
cut, declared support and edition rules. Acquisition belongs to ingest. S0 owns the count codec,
rights algebra and back-solve proof. The caller owns durable storage and the decision to retain a view.

### Public Types and Formats with Versions and Determinism Class

`DemandArchive`, `NativeWonderArchive` and `NativeStatCanArchive` replay the aggregate and native
`FMT-VINTAGE-1` profiles described above. `CountReleasePlan` fixes the selected support and mask.
`CountReleaseHistory::preview` takes a `ReleaseBatch` and returns a `CheckedCountRelease` or
`ReleaseError`. The proof digest is Exact. Its v1 framing binds the ordered keys, vintages,
canonical `FMT-SUPP-CELL-1` v1 bytes and margin memberships and totals. The S0 reader also accepts
v0. Neither the input order of an equivalent batch nor the host clock selects a new mask.

### Invariants and Guards

Under `INV-SUP-2`, a raw suppressed WONDER count always retains the full interval `[0, 9]`.
The publisher's stated `[1, 9]` belongs only in separate support metadata. General aggregates
may span wider intervals. Source zero, suppression and shutdown remain distinct internally.
Preview checks the entire declared universe and retained history. If any count fails canonical
encoding, preview returns no digest or view and leaves history unchanged. Only `retain` appends
a checked view bound to the same plan and previous history.

### Refusals with Exit and Fix

- For `FDCARE-REF-255` (exit 7), emit `Suppressed { lo: 0, hi: 9 }` for a suppressed WONDER cell.
  If the proposed mask permits reconstruction, revise the mask and prove it against the full history.
- For `FDCARE-REF-271` (exit 3), read the cell under its vintage's edition.
- For `FDCARE-REF-248` (exit 3), check the plan and vintage identity and recompute a stale preview
  against current history. Never append a vintage twice.

### No-Claims

A checked view grants no publication or distribution authority. A fitted baseline establishes
neither forecast skill nor national coverage. A retained capture alone supplies no independent witness.

### Stack Rows and Lifts

The main build uses `FD-RUST-00`. Proof identity uses `fdcare_core::ids::Digest32` and the S0
canonical encoder. This boundary adds no independent hash implementation, runtime or external lift.

### Verbs and Gates

The CLI exposes admitted reads through `demand lanes`, `demand vintage list`, `demand show` and
`demand revisions`. No library call activates import. The count and release tests exercise
the suppression and reliability rules of `GATE-DEMAND-00` and `GATE-DATA-02`. The module remains
subject to `GATE-LAYER-01` and `GATE-CONTRACT-01`.

### Split or Retirement Condition

The allowlist schedules `fdcare-demand` for M2. The module stays in `fdcare-world` until the
owner admits the split within the crate ceiling. Preserve the public types, proof bytes, refusals
and dependency direction across that move.
