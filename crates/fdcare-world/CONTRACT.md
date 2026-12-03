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
    vintage, measurand and exact source rights before any mutation. Public core data
    excludes ODbL, tenant and restricted claims. Known factual observations require
    measured/derived evidence; assumed values cannot be relabelled as observations.
  - Vintages append and remain readable; repeating identical bytes is idempotent and
    replacing a vintage refuses 701. Separate ODbL artifacts bind a core digest and
    join by opaque site IDs; their geometry retains its ODbL lane.
  - Rendering exposes known scalars or estimated intervals, and otherwise state-only
    views. Expired claims become stale at the explicit query time. Numeric requests
    without a known scalar refuse 700; all consumer-facing renders refuse 469.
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
    `ContractEvent`, `ContractStatusTag`, `TrustEvent`, `TrustKindTag`.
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
- `FDCARE-REF-124` (`DispositionPreconditionIndeterminate`, exit 3): stage-2 identity or precondition missing; fix:
  `fdcare act status <case>`.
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
- `FDCARE-REF-142` (`PrincipalSourceNotPermitted`, exit 3): trust withdrawal or perpetual-care draw invades
  principal; fix: `fdcare trust draw plan`.
- `FDCARE-REF-152` (`CapabilityMismatch`, exit 3): retort/equipment capability mismatch (e.g., bariatric case with
  no bariatric-capable retort); fix: `fdcare ops capacity show --class C`.
- `FDCARE-REF-153` (`InfeasibleItinerary`, exit 3): demand exceeds available internal + trade capacity; returns
  `InfeasibilityWitness` naming demand, capacity, deficit, and affected cases; fix:
  `fdcare ops card <cand> --witness`.
- `FDCARE-REF-175` (`CohortKeyPiiField`, exit 7): direct identifier inside contract `CohortKey`; fix:
  age band + sex only.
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
- `FDCARE-REF-752` (`UnauthorizedCommingling`, exit 3): cross-decedent unit merge refused; fix:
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
