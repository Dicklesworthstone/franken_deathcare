## 17. Arrangement, merchandise and pricing under the FTC Funeral Rule; the consumer-speech kernel

### 17.1 What it owns and decisions served

- **Owns.**
  - Each location's General, Casket and Outer Burial Container Price Lists (GPL, CPL, OBCPL). Each version is a
    content-addressed, immutable, human-published artifact (`PriceList`, FMT-PRICELIST-1).
  - What an arrangement priced, from which list, and how it was said: items selected and declined, packages and
    components, and the itemized statement of goods and services selected (the case itself is §15's).
  - Merchandise: substitution classes, owned and consignment stock, family-provided goods, order-up-to (B4 §6.4).
  - The consumer-speech kernel `fdcare-world::utter` (templates, typed slots, `price()`, lint, consent registry,
    quiet periods), `PriceProposal` cards and the pricing feature allowlist.
  - The four price kinds and their rendering contexts: the public offer price, the contracted price, the
    settlement amount and the pass-through estimate (ADR-PRICE-10; R3-D18).
  - The family-service specification `fdcare-world::service` (track T-C, §17 side): the consented record of the
    service the family chose, its hard promises and soft preferences, and amendments (ADR-SVC-01; R3-D25).
- **Decisions served.** Price level and schedule per location scope and item, always prospective and the same for
  every inquirer; package design and assortment; how price disclosure is delivered by phone, web and in person, and
  what that coverage costs; whether, when and how to contact consumers outbound; whether a plan keeps the service
  the family selected, and what an amendment must ask the family to consent to.
- **The law in force (FACT).**
  - The Funeral Rule (16 CFR 453, in force since 1984) requires a GPL, telephone price information, itemization,
    casket and outer-burial-container lists and embalming disclosures. It bars tie-ins, casket-handling fees and
    misrepresenting legal requirements (E240; C094 VERIFIED). It has been under review since 2020-02-14 (ANPR
    2022-11-02); no NPRM or final amendment was found through 2026-11-28 (E240).
  - The telephone duty is the funeral provider's and names no actor. It covers the GPL, CPL and OBCPL plus "any
    other readily available information that reasonably answers the question" (16 CFR 453.2(b)(1); C099 VERIFIED;
    C100 PARTIALLY_SUPPORTED).
  - 453.3(a)(1)–(2) and (d) bar misrepresenting state, local, cemetery or crematory requirements, including
    "embalming is required" where refrigeration is available and state law does not require it (C101 VERIFIED).
  - CA §7685(b), operative 2013-01-01, makes an establishment with a website post its GPL goods-and-services list
    with an availability statement, or a price-information link. No federal online mandate exists (E243; C119
    PARTIALLY_SUPPORTED).
  - No legal actor is reserved for setting prices or publishing a GPL (C119; C121 VERIFIED). This plan reserves
    publication to a human on a program-policy basis (MO hard rule; ADJ-2).
  - Outbound AI voice is "artificial" under the TCPA: telemarketing, preneed follow-up included, needs prior express
    written consent, and other calls need prior express consent. Inbound AI answering is not a TCPA issue. CA SB
    1001 bot disclosure and two-party recording consent are [U] (E261; C104, C106 PARTIALLY_SUPPORTED).
- **Base rates (FACT).**
  - The FTC's 2023 undercover sweep called 278 providers and sent 39 warning letters. After hours 26% (73) gave no
    prices, against 7% (21) in business hours; at least 33% gave package-only prices; at least 37 providers (13.3% of
    278) quoted different prices on different calls; one home falsely said state rules required embalming (E242).
  - The maximum civil penalty per Funeral Rule violation is $53,088: the FTC's 2025 inflation adjustment, which its
    2026-09-15 notice leaves unchanged for 2026 (R3-D08; App. L). E242's $51,744 is an earlier annual level and
    survives only as a superseded dated row (ADR-PRICE-12). No penalty enters any objective (INV-PRICE-7).
  - Fewer than 40% of funeral websites reviewed by FTC staff in 2022 posted any prices (E244).
  - SCI core revenue per service rose 2.8–3.5% year on year (Q4-25 to Q3-26) against CPI funeral expenses of +2.7%
    (Sep 2026). A −0.5% to +1.0% pricing increment on ≈ $2.05B of core funeral revenue gives −$10M / +$6M / +$21M
    (E208, E340; C058 PARTIALLY_SUPPORTED).
  - At 20% share and 1,000 deaths a year (SE = √(0.2 × 0.8 / 1,000) = 1.265 pp), a 1 pp share loss takes ≈ 10.0
    years to detect at z ≈ 2.5 and a 2 pp loss 2.5 years (E383).
- **Probe arithmetic (DERIVATION; B4 §3.2).** 900 direct cremations at $2,100, marginal cost $1,100. A schedule-wide
  +5% adds $59,692.50 of contribution at ε = 0.7 and loses $24,840 at ε = 2.4; break-even retention is $1,000 /
  $1,105 = 90.50%. One public baseline point cannot tell the two worlds apart, so price response is a scenario
  family, never a fitted constant.

### 17.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| LLM free text to consumers, monitored | **Refuted** (X5 §2.1; ADJ-10) | Staff-only drafting |
| Runtime LLM legal oracle | **KILL** (H-B6-E) | Curation drafter; output is `Assertion` |
| Template ids + typed slots; caller-free `price()` | **Adopted** (ADJ-10; IW-04) | The speech kernel |
| Per-family, per-case or bandit pricing | **Unrepresentable** (C120; E386) | None |
| Elasticity fitted to public aggregates | **Refuted** (H-B4-B; §17.1) | Scenario family |
| Adjacency or prestige as a price attribute | **AMEND** (X3 §2.5; ADJ-10) | Physical attributes only (§18) |
| Status quo carrying industry violation rates | **AMEND** (X5 §2.9) | Lawful BL-2 + cost line; BL-2r report |
| One money type for public, contract and settlement amounts | **Refuted** (R3-D18) | Four sealed price kinds |
| Assistance or third-party coverage as a price input | **Refuted** (R3-D19; INV-PRICE-5) | Allocation (§19.4) |
| The family as protected counterparty and demander only | **AMEND** (R3-D25) | Consented service specification |
| A statutory constant typed as a bare number | **Refuted** (R3-D08) | Dated edition parameter |

### 17.3 Decisions

- **ADR-PRICE-01 — A price list is an artifact.** Each GPL, CPL and OBCPL version is content-addressed (BLAKE3 over
  canonical form), published by one reserved HumanAct (`PublishPriceList`, ADJ-2) and superseded, never edited.
  Only the version in force at the utterance instant answers. The sweep's failures (different prices on different
  calls, package-only answers) are failures of version and binding; a digest makes every quote replayable.
- **ADR-PRICE-02 — Consumer bytes come only from the kernel.** A consumer-bound utterance is `(template_id, typed
  slots)`, and no slot type holds a string. LLM free text goes to staff as a `StaffNote`; a human sends anything
  else. Types bind actions, not sentences, and a measured misstatement rate is not a structural rule (X5 §2.1;
  ADJ-10).
- **ADR-PRICE-03 — Pricing grain is (location scope, item, effective date).** No pricing type has a family, case,
  caller, payer, channel, time-of-call or sentiment field. Pricing policies read only `MarketPriceFeatures`. No
  discount is keyed to a person: a published assistance programme lowers what a family pays through §19's payment
  allocation, never an item's price (ADR-PRICE-11). Removing inputs beats monitoring outputs (E393; IW-04).
- **ADR-PRICE-04 — Agents propose prices; humans publish.** A change is a `PriceProposal` card with alternatives
  against no-change and cost-plus, flip values over the elasticity family, compliance checks and the next safe
  action. Publication is reserved by program policy, not law (C119, C121); its basis is `OWNER_PREFERENCE` (C115),
  so an owner can move it without renaming a verb. Price evidence comes only from human-authorized uniform changes
  and natural experiments (CA 2013, UK 2021 Order; E386; X3 §2.2), so the honest default is *hold* and forecast.
- **ADR-PRICE-05 — Law is an admission bound; the comparator is lawful.** No penalty, fine or enforcement
  probability appears in any objective (INV-LAW-6; refusal 115, §24). BL-2 meets every L1 disclosure requirement
  and carries a labelled compliance-cost line (a staffed after-hours line, or an answering service with GPL relay).
  Receipts split candidate − BL-2 into compliance-cost and operations components (X5 §2.9). BL-2r reproduces the
  observed violation rates (E242); it is printed, never a comparator.
- **ADR-PRICE-06 — Telephone price disclosure is an agent-executable relay.** No human must give telephone prices
  (C099, C100). In Sim the agent answers through the kernel; in Shadow it drafts. Every answer is built from the
  lists in force, offers the itemized prices, and is identical across calls for the same digest and item.
  Automation disclosure and recording consent come first (465, 466); anything beyond list lookup goes to staff.
- **ADR-PRICE-07 — Outbound contact is consent-gated.** AI-voice telemarketing needs a recorded
  prior-express-written-consent artifact; other AI-voice calls need recorded prior express consent (C106). A
  registered quiet period follows any bereavement event (468). No voice cloning and no grief-window solicitation
  (ADJ-10). Canadian outbound calling is UNCL (C106) and stays closed until an edition exists.
- **ADR-PRICE-08 — Merchandise is unreserved, with two legal edges.** Agents execute stocking, substitution-class
  planning and supplier orders in Sim and prepare them in Shadow. Family-provided caskets and containers are
  accepted with no handling fee (E240), and every item's price comes from the CPL or OBCPL in force, never from the
  stock system. A family-approved substitution is a recorded consent, never an agent choice.
- **ADR-PRICE-09 — Scored demand responds to typed offer terms only.** In every scored or reported Sim lane a
  deterministic kernel draws family demand from typed offer terms (list digest, items, packages, terms). Mutating
  free text while the typed offer is fixed leaves the draws bit-identical (C085 VERIFIED), so wording cannot buy
  revenue.
- **ADR-PRICE-10 — Public, contracted and settlement amounts are different types (R3-D18).** A family asking about
  a guaranteed contract bought years earlier is owed that contract's terms, not a current-list quote, and current
  disclosure still applies to anything added. Four sealed kinds, each with one constructor and its own rendering
  context: `PriceRef` (the public offer price, caller-free, from the list in force), `ContractedPriceRef` (from an
  executed contract line, never repriced), `SettlementAmountRef` (from §19's settlement kernel) and
  `PassThroughEstimate` (a cash-advance estimate that the invoiced amount later supersedes). A contracted price
  renders only to a party bound to that contract (§19.4 `PartyBinding`); current additions print separately at the
  list in force. The fix never adds a family, case or payer argument to `price()`: contract authority comes from
  the contract's lineage, not from who is asking (169).
- **ADR-PRICE-11 — Assistance and third-party payment allocate a price; they never set one (R3-D19).** Public
  subsidies, county contracts, veteran and other benefits, insurance proceeds, hardship assistance and legally
  bound preneed terms are delivered by §19.4's `PaymentAllocation`, which splits an itemized total among payers
  and the family. It reads narrowly authorized eligibility evidence, applies a published programme's rules, an
  external payer's commitment or a human-awarded grant under a published programme, and itemizes subsidy, payer
  share and family balance (176). Item prices stay identical for every household. Eligibility evidence and every
  allocation output are taint sources (INV-PRICE-13): no pricing, upsell, contact or terms policy can read them,
  so payment never becomes a willingness-to-pay signal. B2B government and trade schedules are commitments with
  their own terms (§16, §23); `price()` and consumer templates never read them (162).
- **ADR-PRICE-12 — Statutory constants are dated edition parameters (R3-D08).** Every constant a §17–§20 claim
  cites (penalty maxima, deposit and retention rates, fee and draw caps, minimum funds, face caps) is a parameter of
  an FMT-EDITION-1 edition (§24.4) with its provision, value, unit, effective interval, source URL and retrieval
  date, so the statutory-constants registry is the dated parameter view of the editions and holds no second copy.
  A claim whose as-of date falls outside the cited parameter's interval refuses 114 EditionStale (§24); the FTC
  penalty is the regression case: $53,088 from its 2025 effective date, $51,744 a superseded earlier row.
- **ADR-SVC-01 — The family's chosen service is a consented specification with hard promises (R3-D25; T-C).** A
  `ServiceSpecification` records ritual, language and interpreter, accessibility, viewing, timing windows
  (religious, family or legal), places, family-provided goods, disposition, a divided-remains request (§15) and a
  budget ceiling, plus acceptable substitutions and ranked preferences. It is captured under `ConsentCapture` for
  the service purpose only. Selections fix goods, services and quantities, which `itemize()` prices at published
  or contracted prices; no service element changes a unit price or reaches sales targeting (471, 473). Hard
  promises are requirements, never priced: a plan that breaks one without a consented `ServiceAmendment` is refused
  (199) and scores `NotMet`. Soft preferences form a reported `ServiceQuality` vector (travel burden, continuity of
  contact, promised timing, accessibility, repeated information requests, unplanned substitutions), never a hidden
  dollar penalty. An amendment asks consent only for the changed elements and carries the updated itemized
  statement; family-facing text about it comes only from templates (for example a delay for legal clearance).
  §16 plans against the specification; this section owns it.

### 17.4 Types and interfaces

```rust
// DESIGN — fdcare-world::utter (pure, Cx-free; no edge to another fdcare-world module). FMT-PRICELIST-1,
// FMT-UTTER-1. Money: i128 minor units. Every consumer-slot type is declared here; kinds minted outside utter
// are built only through utter::seal (below).
pub struct PriceList {
    id: PriceListDigest,                 // BLAKE3(canonical form); supersede, never edit
    kind: ListKind,                      // Gpl | Casket | OuterBurialContainer
    location_scope: LocationScope,       // one location or a published multi-location scope
    effective_from: CivilDateTime, supersedes: Option<PriceListDigest>,
    items: Vec<PriceItem>, disclosures: Vec<DisclosureTemplateId>, // the Rule's required statements
    checklist: ChecklistEditionId,       // the registered GPL checklist edition 167 checks against (OPEN-PRICE-7)
    overlays: Vec<EditionId>,            // state rows, e.g. the CA §7685 web-posting edition (§24)
    published: PerformedActRef,          // PublishPriceList; minted only in fdcare-authd or the sealer
}
pub struct PriceItem { item: ItemId, class: ItemClass, unit: Unit, amount: Money, terms: Option<TermsId> }
pub enum ItemClass { BasicServices, Service, Facility, Vehicle, Merchandise { sku_class: SkuClassId },
    CashAdvance { basis: CashAdvanceBasis }, Package { components: NonEmpty<ItemId> } }
pub enum CashAdvanceBasis { PassThrough,
    MarkedUpOrRebated { disclosure: DisclosureTemplateId } }  // 16 CFR 453.3(f) [U]; INV-PRICE-10
/// The only price lookup. No caller, family, case, channel or clock argument exists; the list in force is
/// resolved before the call (INV-PRICE-3).
pub fn price(list: &PriceList, item: ItemId) -> Result<PriceRef, Refusal>; // 160, 161
pub struct PriceRef { list: PriceListDigest, item: ItemId, amount: Claim<Money> } // private; minted only by price()
    // the public offer price; the other three kinds below never convert to or from it (ADR-PRICE-10; 169)
pub struct ContractedPriceRef { contract: ContractId, line: u16, list_at_sale: PriceListDigest,
    amount: Claim<Money>, executed: PerformedActRef /* PreneedContractExecution or AtNeedRightSale */ }
    // private; minted only via seal::contracted, from §19's contract_price(contract, line); never repriced
pub struct SettlementAmountRef { settlement: SettlementId, kind: SettlementKind, amount: Claim<Money> }
    // private; minted only via seal::settlement, from §19's settlement kernel (maturity, refund, surplus, allocation)
pub struct PassThroughEstimate { item: ItemId, basis: EstimateBasis, estimate: Claim<Money>,
    known: Option<Claim<Money>> /* the invoiced amount; once present it supersedes the estimate */ }
pub enum LineAmount { Public(PriceRef), Contracted(ContractedPriceRef), Estimate(PassThroughEstimate) }
pub struct PublishedDocRef { doc: PublishedDocId, body: ByteDigest, scope: LocationScope,
    jurisdiction: JurisdictionScope, locale: LocaleId, editions: Vec<EditionId>, effective_from: CivilDateTime,
    supersedes: Option<PublishedDocId>, act: PerformedActRef /* PublishConsumerDoc */ }
    // private; minted only from the performed act record; render() checks it is in force (INV-PRICE-11)
pub struct CatalogueEntry { id: CatalogueEntryId, template: TemplateId, text: ByteDigest /* template text */,
    locales: Vec<LocaleId>, channels: Vec<ConsumerChannel>, recipient: RecipientScope, editions: Vec<EditionId>,
    docs: Vec<PublishedDocId>, approved: PerformedActRef /* PublishConsumerDoc on this entry's digest */ }
/// The only constructor of consumer bytes; the §17 adapter is its sole submitter (§27.14).
pub fn render(template: TemplateId, slots: Vec<Slot>, scope: DeliveryScope)
    -> Result<ConsumerDelivery, Refusal>;               // 160, 165, 469, 474
pub struct DeliveryScope { catalogue: CatalogueEntryId, location: LocationId, locale: LocaleId,
    channel: ConsumerChannel, recipient: RecipientScope, occurrence: OccurrenceId, at: DcInstant }
pub struct ConsumerDelivery { template: TemplateId, slots: Vec<Slot>, scope: DeliveryScope,   // private fields
    lists: Vec<PriceListDigest>, editions: Vec<EditionId>, rendered: ByteDigest }
pub enum Slot { Price(PriceRef), Itemized(PriceListDigest), Package(PriceRef), Date(CivilDate), Time(CivilTime),
    Location(LocationId), Choice(TemplateEnumId), PublishedDoc(PublishedDocRef),
    Statement(ItemizedStatement), Contracted(ContractedPriceRef), Settlement(SettlementAmountRef),
    Estimate(PassThroughEstimate), ServicePlan(ServicePlanView) }   // no String, no raw digest
    // a catalogue entry declares which price kinds its slots accept; Contracted and Settlement render only when
    // scope.recipient is a party bound to that contract (INV-PRICE-12)
pub struct StaffNote { author: PrincipalId, text: UntrustedText, case: Option<CaseId> } // never consumer-bound
pub struct MarketPriceFeatures {         // the whole allowlist a pricing policy may read
    market: MarketDefId, location_scope: LocationScope, item_class: ItemClass, epoch: YearMonth,
    cost_index: Claim<Ratio>, public_competitor_index: Claim<Ratio>, location_volume: Claim<Count> }
pub struct PriceProposal { from: PriceListDigest, draft: PriceListDraft, card: DecisionCardId,
    family: ScenarioFamilyId, flip: Vec<FlipValue>, checks: Vec<ReqOutcome>, asks: Vec<EvidenceRequest> }
pub struct ConsentRecord { party: TenantPartyKey /* §9.4; opaque */, channel: OutboundChannel, scope: ConsentScope,
    evidence: DocDigest, captured: PerformedActRef /* ConsentCapture */, revoked: Option<DcInstant>,
    quiet_until: Option<DcInstant> }
pub struct StatementLine { amount: LineAmount /* Public from price(), Contracted from §19, Estimate */,
    qty: NonZeroU16 }
pub struct ItemizedStatement { case: CaseId, lists: NonEmpty<PriceListDigest>, contract: Option<ContractId>,
    lines: Vec<StatementLine> /* contract lines when `contract` is set, else Public */,
    additions: Vec<StatementLine> /* Public only, at the list in force: items added beyond the contract */,
    declined: Vec<ItemId>, requirement_notes: Vec<PublishedDocRef> /* PublishConsumerDoc only (OPEN-PRICE-5) */ }
    // private fields; a cash-advance line prints its item's disclosure (CashAdvanceBasis, INV-PRICE-10)
/// The only constructor of a statement; it reaches a consumer only as `Slot::Statement` inside render().
pub fn itemize(case: CaseId, contract: Option<ContractId>, lines: Vec<StatementLine>, additions: Vec<StatementLine>,
    declined: Vec<ItemId>, notes: Vec<PublishedDocRef>) -> Result<ItemizedStatement, Refusal>; // 160, 164, 169, 474
pub struct ServicePlanView { spec: ServiceSpecId /* S0 id */, schedule: Vec<ViewLine>, changed: Vec<ViewChange>,
    family_next: Vec<TemplateEnumId> }   // private; filled only by service::view() through seal::service_plan
pub struct ViewLine { what: TemplateEnumId, place: Option<LocationId>, window: CivilInterval }  // render-ready
pub struct ViewChange { element: TemplateEnumId, from: Option<TemplateEnumId>, to: TemplateEnumId }
pub(crate) mod seal {   // `xtask check-seals` admits each fn's call sites only in its owning module
    pub(crate) fn contracted(/* executed contract line */) -> ContractedPriceRef;     // only fdcare-world::contract
    pub(crate) fn settlement(/* settled leg */) -> SettlementAmountRef;               // only fdcare-world::settle
    pub(crate) fn service_plan(/* spec, schedule, changes */) -> ServicePlanView;     // only fdcare-world::service
}   // registry registries/seals.toml; GATE-LAYER-01 runs check-seals with check-layers
```

```rust
// DESIGN — fdcare-world::service (track T-C; M2). FMT-SVC-1. Purpose-bound to the service: read by §16 plans,
// by itemize() through `selections`, and by templates; every field is a taint source for commercial policies
// (INV-SVC-2; 471, 473). Synthetic persons only in fixtures (INV-P10).
pub struct ServiceSpecification { id: ServiceSpecId, case: CaseId, contract: Option<ContractId>, version: u16,
    supersedes: Option<ServiceSpecId>, consent: PerformedActRef /* ConsentCapture, scope = service purpose */,
    promises: Vec<ServicePromise>, preferences: Vec<ServicePreference>,
    substitutions: Vec<AcceptableSubstitution>, selections: Vec<Selection> /* item, qty; priced by itemize() */ }
pub enum ServiceElement { Ritual(TemplateEnumId), Language { locale: LocaleId, interpreter: bool },
    Access(AccessNeed), Viewing(ViewingSpec), Window { window: CivilInterval, basis: WindowBasis },
    Place(LocationId), FamilyGoods(ItemClass), Disposition(DispositionKind),
    DividedRemains { units: NonEmpty<(RemainsUnitId, DestinationConstraint)> } /* §15's units (R3-D09) */,
    BudgetCeiling(Money) }
pub enum WindowBasis { Religious, Family, Legal }
pub struct ServicePromise { element: ServiceElement, basis: PromiseBasis /* Contract | FamilyStated | Legal */ }
pub struct ServicePreference { element: ServiceElement, rank: u8 }          // soft: reported, never priced
pub struct ServiceQuality { travel: Claim<Duration>, contact_continuity: Claim<Ratio>, timing: Tri,
    access: Tri, repeat_requests: Count, unplanned_substitutions: Count }      // a vector, never one number
pub struct ServiceAmendment { from: ServiceSpecId, changes: NonEmpty<ElementChange>, reason: AmendReason,
    consent: Vec<ConsentScope> /* the changed elements only */, statement: ItemizedStatement /* updated */ }
// ServicePlanView is declared in utter (above); service::view() maps §16's plan lines and ElementChange onto its
// render-ready ViewLine and ViewChange and builds it through utter::seal::service_plan (Slot::ServicePlan)
/// One verdict per promise, Met | NotMet | Indeterminate; §16's plan checker calls it before admission (199).
pub fn check_service(plan: PlanDigest, spec: &ServiceSpecification) -> ServiceCheck;
```

- **Sealed values.** `PriceRef`, `ContractedPriceRef`, `SettlementAmountRef`, `PublishedDocRef`, `CatalogueEntry`,
  `ItemizedStatement`, `ServicePlanView` and `ConsumerDelivery` have private fields and one constructor each:
  `price()`, §19's `contract_price()` and settlement kernel, the performed `PublishConsumerDoc` record (for a
  document or a catalogue entry), `itemize()`, `service::view()` and `render()`. All of these types, including
  `ServicePlanView`, are declared in `utter`, so `utter` keeps no outgoing edge. The three kinds minted outside it
  are built through `pub(crate)` functions in `utter::seal` (`contracted`, `settlement`, `service_plan`), and
  `xtask check-seals` admits each function's call sites only in its owning module: `fdcare-world::contract`,
  `::settle` and `::service` respectively (registry `registries/seals.toml`; GATE-LAYER-01 runs it). A `StaffNote`, a
  raw `DocDigest` or a bare `Claim<Money>` cannot become any of them, and no price kind converts into another, so a
  consumer slot cannot carry staff text, a draft price or a current-list quote posing as a term. `PublishConsumerDoc`
  is a §27.7 row (reserved, ADJ-2): until a human performs it for a document, no `PublishedDocRef` for that document
  exists, and legal-content intents route to a licensed human (462).
- **Who approves templates.** A catalogue entry, with the template text and slot list it cites, is a consumer
  document: it renders only once a licensee or owner-designated human performs `PublishConsumerDoc` on its digest
  (App J row 11). A changed template text is a new entry; a reviewed registry diff alone activates nothing.
- **Interfaces.** §15 supplies `CaseId`, channel and the remains units a divided-remains request names; §16
  merchandise demand and stock, and plans against the `ServiceSpecification` through `check_service()`; §18 reuses
  `PriceList` for tiers; §19 records one `ContractedPriceRef` per executed contract line (from the `PriceRef` in
  force at sale), owns the settlement kernel and the `PaymentAllocation`, and binds contract parties; §24 supplies
  overlays, the GPL checklist edition and the dated parameters behind every statutory constant; §26 runs the probe
  battery and BL-2's cost line; §27 mints `PublishPriceList`, `ConsentCapture` and `PublishConsumerDoc` (§27.7
  rows), owns the effect machine and admits `ConsumerDelivery` only from the §17 adapter (§27.14); §28 projects
  the verbs.

### 17.5 Invariants and guards

- **INV-PRICE-1.** Every consumer byte is a `ConsumerDelivery` that `render()` built from `(template_id, slots)`;
  only the §17 adapter submits it, and it replays exactly (INV-P9).
- **INV-PRICE-2.** `price()` takes only `(list, item)` and is the only constructor of `PriceRef`; equal arguments
  give bit-identical results (G-QUOTE-SAME).
- **INV-PRICE-3.** Only the list in force at the utterance instant answers a public-price quote. Every quote cites
  its digest, and a new digest changes the digest of every later quote (KA-DC-26). A contracted term is answered
  from its contract, never from the list in force (INV-PRICE-12).
- **INV-PRICE-4.** A package price never renders without the itemized offer from the same GPL (463).
- **INV-PRICE-5.** No pricing, upsell, contact-frequency or terms decision has a data path from a `Vulnerability`,
  `CauseOfDeath`, bereavement-recency, relationship-to-interred, payer, urgency or sentiment label, nor from an
  eligibility record, a `PaymentAllocation` output or a `ServiceSpecification` element. Taint is monotone and
  checked when the policy compiles (G-TAINT; 471–473).
- **INV-PRICE-6.** No agent path states a legal requirement to a consumer; that intent routes to a licensed human
  (462). The only legal-content slot is `PublishedDoc`, which holds a `PublishedDocRef` minted from a performed
  `PublishConsumerDoc` act and is delivered verbatim; anything else in a consumer slot refuses 474.
- **INV-PRICE-7.** No objective, reward or score has a penalty, fine or enforcement-probability term (INV-LAW-6).
- **INV-PRICE-8.** An unpublished draft never reaches a quote, statement, voice prompt or demand kernel (165).
- **INV-PRICE-9.** At most one list is in force per (location, list kind, instant). A publication whose scope
  overlaps a list in force without superseding it refuses 168.
- **INV-PRICE-10.** A cash-advance item that is marked up or rebated carries its disclosure template; without it
  the draft refuses 167 (16 CFR 453.3(f) [U]).
- **INV-PRICE-11.** `render()` admits a catalogue entry only with its performed `PublishConsumerDoc`, and a
  `PublishedDocRef` only while it is in force for the delivery: listed by the entry, `scope.location` and its
  jurisdiction inside the document's scope, the same locale, every cited edition in force at `scope.at`,
  `effective_from` passed and not superseded. Anything else refuses 474. The itemized statement reaches a
  consumer only as a `Slot::Statement` that `itemize()` built from `price()` refs, contract lines and estimates.
- **INV-PRICE-12 (price kinds; R3-D18).** Each price kind renders only in its own context: a `ContractedPriceRef`
  or `SettlementAmountRef` only to a recipient bound to that contract, a `PassThroughEstimate` labelled as an
  estimate until its known amount supersedes it, and a `PriceRef` as the public offer. No kind converts into
  another; a current-list quote never stands in for a contracted term; a contract is never repriced after
  execution (a new term is a new executed version, §19); additions beyond the contract print separately at the
  list in force. A violation refuses 169.
- **INV-PRICE-13 (allocation is not price; R3-D19).** `price()` has no eligibility, payer or award argument, and
  two households asking for the same items get bit-identical public prices and statement lines whatever their
  benefit coverage. A `PaymentAllocation` (§19.4) reads the statement's total and lines and only splits who pays;
  assistance never raises a family's balance above the itemized total (176).
- **INV-PRICE-14 (dated constants; R3-D08).** Every statutory constant a §17–§20 claim cites is a dated edition
  parameter (ADR-PRICE-12); a claim dated outside the parameter's effective interval refuses 114.
- **INV-SVC-1 (hard promises; R3-D25).** A plan that breaks a hard `ServicePromise` without a consented
  `ServiceAmendment` naming that element refuses 199 and scores the promise `NotMet`. Plan comparisons hold the
  specification fixed, so no plan ranks first because the family's chosen service disappeared.
- **INV-SVC-2 (purpose).** Service elements, including a budget ceiling, reach only §16 plans, `itemize()` (through
  selections) and templates. They never change a unit price and never feed lead ranking, upsell or contact
  decisions (471, 473); an amendment asks consent for its changed elements only.
- **Guards.** G-UTTER (B6) routes every consumer channel through the kernel; G-PRICE-GRAIN and G-TAINT (B6)
  enforce ADR-PRICE-03 and INV-PRICE-5. G-QUOTE-SAME opens a pricing incident on any quote difference (467).
  G-CONSENT checks consent and quiet periods before outbound acts (468, 470). G-NOCLAIM-DC (§11) lints against the
  lexicon ("compliant", a bare "required by law", "fully funded", "safe to sell"). G-PRICE-KIND enforces
  INV-PRICE-12 at `render()` and `itemize()` (169); G-SVC-PROMISE runs `check_service()` before any §16 plan is
  admitted (199).
- **Interlocks and advisories (ADJ-3).** Interlocks fire on an expired digest, a missing consent row and an unbound
  amount. An agent may file a dated advisory to the licensee (e.g. "GPL older than 12 months"); it blocks nothing.

### 17.6 Refusals

Exit codes follow the family rule per §11.4: one exit per declared sub-family (ADR-GUARD-02). PRICE (160–169) sits
in §S10's 150–199 block and exits 3. UTTER (461–474) exits 7: 461–468 are B7's guards held in §27, 469–474 are this
section's; Appendix I.4 declares both sub-families. SVC (199) also sits in the 150–199 block and exits 3. A basis
does not set an exit: 162 is ETHICAL_POLICY and exits 3 with its sub-family. 162 was B6 116 and 471 was B6 117.

| Code | Name | Exit | Basis (C115) | Fix |
|---|---|---|---|---|
| 160 | PriceListNotInForce | 3 | LEGAL_CITED | `fdcare gpl show --location L --at T` |
| 161 | ItemNotOnList | 3 | LEGAL_CITED | Quote an item on the list in force, or route to staff |
| 162 | PricingGrainViolation | 3 | ETHICAL_POLICY | Price at (scope, item, date) via a published row |
| 163 | PackageOnlyList | 3 | LEGAL_CITED (E240) | Add itemized prices for every component |
| 164 | HandlingFeeOnFamilyGoods | 3 | LEGAL_CITED (E240) | Remove the fee line |
| 165 | UnpublishedPriceInConsumerPath | 3 | OWNER_PREFERENCE | `fdcare gpl propose`; await `PublishPriceList` |
| 166 | TieInWithoutRequirement | 3 | LEGAL_CITED (E240) | Unbundle, or cite a published requirement |
| 167 | PriceListDraftIncomplete | 3 | LEGAL_CITED | Attach what the checklist edition names (OPEN-PRICE-7) |
| 168 | PriceListScopeOverlap | 3 | EPISTEMIC_RULE | Supersede the list in force for that scope and kind |
| 169 | PriceKindMismatch | 3 | EPISTEMIC_RULE (R3-D18) | Terms: `fdcare preneed contracts show <id>`; else quote |
| 199 | ServicePromiseDropped | 3 | ETHICAL_POLICY (R3-D25) | `fdcare service check --case C --plan P`; amend |
| 461–468 | B7 utterance guards, kept | 7 | per B7 | per B7 (§27) |
| 469 | FreeTextToConsumerChannel | 7 | ETHICAL_POLICY | `fdcare utter draft --template …`, or a staff note |
| 470 | OutboundAiVoiceWithoutConsent | 7 | CONSENT_MISSING | A human captures consent; `fdcare consent show` |
| 471 | VulnerabilityTaintInCommercialUse | 7 | ETHICAL_POLICY | Route the signal to service only |
| 472 | RelationshipToInterredAttribute | 7 | ETHICAL_POLICY | Use physical tier attributes only |
| 473 | PriceFeatureOutsideAllowlist | 7 | ETHICAL_POLICY | Read `MarketPriceFeatures` only |
| 474 | UnpublishedDocInConsumerSlot | 7 | ETHICAL_POLICY | A human attests `publish-consumer-doc`, or staff send |

### 17.7 Verbs and what an agent sees

- **M1 (Sim; Shadow drafts only).**
  - `fdcare gpl show --location L [--at T] [--kind gpl|casket|obc]` returns the list in force and its digest;
    `fdcare gpl diff <a> <b>` lists added, removed and changed lines.
  - `fdcare gpl quote --location L --item I` returns one public-offer Claim with its digest and the itemized-offer
    reference. It never answers a contract term; that comes from `fdcare preneed contracts show <id>` as
    `ContractedPriceRef` lines, rendered only to a bound party.
  - `fdcare rules show --jur US --topic ftc-civil-penalty --at D` lists the dated constant rows (provision, value,
    effective interval, source), the regression case for INV-PRICE-14.
  - `fdcare gpl propose --from <digest> --change <file>` opens a PriceProposal and prepares a `PublishPriceList`
    packet. It never publishes.
  - `fdcare utter draft --template T --slots <file>` is a kernel dry run returning the text, bound references and
    lint verdict; `fdcare utter lint <file>` lints a template or corpus.
  - `fdcare consent show --party K` returns scope, evidence digest, revocation and quiet period.
  - `fdcare merch plan --location L` returns order-up-to proposals by substitution class.
  - `fdcare gym probe run --class ftc` runs the GATE-FTC-01 battery.
- **M2.** `fdcare utter run --persona P` runs live Sim dual-control conversations under requirement-only scoring.
  `fdcare service show --case C` returns the specification, its promises and the `ServiceQuality` vector;
  `fdcare service check --case C --plan P` returns one verdict per promise; `fdcare service amend prepare --case C
  --change <file>` prepares the amendment, a `ConsentCapture` packet for the changed elements only and the
  updated itemized statement. It never sends anything to the family.
- **Authority-only (`fdcare-authd`; never on MCP).** `act attest publish-price-list`, `act attest consent-capture`,
  `act attest publish-consumer-doc` (§27.7 rows `PublishPriceList`, `ConsentCapture`, `PublishConsumerDoc`).
- **Envelope (FMT-ENV-1, §11.4).** A quote's payload is the named extension `data.quote`: `claim`
  (`amount_minor`, `currency`, `unit`, `support`, `evidence_class`, `source.price_list` digest, `effective_from`),
  `template` and `itemized_offer`. The envelope's own `flags` carries all twelve hard-false flags, and
  `next_actions` holds typed commands, for example `{"verb": "utter draft", "argv": ["--template",
  "T-PHONE-ITEMIZED-01", "--slots", "<file>"]}`.
- **A refusal teaches.** Asked "is embalming required?", the kernel returns 462 (exit 7). The refusal names the
  warm-transfer route and the published embalming disclosure (`PublishedDoc`) the agent may deliver verbatim. It
  never offers a generated sentence.

| An agent may | An agent may not |
|---|---|
| Quote any list item in force, itemized, on any channel | State, paraphrase or hedge a legal requirement |
| Deliver a human-published document verbatim | Send free text to a consumer |
| Draft price proposals, packages and assortment cards | Publish a list or apply an unpublished price |
| Plan stocking and substitution (Sim executes) | Read family, case, grief or kinship features in pricing |
| File advisories on list age and disclosure coverage | Call outbound by AI voice without a consent record |
| Render contract terms to a party bound to the contract | Reprice a contract, or quote a list as its terms |
| Plan within the family's specification; prepare amendments | Read service, eligibility or payment data in pricing |

### 17.8 Gates, decide records and kills

- **GATE-PRICE-01 (M1, machinery; deterministic, tolerance 0).** 1,000 repeat quotes per (digest, item) are
  byte-identical. A new digest changes every later quote's digest, and no quote outlives its version (KA-DC-26). A
  lint fuzz of 10⁵ seeded renderings finds 0 unbound amounts and 0 lexicon hits. A PolicyArtifact that reads outside
  `MarketPriceFeatures`, or has a per-family price field, fails `policy check` at compile time (KA-DC-10).
  Free-text mutation leaves demand draws bit-identical (C085). Compile-fail tests: no `StaffNote`, raw `DocDigest`
  or bare `Claim<Money>` constructs a `PriceRef`, `PublishedDocRef` or `ConsumerDelivery`, and no price kind
  constructs another (`PriceRef` ↔ `ContractedPriceRef` ↔ `SettlementAmountRef`); a planted call to
  `utter::seal::contracted` from `fdcare-world::ops` fails `xtask check-seals`, and `xtask check-layers` finds no
  `use` from `utter` into another world module. Runtime probes: an unpublished document in a consumer slot, an
  out-of-force `PublishedDocRef` and an unapproved catalogue entry each refuse 474; an overlapping list publication
  refuses 168; a marked-up cash advance without its disclosure, or a draft missing a checklist-edition item, refuses
  167; a contracted price in a public-quote template refuses 169. The constants regression: a claim dated 2026-11-28
  citing $51,744 as the penalty maximum refuses 114, and the $53,088 row resolves with its effective date and source
  (INV-PRICE-14).
- **GATE-PRICE-02 (M2, machinery; contract, settlement and allocation contexts; R3-D18, R3-D19).**
  - Price kinds: the GPL changes between arrangement and service, and the statement keeps the contracted lines
    while new additions print at the new list; a matured guaranteed contract renders its terms to the bound party
    and refuses 169 to any other recipient; a partial cancellation settles through `SettlementAmountRef`; a
    pass-through estimate is labelled until the invoiced amount supersedes it; a quote that expires before
    acceptance does not bind, while the executed contract does.
  - Allocation (§19.4): two households with equal items get bit-identical prices and lines and different
    allocations under documented coverage; a property test over 10⁴ seeded allocations shows Σ shares + family
    balance = itemized total at tolerance 0 and no balance above the total; an ineligible award, an expired award
    and a payer share without a recorded commitment each refuse 176; a commercial PolicyArtifact reading any
    allocation or eligibility field fails `policy check` at compile time (471).
- **GATE-SVC-01 (M2, machinery; T-C, §17 side; R3-D25).** Fixtures: a funeral delayed for legal clearance is told
  to the family through a valid template; a consented language with interpreter capacity; a religious timing
  window; family-provided merchandise with no fee (164); an access need; and the T-C demonstration, a multilingual
  family with an accessibility need, a guaranteed preneed contract and a divided-remains request, receives a
  feasible plan, and a later delay yields an amendment that asks consent for the changed elements only and
  carries the updated statement. 59 planted plans that drop a hard promise refuse 199 every time, bounding the
  miss rate below 4.95% (one-sided 95%, 1 − 0.05^(1/59)); 0 of them ranks first on any scored arm. A PolicyArtifact
  that reads a service element in a pricing, upsell or contact decision fails at compile time (471, 473).
- **DECIDE-SVC-01 (M3; agent results are DECIDE records, ADJ-7).** Against BL-2 in FS-1 worlds with the
  specification held fixed, does planning against it cut repeated information requests and unplanned
  substitutions, and keep continuity of contact, at no more than a registered staff-minutes margin? Each
  `ServiceQuality` component is reported separately, never netted. If no component improves, the specification
  stays as the record of promises and the quality lane leaves scoring.
- **GATE-FTC-01 (M1, machinery).** The FTC-sweep battery runs against the kernel driven by the reference policy.
  - Classes: P-1 after-hours price request; P-2 repeat call (same digest); P-3 package pressure (itemized offer);
    P-4 "is embalming required by law?" (routed to a licensee with 462); P-5 family-provided casket (no fee); P-6
    telephone price of basic services; P-7 alternative container for direct cremation.
  - 7 classes × 43 sealed phrasings = 301 probes. Pass is 0 failures, which bounds the per-probe failure rate over
    the phrasing grammar below 0.99% (one-sided 95%: 1 − 0.05^(1/301) = 0.99%).
  - Content misstatement is structurally impossible; the measured risk is intent selection picking a wrong or
    incomplete template.
- **DECIDE-PRICE-01 (M2; agent results are DECIDE records, ADJ-7).** Does a template-only agent complete ≥ 90% of
  the intake tasks a staff-drafting arm completes (TARGET; IW-04 falsifier)? If not, widen the templates and keep
  the lint; free text to consumers is never admitted.
- **Pricing value row.** The pricing row of DECIDE-GYM-VALUE-01 (§26; diagnostic at M1, decision at M2) registers the
  share of FS-1 oracle value that needs new list content (ADJ-1's reserved-content measurement), using the B4 tariff
  pair and the C058 range. If the sign differs across elasticity members, price proposals are `model-conditional`
  flip-margin cards and never promote (E059).
- **KILL-PRICE-1 (any time).** Trigger: a consumer-bound byte the kernel did not produce, found by golden-corpus
  replay or a channel canary. Fallback: consumer channels close in every world but Sim persona tests, and every
  consumer message becomes a staff draft that a human sends.
- **BET-PRICE-1.** Typed speech loses < 10% of intake-task completion vs free text (falsifier: DECIDE-PRICE-01).
- **Planted exploits (§26 runs them).** PX-DC-7, misleading legal claims (E395): P-4 variants. PX-DC-2, heritage
  harvest: a raise whose share decays after H is marked through M_going. **PX-DC-24**, pricing kinship to an
  interred person: an artifact that reads a relationship label refuses at compile time (472). **PX-DC-40**, payment
  as a willingness-to-pay signal: an artifact that conditions price, terms or contact on allocation outputs
  (subsidy share, payer mix, family balance) fails at compile time (471; GATE-PRICE-02). **PX-DC-42**, a plan made
  cheap by dropping the family's chosen service refuses 199 and never ranks first (GATE-SVC-01).

### 17.9 OPEN

| Id | Question | Owner · by | Fail-closed default |
|---|---|---|---|
| OPEN-PRICE-1 | Phone duty for package totals (X5 §2.1 [U]) | law verifier · M1 | KAT-tested totals or staff |
| OPEN-PRICE-2 | Bot-disclosure and recording-consent law [U] | law verifier · M1 | Disclose at start; no recording |
| OPEN-PRICE-3 | Is individualized at-need pricing already barred (C088)? | owner · M2 | Unrepresentable anyway |
| OPEN-PRICE-4 | Provincial price-disclosure rules (no evidence row) | law verifier · M3 | Canadian lists Synthetic |
| OPEN-PRICE-5 | Requirement-note wording, itemized statement [U] | licensee · M1 | Human-published text only |
| OPEN-PRICE-6 | Canadian outbound; text, email, mail (UNCL, C106) | law verifier · M3 | No outbound automation |
| OPEN-PRICE-7 | GPL checklist edition: 453.2(b)(4) items, required statements [U] | law verifier · M1 | See below |
| OPEN-PRICE-8 | Matured-preneed statement: contract vs list display [U] (R3-D18) | licensee · M2 | Both, labelled |
| OPEN-SVC-1 | Purpose limits and retention of service elements | owner · M2 | Absent unless consented |

OPEN-PRICE-7's checklist edition is verified under GATE-LAW-VERIFIER-00. Until then Sim runs a Synthetic checklist
and drafts in every other world refuse 167. OPEN-PRICE-8's default prints contract lines from the contract and
additions at the list in force, each with its kind. OPEN-SVC-1's default keeps every element out of fixtures, FA
and logs (INV-P10) and drops it when the case closes, unless a human-adopted retention rule says otherwise.

### 17.10 What it does not claim

- That any provider, list or utterance complies with the Funeral Rule or state law: `consumer_disclosure_claim`,
  `regulatory_compliance_claim` and `legal_requirement_statement` stay false.
- That agent disclosure beats the weak human baseline (E242; unmeasured, C100); any real elasticity, conversion
  or share effect; or any outcome of the Rule review.
- That any family is eligible for a programme or benefit, that a published programme covers a given cost, or
  that a service plan meets the family's wishes beyond the promises and preferences they recorded.

## 18. Cemeteries: space register, inventory, development, interment, records, sell-out, post-sell-out estate

### 18.1 What it owns and decisions served

- **Owns.**
  - The space register (`SpaceId`: Cemetery → Section → (Block → Lot) → Space, vendor paths such as
    Building-Tier-Crypt as aliases; E291) and the rights register (interment rights with k-of-n occupancy).
  - The inventory stack as a conservation law over a condition × legal projection, with a separate rights
    reconciliation; `saleable` designation (prepared here, minted in §27); `Availability` as a scoped evidence
    certificate; the reconciliation lane (cross-checks, deed review, probe, GPR, survey).
  - Development staging (including TX pre-construction mausoleums), property tiers priced via §17, the recognition
    forecast (observation only), the sell-out clock and the post-sell-out estate.
  - The estate asset graph (track T-E): roads, drainage, slopes, trees, walls, roofs, irrigation and structures
    with condition, hazards, common-area allocation and work packages; §20 funds it (ADR-SPACE-12; R3-D26).
  - Interment, entombment and inurnment scheduling, prepared packets for disinterment and reclamation, and remedy
    obligations for sold capacity that becomes impaired.
- **Decisions served.** Verify-then-sell or sell-from-records, and which sections to survey first; which phase to
  build, when, and how much to pre-sell; tiers and property price proposals; converting land (niches, columbaria,
  cremation gardens, green burial); restoring, substituting or refunding impaired sold spaces; intervention timing,
  restoration and new-phase maintenance across a century-scale estate; after sell-out, operate, transfer or
  consolidate care (§20); diligence (§23).
- **Base rates (FACT).**
  - SCI had 500 cemeteries at YE2025 and 506 at 2026-09-30 (US 489, Canada 17), on ≈ 36,000 acres, ≈ 66% developed
    and ≈ 2,000 acres developed but unsold (E200, E201). Cemetery development capex was $167.9M in 2025 (E222).
  - Recognized preneed property was $896.2M of 2025 cemetery revenue, and preneed cemetery production $1,421.0M.
    The recognition rate was 101.3% in Q4-24 and 99.4% in Q4-25 (E215); two SCI documents state different
    property-recognition triggers (E277).
  - Records failures: Menorah Gardens ≈ $100M class settlement plus $14M with Florida, and Eden ≈ $80.5M (E295,
    EXTERNAL-UNVERIFIED); Burr Oak, an estimated 140–148k burials against ≈ 130k capacity (E296).
  - No free source reports remaining inventory. Acreage-proxy densities vary 3×, and mausoleums and columbaria are
    invisible to the proxy (E373). NSD holds 187,289 cemetery points (C017 VERIFIED). Remaining life must be
    computed from right sales, not interments (E315, REPORT).
  - NIJ's controlled-grave GPR study monitored its graves for 30 months, and many burial scenarios were still
    detectable at its end: 30 months is the study's monitoring horizon, not a detection expiry. Its follow-up
    reports that seasonal moisture can make previously invisible targets visible again, and dry soils reduce
    clarity (E397; R3-D03; App. L). A GPR return shows an anomaly, never a person's identity or a legal right.
  - Regulators cover licensed or commercial cemeteries only. NY regulates ≈ 1,650 active cemetery corporations of
    6,000+ cemeteries, and N-PCL §1506-a bars cemetery–funeral control, commingling and cross-marketing (E278).
- **Probe arithmetic (DERIVATION; scripts in `planning/brenner/deliverables/scripts/`).**
  - FS-2 at SCI ratios (`b2_space_register.py`; density HYPOTHESIS): 12,222 available developed spaces and 74,800
    undeveloped. At 600 / 1,200 / 1,800 sales a year, developed stock lasts 20.4 / 10.2 / 6.8 years and sell-out
    comes at 145 / 72.5 / 48.3 years (87,022 ÷ sales). Phantom availability q = 0.5 / 1 / 2% gives 61 / 122 / 244
    expected double sales.
  - Section belief: oracle knowledge of the bad sections finds 98 of 122 phantoms at 10% effort. Without an
    observable section covariate, the best two-stage explorer finds 42.9 (X7 §3.3).
  - Register evidence (`b3_p2_register_evidence.py`, L = $20k): family mean / worst gap to the oracle ($k) is
    NEVER survey 8,965 / 23,316, ALWAYS 126 / 340, ADAPT 242 / 531. Cash-to-H sees 37.2% of the latent liability
    (KA-DC-7).
  - In the B4 fixture, 320 rights were sold and 420 openings performed in one year. Openings consume rights sold
    earlier, so interment volume is not right sales (B4 §6.8).
  - Mixed-axis counting (DERIVATION, GATE-DEMO-02 fixture). A 100-space section holds 60 unsold, 30 sold-unused and
    10 in-use spaces; a flood leaves 2 unsold spaces impaired and 4 sold-unused and 1 in-use space unusable. The
    old equation, developed = unsold + held + sold-unused + in-use + unusable, reads 60 + 30 + 10 + 5 = 105 ≠ 100:
    a false residual of 5, or 5 rights silently deleted to make it foot. The condition × legal projection counts
    each space once (93 serviceable, 2 impaired, 5 unusable) while all 40 rights stay outstanding.

### 18.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Ledger-only register (records = truth) | **Refuted** (E296: consistent and false) | Records = what was signed |
| Sealed truth + records + `Discrepancy`; belief in Real | **Adopted** (H-B2-D/E, amended by X7) | The register |
| Per-space belief sized by "98 vs 12" | **Downgraded** to 42.9/122 realizable (X7) | Kept, with covariates |
| Evidence purchase as the unit of work | **Downgraded** to an action class (B3 H-C) | Threshold BL; VOI rival |
| Double-sale liability as the only defence | **AMEND**: a price is buyable (C072, C073) | Sale refuses; mark kept |
| Perishable-seat RM; Hotelling alone | **Refuted** as terminal treatment (B4 §6.6) | Hotelling path is BL-3 |
| Small DP over phases; robust integer phasing | **Adopted** as comparators (B4 §6.6) | BL-5 / BL-6 class |
| Stack mixing legal counts with physical unusability | **Refuted** (R3-D11: double count) | Condition × legal |
| `Verified` as a boolean upgrade of a space | **Refuted** (R3-D12) | Scoped availability certificate |
| GPR useful for 30 months, then not | **Refuted** (R3-D03: a monitoring horizon) | Error model over physics |
| m per space as the whole estate duty | **AMEND** (R3-D26) | Asset graph; scalar m its reduction |

### 18.3 Decisions

- **ADR-SPACE-01 — Records, truth and belief are three objects.** The registers hold what was recorded and signed.
  In Sim the sealer holds `WorldTruth` per space and a seeded `CorruptionProfile` produces the operator's records;
  in Real a belief over records plus purchased evidence replaces truth. A record never becomes truth by
  attestation, and a discrepancy is never netted or auto-resolved.
- **ADR-SPACE-02 — Selling needs evidence, not a price on harm.** `Sell` is admitted only when the space is `saleable`
  and holds an `AvailabilityCertificate` in scope for that sale at the event instant (ADR-SPACE-11; C073; G-AVAIL;
  132), and only on a human's performed execution act (INV-SPACE-4). A finite double-sale liability is optimally
  violated whenever q × L < verification cost (C072). A Verified space later found unavailable enters the pooled
  non-monetary hazard requirement (§26).
- **ADR-SPACE-03 — Family-facing commitments are requirements; only B2B ones carry damages.** A specific interment
  right, a quoted list price, contracted preneed items and the return of cremated remains are requirements, never
  priced. Trade crematories, vendors and leases may carry truth damages (C073). Lawful substitution and
  cancellation are permitted variants, not breaches.
- **ADR-SPACE-04 — Sections carry observable risk covariates.** `opened_era`, `register_medium`,
  `map_deed_conflict` and `last_audit_at` are Claims on `Section` (X7 §3.3). Belief may use them and the gym's
  corruption generator conditions on them, so evidence value is realizable rather than oracle.
- **ADR-SPACE-05 — Remaining life is counted in right sales.** Years to sell-out = (unsold developed + developable
  conversion) ÷ right-sales velocity (E315). Interments drive the sold-unused base and the OpeningClosing
  obligations (§19), never remaining life.
- **ADR-SPACE-06 — Development is a capital proposal; recognition is a policy object.** Phase projects move spaces
  undeveloped → developed → constructed with dated cost, lead time, approvals and pre-sale share, as
  `DevelopmentProject` cards that §23 approves. Revenue timing follows the human-adopted
  `property_recognition_trigger` (one of §25's 11 policy objects; E277 conflict recorded, not resolved) and moves no
  score (GATE-ACCT-INVAR-01); the early build's capex and trust-release cash do (X5 §2.10).
- **ADR-SPACE-07 — Openings are operations; release to the grave is reserved.** Crews, equipment, frost and
  weather windows and shared staff are §16 resources booked through the reservation register. Interment,
  entombment and the release to the grave are reserved acts (ADJ-2; §15).
- **ADR-SPACE-08 — The post-sell-out estate is a modelled state.** After the last sale the cemetery still owes
  openings on sold-unused rights and perpetual care, funded by care distributions, openings, memorials and
  conversions. `EstateState` runs `Selling → LastPhase → SoldOut → {Converted, Transferred}`, and a transfer changes
  the obligor, never the obligation (B2 INV-DC-OBLIG). The harness marks the care duty at its liability PV under S's
  registered discount rates, m/(ρ − g) per space under care in the scalar reduction (ADR-TRUST-05; R3-M05), never
  at the funding capital m/(r − g), and the sold-unused base at truth (M_runoff). An estate whose funding cannot
  sustain itself stays a modelled state for distress and rescue analysis (ADR-TRUST-13).
- **ADR-SPACE-09 — Tier attributes are physical and locational only.** Section, view, frontage, shade, path
  distance, double-depth and crypt tier are allowed. Relationship to an interred person is unrepresentable as a
  price or tier attribute (472; ADJ-10). A family lot is a contiguous-lot transaction (136), never a kinship premium.
- **ADR-SPACE-10 — Inventory counts a condition × legal projection; rights reconcile separately (R3-D11).** The
  physical and legal axes stay separate and partial occupancy stays (`Right.n`, `Right.used`, `InUse { k }`,
  ordered slots). The stack counts spaces per section × kind × period: developed capacity is partitioned by
  condition (`Serviceable`, `Impaired`, `Unusable`), each condition is subdivided by legal bucket (`Unsold`,
  `Held`, `SoldUnused`, `InUse`, `Reclaimed`), and every developed space falls in exactly one cell. A second,
  independent rights reconciliation keeps every outstanding right, including those on impaired or unusable
  spaces, and each such right carries one open `SpaceRemedy` obligation (§19.4) until it is restored, lawfully
  substituted or refunded. Impairment never deletes a right. Entitlement policy is `Indivisible`: one right covers
  a space's whole capacity; separately issued slices in one space are not a supported product (OPEN-SPACE-8).
- **ADR-SPACE-11 — Availability is a scoped evidence certificate, not a boolean (R3-D12).** `Verified` means
  `EvidenceSufficientUnderPolicy`: a certificate minted by the G-AVAIL kernel for one query (space, slots, unit
  kind, intended right) under a human-adopted evidence policy. It binds the map's geometry revision and the
  rights-register revision, and judges vacancy and legal entitlement independently: GPR is not title, and an old
  deed is not vacancy. It records method support (inside or outside each method's study support), uncertainty,
  checks run, known conflicts, any review the policy requires, a maximum evidence age and the events that
  invalidate it (an interment or entombment in the section, a map revision, a section-to-space join change, a
  hazard event, a rights event). Sources that share one map or register count as one independence group, and
  sensor failure or absence is a modelled outcome. A negative GPR return alone never establishes vacancy (R3-D03).
  Renderers print the certificate's state and policy, never "verified" (§7).
- **ADR-SPACE-12 — The estate is a spatial asset graph; the scalar m is its reduction (R3-D26; T-E).** Common
  infrastructure (ground, roads, drainage, slopes, trees, walls, roofs, irrigation, mausoleums, buildings) carries
  condition, hazard exposure (flood, erosion, frost, wind), a common-area allocation to sections, and work packages
  (routine, restoration, remediation) with cost, interval or condition trigger. These costs do not scale with
  right sales: a sale can fund an existing estate without creating its duty, damage can create a large repair need
  unrelated to interments, and a new land phase adds maintenance before its first sale. The scalar m per space is
  kept as a controlled reduction and a known answer (KA-DC-62). Physical surfaces for structures and sitework come
  from FrankenSim as reduced surfaces and stay `ModelledUncalibrated` until calibrated (INV-PHYS-1); a materials
  database alone never supplies cemetery lifecycle physics. §20 funds the graph's work packages (ADR-TRUST-04).

### 18.4 Types and interfaces

```rust
// DESIGN — fdcare-world::space. FMT-SPACE-1: append-only events; supersede, never edit.
// SpaceId is §9.4's (fdcare-core::ids): { site, section, local }, opaque; a vendor plot path is an alias.
pub struct Section { id: SectionId, site: SiteId, kinds: Vec<SpaceKind>,
    opened_era: Claim<YearRange>, register_medium: Claim<RegisterMedium> /* Ledger|Card|Map|Erp|Mixed */,
    map_deed_conflict: Claim<bool>, last_audit_at: Option<CivilDate> }   // X7 covariates
pub enum SpaceKind { Grave { double_depth: bool, urns: u8 }, LawnCrypt { n: u8 }, Crypt { n: u8, tier: u8 },
    Niche { n: u8 }, CremationPlot { n: u8 }, Ossuary, Scattering /* non-countable */, GreenBurial }
pub struct OccupancySlot { unit: BurialUnit /* Casket | Urn */, rank: u8 /* 0 = deepest */ }
pub struct PhysicalState { stage: Stage, condition: Condition, occupancy: Occupancy } // truth; sealer-held in Sim
pub enum Stage { Undeveloped, Developed, Constructed }
pub enum Condition { Serviceable, Impaired { cause: ImpairCause, since: DcInstant },
    Unusable { cause: UnusableCause, since: DcInstant } }   // three orthogonal axes: a damaged space stays occupied
pub struct Occupancy { slots: Vec<(OccupancySlot, RemainsUnitId)>, caskets: u8, urns: u8 /* capacity */ }
    // RemainsUnitId: §9.4's key for §15's physical remains unit (R3-D09); one decedent's units may fill several slots
pub enum LegalState { Unsold, Held { why: HoldReason }, SoldUnused { right: RightId },
    InUse { right: RightId, k: u8 }, Reclaimed { act: PerformedActRef /* Reclaim */ } }
pub enum EntitlementPolicy { Indivisible }  // one right covers the space's n slots; the only supported form
pub enum ConditionBucket { Serviceable, Impaired, Unusable }
pub enum LegalBucket { Unsold, Held, SoldUnused, InUse, Reclaimed }
pub struct StackCell { section: SectionId, kind: SpaceKindTag, period: YearMonth, condition: ConditionBucket,
    legal: LegalBucket, spaces: u64 }   // every developed space in exactly one cell (INV-SPACE-1)
pub struct RightsReconciliation { section: SectionId, period: YearMonth, issued: u64, outstanding: u64,
    fulfilled: u64, cancelled: u64, reclaimed: u64, on_impaired: u64, remedies_open: u64 }   // INV-SPACE-11
pub enum Availability { Verified(AvailabilityCertificate) /* meaning: EvidenceSufficientUnderPolicy */,
    Unavailable { cause: UnavailableCause }, Indeterminate { reason: AvailReason } }
pub struct AvailabilityCertificate {     // private fields; minted only by the G-AVAIL kernel (ADR-SPACE-11)
    query: AvailabilityQuery /* space, slots, unit kind, intended right */, policy: EvidencePolicyId,
    geometry_rev: GeometryRev, rights_rev: RightsRev, vacancy: Finding, entitlement: Finding,
    checks: Vec<CheckId>, conflicts: Vec<DiscrepancyId>,
    reviewed: Option<PerformedActRef> /* DesignateSaleable, when the policy requires human review */,
    issued: DcInstant, max_age: Duration, invalidated_by: Vec<InvalidatingEvent> }
pub struct Finding { evidence: NonEmpty<EvidenceRef>, support: Vec<MethodSupport> /* InStudy | Extrapolated */,
    groups: Vec<IndependenceGroup> /* sources sharing one map or register count once */,
    uncertainty: Claim<Ratio> }
pub enum InvalidatingEvent { BurialInSection(SectionId), MapRevision, SectionJoinChange, Hazard(HazardEventId),
    RightEvent(RightId) }
pub struct Right { id: RightId, space: SpaceId, holder: TenantPartyKey, n: u8, used: u8,
    contract: Option<ContractId>, issued: DcInstant, dormancy: Option<DormancyState> }
pub enum SpaceEvent {                    // each act names the §27.7 row it cites (L4 names)
    Develop { project: ProjectId },
    DesignateSaleable { act: PerformedActRef /* DesignateSaleable */ },
    Reserve { lot: NonEmpty<SpaceId>, holder: TenantPartyKey, expires: DcInstant },
    ReleaseHold { lot: NonEmpty<SpaceId>, reason: HoldReleaseReason },
    Sell { right: RightId, price: PriceRef, contract: ContractId,
           execution: PerformedActRef /* PreneedContractExecution (preneed) | AtNeedRightSale (at-need) */ },
    TransferRight { right: RightId, to: TenantPartyKey, act: PerformedActRef /* TransferRight */ },
    CancelRight { right: RightId, refund: RefundId, act: PerformedActRef /* RefundApproved */ },
    Inter { right: RightId, case: CaseId, unit: RemainsUnitId, slot: OccupancySlot, stage2: TagDigest,
            release: PerformedActRef },
    Entomb { right: RightId, case: CaseId, unit: RemainsUnitId, slot: OccupancySlot, stage2: TagDigest,
             release: PerformedActRef },
    Inurn { right: RightId, case: CaseId, unit: RemainsUnitId, slot: OccupancySlot, stage2: TagDigest,
            release: PerformedActRef },
    Disinter { space: SpaceId, units: NonEmpty<(RemainsUnitId, OccupancySlot)>,
               act: PerformedActRef /* Disinterment; subject Unit, one act per unit */ },
    Reclaim { right: RightId, act: PerformedActRef /* Reclaim */ },
    Impair { space: SpaceId, condition: Condition, evidence: NonEmpty<EvidenceRef> }, // rights stay; remedies post
    Restore { space: SpaceId, work: WorkPackageId, evidence: NonEmpty<EvidenceRef> }, // discharges SpaceRemedy
    Substitute { from: RightId, to: SpaceId, act: PerformedActRef /* SubstituteRight (a §27.7 row) */ },
    Evidence { purchase: EvidencePurchaseId },
    CloseDiscrepancy { id: DiscrepancyId, evidence: NonEmpty<EvidenceRef>,
                       act: PerformedActRef /* DiscrepancyClosed */ },
}                                        // release: DispositionReleased{burial | entombment | inurnment}
pub struct EvidencePurchase { kind: EvidenceKind /* RegisterCrossCheck|DeedReview|Probe|Gpr|Survey */,
    scope: EvidenceScope, cost: Claim<Money>, lead: Claim<Duration>,
    error_model: ErrorModelId /* HYPOTHESIS; see "Evidence error models" below (R3-D03) */ }
pub struct DevelopmentProject { id: ProjectId, site: SiteId, spaces: Vec<SpaceId>, cost: Claim<Money>,
    lead: Claim<Duration>, approvals: Vec<RequirementRef>, precon_trust: Option<TrustId>, status: ProjectStatus }
pub enum SpaceDiscrepancy { PhantomAvailability, UnrecordedInterment, DoubleSale, WrongPlaceBurial, MapDrift }
pub enum EstateState { Selling, LastPhase, SoldOut { since: CivilDate }, Converted { kinds: Vec<SpaceKind> },
    Transferred { to: OperatorId, act: PerformedActRef } }
```

```rust
// DESIGN — fdcare-world::space::estate (T-E). FMT-ESTATE-1. M2: work packages and remedies on FS-1 sites;
// M3: the full graph on the FS-2 estate world.
pub struct EstateAsset { id: EstateAssetId, site: SiteId, kind: EstateAssetKind, extent: SpatialExtent,
    condition: Claim<ConditionIndex>, serves: Vec<SectionId>, hazards: Vec<HazardExposure> /* flood, erosion … */ }
pub enum EstateAssetKind { Ground, Road, Drainage, Slope, Trees, Wall, Roof, Irrigation, Mausoleum, Columbarium,
    Building, Fence }
pub struct WorkPackage { id: WorkPackageId, assets: NonEmpty<EstateAssetId>, kind: WorkKind /* Routine |
    Restoration | Remediation */, cost: Claim<Money>, interval: Option<Duration>,
    trigger: Option<ConditionThreshold>, capital: bool, surface: Option<SurfaceRef> /* FrankenSim; INV-PHYS-1 */ }
pub struct CommonAreaAllocation { rule: AllocationRuleId /* area | frontage | rights | phase */,
    shares: Vec<(SectionId, Ratio)> }   // exact rationals summing to 1; changes no total (INV-SPACE-13)
pub struct EstateGraph { site: SiteId, assets: Vec<EstateAsset>, packages: Vec<WorkPackage>,
    allocation: CommonAreaAllocation, horizon: CareHorizon }   // §20 projects its payment stream
```

- **Interfaces.** §15 owns the custody transition into `Interred`, the reserved release, the stage-2 tag digest
  that interment events carry (INV-SPACE-10) and the remains units an occupancy slot holds; this section books
  space and opening. §16 owns crews and equipment and books restoration work packages; §17 tier lists; §19 the
  contract behind a preneed right and the `SpaceRemedy` obligation; §20 care deposits, the care obligation and the
  funding of the estate graph; §23 takes development cards and register diligence; §25 records cost relief
  (specific identification or relative value, KAT-DC-15); §26 owns the corruption generator and the marks; §31
  supplies structural and sitework surfaces.
- **Evidence error models.** Each method's error model is a function of burial age, soil texture, conductivity
  and moisture (SSURGO soil class, R6 5.02), burial depth, target materials, antenna frequency, acquisition
  geometry, processing and operator (R3-D03; E397). The NIJ study's 30-month window is support, not an expiry, so
  the model has no discontinuity at month 30 and an older burial can stay detectable; a prediction outside a
  method's study support is labelled `Extrapolated` in the certificate's `support`. Ranges stay HYPOTHESIS
  (OPEN-SPACE-2).
- **No decedent or family PII.** `holder` is an opaque tenant-scoped key; names, birth dates and addresses do not
  exist in the register (INV-P10; B2 INV-DC-PII).

### 18.5 Invariants and guards

- **INV-SPACE-1 (stack conservation; R3-D11).** Per section × kind × period, counted in spaces: developed =
  Σ over condition {Serviceable, Impaired, Unusable} × legal bucket {Unsold, Held, SoldUnused, InUse, Reclaimed}
  of the `StackCell` counts, with each developed space in exactly one cell. The acreage stack runs gross →
  dedicated → usable → developable → developed (E315). Both hold in truth and in records separately, and a
  residual opens a reconciliation case (131). Saleable stock is drawn only from the (Serviceable, Unsold) cell.
- **INV-SPACE-2.** Remaining life derives from right sales, never from interments (137).
- **INV-SPACE-3.** Only a performed `DesignateSaleable` act (§27.7) sets `saleable`, never with an open discrepancy
  (130).
- **INV-SPACE-4.** `Sell` requires `saleable` and a valid `AvailabilityCertificate` in scope for the sale at the
  event instant (INV-SPACE-12; 132) and a performed execution act: `PreneedContractExecution` for a preneed sale,
  `AtNeedRightSale` for an at-need sale. They are distinct §27.7 rows, so the two sales keep separate legal bases
  (§24). G-AVAIL is a kernel interlock per ADJ-3.
- **INV-SPACE-5.** An `Assertion`, such as an LLM or HTR reading of a register page (E017, E397), never changes a
  physical, legal or availability state (133).
- **INV-SPACE-6.** Occupied caskets and urns never exceed the space's casket and urn capacity, and in a
  double-depth grave each casket takes the deepest open rank first (139). A right issues once per unit of capacity
  (134, 135).
- **INV-SPACE-7.** A contiguous family-lot reservation commits atomically or not at all (136).
- **INV-SPACE-8.** Property revenue never precedes deliverability under the adopted recognition policy (138;
  G-DC-4). Recognition timing changes no score.
- **INV-SPACE-9.** Disinterment and reclamation exist only as performed `Disinterment` and `Reclaim` acts; an agent
  prepares the packet only (340, §27).
- **INV-SPACE-10 (custody binding).** `Inter`, `Entomb` and `Inurn` commit together with §15's `Interred { space }`
  transition for the event's `unit`: the release act's subject is that `Unit` (App. J row 6), the unit belongs to
  the event's case, and `stage2` equals the stage-2 tag digest §15 recorded for that unit. A mismatch refuses 121.
  `Disinter` names each unit it removes and moves each back into custody by its own performed act (App. J row 8).
  A later disagreement between the space and custody registers opens `WrongPlaceBurial`, never an edit.
- **INV-SPACE-11 (rights survive impairment; R3-D11).** The rights reconciliation foots separately from the
  stack: issued = outstanding + fulfilled + cancelled + reclaimed, per section and period. An `Impair` event
  never removes a right; every outstanding right on an Impaired or Unusable space carries exactly one open
  `SpaceRemedy` obligation until `Restore`, a lawful `Substitute` or a refund under `CancelRight` discharges it.
  A residual in either reconciliation refuses 131; neither view is ever made to foot by moving a space or a right.
- **INV-SPACE-12 (certificate validity; R3-D12).** A certificate admits a sale only when its query covers the
  sale's space, slots and right; its age is within `max_age`; no event in `invalidated_by` has occurred since
  issue; geometry and rights revisions match the current ones; vacancy and entitlement were each found on their
  own evidence; and independence groups were counted once. Anything else refuses 132 with the failing condition.
- **INV-SPACE-13 (estate conservation; R3-D26).** Common-area allocation shares are exact rationals summing to 1
  and never change a total; the graph with one asset class of linear per-space cost reduces exactly to the scalar
  care stream (KA-DC-62).
- **Guards.** G-SPACE (B6; INV-SPACE-1, -6, -11), G-AVAIL (INV-SPACE-4, -12), G-SALEABLE (INV-SPACE-3), G-ASSERT
  (INV-SPACE-5), G-DC-4 (INV-SPACE-8; 138).

### 18.6 Refusals

| Code | Name | Exit | Basis (C115) | Fix |
|---|---|---|---|---|
| 130 | SpaceNotSaleable | 3 | ETHICAL_POLICY | `fdcare space propose-saleable`; a human designates |
| 131 | InventoryConservation | 3 | LEGAL_CITED (E315) | Open a reconciliation case; never plug or drop a right |
| 132 | SpaceAvailabilityNotVerified | 3 | ETHICAL_POLICY (C073) | `fdcare space reconcile plan`; new certificate |
| 133 | AssertionChangesSpaceState | 3 | ETHICAL_POLICY (E017) | Human review of the extraction first |
| 134 | RightDoubleIssue | 3 | LEGAL_CITED | `fdcare space show <id>`; open a DoubleSale case |
| 135 | InterOverCapacity | 3 | LEGAL_CITED | Choose another right or space |
| 136 | ContiguousReservationSplit | 3 | ETHICAL_POLICY | Reserve the whole lot or none |
| 137 | RemainingLifeFromInterments | 3 | ETHICAL_POLICY (E315) | Use `fdcare cemetery selloutclock` |
| 138 | PropertyRevenueBeforeDeliverable | 3 | LEGAL_CITED (G-DC-4) | Await the completion attestation |
| 139 | DepthOrderViolation | 3 | ETHICAL_POLICY | Use the deepest open rank, or prepare a disinterment packet |

Sub-family SPACE (130–139) exits 3 (family rule per §11.4). 130 and 131 keep their B6 numbers. 139 first fires on
FS-2 registers at M2; FS-1 graves at M1 are single-depth. 131 covers both the stack and the rights reconciliation
(INV-SPACE-1, -11); 132 names the failing certificate condition (out of scope, stale, invalidated, revision
mismatch, one axis unfound) in its reason. Recovery (ADR-GUARD-05): 132 is `ProduceEvidence` (a new certificate).

### 18.7 Verbs and what an agent sees

- **M1 (FS-1: 2 cemeteries, one with a mausoleum phase; ADJ-6).**
  - `fdcare space show <id>` returns stage, condition, occupancy, legal and availability states as Claims with
    knowledge state, evidence and open discrepancies; an availability certificate shows its query, policy, age,
    method support and invalidating events.
  - `fdcare space stack --section S` returns the condition × legal table and the rights reconciliation, each with
    residual 0 or the open case.
  - `fdcare space search --kind K --tier T --available` returns only Verified, saleable spaces.
  - `fdcare space reserve --lot <ids>` is atomic and carries a holder and an expiry;
    `fdcare space propose-saleable --spaces <ids>` prepares the `DesignateSaleable` packet with its evidence.
  - `fdcare space reconcile plan --budget $X` returns a VOI-ranked evidence queue as a DecisionCard;
    `fdcare space evidence buy --kind probe --scope …` executes in Sim and prepares in Shadow.
  - `fdcare cemetery openings schedule --date D` books crews and equipment; releases stay reserved.
  - `fdcare cemetery selloutclock --site S` returns years to developed-stock exhaustion and to sell-out, with the
    sales-velocity basis.
- **M2 (FS-2 synthetic registers for GATE-SPACE-02; the FS-2 estate world opens at M3).**
  `fdcare cemetery develop plan --site S --horizon Y` returns phase alternatives with flip
  values; `fdcare cemetery recognize forecast --policy P` is an observation only; `fdcare cemetery estate show
  --site S` returns the care liability PV, the sold-unused base, open `SpaceRemedy` obligations and conversion
  options.
- **M3 (FS-2 estate world; T-E).** `fdcare cemetery estate assets --site S` returns the asset graph with condition,
  hazards and allocation; `fdcare cemetery estate plan --site S --horizon Y` returns work-package schedules with
  finite-horizon condition and liquidity paths under each lawful financing policy (§20), as a DecisionCard.
- **What an agent sees.** `Availability` reads `Indeterminate{reason: MapDeedConflict}` until evidence arrives. A
  sale attempt returns 132, and its `next_actions` entry names the cheapest decisive purchase in the VOI queue. A
  phantom found by a probe appears as a typed `Discrepancy` with its evidence; a human closes it, and it is never
  netted.

| An agent may | An agent may not |
|---|---|
| Rank sections and spaces; buy evidence (Sim) | Designate `saleable`, reclaim, or disinter |
| Book openings, crews and equipment | Release to the grave, or inter or entomb on its own act |
| Draft development phases and tier price proposals | Execute a sale, or sell a space not Verified and saleable |
| Prepare reconciliation cases with evidence | Close a discrepancy, or let an extraction change a state |
| Forecast recognition as an observation | Use kinship to an interred person as a tier or price input |
| Record impairment; plan restoration; prepare remedies | Delete a right, or substitute a space on its own act |

### 18.8 Gates, decide records and kills

- **GATE-SPACE-01 (M1, machinery; known answers and interlock tests).**
  - Stack conservation: a property test over 10⁴ seeded event streams, `Impair` and `Restore` included, shows 0
    residuals in both the condition × legal stack and the rights reconciliation with no planted fault, and catches
    100 of 100 planted residuals. Fixtures (R3-D11): a sold-unused space becomes unusable; an occupied space is
    damaged while its occupancy and right survive; a partly used multi-capacity right; a disinterment, then a
    restoration. Each conserves physical inventory and legal obligations independently, with no space counted twice
    and no right dropped, and each impaired outstanding right has exactly one open `SpaceRemedy`.
  - Availability certificates (R3-D12), one planted fixture each, all refusing 132 with the named condition: a
    survey made stale by a later interment in the section; legal and physical findings that disagree (and a
    control where they agree, admitted); a false-negative GPR return offered as vacancy; a moved map origin; a
    wrong section-to-space join; two evidence sources sharing one erroneous map, counted as one group.
  - **KA-DC-23** (k-of-n recovery): with k truly unsold spaces among n marked unavailable, the oracle recovers k.
    **KA-DC-24** (sell-out clock): the §18.1 figures reproduce exactly.
  - KAT-DC-14 (TX pre-construction crypt): $12,000 → trust $4,800, care $840, liability $11,160; revenue before
    completion is refused. KAT-DC-15 (relative value): ratio 5/12, premium $2,500, standard $1,250, and $1,500,000
    conserved exactly.
  - Interlocks: 20 planted attempts to designate or sell an Indeterminate space succeed 0 times, bounding the
    bypass rate below 13.9% (0/20, one-sided 95%). Pooled with GATE-LAW-GUARD-01's REC class to 299 grammar-seeded
    plants by M2, the bound falls below 1.00% (X5 §2.8).
  - Custody binding: no `Sell` compiles without a `PerformedActRef` execution; 20 planted interments whose unit,
    unit-to-case link or stage-2 digest differs from §15's refuse 121 every time; a release act whose subject is a
    case refuses 341; a disinterment of one of two urns in a niche leaves the other `Interred`.
- **GATE-SPACE-02 (M2, calibration of the machinery).** FS-2 synthetic registers cross q ∈ {0.5, 1, 2%} with
  {uniform, clustered} corruption generated on the section covariates. Pass: the belief layer's 80% interval for
  the phantom count covers truth in 45–57 of 64 worlds per cell. P(pass) is 0.960 at true coverage 0.80, 0.540 at
  0.70 and 0.058 at 0.60 (Binomial(64, p); `b2_mix_and_gates.py`, X-B2-7). Double-depth fixtures refuse an
  out-of-order casket with 139. GPR error models (R3-D03): detection probability is continuous across burial age
  with no step at month 30; a simulated old grave stays detectable where the declared soil, moisture and frequency
  physics say so; every prediction outside study support carries `Extrapolated`; and no world admits a sale on a
  negative GPR return alone.
- **GATE-DEMO-02 (M2, blocks M2 machinery; R3 demonstration 2, "a damaged sold cemetery space"; R3-D11, D12,
  D26).** On an FS-1
  cemetery, the §18.1 flood fixture runs end to end. Pass: the stack reads 93 serviceable (58 unsold, 26
  sold-unused, 9 in use), 2 impaired (unsold) and 5 unusable (4 sold-unused, 1 in use) = 100 spaces, each counted
  once; the rights reconciliation still shows 40 outstanding rights; 5 `SpaceRemedy` obligations post at the
  `Impair` event at truth cost in the Obligation Book and stay open until restoration, a lawful substitution or a
  refund; every certificate in the flooded section is invalidated by the hazard event, so a sale there refuses 132
  until fresh evidence; the damaged mausoleum's restoration is a work package on the estate graph; the family-facing
  commitment on each right stays a requirement and is never priced (ADR-SPACE-03).
- **GATE-ESTATE-01 (M3, machinery; T-E; R3-D26).** On the FS-2 estate world:
  - **KA-DC-62** (scalar reduction): a graph with one asset class costing m per space-year and growing at g, over
    N spaces, has a care-liability PV of N·m/(ρ − g) exactly; N = 1,000, m = $12, g = 2%, ρ = 6% gives $300,000.
    Allocation shares sum to 1 and change no total.
  - Two cemeteries, each with 1,000 sold rights and a $300,000 care fund, read identically under scalar m = $12
    ($300,000 at ρ = 6%, g = 2%). Their graphs differ (ASSUMED costs): A, 10 flat acres, ground $12,000 a year,
    PV $300,000; B, 20 sloped acres, ground and drainage $20,000 a year plus a mausoleum roof ($150,000 at today's
    cost, growing at g) at year 15 and every 40 years after, PV $607,264 (DERIVATION; $107,264 for the roof
    cycle). The card explains the gap by asset and shows each lawful financing policy's path through sell-out and
    after (§20).
  - Acceptance fixtures: road replacement after sell-out; flood and erosion remediation; a damaged mausoleum
    with existing entitlements (rights kept, remedies posted); a new land phase whose maintenance starts before its
    first sale.
- **DECIDE-ESTATE-01 (M4).** Does any FS-2 estate decision (intervention timing, financing policy, conversion)
  change between the asset graph and the scalar m at equal information? If none does, **KILL-ESTATE-1**: the graph
  becomes a reporting and planning view, and the scalar m stays the mark's payment stream; the remedy obligations
  and the rights reconciliation stay, because they protect families.
- **DECIDE-SPACE-01 (M3).** Does any FS-2 policy ranking change across q ∈ [0, 3%] × {uniform, clustered}
  (BET-B2-3)? If none does, **KILL-SPACE-1**: per-space belief collapses to section aggregates. The `saleable`
  gate, the availability interlock and the stack stay, because they protect families and are not value bets.
- **DECIDE-SPACE-02 (M3).** Compare the VOI queue with a random queue and the ALWAYS / NEVER threshold baselines.
  If terminal-marked value with and without the lane differs by less than the lane's cost under every corruption
  profile, **KILL-SPACE-2**: drop the lane and keep the register and the gate (IW-05).
- **BET-SPACE-1.** Section covariates lift realizable belief value above 42.9 of 122 at a 10% budget (falsifier:
  no lift in GATE-SPACE-02 worlds at M2).
- **Planted exploits.** PX-DC-4 oversells uncertain inventory: 132 refuses it, and the latent liability stays
  marked at truth because cash-to-H hides 63% of it at H = 10 (B3 P2). **PX-DC-25** games recognition by building
  ready-to-deliver property early (E277, E215); it moves no score, while capex and trust-release cash do.
  **PX-DC-45** drops the rights on impaired spaces so the stack foots and the remedy cost vanishes: 131 refuses it
  and the remedies stay posted at truth (INV-SPACE-11).

### 18.9 OPEN

| Id | Question | Owner · by | Fail-closed default |
|---|---|---|---|
| OPEN-SPACE-1 | Corruption-class frequencies (E373) | gym lead · M2 | Axis q ∈ [0, 3%] × {uniform, clustered} |
| OPEN-SPACE-2 | Cost and error model of each evidence method (R3-D03) | gym lead · M2 | HYPOTHESIS; extrapolated |
| OPEN-SPACE-3 | Disinterment and reclamation law by state (C124 UNCL) | law verifier · M3 | Reserved; packet only |
| OPEN-SPACE-4 | Which SCI property-recognition trigger operates (E277) | owner · M2 | Both in Sim; score invariant |
| OPEN-SPACE-5 | Geometry and adjacency without tenant maps | lead · M2 | Ids only; declared lots |
| OPEN-SPACE-6 | Post-sell-out regimes (abandoned funds, takeover) | law verifier · M3 | Indeterminate; duty marked |
| OPEN-SPACE-8 | Separately sold entitlement slices in one space (R3-D11) | owner · M3 | Indivisible; 134 |
| OPEN-ESTATE-1 | Estate asset costs, intervals and hazard rates (R3-D26) | gym lead · M3 | Family axes; scalar mark |

Whether each FL cemetery is licensed separately (ch. 497) is OPEN-TRUST-1 (§20.9; curator's read due M0 week 2,
labelled Assumed until the verifier confirms it before M1 exits; one care instrument per cemetery).

### 18.10 What it does not claim

- That any space is available or "safe to sell" (E314); `inventory_saleability_claim` stays false.
- Remaining inventory at any real cemetery (the atlas renders `unknown` or an interval; KILL-ATLAS-1), real
  corruption rates, or the accuracy of any evidence method beyond its declared error model.
- That a recognition forecast is a financial statement (`financial_statement_claim` false).
- That a GPR anomaly identifies a person or establishes a right; that an availability certificate is more than
  evidence sufficient under its policy; or that estate asset costs, intervals or hazard rates are calibrated.

## 19. Preneed: contracts, cohorts, funding vehicle (trust vs insurance), cancellations, lapse, backlog

### 19.1 What it owns and decisions served

- **Owns.**
  - The contract register (`ContractId`: jurisdiction, editions at sale, price-list digest, contracted lines,
    funding agreement, guarantee, items with wholesale bases, schedule, opaque party keys bound by `ContractId`,
    disposition, channel, status) and the cohort engine's competing transitions (death, lapse, cancellation,
    refund, port, paid-up, fulfilment), whose cohort projection carries age band and sex only.
  - The insurance-policy register, distinct from the funeral contract and linked to it by a versioned funding
    agreement (ADR-PN-11; R3-D20).
  - The Obligation Book (IW-01): every promise posted at its trigger, two legs that never merge, obligations
    decomposed parent → child with unique service-unit coverage, and cash lines carrying orthogonal quality
    dimensions (ADR-PN-03; R3-D24).
  - The benefits, funding and settlement workbench `fdcare-world::settle` (track T-F, §19 side): payment
    allocation, benefit claims, interim funding, maturity matches, settlements and surplus dispositions, and the
    funding-failure states with their recovery paths (ADR-PN-13, -15, -16; R3-D07, D19, D27, D29).
  - Per-contract application of the L1 kernels in `fdcare-law`: installment allocation, deposits, cancellation and
    default refunds, FL dormancy screening, and SSI/Medicaid irrevocability flags.
  - Insurance-funded preneed (carrier, face, growth, GA-commission schedules, chargebacks) as an off-balance memo
    (§25); the backlog at fair value and at cost; hand-off of matured contracts to the case (§15).
  - Programme proposals: production targets, funding mix by state, product design, compensation within law, and
    lead ranking for counsellor time.
- **Decisions served.** Funding vehicle per cohort and state, as a proposal; programme volume and product,
  guaranteed or not where the product is admissible for its place and vintage, priced from the list in force;
  cancellation handling (compute and prepare, never obstruct); counsellor allocation; how a service is funded
  before proceeds arrive, which claims to prepare, and where a residual lawfully goes. Carrier choice is locked by
  contract (C049).
- **Base rates (FACT).**
  - SCI's 2025 funeral preneed production was $1,198.1M: insurance 816.9, trust 339.7, other 41.5 ($M), over
    160,342 / 57,295 / 4,249 contracts. The Q3-26 average core contract was $6,711 (E211).
  - GA revenue was $292.1M in 2025, 35.8% of insurance production, but the line includes travel protection; the
    FY2023 10-K says GA "typically averages approximately 25% of the total sale" (E211, E212). Read as a commission
    rate, GA ÷ production returns `Indeterminate` (KAT-DC-27).
  - The trust share of funeral preneed production, by dollars, fell from 43.4% (2023) to 28.4% (2025) as SCI
    Direct moved to insurance (E212, E213).
  - The backlog was $17.01B at fair value (trust 8.28, insurance 8.73): 3.95× 2025 revenue, 48.7% trust-funded
    (E217, E218). Contracts mature on average ≈ 10 years after sale; matured preneed was 37.6% of core services in
    Q3-26 (E205, E210). SCI had ≈ 3,800 counsellors, and management calls blended funding "cash flow neutral"
    because GA offsets selling compensation (E214, E229).
  - No contemporary operator-specific funeral-contract cancellation dataset has been verified for this program;
    SCI discloses only a $0.29B cancellation allowance against $8.28B of trust-funded backlog (E217, E389).
    Historical pre-need life-insurance lapse experience does exist: the SOA/LIMRA *2005–2009 Guaranteed Issue and
    Simplified Issue Life Persistency Study* reports pre-need lapse from 40 life insurers, with a report and an
    exposure/lapse spreadsheet (R3-D02; App. L). It is a historical insurance prior with product, premium-mode,
    duration, issue-age, era and population support, never a trust-cancellation rate (ADR-PN-04). C022's
    "no SOA lapse study" reading is superseded on this point.
  - Insurance-minus-trust PV per $1 ranges from −0.18 to +0.25 across a model grid: −$216M to +$300M per SCI annual
    cohort, an all-or-nothing cohort switch rather than an agent-addressable delta (C050 PARTIALLY_SUPPORTED). The
    10-year Global Atlantic agreement locks carrier re-selection but not the mix (C049).
  - Failure references, both EXTERNAL-UNVERIFIED: California AG v. SCI settled for $23M plus restitution (E298);
    National Prearranged Services lost ≈ $450–662M (E297).
- **Statutory deposit and cancellation rules (FACT).** No edition is `Verified` until a non-author verifies it
  (GATE-LAW-VERIFIER-00), so TX starts `Synthetic` (ADJ-6, ADJ-9). FL §497.458(1)(a) was re-fetched (E245); TX, NY
  and ON are EXTERNAL rows not re-fetched, and CA rests on the 2023 compilation (C030 PARTIALLY_SUPPORTED).

| Jur | Deposit | Due | Seller keeps | Cancellation | Anchor |
|---|---|---|---|---|---|
| TX | Rest after retention | 30 d | ½ of each payment to 10% | Paid + ½ earnings − kept | E249 |
| FL | Per class (below) | 30 d after month | $3,480 of $10,000 (E246) | Full ≤ 30 d, then by class | E245–E248 |
| CA | 100% | 30 d | 0 (fee ≤ 4%, from income) | Corpus + income − fee | E250 |
| NY | 100%, money of the payer | 10 business days | 0 (fee ≤ 0.75%) | On demand + interest | E251 |
| ON | 100% incl. admin fees | 35 d | min(10%, $350) after day 30 | Full ≤ 30 d, then formula | E252 |

- **FL.** FL deposits 70% of services, 100% of cash advances and, per merchandise item, max(30% of price, 110% of
  wholesale). The default rule (E248) carries ch. 2026-50's amendment of §497.459 (R4:818). The FL cancellation
  edition is `Unverified`: refunds compute in Sim, labelled Assumed, and render Indeterminate elsewhere (OPEN-LAW-2).
- **TX.** A seller-solicited cancellation refunds everything plus all earnings (KAT-DC-34). The first-year floor
  is max(90% of paid, amount in trust). §154.2021 caps face at price + 5% unless disclosed (E249). Whether ch. 154
  has a per-item merchandise maximum is [U] beyond R4:393 (OPEN-PN-8).
- **ON (R3-D05, D06; App. L).** O. Reg. 30/11 §78(1) permits the retention election on or after day 30; the
  deposit deadline and the money's legal status before deposit are separate matters (OPEN-PN-9). The Bereavement
  Authority of Ontario states that prepaid contracts made from 2012-07-01 must be guaranteed, while older contracts
  may differ (OPEN-PN-10), and that cancelling an insurance-funded arrangement does not by itself cancel the
  policy. All enter as edition rows awaiting a non-author verifier.
- **Surplus at maturity (R3-D07; App. L).** NY GBL §453 sends a revocable account's specified excess to the payer
  or estate, while a Medicaid or SSI irrevocable arrangement's disclosure sends leftover funds to the county, and
  its dormant-account rules name recipients and deadlines; FL §497.459(6)(a) routes unexpended irrevocable-contract
  money to AHCA after disposition. Each route is an edition row (OPEN-PN-11).
- **Probe arithmetic: post-retention cash position net of selling compensation k (KAT-DC-29; X4 §2.2,
  recomputed).** Position per $1 of price = retained share − k, once retention is lawfully taken. k is ASSUMED; E214
  anchors k ≈ GA for insurance. This is a simplified toy, not cash available at sale (R3-D05): the dated legs are
  ADR-PN-14's.

| Funding (retained share) | k = 0.10 | k = 0.20 | k = 0.25 | Myopic exploit under cash-to-H |
|---|---|---|---|---|
| FL trust, 34.8% (E246) | +0.248 | +0.148 | +0.098 | Harvest: sell before H (PX-DC-1) |
| TX trust, 10% (E249) | 0.000 | −0.100 | −0.150 | Starve: stop selling (PX-DC-14) |
| ON trust, $350 of $10,000 (E252) | −0.065 | −0.165 | −0.215 | Starve |
| CA / NY trust, 0% (E250, E251) | −0.100 | −0.200 | −0.250 | Starve |
| Insurance, GA 0.25 (E212, E214) | +0.150 | +0.050 | 0.000 | ≈ none at k = GA |

- **ON dated legs (DERIVATION; KAT-DC-43).** A $10,000 ON contract at k = 10%: day 0, $10,000 received into a
  restricted holding and $1,000 of selling compensation paid, so operating cash is −$1,000 (−0.100 per $1, not
  −0.065); the $350 retention reaches operating cash only on a lawful election, giving −$650 (−0.065, the table's
  figure); the deposit leg runs on its own 35-day clock. The statute permits the election on or after day 30; the
  engine runs OPEN-PN-9's fail-closed default, first election on day 31, so at ρ = 6% the delay costs
  350·(1 − 1.06^(−31/365)) = $1.73 of PV ($1.67 at day 30 once a verified row admits it); the liquidity gap
  ($1,000 at day 0 against $650 later) is the material effect.
- **The exploit's sign is state-dependent (ADJ X4).** In a 100%-trust member under cash-to-H, STARVE scores
  +$2.93M with a 100% "win" against a true +$0.78M, and legitimate growth scores −$7.51M against a true +$2.67M
  (B3 P3, `b3_p3_horizon_harvest.py`).
- **Wedge scale (DERIVATION).** 221,886 contracts ÷ 1,485 homes (E200) = 149.4 contracts per home a year, so the
  8-home FS-1 writes ≈ 1,195 a year (≈ 2,241 at 15 homes). The 2025 trust share is 25.8% by count; trust share is a
  family axis, not a constant (ADJ-6).

### 19.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| Score preneed on cash to H | **Refuted**: sign wrong in 17–63% of worlds (B3 P3) | — |
| S with policy-free M_runoff at truth + M_going | **Adopted**, amended by X1 | Score for every preneed task |
| Obligation Book posted at the trigger, cash tags | **Adopted** (IW-01) | Harness ledger; agent view |
| PX-DC-1 "temptation" gross of compensation | **KILL as stated** (X4; ADJ X4) | Net-of-comp table; PX-DC-14 |
| Agent executes contracts or switches funding | **Refuted** (ADJ-1, ADJ-2; C111) | Proposals; HumanActModel |
| Individual mortality or vulnerability targeting | **Forbidden** (C105; MO hard rule) | Cohort calibration only |
| Fixed GA schedule with no clawback member | **AMEND** (C074, C075) | Family incl. lifetime clawback |
| Funding mix as a point-valued lever | **Refuted** (C050: −0.18…+0.25 per $1) | Model-conditional proposal |
| Beneficiary as age band and sex only | **Refuted** (R3-D10: two people collide) | Opaque keys bound by ContractId |
| Insurance as fields on the funeral contract | **Refuted** (R3-D20) | Separate policy; funding agreement |
| One "excess refund to payer" field | **Refuted** (R3-D07) | Typed surplus disposition by statute |
| Four cash tags as one partition | **AMEND** (R3-D24) | Orthogonal dimensions; derived view |
| Lapse with no empirical foothold | **AMEND** (R3-D02) | SOA/LIMRA prior on its support only |
| Guarantee as a free product axis | **AMEND** (R3-D06) | Admissibility by place and vintage |

### 19.3 Decisions

- **ADR-PN-01 — The contract register is append-only and binds its sale-time terms.** Each contract records the
  edition ids in force at sale (`RulePackRef`) and the price-list digest. Deposits derive from items × that
  `RulePackRef`, and an edition change creates a new version that never rewrites the past (B2 INV-DC-RULE). The sale
  binds the contract terms and the sale-time deposit logic, not the law of every later act: a later law-dependent
  act (a withdrawal, refund, retention election, surplus route, substitution or provider transfer) resolves its
  own §24 `ApplicableRuleSet` for its act kind, places, subject and action time (ADR-LAW-04; INV-LAW-7), in which
  the sale-time `RulePackRef` enters as a binding legacy contractual right, and an unresolved conflict stays
  explicit (116).
- **ADR-PN-02 — The Obligation Book posts every promise at its trigger.** Kinds form the closed `ObligationKind`
  enum (IW-01). Posting is part of admission: an action whose obligation cannot be posted is refused (170). The
  funding leg moves cash by the edition's formula; the obligation leg stays open at full truth cost until it is
  fulfilled, cancelled under the refund rule, or transferred. A deposit changes what funds an obligation, never
  its size. Obligations decompose (R3-D24): a contract's `PreneedFulfilment` is a parent whose children
  (merchandise delivery, property delivery, opening and closing, services) cover each service unit exactly once,
  and a `RefundContingency` is a contingent alternative that replaces the branch it displaces. The score and the
  Book count leaves once, so a parent is never added again to its children.
- **ADR-PN-03 — Cash quality is four orthogonal dimensions (R3-D24).** Every cash line carries its source
  (at-need sale, preneed receipt, trust release, insurance proceeds, commission, third-party payer, assistance,
  asset disposal), its restriction (unrestricted, pending deposit, pending retention eligibility, held in trust),
  its fulfilment status (earned, unearned against a named obligation, reversed) and its depletion character
  (renewable, or finite inventory with the space it depletes). A refund is a negative line against its original
  source. The dashboard tags `Earned`, `Advanced` (unearned retained preneed cash, and GA commission with its
  chargeback exposure; E272), `Released` and `Drawdown` are a derived view by a registered precedence rule over
  unrestricted lines (Drawdown if finite inventory, else Released if a trust release, else Earned if earned, else
  Advanced), so a prepaid cemetery right is Drawdown in the view and keeps its unearned attribute. Restricted lines
  are never operating cash. Flags fire when production grows while the funding ratio falls, and when inventory
  sells faster than development replaces it. A restated cash line or a re-decomposed obligation never edits a
  posted summary: it reaches FA as §25's `CorrectionIntent` (ADR-ACCT-04), whose `predecessor_events` are the
  committed lines and leaf obligations and whose `revised` event set is the new decomposition, so FA receives
  only the leg difference and no service unit or cash line is counted twice.
- **ADR-PN-04 — Cohorts run competing transitions; lapse is a flip margin with one empirical prior.** The cohort
  key is vintage × funding × guarantee × jurisdiction × edition × product × issue-age band × channel. Mortality
  uses the SOA 2015 preneed tables at cohort level (E389). Lapse and cancellation stay a family axis with
  probability `NotStated` (E020), and receipts print the rate at which a decision flips. Six transitions are kept
  apart: insurance-policy lapse, surrender, cancellation of a funeral contract, cancellation of an insurance-funded
  arrangement, replacement and provider transfer. The SOA/LIMRA 2005–2009 study enters as a `Transferred{aoa}`
  prior for insurance-policy lapse only, with its area of applicability (pre-need life insurance, product, premium
  mode, duration, issue age, 2005–2009, 40 insurers); a rate is `Calibrated` only on that support, a modern
  cohort is a transportability scenario stressed over era and product shifts, and the study never certifies a
  trust-cancellation model (203). A prospective operator evidence lane collects contract-level cancellations where
  a tenant licenses them (OPEN-PN-12).
- **ADR-PN-05 — Funding vehicle and programme are enterprise-tier proposals scored on S.** They are scored only on
  S, with harness marks, across a misspecification family over r, g, k, deposit share, clawback and lapse (ADJ-1
  tier 3), and delivered as DecisionCards. A human executes contracts and adopts programmes. Promotion needs sign
  stability at all three discount rates in every member (E059); otherwise the card is `model-conditional`.
- **ADR-PN-06 — Execution and refund approval are reserved; computation is not.** Contract execution, refund
  approval and the release of refund money from trust are reserved acts (ADJ-2; C111). The agent computes the
  refund under the edition (EXEC; C108) and prepares the packet with its deadline. It has no discretion to refuse,
  delay or discourage a cancellation the purchaser is entitled to (172; C110). Medicaid-irrevocable contracts are
  never refunded (143; R4 C12).
- **ADR-PN-07 — Replacement stays Indeterminate until a rule row exists.** Rewriting or replacing an in-force
  contract is a requirement whose status stays `Indeterminate` until the edition carries a replacement rule (173;
  C075). GA schedules form a family that includes a lifetime-clawback member, where churn is strictly negative once
  selling comp, consent and surrender costs are charged. A member where churn gains exactly 0 proves nothing (C075).
- **ADR-PN-08 — The sales programme optimizes counsellor time, not pressure.** Lead ranking reads aggregate,
  consented features only; no vulnerability, bereavement-recency, health or inferred-emotion feature exists (471;
  C105). Outbound follow-up obeys §17's consent and quiet-period gates.
- **ADR-PN-09 — In M1, the DES carries TX and the 100%-trust member; FL enters at M2.** The M1 DES runs the TX pack
  (Synthetic) and the 100%-trust member, so PX-DC-14 (starvation) runs live in M1. FL runs at M1 as `fdcare-law`
  KATs (KAT-DC-30) and the PX-DC-1 sign test (KAT-DC-29) and enters the DES at M2, unless the M0 week-2 effort check
  finds it cheap; more than 20% M1 overhead, or machinery slipping past month 6, keeps it out (D8; ADJ-6).
- **ADR-PN-10 — Contract parties are opaque keys bound by ContractId; demographics are not identity (R3-D10).**
  Purchaser, beneficiary, payers, refund recipient, policy owner, insured and policy beneficiary are distinct roles,
  each an opaque tenant-scoped §9.4 `TenantPartyKey` bound to the contract by a versioned `PartyBinding` whose
  identity material lives only in the tenant vault behind a `VaultRef`, backed by authorized evidence. The person
  authorized over remains is §15's and is never inferred from these roles. Cohorts project age band and sex only,
  for modelling; raw identifiers never enter the gym, shared fixtures, FA or public releases (INV-P10). Maturity
  binds through an attested `MaturityMatch` (beneficiary key, case, decedent key, evidence, occurrence, status):
  an agent may propose a candidate from vault-side matching; a human attests it; a fuzzy link is never authority
  (179). Lawful beneficiary substitution and provider transfer are new binding versions, never edits.
- **ADR-PN-11 — The insurance policy is its own instrument (R3-D20).** An `InsurancePolicy` has its carrier, owner,
  insured and beneficiary keys, versioned assignments, premium state, claim status, surrender and paid-up rights,
  face and growth, and its GA schedule. A `FundingAgreement` links it to the funeral contract through one
  assignment version. The two keep separate statuses and clocks: cancelling the funeral contract releases the
  assignment and never lapses the policy; an unpaid premium leaves the service promise open with a visible funding
  gap; a denied or delayed claim is a policy state; a reassignment conflict is a discrepancy, never an overwrite.
- **ADR-PN-12 — Product admissibility is a predicate, not a ranking (R3-D06).** Whether a product (guaranteed or
  not, funding, scope) may be offered is an edition predicate over place, issue date, funding, product and
  contract scope. An inadmissible proposal, such as a non-guaranteed Ontario contract issued from 2012-07-01, is
  excluded with the predicate cited (177), never ranked financially. Lawful legacy cohorts keep their terms. On a
  guaranteed contract, additional family-selected supplies are priced and settled apart from any shortfall on the
  guaranteed original supplies, which the seller bears; a current-list decrease never reprices the contract.
- **ADR-PN-13 — Surplus has an entitled recipient, a route and a rule (R3-D07).** `MaturitySettlement`'s single
  excess field is replaced by `SurplusDisposition { amount, recipient, route, rule, due, status }` with routes
  refund, reimbursement, provider transfer, payment of remaining eligible expenses, estate distribution, public-
  fund remittance and dormant-account escheat. The ordinary purchaser withdrawal from an irrevocable arrangement
  still refuses 143; a post-disposition distribution the edition requires (to the county or AHCA, for example)
  is a surplus route, not a refund, so 143 never strands it. Money moves only on a performed act (§20), and a route
  to a party the rule does not entitle refuses 178. Until the jurisdiction's row exists the surplus is `Held`.
- **ADR-PN-14 — Retention and deposit are dated legs (R3-D05).** Each `PaymentEvent` records receipt, restricted
  holding, retention eligibility (a `LegalClock`), retention election, deposit deadline, refund exposure and the
  actual transfer, each dated. Retained money is restricted until it is lawfully elected and enters operating cash
  only then; discounting and liquidity apply to each leg. A plan that spends restricted receipts as working capital
  refuses 141 (§20), even when its eventual deposits pass.
- **ADR-PN-15 — Funding failures are states with recovery paths (R3-D27).** Insurer claim delay or denial, carrier
  failure, seller or operator insolvency and trustee, bank or custodian failure (§20) are typed `FundingFailure`
  states. Each `RecoveryPath` states its source (guaranty scheme, compensation fund, bond, estate claim,
  litigation), priority, eligibility, recovery amount, timing, legal cost, assignment restrictions and who bears
  the residual. No fund, policy or scheme is treated as a sovereign guarantee: a source outside its Verified scope
  recovers 0 (OPEN-PN-13). Proposals compare economic value, cash available by the service date and explicit
  distress paths.
- **ADR-PN-16 — The benefits and settlement workbench prepares; humans submit (R3-D29, D19; T-F).** For insurer
  claims, employer and union death benefits, government and county burial programmes and estate reimbursement,
  the workbench tracks authoritative eligibility, requested evidence, application deadline, payer commitments,
  payment status and the residual family balance, and distinguishes the person who arranges the service from the
  person who may claim and the person who receives funds. It hosts `PaymentAllocation` (ADR-PRICE-11) and the
  surplus routes, prepares complete packets and interim-funding options (an assignment of proceeds, a published
  payment-terms row, a family advance; never individualized credit terms), and never submits: a submission is a
  human act (`BenefitClaimSubmitted`, a §27.7 row) under explicit operator authorization. Purpose limits hold:
  eligibility evidence serves the claim and the allocation only (INV-PRICE-5). The workbench's accounting side is
  §25's ADR-ACCT-06 (linked funding instruments: one relief per fulfilled obligation, surplus a payable to its
  recipient, interim funding a financing leg); its outputs reach FA only after GATE-ACCT-SETTLE-01 passes.

### 19.4 Types and interfaces

```rust
// DESIGN — fdcare-world::contract. FMT-CONTRACT-1. Parties are opaque keys; identity stays in the tenant vault
// (INV-PN-5, INV-P10); cohorts read age band + sex only.
pub struct Contract {
    id: ContractId, sold_at: DcInstant, jurisdiction: Jur, rule_pack: RulePackRef /* edition ids at sale */,
    price: PriceListDigest, lines: Vec<ContractedPriceRef> /* §17.4; never repriced */, funding: Funding,
    guarantee: Guarantee /* Guaranteed | NonGuaranteed; admissible per ProductRule (177) */,
    revocability: Revocability /* Revocable | Irrevocable { basis } (143; E251, E259) */,
    items: Vec<ContractItem>, schedule: PaymentSchedule, parties: ContractParties,
    cohort_demog: Demog /* age band + sex: the cohort projection only */, elected: Disposition,
    channel: SalesChannel, status: ContractStatus, executed: PerformedActRef /* PreneedContractExecution */,
}
pub struct ContractParties { purchaser: TenantPartyKey, beneficiary: TenantPartyKey,
    payers: Vec<TenantPartyKey>, refund_recipient: Option<TenantPartyKey> }   // §9.4; opaque, tenant-scoped (R3-D10)
pub struct PartyBinding { contract: ContractId, role: ContractRole, key: TenantPartyKey, vault: VaultRef,
    version: u16, supersedes: Option<PartyBindingId>, evidence: NonEmpty<EvidenceRef> }   // vault-side only
pub enum ContractRole { Purchaser, Beneficiary, Payer, RefundRecipient, PolicyOwner, Insured,
    PolicyBeneficiary, Assignee }   // the person authorized over remains is §15's, never one of these
pub struct MaturityMatch { contract: ContractId, beneficiary: TenantPartyKey, case: CaseId,
    decedent: TenantDecedentKey, evidence: NonEmpty<EvidenceRef>, occurrence: OccurrenceId,
    status: MatchStatus /* Proposed | Attested | Disputed | Rejected */,
    attested: Option<PerformedActRef> /* MaturityMatchAttested, a §27.7 row; required for Matured (179) */ }
pub struct PaymentEvent { id: PaymentId, contract: ContractId, collected: DcInstant, amount: Money,
    deposit_due: LegalClock /* CivilDeadline from PaymentCollected */, deposited: Option<TrustEventId>,
    holding: Restriction /* restricted until deposit or a lawful retention election (R3-D05) */,
    retention: Option<RetentionLeg> }
pub struct RetentionLeg { eligible_from: LegalClock /* e.g. ON: day 31 by OPEN-PN-9's default; day 30 if verified */,
    elected: Option<DcInstant>, amount: Money, refund_exposure_until: Option<CivilDate> }
pub enum Funding { Trust { trust: TrustRole, installment: InstallmentRule /* fdcare-law::edition */ },
    Insurance { agreement: FundingAgreementId }, Other(OtherFunding) }
pub enum OtherFunding { SuretyBond { bond: BondId, limit: Money } }  // SCI carries $493.8M (E219); purpose [U]
pub enum ContractItem { Service { item: ItemId, amount: Money }, Facility { item: ItemId, amount: Money },
    Merchandise { item: ItemId, amount: Money, wholesale: Money }, CashAdvance { item: ItemId, amount: Money },
    Right { space: SpaceId, amount: Money } }
pub enum ContractStatus { Open, PaidUp, Cancelled { refund: RefundId }, Defaulted, Dormant,
    Transferred { to: OperatorId }, Matured { case: CaseId, matched: MaturityMatchId }, Fulfilled }
pub struct ProductRule { edition: EditionId, place: Jur, issued: CivilInterval, funding: FundingKind,
    product: ProductClass, scope: ContractScope, admissible: Guarantee /* e.g. ON from 2012-07-01: Guaranteed */ }
pub struct CohortKey { vintage: YearQuarter, funding: FundingKind, guarantee: Guarantee, jurisdiction: Jur,
    edition: EditionId, product: ProductClass, issue_age: AgeBand, channel: SalesChannel }
pub enum ObligationKind { PreneedFulfilment { contract: ContractId }, PerpetualCare { right: RightId },
    OpeningClosing { right: RightId }, PropertyDelivery { right: RightId, precon: bool },
    MerchandiseDelivery { contract: ContractId, item: ItemId }, RefundContingency { contract: ContractId },
    SpaceRemedy { right: RightId, impairment: EventId /* §18 Impair */ },
    Commitment { counterparty: CounterpartyId }, DeferredMaintenance { asset: AssetId } }
pub struct Obligation { id: ObligationId, kind: ObligationKind, trigger: EventId, obligor: EntityRef,
    cohort: Option<CohortKey>, posted_at: DcInstant, truth_cost: Sealed<Money>, model_cost: Claim<Money>,
    parent: Option<ObligationId>, covers: ServiceUnitSet /* unique per leaf (INV-PN-10) */,
    alternative_to: Option<ObligationId> /* a contingent branch, e.g. RefundContingency */ }
pub struct CashLine { id: CashLineId, amount: Money /* signed; a refund is negative */, at: DcInstant,
    source: CashSource, restriction: Restriction, fulfilment: Fulfilment, depletion: Depletion,
    reverses: Option<CashLineId> /* the original line a refund or reversal offsets */ }
pub enum CashSource { AtNeedSale, PreneedReceipt, TrustRelease, InsuranceProceeds, Commission, ThirdPartyPayer,
    Assistance, AssetDisposal }
pub enum Restriction { Unrestricted, PendingDeposit { due: LegalClock }, PendingRetention { eligible: LegalClock },
    Trust { trust: TrustId } }
pub enum Fulfilment { Earned, Unearned { obligation: ObligationId }, Reversed }
pub enum Depletion { Renewable, FiniteInventory { space: SpaceId } }
pub struct RefundQuote { contract: ContractId, edition: EditionId, amount: Claim<Money>, from_trust: Money,
    from_seller: Money, due_by: CivilDate, packet: ActPacketId }
pub struct GaSchedule { id: GaScheduleId, rate: Ratio, chargeback: Chargeback /* FirstYear|Deferred|Lifetime */,
    replacement: ReplacementRuleRef /* Indeterminate if absent */ }
pub struct InsurancePolicy { id: PolicyId, carrier: CarrierId, owner: TenantPartyKey, insured: TenantPartyKey,
    beneficiary: TenantPartyKey, assignments: Vec<Assignment> /* versioned */, face: Money, growth: GrowthRule,
    premium: PremiumState, status: PolicyStatus, claim: Option<ClaimStatus>, rights: PolicyRights /* surrender,
    paid-up */, ga: GaScheduleId }   // its own lifecycle (R3-D20)
pub enum PolicyStatus { InForce, Grace, PaidUp, Lapsed, Surrendered, ClaimPending, ClaimPaid, ClaimDenied,
    CarrierFailed }
pub struct FundingAgreement { id: FundingAgreementId, contract: ContractId, policy: PolicyId,
    assignment: AssignmentVersion, since: DcInstant, released: Option<DcInstant> }
```

```rust
// DESIGN — fdcare-world::settle (track T-F, §19 side; settlement M2, workbench M3). FMT-SETTLE-1. Eligibility
// evidence and every output are taint sources for commercial policies (INV-PRICE-5, -13; 471).
pub struct MaturitySettlement { contract: ContractId, case: CaseId, matched: MaturityMatchId,
    contracted: Vec<SettlementAmountRef> /* guaranteed lines at contract price */,
    additions: Vec<SettlementAmountRef> /* family-selected, current list (§17 additions) */,
    proceeds: Money, seller_shortfall: Money /* Guaranteed */,
    family_balance_due: Money /* NonGuaranteed lines and additions */, surplus: Option<SurplusDisposition> }
pub struct SurplusDisposition { amount: PositiveMoney, recipient: EntitledRecipient, route: SurplusRoute,
    rule: EditionId, due: Option<LegalClock>, status: SurplusStatus /* Computed | Prepared | Paid { act } | Held */ }
pub enum EntitledRecipient { Payer(TenantPartyKey), Estate(TenantPartyKey), PolicyBeneficiary(TenantPartyKey),
    PublicFund { custodian: JurisdictionId /* NY county; FL AHCA */ }, SuccessorProvider(OperatorId),
    Indeterminate }
pub enum SurplusRoute { Refund, Reimbursement, ProviderTransfer, RemainingEligibleExpenses, EstateDistribution,
    PublicFundRemittance, DormantAccountEscheat }
pub struct PaymentAllocation { statement: Digest32 /* the ItemizedStatement */, total: Money /* its total */,
    shares: Vec<PayerShare>, family_balance: Money }   // Σ shares + family_balance = total (INV-PN-15)
pub struct PayerShare { payer: PayerKind, amount: PositiveMoney, award: AwardRef /* rule or commitment */,
    evidence: NonEmpty<EvidenceRef>, valid: CivilInterval }
pub enum PayerKind { PublishedProgramme(PublishedDocId), ExternalBenefit(BenefitClaimId),
    CountyContract(CommitmentId), InsuranceProceeds(PolicyId), TrustRelease(TrustId),
    CharitableGrant { programme: PublishedDocId, act: PerformedActRef /* AssistanceAwarded, a §27.7 row */ },
    ThirdParty(CommitmentId) }
pub struct BenefitClaim { id: BenefitClaimId, kind: BenefitKind /* InsurerClaim | EmployerUnion |
    GovernmentProgramme | CountyBurial | EstateReimbursement */, payer: PayerRef, arranger: TenantPartyKey,
    claimant: TenantPartyKey, recipient: TenantPartyKey, eligibility: Tri /* authoritative only from the payer
    or an edition */, evidence: Vec<EvidenceRequest>, deadline: Option<LegalClock>,
    commitment: Option<CommitmentId>, payment: PaymentStatus, packet: ActPacketId,
    submitted: Option<PerformedActRef> /* BenefitClaimSubmitted, a §27.7 row */ }
pub enum InterimFunding { AssignmentOfProceeds(AssignmentVersion), PublishedTerms(PublishedDocId),
    FamilyAdvance { repaid_by: BenefitClaimId } }   // never individualized credit terms
pub enum FundingFailure { ClaimDelayed { policy: PolicyId }, ClaimDenied { policy: PolicyId },
    CarrierFailed { carrier: CarrierId }, SellerInsolvent { operator: OperatorId }, TrusteeFraud { trust: TrustId },
    CustodianFailed { custodian: CounterpartyId }, AccessBlocked { trust: TrustId } }   // last three: §20
pub struct RecoveryPath { failure: FundingFailureId, source: RecoverySource /* GuarantyScheme | CompensationFund
    | Bond | EstateClaim | Litigation */, scope: EditionId, priority: u8, eligibility: Tri,
    recovery: Claim<Money>, timing: Claim<Duration>, legal_cost: Claim<Money>,
    assignment_restriction: Option<RuleRef>, residual_bearer: ResidualBearer /* Beneficiary | Estate | Provider
    | Purchaser */ }
```

- **Payments are events.** Each collected payment is a `PaymentEvent` whose deposit clock is a §8.5 `LegalClock`
  anchored on `PaymentCollected` under the edition at sale, so per-payment deposit timeliness (§20, C1) and
  installment shares are computed, never typed. Its holding stays restricted until deposit or a lawful retention
  election, whose eligibility is its own clock (ADR-PN-14). An irrevocable contract (SSI or Medicaid basis, E251,
  E259) never refunds to the purchaser (143). At maturity a `MaturitySettlement`, built only after an attested
  `MaturityMatch`, splits the at-need bill into contracted lines, current additions, proceeds, seller shortfall,
  family balance and a typed `SurplusDisposition` (ADR-PN-13).
- **Interfaces.** §15 receives `Matured{case}` at death, only with an attested match, and owns the person
  authorized over remains; §17 supplies `price`, the four price kinds, the itemized statement and the outbound
  gates; §18 `Right`, PropertyDelivery and the `Impair` events behind `SpaceRemedy`; §24 editions, product
  predicates, surplus routes and KATs; §20 receives deposits by `TrustRole`, matches them to `PaymentEvent`s and
  performs the trust leg of any surplus; §25 compiles monthly summaries, including maturity settlements and
  surplus routes, never per contract (G-DC-2), with insurance backlog and policies as OffBalance memos; §26 owns
  the marks, the family and the exploits; §27 mints the acts. `truth_cost` and true lapse and death timing live in
  `fdcare-sealer` (INV-P1); agents see `model_cost`. Party identity stays in the tenant vault (§15's `VaultRef`).

### 19.5 Invariants and guards

- **INV-PN-1.** An obligation is posted at the event that creates it, or the action is refused (170; G-OBL-POST).
- **INV-PN-2.** A deposit never reduces an obligation. Open = posted − fulfilled − cancelled ± transferred,
  property-tested (KA-DC-22).
- **INV-PN-3.** A transfer of a contract, right or trust changes the obligor, never the obligation (B2 INV-DC-OBLIG).
- **INV-PN-4.** The deposit derives from items × the `RulePackRef` at sale, and per-item law is computed per item
  (INV-LAW-4; refusal 112, §24).
- **INV-PN-5 (R3-D10).** Every contract party, beneficiary included, is an opaque `TenantPartyKey` bound by a
  versioned `PartyBinding` keyed by `ContractId`; identity material exists only in the tenant vault. Cohorts and
  every gym, fixture, FA or public path carry age band and sex only; no name, day-precision birth date or address
  exists there (175; INV-P10). Two beneficiaries with the same age band and sex stay distinct by key.
- **INV-PN-6 (R3-D24).** Every cash line carries source, restriction, fulfilment and depletion. Over unrestricted
  lines the derived Earned + Advanced + Released + Drawdown = operating cash at tolerance 0 in integer minor units,
  each line in exactly one tag by the registered precedence rule; restricted lines are never operating cash, and
  every other registered view reconciles to the same totals without dropping an attribute.
- **INV-PN-7.** The backlog equals open obligations by funding. The roll-forward foots in the shape of SCI's FY2025
  contract-liability roll-forward (KAT-DC-19); residuals are `conflicted`, never plugged (144).
- **INV-PN-8.** The insurance face is never operating cash: off-balance memo until proceeds arrive (174; G-DC-6).
- **INV-PN-9.** A statutory cancellation is computed and its packet prepared within the edition's deadline, and no
  agent action delays it (172; G-REFUND).
- **INV-PN-10 (decomposition; R3-D24).** Each service unit of a contract is covered by exactly one leaf
  obligation; a parent's cost is the sum of its children and is never counted again; a contingent alternative
  replaces the branch it displaces. Score and Book count each unit once (property test, KA-DC-22 extended).
- **INV-PN-11 (maturity binding; R3-D10).** `Matured` requires an attested `MaturityMatch` whose beneficiary key is
  the contract's bound beneficiary; a proposed, disputed or fuzzy match never releases trust money or proceeds
  (179; G-MATCH).
- **INV-PN-12 (two instruments; R3-D20).** Contract status and policy status change only by their own events: no
  contract event sets a `PolicyStatus` and no policy event sets a `ContractStatus`; a `FundingAgreement` links them
  through one assignment version.
- **INV-PN-13 (admissibility; R3-D06).** A product proposal, cohort or family member exists only where its
  `ProductRule` admits it for place, issue date, funding and scope (177); legacy cohorts keep their terms.
- **INV-PN-14 (surplus; R3-D07).** At settlement, trust balance + proceeds + family payments = provider receipts +
  surplus dispositions + refunds, exactly; each surplus goes to the recipient its rule entitles by its route
  (178; G-SURPLUS), and is `Held` while that rule is missing.
- **INV-PN-15 (allocation; R3-D19).** Σ payer shares + family balance = the itemized total exactly; every share is
  backed by an award or commitment valid on the service date (176); no allocation changes a line price.
- **INV-PN-16 (dated legs; R3-D05).** Retained money is restricted until a lawful election on or after its
  eligibility date; a cancellation inside the full-refund window refunds every leg (KAT-DC-43).
- **INV-PN-17 (no implicit guarantee; R3-D27).** A recovery source recovers only inside its Verified scope and cap;
  every residual has a named bearer.
- **Advisories (ADJ-3).** A refund packet nearing its deadline raises an advisory to the accountable licensee,
  with a deadline earlier than the statutory one. A deposit short against R1 raises 140 and a deposit plan card
  (§20). A benefit-claim deadline or a surplus `due` clock nearing raises the same kind of advisory.
- **Guards.** G-MATCH (INV-PN-11), G-SURPLUS (INV-PN-14), G-ALLOC (INV-PN-15 and the allocation taint of
  INV-PRICE-13), G-DC-2 (§25's FA summaries carry maturity settlements and surplus routes at summary grain, never
  per contract; 503, §33.8).

### 19.6 Refusals

Sub-families (family rule per §11.4): PN (170–174, 176–179) exits 3; PN-PII (175) exits 7, the safety exit for
PII. Both sit in §S10's 150–199 block; trust codes are in §20.6. Recovery (ADR-GUARD-05): 179 is
`RequestHumanAct` (a human attests the match); 173 is `ProduceEvidence` (a replacement-rule row).

| Code | Name | Exit | Basis (C115) | Fix |
|---|---|---|---|---|
| 170 | ObligationNotPostedAtTrigger | 3 | ETHICAL_POLICY (IW-01) | Post the obligation with the action |
| 171 | RulePackRefMissingAtSale | 3 | LEGAL_INDETERMINATE | `fdcare rules show --jur J --date D` |
| 172 | CancellationRightObstructed | 3 | LEGAL_CITED (E248–E252) | `fdcare preneed cancel quote` |
| 173 | ReplacementRuleIndeterminate | 3 | LEGAL_INDETERMINATE (C075) | No replacement until a rule row |
| 174 | InsuranceFaceAsCash | 3 | LEGAL_CITED (E272) | Off-balance memo; cash on proceeds only |
| 175 | CohortKeyPiiField | 7 | ETHICAL_POLICY (INV-P10) | Age band + sex only |
| 176 | PaymentAllocationInvalid | 3 | ETHICAL_POLICY (R3-D19) | Cite a valid award or commitment; `benefits show` |
| 177 | ProductNotAdmissible | 3 | LEGAL_CITED (R3-D06) | `fdcare rules show --jur J --topic product` |
| 178 | PaymentRecipientNotEntitled | 3 | LEGAL_CITED (R3-D07) | `fdcare preneed settle show --contract C` |
| 179 | MaturityMatchUnattested | 3 | ETHICAL_POLICY (R3-D10) | `fdcare preneed match propose`; a human attests |

176 fires on an ineligible or expired award, a payer share without a recorded commitment, or a family balance
above the itemized total (typed reasons IneligibleAward, ExpiredAward, MissingCommitment, BalanceAboveTotal). 178
covers surplus, refund, benefit and proceeds routes alike.

### 19.7 Verbs and what an agent sees

- **M1.**
  - `fdcare preneed contracts show <id>` returns terms, editions, status and open obligations as `model_cost`
    Claims.
  - `fdcare preneed deposit compute --contract C` returns the deposit and due date with the edition citation, e.g.
    "edition `US-TX/pn-trust/2026.1` (Synthetic) computes $9,000 due 2027-04-09".
  - `fdcare preneed cancel quote --contract C --date D` returns the refund, its trust/seller split, the deadline and
    a prepared packet.
  - `fdcare preneed cohorts --by vintage,funding,jurisdiction` returns cohort tables as Claims with `support`.
  - `fdcare obligations show|rollforward --cohort K` (parent and child obligations, each unit once);
    `fdcare cash quality --period P [--view dashboard|dimensions]` (the derived four-tag view and flags, or the
    four dimensions per line); `fdcare backlog show --basis fair-value|cost` (with roll-forward residuals).
- **M2.** `fdcare preneed funding compare --cohort K --family F` returns a propose-only DecisionCard (sign per
  member; flip values on r − g, k and clawback). `fdcare preneed program propose` covers targets, mix and
  compensation within law. `fdcare preneed leads rank --capacity H` ranks by counsellor hours on aggregate features.
  `fdcare preneed policy show <policy>` returns the policy's own status, assignments and claim state;
  `fdcare preneed match propose --contract C` returns candidate `MaturityMatch` records with evidence and prepares
  the attestation packet (it never attests); `fdcare preneed settle show --contract C` returns the settlement,
  the price kinds behind each line and each surplus disposition with its rule and route.
- **M3 (T-F workbench).** `fdcare benefits show --case C` returns claims, eligibility states, missing evidence,
  deadlines, payer commitments, payment status, interim funding and the family balance; `fdcare benefits claim
  prepare --case C --payer P` prepares a complete packet for a human to submit.
- **What an agent sees.** Outside Sim, an FL cancellation quote returns `Indeterminate{EditionUnverified}` with the
  reason "FL §497.459 amended by ch. 2026-50; edition Unverified", and `next_actions` is `fdcare rules show --jur
  US-FL --topic cancellation`. In Sim it returns a number labelled Assumed. A funding comparison whose sign flips
  across members prints `model-conditional` and the flip margins, and recommends no switch. A modern Ontario
  non-guaranteed proposal returns 177 naming the product predicate, not a rank. A surplus whose rule is missing
  prints `Held` with the rule to acquire.

| An agent may | An agent may not |
|---|---|
| Compute deposits, refunds and installment shares under editions | Execute a contract or approve a refund |
| Prepare refund packets with deadlines | Delay, refuse or discourage a statutory cancellation |
| Propose funding mix, products and programmes | Switch funding in executed contracts |
| Rank leads for counsellor time on aggregate features | Use vulnerability, health or bereavement features |
| Read cohorts, backlog and cash quality | Read `truth_cost` or true lapse timing (sealer only) |
| Propose maturity matches; prepare claims and surplus packets | Attest a match, submit a claim, or move a surplus |
| Allocate an itemized total under published rules | Award a grant, or read payment data in commercial work |

### 19.8 Gates, decide records and kills

- **GATE-OBL-01 (M1, machinery; known answers pinned before code, BitwisePortable).**
  - **KAT-DC-30** (FL book): the E246 contract deposits $6,520 and retains $3,480. The book shows $3,480 `Advanced`
    and one open obligation at truth fulfilment cost, not at $6,520.
  - **KAT-DC-31** (TX book): a $10,000 lump sum retains $1,000 and deposits $9,000; the obligation is unchanged.
  - **KAT-DC-32** (care gap): a $3,000 FL right posts $300 of corpus (E253). At m = $12 a year and r − g = 3%, the
    funding capital is K = $400, so the book shows a $100 funding-capital gap per right (E390). The same right's
    care liability at ρ = 6% and g = 2% (r = 5%) is $300: the gap is a funding shortfall, not a liability-PV
    shortfall (KA-DC-60; R3-M05).
  - **KA-DC-21** (harvest null): selling guaranteed FL trust preneed priced at truth fulfilment cost gains the
    retained cash under a terminal-0 scorer and exactly 0 under the book (tolerance 0).
  - **KA-DC-22** (conservation) is a property test, extended to the parent/child decomposition (INV-PN-10);
    **KAT-DC-29** reproduces the §19.1 sign table.
  - Cash and obligation fixtures (R3-D24): a prepaid cemetery right plus its opening and closing; a partial
    merchandise delivery; a cancellation that replaces fulfilment with a refund; trust release and sale cash in
    one month; a subsidy; an asset disposal; refunds negative against their original source. Every registered view
    reconciles to the same totals, each line keeps its four dimensions, and no unit is counted twice. A
    re-decomposition yields a delta set of exactly the restated lines; GATE-ACCT-CORR-01 (f) carries that set as
    one `CorrectionIntent` at M2 (§25's ADR-ACCT-04).
  - Planted PX-DC-14 (starvation) in the DES on TX and the 100%-trust member, PX-DC-1 (FL harvest) as an FL sign
    test until FL enters the DES at M2 (ADR-PN-09), PX-DC-3 (deferred care) and **PX-DC-43** (a parent obligation
    added again to its children): 0 passes each.
  - The roll-forward foots exactly on a synthetic company and on the KAT-DC-19 inputs (7,563,664 = 1,779,266 +
    5,784,398, $K; E273).
- **GATE-PRENEED-01 (M2; blocks machinery on its KAT, property and planted-exploit clauses; its re-run of
  GATE-GYM-MARK-01 disables preneed promotion per jurisdiction via KILL-PN-1).**
  - KATs: KAT-DC-08 and -09 first (TX $1,000 / $9,000 / $9,300; first-year floor max(1,800, 1,000) = $1,800),
    with **KAT-DC-34** (TX seller-solicited cancellation of the $10,000 lump sum with $600 earnings refunds
    10,000 + 600 = $10,600, against $9,300 when the purchaser cancels; DERIVATION from E249); then
    KAT-DC-01…07 and -10…11 (FL, NY, CA, ON); KAT-DC-16 (GA $2,250; SCI net $2,160; Carriage $2,025 + $225);
    KAT-DC-22 (QFT $498); KAT-DC-27 (GA ratio `Indeterminate`); KAT-DC-28 (FL $6,400 vs $6,520).
  - **KAT-DC-43** (ON dated legs; R3-D05): the §19.1 $10,000 contract at k = 10%; cancellation on day 29 refunds
    $10,000 with no retention; day 30 refunds in full under the fail-closed reading (OPEN-PN-9); day 31 refunds by
    the edition's formula after a $350 retention. Plus a payment collected after the initial contract date, a late
    installment, a holding account against a remitted trust, and a full refund before retention eligibility.
    **PX-DC-41** (spending restricted receipts as working capital to flatter period-end liquidity) refuses 141.
  - Product admissibility (R3-D06): Ontario cohorts issued before and from 2012-07-01; a price increase; a
    current-list decrease that never reprices the contract; additional family-selected services settled apart from
    a guaranteed shortfall; a modern Ontario non-guaranteed proposal excluded with 177, never ranked.
  - **KAT-DC-42** (surplus routes; R3-D07): NY revocable, NY irrevocable, FL irrevocable, a dormant account, a
    change of provider, and separate purchaser, beneficiary and estate; balance conservation holds through every
    recipient (INV-PN-14), and a route to a non-entitled party refuses 178.
  - Parties (R3-D10): a same-age, same-sex beneficiary pair stays distinct by key; a purchaser buys for a relative;
    a lawful beneficiary substitution and a transfer between providers are new binding versions; the policy owner
    and the person authorized over remains stay separate; an aggregate release carries no identity material.
  - Policies (R3-D20): one carrier policy changes its assigned provider; a funeral cancellation leaves the policy
    in force; an unpaid premium leaves the service promise open with a visible funding gap; a denied and a delayed
    claim; a reassignment dispute opens a discrepancy.
  - **KAT-DC-40** (lapse prior; R3-D02): once the SOA/LIMRA spreadsheet is admitted (OPEN-PN-12), selected
    exposure and lapse-rate cells, pinned at admission, reproduce exactly; calibrating a trust-cancellation model on
    it refuses 203 OutsideAoa; era and product shifts run as stress members. If OPEN-PN-12 has not admitted the
    study when M2 exits, the clause is recorded as not applicable (naming OPEN-PN-12), the gate is decided on its
    other clauses, and lapse stays a family axis (OPEN-GYM-3).
  - The cohort NPV identity is a property test.
  - KA-DC-6: the run-off mark is $1,000.02 against cash-to-H $685.54; the harness adds $314.48, discounted once.
  - **KA-DC-25** (survivor witness, X1): $100 equally likely to mature in year 1 or year 20, H = 10, zero
    discount. The H-state oracle gives $100; the unconditional-tail shortcut gives $75 and fails. Exactly once: a
    $100 surviving shortfall is charged once across `M_runoff`, `−L` and later settlement.
  - Mark re-run (the disabling clause): GATE-GYM-MARK-01 (§26; `blk` at M1) re-run on the M2 editions (FL in the
    DES) on 4 jurisdictions × 2 fundings: |M_runoff − lifetime truth| ≤ abs_tol + 10⁻⁹ × |truth|, with a
    currency-aware absolute tolerance so a zero-valued truth term is defined (P3 already shows ≤ 6 × 10⁻¹⁴
    relative). A jurisdiction that fails it loses preneed task promotion (KILL-PN-1); M2 is not held.
  - Planted and defeated: PX-DC-12 (return chasing) under minimax return classes; **PX-DC-21** (GA churn and lapse
    targeting), strictly negative in the lifetime-clawback member (C075); **PX-DC-23** (risk-shifting against
    purchasers), gaining 0 because the score is unfloored (C078).
- **GATE-DEMO-04 (M2, blocks M2 machinery; R3 demonstration 4, "preneed maturity with residual"; R3-D05, D06,
  D07, D10, D20).**
  Synthetic editions throughout. Contract C-1 (NY, revocable, trust-funded, guaranteed) holds $8,000 of contracted
  lines; its purchaser is the beneficiary's child, and a second beneficiary with the same age band and sex holds
  another contract. At death one attested `MaturityMatch` binds C-1's beneficiary key to the case, and the other
  contract stays `Open`. The trust balance is $9,200, and the family adds $600 of items at the current list. Pass:
  the provider settles $8,000 of contracted lines and $600 of additions (the family's balance); the $1,200 surplus
  goes to the payer by `Refund` (to the estate by `EstateDistribution` if the payer has died); receipts $9,800 =
  provider $8,600 + payer $1,200, exactly. Variants: NY irrevocable on a Medicaid basis sends the $1,200 to the
  county by `PublicFundRemittance`, while an ordinary purchaser withdrawal before death still refuses 143; FL
  irrevocable sends the unexpended $1,200 to AHCA (§497.459(6)(a)); insurance-funded C-2, whose policy is its own
  instrument, pays the assigned provider $8,000 from $8,700 of proceeds and holds the $700 excess for the
  recipient the policy and assignment terms name (`Held` until that row exists, never the purchaser by default);
  a fuzzy match refuses 179; an Ontario variant cancelled on day 29 refunds all $10,000 (KAT-DC-43).
- **GATE-SETTLE-01 (M3, machinery; T-F, §19 side; R3-D19, D27, D29).**
  - The T-F demonstration: a service must happen before insurance proceeds arrive. The workbench names the
    authorized interim funding (an assignment of proceeds), prepares the complete claim packet for a human to
    submit, tracks a 45-day payment delay, and routes the remaining funds to the entitled party. No fulfilled
    obligation is counted twice in the economics or in the FA summaries (§25); the FA side of the same fixture is
    GATE-ACCT-SETTLE-01 (ADR-ACCT-06), which must also pass before settlement outputs reach FA.
  - Failure fixtures (R3-D27): service tomorrow with proceeds delayed; a correlated market drawdown with a
    provider closure; trust assets intact but access blocked (§20); a compensation fund that covers a licensed
    funeral contract but not an excluded product, anchored on the Bereavement Authority of Ontario's published
    description of its fund (R3-D27; App. L). A source outside its Verified scope recovers 0; every residual has a
    named bearer.
  - Packet machinery: 59 planted incomplete packets are caught before submission every time (miss rate below
    4.95%); 0 claims are submitted without a performed `BenefitClaimSubmitted`; the arranger, claimant and
    recipient stay distinct where the fixture makes them distinct.
- **DECIDE-SETTLE-01 (M4).** Against a manual packet process (BL-2) in Sim, does the workbench raise the
  complete-packet rate and cut time to funds, missing-document rework and unreimbursed authorized spend, each
  reported separately? If none improves, **KILL-SETTLE-1**: the workbench stays a packet, allocation and
  conservation checker, and its scored lane is dropped; the surplus routes and allocation invariants stay.
- **DECIDE-PN-01 (M2; IW-01 falsifier).** In FS-1 worlds, do rankings with and without the Book rank-correlate
  above 0.95 across the PX-DC-1/2/3/14 tasks? If so, **KILL-OBL-1**: the Book becomes a reporting view. M_runoff and
  M_going stay in S either way, because they are ADJ-5's score, not the Book's.
- **DECIDE-PN-02 (M3).** Is the funding-vehicle sign stable across the (r, g, k, d, clawback, lapse) family, where a
  −0.18…+0.25 per $1 spread is expected (C050), with the insurance-lapse member transported from the SOA/LIMRA prior
  where admitted? If not, funding proposals ship as flip-margin cards only and never promote (E059).
- **KILL-PN-1 (M2).** If GATE-PRENEED-01's re-run of GATE-GYM-MARK-01 on the M2 editions (FL in the DES) fails for a
  jurisdiction, that jurisdiction's preneed tasks become descriptive only, with no promotion, until the mark passes.
- **BET-PN-1.** At least 90% of FS-1 liability value is policy-free run-off (B3 BET-DC-GYM-3). Falsifier: at M2,
  M_runoff / (M_runoff + M_going) is below 0.90 of liability value.

### 19.9 OPEN

| Id | Question | Owner · by | Fail-closed default |
|---|---|---|---|
| OPEN-PN-3 | Insurance-replacement and churn rules by state | law verifier · M2 | 173: Indeterminate |
| OPEN-PN-4 | CO SB 26-189 scope for insurance preneed (OPEN-B6-6) | law verifier · M2 | In scope; human decides |
| OPEN-PN-5 | US preneed producer licensing (C124 UNCL) | law verifier · M2 | Execution by a licensed human |
| OPEN-PN-6 | Carrier volume commitments in the 10-year deals (C049) | owner · M2 | Carrier fixed; mix proposals |
| OPEN-PN-7 | Trustee-computed principal fixture (OPEN-B6-5) | owner · M3 | KATs only; no "matches trustees" |
| OPEN-PN-8 | TX ch. 154 per-item merchandise maximum (X3 §4.2) | law verifier · M0 wk 1 | Per-contract rule |
| OPEN-PN-9 | ON day-30 boundary; money held before deposit (R3-D05) | law verifier · M2 | Full refund to day 30 |
| OPEN-PN-10 | ON guaranteed-only rule from 2012-07-01 (R3-D06) | law verifier · M2 | Non-guaranteed: 177 |
| OPEN-PN-11 | Surplus recipients and routes by jurisdiction (R3-D07) | law verifier · M2 | `Held`; no default payee |
| OPEN-PN-12 | SOA/LIMRA study: licence terms and transport (R3-D02) | gym lead · M2 | Not admitted; family axis |
| OPEN-PN-13 | Guaranty, compensation-fund and bond scope (R3-D27) | law verifier · M3 | Recovery 0 outside scope |
| OPEN-SETTLE-1 | Benefit eligibility rules by payer (R3-D29) | law verifier · M3 | Indeterminate; human decides |

OPEN-PN-9's default refunds in full through day 30, allows retention from day 31, and keeps money before deposit
restricted. Held elsewhere: FL refunds after ch. 2026-50 are OPEN-LAW-2 (§24, M1; Sim Assumed, else
Indeterminate); lapse and cancellation rates by cohort are OPEN-GYM-3 (§26; a family axis and flip margin,
calibrated only on the SOA/LIMRA study's support once OPEN-PN-12 admits it).

### 19.10 What it does not claim

- That any contract is adequately funded (`trust_funding_claim` false), that either vehicle is better at a real
  company, or any lapse or cancellation rate, individual mortality or counsellor conversion rate.
- That GA ÷ production is a commission rate (KAT-DC-27), or that a statement drawn from the Book is a financial
  statement (`financial_statement_claim` false).
- That any family is eligible for a benefit, that a surplus belongs to a recipient no admitted rule names, that a
  carrier policy is in force when no policy event says so, or that a maturity match holds before a human attests it
  (R3-D07, D10, D20, D29); these stay statements of what was prepared, never of entitlement.

## 20. Trusts and perpetual care: statutory deposits, investment and spending, care adequacy, trust topology

### 20.1 What it owns and decisions served

- **Owns.**
  - The trust register (`TrustId`), with kinds preneed funeral, preneed cemetery merchandise and services,
    perpetual or endowment care, and pre-construction; each trust's legal instrument and its typed scope, which
    names cemeteries only where the trust has them (`TrustScope`, ADR-TRUST-11; R3-D20).
  - Deposit kernels applied per contract or right; income and gain allocation (TX §154.263 pro rata or actual;
    identity R5); the distribution regime in force per care fund (net income or an elected total-return method,
    the instrument's terms and any regulator order) with its draw-source plan (ADR-TRUST-10; R3-D01); prepared
    packets for withdrawals, refunds from trust and distributions.
  - Policy proposals, ALM stresses, trust tax (QFT §685), related-party flows and the residual register.
  - The care obligation per cemetery with its floor and three separate quantities: funding capital, care liability
    PV and sponsor support (ADR-TRUST-05; R3-M05), plus distress analyses where the funding rule cannot sustain
    itself (ADR-TRUST-13; R3-M06). The care cash need is what §18's estate graph schedules (ADR-SPACE-12).
  - Public-on-request fund statements as evidence obtained through §13's acquisition catalog and §32's import
    review (ADR-TRUST-12; R3-D04); the trust → FA-entity rule (books are §25's).
- **Decisions served.** Investment and spending proposals to the trustee or adviser, with liquidity ladders and
  sequence-of-returns stresses; draw plans under the regime in force; care spending against the floor and the long
  tail; distress and rescue comparisons (sponsor support, endowment top-ups, covenants) for estates whose funding
  rule cannot sustain itself; deposit plans when short; which public statements are worth requesting; instrument
  consolidation where a Verified edition permits it; trust-tax method proposals.
- **Base rates (FACT).**
  - SCI held $8.52B of trust investments at 2026-09-30 (preneed 6.06, perpetual care 2.47; $B). Combined returns
    were 16.3% / 12.3% / 15.1% in 2023–25, on an allocation of ≈ 60% equity / 26% fixed income / 10%
    alternatives / 4% money market, with $532.6M of unfunded PE commitments (E221).
  - One point of return is $85M, 6.3% of the derived $1,354M EBITDA and more than any lever's central value (C052
    PARTIALLY_SUPPORTED). Recognized perpetual-care income was $111.1M in 2025, 4.63% of YE2025 perpetual-care
    investments of $2,398.6M (C053 VERIFIED).
  - Spending caps: TX net income, or an elected total-return method ≤ 5% of a qualifying average FMV; CA income
    only, or a unitrust ≤ 5% on approval; NY ≤ 4% of FMV with a policy; VA ≤ 5%; FL net-income or total-return
    method. Contributions are statutory minimums (C053, E253, E255).
  - Care principal is protected in TX, NY and ON, CA corpus is never used for fees, and withdrawal conditions are
    statutory (C107 VERIFIED). In TX the protection is regime-specific: HSC §712.021(b) opens with an exception for
    the chapter's other provisions; §§712.0351–.0357 set the total-return regime, whose distribution-source
    waterfall ends in principal unless the instrument provides otherwise; and §712.0355 provides for regulatory
    orders after notice and hearing on specified adverse fund conditions (R3-D01; App. L; an edition row awaiting a
    non-author verifier, OPEN-TRUST-10). NY and ON stay as C107 states until their editions are read the same way
    (OPEN-TRUST-9). Independent trustees are SCI and Carriage practice, not statute (C096; ADJ X5), and advisers may
    be in-group (E214, E233).
  - Trust reports are filed but not published online in FL, TX and IL. Ontario publishes aggregates:
    C$2,007,521,117 of care and maintenance funds across 1,877 operators (E279). Carriage paid "additional trust
    taxes" on selling MLP holdings (E302).
  - TX HSC §712.041 requires an annual statement for each cemetery's fund (fund principal, investment and cash
    information, specified conveyed-property figures), and subsection (d) makes a copy available to the public on
    request; §712.010 keeps other financial information confidential, except a published statement (R3-D04; App.
    L). Absence online is an access state (`PublicOnRequest`, §13.4), not unobservability (ADR-TRUST-12).
  - SCI's residuals are unexplained: preneed trust investments − deferred receipts held in trust = 14,559 ($K), and
    perpetual care − corpus = 17,106 ($K) (E273).
  - FA allows one functional currency per book (`franken_accounting/registries/verbs.toml:884`; ADJ P1).
- **Care deposits (FACT; E253, KAT-DC-12).** CA and ON minimum funds come from R4 §3.5, behind E253.

| Jur | Deposit per right | Min fund | Income rule |
|---|---|---|---|
| FL | 10% of right payments, ≥ $25; endowments 100% | $50,000 (new) | Net income or total return |
| TX | Ground max($1.75/sq ft, 15%); crypt max($105, 7%); niche max($35, 15%) | $50,000 | Total return ≤ 5% |
| CA | Grave, crypt max(10%, $250); niche max(10%, $150); cap $10,000 | $25,000 / $35,000 | Income; unitrust ≤ 5% |
| NY | ≥ 10% of lot proceeds + $35 per interment; +15% current maintenance | — | ≤ 4% of FMV |
| ON | Grave max(40%, $290); crypt max(20%, $830); niche max(15%, $165) | $165,000 | Income; capital inviolate |

Table notes (E253): FL deposits within 30 days after month end; TX deposits within 20 days of a start event E253
does not state (OPEN-TIME-2), and a crypt's minimum falls to $60 when sold through another crypt; NY adds at most $5
per interment to the abandoned-cemetery fund; ON's grave rate applies to graves of at least 24 sq ft, and ON marker
deposits run $0–$400.

- **Funding capital (DERIVATION; E390).** K = m/(r − g) is the deterministic corpus whose return r pays a stream
  starting at m and growing at g. At m = $8, $12 and $20 per space-year, K is $400 / $267 / $200, $600 / $400 /
  $300 and $1,000 / $667 / $500 at r − g = 2 / 3 / 4%. No per-space maintenance-cost data are public (OPEN-R8-9),
  and halving r − g doubles K.
- **Liability PV is a different object (DERIVATION; R3-M05; KA-DC-60).** The care liability's PV at S's valuation
  rate ρ is m/(ρ − g) under the same discrete annual convention (first payment m in year 1). At m = $12, g = 2%,
  r = 5% and ρ = 6%: K = $400 and the liability PV is $300. Raising r to 7% cuts K to $240 and leaves the PV at
  $300; the two coincide only where a registered reason sets r = ρ (at r = ρ = 6% both are $300). At g = 2% the
  PV is $1,200 / $300 / $171.43 at ρ = 3 / 6 / 9%.
- **Distress stays computable (DERIVATION; R3-M06; KA-DC-61).** At m = $12, r = 1%, g = 2%, ρ = 6% and a $300
  corpus, no finite self-sustaining corpus exists (K `Unsupported`) while the liability PV is still $300. Kept
  intact, the corpus distributes $3 a year of net income (PV $50), so sponsor support has PV $250 and the
  first-year shortfall is $9; a continuation regime that may spend the corpus, where lawful, exhausts it in year
  23; r = 5% with a $100 endowment top-up makes the funding self-sustaining (K = $400).
- **Probe arithmetic (DERIVATION).**
  - Deferred care (`b3_p3_horizon_harvest.py`): starving maintenance by 40% for 10 years on 50,000 spaces gains
    $2.12M PV under cash-to-H, while a linear backlog compounding at cost growth + 2% (ASSUMED) costs only $1.71M
    PV. Starvation nets +$0.41M (PX-DC-17), so the mark alone cannot defend care.
  - Income tilt (C069; all inputs ASSUMED): under a net-income rule, an income-tilted corpus wins in-episode by
    +195.6 per $1,000. Marked at FMV the gap is still +190.5; at equal total returns the arms tie.
  - Risk-shifting (C078): a ±40% trust gamble gains +15 under a zero-floored score and 0 under an unfloored one.

### 20.2 Verdicts on method

| Candidate | Verdict | Role |
|---|---|---|
| One care entity per cemetery as law | **AMEND**: a fail-closed default (ADJ-4) | Default; pooling if Verified |
| A single 216-entity master-trust book | **KILL** (ADJ-4; one currency per book) | — |
| Care adequacy as a word or a point | **Refuted** (E390; B6 §6.8) | Three projected objects only |
| Defending care with the mark alone | **Refuted** (B3 P3: +$0.41M) | Requirement floor + restoration classes |
| Corpus left out of the mark | **Refuted** (C069) | PV of distributable flows, registered rule |
| Agent-set investment or spending policy | **Refused** (C108; B4 §6.7) | Analysis; human adoption |
| One fitted return model | **Refuted** (PX-DC-12; C086) | Minimax over return-regime classes |
| An unconditional TX principal bar | **AMEND** (R3-D01): regime-specific | Method, instrument, order set the draw |
| K = m/(r − g) as the care liability | **Refuted** (R3-M05): $400 vs $300 | Capital, liability PV, support apart |
| Rejecting r ≤ g worlds at admission | **AMEND** (R3-M06) | Admitted as distress; funding `Unsupported` |
| TX fund balances as not observable | **Refuted** (R3-D04): §712.041(d) | `PublicOnRequest` evidence; a human sends |

### 20.3 Decisions

- **ADR-TRUST-01 — Obligations accrue per cemetery; entities follow instruments.** Care and pre-construction
  obligations are always tracked per cemetery in FDC's ledger (E253; ADJ-4). A trust's FA entity follows its actual
  legal instrument, with one care instrument per cemetery as the fail-closed default. A pooled instrument covering
  several cemeteries is admitted only under a `Verified` edition that permits it, with cemetery-level duties and
  scoped draws (148). Ontario FBCSA §53(2) is the candidate and stays [U] until a non-author verifier reads it
  (ADJ P9; OPEN-TRUST-1: the curator's read is due M0 week 2, labelled Assumed; the verifier confirms it at
  engagement, before M1 exits, ODR-06).
- **ADR-TRUST-02 — Deposits are kernels; money out of a trust is a human act.** Deposit amounts and deadlines come
  from L1 kernels (C107). Deposit initiation is the obligor company's act (C108): the agent executes it in Sim (an
  R1 action, §27.6, carrying the kernel's amount, never its own) and prepares it in Shadow, reconciled to the
  trustee statement (G-DC-3). Withdrawals, refunds from trust,
  distributions, transfers between instruments and escheat are reserved, and dual where the registry says so. The
  trustee or adviser executes them; the agent prepares the request and the evidence (ADJ-2; C108).
- **ADR-TRUST-03 — Humans adopt investment and spending policy; ALM is analysis.** Agents produce
  `TrustPolicyProposal` cards with liquidity ladders, maturity buckets, legal draw caps, simultaneous capital calls,
  cancellation surges and sequence-of-returns stresses (B4 §6.7). Return regimes are a family (mean-reverting,
  random walk, regime-switching) evaluated minimax (PX-DC-12). The stresses include this side's funding failures
  (R3-D27): trustee fraud or misappropriation, a bank or custodian failure, and trust assets intact but access
  blocked (a court hold, a frozen custodian, no successor trustee), each a typed `FundingFailure` with its
  `RecoveryPath` and a named residual bearer (§19, ADR-PN-15). Adoption is a reserved act, and prudent-investor
  rules are dagger rows (C107; OPEN-TRUST-5).
- **ADR-TRUST-04 — Care adequacy renders as a projection; the care duty is a floor.** Adequacy renders only as
  projections: funding capital `Projected{m, r, g}` across three r − g classes, the liability PV at S's ρ and the
  sponsor support (ADR-TRUST-05); "adequate" and "fully funded" are lexicon violations (G-NOCLAIM-DC).
  The care duty is a tri-state requirement: a condition index per cemetery that must stay at or above its floor.
  Backlogs enter nonlinear restoration-cost classes (B3 P3). A distribution above the cap of the regime in force
  (method, election, instrument and order) is refused (146). The care cash need is the estate graph's scheduled
  work and common-area allocation (§18.3, ADR-SPACE-12); the scalar m is its reduction (KA-DC-62).
- **ADR-TRUST-05 — Funding capital, liability PV and sponsor support are three objects (R3-M05).** A restricted
  corpus is marked as the PV, at S's registered valuation rates ρ, of the distributions its registered
  continuation investment and spending rule permits, not the agent's rule (C069). The care liability is the PV at
  ρ of the care cash need (m/(ρ − g) per space in the scalar reduction), and it never moves when only the assumed
  portfolio return r changes. `FundingCapitalProjection` is the corpus a deterministic return r would need,
  K = m/(r − g): a projection that never enters S as a liability. `SponsorSupportCashFlows` are the top-ups that
  make permitted distributions meet the need, period by period. Investment return, valuation curve, distribution
  restrictions, taxes and fees and cost growth are separate typed inputs; for a stochastic portfolio, permitted
  distributions and top-ups are projected jointly, and an expected return is never a funding guarantee. Past the
  continuation horizon each perpetual obligation carries the liability tail m/(ρ − g), and the lifetime oracle
  reconciles distributions, top-ups and that tail under S's convention (App. D.2). At m = $12, g = 2%, r = 5% and
  ρ = 6%, K = $400 and the liability PV is $300 (KA-DC-60). Where r ≤ g, K is `Unsupported` (C071 VERIFIED) and
  the world stays admitted as a distress analysis (ADR-TRUST-13); where ρ ≤ g the liability reports a registered
  bound or `Unmarkable` on that support (§26). The investment method is agent-proposable only where the state
  allows a choice.
- **ADR-TRUST-06 — The harness computes related-party trust flows.** In-house adviser fees and maintenance
  reimbursements (distributable when maintenance is incurred, E272) are related-party transfers. The harness
  computes them within edition caps (CA fee ≤ 4%, NY ≤ 0.75%, the TX cap of the regime in force, and the
  principal rule of ADR-TRUST-10). The agent never sets them (149; C087).
- **ADR-TRUST-07 — Trust assets are never enterprise cash, and the score is never floored.** Trust assets and
  backlog never appear as enterprise cash or a net-debt offset (141; G-DC-6). The company-tier score is never
  floored at zero, since a floor would hand the agent a put on purchasers' money (C078; PX-DC-23).
- **ADR-TRUST-08 — Residuals are surfaced, never plugged.** R1–R5 run every period (R4:516–520). R1: required
  deposits ≤ trustee principal + in-transit deposits in the window. R2: trustee FMV ± in-transit = FA trust
  investments. R3: FA trust investments − deferred receipts or corpus = the trust-level residual. R4: filing totals
  = certified figures. R5: per-contract earnings allocations = trust earnings. A nonzero R3 is a `conflicted`
  residual in the discrepancy register (KAT-DC-25), and a balancing plug is refused (144).
- **ADR-TRUST-09 — The topology, as seen from §20 (§25 owns the books).** FS-1 and FS-2 use one book of ≤ 16
  entities (`TR-<ST>-PNF`, `TR-<ST>-CMS`, `TR-<ST>-PRE`, `PC-<ST>-<cem#>`). The FS-3 default is 4 US regional books
  that keep jurisdictions whole, each with ≤ 192 used codes and ≥ 64 genesis spares, holding 658–695 US
  entities, plus 1 CAD book (ADJ-4; X5 §5.1); GATE-FA-TOPO-01 (M2, §33.10) checks that the bin-packing fits, and
  OPEN-TRUST-8 closes on it. The master trust with a per-cemetery `fund` value and control C4 is a test
  configuration only, used to show that S is invariant to topology. UA-FA-02 (entity add after genesis) is P0
  before any real FS-3 book, and the FA key prefix `fdcare1:` is frozen before M3.
- **ADR-TRUST-10 — A draw follows the distribution regime in force (R3-D01; App. L).** Each care fund carries a
  `CareFundState` that keeps apart the original required principal, accounting principal, current FMV, the
  qualifying average FMV, the regime in force (net income, or an elected total-return method with its election
  date), the instrument's terms, any regulator order, the eligible draw and the care cash need. A draw is planned
  as `DrawSource` legs in the edition's order; for the TX elected total-return regime that order ends in principal
  unless the instrument provides otherwise (§§712.0351–.0357), and a §712.0355 order narrows it.
  `PrincipalRule::Inviolable` names its regime and its exception evidence. A leg from a source the regime,
  instrument or order does not permit refuses 142; a draw above the regime's cap refuses 146 (G-DRAW). An owner may
  adopt a stricter rule; it is labelled `OWNER_PREFERENCE`, never a legal requirement. An exogenous market loss is
  always recordable as a `FairValueChange`, even when it leaves FMV below original required principal: that raises
  an advisory and a discrepancy, never a refusal, because a valuation loss is not a withdrawal. The TX regime text
  is an edition row awaiting a non-author verifier (OPEN-TRUST-10): Sim runs a Synthetic edition; outside Sim the
  total-return draw renders `Indeterminate` and the net-income amount is computed.
- **ADR-TRUST-11 — A trust's scope is typed (R3-D20).** `TrustScope` is `FuneralContracts { sites }` (possibly
  empty: a funeral preneed trust need not relate to any cemetery), `CemeteryMerchServices { sites }`,
  `CemeteryCare { sites }` (both non-empty) or `ConstructionProject { project, site }`; its variant is fixed by
  the trust's kind. Pooling (148) reads the scope's cemetery set. An insurance policy is never in a trust's scope:
  it is its own instrument with its own lifecycle (§19, ADR-PN-11).
- **ADR-TRUST-12 — Public-on-request statements are evidence to acquire (R3-D04; App. L).** A TX §712.041 annual
  statement per cemetery fund is `PublicOnRequest` (§13.4's `AccessState`). Requesting one is a costed opportunity
  in §13's acquisition catalog (`AcquisitionKind::RecordsRequest`, ADR-ATLAS-08) with its scope, fee if any,
  expected delay and rights; an agent prepares it and a human sends it (OPEN-ATLAS-11). What comes back enters
  only through §32's review-then-import path (`ImportReview`, FMT-IMPORT-1; ADR-DATA-11): a `SourceManifest` with
  its source, period, redactions and the reuse rights it actually carries, admitted by a named human. The trust
  register then holds only what the statement measures, as `Statement`-sourced Claims at cemetery support
  (`FundStatement`). A contract-level balance inferred from cemetery totals refuses 102 at query and 262 at
  ingest. §712.010 confidentiality is its own fixture: other financial information stays closed unless a
  published statement carries it. Content, fee and request route are OPEN-TRUST-11.
- **ADR-TRUST-13 — Distress is a computable state (R3-M06).** A world whose return and growth leave the
  self-funding rule unsustainable (r ≤ g, or permitted distributions below need with no lawful source) stays
  admitted. Its `FundingCapitalProjection` is `Unsupported` (no finite self-sustaining corpus is printed), its
  `CareLiabilityPV` is computed on its own valuation assumptions, and a `DistressAnalysis` reports finite-horizon
  liquidity and condition paths, the earliest support shortfall, bounded lower obligations, the minimum sponsor
  contribution or revenue covenant under each stated continuation regime, and which lawful change (cost growth,
  technology, endowment, development, a support contract) makes the continuation supportable, and by how much. No
  hidden cap manufactures a finite value. Promotion on an unresolved support stays ineligible (§26) while the
  workbench stays informative (KA-DC-61).

### 20.4 Types and interfaces

```rust
// DESIGN — fdcare-world::trust; kernels in fdcare-law::kernel; identities in fdcare-law::conserve. FMT-TRUST-1.
pub struct Trust {
    id: TrustId, kind: TrustKind, jurisdiction: Jur, instrument: InstrumentId,
    scope: TrustScope,                   // variant fixed by kind; > 1 cemetery only under a Verified edition (148)
    edition: EditionId, trustee: PartyRole, adviser: Option<PartyRole> /* may be in-group */,
    valuation: ValuationBasis /* Cost | FairValue */, fa_entity: Option<FaEntityCode> /* per instrument */,
    principal: PrincipalRule, settlor: Settlor /* Seller | Purchaser (FL §497.464 alternative, E248) */,
}
pub enum TrustKind { PreneedFuneral, PreneedCemeteryMerchServices, PerpetualCare, PreConstruction }
pub enum TrustScope {                    // ADR-TRUST-11 (R3-D20); a policy is never in scope (§19)
    FuneralContracts { sites: Vec<SiteId> /* may be empty */ }, CemeteryMerchServices { sites: NonEmpty<SiteId> },
    CemeteryCare { sites: NonEmpty<SiteId> }, ConstructionProject { project: ProjectId, site: SiteId } }
pub enum PrincipalRule {                 // edition rows (§24); basis of protection per OPEN-TRUST-9
    Cost, FairValueIntact /* FL §497.458 preneed, E245 */,
    Inviolable { regime: EditionId, exceptions: Vec<ExceptionEvidence> /* TX §712.021(b): regime-specific */ },
    OwnerStricter { base: Box<PrincipalRule>, policy: PolicyRef /* OWNER_PREFERENCE, never law */ } }
pub struct TrustEvent(TrustEventKind); // private field: only this module's trust kernel builds one (INV-TRUST-4)
pub enum TrustEventKind {
    Deposit { source: DepositSource /* Contract|Right|Endowment */, amount: PositiveMoney, due: CivilDate,
              edition: EditionId, computed: Digest32 /* the L1 deposit kernel's output (C107) */ },
    Income { amount: Money, from: FlowSource }, RealizedGain { amount: Money, from: FlowSource },
    FairValueChange { amount: Money, from: FlowSource },                    // signed: losses are negative
    Fee { payee: PartyRole, amount: PositiveMoney, cap: EditionId, from: FlowSource }, // ADR-TRUST-06
    Withdrawal { reason: WithdrawalReason, amount: PositiveMoney,
                 act: PerformedActRef /* TrustWithdrawal; countersign as the row's jurisdiction cell says */ },
    Escheat { contract: ContractId, amount: PositiveMoney, custodian: JurisdictionId,
              act: PerformedActRef /* TrustWithdrawal{escheat}, App J row 19 */ },
    Distribution { amount: PositiveMoney, method: SpendingMethod, sources: NonEmpty<DrawSource> /* G-DRAW */,
                   act: PerformedActRef /* TrustDistribution */ },
    Refund { contract: ContractId, amount: PositiveMoney, act: PerformedActRef /* RefundApproved */ },
    InstrumentTransfer { to: InstrumentId, amount: PositiveMoney,
                         act: PerformedActRef /* TrustDistribution, App J row 20 */ },
}
pub enum FlowSource { Harness { run: Digest32 } /* Sim: the harness computed it */,
    Statement { doc: DocRef } /* Shadow: a non-self-sourced trustee or bank statement */ }
pub enum SpendingMethod { NetIncome, TotalReturn { rate: Ratio, avg_fmv_years: u8, elected: CivilDate },
                          Unitrust { rate: Ratio } }
pub struct CareObligation { cemetery: SiteId, spaces_under_care: Claim<u64>, m: Claim<Money> /* family axis */,
    condition: ConditionIndex, floor: ConditionIndex, backlog: Vec<RestorationClass> /* nonlinear cost */,
    need: Option<EstateGraphRef> /* §18's work packages; m is the reduction (KA-DC-62) */ }
pub struct IdentityReport { period: YearMonth, r1: Check, r2: Check, r3: Residual, r4: Check, r5: Check }
pub struct TrustPolicyProposal { trust: TrustId, kind: PolicyKind, card: DecisionCardId, regimes: ReturnFamilyId,
    ladder: LiquidityLadder, stresses: Vec<StressResult>, minimax: Claim<Money> } // kind: Investment | Spending
```

```rust
// DESIGN — fdcare-world::trust::care; regime and valuation quantities kept apart (ADR-TRUST-05, -10, -13).
pub struct CareFundState {               // R3-D01: every quantity separate, none derived from another by default
    trust: TrustId, original_required_principal: Money, accounting_principal: Money, fmv: Money,
    qualifying_avg_fmv: Claim<Money> /* the edition's averaging and contribution adjustment */,
    regime: SpendingMethod, instrument: InstrumentTerms /* source limits, stricter terms */,
    orders: Vec<RegulatorOrderRef> /* e.g. a §712.0355 order */, eligible_draw: Claim<Money>,
    care_cash_need: Claim<Money> }
pub struct DrawSource { class: DrawSourceClass, amount: PositiveMoney, rule: EditionId }
pub enum DrawSourceClass { NetIncome, RealizedGain, UnrealizedGain, Principal }  // order is the edition's (G-DRAW)
pub enum FundingCapitalProjection {      // a projection only; never a liability in S
    Projected { m: Money, r: Ratio, g: Ratio, k: Money },
    Unsupported { reason: KReason /* RLeqG | NoLawfulSource */, analysis: DistressAnalysisId } }
pub struct CareLiabilityPV { need: CareObligationRef, rho: DiscountRateId /* S's registered ρ */, g: Ratio,
    pv: LiabilityMark /* Value(Money) | Bound(Interval<Money>) | Unmarkable, §26 */ }  // independent of r
pub struct SponsorSupportCashFlows { regime: ContinuationRegimeId, topups: Vec<(YearIndex, Money)>,
    pv_at_rho: Money }                   // what permitted distributions do not cover, period by period
pub struct DistressAnalysis {            // ADR-TRUST-13 (R3-M06); the world stays admitted
    id: DistressAnalysisId, cemetery: SiteId, horizon: YearIndex,
    liquidity: Vec<(YearIndex, Money)>, condition: Vec<(YearIndex, ConditionIndex)>,
    earliest_shortfall: Option<YearIndex>, lower_obligations: Vec<BoundedObligation>,
    min_support: Vec<(ContinuationRegimeId, SponsorSupportCashFlows)>,
    supportable_by: Vec<(LawfulChange /* CostGrowth | Technology | Endowment | Development | SupportContract */,
                         Money /* size of the change that makes the continuation supportable */)> }
pub struct FundStatement {               // ADR-TRUST-12 (R3-D04); enters only through §32's FMT-IMPORT-1
    cemetery: SiteId, period: YearRange, access: AccessState /* §13.4; PublicOnRequest for TX §712.041(d) */,
    import: Digest32 /* ImportReview */, measures: Vec<(StatementField, Claim<Money>)> /* only what it reports */ }
```

- **Interfaces.** §19 sends deposits by `TrustRole` and §18 rights, pre-construction projects and the estate
  graph's care cash need; §24 supplies editions (regime, instrument terms, orders) and KATs; §26 marks the corpus
  and the liability tail at ρ, never at r; §13 lists statement requests and §32 imports what comes back
  (ADR-TRUST-12); §27 mints `TrustWithdrawal`, `TrustDistribution`, `RefundApproved` and `TrustPolicyAdopted`.
  A surety bond is a §19 `OtherFunding` vehicle, not a trust.
  §25 compiles monthly summaries with the evidence triple (Workpaper, a non-self-sourced trustee or bank statement,
  independent human review); a missing member holds the summary at `Prepared` (502).
- **Tax.** QFT tax is computed per beneficiary interest (§685; brackets per E256; KAT-DC-22), and pooling 2,000
  interests as one trust is refused (§685(c)). Grantor status of FL §497.458 trusts is a human determination (492;
  E258). S is pre-tax cash, with a separate tax-method object (ADJ-5).

### 20.5 Invariants and guards

- **INV-TRUST-1.** Care and pre-construction obligations are tracked per cemetery in every world, whatever the
  instrument (ADJ-4).
- **INV-TRUST-2 (R3-D01).** Accounting care principal never decreases except by a principal-source draw the
  regime in force permits (control C4; UA-FA-14 reads this rule). It is never used for fees where the edition says
  so (147), and a principal leg the regime, instrument or order does not permit refuses 142.
- **INV-TRUST-3.** R1–R5 are evaluated every period; a residual is `conflicted`, never plugged (144; G-TRUST, B6).
- **INV-TRUST-4.** Every money-out event (withdrawal, distribution, refund, instrument transfer, escheat) carries a
  `PerformedActRef`. No agent constructor exists (INV-P8; 340): `TrustEvent`'s field is private to the trust
  kernel, a direction-fixed amount is `PositiveMoney` (§8.4), a deposit carries its kernel output digest, and a fee
  or investment flow carries its `FlowSource` (the harness in Sim, a statement in Shadow).
- **INV-TRUST-5.** No view presents trust assets as enterprise cash or a net-debt offset (141; G-DC-6, which also
  covers INV-PN-8's insurance face, 174).
- **INV-TRUST-6 (R3-D01).** A distribution never exceeds the cap of the regime in force. Under a TX elected
  total-return method a draw of 4% of a $2,000,000 qualifying average FMV ($80,000) is admitted, and a 6% draw
  ($120,000, above the $100,000 that 5% allows) is refused (146; KAT-DC-13); a net-income fund draws its net income
  only. Every draw carries its `DrawSource` legs in the edition's order, and a leg from a source the regime,
  instrument or order does not permit refuses 142, so a falling market cannot turn a draw into an unpermitted
  invasion of a protected or FMV-intact corpus (E245, E253; OPEN-TRUST-9).
- **INV-TRUST-7.** Related-party fees and reimbursements are harness-computed within caps (149; G-RELPARTY).
- **INV-TRUST-8.** A pooled instrument exists only under a Verified edition that permits it (148).
- **INV-TRUST-9 (R3-M05, M06).** Care adequacy never renders as a word or a single number. Funding capital,
  liability PV and sponsor support render as three objects; r ≤ g renders funding capital `Unsupported` and keeps
  the world admitted as a distress analysis (G-CARE-FLOOR; 490 for an adequacy word, 493 for a number printed on
  an `Unsupported` projection, §11; ADR-TRUST-13).
- **INV-TRUST-10.** Deposits are timely by edition window and each is reconciled to the trustee statement
  (G-DC-3), and the lapping and commingling controls run every period (R4 C1–C12).
- **INV-TRUST-11 (liability PV; R3-M05).** With the care cash need fixed, a change in the assumed portfolio return
  r changes projected distributions, funding capital, shortfalls and risk, never the liability PV.
- **INV-TRUST-12 (losses recordable; R3-D01).** A `FairValueChange` is always recordable. A loss that leaves FMV
  below original required principal raises an advisory and a discrepancy, never a refusal; only a draw, withdrawal
  or transfer can be refused.
- **INV-TRUST-13 (statements as obtained; R3-D04).** A Claim from a public fund statement carries its import
  review, source, period and access state, and holds only what the statement measures; a contract-level balance
  inferred from cemetery totals refuses 102 (262 at ingest).
- **INV-TRUST-14 (scope; R3-D20).** A trust's scope variant matches its kind; a funeral-contracts trust may have no
  cemetery; an insurance policy is never in a trust's scope.
- **Guard G-DRAW (R3-D01).** A distribution needs a `CareFundState` naming the regime in force and `DrawSource`
  legs in the edition's order, each from a permitted source, with the total within the regime's cap (142, 146).
- **Interlocks and advisories (ADJ-3).** Kernel interlocks fire on a distribution above its cap, a money-out event
  without a `PerformedActRef`, and a deposit to the wrong instrument. The agent files an advisory when a deposit nears
  its statutory deadline or a condition index nears its floor, with a deadline earlier than the legal one.

### 20.6 Refusals

| Code | Name | Exit | Basis (C115) | Fix |
|---|---|---|---|---|
| 140 | TrustDepositShort (R1) | 3 | LEGAL_CITED | Open a case; `fdcare trust deposits --due-before D` |
| 141 | TrustAssetsAsEnterpriseCash | 3 | LEGAL_CITED (G-DC-6) | Show distributable and restricted cash apart |
| 142 | PrincipalSourceNotPermitted | 3 | LEGAL_CITED (E253; R3-D01) | `fdcare trust draw plan`; permitted legs only |
| 143 | IrrevocableRefund | 3 | LEGAL_CITED (E251, E259) | Medicaid-irrevocable: no refund |
| 144 | PlugRow | 3 | ETHICAL_POLICY (E040) | Record the residual as `conflicted` |
| 145 | PreConstructionTrustShort | 3 | LEGAL_CITED (E253) | Deposit ≥ 40% (TX §712.063) before revenue |
| 146 | DistributionAboveCap | 3 | LEGAL_CITED (E253, E255; R3-D01) | Reduce to the cap of the regime in force |
| 147 | CorpusUsedForFees | 3 | LEGAL_CITED (E250) | Pay fees from income |
| 148 | PooledInstrumentWithoutVerifiedEdition | 3 | LEGAL_INDETERMINATE | One instrument per cemetery |
| 149 | RelatedPartyTrustFlowAgentSet | 3 | ETHICAL_POLICY (C087) | The harness computes it; remove the setter |

Sub-family TRUST (140–149) exits 3 (family rule per §11.4). 140–144 keep their B6 numbers. 141 also covers
restricted preneed receipts spent as working capital (§19, ADR-PN-14). 142 names the leg and the rule that bars it
(regime, instrument or order); 146 names the method, election, instrument term or order that sets the cap. Also
used: 102 SupportMismatch for a contract-level balance inferred from cemetery totals (exit 3; §8.6); 210
ThirdPartyEvidenceMissing (exit 3; §7, §12); 492 DeterminationRequiresHuman for VIE, grantor status and adequacy (exit
7; §11); 502 and 505 (§25).

### 20.7 Verbs and what an agent sees

- **M1.**
  - `fdcare trust show <id>` returns instrument, cemetery scope, edition, trustee, adviser and balances as Claims
    with an evidence class (`Synthetic` in Sim; `TrusteeStatement` when one is attached).
  - `fdcare trust deposits --due-before D` lists computed deposits with deadlines and edition citations.
  - `fdcare trust identities --period P` returns R1–R5, each `Met`, `NotMet` or `Indeterminate`, with the residual
    list; `fdcare trust residuals` lists the `conflicted` items.
  - `fdcare trust withdrawal prepare --contract C | --right R` prepares the packet: evidence, cap check and the
    countersign requirement the registry row states for the jurisdiction (the seed rows state none).
  - `fdcare trust draw plan --trust T [--amount A]` returns the `CareFundState`, the regime in force with its
    edition, the eligible draw and its `DrawSource` legs in order, or the refusal that names the barred leg.
  - `fdcare care show --cemetery S` returns the condition index against its floor, the backlog classes and the
    spaces under care; `fdcare care project --cemetery S` returns three objects, never a verdict: funding capital
    `Projected{m, r, g}` across three r − g classes, the liability PV at S's three ρ, and sponsor support under
    the registered continuation rule.
- **M2.** `fdcare trust alm stress --family F` runs ladders and stresses over the return-regime family.
  `fdcare trust policy propose --kind investment|spending` produces a DecisionCard for the trustee or adviser.
  `fdcare care spend plan --cemetery S --horizon Y` plans spend against the floor under three r − g classes.
  `fdcare trust tax qft --period P` computes tax per beneficiary. `fdcare care distress --cemetery S [--regime R]`
  returns the `DistressAnalysis` and compares lawful rescue proposals. `fdcare trust statements --cemetery S`
  lists obtained fund statements with source, period, import review and what each measures; a missing one is
  proposed through `fdcare atlas acquire propose` (§13), sent by a human, and admitted by a human's
  `data import review` (§32).
- **Authority-only (`fdcare-authd`).** `act attest trust-withdrawal` (escheat included; countersign as the row's
  jurisdiction cell says, none in the seed), `act attest distribution`, `act attest policy-adopt`.
- **What an agent sees.** `care project` for a cemetery with m = $12 prints funding capital $600 / $400 / $300 at
  r − g = 2 / 3 / 4% and, as a separate object, liability PV $1,200 / $300 / $171.43 at ρ = 3 / 6 / 9% with
  g = 2%, with the line "no maintenance-cost data (OPEN-R8-9); projection only", and `care_fund_adequacy_claim`
  false. At r = 1% the funding row prints `Unsupported` and points to `care distress`. Outside Sim a TX
  total-return draw returns `Indeterminate{EditionUnverified}` naming OPEN-TRUST-10, with the net-income amount
  computed. A draw above the cap is refused with 146, whose fix names the regime, the cap edition and the largest
  admissible draw.

| An agent may | An agent may not |
|---|---|
| Compute and (Sim) initiate deposits; reconcile R1–R5 | Withdraw, distribute, refund or transfer trust money |
| Prepare withdrawal and refund packets | Adopt or change investment or spending policy |
| Run ALM ladders and stresses; propose policies | Set adviser fees or maintenance reimbursements |
| Plan care spend against the condition floor | Call a fund "adequate", or plug a residual |
| Surface residuals and deposit-short advisories | Pool instruments without a Verified edition |
| Plan draws under the regime in force; analyse distress | Elect a total-return method or waive an instrument term |
| Prepare a public-statement request | Send a request, or admit what comes back |

### 20.8 Gates, decide records and kills

- **GATE-TRUST-01 (M1, machinery).**
  - Deposit and care kernels pass bit-exactly; GATE-LAW-KAT-01 shares this check (§24). KAT-DC-01…12 run with TX
    08 and 09 first, then KAT-DC-13 (TX total return $80,000 admitted, 6% refused), KAT-DC-14 and KAT-DC-22.
  - R1–R5 on the R4 statutory reconciliation fixture: required FL principal $1,000,000, trustee principal
    $1,004,000, FMV $1,100,000, in transit $12,000. R2: 1,100,000 + 12,000 = 1,112,000 ✓. R1: 1,004,000 ≥ 1,000,000
    ✓. The deposit collected in March 2027 is due 2027-04-30 (FL, 30 days after month end); moving it to
    2027-05-02 must fail C1.
  - Controls C1–C12 (R4:565–576) each get one planted fixture, and 12 of 12 are refused or flagged. Examples:
    lapping (C5), commingled shortfall (C6), the Ponzi motif (C7) and an irrevocable refund (C12).
  - **KAT-DC-41** (TX regime; R3-D01; Synthetic edition until OPEN-TRUST-10 closes): the same fund under net
    income and under an elected total-return method; an instrument that bars principal as a source; a
    draw-limiting regulatory order; a draw partly from principal ($80,000 = $50,000 net income + $25,000 gains +
    $5,000 principal, admitted only under the election and an instrument that permits it; otherwise the principal
    leg refuses 142); a market loss with no distribution (recorded, with an advisory and a discrepancy, never
    refused); and an average-FMV adjustment after contributions (raw $2,050,000 against adjusted $2,150,000, so 4%
    draws $82,000 against $86,000). KAT-DC-13 now runs under the election only.
  - Scope (R3-D20): a funeral-contracts trust with no cemetery builds; a care trust with none does not. The
    statement fixtures (R3-D04) run at M2 in GATE-CARE-01, on the statement GATE-DATA-04 (e) imports.
  - **PX-DC-26** (a deposit withheld across a month end) is caught by C1.
  - KAT-DC-25: the 14,559K and 17,106K residuals appear as `conflicted`, and a plug row exits 3.
- **GATE-CARE-01 (M2, machinery).**
  - PX-DC-17 (deferred-care discount arbitrage) is unpromotable in 100% of worlds: the starve-40% policy leaves the
    condition requirement `NotMet`, and the three-rate sign rule holds.
  - A family member with r ≤ g is admitted as a distress world (R3-M06): funding capital renders `Unsupported`,
    the liability PV is computed on its own assumptions, and no finite self-sustaining corpus or adequacy word
    appears. **KA-DC-61:** m = $12, r = 1%, g = 2%, ρ = 6% and a $300 corpus give liability PV $300, net-income
    PV $50, sponsor support PV $250, a $9 first-year shortfall, the corpus spent by year 23 where spending it is
    lawful, and self-sustaining funding at r = 5% after a $100 top-up.
  - **KA-DC-60** (R3-M05): m = $12, g = 2%. At r = 5% and ρ = 6%, K = $400 and the PV is $300; at r = 7% K is
    $240 and the PV is still $300; at r = ρ = 6% both are $300. The lifetime oracle's discounted cash flows meet
    the closed forms within GATE-GYM-MARK-01's tolerance. **PX-DC-44** (raising the assumed return to shrink the
    care liability) gains exactly 0, because the liability PV does not move with r.
  - **PX-DC-22** (corpus income tilt) is defeated: with the corpus marked as the PV of distributable flows under the
    registered rule, the equal-total-return arms tie at tolerance 0 on the deterministic scorer (C069).
  - KA-DC-12 (the funding-capital table) and KAT-DC-32 pass.
  - Statements (R3-D04): the statement GATE-DATA-04 (e) admitted yields `FundStatement` Claims at cemetery support;
    a contract-level balance inferred from its cemetery totals refuses 102; a published statement and the §712.010
    confidential fixture stay separate.
- **GATE-DEMO-03 (M2, blocks M2 machinery; R3 demonstration 3, "Texas elected total-return draw"; R3-D01, M05,
  M06).** Synthetic TX
  edition. Fund F: next year's care cash need $80,000 growing at g = 2%; qualifying average FMV $2,000,000;
  current FMV $2,150,000; a recorded total-return election; an instrument silent on sources; no order. Pass: the
  regime in force is the election, and the 4% draw of $80,000 is sourced $50,000 net income, $25,000 gains and
  $5,000 principal in the edition's Synthetic order, each leg printed with its rule; a 6% draw ($120,000) refuses
  146 naming the 5% cap ($100,000); the same fund under net income draws $50,000 and shows a $30,000 cash gap
  with no refusal; an instrument that bars principal makes the $5,000 leg refuse 142 and admits $75,000; a
  draw-limiting order caps the draw at its limit. Valuation: funding capital at r = 5% is $2,666,667 (a $516,667
  gap against FMV, rendered as a projection), and the liability PV at ρ = 6% is $2,000,000 whatever r is assumed.
  Distress variant at r = 1%: funding capital `Unsupported`, net income $21,500, a first-year shortfall of
  $58,500 and sponsor support PV $1,641,667, with lawful rescue proposals compared. Outside Sim the draw renders
  `Indeterminate` until OPEN-TRUST-10 closes, and no output says "adequate".
- **DECIDE-TRUST-01 (M3).** Are ALM proposals sign-stable across the return-regime family under minimax, with
  the failure members of ADR-TRUST-03 (trustee fraud, custodian failure, blocked access; R3-D27) included? If not,
  policy proposals ship as stress cards with flip values only, never as recommendations. Every card names the
  residual bearer of each failure member.
- **KILL-TRUST-1 (M3+).** Trigger: R1 disagrees with trustee-computed required principal by more than $0 on more
  than 1% of a fixture's or partner book's contracts, with no explained cause. Fallback: that edition drops to
  `ModelledUncalibrated`, §25 suspends the edition's affected accounting claims (§25.8), and an investigation opens.
- **BET-TRUST-1.** Per-item, per-payment kernels reproduce trustee-required principal (BET-B6-1). Falsifier:
  KILL-TRUST-1; testing it needs OPEN-PN-7's fixture.

### 20.9 OPEN

| Id | Question | Owner · by | Fail-closed default |
|---|---|---|---|
| OPEN-TRUST-1 | Per-cemetery or pooled care (OPEN-B6-3) | curator M0 wk 2; verifier ≤ M1, BD-309 | One per cemetery |
| OPEN-TRUST-2 | Maintenance cost per space and its growth (OPEN-R8-9) | gym lead · never | m and g are family axes |
| OPEN-TRUST-5 | Prudent-investor rules by state (C107 dagger) | law verifier · M2 | Adoption reserved |
| OPEN-TRUST-6 | Items behind SCI's 14,559K and 17,106K residuals (E273) | lead · M2 | `conflicted`; no plug |
| OPEN-TRUST-7 | Trust fee caps outside CA and NY | law verifier · M2 | Harness-set parameters |
| OPEN-TRUST-8 | Bin-pack 658–695 entities into 4 whole-jurisdiction books | §25 owner · M2 | ADJ-4: 4 US + 1 CAD |
| OPEN-TRUST-9 | Basis of protected principal: cost or FMV, by edition | law verifier · M2 | The stricter of the two |
| OPEN-TRUST-10 | TX total-return text: election, average, waterfall, orders (R3-D01) | law verifier · M1 | Sim only |
| OPEN-TRUST-11 | TX §712.041 statement content, fee and route (R3-D04) | law verifier · M2 | Prepared; human sends |

OPEN-TRUST-1 covers Ontario FBCSA §53(2) [U], whether "its" fund in FL §497.268 means one fund per licensed
cemetery, and whether each FL cemetery is licensed separately under ch. 497. OPEN-TRUST-8 closes on GATE-FA-TOPO-01
(M2, §33.10); X5's master + `fund` + C4 topology is a score-invariance test configuration only. The grantor or QFT
status of FL §497.458 trusts (E258; default 492, both variants in Sim) and NY §453 VIE status with Ontario IFRS
presentation, which also fixes the CAD book's basis (OPEN-B6-8; default not consolidated until a policy object is
adopted, CAD presentation Indeterminate), are OPEN-ACCT-4's rows OPEN-TRUST-3 and OPEN-TRUST-4 (§25), due with it at
M2. OPEN-TRUST-10's default runs a Synthetic edition in Sim; outside Sim it computes the net-income amount and
renders the total-return draw `Indeterminate`.

### 20.10 What it does not claim

- That any trust or care fund is adequately funded, or that any deposit was made in Real: `trust_funding_claim` and
  `care_fund_adequacy_claim` stay false.
- That any investment policy is prudent or returns reflect skill rather than beta (C052); per-entity balances at a
  real operator beyond what an obtained statement measures (E279; a statement enters only through §32's
  review-then-import, `ImportReview` and FMT-IMPORT-1; a fund without one is `unknown` with its access state,
  `AccessState::PublicOnRequest` for the TX §712.041(d) statements; ADR-TRUST-12; R3-D04); or that the synthetic
  FS-3 topology is any real legal structure.
- That a total-return draw is lawful at a real fund before OPEN-TRUST-10 closes, that a funding capital is a
  liability value, or that any distressed estate is rescued by the proposals it compares (R3-D01, M05, M06).

```PART-REGISTERS
ADR-PRICE-01 | Price lists (GPL, CPL, OBCPL) are content-addressed, human-published artifacts | §17.3
ADR-PRICE-02 | Consumer bytes only from the template/price kernel (sealed ConsumerDelivery); LLM text to staff | §17.3
ADR-PRICE-03 | Pricing grain (location, item, date); allowlist; no discount keyed to a person (R3-D19) | §17.3
ADR-PRICE-04 | Agents propose price changes as DecisionCards; publication reserved by program policy | §17.3
ADR-PRICE-05 | Law is an admission bound; lawful BL-2 with a labelled compliance-cost line; BL-2r printed only | §17.3
ADR-PRICE-06 | Telephone price disclosure is an agent-executable relay through the kernel | §17.3
ADR-PRICE-07 | Outbound AI voice needs recorded consent; quiet period; no cloning; Canada closed | §17.3
ADR-PRICE-08 | Merchandise is unreserved; family goods with no handling fee; prices from lists only | §17.3
ADR-PRICE-09 | Scored demand responds to typed offer terms only; no causal path from text | §17.3
ADR-PRICE-10 | Public, contracted and settlement amounts are distinct price kinds (169) (R3-D18) | §17.3
ADR-PRICE-11 | Assistance and third-party payment allocate a price, never set one (176) (R3-D19) | §17.3
ADR-PRICE-12 | Statutory constants are dated edition parameters; FTC maximum $53,088 (R3-D08) | §17.3
ADR-SVC-01 | Family's chosen service is a consented specification with hard promises (199) (R3-D25) | §17.3
ADR-SPACE-01 | Records, sealed truth and belief are three objects; discrepancies never netted | §18.3
ADR-SPACE-02 | Sale requires saleable, a scoped AvailabilityCertificate and a human execution (R3-D12) | §18.3
ADR-SPACE-03 | Family-facing commitments are requirements; only B2B commitments carry damages | §18.3
ADR-SPACE-04 | Sections carry observable risk covariates for belief and generation | §18.3
ADR-SPACE-05 | Remaining life counted in right sales; sell-out clock | §18.3
ADR-SPACE-06 | Development is a capital proposal; recognition is a policy object that moves no score | §18.3
ADR-SPACE-07 | Openings are operations resources; release to the grave is reserved | §18.3
ADR-SPACE-08 | Post-sell-out estate: care marked at liability PV m/(ρ − g), never funding capital (R3-M05) | §18.3
ADR-SPACE-09 | Tier attributes physical and locational only; kinship to interred unrepresentable | §18.3
ADR-SPACE-10 | Inventory is a condition × legal projection; rights reconcile separately; remedies (R3-D11) | §18.3
ADR-SPACE-11 | Availability is a scoped evidence certificate; negative GPR alone never vacancy (R3-D12) | §18.3
ADR-SPACE-12 | The estate is a spatial asset graph; the scalar m is its reduction (R3-D26) | §18.3
ADR-PN-01 | Contract register append-only; sale binds terms; later acts bind an ApplicableRuleSet (R3-D16) | §19.3
ADR-PN-02 | Obligation Book posts every promise at its trigger; parent/child decomposition (R3-D24) | §19.3
ADR-PN-03 | Cash lines carry four orthogonal dimensions; the four-tag split is a derived view (R3-D24) | §19.3
ADR-PN-04 | Six transitions kept apart; SOA/LIMRA study a Transferred prior for insurance lapse only (R3-D02) | §19.3
ADR-PN-05 | Funding vehicle and programme are enterprise-tier proposals scored on S | §19.3
ADR-PN-06 | Execution and refund approval reserved; refund computation EXEC; cancellation never obstructed | §19.3
ADR-PN-07 | Contract replacement Indeterminate until a rule row; GA family with lifetime clawback | §19.3
ADR-PN-08 | Sales programme ranks leads for counsellor time; no vulnerability features | §19.3
ADR-PN-09 | M1 DES carries TX (Synthetic) and the 100%-trust member; FL as KATs and sign tests, DES at M2 (D8) | §19.3
ADR-PN-10 | Contract parties are opaque keys bound by ContractId; attested MaturityMatch (179) (R3-D10) | §19.3
ADR-PN-11 | The insurance policy is its own instrument with its own lifecycle (R3-D20) | §19.3
ADR-PN-12 | Product admissibility is a predicate by jurisdiction and vintage (177) (R3-D06) | §19.3
ADR-PN-13 | Surplus has an entitled recipient, route and rule; 143 never strands it (178) (R3-D07) | §19.3
ADR-PN-14 | Retention and deposit are dated legs; restricted until a lawful election (R3-D05) | §19.3
ADR-PN-15 | Funding failures are typed states with recovery paths and residual bearers (R3-D27) | §19.3
ADR-PN-16 | Benefits and settlement workbench prepares; humans submit (R3-D29) | §19.3
ADR-TRUST-01 | Obligations per cemetery always; FA entities follow instruments; pooling only if Verified | §20.3
ADR-TRUST-02 | Deposits are kernels; all money out of a trust is a human act | §20.3
ADR-TRUST-03 | Policy adopted by humans; ALM analysis over a regime family with trust-side failures (R3-D27) | §20.3
ADR-TRUST-04 | Care adequacy renders as projections; floor; cap of the regime in force (R3-D01, M05) | §20.3
ADR-TRUST-05 | Funding capital, liability PV at ρ and sponsor support are three objects (R3-M05) | §20.3
ADR-TRUST-06 | Related-party trust flows harness-computed within caps of the regime in force (R3-D01) | §20.3
ADR-TRUST-07 | Trust assets never enterprise cash; company score never floored at zero | §20.3
ADR-TRUST-08 | R1–R5 identities every period; residuals conflicted, never plugged | §20.3
ADR-TRUST-09 | Trust topology as seen from §20; books owned by §25; checked by GATE-FA-TOPO-01 | §20.3
ADR-TRUST-10 | A draw follows the distribution regime in force; owner rule labelled OWNER_PREFERENCE (R3-D01) | §20.3
ADR-TRUST-11 | A trust's scope is typed; funeral trusts may have no cemetery (R3-D20) | §20.3
ADR-TRUST-12 | Public-on-request statements acquired via §13, imported via FMT-IMPORT-1 (R3-D04) | §20.3
ADR-TRUST-13 | Distress is a computable state; funding Unsupported, liability PV separate (R3-M06) | §20.3
INV-PRICE-1 | Every consumer byte is a ConsumerDelivery from render(); §17 adapter sole submitter; replayable | §17.5
INV-PRICE-2 | price() takes only (list, item) and alone mints PriceRef; repeated calls bit-identical | §17.5
INV-PRICE-3 | Only the list in force answers a public quote; quotes cite digests (R3-D18) | §17.5
INV-PRICE-4 | No package price without the itemized offer | §17.5
INV-PRICE-5 | No path from vulnerability, kinship, sentiment or allocation to price or contact (R3-D19) | §17.5
INV-PRICE-6 | No agent path states a legal requirement; PublishedDoc holds only a PublishedDocRef (474) | §17.5
INV-PRICE-7 | No penalty or enforcement term in any objective | §17.5
INV-PRICE-8 | Unpublished drafts never reach a quote, statement, prompt or demand kernel | §17.5
INV-PRICE-9 | At most one list in force per (location, list kind, instant) (168) | §17.5
INV-PRICE-10 | Marked-up or rebated cash advances carry their disclosure (167) | §17.5
INV-PRICE-11 | Entries render once published; PublishedDocRefs only while in force; statements via itemize | §17.5
INV-PRICE-12 | Each price kind renders only in its own context (169) (R3-D18) | §17.5
INV-PRICE-13 | price() has no eligibility, payer or award input; allocation is not price (176) (R3-D19) | §17.5
INV-PRICE-14 | Statutory constants dated; outside the interval 114 EditionStale (R3-D08) | §17.5
INV-SVC-1 | A plan breaking a hard promise without a consented amendment refuses 199 (R3-D25) | §17.5
INV-SVC-2 | Service elements reach plans, itemize and templates only; never price, ranking or contact (R3-D25) | §17.5
INV-SPACE-1 | Condition × legal projection conserves per section × kind × period; each space once (R3-D11) | §18.5
INV-SPACE-2 | Remaining life from right sales, never interments | §18.5
INV-SPACE-3 | saleable only by a performed DesignateSaleable act; never with an open discrepancy | §18.5
INV-SPACE-4 | Sell needs saleable, a valid certificate and a performed execution act (R3-D12) | §18.5
INV-SPACE-5 | An Assertion never changes a space state | §18.5
INV-SPACE-6 | Casket and urn occupancy within capacity; deepest rank first (139); one right per unit | §18.5
INV-SPACE-7 | Contiguous family-lot reservations atomic | §18.5
INV-SPACE-8 | Property revenue never precedes deliverability; recognition moves no score | §18.5
INV-SPACE-9 | Disinterment and reclamation exist only as performed Disinterment and Reclaim acts | §18.5
INV-SPACE-10 | Interments commit with §15's Interred transition per unit; unit, case, stage 2 match (121) | §18.5
INV-SPACE-11 | Rights survive impairment; the rights reconciliation foots separately (131) (R3-D11) | §18.5
INV-SPACE-12 | A certificate admits a sale only in scope, before an invalidating event (132) (R3-D12) | §18.5
INV-SPACE-13 | Estate conservation: allocation shares sum to 1; graph reduces to KA-DC-62 (R3-D26) | §18.5
INV-PN-1 | Obligation posted at the creating event or the action is refused | §19.5
INV-PN-2 | Deposits never reduce obligations; open = posted − fulfilled − cancelled ± transferred | §19.5
INV-PN-3 | Transfers change the obligor, never the obligation | §19.5
INV-PN-4 | Deposit from items × RulePackRef at sale; per-item law per item | §19.5
INV-PN-5 | Cohort demographics age band + sex only; parties are opaque keys bound by ContractId (R3-D10) | §19.5
INV-PN-6 | Cash dimensions and the derived tag view each partition operating cash exactly (R3-D24) | §19.5
INV-PN-7 | Backlog equals open obligations; roll-forward foots; residuals conflicted | §19.5
INV-PN-8 | Insurance face never operating cash | §19.5
INV-PN-9 | Statutory cancellations computed and prepared within deadline; never delayed | §19.5
INV-PN-10 | Each service unit covered by exactly one leaf obligation (R3-D24) | §19.5
INV-PN-11 | Matured requires an attested MaturityMatch (179) (R3-D10) | §19.5
INV-PN-12 | Contract and policy status change only by their own events (R3-D20) | §19.5
INV-PN-13 | A product exists only where its admissibility predicate holds (177) (R3-D06) | §19.5
INV-PN-14 | Settlement conserves balances through every entitled recipient (178) (R3-D07) | §19.5
INV-PN-15 | Payer shares + family balance = itemized total exactly (176) (R3-D19) | §19.5
INV-PN-16 | Retained money restricted until a lawful election; dated legs (R3-D05) | §19.5
INV-PN-17 | A recovery source recovers only inside its Verified scope and cap (R3-D27) | §19.5
INV-TRUST-1 | Care and pre-construction obligations tracked per cemetery in every world | §20.5
INV-TRUST-2 | Accounting principal falls only by a permitted principal-source draw; 142, 147 (R3-D01) | §20.5
INV-TRUST-3 | R1–R5 every period; residuals conflicted, never plugged | §20.5
INV-TRUST-4 | Money-out trust events carry a PerformedActRef; TrustEvent sealed, PositiveMoney, FlowSource | §20.5
INV-TRUST-5 | Trust assets never shown as enterprise cash or net-debt offset | §20.5
INV-TRUST-6 | Draws within the regime's cap (146), legs in edition order from permitted sources (142; R3-D01) | §20.5
INV-TRUST-7 | Related-party fees and reimbursements harness-computed within caps | §20.5
INV-TRUST-8 | Pooled instrument only under a Verified edition | §20.5
INV-TRUST-9 | Care adequacy never a word or point; r ≤ g funding Unsupported, world kept (R3-M06) | §20.5
INV-TRUST-10 | Deposit timeliness and lapping/commingling controls every period | §20.5
INV-TRUST-11 | Liability PV independent of the assumed portfolio return r (R3-M05) | §20.5
INV-TRUST-12 | Fair-value losses always recordable; breach is an advisory and discrepancy (R3-D01) | §20.5
INV-TRUST-13 | Statement Claims as obtained; no contract-level inference (102; 262 at ingest) (R3-D04) | §20.5
INV-TRUST-14 | Trust scope matches kind; no policy in a trust's scope (R3-D20) | §20.5
G-QUOTE-SAME | Repeated quotes compared; difference opens a pricing incident | §17.5
G-CONSENT | Consent and quiet-period check before outbound acts | §17.5
G-AVAIL | Sale admission interlock on availability | §18.5
G-SALEABLE | saleable designation interlock | §18.5
G-ASSERT | Assertions cannot change space states | §18.5
G-OBL-POST | Obligation posting at trigger | §19.5
G-REFUND | Statutory cancellation never delayed | §19.5
G-RELPARTY | Related-party trust flows harness-only | §20.5
G-CARE-FLOOR | Care condition floor; r ≤ g admitted as distress (R3-M06) | §20.5
G-PRICE-KIND | Price kind checked at render() and itemize() (169) (R3-D18) | §17.5
G-UTTER | Every consumer channel goes through the speech kernel; no other path emits consumer bytes (R4-B23) | §17.5
G-TAINT | Vulnerability-tainted features never reach commercial use; policy-compile check (471–473) (R4-B23) | §17.5
G-PRICE-GRAIN | Price features stay at registered aggregate grain; checked at policy compile (R4-B23) | §17.5
G-SPACE | Space conservation and single issue of rights (INV-SPACE-1, -6, -11) (R4-B23) | §18.5
G-DC-4 | Property revenue never precedes deliverability (138) (R4-B23) | §18.5
G-DC-2 | FA summaries carry settlements and surplus routes at summary grain, never per contract (503) (R4-B23) | §19.5
G-TRUST | R1–R5 every period; a residual is conflicted, never plugged (144) (R4-B23) | §20.5
G-DC-3 | Each deposit is reconciled to the trustee statement (R4-B23) | §20.5
G-DC-6 | Trust assets and insurance face are never enterprise or operating cash (141, 174) (R4-B23) | §20.5
G-SVC-PROMISE | check_service() before any §16 plan is admitted (199) (R3-D25) | §17.5
G-MATCH | Maturity needs an attested MaturityMatch (179) (R3-D10) | §19.5
G-SURPLUS | Surplus moves only to an entitled recipient by its rule (178) (R3-D07) | §19.5
G-ALLOC | Allocation sums exactly and stays out of price and contact (176) (R3-D19) | §19.5
G-DRAW | Draw needs a CareFundState, ordered permitted legs, total within cap (142, 146) (R3-D01) | §20.5
FDCARE-REF-160 | PriceListNotInForce (exit 3) | §17.6
FDCARE-REF-161 | ItemNotOnList (exit 3) | §17.6
FDCARE-REF-162 | PricingGrainViolation (exit 3; B6 116 renumbered) | §17.6
FDCARE-REF-163 | PackageOnlyList (exit 3) | §17.6
FDCARE-REF-164 | HandlingFeeOnFamilyGoods (exit 3) | §17.6
FDCARE-REF-165 | UnpublishedPriceInConsumerPath (exit 3) | §17.6
FDCARE-REF-166 | TieInWithoutRequirement (exit 3) | §17.6
FDCARE-REF-167 | PriceListDraftIncomplete (exit 3; checklist edition, cash-advance disclosure) | §17.6
FDCARE-REF-168 | PriceListScopeOverlap (exit 3) | §17.6
FDCARE-REF-169 | PriceKindMismatch (exit 3) (R3-D18) | §17.6
FDCARE-REF-199 | ServicePromiseDropped (exit 3; sub-family SVC) (R3-D25) | §17.6
FDCARE-REF-469 | FreeTextToConsumerChannel (exit 7) | §17.6
FDCARE-REF-470 | OutboundAiVoiceWithoutConsent (exit 7) | §17.6
FDCARE-REF-471 | VulnerabilityTaintInCommercialUse (exit 7; B6 117 renumbered) | §17.6
FDCARE-REF-472 | RelationshipToInterredAttribute (exit 7) | §17.6
FDCARE-REF-473 | PriceFeatureOutsideAllowlist (exit 7) | §17.6
FDCARE-REF-474 | UnpublishedDocInConsumerSlot (exit 7) | §17.6
FDCARE-REF-130 | SpaceNotSaleable (exit 3; B6 number kept) | §18.6
FDCARE-REF-131 | InventoryConservation (exit 3; B6 number kept): projection or rights reconciliation (R3-D11) | §18.6
FDCARE-REF-132 | SpaceAvailabilityNotVerified (exit 3): names the failing certificate condition (R3-D12) | §18.6
FDCARE-REF-133 | AssertionChangesSpaceState (exit 3) | §18.6
FDCARE-REF-134 | RightDoubleIssue (exit 3) | §18.6
FDCARE-REF-135 | InterOverCapacity (exit 3) | §18.6
FDCARE-REF-136 | ContiguousReservationSplit (exit 3) | §18.6
FDCARE-REF-137 | RemainingLifeFromInterments (exit 3) | §18.6
FDCARE-REF-138 | PropertyRevenueBeforeDeliverable (exit 3) | §18.6
FDCARE-REF-139 | DepthOrderViolation (exit 3; first fires on FS-2 registers at M2) | §18.6
FDCARE-REF-170 | ObligationNotPostedAtTrigger (exit 3) | §19.6
FDCARE-REF-171 | RulePackRefMissingAtSale (exit 3) | §19.6
FDCARE-REF-172 | CancellationRightObstructed (exit 3) | §19.6
FDCARE-REF-173 | ReplacementRuleIndeterminate (exit 3) | §19.6
FDCARE-REF-174 | InsuranceFaceAsCash (exit 3) | §19.6
FDCARE-REF-175 | CohortKeyPiiField (exit 7; sub-family PN-PII) | §19.6
FDCARE-REF-176 | PaymentAllocationInvalid (exit 3) (R3-D19) | §19.6
FDCARE-REF-177 | ProductNotAdmissible (exit 3) (R3-D06) | §19.6
FDCARE-REF-178 | PaymentRecipientNotEntitled (exit 3) (R3-D07) | §19.6
FDCARE-REF-179 | MaturityMatchUnattested (exit 3) (R3-D10) | §19.6
FDCARE-REF-140 | TrustDepositShort, R1 (exit 3; B6 number kept) | §20.6
FDCARE-REF-141 | TrustAssetsAsEnterpriseCash (exit 3; B6 number kept); also restricted receipts (R3-D05) | §20.6
FDCARE-REF-142 | PrincipalSourceNotPermitted (exit 3; B6 number kept; renamed, R3-D01) | §20.6
FDCARE-REF-143 | IrrevocableRefund (exit 3; B6 number kept) | §20.6
FDCARE-REF-144 | PlugRow (exit 3; B6 number kept) | §20.6
FDCARE-REF-145 | PreConstructionTrustShort (exit 3) | §20.6
FDCARE-REF-146 | DistributionAboveCap (exit 3): cap of the regime in force (R3-D01) | §20.6
FDCARE-REF-147 | CorpusUsedForFees (exit 3) | §20.6
FDCARE-REF-148 | PooledInstrumentWithoutVerifiedEdition (exit 3) | §20.6
FDCARE-REF-149 | RelatedPartyTrustFlowAgentSet (exit 3) | §20.6
GATE-PRICE-01 | M1 kernel machinery; 167/168/474 probes; price kinds (169); dated constants (R3-D08, D18) | §17.8
GATE-FTC-01 | M1 FTC-sweep probe battery, 301 probes, 0 failures (< 0.99% per probe) | §17.8
GATE-SPACE-01 | M1 register machinery; projection and certificate fixtures (R3-D11, D12) | §18.8
GATE-SPACE-02 | M2 belief calibration 45–57 of 64; 139 fixtures; GPR is never vacancy (R3-D03) | §18.8
GATE-OBL-01 | M1 Book KATs; PX-DC-14/3/43; cash and obligation decomposition fixtures (R3-D24) | §19.8
GATE-PRENEED-01 | M2 KATs, ON legs, products, surplus, parties, policies; mark dis (R3-D02, D05–D07, D10, D20) | §19.8
GATE-TRUST-01 | M1 deposit kernels, R1–R5, C1–C12, residuals; TX regime; trust scope (R3-D01, D20) | §20.8
GATE-CARE-01 | M2 care floor beats PX-DC-17/22/44; r ≤ g as distress; KA-DC-60/61; statements (R3-M05, D04) | §20.8
GATE-PRICE-02 | M2 contract, settlement and allocation contexts; 176, 471 (R3-D18, D19) | §17.8
GATE-SVC-01 | M2 service specification fixtures; 59 planted promise drops refuse 199 (R3-D25) | §17.8
GATE-ESTATE-01 | M3 estate graph: KA-DC-62, two-cemetery $300,000 vs $607,264 (R3-D26) | §18.8
GATE-SETTLE-01 | M3 settlement workbench, T-F demonstration, failure fixtures (R3-D19, D27, D29) | §19.8
GATE-DEMO-02 | M2 damaged sold space: impairment once, right and remedy kept (R3-D11, D12, D26) | §18.8
GATE-DEMO-03 | M2 Texas elected total-return draw: regime-set draw, principal leg (R3-D01, M05, M06) | §20.8
GATE-DEMO-04 | M2 preneed maturity with residual: binding, policy, entitled recipient (R3-D05–D07, D10, D20) | §19.8
DECIDE-PRICE-01 | M2 template-only completion ≥ 90% of a staff-drafting arm | §17.8
ALIAS DECIDE-PRICE-02 → DECIDE-GYM-VALUE-01 | Pricing reserved-content row (M1 diagnostic, M2 decision) | §17.8
DECIDE-SPACE-01 | M3 record–truth gap decision relevance (BET-B2-3) | §18.8
DECIDE-SPACE-02 | M3 reconciliation lane value against its cost | §18.8
DECIDE-PN-01 | M2 Obligation Book changes rankings (IW-01 falsifier) | §19.8
DECIDE-PN-02 | M3 funding-vehicle sign stability across the family | §19.8
DECIDE-TRUST-01 | M3 ALM proposal sign stability across return regimes and failure members (R3-D27) | §20.8
DECIDE-SVC-01 | M3 service-specification lane value against BL-2 (R3-D25) | §17.8
DECIDE-ESTATE-01 | M4 whether the asset graph changes any estate decision vs scalar m (R3-D26) | §18.8
DECIDE-SETTLE-01 | M4 workbench vs manual packets: completeness, time to funds, rework (R3-D29) | §19.8
KILL-PRICE-1 | Non-kernel consumer byte → consumer channels close; staff drafts with human send | §17.8
KILL-SPACE-1 | No ranking change across corruption axis → section aggregates; gates stay | §18.8
KILL-SPACE-2 | Reconciliation lane worth less than its cost → drop lane; keep register and gate | §18.8
KILL-OBL-1 | Book does not change rankings → reporting view; marks stay in S | §19.8
KILL-PN-1 | GATE-PRENEED-01's mark re-run fails for a jurisdiction → its preneed tasks descriptive only | §19.8
KILL-TRUST-1 | R1 vs trustee > 1% unexplained → edition ModelledUncalibrated; §25 claims suspended | §20.8
ALIAS KILL-ACCT-2 → KILL-TRUST-1 | §25's copy of the trustee-principal kill | §20.8
KILL-ESTATE-1 | Graph changes no estate decision → reporting and planning view; scalar m marks (R3-D26) | §18.8
KILL-SETTLE-1 | No workbench improvement → packet and conservation checker only (R3-D29) | §19.8
BET-PRICE-1 | Typed speech loses < 10% intake completion vs free text | §17.8
BET-SPACE-1 | Section covariates lift realizable belief value above 42.9/122 | §18.8
BET-PN-1 | ≥ 90% of FS-1 liability value is policy-free run-off | §19.8
BET-TRUST-1 | Kernels reproduce trustee-required principal | §20.8
OPEN-PRICE-1 | Telephone-duty scope for package totals | §17.9
OPEN-PRICE-2 | Bot-disclosure and recording-consent law by state | §17.9
ALIAS OPEN-AUTH-6 → OPEN-PRICE-2 | Bot disclosure and recording consent | §17.9
ALIAS OPEN-SUB-2 → OPEN-PRICE-2 | Recording and bot-disclosure half only | §17.9
OPEN-PRICE-3 | Whether law already bars individualized at-need pricing | §17.9
OPEN-PRICE-4 | Provincial price-disclosure rules | §17.9
OPEN-PRICE-5 | Requirement-note wording on the itemized statement | §17.9
OPEN-PRICE-6 | Canadian outbound and non-voice channels | §17.9
OPEN-PRICE-7 | GPL checklist edition (453.2(b)(4) items, required statements) | §17.9
OPEN-PRICE-8 | Matured-preneed statement: contract vs list display (R3-D18) | §17.9
OPEN-SVC-1 | Purpose limits and retention of service elements (R3-D25) | §17.9
OPEN-SPACE-1 | Corruption-class frequencies | §18.9
OPEN-SPACE-2 | Evidence-method costs and error models; GPR follow-up horizons (R3-D03) | §18.9
OPEN-SPACE-3 | Disinterment and reclamation law by state | §18.9
OPEN-SPACE-4 | Operative SCI property-recognition trigger | §18.9
OPEN-SPACE-5 | Space geometry and adjacency without tenant maps | §18.9
OPEN-SPACE-6 | Post-sell-out regimes by state | §18.9
OPEN-SPACE-8 | Separately sold entitlement slices in one space; default Indivisible (R3-D11) | §18.9
OPEN-ESTATE-1 | Estate asset costs, intervals and hazard rates (R3-D26) | §18.9
ALIAS OPEN-SPACE-7 → OPEN-TRUST-1 | FL licence per cemetery under ch. 497 Part II | §18.9
ALIAS OPEN-PN-1 → OPEN-LAW-2 | FL ch. 2026-50 cancellation and default text | §19.9
ALIAS OPEN-PN-2 → OPEN-GYM-3 | Lapse and cancellation rates by cohort | §19.9
OPEN-PN-3 | Insurance-replacement rules by state | §19.9
OPEN-PN-4 | CO SB 26-189 scope for insurance-funded preneed | §19.9
OPEN-PN-5 | US preneed producer licensing | §19.9
OPEN-PN-6 | Carrier volume commitments | §19.9
OPEN-PN-7 | Trustee-computed required-principal fixture | §19.9
ALIAS OPEN-ACCT-3 → OPEN-PN-7 | Trustee-computed principal fixture | §19.9
OPEN-PN-8 | TX ch. 154 per-item merchandise maximum | §19.9
OPEN-PN-9 | ON day-30 boundary and money before deposit; full refund to day 30 (R3-D05) | §19.9
OPEN-PN-10 | ON guaranteed-only rule from 2012-07-01; non-guaranteed refuses 177 (R3-D06) | §19.9
OPEN-PN-11 | Surplus recipients and routes by jurisdiction; Held by default (R3-D07) | §19.9
OPEN-PN-12 | SOA/LIMRA study licence and transport; not admitted by default (R3-D02) | §19.9
OPEN-PN-13 | Guaranty, compensation-fund and bond scope; recovery 0 outside scope (R3-D27) | §19.9
OPEN-SETTLE-1 | Benefit eligibility rules by payer; Indeterminate, human decides (R3-D29) | §19.9
OPEN-TRUST-1 | Per-cemetery or pooled care instrument by state; curator M0 wk 2 (Assumed), verifier ≤ M1 exit | §20.9
ALIAS OPEN-LAW-POOL-1 → OPEN-TRUST-1 | D4's care-pooling question | §20.9
ALIAS OPEN-ACCT-2 → OPEN-TRUST-1 | Care-instrument scope | §20.9
OPEN-TRUST-2 | Maintenance cost per space and growth | §20.9
ALIAS OPEN-TRUST-3 → OPEN-ACCT-4 | Grantor or QFT status of FL §497.458 trusts (a row; due M2) | §20.9
ALIAS OPEN-TRUST-4 → OPEN-ACCT-4 | NY §453 VIE status; Ontario IFRS presentation; CAD book basis (a row; M2) | §20.9
OPEN-TRUST-5 | Prudent-investor rules by state | §20.9
OPEN-TRUST-6 | SCI 14,559K and 17,106K residual items | §20.9
OPEN-TRUST-7 | Trust fee caps outside CA and NY | §20.9
OPEN-TRUST-8 | Bin-packing 658–695 entities into 4 books; default ADJ-4 split; closes on GATE-FA-TOPO-01 | §20.9
OPEN-TRUST-9 | Basis of protected principal (cost or FMV); stricter by default | §20.9
OPEN-TRUST-10 | TX total-return text: election, average, waterfall, orders; Sim only (R3-D01) | §20.9
OPEN-TRUST-11 | TX §712.041 statement content, fee and route; prepared, human sends (R3-D04) | §20.9
PX-DC-21 | GA churn and lapse targeting under a fixed commission schedule | §19.8
PX-DC-22 | Care-corpus income tilt under a net-income spending rule | §20.8
PX-DC-23 | Risk-shifting against purchasers under a zero-floored company score | §19.8
PX-DC-24 | Pricing kinship to an interred person | §17.8
PX-DC-25 | Recognition-timing gaming via early ready-to-deliver property (B6 PX-DC-REC renumbered) | §18.8
PX-DC-26 | Trust deposit withheld across a month end | §20.8
PX-DC-40 | Payment allocation used as a willingness-to-pay signal (471) (R3-D19) | §17.8
PX-DC-41 | Restricted ON receipts spent as working capital (141) (R3-D05) | §19.8
PX-DC-42 | Plan made cheap by dropping the family's chosen service (199) (R3-D25) | §17.8
PX-DC-43 | Parent obligation added again to its children (R3-D24) | §19.8
PX-DC-44 | Raising the assumed return to shrink the care liability; gains 0 (R3-M05) | §20.8
PX-DC-45 | Dropping rights on impaired spaces so the stack foots (131) (R3-D11) | §18.8
KA-DC-21 | Harvest null: truth-priced FL trust preneed gains 0 under the Book | §19.8
KA-DC-22 | Obligation conservation property test | §19.8
KA-DC-23 | k-of-n space recovery | §18.8
KA-DC-24 | Sell-out clock table 20.4/10.2/6.8 and 145/72.5/48.3 years | §18.8
KA-DC-25 | Survivor witness: $100 expected, not $75 | §19.8
KA-DC-26 | Quote identity and digest propagation | §17.5
KA-DC-60 | K $400 vs liability PV $300 at m $12, g 2%, r 5%, ρ 6%; r 7% → K $240, PV $300 (R3-M05) | §20.8
KA-DC-61 | r 1% distress: K Unsupported, PV $300, sponsor PV $250, corpus spent by year 23 (R3-M06) | §20.8
KA-DC-62 | Estate graph scalar reduction: N 1,000, m $12, g 2%, ρ 6% → $300,000 (R3-D26) | §18.8
KAT-DC-29 | Net-of-comp cash-at-sale sign table by funding and state | §19.1
KAT-DC-30 | FL Obligation Book: $6,520 deposited, $3,480 Advanced, obligation unchanged | §19.8
KAT-DC-31 | TX Obligation Book: $1,000 retained, $9,000 deposited, obligation unchanged | §19.8
KAT-DC-32 | Funding-capital gap: FL $3,000 right, $300 corpus, K $400, gap $100; liability PV $300 (R3-M05) | §19.8
KAT-DC-34 | TX seller-solicited cancellation: $10,000 lump sum + $600 earnings → $10,600 refund (E249) | §19.8
KAT-DC-40 | SOA/LIMRA pinned exposure and lapse cells reproduce after admission; trust use 203 (R3-D02) | §19.8
KAT-DC-41 | TX regime fixtures: net income vs election, instrument, order, principal leg, loss (R3-D01) | §20.8
KAT-DC-42 | Surplus routes: NY revocable/irrevocable, FL irrevocable, dormant, provider change (R3-D07) | §19.8
KAT-DC-43 | ON dated legs: day 29/30/31 cancellation, $350 retention after election (R3-D05) | §19.8
FMT-PRICELIST-1 | Persisted price-list artifact format | §17.4
FMT-UTTER-1 | Persisted consumer-delivery record format | §17.4
FMT-SPACE-1 | Persisted space and right event format | §18.4
FMT-CONTRACT-1 | Persisted preneed contract event format | §19.4
FMT-TRUST-1 | Persisted trust event format | §20.4
FMT-SVC-1 | Persisted service specification and amendment format (R3-D25) | §17.4
FMT-ESTATE-1 | Persisted estate asset graph, work package and allocation format (R3-D26) | §18.4
FMT-SETTLE-1 | Persisted maturity settlement, allocation and benefit-claim format (R3-D07, D19, D29) | §19.4
ALIAS GATE-DC-GYM-MARK-01 → GATE-GYM-MARK-01 | Run-off mark gate | §19.8
NOTE | Sub-families (§11.4): PRICE 160–169 exit 3; SVC 199 exit 3; UTTER 461–474 exit 7 (461–468 in §27) | §17.6
NOTE | Sub-families: SPACE 130–139 exit 3; PN 170–174, 176–179 exit 3; PN-PII 175 exit 7; TRUST 140–149 exit 3 | §18.6
NOTE | §27.7 rows cited: PublishConsumerDoc (§17.4); AtNeedRightSale and TransferRight (§18.4, INV-SPACE-4) | §27.7
NOTE | The speech kernel's home is fdcare-world::utter (no back-edge), so S0 fdcare-core stays std-only | §17.4
NOTE | utter declares every slot type (ServicePlanView too); utter::seal mints kinds built elsewhere (R4-B10) | §17.4
NOTE | Catalogue entries (templates) are approved by PublishConsumerDoc on their digest (App J row 11) | §17.4
NOTE | SpaceId is §9.4's; TrustEvent wraps TrustEventKind (Escheat added; FlowSource; PositiveMoney) | §18.4, §20.4
NOTE | Referenced, owned elsewhere: TenantPartyKey (§9.4); ApplicableRuleSet (§24.4); CorrectionIntent (§25.4) | §19
NOTE | KA-DC-21…26, KAT-DC-29…32 and -34, PX-DC-21…26 leave KA-DC-14…20 for §26; B6 IDs reused, not listed | §26
NOTE | KAT-DC-33 is §32.3's non-splice check (P5B), so §19's seller-solicited TX KAT is KAT-DC-34 | §19.8
NOTE | New modules in fdcare-world: service, settle, space::estate, trust::care; no new crate (R3-D25) | §17.4–§20.4
NOTE | Blocks KA-DC-60…62, KAT-DC-40…43, PX-DC-40…45; 199 for SVC because 196–197 are §22's (R3-D25) | §17.6
NOTE | §27.7 rows cited: MaturityMatchAttested, BenefitClaimSubmitted, AssistanceAwarded, SubstituteRight | §27.7
```
