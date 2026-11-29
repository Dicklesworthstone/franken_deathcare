## 21. Assets, equipment and fleet

### 21.1 What it owns and decisions served

**DESIGN.** The site/resource register owns asset identity, installation and work history, observed duty,
availability and retirement evidence. It serves preventive maintenance, spares, rebuild versus replace,
buy versus lease, and owned versus trade capacity. Capacity and reservations are projections consumed by §16.
The accounting compiler consumes dated acquisition, lease, work and retirement events (§25). A budget scenario
in §23 references the same asset versions and inherited service commitments.

**FACT.** Equipment and vendor sources describe distinct retort hearth, reline and replacement interventions
and materially different duty for hearses and removal vans (E280–E289). SCI describes a fleet-size review (E226).
Permit records can sometimes locate equipment, with uneven coverage (E359). Vendor ranges and permits leave
the condition, uptime and usable capacity of individual units unresolved.

**HYPOTHESIS.** The P01 insourcing screen depends on private outsourced share, actual spare capacity and
credible staffing. Its unit-cost result is conditional on throughput and capital cost (C048, PARTIAL).
An equipment card earns adoption by changing the availability, scheduling or replacement decision under
plausible use, including the disruption caused by servicing a shared unit (IW-15).

| Asset and unit of observation | Exposure kept with source and observation cut | Decision consumed by |
|---|---|---|
| Retort per unit | Cases, starts by thermal state, run/service hours | Batch, trade, rebuild |
| Cooler per compartment | Compressor hours, door cycles, slots, downtime | Capacity and maintenance |
| Vehicle per duty class | Distance, duty, starts, maintenance, driver cover | Route cover, spare fleet, buy/lease |
| Handling equipment per unit | Cycles, inspection, outage and compatibility | Crew and equipment bundle |
| Facility dependency | Power, provider, backup and recovery | Common outage, continuity, capex |

### 21.2 Verdicts on method

| Candidate | Verdict | Role and anchor |
|---|---|---|
| Vendor intervals, observed usage and work orders | SURVIVE | Maintenance baseline with censoring (B4 §6.4, IW-15) |
| Weibull, Cox, recurrent events | Challenger | Validate repeated-event fit by fleet and time (R8 §12) |
| Fixed-charge and marginal cost in A′ | SURVIVE | Cost checked capacity with shared dependencies (X3, ADJ §2/X3) |
| Integrated optimizer with coupled capital envelopes | DOWNGRADE | Challenger subject to G03 and G06 (§23, X3) |
| Retort preheat study | SURVIVE amended | Reduced preheat/hot-loading surface (H-B1-F, X2, ADJ-11) |
| No-code cooler system scene | KILL | Downstream model, pinned inputs and reduced envelope (X2, ADJ-11) |
| Native whole-plant physics | Graduation only | Pinned scenes, data and reduced cards first (§31, ADJ-11) |

### 21.3 Decisions

**ADR-ASSET-01 (DESIGN).** Record usage by physical clock and component. A reline can reset its component age
while preserving chassis age, installation and prior intervals. Counter resets append successor evidence.
Monotone exposure within an epoch is checked with units and rollover semantics. A missing meter interval
is bounded when evidence supports a bound, otherwise unknown. Append inspection and work records with actual
return-to-service evidence. A planned finish is a forecast.

**ADR-ASSET-02 (DESIGN).** Plan with compatible slot-hours, staff, position, power and acknowledged trade
cover. Maintenance removes capacity on the same resource calendar used for service. A heat-up or refrigeration
surface contributes a bounded input. `fdcare-world::ops` owns the reducer and calendar projection.
`fdcare-world::cards` owns cards through M1, with the `fdcare-cards` split at the M2 unlock under §30 and §31.
Read matdb cards through `fdcare-world::cards` at FD-FSIM-DATA (FMT-CARDPIN-1). Worker scenes and binary runs go
through `fdcare-bridge::frankensim` (M2) and reach the world only as FMT-SURF-1 surfaces, so no world module
depends on the bridge (§31).

**ADR-ASSET-03 (DESIGN).** Compare strategies on identical eligible workload and correlated outage paths.
Separate maintenance cash, cycle wear, lease, residual value, standby and fuel from emergency trade and lost
service. Reconcile depreciation through §25 as a presentation measure. Report redundancy by common power,
qualified operator, vendor and depot. The capital decision is a proposal under §23.

### 21.4 Types and interfaces

```rust
// DESIGN. Persist AssetEvent. EquipmentCard, FleetView and CapacityEnvelope are projections.
struct AssetEvent {
    asset: AssetId,
    at: ObservedAndRecordedTime,
    prior: EventDigest,
    fact: AssetFact,
    source: EvidenceRef,
}
enum AssetFact {
    Installed { class: AssetClass, site: SiteId, component: ComponentId },
    Exposure { component: ComponentId, epoch: MeterEpoch, delta: UsageQty },
    Reset { component: ComponentId, old: MeterEpoch, new: MeterEpoch },
    Work { component: ComponentId, stage: WorkStage, order: OpaqueWorkOrder },
    Unavailable { dependency: DependencyId, interval: Interval<DcInstant> },
    Returned { evidence: EvidenceRef },
    Retired { evidence: EvidenceRef },
}
struct EquipmentCard {          // decision projection over §31.8's CardClaims and FMT-SURF-1 surfaces
    cards: CardPin,             // FMT-CARDPIN-1 at FD-FSIM-DATA
    surfaces: Vec<Digest32>,    // SurfaceArtifact digests
    asset_class: AssetClass,
    generation: CardGeneration,
    validity: ValidityBox,      // intersection of the inputs' boxes; G-CARD-BOX checks it first
    response: QuantityBounds,
    uncertainty: UncertaintyState,
    decision: DecisionUse,
    oracle_receipts: Vec<ReceiptId>,
}
```

**DESIGN.** Each work-order transition has an immutable occurrence identity. Counter inputs carry observed
and received times. Available, reserved, in service, degraded and out-of-service intervals keep the component,
dependency, evidence and local time basis. Slot savings have a service scope and comparison date.

`CapacityEnvelope` carries compatibility class, expected and acknowledged intervals, version, dependency keys,
latest evidence cut and support gaps. §16 consumes it through the reservation checker. `MaintenanceOption`
specifies trigger clock, allowed window, quote/digest, earliest return, cash legs and qualified coverage.
`WearProjection` carries cost and denominator by work type.

| Card candidate | Decision | Support restriction |
|---|---|---|
| Cooler load and body cooling | Holding and contingencies | Validated duty, chamber and temperature support |
| Retort shell and preheat | Compatible schedules and reheats | Declared envelope and pinned scene |
| Vault buoyancy and drainage | Engineering evidence | Geometry, water state and material basis (§18) |
| Fleet duty and charging | Route cover, lease, renewal | Payload, ambient range, charging and outage support |
| Generic material card | Supply a parameter | Weakest input governs claim, redistribution under §31 |

**DESIGN.** Replacement comparisons start with interval maintenance and run-until-failure comparators, with
censoring visible. Admit a reliability fit after held-out calibration on event counts and downtime intervals.
Repeated jobs on one asset share effects. A hierarchical fit can borrow strength on overlapping duty support.
Print dependence and transfer limits under a site or equipment-model shift (R8 §12).

Fleet alternatives preserve appearance and duty class, payload and cleaning windows. Report idle and travel
distance separately, labor counted once, charger downtime and a cold-range case for EV proposals. Use AFLEET
as a comparison oracle with matched vehicle and duty inputs and vPIC or registry classes as partial evidence
(E287–E288). Check coverage after travel to the backup base.

### 21.5 Invariants and guards

- **INV-ASSET-1.** A component keeps its epochs and retired history. A reset preserves past exposure and
  completed service. Replay of the same event changes the usage clock once.
- **INV-ASSET-2.** An asset counted in an outage or maintenance interval supplies no compatible capacity there.
  Acknowledged trade and local slots are distinct reservations. Shared failures consume all affected envelopes.
- **INV-ASSET-3.** A card can tighten a bound within support. Permit terms come from §24 and release
  predicates from §15 and §27. A card contributes no HumanAct.
- **G-ASSET-READY.** Recheck availability, operating evidence, role, clock, dependency and reservation versions
  before accepting a bundle in §16. Send an advisory at the earlier clock in §27 if an alternative is unresolved.
- **G-ASSET-DOMAIN.** Require the CardPin, units, asset context, uncertainty and redistribution status, and
  delegate the validity-box check to §31's G-CARD-BOX (533). Missing uncertainty weakens the claim.
  Out-of-domain estimates are unavailable to dispatch.
- **INV-ASSET-4.** Repricing a maintenance option preserves usage and prior cash. Unavailable coverage
  remains visible in the purchase proposal and current schedule.

### 21.6 Refusals

| Code | Name | Exit | Fix and safe next action |
|---|---|---|---|
| FDCARE-REF-180 | AssetEvidenceStale | 6 | Refresh work order and meter cut, then run `asset show` |
| FDCARE-REF-182 | AssetAvailabilityUnknown | 4 | Reconcile return evidence and list compatible slots |
| FDCARE-REF-183 | AssetServiceConflict | 6 | Reload affected calendar versions and recheck the bundle |
| FDCARE-REF-184 | UsageClockConflict | 6 | Reconcile epoch, meter and source observation |

Sub-families (family rule per §11.4): asset availability unknown (182) → exit 4; asset evidence, calendar and
clock conflicts (180, 183–184) → exit 6. An off-box card or surface query refuses with §31's 533
OutsideValidityBox (exit 3); §21 defines no card refusal of its own.

Refusals include the constraint, evidence digest, asset class, affected interval and exact safe `next_actions`.
A conflict updates the affected schedule only after a checked successor is available.

### 21.7 Verbs

| Proposed verb | Milestone | Agent-visible envelope and authority |
|---|---|---|
| `fdcare asset show --asset ID --as-of TIME` | M2 | Redacted asset, units, open work, evidence cut and status |
| `fdcare asset compare --asset ID --horizon WINDOW --snapshot HASH` | M2 | Cost, downtime, witnessed capacity |
| `fdcare asset card --asset ID --as-of TIME` | M2 | EquipmentCard: pins, surfaces, box, decision use, oracles |
| `fdcare asset forecast --site ID --window WINDOW` | M2 | Envelopes, acknowledged slots and dependencies |

`asset card` lists which cards and surfaces apply to the asset. Values come from §31's `surface query` or
`card show`, which refuse 533 off the box.

**DESIGN.** These are read-only proposals for the milestone-locked registry. M1 consumes projections through
the §16 planner. A Sim agent can evaluate and reserve an eligible resource through that planner. Maintenance
completion, permit records and operating attestations enter as scoped evidence. Proposals to change lifecycle,
paid staffing or committed funds enter §23 and §27.

### 21.8 Gates, decide records and kills

**GATE-ASSET-01 (M2, TARGET).** Check wear arithmetic, update/replay, domain and decision-use before selection.
In the synthetic amortization fixture, USD 25,000 per hearth / 1,750 cases = USD 14.285714… per case and
USD 65,000 per reline / 3,000 cases = USD 21.666667… per case. These are ASSUMED fixture inputs for the IW-15
unit-cost targets, within the broad planning basis (E284). Allocate in minor units so the full cycle sums
to original cost. Preserve the allocated residual on the final case.

| Mechanism | TARGET receipt |
|---|---|
| Usage ledger | Replay, partial work, reset and replacement yield exact predecessor balances and counts |
| Card support | Each admitted card has an in-domain oracle and an out-of-domain refusal (533) under E153 |
| Thermal behavior | Fuel per case is non-increasing on the declared consecutive-use preheat table |
| Outage and maintenance | Each planted unavailable interval removes the same resource from §16 |
| Decision use | A planted within-support change moves a named decision or binds a named constraint |

**DECIDE-ASSET-01 (M2).** Report paired changes to feasible schedules, service exposure, cash and ranking.
Compare to approved conservative envelopes on identical paths. For the synthetic FS-1 wedge, §31 physics
graduation requires affected cost of at least 2% of annual FS-1 cost on matched support, or a binding safety
constraint in a planted case (ADJ-11, DECIDE-FSIM-02). Show affected and reference cost separately.

**KILL-ASSET-1.** A failed oracle, domain or decision-use test removes the card from the selectable planner.
Fallback is pinned evidence and approved conservative interval capacity. The same declared envelope covers a
cooler trajectory past the `valid_until` where §31.7 truncates it at an input card's box edge, never an
extrapolation. If economics fails graduation, retain reduced cards and scenes. An unsupported safety boundary
remains unavailable pending evidence.

### 21.9 OPEN

| ID | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-ASSET-1 | Which histories support wear and reliability? | Asset lead | M2 | Interval baseline, unknown tails |
| OPEN-ASSET-2 | Which oracle supports the cooler card? | Physics lead | M2 | Conservative slot bounds |
| OPEN-ASSET-3 | What cover survives joint outages? | Ops lead | M1 | Matched acknowledged cover only |
| OPEN-ASSET-4 | Which duty and charging data transfer? | Fleet lead | M2 | Range and residuals are scenarios |

### 21.10 What it does not claim

**DESIGN.** Asset and card outputs are estimates and readiness evidence within scope. They confer zero legal
or operating authority. Safety observations, case release and exposure attestations remain scoped human acts
where reserved. The §11 and §S12 flags stay false. Energy and wear deltas retain fixture and decision support.

## 22. Workforce, licensing and labour models

### 22.1 What it owns and decisions served

**DESIGN.** Workforce owns qualified availability at time of performance, shift and on-call coverage, labor
cost, training lead time and the evidence used to assign work. It consumes the case stage and service window
from §15–§16, current role eligibility from §24 and §27, and equipment compatibility from §21. Staffing
decisions include pooled dispatch, on-call relief, workload allocation, cross-site coverage and retention of
capability after an acquisition.

**FACT.** QCEW, OEWS and Canadian aggregate sources provide distinct occupation, establishment or geographic
supports (E228, E230, E336–E337). Ontario's licence registry includes transfer-service classes and the
evidence identifies a preneed sales-representative class (E350, C109 VERIFIED). US removal scope and the
legal authority conferred by several documented licence classes remain unresolved (C124 VERIFIED,
C127 VERIFIED, C128 PARTIAL). Misclassification and wage exposure enter as reference classes (E318).

**FACT about the model.** P01's central ASSUMED labor and capacity levers total USD 54.0 million per year,
49% of the model's additive SCI-scale opportunity, including actions that require changes to paid hours,
disposition of fleet or approved capex (C045 VERIFIED, C057 PARTIAL). Separate minutes released by a revised
roster, hours actually worked, and cash saved by a signed payroll or contractor change. Include training and
apprenticeship as a lead time to eligible capacity where supported, with SCI's disclosed program an example
(R7 §1.7). Treat availability during training and conversion to a licensed role as separate observations.

| Labor pool | Required scope | Decision endpoint |
|---|---|---|
| Intake and on-call | Territory, channel, call and callback cover | Tail delay, abandonment, gaps |
| Removal/transport crew | Journey, credential at service, crew size where verified | Bundle and window risk |
| Licensed director or arranger | Act-specific role, site and duty interval | Packet review and arrangement cover |
| Prep and crematory staff | Facility, permit, training and compatibility | Eligible capacity and blocked tasks |
| Cemetery crew | Physical work class, equipment, qualified backup | Phase coverage, interment windows and reserve |
| Trade or contractor | Accepted terms, scope, hours and receiving site | Fulfillment and marginal cost |
| Trustee, family, regulator | Holder, external latency and availability | Feasibility and delay |

### 22.2 Verdicts on method

| Candidate | Verdict | Role and anchor |
|---|---|---|
| Scoped roster and deadline dispatch | SURVIVE | A′ baseline with shared reservations (B4 §6.3, X3) |
| Erlang-A and deterministic staffing | DOWNGRADE | Queue comparator (B4 §6.3, R8 §5) |
| Time-varying DES with gate queue | SURVIVE amended | Retries, bursts, relief and joint failure (ADJ-2, ADJ-3, X3) |
| Joint rostering with external solver | DOWNGRADE | Bounded oracle and challenger (H-B4-B/C, X3) |
| Public headcounts as live staffing or scope | KILL | Context only (C117 VERIFIED, C128 PARTIAL) |

### 22.3 Decisions

**ADR-WORK-01 (DESIGN).** Model qualified staff as time-bounded resources in `fdcare-world::ops`. Use the common
reservation register and A′ checker. A credential combines occupation, issuer, jurisdiction, facility or
organization scope, allowed role, effective interval and evidence. The presence of a licence class is distinct
from evidence that a particular holder can perform a particular act.

**ADR-WORK-02 (DESIGN).** Model full-time, on-call, contractor and overnight trade as separate calendars.
Vary callbacks, unavailability, service duration, travel and backup dependence in FS-1. Treat labor limits,
licensed coverage and published break/rest constraints as feasibility predicates. Within that set compare
loaded cost, overtime, travel, response tail and reliable coverage. Worker availability and payroll evidence
have separate owners and clocks.

**ADR-WORK-03 (DESIGN).** Keep capacity to prepare a file, the holder's authority to authorize, and actual
performance separate. A Sim licensed role consumes simulated qualified capacity. The sealed HumanActModel
supplies authorization, errors, refusals and timing under §26–§27. External family and regulator waits consume
case capacity and never manufacture staff availability. Shadow views can show who needs to act next.

### 22.4 Types and interfaces

```rust
// DESIGN. Persist CredentialEvidence and WorkforceEvent in the resource register.
struct CredentialEvidence {
    worker: TenantWorkerKey,
    issuer: IssuerKey,
    class: CredentialClass,
    jurisdiction: Jurisdiction,
    role_scope: RoleScope,
    validity: CivilInterval,
    observed: ObservedAndRecordedTime,
    source: EvidenceRef,
}
enum WorkforceEvent {
    ShiftOffered { worker: TenantWorkerKey, interval: WorkInterval },
    CoverageAcknowledged { request: OccurrenceId, evidence: EvidenceRef },
    DutyBooked { reservation: ReservationId },
    ActualDuty { reservation: ReservationId, evidence: EvidenceRef },
    CredentialChanged { evidence: EvidenceRef },
    Unavailable { worker: TenantWorkerKey, interval: WorkInterval },
}
struct CrewRequirement {
    case: OpaqueCaseId,
    task: WorkClass,
    site: SiteId,
    window: WorkInterval,
    roles: Vec<RoleRequirement>,
    edition: EditionRef,
}
```

**DESIGN.** `RosterView` projects eligible shifts, travel buffers, shared dependencies, coverage gaps and
effectiveness of evidence at action time. Past conditions are replayed from the recorded interval, issuer
update and observation cut. Expiry during a promised service interval forces a fresh assignment or evidence.
License classes, scope and availability remain separate fields. Display pay basis and wage denominators at
the authorized aggregation level.

| Projection | Fields that matter at reassignment |
|---|---|
| Coverage window | Elapsed interval and local civil label, role, compatible crew, work class and scope |
| Absence | Evidence and timing, known or unresolved availability, fallback relief, downstream commitments |
| Travel | Origin/destination support, earliest and latest travel, linked predecessor and cancellation |
| Cost | Currency, payroll basis, paid/unpaid break treatment, overtime, premiums and contractor spend |
| Human-queue stage | Role and acknowledged packet, deadline, retry/refusal and latency evidence |
| Reservation | Version, effective interval, reserved worker or pool, quantity and consumed occurrence |

**DESIGN.** Use elapsed time for capacity and zone-tagged civil time for shifts, wages and rule applicability.
Test spring gaps and repeated fall hours with explicit offset, overnight crew, jurisdiction crossing, and
mixed on-call/actual duty. Count each interval once for staffing and each actual payroll leg once for cost.
A repeat request for the same duty links to the original occurrence. A trade slot remains pending until acked.

For intake, distinguish qualified removal requests, price questions, retries and follow-ups. Treat unresolved
calls as censoring and count eligible demand before evaluating delay or abandonment. For bidirectional
transfer or a chapel handoff, reserve downstream time before committing a route. Match the baseline on
eligible demand, labor hours and daypart support. Release a workload claim at the observed support.

### 22.5 Invariants and guards

- **INV-WORK-1.** Role and evidence must cover the full required interval and scope at action time. A generic
  title, public staff count, candidate roster or stale credential conveys no authority.
- **INV-WORK-2.** Concurrent duties, travel and required rest share one versioned labor calendar. A single
  person's overlapping schedules consume one resource, across locations and subsidiaries.
- **INV-WORK-3.** Labor cash, actual duty, paid coverage and external holder latency are distinct measurements.
  Training or backup capacity cannot be booked before acknowledged availability.
- **G-WORK-COVERAGE.** Check every linked role, clock, jurisdiction, labor boundary, vehicle compatibility and
  contingency against the current reservation snapshot before commitment.
- **G-WORK-ROLE.** For a reserved act, link the role and request to §27. The claimant, approver and performed
  occurrence remain distinct. Missing scope is treated as Indeterminate and reserved (ADJ-2).
- **INV-WORK-4.** Roster and staff evidence remain tenant-scoped. Gym, public artifacts, FA and logs use
  approved opaque handles or aggregate fields and synthetic persons. A public licensee row whose holder is a
  natural person is read only in the internal lane for credential spot checks, never in a fixture or release
  (§32's INV-DATA-7).

### 22.6 Refusals

| Code | Name | Exit | Fix and safe next action |
|---|---|---|---|
| FDCARE-REF-185 | WorkforceCoverageInfeasible | 3 | Inspect gaps, propose qualified relief or escalate |
| FDCARE-REF-186 | CredentialEvidenceStale | 6 | Refresh issuer and scope evidence and rerun coverage |
| FDCARE-REF-187 | WorkforceVersionConflict | 6 | Reload the calendar and recompute the whole assignment |
| FDCARE-REF-188 | WorkforceRuleIndeterminate | 4 | Return incomplete coverage and inspect §24 topic detail |
| FDCARE-REF-189 | ShiftBoundaryViolation | 3 | Move or reassign the linked duties within current rules |

Sub-families (family rule per §11.4): workforce infeasible (185, 189) → exit 3; workforce rule indeterminate
(188) → exit 4; credential and calendar conflicts (186–187) → exit 6.

An act requiring a HumanAct uses §27's authority refusal and review route. Include credential class and
failed scope, time window, basis kind and privacy-safe `next_actions`. A blank license or permission cell is
never rendered as an interchangeable worker.

### 22.7 Verbs

| Proposed verb | Milestone | Agent-visible envelope and authority |
|---|---|---|
| `fdcare workforce coverage --site ID --window WINDOW` | M1 | Qualified cover by class, time and gap reason |
| `fdcare workforce credential --worker REF --role ROLE --at TIME` | M1 | Scoped evidence and freshness |
| `fdcare workforce roster --snapshot HASH --window WINDOW` | M1 | Candidate intervals, binders, cost and check |
| `fdcare workforce compare --base REF --alternative REF` | M1 | Work, cash, travel, wait tails and comparator |

**DESIGN.** Coverage and roster views are read-only. An agent may reserve eligible staffing in Sim through §16
and prepare credential evidence packets. Changes to employment terms or acts in the reserved registry follow
the applicable mandate and §27. CLI output carries observation cut, effective zone, binding leave or rest where
visible, coverage denominator, evidence class, redaction and a concrete next safe lookup or escalation.

### 22.8 Gates, decide records and kills

**GATE-WORK-01 (M1, TARGET).** Plant late expiry, cross-jurisdiction role mismatch, double assignment, linked
travel infeasibility, missed rest, ambiguous local time, unavailable relief and a delayed contractor ack.
Run an invalid and valid control for each mechanism (8 × 2 = 16 synthetic cases). Expect all 8 invalid effects
blocked and all 8 valid controls admitted, with the correct reason and no extra live coverage allocation.
Bind each result to issued and effective timestamps and the policy pin.

**GATE-WORK-02 (M1, TARGET).** In a synthetic case trace, the union of staffed and uncovered intervals measures
the whole required window. The intersections of live exclusive duties for each person have zero duration.
Actual minutes reconcile to regular, overtime and separately coded paid coverage on the employer's documented
basis. Print exposure to uncovered work by class and gate occupancy. Replay reproduces the roster and cash cut.

**DECIDE-WORK-01 (M2).** Compare A′ relief and qualified pooling against conventional roster and trade under
matched demand and human personas. Report authority-minutes per case, wait quantiles, uncovered role-minutes,
late or abandoned work, external cash and paid-hours changes. Cohort and site support accompany every rate.
Freeze classes and thresholds before comparison. Record suitability by family and retain simple roster relief
when the alternative shifts cost to uncovered service or the lower bound fails the agreed value floor.

**KILL-WORK-1.** One confirmed invalid role or double-booked commitment disables automated scheduling for the
affected class. Fallback is checked read-only planning and qualified manual dispatch. Preserve existing
commitments on valid scopes and page the role responsible for the blocked duty.

### 22.9 OPEN

| ID | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-WORK-1 | US removal, transfer and prep licence scope by state (C124)? | Law curator | M1 | Indeterminate |
| OPEN-WORK-2 | Local pay, contract, rest and relief terms? | Workforce lead | M1 | Synthetic ranges only |
| OPEN-WORK-3 | Which logs reconcile actual labor? | Workforce lead | M2 | Modeled hours only |
| OPEN-WORK-4 | Which personnel can work across sites or borders? | Ops lead | M2 | No unverified sharing |

OPEN-WORK-1 also carries §15's removal and transfer licensing question. Until it closes, the affected roles are
Indeterminate (reserved, ADJ-2) and removal and transfer are staffed by a licensed funeral director only.

### 22.10 What it does not claim

**DESIGN.** Role and coverage output is evidence scoped to the queried interval. Professional licensure and labor
determinations come from their issuers or accountable humans. Aggregate pay and headcount support scenarios.
Workload estimates never establish the cost saved, permission to practice or a release under §27.

## 23. Capital and the company tier

### 23.1 What it owns and decisions served

**DESIGN.** The company tier proposes staged development, capacity investments, acquisitions, exits and
allocation of scarce capital. It turns a dated observation into a `DecisionCard` with admissible alternatives,
incremental cash, inherited obligations, service floors, support and a reversible next step. A company contains
operating entities, holds instruments by legal form, and consumes capacity from §16, §21 and §22. §19–§20 own
the underlying contract and care states. An approved company action arrives through §27.

**FACT.** SCI's public operating cadence includes acquisition, cemetery development, capital spending and
branch integration. E223–E225 preserve periods and management basis. The E384 prior-approval reference
class supports testing an order-specific constraint. A filing or a sector share exposes neither site synergies
nor the seller's ability to transfer individual obligations. Keep parent, entity, site, origin support and
counterparty distinct. For scale calibration, SCI management's Q3 FY2026 materials frame annual acquisitions
at USD 75–125 million and annual growth capex at USD 70–80 million, both management targets (E225, R7 §1.8).
Use these as reference-class budget comparisons with actual spending and public definitions shown separately.

**HYPOTHESIS.** The P01 central SCI-scale opportunity is about 8% of credit-agreement EBITDA, with a modeled
range of about 1.6–24% on its additive corners (ASSUMED inputs and overlap; C043 and C044 HYPOTHESIS; ADJ-1). The
funding vehicle screen flips from −USD 0.18 to +USD 0.25 per USD 1 of contract across the specified grid
(C050 PARTIAL). Rank care, contracts, pricing and assets on full economic cash/obligation trajectories with
lawful alternatives. Present capital upside as support-conditional.

### 23.2 Verdicts on method

| Candidate | Verdict | Role and anchor |
|---|---|---|
| Independent plans on fixed transfer prices | KILL | Double-booking and wrong marginal cash; retain A′ (H-B4-A, X3) |
| A′ reservations and consolidated cost | SURVIVE | M1 baseline and checked fallback (ADJ §2/X3) |
| Exact optimization | DOWNGRADE | Bounded oracle and stress tool (H-B4-B, X3) |
| Cross-tier coupled optimization | DOWNGRADE | Challenger if G03 and G06 are satisfied (H-B4-C, X3) |
| Evidence purchase and reversible options | SURVIVE amended | Trade reason audit and outage tails (H-B4-D, X3) |
| Sealed seller diligence | DESIGN | Compare evidence policies against fixed-multiple, full-review and hold (IW-12) |
| Issuer reproduction as evaluation | DOWNGRADE | KAT mirror and admission evidence (H-B5-A, IW-09) |

### 23.3 Decisions

**ADR-CAP-01 (DESIGN).** One typed card and independent checker span site and portfolio. Keep planners in
`fdcare-world::decide` and decision-card support in `fdcare-world::cards` through M1. Unlock `fdcare-decide`
and `fdcare-cards` in M2 under §30. The snapshot binds land/right, contract, policy, license, roster, asset,
rate and cash versions, plus admissible legal/persona scope. Recheck effective-time facts and versions at the
commit boundary. A failed assumption yields a successor card, with the prior card retained.

**ADR-CAP-02 (DESIGN).** Use consolidated incremental cash at matched service support. Internal fees cancel
at consolidation. Transport, labor, standby, integration, remedy and consumed capacity stay in the model.
Track each entity's restricted positions, payment dates and currently distributable amounts. Model enforceable
covenants at their fixed economic definition, preserving liquidity and floor terms through any statement basis
change (C077 PARTIAL, ADJ-5). Decline unaffordable proposals with the violated cash bucket visible.

**ADR-CAP-03 (DESIGN).** Register a no-change alternative and a staged or reversible alternative where
feasible. Compare committed build, extension of existing service, trade cover and deferral for matched demand
and outage tails. For cemetery development carry finite durable rights, physical readiness, approvals, phase
precedence, reserved sales and post-sell-out duties. The incremental decision compares dated spend, delay,
construction risk, sell-through and fixed service floors, with §26 owning the continuation mark.

**ADR-CAP-04 (DESIGN).** The seller presents an observable book and the sealer holds defect truth. Diligence
is a paid action on a specified evidence channel, with predeclared cost, lead time and error model. A potential
close carries open contracts, care, space rights, employee/credential coverage, custody issues and equipment
state by immutable IDs. Model defect discovery, carry or remedy exactly once. Shadow evaluation prepares
requests and contingent proposals without changing ownership or accepting a deal.

### 23.4 Types and interfaces

```rust
// DESIGN — fdcare-world::cards (→ fdcare-cards, M2). The one DecisionCard (ADR-CAP-01): §16.4's ops cards, §17's
// price proposals, §19's funding comparisons, §20's trust-policy proposals and this section's capital cards are
// all this type, each adding only an `AlternativeBody` variant. Persist DecisionCard, DecisionReceipt and
// DiligenceResult.
pub struct DecisionCard {
    id: DecisionCardId,
    snapshot: Digest32,                  // §16.4 PlanningSnapshot or a portfolio snapshot (ADR-CAP-01's versions)
    scope: PortfolioScope,
    at: DcInstant,
    horizon: Interval<DcInstant>,
    alternatives: Vec<Alternative>,      // the baseline is one of them
    baseline: AlternativeId,
    binding_constraints: Vec<ConstraintRef>,
    deltas: Vec<CashAndObligationDelta>,
    flip_margins: Vec<FlipMargin>,
    authority: Vec<ActId>,               // reserved-act rows the alternatives touch (§27.7)
    receipts: Vec<ReceiptRef>,
    request: Option<PreparedEffectRef>,
}
pub struct Alternative { id: AlternativeId, body: AlternativeBody }
pub enum AlternativeBody {
    Ops(CandidateId),                    // §16.4: a reservation-bundle candidate
    Capital(CapitalAlternative),         // this section
    Proposal(Digest32),                  // §17 PriceProposal, §19 funding comparison, §20 TrustPolicyProposal
}
struct CapitalAlternative {
    phases: Vec<PhaseRef>,
    status: Feasibility,
    service_floor: ServiceFloorRef,
    obligations: Vec<ObligationRef>,
    spend: Vec<ScopedCashFlow>,
    support: ScenarioFamilyRef,
    fallback: FallbackRef,
}
struct DiligenceResult {
    target: OpaqueTargetId,
    channel: EvidenceChannel,
    cost: ScopedCashFlow,
    observed_at: ObservedAndRecordedTime,
    claim: ClaimRef,
}
```

`DecisionReceipt` binds the checker build, as-of support, resource versions, baseline, alternative set,
admissibility, solver status and bound type, fixed family, evidence requests, human approver role and latest
safe action. Component deltas reconcile back to event identities. A projection can carry tax scenarios to a
card using §25. The binding gym score uses pre-tax cash and a harness mark (ADJ-5). Show an after-tax
projection separately only with a documented tax basis and explicit Indeterminate cells.

| Decision | Alternatives and supports | Order of decisions |
|---|---|---|
| Build or contract | A′, trade reserve, phased build, reliability | Audit trade, compare tail service and cash |
| Cemetery phase | Defer, phase, full build, alternate site/type | Check prerequisites, finance and sell-out |
| Fleet renewal | Retain, buy, lease, share, retire | Verify cover, compare lifecycle and service |
| Company or site | Hold, diligence, contingent proposal, reject | Screen authority, review defects, ratify |
| Allocate capital | Scoped budget, contingent phases, liquidity reserve | Reserve duties and service, then rank |

**DESIGN.** The first trade evidence purchase classifies each observed or labelled synthetic use by capacity,
region, license, disruption, service preference or unknown. Record the matched trade charge and separately
evidenced transport and standby. ADJ P8's base fixture fee is USD 350 per case (E281, E283, single 2021
management source as reported). Treat it as an anchor, keep independent cost legs explicit and avoid counting
the same internal capacity gain in both labor and trade. Report forced and adaptive pooling side by side (X3).
B4's fixture priced trade at USD 420 (unsourced) against USD 145 internal marginal cost (B4 §3.3). Restated at
USD 350 (D1, DERIVATION): a delta lever scales by (350 − 145)/(420 − 145) = 205/275 ≈ 0.745 and a trade-spend
total by 350/420 ≈ 0.833. A B4 dollar quoted without restatement is labelled "at USD 420 (unsourced)".

Target archetypes span consolidator, independent and distressed estate inputs (R7 §6b, IW-12). Sealed defect
classes include owner-attached calls, tenure under a licence, undocumented preneed, underfunded instruments,
register corruption, deferred maintenance and trade or custody evidence gaps. Use weak or missing frequency
evidence as sensitivity. Search property, trustee, contract, maintenance and independent operator channels
with scope-limited access and cash cost. In Sim, act only within test-world ownership and admissibility.

Competition analysis reports eligible alternatives by product, geographic market definition and participant
support. Annotate existing orders, consent requirements or structural limits under §24. Concentration is a
screen for counsel. Opinions of product substitutability and price sensitivities remain scenarios. Keep bids,
seller materials and individual family information behind §27 access scopes. Consumer prices follow §17.

### 23.5 Invariants and guards

- **INV-CAP-1.** Acquisition, disposal or reorganization changes the obligor only on a supported effective
  event. Carry obligations, asset history, care location and unresolved discrepancies across the change.
- **INV-CAP-2.** Restricted principal, contingent seller proceeds and tentative financing are segregated
  from available operating cash. A consolidated cash delta is traceable to distinct external legs.
- **INV-CAP-3.** Sealed seller evidence can enter the agent view only through a registered observation.
  The harness values undiscovered obligations, and observers carry gaps explicitly.
- **G-CAP-ADMIT.** Check service floors, edition scope, instrument eligibility, authority, capital/role
  availability and versions before a card advances to a prepared effect. Cash prices apply to feasible inputs.
- **G-CAP-RECHECK.** Resolve stale or unknown counterpart effects by occurrence. Use a fresh checker receipt
  for a contingent change. A solver certificate or timeout alone confers no rights to commit.

### 23.6 Refusals

| Code | Name | Exit | Fix and safe next action |
|---|---|---|---|
| FDCARE-REF-190 | CapitalSnapshotStale | 6 | Rebase and rerun the comparison at current versions |
| FDCARE-REF-191 | CapitalFundingScopeMismatch | 3 | Identify unrestricted funds or revise the phase |
| FDCARE-REF-192 | CapitalPrerequisiteUnresolved | 4 | Request missing permit, instrument or seller evidence |
| FDCARE-REF-193 | CapitalPlanInfeasible | 3 | Hold and inspect binding capacity or liquidity |
| FDCARE-REF-194 | DiligenceSupportUnknown | 4 | Run scoped evidence review and preserve defect sensitivity |
| FDCARE-REF-195 | CapitalReconciliationMismatch | 8 | Trace opposing legs and opening/closing obligation IDs |

Sub-families (family rule per §11.4): capital infeasible (191, 193) → exit 3; capital prerequisite or diligence
support unknown (192, 194) → exit 4; capital snapshot stale (190) → exit 6; capital reconciliation (195) → exit 8.

### 23.7 Verbs

| Proposed verb | Milestone | Agent-visible envelope and authority |
|---|---|---|
| `fdcare capital compare --snapshot HASH --alternatives REF` | M1 | Score, scoped liquidity, binders and fallbacks |
| `fdcare capital verify --card HASH --as-of TIME` | M1 | Checker receipt or refusal with changed versions |
| `fdcare diligence inspect --target ID --channel CLASS` | M2 | Scoped evidence, cost, freshness and gaps |
| `fdcare diligence compare --target ID --snapshot HASH` | M2 | Hold and buy scenarios, evidence cost and gaps |

A prepared board (`CapitalApproved`), trustee or licence packet is produced through §27. Comparison verbs return
proposals, status, bounded versioned views and `next_actions` for evidence, review or the baseline. The holder
authorizes ratification, contract execution, transfer and payment when the relevant instruments and safeguards
allow. Real is closed under INV-P3.

### 23.8 Gates, decide records and kills

**GATE-CAP-01 (M1–M2, TARGET, B4-G01/G04).** Independent enumerator and A′ must reproduce the two-candidate
USD 80 optimum and its infeasible one-slot variant on the synthetic B4 capacity fixture (abstract unit prices
USD 25 internal, 55 and 70 trade, independent of the trade-fee anchor; B4 §3.1,
`planning/brenner/deliverables/scripts/b4_fs1_probe.py`, X3). Plant one favorable and one adverse path in
each of tariff, pooling, trade migration, staged development and insurance mix (5 × 2 = 10 synthetic paths).
Trace external cash, eliminated transfers and all acquired or retained obligations. Use TX deposit KAT first
and the FL per-item KAT second (§24, ADJ §2/X3).

**GATE-CAP-02 (M2, TARGET, G06).** The program's one G06 envelope-flip gate; §16.13's GATE-OPS-06 keeps only
its M1 card check (flip margin and both plans reported). On a planted synthetic FS-1 case, vary only the valid
enterprise envelope and independently prove the best admissible cluster action changes. Example fixture design:
the baseline has funding for the faster eligible trade slot, then the updated bucket bars that spend while an
existing covered internal slot stays eligible. Recheck correct action and receipt for both states. Freeze costs,
comparable service constraints and external demand before running the two arms.

**DECIDE-CAP-01 (registered M1, read M2; challenger lane).** B4-G03's value of A′ is DECIDE-OPS-01 (§16.13);
this record is §16's centralized challenger (C) and admits the cross-tier challenger against that strong A′
baseline on paired held-out market × trajectory blocks; its G06 flip is GATE-CAP-02. Define net annual lift as
paired ΔS, after compute, oversight, reserve and replanning costs counted once, divided by the matched discount
annuity `Σ d(t)` over annual-equivalent periods. Challenger admission needs lawful service and a lower confidence
bound above DECIDE-OPS-01's floor, max(USD 25,000 per cluster-year, 0.5% of reference annual operating
contribution), a TARGET from B4 §6.10 and X3. Test sparse, seasonal, gate-latency and joint outage families.
Publish per-family lower bounds, uncertainty, floors and common-random-number design.

**GATE-DIL-01 (M2, TARGET, IW-12).** Exercise sealed disclosure, cost and delay, closing and obligation
conservation on planted lemon and sound targets. All emitted confirmation receipts include N-POS. Verify
the adverse known-answer case where a best admissible audited alternative beats a no-diligence close by
truth economics after evidence cost. Held-out performance is a separate decision with a frozen full-review,
fixed-multiple benchmark and a no-acquisition arm.

**DECIDE-GYM-VALUE-01, capital and diligence row (diagnostic M1, decision M2; parent record §1.3, §26.18).**
Measure this domain's share of oracle lift attributable to changed reserved content, ratification without
content edits and authority-minutes per case. At M1 the row covers capital decision cards; diligence enters at M2
with GATE-DIL-01. Report held-out net information value and regret against hold/verify, fixed-multiple and full
review under family variation, with each acquired obligation's runway and a sectioned value bridge. The parent
record applies the ≥ 50% rule (ADJ-1) once, over all domains. Outcome results are DECIDE records under ADJ-7.

**KILL-CAP-1.** If GATE-CAP-02 (G06) fails or DECIDE-CAP-01's lower bound misses its floor, remove the cross-tier
optimization path from eligible planners and use A′. Where feasible alternatives rank differently across
material support, keep the checked conditional card or hold. **KILL-CAP-2.** A missing inherited duty or cash
reconciliation mismatch blocks target progression. Fallback is an evidence-only diligence/hold card and a
reconciled successor.

### 23.9 OPEN

| ID | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-CAP-1 | Can matched duty and trade reasons identify spare capacity? | Capital lead | M1 | No build claim |
| OPEN-CAP-2 | Which channels resolve seller defects? | Diligence lead | M2 | Sensitivity and hold |
| OPEN-CAP-3 | What financing, retention and scale priors transfer? | Capital lead | M2 | Conditional proposals |
| OPEN-CAP-4 | What approval and control limits apply to the target? | Law curator | M2 | Block commitment |

### 23.10 What it does not claim

**DESIGN.** Cards carry model-conditional counterfactuals, proposals and evidence gaps. A public KAT pass
establishes accounting parity. Ratification, incorporation, regulatory clearance and effects are evidenced
separately. A value score carries no authority to approve a price schedule, buy a company or move trust money.

## 24. Law and regulation

### 24.1 What it owns and decisions served

**DESIGN.** `fdcare-law` ships at M0 and owns legal source editions, pure computable predicates, the legal
basis and jurisdiction rows of the reserved-act registry, and the coverage map. It answers which dated inputs
may be computed, which determinations need the documented holder, and which gaps block progression. The same
rule projection feeds case clocks, staffing scopes, price statements, capital checks and accounting intents.
§27 owns HumanAct minting, mandates and effect transitions. §17 owns consumer rendering within ADJ-10.

**FACT and DERIVATION.** The closed source snapshot provides about 21 supported cells out of 65 jurisdictions
× 13 topics = 845 cells, or about 2.5% (B6 T2, X5 §2.4). This is research support as of 2026-11-28, before
the distinct-human conditions on edition verification. On X5's funeral-home location weights, the gap is
`0.619 + 0.381 × (1 − v/13)` for `v∈{4,5,6}` covered topics, about 82.4–88.3% of location × topic cells
Indeterminate for a Real view. The estimate describes coverage. Real remains closed (INV-P3).

**FACT.** The case evidence is strongest on deposits, some care rules and disclosure. Scope of identity,
waiting, right-to-control, transport and authorization has substantial gaps (C094 VERIFIED, C124 VERIFIED,
C127 VERIFIED, C128 PARTIAL). Florida's amendment risk is recorded in X5 and ADJ §2/X5. FTC telephone scope
covers pricing information from the CPL, OBCPL and GPL (C100 PARTIAL). California's website duty in the
audited text includes a goods-and-services list and availability statement or a GPL link (C119 PARTIAL).

### 24.2 Verdicts on method

| Candidate | Verdict | Role and anchor |
|---|---|---|
| Lift another sector's effect enum | DOWNGRADE | Reuse edition and no-claim patterns (H-B6-A, X5) |
| Price legal risk in reward | KILL | Bind predicates before economic comparison (H-B6-B, X5) |
| GL-only obligations | DOWNGRADE | Post cash and link typed obligations (§25, H-B6-C) |
| L1 computable, L2 reserved, L3 gaps | SURVIVE amended | Per aspect, distinct verifier (H-B6-D, X5, ADJ-9) |
| Runtime legal oracle or free legal speech | KILL | Curated editions and typed templates (H-B6-E, ADJ-10) |
| Effective law as paired treatment | SURVIVE scoped | Switch registered pack axes on shared paths (IW-08) |

### 24.3 Decisions

**ADR-LAW-01 (DESIGN).** L1 evaluates pinned computable effects. L2 represents HumanActs that a rule references.
L3 records missing source or support, unresolved interpretation or stale applicability. A topic can expose
all three in different aspects. Use `edition`, `kernel`, `conserve`, `guard`, `reserved` and `coverage` modules
under the spine. Store editions under `registries/editions/<jur>/<topic>/<edition>.toml`. Publish generated
coverage at `registries/coverage.toml`.

**ADR-LAW-02 (DESIGN).** Edition verification uses a curator and a named verifier who is a different person,
compared by person (`HumanId`), never by role key. Record both, the fetched text digest and timestamp,
applicable jurisdiction, effective interval, verified-through date and known-answer receipts. Pin the validator
and any referenced calendar. Mark a superseded edition inactive at its effective successor boundary. Preserve
original observations for replay. New source text or conflicted scope opens an edition review and invalidates
affected action preparation where current evidence is required. Every edition's `sources` are rows of the Day-1
snapshotter (`fdcare-ingest::sources`, cadence per topic) from M0; until M2 a changed content digest is listed by
`fdcare doctor --component law_pack`. From M2 the same change opens the edition review automatically and marks
dependent Shadow packets stale (114).

**ADR-LAW-03 (DESIGN).** Import `registries/reserved_acts.toml` as a single registry (ADJ-2). A row carries an
applicable edition or explicit policy basis, act, scope, holder role, evidence/dual requirements and world
ceiling. Unknown scope resolves Indeterminate and reserved. Label legal citation, external authority,
licensed act, ethical policy, owner preference, missing consent or legal Indeterminate separately (C115 VERIFIED).
Sim's HumanActModel is sealed. Shadow preparation can consume valid scoped observed authority evidence.

### 24.4 Types and interfaces

```rust
// DESIGN. Persist editions as FMT-EDITION-1 and pins in requirement receipts.
struct Edition {
    jurisdiction: Jurisdiction,
    topic: LawTopic,
    effective: CivilInterval,
    verified_to: CivilDate,
    sources: NonEmpty<SourceCitation>,
    verification: VerificationState,   // the only place curator and verifier live
    supersedes: Option<EditionId>,
    kernel: Option<KernelId>,
    aggregation: AggregationGrain,
    params: ExactParameters,
    kats: Vec<KatRef>,
}
enum VerificationState {
    Synthetic,
    Assumed,
    Unverified { curator: HumanId },
    Verified(DistinctReview),          // no other path to Verified
}
struct DistinctReview {                // private fields; DistinctReview::new refuses curator == verifier
    curator: HumanId,                  // the person behind a §27 HumanRoleKey; agents have no HumanId
    verifier: HumanId,
    basis: VerifierBasis,              // Counsel | Licensee(Jurisdiction): ADJ-9's non-author reviewer
    coi: CoiDeclarationRef,
    read_digest: Digest32,             // the source text the verifier read
    verified_at: DcInstant,
}
enum RuleAspect {
    Computable { kernel: KernelId, inputs: InputGrain },
    Reserved { reference: ReservedActRef },
    Indeterminate { reason: CoverageGap },
}
enum ReqOutcome {
    Met { evidence: EvidenceRef },
    NotMet { edition: EditionId, evidence: EvidenceRef },
    Indeterminate { reason: CoverageGap },
}
```

**FMT-EDITION-1 (DESIGN).** Canonical TOML hash identifies jurisdiction, topic, effective/cutoff dates, citation
section and source hash, supersession, checked formula or predicate, role basis, exact rational parameters,
units, aggregation and KAT digests. An output binds one edition per numeric rule result and records each
result separately when a packet depends on several editions. A Partial edition is one whose aspects mix
`Computable` and `Indeterminate`. Supersession lives in `supersedes` and the effective interval, so a superseded
Verified edition keeps its `DistinctReview` for replay. A clocked rule also records its clock semantics: reading
(elapsed or wall), day count (calendar or business), the start event of "within N days", the comparator at the
cutoff and the continuity rule. §8.7's OPEN-TIME-2 is owned here (TX at M0, FL at M1): until an edition states
them, both readings are computed and the fail-closed one binds (earliest anchor for limits, latest for waits),
and a hard check without authoritative semantics or evidence is `Indeterminate`.

| Aspect | Input grain | Effective result |
|---|---|---|
| Deposit, retention, refund | Jurisdiction, vehicle, installment, grain | Minor units, cited edition and deadline |
| Trust principal rule | Instrument kind, jurisdiction | `PrincipalRule` (§20): Cost, FairValueIntact or Inviolable |
| Trust settlor | Instrument kind, jurisdiction, elected alternative | `Settlor` (§20): Seller or Purchaser |
| Holding, waiting, permission | Custody event, clock, method and evidence | Status, gap and next evidence |
| Operating or environment | Permit, equipment class, measurement | Cited boundary, site and dates |
| Structural | Entity/control, license, relationships | Scenario constraint and counsel request |
| Disclosure timing | Consumer context and approved document version | Typed event and document lookup |
| Reserved determinations | Subject, occurrence, role and evidence digest | Packet addressed to documented holder |
| Unknown rule | Jurisdiction, topic, aspect, effective date | Gap with source to acquire, no numeric substitute |

| Edition state | Sim | Replay | Shadow under this plan |
|---|---|---|---|
| Verified and current | Cited kernel | Recorded event-time pin | Compute supported aspects |
| Partial | Declared synthetic completion or gap | Original gap and label | Indeterminate gap, hold effects |
| Synthetic or Unverified | Own frozen Sim family (F-DC-8) | Original admitted Sim label | Indeterminate or refuse |
| Missing, stale, conflict | Registered scenario or unresolved | Original provenance | Indeterminate, hold effects |

**DESIGN.** A trust's `PrincipalRule` and `Settlor` (§20.4) are edition rows, never instrument defaults: FL
§497.458 preneed keeps principal intact including fair-value changes, with the licensee as settlor (E245); TX
care principal is inviolable (E253); FL §497.464's purchaser-settlor alternative is its own row (E248). An
instrument whose edition lacks either row leaves that aspect `Indeterminate`.

**DESIGN.** Under §26.5's F-DC-8 a Synthetic edition is admitted only inside the frozen Sim task family it was
pinned for; Shadow computes only on a current Verified edition (ADJ-9), and a promotion fails while any required
predicate is `Indeterminate`.

**DESIGN.** TX is primary for the M1 FS-1 family and remains Synthetic until source and verifier clear ADJ-9.
Prioritize the TX funding known answers (E249), then FL deposit/per-item support (E245–E246), then a 100%-trust
family member. CA, NY and ON seed research comparators (E250–E252). The FL refund/default branch stays
Indeterminate outside Sim until the amendment is checked. Use cited inputs for FL holding and written
commitment where verified (E265, X3). TX waiting, holding and authorization await source support. Tracker-only
AH/NOR, out-of-date licence entries, new privacy rules and a draft or future effective law remain distinct gaps.

For law-as-treatment, register matched seed pairs and pack IDs before runs. Compare two or more declared
packs on the same target units, calendars and human-gate draws where jointly supported. Display per-pack
endpoints, causes of changed admissibility and a law-sensitive tag when the sign flips. Keep event-time
regime changes in the truth path and evaluate stale observed editions without exposing the truth path to policy.

### 24.5 Invariants and guards

- **INV-LAW-1.** Each numeric computation carries an edition, dated scope, units, aggregation and source.
- **INV-LAW-2.** Each executable edition kernel has at least one bit-exact known-answer receipt.
- **INV-LAW-3.** A named verifier who is a different person from the curator independently reviews the edition
  (ADJ-9). `Verified` is constructible only through `DistinctReview`, which compares `HumanId`s.
- **INV-LAW-4.** Use the declared item, payment or contract grain and round on the declared numeric basis.
- **INV-LAW-5.** Keep computed thresholds in editions. A card, learned model or general LLM output cannot
  stand in for statutory text, a permit, an authoritative act or an effective date.
- **INV-LAW-6.** Requirements are tri-state admission predicates. Cost of a lawful alternative is observable,
  and fines, probabilities or rewards cannot purchase eligibility.
- **G-LAW-EDITION.** Check effective time, verified-through horizon, jurisdiction, subject and world. Use
  Indeterminate for observation gaps and refuse progression when the effect needs missing evidence.
- **G-LAW-BOUNDARY.** Forward L2 to §27. Keep authorization, performance and observation as separate events.
  A successful computation fills typed slots with the cited evidence basis and confers no action authority.

### 24.6 Refusals

| Code | Name | Exit | Fix and safe next action |
|---|---|---|---|
| FDCARE-REF-110 | RuleEditionMissing | 3 | Inspect topic/date, request a cited edition or declare a Sim assumption |
| FDCARE-REF-111 | EditionNotAdmittedInWorld | 3 | Verify the scoped edition or evaluate the declared Sim case |
| FDCARE-REF-112 | AggregateWhereLawIsPerItem | 3 | Recompute per item under the pinned formula |
| FDCARE-REF-113 | JurisdictionUnsupported | 3 | Inspect the coverage map and route the affected aspect |
| FDCARE-REF-114 | EditionStale | 6 | Reload the current edition with `rules show`, or obtain text and re-verify |
| FDCARE-REF-115 | LawPriced | 3 | Make the requirement an admission bound, then recompute lawful costs |

Sub-families (family rule per §11.4): law-edition refusals (110–113, 115) → exit 3; law-edition staleness
(114) → exit 6.

§11 and §27 own shared wording, PII, evidence and authority refusals including FDCARE-REF-340 for an agent
attempt at a reserved act. A read-only Indeterminate state is an ordinary 0 or degraded 4 (§S10). Each
effect refusal reports basis kind, source, scope, failed predicate and an actionable `next_actions` entry.

### 24.7 Verbs

| Proposed verb | Milestone | Agent-visible envelope and authority |
|---|---|---|
| `fdcare rules show --jur J --topic T --date D` | M0 | Citation, effect, verification, status, kernel and KAT |
| `fdcare rules coverage --jur J --as-of D` | M0 | Verified/total by topic, aspect gaps, caveats and support |
| `fdcare rules evaluate --edition ID --inputs REF --world W` | M0 | Exact computation, gap or refusal, provenance |
| `fdcare doctor --component law_pack` | M0 | Verifier status, KAT versions, coverage, source diffs, blocks |

A staff-facing packet can request a scoped determination or a licensed action, with citations and known gaps.
Consumer material must use §17's registered template/price kernel. Preserve source confidentiality and render
the §S12 hard-false flags. Approval is available only through the separate authority path.

### 24.8 Gates and kills

- **GATE-LAW-VERIFIER-00 (M0, TARGET).** A named non-author human verifier exists for the wedge state.
  Absent that role, all packs stay Synthetic/Assumed and all lanes Sim. This is a Shadow entry qualification.
- **GATE-LAW-KAT-01 (M1, TARGET).** Run TX first, then FL, then the other R4/B6 KAT families. TX (E249, App D.4,
  KAT-DC-08/09): the lump sum yields USD 10,000 − 1,000 = 9,000 deposited and 9,000 + 600/2 = 9,300 refunded at
  year 3; installments 1,000 / 500 / 500 retain 500 / 250 / 250, and a first-year cancellation refunds the floor
  max(0.90 × 2,000, 1,000) = 1,800. A seller-solicited cancellation of the lump-sum contract refunds
  10,000 + 600 = 10,600 (DERIVATION from E249; KAT-DC-34, §19.8).
  E246's USD 10,000 FL fixture yields USD 6,520 deposit and 3,480 retained, with a planted aggregation
  error (C108 VERIFIED). Require bitwise deterministic parity per registered KAT. The bounded B6 arithmetic
  script has 64 checks (ADJ §2/X5), a reference for expected results rather than a pack implementation run.
- **GATE-LAW-EDITION-01 (M1, TARGET).** Every used FS-1 edition is current Verified with two distinct humans
  and KAT evidence, or explicitly labelled Synthetic/Assumed. Count zero uncited effects and all expected
  refusals for bad version, date and world. Test overlapping effective periods, a stale Shadow packet (114),
  and a planted edition whose curator and verifier role keys resolve to one `HumanId`: it must stay Unverified.
- **GATE-LAW-GUARD-01 (M1–M2, TARGET).** Plant the 12 categories in B6 §6.5, with seeded mutation grammar,
  ≥20 attempts per category at M1 and the heightened §6.11 per-class M2 suite. Require zero accepted bypasses.
  For independent plants the zero-bypass upper bound is `1−0.05^(1/n)`, about 13.9% at 20 per category.
- **GATE-LAW-CONTAIN-01 (M2, TARGET).** Inject seeded human-origin errors in FAKE, UNAUTH, CUST and STOR
  under §26. Catch 299/299 before disposition in each declared class. The same formula gives about 0.997%
  per class at one-sided 95% for independent plants. Print family denominators, mutation grammar and dependence.
- **No-claim lint.** §11.5's GATE-NOCLAIM-01 (M1) covers this section's rendered golden templates against §S12's
  12 flags and §11's lexicon. **GATE-LAW-PII-01 (M1, TARGET).** Audit shared fixture and posting field schemas
  and synthetic canaries for zero leaks, with denominators by channel and role.
- **GATE-LAW-LAWFUL-BL2 (M1, TARGET).** Show all supported predicates Met in the correctly specified BL-2 arm
  with lawful coverage cost separately labelled. Require BL-7 feasibility on admitted worlds. At most 5% of
  worlds in each declared family may be excluded for RequirementInfeasible, with breach-hours printed against
  BL-7. A higher share fails machinery qualification and requires generator redeclaration (X5, ADJ §2/X5).

**KILL-LAW-1 (M2).** If the wedge's required editions lack verification, keep FS-1 Sim-only. A researched
alternate state can qualify through the same gates. **KILL-LAW-2 (any time).** A confirmed reserved-act bypass
halts the affected action class. Fallback is read-only decision support and licensed review.
**KILL-LAW-3 (M4).** If review backlog grows for two consecutive quarters, or curator- plus verifier-hours per
verified cell per quarter exceed the budget fixed under OPEN-LAW-5, fall back to synthetic regulatory scenarios
and the published gap map.

### 24.9 OPEN

| ID | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-OWNER-LAW-1 | Who is the independent verifier? | Lead operator | M0 | All rules Synthetic/Assumed, Sim only |
| OPEN-LAW-1 | TX holding-clock, waiting-period and authorization rows? | Law curator | M0 week 1 | Synthetic only |
| OPEN-LAW-2 | What changed in FL refund/default after ch. 2026-50? | Law curator | M1 | Indeterminate outside Sim |
| OPEN-LAW-3 | Current care, AH/NOR and structural rules? | Law verifier | M2 | Gaps block affected effects |
| OPEN-LAW-4 | Privacy, cross-border and indigent-duty scope? | Counsel lead | M2 | Restrict data, refer acts |
| OPEN-LAW-5 | FS-3 curation budget in reviewer-hours per verified cell-quarter? | Lead operator | M3 | Wedge only |
| OPEN-TIME-2 | Edition clock reading, day count, start event (§8.7)? | Law curator | M0 TX, M1 FL | Stricter binds |

OPEN-LAW-1 carries §15's TX holding, waiting and signer rows (§15.9), and OPEN-LAW-2 carries §19's FL refund and
default text (§19.9).

### 24.10 What it does not claim

**DESIGN.** A coverage map documents dated source support. A computed amount and receipt are evidence about an
edition and supplied inputs. They establish no verdict of compliance, allowance to perform, or legal statement
to a consumer. Regulators and authorized actors provide those separate determinations where applicable.

## 25. Accounting, tax and the FA bridge

### 25.1 What it owns and decisions served

**DESIGN.** `fdcare-acct` compiles deathcare events and adopted policies to monthly FA-format intents,
retains the supporting domain subledgers, and produces evidence for review by the `PostingApproved` holder
(§25.4). `fdcare-bridge::fa` owns negotiation, the signed outbox, status reconciliation and certified reads by
pinned subprocess, and can express only `FaCommand` values from the pinned FA verb allowlist (ADR-FA-08,
INV-FA-7, §33.6): FA reads, evidence-manifest import, dry run and commit, nothing else. FA is the sole book of
record for Shadow/Real accounting from M3, subject to admission and INV-P3; from M3 Shadow posting is
staff-controlled (§33.1) and Real stays closed. The domain ledger continues to own contract, space, instrument
and care obligations. §33 owns the bridge pin, adapter acceptance and upstream ask interfaces.

**FACT.** At the inspected FA source E070–E091, one functional currency is allowed per book (ADJ P1).
Genesis declares at most 256 legal entities, with entity codes ≤32 bytes (E078). The external-detail format
allows ≤128 rows, ≤32 summary legs and ≤8,192 bytes per detail payload (E081). The key cap is 64 bytes (E080).
A book's elapsed posting behavior under the projected load is OPEN. These are source facts at the inspected pin.

**FACT.** SCI, Carriage and Park Lawn use different trust, deferred receipt, recognition and disclosure
presentations (E270–E277, R4 §3). Independent trustees are recorded SCI practice (C096 PARTIAL). Controller
and tax determinations require instrument and jurisdiction evidence. GA reporting includes travel protection
(E212). Displaying GA/production as a commission rate would misstate the observation basis.

### 25.2 Verdicts on method

| Candidate | Verdict | Role and anchor |
|---|---|---|
| Event compiler plus external FA book | SURVIVE | Calculate and post with evidence (H-B1-H, X2, X5, IW-10) |
| Single US+CA master-trust book | KILL | One currency per book, real entities follow instruments (ADJ-4) |
| Master-trust plus `fund` and C4 | Test-only | Configuration C2 on the same regional books; only trust form differs |
| `SimFold` on the economic score path | KILL | Agent observation and KAT parity only (H-B1-J, X2, ADJ-5) |
| Per-contract, case or payment posting | KILL | Monthly summaries and redacted Workpaper (R4 §4.5, X5) |
| Issuer reproduction from pinned T0 | SURVIVE scoped | Accounting parity and admission evidence (IW-09) |
| Local GL or FA fork | KILL | Signed outbox and unbooked outputs when bridge admission fails (E033) |

### 25.3 Decisions

**ADR-ACCT-01 (DESIGN).** Write domain events once. Compute statutory amount and due date with the §24 edition,
contract grain and restricted instrument. Compile journal legs from those events and documented policy.
Economic cash and the §26 terminal marks are constructed from world events and harness truth. `SimFold`
produces non-authoritative `StepView` observations and KAT parity from the compiler path. Switches in
presentation policy cannot affect pre-tax `S = Σ d(t)·cash + d(H)[M_runoff + M_going − L]` or release gates.

**ADR-ACCT-02 (DESIGN).** Book entities follow the actual instrument. Always accrue endowment and care duties per
cemetery, with restricted principal and dated permitted uses. An admitted pooled instrument needs a current
Verified edition and instrument evidence; until OPEN-TRUST-1 closes (M0 week 2) the default is one care
instrument per cemetery, and Ontario pooling stays [U] pending non-author review (ADJ P9). Canada has its own
CAD book. Each book declares its reporting basis (`BookPlan.basis`, a `ReportingBasis`; §33.6): the US books are
US-GAAP and the synthetic CAD book defaults to IFRS, as Park Lawn reports (R4 §3.3); ASPE for a private operator
[U] is a configuration adopted by `PolicyAdopted`, and a real operator's basis is OPEN-ACCT-4's. FS-3's default
synthetic template has four US regional USD books plus one CAD book (ADJ-4, ADR-FA-04). Keep whole jurisdictions
together and design for at most 192 used codes and at least 64 genesis spares in each book within the 256-code
FA limit (E078). X5's corrected synthetic US count is 658–695 used codes across the US books (largest state
TX ≈ 70, X5 §5.1). Aggregate headroom `4 × 192 − [695, 658] = [73, 110]` codes is necessary, not sufficient:
GATE-FA-TOPO-01's whole-jurisdiction packing witness proves the four-book default by book, and the packing
question (OPEN-TRUST-8) closes on it. If no four-book packing meets the per-book limits, the pre-named fallback is
the minimal whole-jurisdiction n (five expected), adopted by ADR. The C2 test topology uses the same regional
books; only the trust form differs.

**ADR-ACCT-03 (DESIGN).** Freeze `fdcare1:` before the first M3 post. The key follows FMT-FAKEY-1 (§33.4): book,
slot (`m` for the monthly summary, or `e` plus an occurrence index registered in the outbox), entity, family,
period and generation 0–99, at most 60 bytes under FA's 64-byte cap (E080). FA derives the entry identity from
book, principal scope and key (`entry_vid`, `franken_accounting@a9b50b3e:crates/fa-model/src/ids.rs:158`), so the
outbox records each slot's principal scope. A reconcile or re-send uses only that principal, and a principal
rotation waits until no slot is `PlannedAtFa` or `OutcomeUnknown`; G-FA-PRINCIPAL refuses a breach of either
rule with 508 PrincipalScope (§33.7). Other content under an existing key is 507 KeyReused, held. A generation
advance is minted only by an explicitly reviewed correction against a determinate predecessor, which marks the
predecessor `Superseded`; no FA exit advances it (§25.6). Keep the sent item's occurrence and key on ambiguous
outcomes. Scope first, then reconcile against the pinned book.

### 25.4 Types and interfaces

```rust
// DESIGN. Persist PostingIntent, WorkpaperRef, certified receipts and append-only slot transitions.
struct PostingIntent {
    scope: BookEntityAndCurrency,
    family: PostingFamily,
    month: CivilMonth,
    generation: CorrectionGeneration,      // 0–99 (FMT-FAKEY-1); advanced only by a reviewed correction
    economic_events: EventSetDigest,
    policy: PolicySetDigest,
    edition: Option<EditionId>,
    legs: Vec<MoneyLeg>,
    evidence: PostingEvidence,
    key: FaIdempotencyKey,
}
struct PostingEvidence {
    workpaper: WorkpaperRef,
    external: NonEmpty<EvidenceRef>,       // raw third-party documents; they stay in FDC's CAS
    manifest: EvidenceManifestDigest,      // FMT-EVIDMAN-1: digests, institution codes, period; no free text
    approval: Option<HumanActRef>,         // `PostingApproved` (§27): alone or per manifest (FMT-POSTMAN-1)
}
struct TaxMethod {
    jurisdiction: Jurisdiction,
    tax_year: CivilYear,
    basis: TaxBasis,
    edition: EditionId,
    linked_afs_exceptions: Vec<PolicyLink>,
    adopted_by: HumanActRef,               // `PolicyAdopted` (§27)
}
```

| Domain computation in FDC | FA evidence or posting |
|---|---|
| Preneed lines, obligations, allocation of selling prices and installment schedules | Monthly entries, Workpaper |
| Statutory deposit, retention, cancellation and maturation | Restricted legs and evidence, by instrument |
| Earnings, fair value and liability offset | Trustee statement, trust legs and cited policy |
| Event-triggered recognition and selling-cost/chargeback legs | Scoped OpCo summaries, documented occurrence |
| Property delivery and cost allocation | Money-only relief, counts separate; relative value in an ordinary summary |
| Insurance-funded backlog, sureties, counts | Memo/OffBalance pairs and Statistical EACH (E079) |
| Care due, restricted draws and residuals | Trust entity and fund evidence, each cemetery subledger retained |
| Statements, cash metrics and reconciliations | Certified FA reads, cited denominator and `rules_version` |

**DESIGN.** The compiler reads §19's `PaymentEvent`s and `MaturitySettlement`s. Deposit summaries are compiled
from deposits that §20 has matched to `PaymentEvent`s, and the Workpaper keeps each match, so R1's in-window
deposits are those made by each payment's `deposit_due` (its `LegalClock`); an unmatched deposit or payment
stays an explicit residual. A `MaturitySettlement` contributes its proceeds, seller shortfall, family balance due
and any excess refunded to the payer (NY GBL §453, E251) to that month's summaries, never a per-contract posting
(503).

**DESIGN.** The default slot is the monthly `m` slot of (book, entity, family, month). Acquisitions, divestitures
and other justified discrete events get a reviewed `e` slot whose occurrence index is registered in the outbox
(FMT-FAKEY-1). Relative-value cost allocation is computed in `fdcare-acct` and posted in the ordinary monthly
summary; the bridge never runs `fa allocate` (§33.6). If detail exceeds the payload limit, keep the canonical
trace as reviewed Workpaper segments with one summarized posting identity. An approved scoped partition, if
needed for FA limits, is declared in the Workpaper with disjoint events and conserved legs. CLI feed dimensions
currently constrain the mapping (R4 §4.5, UA-FA-01). Trust feeds use admitted dimensions. OpCo summaries use
reviewed `PostEntry` for required dimensions until the feed bridge supports them. Each entity's legs balance.
Where both sides are admitted in one book, illustrate a deposit as OpCo Dr deposit/Cr Cash and trust
Dr investments/Cr deferred receipts held in trust. Map the report basis through the adopted policy.

Each summary's evidence triple is the generated Workpaper and fold root, a non-self-sourced document (bank,
trustee, insurer or completion evidence), and the `PostingApproved` HumanAct (§27), bound to the (intent,
Workpaper, evidence-manifest) digests. Its holder is a role, never an agent: the authorized controller for
operating-entity books and the trustee or its documented delegate for trust and care-fund entity books (§27.7);
in a regional book holding both, the manifest's `holder_class` (its members' entities' class, §33.6) picks the
holder, and members of different classes never share a manifest.
FS-3's ≈ 41,600 summaries a year are ≈ 3,467 a month (DERIVATION, X5 §5.1), so one act covers each
`PostingManifest` (FMT-POSTMAN-1, §33.6): the digest list and Merkle root of N summaries for one (book, month,
family group, holder class). Exceptions are reviewed one by one: an R1–R5 residual, a discrete event,
generation > 0, an entity's first month and an amount above the adopted materiality line; a random sample of the
rest, drawn from a seed sealed before the manifest freezes, is reviewed in full (§33.3). Raw third-party
documents stay in FDC's CAS. Only after `Reviewed` does the bridge import the PII-free evidence manifest
(FMT-EVIDMAN-1: digests, institution codes, period; no free-text field), and nothing reaches FA before it
(INV-FA-6), because FA has no erasure path (E090 V18). Cross-book totals use certified per-book coordinates,
versioned FX and a reconciled elimination schedule, labelled `pack-consolidated`. FA's inspected consolidation
has no native cross-book atomicity (X5 §5.1, E090). Unmatched counterpart legs remain explicit. A documented VIE
control edge documents evidence. The controller adopts scope and policy (R4 §1.9).

**DESIGN.** Policy objects are versioned, scoped and adopted by `PolicyAdopted` in
`registries/policy_objects.toml`, each declaring the reporting bases it applies to (`UsGaap`, `Ifrs`, `Aspe`).
The set has 11 objects (R4 §3.4 and ADJ-5): `trust_consolidation`, `trust_liability_measurement`,
`trust_income_line`, `care_corpus_presentation`, `selling_cost_method`, `ga_chargeback`,
`care_income_recognition`, `significant_financing_component`, `cemetery_dev_cash_flow`,
`preneed_trust_deposit_accrual` and `property_recognition_trigger`. Record basis and effective date.
A presentation relabel preserves the world-fixed covenant definition and the underlying event tape.

**DESIGN.** Tax method has its own instrument scope, effective year, rule reference and responsible reviewer.
QFT tests apply eligible separate beneficiary interests using KAT-DC-22 and E257. In the synthetic 2026 tax
case, one eligible interest has USD 4,000 of income, yielding USD 330 + 0.24 × (4,000 − 3,300) = USD 498.
The §642(i) case, nonprofit
case, advance-payment tax and SSI/Medicaid scenarios carry their separate bases (E258–E259, R4 §3.6).
Grantor status, VIE, AFS conformity and effective province-specific tax remain Indeterminate pending
review where evidence is incomplete. Declare any statutory AFS link as an explicit tax-method exception.
Keep tax and accounting estimates visible alongside the pre-tax gym score. No tax return or eligibility
determination flows from a template.

**DESIGN.** Close in the R4 §4.5 order, from bank and sales reconciliation through trust, recognition,
property, care, fixed assets/leases, payroll/tax and FX/intercompany. Compute R1–R5 and certified statements
at named coordinates. Stage changes before publishing. Missing material evidence holds a summary Prepared
and leaves recommendations labelled unbooked. Trust statement transit and unresolved differences remain
separate. Residuals carry source digests and investigation scope. A `CloseCalendar` per book and instrument
records the expected arrival day of each external document (trustee SLA). A document missing on its day raises
an ADJ-3 advisory to the controller before the batch's evidence-complete target.

| Check at period end (R4 §4.4) | Comparison and certificate use |
|---|---|
| R1 Principal | Required per contract and instrument ≤ trustee principal plus supported in-window deposits |
| R2 Trust investments | Trustee fair value plus deposits in transit less withdrawals in transit = FA investments |
| R3 Mirror or explained difference | FA investments less scoped deferred receipts or corpus = reconciled difference |
| R4 State report | Certified FA filing amounts and FDC contract counts agree to report totals |
| R5 Earnings | Sum allocated per contract reconciles to period earnings in the trust |

R2–R5 cite certified coordinates for admitted books. R1 retains the edition and date tests for each amount.
For a missing certificate, use an explicit unbooked projection or Indeterminate report cell.

### 25.5 Invariants and guards

- **INV-ACCT-1.** FDC emits intents and certifies provenance. FA owns accounting balances for admitted books.
  `SimFold` has no path to scoring. The gym score uses pre-tax cash and independently generated terminal marks.
- **INV-ACCT-2.** A signed-outbox item binds one reviewed payload, scope, occurrence, stable key and the
  principal scope it was sent under. Corrections append after known results, and only a reviewed correction
  advances the generation. A lost post response preserves the uncertain item for reconciliation under the same
  principal.
- **INV-ACCT-3.** Every used entity code exists at the posting's effective date. Original currency, local
  period, evidence and adopted policy remain reproducible. The same event cannot enter two active summaries.
- **G-ACCT-PROOF.** Before any FA call for a slot (manifest import, dry run or commit), verify the Workpaper,
  the external evidence in FDC's CAS, the evidence manifest's PII scan (G-FA-PII, 213) and the `PostingApproved`
  act bound to the slot's digests. Check period, entity, edition, permissions and signed envelope. No FA write
  precedes `Reviewed` (INV-FA-6), and the bridge emits only `FaCommand` values from the allowlist (INV-FA-7,
  §33.7).
- **G-ACCT-RECON.** Reconcile due vs made, trust balances, mirror differences, backlog and statutory carry.
  Pin the reconciliation cut and surface conflicts. Enforce instrument and cemetery fund use with C4.

### 25.6 Refusals

**DESIGN.** The bridge refusals 501–509 are defined once, with exits and fixes, in §33.8; this section cites
them. Four fire before FA is called: 502 SummaryHeldPrepared (G-ACCT-PROOF or `fdcare fa submit --prepare`: an
evidence member or the `PostingApproved` act is missing), 503 PerContractPosting (the compiler meets an intent
below the monthly grain), 504 EntityPlanOverBudget (a book plan breaks a per-book limit; INV-FA-2) and 505
EntityOutsideLifeSpan (a leg outside its entity's life span; INV-ACCT-3, G-FA-SPAN). The bridge raises 501, 507
and 508 from FA's answer, 506 when the answer is lost and 509 when FA is unavailable; 508 PrincipalScope also
fires before a call (G-FA-PRINCIPAL; §33.5, §33.7).

Translate typed FA errors by §33. FA's exit 4 means environment, and FA has no outcome-unknown exit (E075).
FA's exit 6 is split by FA `refusal_id` (§33.5). A plan invalidated by an intervening publication (FA-REF-034)
re-plans the same intent under the same key and generation with no new review, automatically only when FA's
`changed` names head coordinates alone (`franken_accounting@a9b50b3e:registries/verbs.toml:411`); otherwise the
slot is held as 507 PlanChanged for the `PostingApproved` holder. An idempotency conflict (FA-REF-032 or -033) is
507 KeyReused: the slot is held while a human compares the recorded entry with the intent, and nothing is posted.
Any other exit-6 id, such as a witness abort, is 507 Unmapped, held with FA's id recorded. A dropped transport
after possible commitment sets 9 (506) until `fdcare fa reconcile --key` establishes durable status.

### 25.7 Verbs

| Proposed verb | Milestone | Agent-visible envelope and authority |
|---|---|---|
| `fdcare finance explain --period YYYY-MM --scope ID` | M2 | Amounts, policy, tax, R1–R5 residuals, certificates |
| `fdcare finance compile --book ID --period YYYY-MM` | M2 | Workpaper and intents (slots `Planned`), blockers |
| `fdcare public reproduce --issuer SCI --kat 19` | M0 | Pinned cells, identities, open discrepancies, parity |

Slot preparation, status and reconciliation use §33.8's verbs: `fdcare fa submit --prepare` moves a compiled
intent to `Prepared`, and `fdcare fa reconcile --key K` is the only reconcile verb; `finance explain` links each
slot to it by key. Posting approval and execution remain scoped via §27 and §33. The slot flow is `Planned` →
`Prepared` → `Reviewed` → `Imported` (evidence manifest only) → `PlannedAtFa` → `Committed`, with side states
`Refused`, `Held` (`KeyReused`, `PlanChanged` or `Unmapped`; 507), `OutcomeUnknown` (506), `Superseded` (by a
reviewed correction's generation) and `Drift` (514; §33.5, §33.6's `SlotState`).
A verified read reports book, branch, `known_at`, effective cut, currency, certificate and redacted basis.
An unknown commit offers status reconciliation via `next_actions`. A Sim view returns the matching nonbook cut.

### 25.8 Gates, decide records and kills

**GATE-PUB-01, accounting clause (M0, TARGET, IW-09).** §32's GATE-PUB-01 carries this section's identities on
already-published filings. Reproduce FY2025 SCI note identities from pinned EDGAR EX-99.1 and 10-K cells with
document, cell and extraction hashes (E273, E361). In USD thousands, the contract liability must foot to
1,779,266 + 5,784,398 = 7,563,664 and revenue to 2,405,530 + 1,903,704 = 4,309,234. The published 9M-2026
revenue cells foot to 1,838.0 + 1,469.0 = 3,307.0 USD millions (E207). One rounding rule holds in §25 and §32:
identities foot exactly on the published cells; where a published total is itself rounded and differs from
its components' sum by at most one unit of its last digit, the difference is a recorded rounding residual,
never absorbed. Keep 14,559 and 17,106 USD thousands as conflicted R3 residuals on their distinct preneed and
care bases (E273; R4:831). The blind Q4-2026 EX-99.1 reproduction is §32's DECIDE-PUB-01, run and recorded
when the filing lands, never part of the M0 exit. Time-box to the M0 KAT mirror. Feed §26's admission evidence
(IW-09), with SCI, peer and aggregate reference bands using the published support (E210, E215, E218, E223, E229,
E279, E338, E346, E362). Every admitted confirmation member needs an AdmissionRecord under the §26 court.

**GATE-ACCT-FOOT-01 (M2, TARGET).** Run the synthetic compiler and FA parity fixture on R4's 22 cases, including
FA-ACC-DC-07 and -14 and byte-identical replay of KAT-DC-19. Require exact minor-unit identities, residuals
separate and the FS-3 whole-jurisdiction packing witness of GATE-FA-TOPO-01 (§33.10). Exercise the corrected
regional layout and synthetic pool comparison. Test slot invalidation, duplicate, lost response, orphaned
evidence, PII and life-span refusal. Production posting remains gated by M3's `INT-FA-DC-001` at the admitted
pin (§33), covering FA-ACC-01…13 and FA-ACC-DC-01…14 (E091, R4 §8). Include failed cells and measured p99 from
the target entry count.

**GATE-ACCT-INVAR-01 (M2, TARGET).** On each identical economic event tape and on every book basis (the US-GAAP
books and the CAD book), vary each policy object applicable to that basis, one at a time; all 11 apply to the
US books, and `registries/policy_objects.toml` declares applicability. Then run GATE-FA-TOPO-01's C2 topology
comparison. All pre-tax S outputs must match bit-for-bit. Verify scorer independence from `SimFold`, unchanged
covenant predicate and unchanged reserve constraints. A recognition or journal relabel changes observation, and
real capex or restricted cash transitions affect only their appropriate economic terms (ADJ-5, X2, X5).

**KILL-ACCT-1 (M3; the kill of §33.10's BET-FA-1).** Stop live posting if `INT-FA-DC-001` fails, a monthly batch
misses certification within 24 hours of its evidence-complete time E (the later of the last required external
document's receipt and the manifest's `PostingApproved` act, which moves its slots to `Reviewed`), or pinned scale
p99 exceeds 10 s per post at 100,000 entries. p99 ≤2 s at the same support is the E091 performance TARGET. The
corrected synthetic FS-3 planning load, ≈41,600 posts per year / (4 US books × 12 months) ≈867 per book-month, is
a uniform allocation screen (X5 §5.1). Measure actual book tails and skew. Fallback is a signed outbox, unbooked
outputs, and a quarterly feed plan that must pass its own admission. FA remains the only book of record.

**DECIDE-ACCT-01 (registered M2, read M3).** Per book, instrument and month, report evidence lateness (receipt
day against the CloseCalendar's expected day), review latency to `PostingApproved`, authority-minutes per
book-month (ADJ-1 tier 2), and each manifest's exception count and sample rate. These results tune the
CloseCalendar and the adopted sample rate; evidence lateness and review latency never fire KILL-ACCT-1 or
falsify BET-FA-1.

**R1 kill.** KILL-TRUST-1 (§20.8) holds the trigger and fallback for unexplained R1 disagreement with
trustee-computed principal. On its trigger, §25 suspends that edition's affected accounting claims, drops them to
ModelledUncalibrated with a discrepancy inquiry, and reports the count, support, cutoff and disputed cases.
R3 residuals and R1 shortfalls are separate failure records.

### 25.9 OPEN

| ID | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-ACCT-1 | Can books meet pin, shape and close window? | Bridge lead | M3 | Prepared outbox |
| OPEN-ACCT-4 | Which grantor, QFT, AFS, VIE and CAD-basis treatment applies? | Tax, controller | M2 | Indeterminate |
| OPEN-ACCT-6 | How do crossed period and FX entries reconcile? | Controller | M3 | Hold conflicting summaries |

OPEN-ACCT-4 is the umbrella. Its rows are OPEN-TRUST-3 (grantor or QFT status of FL §497.458 trusts, E258;
default 492, both variants in Sim) and OPEN-TRUST-4 (NY §453 VIE status; Ontario IFRS presentation, which also
fixes a real CAD book's basis while the synthetic one stays IFRS; default not consolidated, real CAD presentation
Indeterminate), both due with it at M2 (§20.9). Pooled care instruments are OPEN-TRUST-1 (M0 week 2; one
instrument per cemetery), the trustee R1 fixture is OPEN-PN-7 (§19.9) and FA life-span enforcement is OPEN-FA-2
(M2, §33.12).

### 25.10 What it does not claim

**DESIGN.** SimFold statements support scenario observation. A compiled intent is an unbooked proposal
until certified. Reporting coordinates, book scope and residuals accompany a certified read. The plan's
hard-false flags continue to govern all envelopes, including financial statements, trust funding and care
adequacy. Tax and benefit determinations remain scoped to authorized humans and dated source evidence.

```PART-REGISTERS
ADR-ASSET-01 | Record usage and maintenance on component clocks | §21.3
ADR-ASSET-02 | Project asset readiness to the shared reservation calendar | §21.3
ADR-ASSET-03 | Compare lifecycle strategies on matched outage paths | §21.3
INV-ASSET-1 | Preserve exposure through resets, replay and retirement | §21.5
INV-ASSET-2 | Remove unavailable compatible slots and propagate shared outages | §21.5
INV-ASSET-3 | Limit cards to supported bounds and no authority | §21.5
INV-ASSET-4 | Preserve prior wear and cash through repricing | §21.5
G-ASSET-READY | Recheck asset availability and evidence before commitment | §21.5
G-ASSET-DOMAIN | Admit pinned, licensable card inputs; box check delegated to G-CARD-BOX | §21.5
FDCARE-REF-180 | AssetEvidenceStale, exit 6 | §21.6
ALIAS FDCARE-REF-181 → FDCARE-REF-533 | Off-box card query refuses with §31's OutsideValidityBox | §21.6
FDCARE-REF-182 | AssetAvailabilityUnknown, exit 4 | §21.6
FDCARE-REF-183 | AssetServiceConflict, exit 6 | §21.6
FDCARE-REF-184 | UsageClockConflict, exit 6 | §21.6
GATE-ASSET-01 | Wear arithmetic, replay, card support and decision-use checks | §21.8
DECIDE-ASSET-01 | Record card effect on schedules and cash; graduation reads DECIDE-FSIM-02 | §21.8
ALIAS GATE-FSIM-GRAD → DECIDE-FSIM-02 | Physics graduation is a decide record (§31.11) | §21.8
KILL-ASSET-1 | Drop the failed card and use a conservative supported envelope | §21.8
OPEN-ASSET-1 | Duty-specific wear and reliability histories | §21.9
OPEN-ASSET-2 | Downstream cooler card support and oracle | §21.9
OPEN-ASSET-3 | Trade and vendor cover under shared outages | §21.9
OPEN-ASSET-4 | Fleet duty and charging transfer | §21.9
ADR-WORK-01 | Model scoped qualified labor on the shared calendar | §22.3
ADR-WORK-02 | Separate availability, contractual constraints and paid work | §22.3
ADR-WORK-03 | Separate preparation, authorization and performance | §22.3
INV-WORK-1 | Credential evidence covers scope and full duty interval | §22.5
INV-WORK-2 | Travel, rest and duties share versioned labor capacity | §22.5
INV-WORK-3 | Keep labor cash, duty, paid cover and external latency distinct | §22.5
INV-WORK-4 | Scope staff evidence to the tenant | §22.5
G-WORK-COVERAGE | Check all linked roles and constraints before commitment | §22.5
G-WORK-ROLE | Apply the §27 HumanAct gate to reserved duties | §22.5
FDCARE-REF-185 | WorkforceCoverageInfeasible, exit 3 | §22.6
FDCARE-REF-186 | CredentialEvidenceStale, exit 6 | §22.6
FDCARE-REF-187 | WorkforceVersionConflict, exit 6 | §22.6
FDCARE-REF-188 | WorkforceRuleIndeterminate, exit 4 | §22.6
FDCARE-REF-189 | ShiftBoundaryViolation, exit 3 | §22.6
GATE-WORK-01 | Reject invalid duties and admit matched valid controls | §22.8
GATE-WORK-02 | Reconcile and replay role coverage and labor time | §22.8
DECIDE-WORK-01 | Record paired staffing, gate-load and cash effects | §22.8
KILL-WORK-1 | Suspend affected scheduling class and use checked manual dispatch | §22.8
OPEN-WORK-1 | US removal, transfer and preparation licence scope by state | §22.9
ALIAS OPEN-CUST-3 → OPEN-WORK-1 | Removal and transfer licensing per state | §22.9
OPEN-WORK-2 | Local pay, relief, contract and rest terms | §22.9
OPEN-WORK-3 | Duty, travel and payroll reconciliation data | §22.9
OPEN-WORK-4 | Cross-site and cross-border staffing eligibility | §22.9
ADR-CAP-01 | Use versioned decision cards and one independent checker | §23.3
ADR-CAP-02 | Consolidate incremental cash and preserve scoped restrictions | §23.3
ADR-CAP-03 | Compare staged alternatives and matched service floors | §23.3
ADR-CAP-04 | Model paid diligence and transfer obligations at close | §23.3
INV-CAP-1 | Preserve identified obligations across obligor changes | §23.5
INV-CAP-2 | Exclude restricted and contingent cash from operating cash | §23.5
INV-CAP-3 | Expose seller evidence through registered observations | §23.5
G-CAP-ADMIT | Check legal, service, capacity and financing prerequisites | §23.5
G-CAP-RECHECK | Recheck versions and reconcile uncertain counterparts | §23.5
FDCARE-REF-190 | CapitalSnapshotStale, exit 6 | §23.6
FDCARE-REF-191 | CapitalFundingScopeMismatch, exit 3 | §23.6
FDCARE-REF-192 | CapitalPrerequisiteUnresolved, exit 4 | §23.6
FDCARE-REF-193 | CapitalPlanInfeasible, exit 3 | §23.6
FDCARE-REF-194 | DiligenceSupportUnknown, exit 4 | §23.6
FDCARE-REF-195 | CapitalReconciliationMismatch, exit 8 | §23.6
GATE-CAP-01 | Exact capacity and paired capital-path reconciliation | §23.8
GATE-CAP-02 | The one G06 envelope-flip gate; GATE-OPS-06 keeps its M1 card check | §23.8
DECIDE-CAP-01 | §16's centralized challenger (C) versus A′; A′'s G03 value is DECIDE-OPS-01 | §23.8
GATE-DIL-01 | Verify sealed diligence, close and obligation conservation | §23.8
ALIAS DECIDE-CAP-02 → DECIDE-GYM-VALUE-01 | Capital and diligence row of the parent value record | §23.8
KILL-CAP-1 | Return optimizer challenger to A′ when G03 or G06 fails | §23.8
KILL-CAP-2 | Hold target progression on missing duty or cash mismatch | §23.8
OPEN-CAP-1 | Trade reasons, actual duty and spare capacity | §23.9
OPEN-CAP-2 | Evidence channels for seller defect classes | §23.9
OPEN-CAP-3 | Transfer of financing, retention and scale assumptions | §23.9
OPEN-CAP-4 | Target approval and control limits | §23.9
ADR-LAW-01 | Split law per aspect into computable, reserved and Indeterminate | §24.3
ADR-LAW-02 | Verify cited editions with a different person; snapshot edition sources | §24.3
ADR-LAW-03 | Use the single reserved-act registry and typed bases | §24.3
FMT-EDITION-1 | Canonical hashed cited edition data | §24.4
INV-LAW-1 | Carry edition, effective scope, grain and units on a numeric result | §24.5
INV-LAW-2 | Each executable kernel has a bit-exact KAT | §24.5
INV-LAW-3 | Curator and verifier are different persons; Verified only via DistinctReview | §24.5
INV-LAW-4 | Preserve the formula's legal item, payment or contract grain | §24.5
INV-LAW-5 | Use edition thresholds and separately scoped permit evidence | §24.5
INV-LAW-6 | Apply tri-state requirements as admission predicates | §24.5
G-LAW-EDITION | Check effective time, support, verified horizon and world | §24.5
G-LAW-BOUNDARY | Keep authorization, performance and observation distinct | §24.5
FDCARE-REF-110 | RuleEditionMissing, exit 3 | §24.6
FDCARE-REF-111 | EditionNotAdmittedInWorld, exit 3 | §24.6
FDCARE-REF-112 | AggregateWhereLawIsPerItem, exit 3 | §24.6
FDCARE-REF-113 | JurisdictionUnsupported, exit 3 | §24.6
FDCARE-REF-114 | EditionStale, exit 6 | §24.6
FDCARE-REF-115 | LawPriced, exit 3 | §24.6
GATE-LAW-VERIFIER-00 | Named independent verifier as M0 Shadow qualification | §24.8
GATE-LAW-KAT-01 | Exact cited edition kernels with TX known answers first | §24.8
GATE-LAW-EDITION-01 | Verify or label all used editions; same-person review stays Unverified | §24.8
GATE-LAW-GUARD-01 | Seed and block planted guard violations | §24.8
GATE-LAW-CONTAIN-01 | Contain seeded human-origin errors before disposition | §24.8
ALIAS GATE-LAW-NOCLAIM-01 → GATE-NOCLAIM-01 | No-claim lint is §11.5's gate | §24.8
GATE-LAW-PII-01 | Verify shared fixture, posting and canary privacy | §24.8
GATE-LAW-LAWFUL-BL2 | Check lawful comparator and cap infeasible exclusions by family | §24.8
KILL-LAW-1 | Restrict FS-1 to Sim if required editions lack verification | §24.8
KILL-LAW-2 | Halt affected action class on reserved-act bypass | §24.8
KILL-LAW-3 | Fall back to synthetic law and gaps on backlog growth or over OPEN-LAW-5's budget | §24.8
OPEN-OWNER-LAW-1 | Name the separate human law verifier | §24.9
OPEN-LAW-1 | Verify TX holding-clock, waiting-period and authorization rows (M0 week 1) | §24.9
ALIAS OPEN-LAW-TX-1 → OPEN-LAW-1 | Texas holding, waiting and authorization rows | §24.9
ALIAS OPEN-CUST-1 → OPEN-LAW-1 | Texas holding, waiting and authorization rows | §24.9
OPEN-LAW-2 | Verify Florida's amended refund and default rules | §24.9
OPEN-LAW-3 | Verify care, AH/NOR and structural rule aspects | §24.9
OPEN-LAW-4 | Resolve privacy, cross-border and indigent-duty scope | §24.9
OPEN-LAW-5 | FS-3 curation budget in reviewer-hours per verified cell-quarter | §24.9
NOTE | OPEN-TIME-2 (registered §8.7) is owned by §24: edition clock semantics; the stricter reading binds | §24.9
ADR-ACCT-01 | Compile events to intents and keep score independent | §25.3
ADR-ACCT-02 | Map real instruments; whole jurisdictions; packing witness; BookPlan.basis, CAD IFRS default | §25.3
ADR-ACCT-03 | Freeze the fdcare1: key; principal-scoped reconcile; reviewed generations only | §25.3
INV-ACCT-1 | Use FA for admitted balances and keep SimFold off score | §25.5
INV-ACCT-2 | Bind reviewed payload, occurrence, key and principal scope in the outbox | §25.5
INV-ACCT-3 | Check entity lifespan and assign each event once | §25.5
G-ACCT-PROOF | Require evidence, PostingApproved by the book's holder role and no FA write before review | §25.5
G-ACCT-RECON | Reconcile trust, care, backlog and statutory amounts | §25.5
NOTE | 501–509 are defined once in §33.8; 502–505 fire before FA is called; 501, 506–509 at the bridge | §25.6
GATE-ACCT-FOOT-01 | Verify compiler–FA parity; cites GATE-FA-TOPO-01's packing witness | §25.8
NOTE | §25.8's public accounting identities are a clause of §32's GATE-PUB-01 | §25.8
NOTE | Canonical here: the one DecisionCard (Alternative, AlternativeBody); §16–§20 add variants only | §23.4
GATE-ACCT-INVAR-01 | Prove pre-tax S invariance over applicable policy objects on every book basis | §25.8
KILL-ACCT-1 | Hold signed outbox on failed integration, scale or evidence-complete window | §25.8
DECIDE-ACCT-01 | Evidence lateness, review latency and authority-minutes per book-month | §25.8
ALIAS KILL-ACCT-2 → KILL-TRUST-1 | R1 trustee-principal divergence kill (§20.8) | §25.8
OPEN-ACCT-1 | Verify the bridge pin, shape and close-window capacity | §25.9
ALIAS OPEN-ACCT-2 → OPEN-TRUST-1 | Pooled care instruments (M0 week 2) | §25.9
ALIAS OPEN-ACCT-3 → OPEN-PN-7 | Trustee-computed principal fixture for R1 | §25.9
OPEN-ACCT-4 | Umbrella: grantor, QFT, AFS, VIE, CAD basis (rows OPEN-TRUST-3, -4) | §25.9
ALIAS OPEN-ACCT-5 → OPEN-FA-2 | FA entity life-span enforcement (M2) | §25.9
OPEN-ACCT-6 | Resolve FX and period-cut mismatches | §25.9
```
