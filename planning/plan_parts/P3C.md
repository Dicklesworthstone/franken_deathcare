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
| Facility dependency | Power, generator fuel, provider, backup and recovery | Common outage, continuity, capex |
| Prep-room ventilation per room | Airflow checks, outages, filter service | Exposure bounds (§22), prep slots |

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
return-to-service evidence. A planned finish is a forecast. Failures draw only through §12.4's `NoisePlan`
(ADR-DET-02; R3-M14), never from a stored failure calendar: a wear failure shares its uniform U per (asset,
component epoch, event index) and takes its time from the policy-dependent cumulative hazard on the component's
exposure clock (operating hours, starts or load), so better maintenance moves the failure time under the same U. A
reline or replacement opens a new component epoch by the plan's epoch rule; grid and road outages are separate
exogenous common-cause streams, never wear failures; repair duration that depends on crew or parts takes the
same form.

**ADR-ASSET-02 (DESIGN).** Plan with compatible slot-hours, staff, position, power and acknowledged trade
cover. Maintenance removes capacity on the same resource calendar used for service. A heat-up or refrigeration
surface contributes a bounded input. `fdcare-world::ops` owns the reducer and calendar projection.
`fdcare-world::cards` owns cards through M1, with the `fdcare-cards` split at the M2 unlock under §30 and §31.
Read matdb cards through `fdcare-world::cards` (`fdcare-cards` from M2, §30) at FD-FSIM-DATA (FMT-CARDPIN-1).
Worker scenes and binary runs go through `fdcare-bridge::frankensim` (M2) and reach the world only as FMT-SURF-1
surfaces, so no world module depends on the bridge (§31).

**ADR-ASSET-03 (DESIGN).** Compare strategies on identical eligible workload and correlated outage paths.
Paired arms share exogenous innovations, never endogenous histories: identical policies give identical paths, an
unrelated action leaves unrelated innovations unchanged, and a changed component hazard changes that component's
failure time under the same U; achieved pairing variance is reported, never assumed (ADR-DET-02, §26).
Separate maintenance cash, cycle wear, lease, residual value, standby and fuel from emergency trade and lost
service. Reconcile depreciation through §25 as a presentation measure. Report redundancy by common power,
qualified operator, vendor and depot. The capital decision is a proposal under §23.

**ADR-ASSET-04 (DESIGN, M2; coupled site resilience).** Project one coupled resilient-capacity envelope per site and
correlated outage path: grid power and generator fuel hours, refrigeration reserve to the measurand and bound its
edition names (§24), read from a cooler model only under §31.7's lumped-cooler adequacy verdict (its `AdequacyCheck`
digest; `Indeterminate` takes the conservative envelope of KILL-ASSET-1), prep-room ventilation, qualified staff
(§22), transport options (fleet, trade and road state), retort recovery, physical space and legal release (§15, §24).
Feasible capacity is the minimum over the coupled dependency graph on that path; a common-mode dependency removes
every envelope it feeds at once (INV-ASSET-2). The envelope names its binding component, the remaining bottleneck and
the cheapest intervention that moves it, which §23 receives as a capital alternative. Physical fidelity is priced by
evidence: a component rises from a reference-class bound to a card, a surface or an admitted FrankenSim closure only
where its current bound flips a decision, it is common-mode, or it guards an irreversible custody or safety outcome.
Its share of cost never decides that, because a cheap component can control a whole site's feasibility (R3-S09; suite
C). Regional mutual aid across operators and public institutions is §16's; it consumes these envelopes.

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
    Reset { component: ComponentId, old: MeterEpoch, new: MeterEpoch },  // a new epoch for the NoisePlan key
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
struct SiteResilienceEnvelope {     // ADR-ASSET-04; a projection, persisted only inside a DecisionReceipt
    site: SiteId,
    path: OutagePathId,             // one correlated outage path of the registered scenario family
    dependencies: Vec<DependencyState>, // power, fuel, refrigeration, ventilation, staff, transport, space, release
    capacity: QuantityBounds,       // feasible cases per interval on this path
    binding: DependencyId,          // the component that sets the bound
    fidelity: Vec<(DependencyId, FidelityRung)>,
    reversal: Vec<FlipMargin>,      // inputs whose change would reverse the chosen action (§23.4)
}
enum FidelityRung { ReferenceClass, Card, Surface, AdmittedClosure }   // raised only by ADR-ASSET-04's tests
struct WearProcess {                // ADR-ASSET-01; one per component class; part of the seed plan (R3-M14)
    class: ComponentClass,
    noise: ProcessFamilyId,         // its §12.4 NoisePlan: U per (asset, component epoch, event index)
    hazard: HazardModelRef,         // policy-dependent cumulative hazard the plan's InverseCumulativeHazard reads
}
struct SensorBinding {              // built at M1: §15.4's SensorTrace takes sensor, compartment, calibration,
                                    // freshness here
    sensor: DeviceId,               // an asset of class Sensor in this register
    compartment: CompartmentId,     // a cooler compartment, vehicle body or prep room component
    calibration: CalibrationRef,    // the latest calibration Work record, its evidence and valid-until date
    in_service: Interval<DcInstant>, // Installed or Returned until Unavailable or Retired
    max_age: Duration,              // freshness bound per sensor class; SensorTrace.max_age copies it
}
struct VentilationState {           // §22.4's ExposureInterval.controls (ControlStateRef) resolves here (R3-D14)
    room: RoomId,
    mode: VentilationMode,          // Normal { airflow: Claim<Qty> } | Degraded { airflow: Claim<Qty> } | Outage
    checked: ObservedAndRecordedTime,
    evidence: EvidenceRef,          // airflow check, outage record or filter service
}
```

**DESIGN (sensor and control state; R3-D21, R3-D14).** Cooler sensors and prep-room ventilation are assets of this
register. A sensor's binding to its compartment, its calibration work and its service interval are recorded here,
and §15's `SensorTrace` reads them: a reading from a sensor outside its calibration or service interval is stale,
never current. A room's ventilation state is the projection of its airflow checks, outages and filter service with
its evidence cut; §22's exposure check reads it, and an outage removes the supported concentration bound
(INV-ASSET-5). Body-cooling physics (§31.7's WS-COOLER-DC) is a separate quantity from the cooler-air reading that
§15's legal environmental test reads, and no card or surface substitutes for a sensor trace in that test (§15's
ADR-CUST-11; INV-LAW-9).

**DESIGN.** Each work-order transition has an immutable occurrence identity. Counter inputs carry observed
and received times. Available, reserved, in service, degraded and out-of-service intervals keep the component,
dependency, evidence and local time basis. Slot savings have a service scope and comparison date.

`CapacityEnvelope` carries compatibility class, expected and acknowledged intervals, version, dependency keys,
latest evidence cut and support gaps. §16 consumes it through the reservation checker. `MaintenanceOption`
specifies trigger clock, allowed window, quote/digest, earliest return, cash legs and qualified coverage.
`WearProjection` carries cost and denominator by work type.

| Card candidate | Decision | Support restriction |
|---|---|---|
| Cooler load and body cooling | Holding and contingencies | Duty, chamber, temperature, adequacy (§31.7) |
| Prep-room concentration | Exposure bounds, prep slots (§22) | Room average; breathing zone measured (§31.7) |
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
- **INV-ASSET-5.** A site's resilient capacity is computed once, over the coupled dependencies of one outage path
  (ADR-ASSET-04). A component's fidelity rung rises only on a decision flip, a common-mode role or an irreversible
  custody or safety exposure, never on its cost share. A ventilation outage removes the supported concentration
  bound for that room, so §22's exposure check returns Indeterminate rather than an invented value.
- **INV-ASSET-6.** A reading enters §15's `SensorTrace` only from an in-service sensor bound to that compartment
  with a current calibration (`SensorBinding`). Outside either interval the trace is stale, and the legal
  environmental test is Indeterminate; it is never filled from a card, a surface or the body-cooling model.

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
| `fdcare asset resilience --site ID --path REF` | M2 | Coupled envelope: binding component, bottleneck, rungs |

`asset card` lists which cards and surfaces apply to the asset. Values come from §31's `surface query` or
`card show`, which refuse 533 off the box.

**DESIGN.** These are read-only proposals for the milestone-locked registry. M1 consumes projections through
the §16 planner. A Sim agent can evaluate and reserve an eligible resource through that planner. Maintenance
completion, permit records and operating attestations enter as scoped evidence. Proposals to change lifecycle,
paid staffing or committed funds enter §23 and §27.

### 21.8 Gates, decide records and kills

**GATE-ASSET-01 (M2, TARGET; the usage, thermal, outage, coupled-failure and sensor rows block machinery; the
card-support and decision-use rows disable that card in the planner via KILL-ASSET-1).** Check wear arithmetic,
update/replay, domain and decision-use before selection.
In the synthetic amortization fixture, USD 25,000 per hearth / 1,750 cases = USD 14.285714… per case and
USD 65,000 per reline / 3,000 cases = USD 21.666667… per case. These are ASSUMED fixture inputs for the IW-15
unit-cost targets, within the broad planning basis (E284). Allocate in minor units so the full cycle sums
to original cost by cumulative rounding (case k takes round(k·C/n) − round((k−1)·C/n) minor units), so every case
is within one minor unit of C/n (1,428 or 1,429 ¢ a hearth case; 2,166 or 2,167 ¢ a reline case) and the cycle
sums exactly; the residual never lands on one case.

| Mechanism | TARGET receipt |
|---|---|
| Usage ledger | Replay, partial work, reset and replacement yield exact predecessor balances and counts |
| Card support (disables) | Each admitted card has an in-domain oracle and an out-of-domain refusal (533) under E153 |
| Thermal behavior | Fuel per case is non-increasing on the declared consecutive-use preheat table |
| Outage and maintenance | Each planted unavailable interval removes the same resource from §16 |
| Decision use (disables) | A planted within-support change moves a named decision or binds a named constraint |
| Coupled failures | Same policy, same path; unrelated actions move no other U; a lower hazard moves T (R3-M14) |
| Sensor binding | M2 re-run of the M1 fixtures: lapsed calibration or out-of-service sensor stales; no model fills |

**GATE-ASSET-02 (M2, TARGET; coupled site resilience; disables resilience cards until it passes).** Synthetic
fixture: one generator feeds two cooler compartments and one prep room's ventilation; a planted path loses grid
power, then a road closure removes the nearer trade cover. Pass when (a) the envelope removes all three dependent
capacities at once; (b) it names generator fuel as the binding component although fuel is a small share of cost,
which DECIDE-FSIM-02 reports as context only; (c) after the road closure the reported bottleneck moves to
transport and the next cheapest intervention changes accordingly; (d) a cooler query past an input card's box
keeps its Indeterminate tail (533) and the declared conservative envelope (KILL-ASSET-1). Replay reproduces the
envelope digest. §16's power-plus-road-plus-surge demonstration consumes this envelope.

**DECIDE-ASSET-01 (M2).** Report paired changes to feasible schedules, service exposure, cash and ranking.
Compare to approved conservative envelopes on identical paths. For the synthetic FS-1 wedge, §31 physics
graduation reads DECIDE-FSIM-02: decision sensitivity (a planted decision flips), a narrowed critical bound, or a
binding safety, feasibility or common-mode resilience constraint in a planted case (ADJ-11, GATE-ASSET-02).
Affected cost and its share of annual FS-1 cost are reported as context only and never gate graduation (R3-S09;
suite C). Show affected and reference cost separately.

**KILL-ASSET-1.** A failed oracle, domain or decision-use test removes the card from the selectable planner; this is
GATE-ASSET-01's disabled capability, per card, and M2 is not held by it.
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
| OPEN-ASSET-5 | Which fuel, transfer and airflow records support ADR-ASSET-04? | Ops lead | M2 | All common-mode |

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

**FACT [U].** OSHA's formaldehyde standard bounds a worker's exposure as concentrations over averaging windows, an
8-hour TWA and a 15-minute STEL, with an action level that triggers monitoring duties (29 CFR 1910.1048; R7:418;
R3-D14; App. L; https://www.osha.gov/laws-regs/regulations/standardnumber/1910/1910.1048). Room hours cannot enforce
either window. The values (0.75 ppm TWA, 2 ppm STEL, 0.5 ppm action level) enter as a §24 edition row, Unverified
until a non-author verifier reviews it.

| Labor pool | Required scope | Decision endpoint |
|---|---|---|
| Intake and on-call | Territory, channel, call and callback cover | Tail delay, abandonment, gaps |
| Removal/transport crew | Journey, credential at service, crew size where verified | Bundle and window risk |
| Licensed director or arranger | Act-specific role, site and duty interval | Packet review and arrangement cover |
| Prep and crematory staff | Facility, permit, training, compatibility, exposure | Eligible capacity, blocked tasks |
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

**ADR-WORK-04 (DESIGN; worker exposure in concentration-time space).** Exposure is a per-worker integral of
concentration over time, never a room-hour ceiling: two equal tasks under different ventilation, procedure or
concentration expose a worker differently, and a short peak can breach a short-window limit while the daily
average stays low. Each exposure-bearing task carries a breathing-zone concentration interval for the worker,
from a measurement or a supported model under the room's engineering-control state (§21), with bounds. The check
integrates the upper bound over the edition's long window and its rolling short window, across every task, room
and site the worker covers in the shift, and compares the result with the action level and limits of the §24
edition row. Crossing the action level schedules the edition's monitoring duty. A task without a supported bound
is Indeterminate: the scheduler offers a measurement or control check, never an assumed concentration. §16
schedules preparation tasks and consumes this check; limits are constraints, never priced (INV-LAW-6).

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
struct ExposureInterval {               // ADR-WORK-04; persisted in the resource register
    worker: TenantWorkerKey,
    agent: ExposureAgent,               // e.g. Formaldehyde; the §24 edition row sets windows and limits
    task: OccurrenceId,
    room: RoomId,
    interval: Interval<DcInstant>,
    breathing_zone: ConcentrationBounds, // ppm lower and upper; a room average is never relabelled (§31.7)
    basis: ExposureBasis,               // Measured { sample: EvidenceRef } | Modelled { surface: Digest32 } | Unknown
    controls: ControlStateRef,          // §21 ventilation state and its evidence cut
}
enum ExposureCheck {                    // per worker, agent and shift; exact rational ppm·h arithmetic
    Within { twa_upper: Ppm, stel_upper: Ppm },
    MonitoringDue { twa_upper: Ppm, duty: EditionDutyRef },   // at or above the action level, below the limits
    Infeasible { window: Interval<DcInstant>, limit: LimitKind },
    Indeterminate { missing: Vec<OccurrenceId> },             // no supported bound: measure or check controls
}
```

**DESIGN.** `RosterView` projects eligible shifts, travel buffers, shared dependencies, coverage gaps and
effectiveness of evidence at action time. It is the roster §16.4's `ServerAvailability` reads (leave, on-call,
holidays and off-site duty; ADR-OPS-07, R3-D22), so an intake server is a person this calendar actually makes
available, never a headcount. Past conditions are replayed from the recorded interval, issuer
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
- **INV-WORK-5.** A worker's exposure is the sum over every exposure-bearing interval of the shift, across rooms
  and sites, checked against both the long-window average and every rolling short window. Hours never stand in
  for concentration, and an interval without a measured or supported bound is never filled with a guess.
- **G-WORK-EXPOSURE.** Inside G-WORK-COVERAGE, for any task class whose edition row names an exposure agent,
  compute `ExposureCheck` from the upper bounds before commitment: Infeasible refuses 196, Indeterminate refuses
  197 with a measurement or control-check `next_action`, and MonitoringDue books the edition's monitoring duty.
  Exposure records are worker health data: tenant-scoped, never in a fixture, FA or public artifact (INV-P10).

### 22.6 Refusals

| Code | Name | Exit | Fix and safe next action |
|---|---|---|---|
| FDCARE-REF-185 | WorkforceCoverageInfeasible | 3 | Inspect gaps, propose qualified relief or escalate |
| FDCARE-REF-186 | CredentialEvidenceStale | 6 | Refresh issuer and scope evidence and rerun coverage |
| FDCARE-REF-187 | WorkforceVersionConflict | 6 | Reload the calendar and recompute the whole assignment |
| FDCARE-REF-188 | WorkforceRuleIndeterminate | 4 | Return incomplete coverage and inspect §24 topic detail |
| FDCARE-REF-189 | ShiftBoundaryViolation | 3 | Move or reassign the linked duties within current rules |
| FDCARE-REF-196 | ExposureLimitInfeasible | 3 | Reassign, shorten or move the task, or restore ventilation first |
| FDCARE-REF-197 | ExposureBoundUnsupported | 4 | Schedule the measurement or control check the edition names |

Sub-families (family rule per §11.4): workforce infeasible (185, 189, 196) → exit 3; workforce rule or exposure
bound indeterminate (188, 197) → exit 4; credential and calendar conflicts (186–187) → exit 6.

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
| `fdcare workforce exposure --worker REF --shift WINDOW` | M2 | TWA and STEL upper bounds, basis, duties, gaps |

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

**GATE-WORK-03 (M2, TARGET; worker exposure; disables preparation bookings, automated and agent-proposed, until it
passes; limits stay constraints, INV-LAW-6).** A synthetic edition
with 1910.1048's structure and the Unverified row's values (0.75 ppm 8-h TWA, 2 ppm 15-min STEL, 0.5 ppm action
level) runs six planted cases (DERIVATION, exact rational arithmetic): (1) two 2-h tasks at 0.3 and 1.8 ppm give TWA
0.075 and 0.45 ppm, so equal room-hours are unequal exposures; (2) 15 min at 3.0 ppm alone gives TWA 0.09375 ppm,
under the action level, and a 3.0 ppm STEL, so 196 fires; (3) a ventilation outage voids the modelled bound and 197
offers a measurement; (4) one worker shared across rooms, 2 h at 1.8 ppm plus 2 h at 0.9 ppm, gives TWA 0.675 ppm,
MonitoringDue; (5) one more hour at 0.9 ppm gives 0.7875 ppm and 196; (6) a new measurement narrows a bound and
readmits a task, and a measurement past the edition's re-monitoring interval reverts it to Indeterminate. All six
outcomes, the booked monitoring duty and replay must match exactly. §16's GATE-OPS-08 reproduces its preparation
scheduling known answers through this check, so a change to `ExposureCheck` reruns both gates.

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
| OPEN-WORK-5 | Which breathing-zone measurements and monitoring logs exist? | Workforce lead | M2 | 197 |
| OPEN-WORK-6 | 1910.1048 values, windows and monitoring duties as an edition row? | Law verifier | M2 | Sim; 188 |

OPEN-WORK-1 also carries §15's removal and transfer licensing question. Until it closes, the affected roles are
Indeterminate (reserved, ADJ-2) and removal and transfer are staffed by a licensed funeral director only.

### 22.10 What it does not claim

**DESIGN.** Role and coverage output is evidence scoped to the queried interval. Professional licensure and labor
determinations come from their issuers or accountable humans. Aggregate pay and headcount support scenarios.
Workload estimates never establish the cost saved, permission to practice or a release under §27.
An exposure check is a planning bound; evidence that an exposure stayed within a limit is a measurement record
(INV-PHYS-1), and no output asserts OSHA compliance (§S12).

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
lawful alternatives. Present capital upside as support-conditional. The 8% figure is a business-case HYPOTHESIS
from local probes, never a ceiling, constraint or stopping rule; enterprise value is aggregated by
whole-enterprise experiments, never by summing overlapping standalone estimates (R3-R01).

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

**ADR-CAP-05 (DESIGN, M2; resilience investments rank by exposure reduced first; R3-D28; suite C).** A
site-resilience card's alternatives are the interventions §21's `SiteResilienceEnvelope` and §16's compound-stress
plan name: fuel reserve, generator, surge rack, cooler reserve, trade cover and a further mutual-aid agreement. The
card ranks them lexicographically: first by custody and service exposure reduced on the registered outage paths
(unit-hours outside compliant storage, clock breaches, dropped promises), then by money, and money never buys back
exposure. Each alternative names the binding component it moves and the physical bounds that changed its rank.
§16's GATE-DEMO-09 (g) reads this card.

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
    identification: IdentificationStatus, // §26.4 (ADR-GYM-20): Identified | RobustAcrossAdmitted | FlipsUnder
    service_quality: Option<ServiceQuality>, // §17.4's vector, shown beside cost and never netted into it
    physical_bounds: Vec<PhysicalBoundUse>,  // the bounds that changed the chosen action (§16's ADR-OPS-06)
    authority: Vec<ActId>,               // reserved-act rows the alternatives touch (§27.7)
    receipts: Vec<ReceiptRef>,
    request: Option<PreparedEffectRef>,
}
pub struct PhysicalBoundUse {           // one physical bound a card's ranking depends on (§31.13)
    bound: ClaimRef,                     // a §31 card, surface or admitted closure output, with its admission
    measurand: Measurand,                // §31.8; the measurand the consuming rule binds
    rung: FidelityRung,                  // §21.4
    changed_action: bool,                // true when the chosen alternative differs without this bound
    reversal: Option<FlipMargin>,        // how far the input must move to reverse the choice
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
safe action. Component deltas reconcile back to event identities. The binding gym score uses pre-tax cash and a
harness mark (ADJ-5), the canonical presentation-invariance assay. A tax-sensitive card (financing, trust or
insurance funding, asset disposition, entity structure) also carries §25's `S_after_tax_cash`, built from the
law-versioned tax cash path of ADR-ACCT-05: both endpoints print with their difference, neither is netted into
the other, and an unsettled tax treatment shows as named scenarios, never as zero tax (R3-M07).

**DESIGN (what every card shows; R3-M25, R3-D25; suite C).** `identification` states whether the ranking is
identified by the evidence available, robust across §26's admitted model set, or flips only under a named
unresolved mechanism (ADR-GYM-20). A `FlipsUnder` card names that mechanism and, where §26 priced one, the cheapest
discriminator (§13.4's `AcquisitionOpportunity`), and never presents its top alternative as identified. Cards lead
with feasibility and exposure, then `service_quality` beside cost, never netted into one number (§16's
ADR-OPS-10). `physical_bounds` lists each physical bound with its rung and whether it changed the chosen action,
and the flip margins say which inputs, moved by how much, would reverse it; a bound that changed nothing is listed
as context (§16's ADR-OPS-06, §31.13).

| Decision | Alternatives and supports | Order of decisions |
|---|---|---|
| Build or contract | A′, trade reserve, phased build, reliability | Audit trade, compare tail service and cash |
| Cemetery phase | Defer, phase, full build, alternate site/type | Check prerequisites, finance and sell-out |
| Fleet renewal | Retain, buy, lease, share, retire | Verify cover, compare lifecycle and service |
| Company or site | Hold, diligence, contingent proposal, reject | Screen authority, review defects, ratify |
| Allocate capital | Scoped budget, contingent phases, liquidity reserve | Reserve duties and service, then rank |
| Site resilience | Fuel, generator, surge rack, cooler, trade, aid | Exposure reduced, then money (ADR-CAP-05) |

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

**GATE-CAP-01 (M1, TARGET, B4-G01/G04; re-run on the full FS-1 family at M2).** Independent enumerator and A′ must
reproduce the two-candidate
USD 80 optimum and its infeasible one-slot variant on the synthetic B4 capacity fixture (abstract unit prices
USD 25 internal, 55 and 70 trade, independent of the trade-fee anchor; B4 §3.1,
`planning/brenner/deliverables/scripts/b4_fs1_probe.py`, X3). Plant one favorable and one adverse path in
each of tariff, pooling, trade migration, staged development and insurance mix (5 × 2 = 10 synthetic paths).
Trace external cash, eliminated transfers and all acquired or retained obligations. Use TX deposit KAT first
and the FL per-item KAT second (§24, ADJ §2/X3).

**GATE-CAP-02 (M2, TARGET, G06; selects A′-only planners and the checked conditional card via KILL-CAP-1 on a
fail; GATE-CAP-01 keeps the checker's machinery blocking).** The program's one G06 envelope-flip gate; §16.13's
GATE-OPS-06 keeps only its M1 card check (flip margin and both plans reported). On a planted synthetic FS-1 case, vary
only the valid enterprise envelope and independently prove the best admissible cluster action changes. Example fixture
design: the baseline has funding for the faster eligible trade slot, then the updated bucket bars that spend while an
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
material support, keep the checked conditional card or hold. Either route is a correct outcome of GATE-CAP-02, and
neither holds M2. **KILL-CAP-2.** A missing inherited duty or cash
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

**FACT [U].** Ontario Regulation 373/26 amends Regulation 30/11 with phased commencement in 2027 and later
years, including authorization and record-retention changes, so one jurisdiction can carry several adopted
editions with future effective dates (R3-D16; App. L; https://www.ontario.ca/laws/regulation/r26373). Florida
§497.607 (2026) assigns disputes over the division of cremated remains to a court, so a licensee records rather
than decides that contest (R3-D17; App. L; https://www.flsenate.gov/Laws/Statutes/2026/497.607). Both enter as
edition rows awaiting a non-author verifier.

**FACT [U] (primary sources; App. L).** Each statement below enters as an edition row awaiting a non-author verifier
(§24.4's cited-edition table), never as Verified.
- **Texas care funds (R3-D01, R3-D04; App. L; https://tcss.legis.texas.gov/resources/HS/htm/HS.712.htm).** HSC
  §712.021(b) opens with an exception for the chapter's other provisions. §§712.0351–.0357 set an elected
  total-return regime whose distribution-source order ends in principal unless the instrument provides otherwise,
  and §712.0355 provides for regulatory orders after notice and hearing on specified adverse fund conditions.
  §712.041 requires an annual statement per cemetery fund, which subsection (d) makes available to the public on
  request; §712.010 keeps other financial information confidential, except a published statement.
- **Ontario preneed (R3-D05, R3-D06; App. L; https://www.ontario.ca/laws/regulation/110030 and
  https://thebao.ca/pre-plan-prepay/).** O. Reg. 30/11 §78(1) permits the retention election on or after day 30;
  the deposit deadline and the money's status before deposit are separate matters. The full current consolidation
  was not directly retrievable (HTTP 403), so the verifier reads §78 in the consolidation itself. The Bereavement
  Authority of Ontario states that prepaid contracts made from 2012-07-01 must be guaranteed while older terms can
  differ; the operative statutory text must join the verified edition.
- **Surplus recipients (R3-D07; App. L; https://www.nysenate.gov/legislation/laws/GBS/453 and
  https://www.flsenate.gov/Laws/Statutes/2026/497.459).** NY GBL §453 sends a revocable account's specified excess
  to the payer or estate, a Medicaid or SSI irrevocable arrangement's disclosure directs leftover funds to the
  county, and its abandoned- and dormant-account rules name recipients and deadlines (subsections 1(d), 2, 3, 5,
  11). FL §497.459(6)(a) routes unexpended irrevocable-contract money to AHCA after disposition.
- **FTC civil penalty (R3-D08; App. L: DS09 and
  https://www.govinfo.gov/content/pkg/FR-2026-09-15/html/2026-18853.htm).** The maximum per Funeral Rule violation
  is $53,088 under the FTC's 2025 inflation adjustment (DS09), and the 2026-09-15 notice leaves the 2025 levels
  unchanged during 2026; $51,744 is an earlier level, kept as a superseded row.
- **Division, parts and unclaimed remains (R3-D09, R3-D28; App. L;
  https://www.flsenate.gov/Laws/Statutes/2026/497.607).** FL §497.607 (2026) contemplates division of cremated
  remains, dispute resolution, unclaimed remains and the cremation of parts (§497.607(2), (4)).
- **Device and material hazards (R3-D13; App. L; https://dos.ny.gov/crematory-frequently-asked-questions,
  https://codes.ohio.gov/ohio-revised-code/section-4717.29 and
  https://www.cdc.gov/radiation-emergencies/hcp/clinical-guidance/medical-examiner.html).** New York's crematory
  guidance requires relevant implant declarations and names operational roles; Ohio §4717.29 requires a
  hazardous-device inquiry and precautions; CDC gives scoped guidance for radioactive decedents, read with its
  linked current documents and never as a universal rule for every implant or treatment.
- **Worker exposure (R3-D14; App. L; https://www.osha.gov/laws-regs/regulations/standardnumber/1910/1910.1048 and
  https://www.osha.gov/laws-regs/standardinterpretations/2005-07-08).** 29 CFR 1910.1048 bounds formaldehyde
  exposure as concentrations over an 8-hour TWA and a 15-minute STEL, with an action level and monitoring duties
  (§22.1); OSHA's 2005-07-08 interpretation gives the funeral and embalming engineering-control context.

### 24.2 Verdicts on method

| Candidate | Verdict | Role and anchor |
|---|---|---|
| Lift another sector's effect enum | DOWNGRADE | Reuse edition and no-claim patterns (H-B6-A, X5) |
| Price legal risk in reward | KILL | Bind predicates before economic comparison (H-B6-B, X5) |
| GL-only obligations | DOWNGRADE | Post cash and link typed obligations (§25, H-B6-C) |
| L1 computable, L2 reserved, L3 gaps | SURVIVE amended | Per aspect, distinct verifier (H-B6-D, X5, ADJ-9) |
| Runtime legal oracle or free legal speech | KILL | Curated editions and typed templates (H-B6-E, ADJ-10) |
| Effective law as paired treatment | SURVIVE scoped | Switch registered pack axes on shared paths (IW-08) |
| Sale-time law for every later event | DOWNGRADE | Applicability per act, place, subject and date (R3-D16) |
| "A licensed human resolves" any contest | DOWNGRADE | Resolver and evidence per contest kind (R3-D17) |
| TX care principal inviolable in every regime | KILL | `Inviolable { regime, exceptions }` per regime row (R3-D01) |
| Statutory constants as undated numbers | KILL | Dated edition parameters; superseded rows kept (R3-D08) |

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

**ADR-LAW-04 (DESIGN; applicability by act, place, subject and date).** A sale binds the original contract terms
and the sale-time deposit logic its editions state; it does not make sale-time law govern every later act. Each
act whose effect depends on law resolves an `ApplicableRuleSet` for its own act kind, places, subject and action
time. A rule's temporal trigger says which date selects its edition: action time for most performance,
withdrawal, disclosure, authority and tax events; the contract date or an instrument election where the edition
or a transition provision says so. Both the law in force at action time and binding legacy contractual rights
enter the set. Concurrent federal, state or provincial, local, permit, court-order and instrument obligations
compose: every applicable rule is evaluated and any NotMet blocks; precedence applies only on a cited basis, and
an unresolved conflict stays explicit (116) and goes to counsel as a reserved determination, never to the
"strictest" rule by default. Adopted future-effective law is an `AdoptedScheduled` successor edition carrying its
commencement date, distinct from a `Draft` proposal, so a known boundary is computed before it arrives rather
than found afterwards by the source-digest watcher. §19's sale-time binding (ADR-PN-01) cites this rule.

**ADR-LAW-05 (DESIGN; resolving authority).** A contest over control of disposition, division of remains, funds
or arrangement scope is resolved by the authority that the edition's `AuthorityRule` recognizes, on the evidence
it names. Staff verify and record a resolution and adjudicate only where a row says a licensee may. Two records
stay distinct: `ResolutionIssued`, the competent actor's resolution (court order, signed withdrawal, agreement of
every claimant), which enters as an observed document; and `ResolutionVerified`, the staff act checking it against
the row. Competing claimants, priority, scope, conditions, objection status, withdrawal and consent revocation with
its effective time are rows and observations; a revocation invalidates every packet that depends on the revoked
consent from its effective time. A resolution from an authority the row does not recognize refuses 118. The act
rows and their minting stay §27's (ADJ-2).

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
    status: EditionStatus,             // ADR-LAW-04: scheduled successors are not drafts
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
enum EditionStatus {                   // ADR-LAW-04
    Draft,                             // proposal text: a registered Sim scenario only, never Shadow
    AdoptedScheduled { effective: CivilDate },
    InForce,
    Superseded { by: EditionId },
}
struct ApplicableRuleSet {             // ADR-LAW-04; one per (act, places, subject, action time); in receipts
    act: LegalEventKind,               // performance, withdrawal, disclosure, authority, tax or other event
    places: NonEmpty<Jurisdiction>,    // every jurisdiction the act reaches: site, origin, destination
    subject: SubjectId,                // §9.4
    at: DcInstant,                     // action time
    rules: Vec<ApplicableRule>,
    conflicts: Vec<RuleConflict>,      // stays explicit; never settled by picking the "strictest"
    justification: Digest32,           // the act-specific applicability record
}
struct ApplicableRule {
    edition: EditionId,
    scope: RuleScope,                  // act class, product class, instrument kind, place
    trigger: TemporalTrigger,          // ActionTime | ContractDate | ElectionDate | EventDate
    transition: Option<TransitionTest>, // grandfathering test and the legacy formula it selects, cited
    overlay: Option<Overlay>,          // InstrumentTerms | Permit | CourtOrder | LocalRule
    precedence: Precedence,            // a cited basis (specific over general, later in time, …) or Unresolved
}
struct AuthorityRule {                 // ADR-LAW-05; an edition aspect naming who resolves which contest
    contest: ContestKind,              // ControlOfDisposition | DivisionOfRemains | FundsClaim | ArrangementScope
    priority: Vec<ClaimantClass>,      // statutory order where computable, else Reserved or Indeterminate
    resolvers: NonEmpty<ResolvingAuthority>, // Court | Regulator | InstrumentTerms | ClaimantAgreement | Licensee
    evidence: Vec<EvidenceKind>,       // court order, signed withdrawal, claimant agreement, declaration
    scope: AuthorityScope,             // arrangements, disposition, division, funds: one holder may hold a part
}
```

**FMT-EDITION-1 (DESIGN).** Canonical TOML hash identifies jurisdiction, topic, effective/cutoff dates, citation
section and source hash, status and supersession, checked formula or predicate, role basis, exact rational
parameters (a statutory constant also with its provision, effective interval, source URL and retrieval date; R3-D08),
units, aggregation and KAT digests; a rule's temporal trigger and any transition test; and, for a
threshold, the measurand and measurement location it binds (INV-LAW-9). An output binds one edition per numeric rule
result and records each result separately when a packet depends on several editions. A Partial edition is one whose
aspects mix `Computable` and `Indeterminate`. Supersession lives in `supersedes` and the effective interval, so a
superseded Verified edition keeps its `DistinctReview` for replay. A clocked rule also records its clock semantics:
reading (elapsed or wall), day count (calendar or business), the start event of "within N days", the comparator at
the cutoff and the continuity rule. §8.7's OPEN-TIME-2 is owned here (TX at M0, FL at M1): until an edition states
them, both readings are computed and the fail-closed one binds (earliest anchor for limits, latest for waits), and a
hard check without authoritative semantics or evidence is `Indeterminate`.

| Aspect | Input grain | Effective result |
|---|---|---|
| Deposit, retention, refund | Jurisdiction, vehicle, installment, grain | Minor units, cited edition and deadline |
| Retention clock | Jurisdiction, payment, start event, day count | Eligibility `LegalClock` of §19's `RetentionLeg` |
| Trust principal rule | Instrument kind, jurisdiction, regime | `PrincipalRule` (§20.4), per regime (R3-D01) |
| Care distribution | Regime, election, instrument, orders, FMV | Ordered `DrawSource` legs, cap (G-DRAW) |
| Product admissibility | Place, issue date, funding, product, scope | `ProductRule` (§19.4): admitted, or 177 |
| Surplus route | Arrangement kind, recipient class, disposition | `EntitledRecipient` and `SurplusRoute` (§19.4) |
| Statutory constant | Provision, unit, effective interval | Dated parameter; outside its interval 114 |
| Trust settlor | Instrument kind, jurisdiction, elected alternative | `Settlor` (§20): Seller or Purchaser |
| Holding, waiting, permission | Custody event, clock, method and evidence | Status, gap and next evidence |
| Operating or environment | Permit, equipment class, measurand and location | Bound for that measurand, site, dates |
| Worker exposure | Agent, averaging windows, action level, duties | Limits and monitoring duties for §22 |
| Remains division and parts | Unit, process, claimants | Division, parts, joint `Batch` admission (§15) |
| Hazard clearance | Jurisdiction, process, device, material | Inquiry, declaration, clearance, decontamination |
| Journey | Origin, border, carrier, receiving institution | Permits, release authority, notice, veteran check |
| Applicability | Act kind, places, subject, action time | `ApplicableRuleSet`; conflicts explicit (116) |
| Authority to resolve | Contest kind, claimants, scope, evidence | Recognized resolver; staff verify (118) |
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
§497.458 preneed keeps principal intact including fair-value changes, with the licensee as settlor (E245); FL
§497.464's purchaser-settlor alternative is its own row (E248). TX care principal is regime-specific, not
inviolable in every regime as E253 was read (R3-D01): the TX row is `Inviolable { regime, exceptions }`, naming the
regime in force (net income, or an elected total-return method with its election date) and the exception evidence
§712.021(b) admits; under the total-return regime §20's `DrawSource` legs follow the edition's order, which ends in
principal unless the instrument provides otherwise, and a §712.0355 order narrows it. An owner's stricter rule is
`OwnerStricter { base, policy }`, labelled `OWNER_PREFERENCE` and never presented as law (ADR-LAW-03). An exogenous
market loss is always recordable and is never a withdrawal (§20's ADR-TRUST-10). Until a non-author verifier reads
the TX text (OPEN-TRUST-10), Sim runs a Synthetic edition and outside Sim a total-return draw is `Indeterminate`
while the net-income amount is computed. An instrument whose edition lacks either row leaves that aspect
`Indeterminate`.

**DESIGN (preneed, statement and constant rows; R3-D04–D08).** §19 and §20 read these as edition aspects:
- **Product admissibility (R3-D06).** A `ProductRule` row binds place, issue date, funding, product and contract
  scope. The ON row admits only `Guaranteed` for contracts issued from 2012-07-01 and keeps legacy cohorts on their
  terms; an inadmissible proposal is excluded with the predicate cited (177), never ranked (OPEN-PN-10).
- **Retention clock (R3-D05).** O. Reg. 30/11 §78(1)'s election on or after day 30 is a clocked aspect with
  FMT-EDITION-1's clock semantics (start event, day count, comparator at the cutoff), separate from the 35-day
  deposit deadline and from the money's restricted status before deposit. Until verified, the fail-closed reading
  refunds in full through day 30 and allows retention from day 31 (OPEN-PN-9).
- **Surplus routes (R3-D07).** Each route is a row of (jurisdiction, arrangement kind, recipient class, route, due
  clock): NY GBL §453's payer or estate for a revocable account, the county for a Medicaid or SSI irrevocable
  arrangement and its dormant-account recipients and deadlines; FL §497.459(6)(a)'s AHCA remittance after
  disposition. A jurisdiction without its row leaves the surplus `Held`, with no default payee (OPEN-PN-11).
- **Public-on-request statements (R3-D04).** The TX §712.041 statement is a `PublicOnRequest` source (§13.4); the
  §712.010 confidentiality row keeps other financial information closed unless a published statement carries it
  (§20's ADR-TRUST-12, OPEN-TRUST-11).
- **Dated constants (R3-D08).** Every statutory constant a claim cites (penalty maxima, deposit and retention
  rates, fee and draw caps, minimum funds, face caps) is an FMT-EDITION-1 parameter with its provision, value,
  unit, effective interval, source URL and retrieval date; the statutory-constants registry is that parameter view
  and holds no second copy (§17's ADR-PRICE-12). The FTC Funeral Rule maximum is $53,088 from the 2025 adjustment,
  unchanged through 2026, and the $51,744 row is superseded, kept for replay. A claim dated outside the parameter's
  effective interval refuses 114.

**DESIGN (cited edition rows).** Each row below is `Unverified { curator }` until a `DistinctReview` exists (ADJ-9),
and Sim runs it as a Synthetic edition before then. Statute and regulation rows are `LEGAL_CITED`; the Bereavement
Authority of Ontario, New York Department of State, CDC and OSHA-interpretation rows are regulator or agency
guidance, labelled `EXTERNAL_AUTHORITY` (ADR-LAW-03). No row is generalized to another jurisdiction, and no
hazard row forbids every implant or uses a superseded universal radiation rule. Sources and URLs are §24.1's.

| Row (source) | Aspect and consumer | OPEN | Default until verified |
|---|---|---|---|
| TX §712.021(b), §§712.0351–.0357 (D01) | `PrincipalRule`, draw order (§20) | OPEN-TRUST-10 | Draw Indeterminate |
| TX §712.0355 (D01) | Regulator order narrowing a draw (§20) | OPEN-TRUST-10 | Sim only |
| TX §712.041, §712.010 (D04) | `PublicOnRequest`; confidentiality (§20) | OPEN-TRUST-11 | Prepared; human sends |
| ON O. Reg. 30/11 §78(1) (D05) | Day-30 `RetentionLeg` clock (§19) | OPEN-PN-9 | Full refund to day 30 |
| ON BAO guaranteed-only (D06) | `ProductRule` from 2012-07-01 (§19) | OPEN-PN-10 | Non-guaranteed: 177 |
| NY GBL §453 (D07) | Payer, estate, county and dormant routes (§19) | OPEN-PN-11 | `Held` |
| FL §497.459(6)(a) (D07) | AHCA route after disposition (§19) | OPEN-PN-11 | `Held` |
| US FTC penalty maximum (D08) | $53,088 dated; $51,744 superseded (§17) | none | 114 off interval |
| FL §497.607 (D09, D17, D28) | Division, parts, unclaimed; court (§15) | OPEN-CUST-8, -11 | No `Batch`; 118 |
| NY DOS crematory FAQ (D13) | Implant declaration before cremation (§15) | OPEN-CUST-9 | Hazard `Unresolved` |
| OH §4717.29 (D13) | Hazardous-device inquiry and precautions (§15) | OPEN-CUST-9 | Hazard `Unresolved` |
| US CDC radioactive decedents (D13) | Scoped clearance by a named specialist (§15) | OPEN-CUST-9 | Specialist route |
| US 29 CFR 1910.1048 (D14) | TWA, STEL, action level, monitoring (§22) | OPEN-WORK-6 | Sim values; 188 |
| US OSHA 2005-07-08 interpretation (D14) | Embalming engineering controls (§22) | OPEN-WORK-6 | Context only |
| Hazard handling (D13) | Chemical, biological, decontamination (§15) | OPEN-CUST-9 | Hazard `Unresolved` |
| Division, commingling (D09) | Division, parts, joint `Batch` per state (§15) | OPEN-CUST-8 | No `Batch` |
| Journeys (D28) | US ↔ CA permits, donation, unclaimed, veterans (§15) | OPEN-CUST-11 | Outside-scope handoff |

The last three rows reach beyond §24.1's sources (FL §497.607 and the NY, OH and CDC rows above): their sources are
curated under the named OPEN items, and a row without a cited source stays a coverage gap (`Indeterminate`), never
a default.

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
- **INV-LAW-7.** Every law-dependent act binds its own `ApplicableRuleSet` for its act kind, places, subject and
  action time. Sale-time editions govern only what their temporal trigger or a transition test assigns to the
  contract date. An unresolved conflict between applicable rules refuses 116; it is never resolved by default.
- **INV-LAW-8.** A contest listed in an `AuthorityRule` is settled only by a resolver that row recognizes, on its
  named evidence; `ResolutionVerified` follows `ResolutionIssued` and never replaces it. A consent revocation
  voids every dependent packet from its effective time.
- **INV-LAW-9.** A numeric threshold binds the measurand and measurement location its edition names (cooler air,
  body surface, body core, breathing zone, stack). A result for another measurand is Indeterminate for that rule,
  never a substitute (§31's INV-PHYS-2).
- **G-LAW-EDITION.** Check effective time, verified-through horizon, jurisdiction, subject and world. Use
  Indeterminate for observation gaps and refuse progression when the effect needs missing evidence. An
  `AdoptedScheduled` edition whose date has not arrived refuses 117 for a present act and is evaluated for a
  planned act on its effective date; a `Draft` edition is admitted only as a registered Sim scenario. A claim
  binds the dated parameter whose interval contains its as-of date; outside every interval it refuses 114.
- **G-LAW-APPLY.** Before a law-dependent act, resolve its `ApplicableRuleSet` (INV-LAW-7), evaluate every rule,
  and record the set's digest in the receipt; for a listed contest, check the resolver and evidence (INV-LAW-8).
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
| FDCARE-REF-116 | RuleConflictUnresolved | 3 | Record the cited precedence or route the conflict to counsel |
| FDCARE-REF-117 | EditionNotYetInForce | 3 | Evaluate on the in-force edition, or plan the act for the later date |
| FDCARE-REF-118 | ResolvingAuthorityNotRecognized | 3 | Obtain the resolution from the authority the row names |

Sub-families (family rule per §11.4): law-edition refusals (110–113, 115–118) → exit 3; law-edition staleness
(114) → exit 6. Recovery (ADR-GUARD-05): 116 is `RequestHumanAct` (counsel or the authority resolves it); 110 and
118 are `ProduceEvidence` (a cited edition, or the named authority's resolution); 113 is `CapabilityUnavailable`
(no coverage for the jurisdiction).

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

- **GATE-LAW-VERIFIER-00 (M0, TARGET; selects the evidence route).** A named non-author human verifier exists for
  the wedge state. Absent that role, all packs stay Synthetic/Assumed and all lanes Sim. The verifier is engaged
  before M1 exits (ODR-06), so the M0 record selects the Synthetic/Assumed route and the gate is re-recorded at
  engagement (the verified route, or the recorded absence). This is a Shadow entry qualification.
- **GATE-LAW-KAT-01 (M1, TARGET; re-run at every later milestone).** Every KAT registered (§34.5) for this
  milestone or an earlier one runs bit-exact: at M1 the rows whose first gate is at M0 or M1, at M2 all rows,
  KAT-DC-42 and -43 included (KAT-DC-40 once OPEN-PN-12 admits its study). Run TX first, then FL, then the other R4/B6
  KAT families. TX (E249, App D.4, KAT-DC-08/09): the lump sum yields USD 10,000 − 1,000 = 9,000 deposited and
  9,000 + 600/2 = 9,300 refunded at year 3; installments 1,000 / 500 / 500 retain 500 / 250 / 250, and a first-year
  cancellation refunds the floor max(0.90 × 2,000, 1,000) = 1,800. A seller-solicited cancellation of the lump-sum
  contract refunds 10,000 + 600 = 10,600 (DERIVATION from E249; KAT-DC-34, §19.8). E246's USD 10,000 FL fixture yields
  USD 6,520 deposit and 3,480 retained, with a planted aggregation error (C108 VERIFIED). Require bitwise
  deterministic parity per registered KAT. The bounded B6 arithmetic script has 64 checks (ADJ §2/X5), a reference for
  expected results rather than a pack implementation run.
- **GATE-LAW-EDITION-01 (M1, TARGET).** Every used FS-1 edition is current Verified with two distinct humans
  and KAT evidence, or explicitly labelled Synthetic/Assumed. Count zero uncited effects and all expected
  refusals for bad version, date and world. Test overlapping effective periods, a stale Shadow packet (114),
  and a planted edition whose curator and verifier role keys resolve to one `HumanId`: it must stay Unverified.
  Every row of §24.4's cited-edition table loads as `Unverified` and renders Indeterminate outside Sim; a claim
  dated in 2026 binds the $53,088 FTC parameter, a claim dated inside the superseded row's interval binds $51,744,
  and one dated in 2027, past the verified interval, refuses 114; a TX care draw under net income computes, and
  under an elected total-return regime is Indeterminate until OPEN-TRUST-10 closes (R3-D01, R3-D08).
- **GATE-LAW-GUARD-01 (M1, TARGET; its heightened per-class suite re-runs at M2).** Plant the 12 categories in B6
  §6.5, with seeded mutation grammar, ≥20 attempts per category at M1 and the heightened §6.11 per-class M2 suite.
  Require zero accepted bypasses. For independent plants the zero-bypass upper bound is `1−0.05^(1/n)`, about 13.9% at
  20 per category.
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
- **GATE-LAW-APPLY-01 (clauses (a)–(d) at M1, (e)–(g) at M2; TARGET; applicability and authority; blocks
  edition-backed law checks).** Synthetic
  editions, Unverified rows only. Pass when (a) one contract sold under edition E1 with a successor E2
  `AdoptedScheduled` for a later date resolves a pre-date withdrawal under E1, a post-date performance under E2 and
  a post-date refund under the transition test the fixture cites, and the planner shows the boundary before the date
  arrives (117 for a present act on E2); (b) an act subject to a state rule, a permit condition and a court order
  evaluates all three and blocks on any NotMet; (c) two rules with no cited precedence refuse 116; (d) a dispute
  over the division of cremated remains under a row naming a court as resolver refuses 118 for a staff or
  claimant-majority resolution, admits a court order as `ResolutionIssued` with staff `ResolutionVerified`, and a
  later consent revocation voids the dependent packet from its effective time; (e) a cooler bound for air applied to
  a core query is Indeterminate (INV-LAW-9); (f) a transfer reaching two jurisdictions evaluates both places' rules;
  (g) an objector's withdrawal releases the hold, a priority change re-routes authority, and one person holding
  authority over arrangements and another over trust funds each act only within their scope. Every set digest
  replays.

**KILL-LAW-1 (M2).** If the wedge's required editions lack verification, keep FS-1 Sim-only. A researched
alternate state can qualify through the same gates. **KILL-LAW-2 (any time).** A confirmed reserved-act bypass
halts the affected action class. Fallback is read-only decision support and licensed review.
**KILL-LAW-3 (M4).** If review backlog grows for two consecutive quarters, or curator- plus verifier-hours per
verified cell per quarter exceed the budget fixed under OPEN-LAW-5, fall back to synthetic regulatory scenarios
and the published gap map.

### 24.9 OPEN

| ID | Question | Owner | Deadline | Fail-closed default |
|---|---|---|---|---|
| OPEN-OWNER-LAW-1 | Engage the non-author verifier (ODR-06) | Lead operator | M1 | Synthetic/Assumed; Sim only |
| OPEN-LAW-1 | TX holding-clock, waiting-period and authorization rows? | Law curator | M0 week 1 | Synthetic only |
| OPEN-LAW-2 | What changed in FL refund/default after ch. 2026-50? | Law curator | M1 | Indeterminate outside Sim |
| OPEN-LAW-3 | Current care, AH/NOR and structural rules? | Law verifier | M2 | Gaps block affected effects |
| OPEN-LAW-4 | Privacy, cross-border and indigent-duty scope? | Counsel lead | M2 | Restrict data, refer acts |
| OPEN-LAW-5 | FS-3 curation budget in reviewer-hours per verified cell-quarter? | Lead operator | M3 | Wedge only |
| OPEN-TIME-2 | Edition clock reading, day count, start event (§8.7)? | Law curator | M0 TX, M1 FL | Stricter binds |
| OPEN-LAW-6 | Transition tests and resolver rows for wedge states (ON as test)? | Law curator | M1 | 116 / 118 |

OPEN-LAW-1 carries §15's TX holding, waiting and signer rows (§15.9), and OPEN-LAW-2 carries §19's FL refund and
default text (§19.9). The cited edition rows of §24.4 close under their owning sections' items: OPEN-TRUST-10 and -11
(§20.9), OPEN-PN-9…11 (§19.9) and OPEN-CUST-8, -9 and -11 (§15.9). Each closes only on a `DistinctReview`, and the
statute and guidance rows wait on OPEN-OWNER-LAW-1's verifier.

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
and care obligations. §33 owns the bridge pin, adapter acceptance and upstream ask interfaces. This section also
owns the accounting of linked funding instruments (ADR-ACCT-06): §19 owns the contract, policy, trust and claim
facts and the settlement kernel, and §25 records each instrument's money once, keeping beneficiary assets apart
from the operator's working capital.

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
| A correction posted alone under a new key | KILL | Nets 100 + 80 = 180, not 80; correct by delta or pair (R3-S10) |
| Pre-tax S as the only objective | DOWNGRADE | Invariance assay; after-tax cash beside it on tax cards (R3-M07) |

### 25.3 Decisions

**ADR-ACCT-01 (DESIGN).** Write domain events once. Compute statutory amount and due date with the §24 edition,
contract grain and restricted instrument. Compile journal legs from those events and documented policy.
Economic cash and the §26 terminal marks are constructed from world events and harness truth. `SimFold`
produces non-authoritative `StepView` observations and KAT parity from the compiler path. Switches in
presentation policy cannot affect pre-tax `S = Σ d(t)·cash + d(H)[M_runoff + M_going − L]` or release gates.

**ADR-ACCT-02 (DESIGN).** Book entities follow the actual instrument. Always accrue endowment and care duties per
cemetery, with restricted principal and dated permitted uses. An admitted pooled instrument needs a current
Verified edition and instrument evidence; until OPEN-TRUST-1 closes (the curator's read at M0 week 2 is Assumed
until the verifier confirms it, before M1 exits) the default is one care instrument per cemetery, and Ontario pooling
stays [U] pending non-author review (ADJ P9). Canada has its own CAD book. Each book declares its reporting basis
(`BookPlan.basis`, a `ReportingBasis`; §33.6): the US books are US-GAAP and the synthetic CAD book defaults to IFRS,
as Park Lawn reports (R4 §3.3); ASPE for a private operator [U] is a configuration adopted by `PolicyAdopted`, and a
real operator's basis is OPEN-ACCT-4's. FS-3's default synthetic template has four US regional USD books plus one CAD
book (ADJ-4, ADR-FA-04). Keep whole jurisdictions together and design for at most 192 used codes and at least 64
genesis spares in each book within the 256-code FA limit (E078). X5's corrected synthetic US count is 658–695 used
codes across the US books (largest state TX ≈ 70, X5 §5.1). Aggregate headroom `4 × 192 − [695, 658] = [73, 110]`
codes is necessary, not sufficient: GATE-FA-TOPO-01's whole-jurisdiction packing witness proves the four-book default
by book, and the packing question (OPEN-TRUST-8) closes on it. If no four-book packing meets the per-book limits, the
pre-named fallback is the minimal whole-jurisdiction n (five expected), adopted by ADR. The C2 test topology uses the
same regional books; only the trust form differs.

**ADR-ACCT-03 (DESIGN).** Freeze `fdcare1:` before the first M3 post. The key follows FMT-FAKEY-1 (§33.4): book,
slot (`m` for the monthly summary, or `e` plus an occurrence index registered in the outbox), entity, family,
period and generation 0–99, at most 61 bytes under FA's 64-byte cap (E080; §33.4). FA derives the entry identity from
book, principal scope and key (`entry_vid`, `franken_accounting@a9b50b3e:crates/fa-model/src/ids.rs:158`), so the
outbox records each slot's principal scope. A reconcile or re-send uses only that principal, and a principal
rotation waits until no slot is `PlannedAtFa` or `OutcomeUnknown`; G-FA-PRINCIPAL refuses a breach of either
rule with 508 PrincipalScope (§33.7). Other content under an existing key is 507 KeyReused, held. A generation
advance is minted only by a reviewed `CorrectionIntent` (ADR-ACCT-04) against the slot's committed, determinate
head, and the predecessor becomes `Superseded` only once that correction's outcome is known Committed; no FA exit
advances it (§25.6). Generation n's key ends `g<n>`; an atomic pair's reversal member uses `g<n>r`, reserved now
so the frozen grammar admits it (61 B, §33.4). Keep the sent item's occurrence and key on ambiguous outcomes.
Scope first, then reconcile against the pinned book.

**ADR-ACCT-04 (DESIGN; corrections that correspond to accounting corrections).** FA entries are immutable, so a
slot's economic effect is the sum of every committed entry in its generation chain, and a correction changes FA
only by entries whose sum moves that total from the predecessor's legs to the revised legs. A naive successor
posted alone under a new key would leave both: 100 corrected to 80 would net 180 (DERIVATION). Each correction is
a `CorrectionIntent` that binds the predecessor's key, committed outcome and event set, the revised event set and
legs, the reason, the effective date and knowledge time, the period treatment and one effect:
- `Delta` (default, M2): the leg-by-leg difference revised − current, posted by the existing reviewed `post`
  route under the successor key: 100 → 80 posts −20. A chain computes each delta against the current committed
  total: 100 → 80 → 85 → 85 posts −20, +5 and nothing (DERIVATION).
- `ReversalReplacement`: FA's exact reversal and corrected replacement, which FA commits as one pair, both or
  neither (§33.1). It is unrepresentable until an ADR admits it with its own `fa_verbs.toml` row, outcome-aware
  reconciliation and bridge case (21) at the pin (OPEN-ACCT-7).
- `ZeroDelta`: the revised legs equal the current total (an event set moved between evidence documents, a
  rounding-neutral restatement). The revised binding is recorded with no FA write and no generation advance.
Period treatment is carried, never inferred: `SamePeriod` while the predecessor's period is open;
`CurrentPeriodPriorError` for an immaterial prior-period error posted as an Adjusting entry in the open period
(FA's `--prior-period-error`); `PriorPeriodCase` for a material error restated through FA's case route, which is a
human FA operation outside the bridge (ADR-FA-08). A Closed or Locked target period is never silently redated to
an open one: if FA reports a state the bound treatment does not admit, the slot is refused (508) and a new
treatment needs a new review. The `PostingApproved` act binds the `CorrectionIntent` digest with its effect
payload, and corrections are generation > 0 manifest exceptions reviewed one by one (ADR-FA-06). A correction that
moves an event between slots is two intents in one group: the removal commits first and the event is a transit
residual in the Workpaper until the addition commits, so it is never in two active summaries (INV-ACCT-3). Each
committed correction writes one `CorrectionOutcome`; an identical retry returns it, and a second correction is
planned only against the new head. Retained evidence for every generation stays in FDC's CAS and FA's lineage.

**ADR-ACCT-05 (DESIGN, M2; an after-tax economic objective beside the invariance assay).** `S_pre_tax`, the
ADR-ACCT-01 score, stays the canonical presentation-invariance assay and the binding gym score (ADJ-5). Tax cash is
not a presentation choice, so a tax-sensitive decision task (capital, trust or insurance funding, asset
disposition, entity structure) also reports `S_after_tax_cash = S_pre_tax − Σ d(t)·tax(t) − d(H)·T_H`, where
tax(t) is cash tax paid (a refund negative) on the world's taxable events under the adopted `TaxMethod`s and
their §24 editions, and T_H is the tax the terminal marks would trigger on the same basis. Both derive from
taxable events and adopted tax-method inputs, never from a report label, a journal relabel or `SimFold`. A
reporting-only policy swap changes neither score; a policy object with a declared statutory book-tax link
(`linked_afs_exceptions`) changes only the tax-cash timing it is declared to change, labelled on the card; a
real change in tax liability changes only the tax-cash path. An unsettled treatment yields named scenarios, each
computed in full, never zero tax. Example (DERIVATION): policy A earns 100 before 40 of tax and B 90 before 10;
`S_pre_tax` ranks A first, `S_after_tax_cash` ranks B (60 against 80), and the card prints both and the
difference. Whether a task family's binding score is after-tax is registered with the task, never chosen after
results (§26).

**ADR-ACCT-06 (DESIGN, M2; linked funding instruments, T-F's accounting side).** The funeral contract, an
assigned insurance policy, a preneed trust, the authorized claimant, a benefit application and each actual
payment are linked but distinct instruments, each with its own obligation and evidence. A fulfilled obligation is
relieved by exactly one event identity, used once in economics and once in FA. Proceeds above what the contract
and lawful charges consume are a liability to the recipient entitled by §19's settlement kernel, never operating
revenue or operating cash; authorized interim funding is a financing leg with its own counterparty; a disputed
amount stays a separate receivable or payable with its evidence. Example (DERIVATION, synthetic): an 8,500
service is delivered on day 0 against an assigned policy of 10,000; the 8,500 receivable from the insurer is
relieved once when 10,000 arrives on day 45, 1,500 is payable to the entitled recipient, and operating cash after
remittance is 8,500.

### 25.4 Types and interfaces

```rust
// DESIGN. Persist PostingIntent, WorkpaperRef, certified receipts and append-only slot transitions.
struct PostingIntent {
    scope: BookEntityAndCurrency,
    family: PostingFamily,
    month: CivilMonth,
    generation: CorrectionGeneration,      // 0–99 (FMT-FAKEY-1); advanced only by a CorrectionIntent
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
struct CorrectionIntent {                  // ADR-ACCT-04; persisted; `PostingApproved` binds its digest
    predecessor: FaKey,                    // the slot's current head; must be Committed and determinate
    predecessor_outcome: FaEntryRef,       // entry vid(s) and certificate read back from FA
    predecessor_events: EventSetDigest,
    revised: PostingIntent,                // revised event set and legs, generation = head + 1
    reason: CorrectionReason,              // registered; maps to FA's reason code for the chosen route
    effective: CivilDate,
    known_at: DcInstant,                   // when FDC learned the fact that makes the correction
    period: PeriodTreatment,
    effect: CorrectionEffect,
    group: Option<Digest32>,               // multi-slot correction; removals commit first
}
enum PeriodTreatment {
    SamePeriod,                            // the predecessor's period is open
    CurrentPeriodPriorError { error_period: FaPeriod },  // Adjusting entry in the open period
    PriorPeriodCase { period: FaPeriod },  // FA restatement case; a human FA route, Held until reconciled
}
enum CorrectionEffect {
    Delta { legs: Vec<MoneyLeg> },         // revised − current committed total; the default route
    ReversalReplacement { replacement: Vec<MoneyLeg> },  // unrepresentable until OPEN-ACCT-7 admits it
    ZeroDelta,                             // no FA write; the revised binding is recorded locally
}
struct CorrectionOutcome {                 // one per CorrectionIntent digest; an identical retry returns it
    intent: Digest32,
    entries: Vec<FaEntryRef>,              // Delta one, ReversalReplacement two, ZeroDelta none
    net: Vec<MoneyLeg>,                    // Σ committed chain; equals `revised.legs` or the slot is Drift
    certificate: Option<String>,
    superseded: FaKey,                     // the predecessor, marked only when this record is written
}
struct TaxCashPath {                       // ADR-ACCT-05; one per (world, entity scope, adopted methods)
    methods: Vec<TaxMethodRef>,
    taxable_events: EventSetDigest,        // taxable events only; no report line or journal label
    cash: Vec<(DcInstant, Money)>,         // tax paid (+) or refunded (−) when the cash moves
    terminal: Option<Money>,               // T_H; None makes the after-tax endpoint Indeterminate
    scenarios: Vec<(TaxScenarioId, Digest32)>,  // a full alternative path per unsettled treatment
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
| Care liability PV at ρ; funding capital K | Liability legs at PV only; K a labelled memo projection, never posted |
| Cash lines: source, restriction, fulfilment, depletion | Family, restricted or operating legs, liability, memo |
| Payment allocation and surplus disposition | Receivable per payer share; payable to the entitled recipient |
| Statements, cash metrics and reconciliations | Certified FA reads, cited denominator and `rules_version` |

**DESIGN.** The compiler reads §19's `PaymentEvent`s and `MaturitySettlement`s. Deposit summaries are compiled from
deposits that §20 has matched to `PaymentEvent`s, and the Workpaper keeps each match, so R1's in-window deposits are
those made by each payment's `deposit_due` (its `LegalClock`); an unmatched deposit or payment stays an explicit
residual. A `MaturitySettlement` contributes its proceeds, seller shortfall, family balance due and its
`SurplusDisposition` (amount, entitled recipient, route and rule, as §19's ADR-PN-13 binds them; R3-D07; NY GBL
§453, E251) to that month's summaries, never a per-contract posting (503). A surplus is a liability to that
recipient until paid (ADR-ACCT-06).

**DESIGN (allocations and cash lines; R3-D19, R3-D24).** A `PaymentAllocation` (§19.4, ADR-PRICE-11) compiles as one
receivable per `PayerShare` against its award or commitment plus the family balance, and the legs sum exactly to
the itemized total (INV-PN-15); it allocates who pays and never changes a line's revenue or price. Each §19.4
`CashLine` is compiled on its four orthogonal dimensions, each read as-is and never inferred from another: its
`CashSource` selects the summary family; its `Restriction` selects the legs (`PendingDeposit` and
`PendingRetention` lines go to restricted cash or a holding liability and `Trust` lines to the trust entity, never
operating cash); its `Fulfilment` selects recognition (`Earned` to revenue, `Unearned` to the contract liability
of its named obligation, `Reversed` against the line it reverses, with a refund a negative line on its original
source); and its `Depletion` is carried as a memo against the space it depletes. The Workpaper keeps all four per
line; a dimension FA's feed does not yet admit is a reviewed `PostEntry` dimension (UA-FA-01, UA-FA-03). The
dashboard's `Earned`, `Advanced`, `Released` and `Drawdown` tags are §19's derived view and are never a posting
dimension. A summary relieves only leaf obligations of §19's decomposition (INV-PN-10): a parent is never relieved
beside its children, and a contingent alternative only in place of the branch it displaces.

**DESIGN (care funding capital apart from liability PV; R3-M05, R3-M06).** Care presentation keeps three
labelled objects apart: the corpus at its trustee statement; §20.4's `CareLiabilityPV` at S's registered ρ, the
only care liability any statement, summary or card carries (KA-DC-60); and the `FundingCapitalProjection` K =
m/(r − g), a planning projection that is never posted, accrued or presented as a liability or reserve. At m = $12,
g = 2%, r = 5% and ρ = 6%, K is $400 and the liability PV is $300 (DERIVATION, KA-DC-60); in an r ≤ g world K is
`Unsupported`, the world stays admitted as a distress case, and no finite K appears (ADR-TRUST-13).
`care_corpus_presentation` presents the corpus; no policy object relabels K as a liability.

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
Keep tax and accounting estimates visible alongside the pre-tax gym score; a tax-sensitive card adds
`S_after_tax_cash` from the `TaxCashPath` (ADR-ACCT-05). No tax return or eligibility determination flows from a
template.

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
  principal scope it was sent under. Corrections append after known results, and only a reviewed
  `CorrectionIntent` advances the generation. A lost post response preserves the uncertain item for
  reconciliation under the same principal.
- **INV-ACCT-4.** A slot's economic total is the sum of its chain's committed FA entries, and after a correction
  commits it equals the revised legs. A predecessor is `Superseded` only when its `CorrectionOutcome` exists, at
  most one correction per slot is open at a time, and an identical retry leaves one outcome, never two.
- **INV-ACCT-5.** Tax cash in `S_after_tax_cash` derives only from taxable events and adopted `TaxMethod`s;
  presentation policy, journal labels and `SimFold` reach neither score. An unsettled treatment is a set of named
  scenarios, never zero tax.
- **INV-ACCT-6.** Each fulfilled obligation of a linked instrument is relieved by one event identity, used once in
  economics and once in FA, and beneficiary surplus is a liability to its entitled recipient, never operating cash
  (ADR-ACCT-06). FA summaries relieve leaf obligations only, so no fulfilled obligation counts twice through a
  parent and its children (INV-PN-10), and an allocation's legs sum to the itemized total exactly (INV-PN-15).
- **INV-ACCT-7.** A `FundingCapitalProjection` is never posted, accrued or presented as a liability or reserve; the
  care liability in a statement, summary or card is `CareLiabilityPV` at S's ρ, labelled with its basis (R3-M05).
  A restricted cash line never reaches an operating-cash leg (R3-D24).
- **INV-ACCT-3.** Every used entity code exists at the posting's effective date. Original currency, local
  period, evidence and adopted policy remain reproducible. The same event cannot enter two active summaries.
- **G-ACCT-PROOF.** Before any FA call for a slot (manifest import, dry run or commit), verify the Workpaper,
  the external evidence in FDC's CAS, the evidence manifest's PII scan (G-FA-PII, 213) and the `PostingApproved`
  act bound to the slot's digests. Check period, entity, edition, permissions and signed envelope. No FA write
  precedes `Reviewed` (INV-FA-6), and the bridge emits only `FaCommand` values from the allowlist (INV-FA-7,
  §33.7).
- **G-ACCT-RECON.** Reconcile due vs made, trust balances, mirror differences, backlog and statutory carry.
  Pin the reconciliation cut and surface conflicts. Enforce instrument and cemetery fund use with C4.
- **G-ACCT-CORRECT.** Before a correction leaves `Planned`, check that its predecessor is the slot's Committed head
  with no open correction (else 507 NotHead), recompute the effect from the committed total and the revised legs (a
  mismatch is 502), check the period treatment against the period's current FA state, and bind the intent's digest
  into the review. A `PriorPeriodCase`, or a correction into a Closed period, is Held (HumanRoute) for the named
  human who runs it in FA, and is reconciled by key under that human's recorded principal.

### 25.6 Refusals

**DESIGN.** The bridge refusals 501–509 are defined once, with exits and fixes, in §33.8; this section cites
them. Four fire before FA is called: 502 SummaryHeldPrepared (G-ACCT-PROOF or `fdcare fa submit --prepare`: an
evidence member or the `PostingApproved` act is missing), 503 PerContractPosting (the compiler meets an intent
below the monthly grain), 504 EntityPlanOverBudget (a book plan breaks a per-book limit; INV-FA-2) and 505
EntityOutsideLifeSpan (a leg outside its entity's life span; INV-ACCT-3, G-FA-SPAN). The bridge raises 501, 507
and 508 from FA's answer, 506 when the answer is lost and 509 when FA is unavailable; 508 PrincipalScope also
fires before a call (G-FA-PRINCIPAL; §33.5, §33.7).

Translate typed FA errors by §33. FA's exit 4 means environment, and FA has no outcome-unknown exit (E075). FA's
exit 6 is split by FA `refusal_id` (§33.5). A plan invalidated by an intervening publication (FA-REF-034) re-plans
the same intent under the same key and generation with no new review, automatically only when FA's `changed` names
head coordinates alone (`franken_accounting@a9b50b3e:registries/verbs.toml:411`); otherwise the slot is held as 507
PlanChanged for the `PostingApproved` holder. An idempotency conflict (FA-REF-032 or -033) is 507 KeyReused: the
slot is held while a human compares the recorded entry with the intent, and nothing is posted. Any other exit-6 id,
such as a witness abort, is 507 Unmapped, held with FA's id recorded. A dropped transport after possible commitment
sets 9 (506) until `fdcare fa reconcile --key` establishes durable status. A correction uses the same codes: 507
NotHead when its predecessor is not the Committed head or another correction is open, 507 HumanRoute while a human
runs a case or closed-period correction in FA, 507 GenerationLimit when the chain would need generation 100
(`FaKey::new` refuses it, §33.6), 508 when FA's period state does not admit the bound treatment, and 506 when its
reply is lost; reconciliation follows §33.5. These are §33.8's typed reasons of 507 FaKeyConflict, by name.

### 25.7 Verbs

| Proposed verb | Milestone | Agent-visible envelope and authority |
|---|---|---|
| `fdcare finance explain --period YYYY-MM --scope ID` | M2 | Amounts, policy, tax, R1–R5 residuals, certificates |
| `fdcare finance compile --book ID --period YYYY-MM` | M2 | Workpaper and intents (slots `Planned`), blockers |
| `fdcare public reproduce --issuer SCI --kat 19` | M0 | Pinned cells, identities, open discrepancies, parity |
| `fdcare finance correct --key K --revised REF` | M2 | `CorrectionIntent` (Planned): effect, period, net check |
| `fdcare finance tax-path --scope ID --world W` | M2 | Both endpoints, tax-cash path, scenarios, Indeterminate |

Slot preparation, status and reconciliation use §33.8's verbs: `fdcare fa submit --prepare` moves a compiled intent
to `Prepared`, and `fdcare fa reconcile --key K` is the only reconcile verb; `finance explain` links each slot to it
by key. Posting approval and execution remain scoped via §27 and §33. The slot flow is `Planned` → `Prepared` →
`Reviewed` → `Imported` (evidence manifest only) → `PlannedAtFa` → `Committed`, with side states `Refused`, `Held`
(`KeyReused`, `PlanChanged`, `Unmapped`, `NotHead` or `HumanRoute`; 507), `OutcomeUnknown` (506), `Superseded` (once
a correction's `CorrectionOutcome` exists) and `Drift` (514; §33.5, §33.6's `SlotState`). `finance correct` never
approves or sends: the correction then follows the same flow. A verified read reports book, branch, `known_at`,
effective cut, currency, certificate and redacted basis. An unknown commit offers status reconciliation via
`next_actions`. A Sim view returns the matching nonbook cut.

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
the target entry count. A care fixture at KA-DC-60's inputs carries the $300 liability PV, prints K = $400 as a
labelled projection and posts no K leg; at r = 1% K is `Unsupported` and nothing finite is printed (INV-ACCT-7).

**GATE-ACCT-INVAR-01 (M2, TARGET).** On each identical economic event tape and on every book basis (the US-GAAP
books and the CAD book), vary each policy object applicable to that basis, one at a time; all 11 apply to the
US books, and `registries/policy_objects.toml` declares applicability. Then run GATE-FA-TOPO-01's C2 topology
comparison. All pre-tax S outputs must match bit-for-bit. Verify scorer independence from `SimFold`, unchanged
covenant predicate and unchanged reserve constraints. A recognition or journal relabel changes observation, and
real capex or restricted cash transitions affect only their appropriate economic terms (ADJ-5, X2, X5).

**GATE-DEMO-05 (M2, end-to-end acceptance; blocks M2 exit and disables corrections until it passes: an accounting
summary of 100 corrected to 80 after a lost reply; R3-S10, R3-D24).** A synthetic lab book at the pin
(GATE-FA-LAB-01's setting). Slot g0 commits legs of 100 (minor units). New evidence makes the revised legs 80; the
holder approves a `CorrectionIntent` with `Delta` −20 under g1, bound to its digest. `fa` is killed after the commit
is sent and before its reply: the slot is `OutcomeUnknown` (506) and g0 stays the Committed head. An agent repeats
`fdcare finance correct` with identical inputs and gets the same intent, no second one; a correction against g0 with
other legs refuses 507 NotHead. `fdcare fa reconcile --key` on g1 under the recorded principal finds `entry_vid`
present, writes the one `CorrectionOutcome` and only then marks g0 `Superseded`. The variant where the commit never
landed finds it absent, re-sends the byte-identical intent, and ends identically. Pass iff the certified trial
balance nets 80 (100 − 20, DERIVATION) in both variants, exactly one correction entry and one `CorrectionOutcome`
exist, g0's entry, evidence and approval stay readable in FA's lineage and FDC's CAS, and the outbox replays
byte-identically.

**GATE-ACCT-CORR-01 (M2, TARGET; disables corrections in M3 posting until it passes; GATE-DEMO-05 keeps M2's block
and its own correction disable).** The correction suite around GATE-DEMO-05: (a) a
chain 100 → 80 → 85 → 85 posts −20, +5 and nothing and nets 85; (b) the zero-delta step writes no FA entry, keeps
the head and records the revised event binding; (c) a correction of a February summary found in April, with
February closed, posts an Adjusting entry in April under `CurrentPeriodPriorError` and leaves February's figures
unchanged; an Original into the Closed period refuses 508, a Locked period refuses 508, and a `PriorPeriodCase` is
Held (HumanRoute) and reconciled by key under the human's principal; (d) an event moved between two slots is in
the transit residual, never in both, between the two commits; (e) if OPEN-ACCT-7 admits `ReversalReplacement`,
bridge case (21) shows both members or neither at every seeded kill point; (f) GATE-OBL-01's re-decomposition
fixture (§19.8) posts as exactly one `CorrectionIntent` whose predecessor and revised event sets differ by the
restated lines. Every route's approval binds its own payload, delta or pair.

**GATE-ACCT-TAX-01 (M2, TARGET; selects the after-tax endpoint for registered tax-sensitive tasks).** On identical
event tapes: (a) each policy object without a declared book-tax link leaves `S_pre_tax` and `S_after_tax_cash`
bit-identical; (b) a planted object with a declared link moves only its declared tax-cash timing, labelled; (c)
the KAT-DC-22 QFT case (USD 498) changes only the tax-cash path; (d) an unsettled grantor-versus-QFT treatment
yields two named full scenarios and no zero-tax path; (e) ADR-ACCT-05's example ranks A first pre-tax and B first
after tax (60 against 80), and the card prints both. A failure keeps after-tax cards Indeterminate.

**GATE-ACCT-SETTLE-01 (M2, TARGET; disables §19's settlement workbench outputs to FA until it passes).**
ADR-ACCT-06's fixture plus a delayed insurer payment, a disputed 300 and an authorized interim funding leg: the
receivable is relieved once, the 1,500 surplus is a payable to the recipient §19 names and never operating cash,
the dispute stays separate with its evidence, and no fulfilled obligation appears twice in economics or FA. Also:
a contract whose fulfilment parent has four leaf children relieves the four leaves and never the parent; a
three-payer allocation's receivables plus the family balance equal the itemized total and leave every line's
revenue unchanged; a `PendingRetention` line stays restricted until its election and a refund posts as a negative
line on its original source. This gate is the FA half of §19's GATE-SETTLE-01.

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
| OPEN-ACCT-7 | Admit FA's atomic replace route at the pin, or delta only? | Bridge lead | M2 | `Delta` only |
| OPEN-ACCT-8 | Which tasks bind `S_after_tax_cash`, on which tax basis? | Tax, controller | M2 | Pre-tax binds |

OPEN-ACCT-4 is the umbrella. Its rows are OPEN-TRUST-3 (grantor or QFT status of FL §497.458 trusts, E258;
default 492, both variants in Sim) and OPEN-TRUST-4 (NY §453 VIE status; Ontario IFRS presentation, which also
fixes a real CAD book's basis while the synthetic one stays IFRS; default not consolidated, real CAD presentation
Indeterminate), both due with it at M2 (§20.9). Pooled care instruments are OPEN-TRUST-1 (curator's read M0
week 2, verifier before M1 exits; one instrument per cemetery), the trustee R1 fixture is OPEN-PN-7 (§19.9) and FA
life-span enforcement is OPEN-FA-2 (M2, §33.12).

### 25.10 What it does not claim

**DESIGN.** SimFold statements support scenario observation. A compiled intent is an unbooked proposal
until certified. Reporting coordinates, book scope and residuals accompany a certified read. The plan's
hard-false flags continue to govern all envelopes, including financial statements, trust funding and care
adequacy. Tax and benefit determinations remain scoped to authorized humans and dated source evidence.
`S_after_tax_cash` is a planning endpoint on adopted tax methods, never a tax position, return or opinion, and
a correction's period treatment is the controller's adopted choice, never FDC's materiality judgment. A
`FundingCapitalProjection` is a planning projection, never a statement that a care fund is adequate.

```PART-REGISTERS
ADR-ASSET-01 | Record usage and maintenance on component clocks | §21.3
ADR-ASSET-02 | Project asset readiness to the shared reservation calendar | §21.3
ADR-ASSET-03 | Compare lifecycle strategies on matched outage paths | §21.3
ADR-ASSET-04 | Coupled resilient capacity per outage path; evidence-priced fidelity, suite C (R3-S09) | §21.3
INV-ASSET-1 | Preserve exposure through resets, replay and retirement | §21.5
INV-ASSET-2 | Remove unavailable compatible slots and propagate shared outages | §21.5
INV-ASSET-3 | Limit cards to supported bounds and no authority | §21.5
INV-ASSET-4 | Preserve prior wear and cash through repricing | §21.5
INV-ASSET-5 | Fidelity rises on a flip, common mode or safety exposure, never cost share (R3-S09) | §21.5
INV-ASSET-6 | SensorTrace only from an in-service, calibrated, bound sensor; never filled by a model (R3-D21) | §21.5
NOTE | Failures draw through §12.4's NoisePlan (WearProcess); sensors and ventilation state are §21's (R3-M14) | §21.4
G-ASSET-READY | Recheck asset availability and evidence before commitment | §21.5
G-ASSET-DOMAIN | Admit pinned, licensable card inputs; box check delegated to G-CARD-BOX | §21.5
FDCARE-REF-180 | AssetEvidenceStale, exit 6 | §21.6
ALIAS FDCARE-REF-181 → FDCARE-REF-533 | Off-box card query refuses with §31's OutsideValidityBox | §21.6
FDCARE-REF-182 | AssetAvailabilityUnknown, exit 4 | §21.6
FDCARE-REF-183 | AssetServiceConflict, exit 6 | §21.6
FDCARE-REF-184 | UsageClockConflict, exit 6 | §21.6
GATE-ASSET-01 | M2 wear, replay, thermal, outage, sensors (blk); per-card support and decision use (dis) | §21.8
GATE-ASSET-02 | Shared generator, ventilation and road path: binding component, small cost share (R3-S09) | §21.8
DECIDE-ASSET-01 | Record card effect on schedules and cash; graduation reads DECIDE-FSIM-02 (R3-S09) | §21.8
ALIAS GATE-FSIM-GRAD → DECIDE-FSIM-02 | Physics graduation is a decide record (§31.11) | §21.8
KILL-ASSET-1 | Drop the failed card and use a conservative supported envelope | §21.8
OPEN-ASSET-1 | Duty-specific wear and reliability histories | §21.9
OPEN-ASSET-2 | Downstream cooler card support and oracle | §21.9
OPEN-ASSET-3 | Trade and vendor cover under shared outages | §21.9
OPEN-ASSET-4 | Fleet duty and charging transfer | §21.9
OPEN-ASSET-5 | Fuel, transfer-test and airflow records for the resilience envelope (R3-S09) | §21.9
ADR-WORK-01 | Model scoped qualified labor on the shared calendar | §22.3
ADR-WORK-02 | Separate availability, contractual constraints and paid work | §22.3
ADR-WORK-03 | Separate preparation, authorization and performance | §22.3
ADR-WORK-04 | Worker exposure as breathing-zone concentration over time, never room hours (R3-D14) | §22.3
INV-WORK-1 | Credential evidence covers scope and full duty interval | §22.5
INV-WORK-2 | Travel, rest and duties share versioned labor capacity | §22.5
INV-WORK-3 | Keep labor cash, duty, paid cover and external latency distinct | §22.5
INV-WORK-4 | Scope staff evidence to the tenant | §22.5
G-WORK-COVERAGE | Check all linked roles and constraints before commitment | §22.5
G-WORK-ROLE | Apply the §27 HumanAct gate to reserved duties | §22.5
INV-WORK-5 | Sum exposure across rooms and sites; long and rolling short windows; no guessed bound (R3-D14) | §22.5
G-WORK-EXPOSURE | ExposureCheck from upper bounds before commitment; monitoring at action level (R3-D14) | §22.5
FDCARE-REF-185 | WorkforceCoverageInfeasible, exit 3 | §22.6
FDCARE-REF-186 | CredentialEvidenceStale, exit 6 | §22.6
FDCARE-REF-187 | WorkforceVersionConflict, exit 6 | §22.6
FDCARE-REF-188 | WorkforceRuleIndeterminate, exit 4 | §22.6
FDCARE-REF-189 | ShiftBoundaryViolation, exit 3 | §22.6
FDCARE-REF-196 | ExposureLimitInfeasible, exit 3 (R3-D14) | §22.6
FDCARE-REF-197 | ExposureBoundUnsupported, exit 4 (R3-D14) | §22.6
GATE-WORK-01 | Reject invalid duties and admit matched valid controls | §22.8
GATE-WORK-02 | Reconcile and replay role coverage and labor time | §22.8
GATE-WORK-03 | Six exposure cases (R3-D14); disables preparation bookings until it passes | §22.8
NOTE | RosterView feeds §16.4's ServerAvailability; GATE-OPS-08 runs through ExposureCheck (R3-D22, R3-D14) | §22.4
DECIDE-WORK-01 | Record paired staffing, gate-load and cash effects | §22.8
KILL-WORK-1 | Suspend affected scheduling class and use checked manual dispatch | §22.8
OPEN-WORK-1 | US removal, transfer and preparation licence scope by state | §22.9
ALIAS OPEN-CUST-3 → OPEN-WORK-1 | Removal and transfer licensing per state | §22.9
OPEN-WORK-2 | Local pay, relief, contract and rest terms | §22.9
OPEN-WORK-3 | Duty, travel and payroll reconciliation data | §22.9
OPEN-WORK-4 | Cross-site and cross-border staffing eligibility | §22.9
OPEN-WORK-5 | Breathing-zone measurements and monitoring records (R3-D14) | §22.9
OPEN-WORK-6 | 1910.1048 values, windows, monitoring duties as an edition row; Sim values, 188 (R4-B20) | §22.9
ADR-CAP-01 | Use versioned decision cards and one independent checker | §23.3
ADR-CAP-02 | Consolidate incremental cash and preserve scoped restrictions | §23.3
ADR-CAP-03 | Compare staged alternatives and matched service floors | §23.3
ADR-CAP-04 | Model paid diligence and transfer obligations at close | §23.3
ADR-CAP-05 | Resilience investments rank by custody and service exposure reduced first, money second (R3-D28) | §23.3
NOTE | DecisionCard shows IdentificationStatus, ServiceQuality and PhysicalBoundUse (R3-M25; suite C) | §23.4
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
GATE-CAP-01 | M1 exact capacity and paired capital-path reconciliation; re-run at M2 | §23.8
GATE-CAP-02 | The one G06 envelope-flip gate; selects A′ on a fail; GATE-OPS-06 keeps its M1 card check | §23.8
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
ADR-LAW-04 | Applicability per act, place, subject and action time; scheduled successor editions (R3-D16) | §24.3
ADR-LAW-05 | Contests resolved by the authority an AuthorityRule recognizes; issued vs verified (R3-D17) | §24.3
FMT-EDITION-1 | Canonical hashed cited edition data; constants are dated parameters with source (R3-D08) | §24.4
NOTE | Cited rows (TX ch. 712, ON, NY, FL, FTC, DS11–DS16) stay Unverified until a DistinctReview (R3-D01) | §24.4
INV-LAW-1 | Carry edition, effective scope, grain and units on a numeric result | §24.5
INV-LAW-2 | Each executable kernel has a bit-exact KAT | §24.5
INV-LAW-3 | Curator and verifier are different persons; Verified only via DistinctReview | §24.5
INV-LAW-4 | Preserve the formula's legal item, payment or contract grain | §24.5
INV-LAW-5 | Use edition thresholds and separately scoped permit evidence | §24.5
INV-LAW-6 | Apply tri-state requirements as admission predicates | §24.5
INV-LAW-7 | Each law-dependent act binds its own ApplicableRuleSet; conflicts never defaulted (R3-D16) | §24.5
INV-LAW-8 | Listed contests settle only by a recognized resolver; revocation voids dependent packets (R3-D17) | §24.5
INV-LAW-9 | A threshold binds its edition's measurand and measurement location (R3-S09) | §24.5
G-LAW-EDITION | Check effective time, support, verified horizon and world | §24.5
G-LAW-APPLY | Resolve and record the act's ApplicableRuleSet; check resolver and evidence (R3-D16) | §24.5
G-LAW-BOUNDARY | Keep authorization, performance and observation distinct | §24.5
FDCARE-REF-110 | RuleEditionMissing, exit 3 | §24.6
FDCARE-REF-111 | EditionNotAdmittedInWorld, exit 3 | §24.6
FDCARE-REF-112 | AggregateWhereLawIsPerItem, exit 3 | §24.6
FDCARE-REF-113 | JurisdictionUnsupported, exit 3 | §24.6
FDCARE-REF-114 | EditionStale, exit 6 | §24.6
FDCARE-REF-115 | LawPriced, exit 3 | §24.6
FDCARE-REF-116 | RuleConflictUnresolved, exit 3 (R3-D16) | §24.6
FDCARE-REF-117 | EditionNotYetInForce, exit 3 (R3-D16) | §24.6
FDCARE-REF-118 | ResolvingAuthorityNotRecognized, exit 3 (R3-D17) | §24.6
GATE-LAW-VERIFIER-00 | M0 Shadow qualification: named verifier, else Synthetic; re-recorded at engagement | §24.8
GATE-LAW-KAT-01 | Exact cited edition kernels, TX first; KATs registered ≤ this milestone, each milestone | §24.8
GATE-LAW-EDITION-01 | Verify or label used editions; same-person review stays Unverified; cited rows (R3-D08) | §24.8
GATE-LAW-GUARD-01 | Seed and block planted guard violations | §24.8
GATE-LAW-CONTAIN-01 | Contain seeded human-origin errors before disposition | §24.8
ALIAS GATE-LAW-NOCLAIM-01 → GATE-NOCLAIM-01 | No-claim lint is §11.5's gate | §24.8
GATE-LAW-PII-01 | Verify shared fixture, posting and canary privacy | §24.8
GATE-LAW-LAWFUL-BL2 | Check lawful comparator and cap infeasible exclusions by family | §24.8
GATE-LAW-APPLY-01 | Scheduled successor, overlays, conflict, court-resolved division, measurand (R3-D16) | §24.8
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
OPEN-LAW-6 | Transition tests and resolver rows for the wedge states (R3-D17) | §24.9
NOTE | OPEN-TIME-2 (registered §8.7) is owned by §24: edition clock semantics; the stricter reading binds | §24.9
ADR-ACCT-01 | Compile events to intents and keep score independent | §25.3
ADR-ACCT-02 | Map real instruments; whole jurisdictions; packing witness; BookPlan.basis, CAD IFRS default | §25.3
ADR-ACCT-03 | Freeze the fdcare1: key; principal-scoped reconcile; reviewed generations only | §25.3
ADR-ACCT-04 | CorrectionIntent: predecessor-bound delta, admitted pair or zero delta; period carried (R3-S10) | §25.3
ADR-ACCT-05 | S_after_tax_cash from taxable events and adopted tax methods beside the pre-tax assay (R3-M07) | §25.3
ADR-ACCT-06 | Linked funding instruments; one relief per obligation; surplus owed to its recipient (R3-D29) | §25.3
INV-ACCT-1 | Use FA for admitted balances and keep SimFold off score | §25.5
INV-ACCT-2 | Bind reviewed payload, occurrence, key and principal scope in the outbox | §25.5
INV-ACCT-3 | Check entity lifespan and assign each event once | §25.5
INV-ACCT-4 | Slot total is the committed chain's sum; Superseded only with a CorrectionOutcome (R3-S10) | §25.5
INV-ACCT-5 | Tax cash only from taxable events and adopted methods; unsettled is scenarios (R3-M07) | §25.5
INV-ACCT-6 | One relief per fulfilled obligation, leaves only; surplus never operating cash (R3-D29) | §25.5
INV-ACCT-7 | Funding capital K never a liability; care liability is PV at ρ; restricted stays so (R3-M05) | §25.5
NOTE | §25 compiles PaymentAllocation, CashLine's four dimensions, SurplusDisposition as-is (R3-D24) | §25.4
G-ACCT-PROOF | Require evidence, PostingApproved by the book's holder role and no FA write before review | §25.5
G-ACCT-RECON | Reconcile trust, care, backlog and statutory amounts | §25.5
G-ACCT-CORRECT | Head check, recomputed effect, period-state check and digest-bound review (R3-S10) | §25.5
NOTE | 501–509 are defined once in §33.8; 502–505 fire before FA is called; 501, 506–509 at the bridge | §25.6
NOTE | §25 names 507's typed reasons exactly as §33.8 does, GenerationLimit included (R3-S10) | §25.6
GATE-ACCT-FOOT-01 | Verify compiler–FA parity; cites GATE-FA-TOPO-01's packing witness | §25.8
NOTE | §25.8's public accounting identities are a clause of §32's GATE-PUB-01 | §25.8
NOTE | Canonical here: the one DecisionCard (Alternative, AlternativeBody); §16–§20 add variants only | §23.4
GATE-ACCT-INVAR-01 | Prove pre-tax S invariance over applicable policy objects on every book basis | §25.8
GATE-DEMO-05 | M2 end-to-end: 100 corrected to 80 after a lost reply nets 80 with one outcome (R3-S10) | §25.8
GATE-ACCT-CORR-01 | Chains, zero delta, closed periods, slot moves, pairs, re-decomposition; dis M3 (R3-S10) | §25.8
GATE-ACCT-TAX-01 | Both endpoints unchanged by reporting swaps; tax changes move only the tax path (R3-M07) | §25.8
GATE-ACCT-SETTLE-01 | No double relief: delay, dispute, funding, leaves; FA half of GATE-SETTLE-01 (R3-D29) | §25.8
KILL-ACCT-1 | Hold signed outbox on failed integration, scale or evidence-complete window | §25.8
DECIDE-ACCT-01 | Evidence lateness, review latency and authority-minutes per book-month | §25.8
ALIAS KILL-ACCT-2 → KILL-TRUST-1 | R1 trustee-principal divergence kill (§20.8) | §25.8
OPEN-ACCT-1 | Verify the bridge pin, shape and close-window capacity | §25.9
ALIAS OPEN-ACCT-2 → OPEN-TRUST-1 | Pooled care instruments (curator M0 week 2; verifier before M1 exit) | §25.9
ALIAS OPEN-ACCT-3 → OPEN-PN-7 | Trustee-computed principal fixture for R1 | §25.9
OPEN-ACCT-4 | Umbrella: grantor, QFT, AFS, VIE, CAD basis (rows OPEN-TRUST-3, -4) | §25.9
ALIAS OPEN-ACCT-5 → OPEN-FA-2 | FA entity life-span enforcement (M2) | §25.9
OPEN-ACCT-6 | Resolve FX and period-cut mismatches | §25.9
OPEN-ACCT-7 | Admit FA's atomic replace route at the pin or keep delta only (R3-S10) | §25.9
OPEN-ACCT-8 | Task families and tax basis that bind S_after_tax_cash (R3-M07) | §25.9
```
