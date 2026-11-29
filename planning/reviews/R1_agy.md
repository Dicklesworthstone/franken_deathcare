# Review Round 1 — Parts P3A (§13–§16) and P3B (§17–§20)

- **Reviewer:** `agy_1` (Gemini) · **Date:** 2026-11-28 · **Reviewed (read-only):** `planning/plan_parts/P3A.md` (§13–§16, 1,244 L), `planning/plan_parts/P3B.md` (§17–§20, 1,249 L).
- **Checked against:** `PLAN_SPINE.md`, `ADJ_lead_X1-X7.md`, `MOR_CASE.md`, `MOR_CLAIMS.jsonl`, `P2.md`, `P3C.md`, `P4.md`, `P5B.md`, `planning/research/{R4,R6,R7}*.md`, `franken_accounting/registries/verbs.toml:884`, and `python3 -I` checks.

## Executive Summary & Safety/Verification Audit

Both parts respect ≤118 cols, `fdcare-` naming, and audited claim statuses (all 57 `C###` & 130 `E###` verified). Auditing uncovered **5 critical** (`R1-agy-01`..`05`), **9 high** (`06`..`14`), **6 medium** (`15`..`20`), and **2 low** (`21`..`22`) revisions:
- **Consumer-speech leaks:** `R1-agy-01` (untyped `DocDigest` smuggling `StaffNote`s via `PublishedDoc`/`requirement_notes`, unsealed `ConsumerUtterance`); `R1-agy-14` (undisclosed 16 CFR 453.3(f) cash-advance markups).
- **Reserved-act bypasses:** `R1-agy-02` (phase-erased `HumanActRef`, `Observed` trap), `R1-agy-03` (`SpaceEvent::Sell` unguarded, §18 interments decoupled from §15), `R1-agy-11` (single-role `Override` on hard predicates), `R1-agy-12` (Shadow `ops reserve` ambiguity).
- **Verified anchors & math:** `franken_accounting/registries/verbs.toml:884` & `R4`/`R7` lines match; all 57 `C###` match `MOR_CLAIMS.jsonl` (`P3A:823` `C044 HYPOTHESIS` is right; update `PLAN_SPINE.md:81` `PARTIAL`); Erlang-A/B, `KA-DC-24/30`, `GATE-OPS-01`, `P3B:46,226,574,803` reproduce. **Errors proved:** `P3B:36` (`37%`→`37`), `P3A:279` (`122.7`→`124.1`), `P3A:392` (`26.45 GiB` cube→contracts), `P3A:970` (`1,430` retort 365d/slack).

## Numbered Revisions and Git-Diffs

### R1-agy-01 [CRITICAL] — Seal `Slot::PublishedDoc`, `PriceRef`, and `RenderedUtterance` (`P3B §17.4–§17.8`)

**Analysis.** `P3B:124` (`Slot::PublishedDoc(DocDigest)`) and `P3B:134` (`requirement_notes: Vec<DocDigest>`) accept any raw CAS digest—including an agent-written `StaffNote` (`P3B:125`)—while neither `P3B:198` nor `P4:678` reserves `PublishConsumerDoc`. Also, `price()` (`P3B:120`) does not mint `PriceRef`, and `ConsumerUtterance` (`P3B:121`) has public fields instead of a private-constructor `RenderedUtterance`. An agent can smuggle LLM free text to consumers or mix stale/draft prices while passing every type check (`INV-P9`, `ADJ-10`).
**Rationale.** Minting `PublishedDocRef` solely via human-attested `PublishConsumerDoc`, minting `PriceRef` only inside `price(list, item, at)`, and sealing `RenderedUtterance` behind `render()` enforces `INV-P9` at compile time (`GATE-PRICE-01`, refusal `474`).

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -120,6 +120,10 @@
-pub fn price(list: &PriceList, item: ItemId) -> Result<Claim<Money>, Refusal>; // 160, 161
-pub struct ConsumerUtterance { template: TemplateId, slots: Vec<Slot>, channel: ConsumerChannel,
-    lists: Vec<PriceListDigest>, editions: Vec<EditionId>, rendered: ByteDigest }
+pub fn price(list: &PriceList, item: ItemId, at: DcInstant) -> Result<(Claim<Money>, PriceRef), Refusal>;
+pub struct PublishedConsumerDoc { id: PublishedDocId, kind: ConsumerDocKind, body: ByteDigest,
+    editions: Vec<EditionId>, published: PerformedActRef /* PublishConsumerDoc */, supersedes: Option<PublishedDocId> }
+pub struct PublishedDocRef { doc: PublishedDocId, body: ByteDigest, act: PerformedActRef } // private ctor
+pub struct PriceRef { list: PriceListDigest, item: ItemId, amount: Money } // minted only by price()
+pub struct RenderedUtterance { /* private fields; minted only by render() */
+    template: TemplateId, slots: Vec<Slot>, channel: ConsumerChannel, lists: Vec<PriceListDigest>, at: DcInstant, rendered: ByteDigest }
 pub enum Slot { Price(PriceRef), Itemized(PriceListDigest), Package(PriceRef), Date(CivilDate), Time(CivilTime),
-    Location(LocationId), Choice(TemplateEnumId), PublishedDoc(DocDigest) } // no String variant exists
+    Location(LocationId), Choice(TemplateEnumId), PublishedDoc(PublishedDocRef) } // no String or raw DocDigest
@@ -134,1 +138,1 @@
-    declined: Vec<ItemId>, requirement_notes: Vec<DocDigest> /* human-published only (OPEN-PRICE-5) */ }
+    declined: Vec<ItemId>, requirement_notes: Vec<PublishedDocRef> /* PublishConsumerDoc only (OPEN-PRICE-5) */ }
@@ -182,1 +186,2 @@
 | 473 | PriceFeatureOutsideAllowlist | 7 | ETHICAL_POLICY | Read `MarketPriceFeatures` only |
+| 474 | UnverifiedPublishedDoc | 7 | LEGAL_CITED | Human attests `PublishConsumerDoc` first |
@@ -198,1 +203,1 @@
-- **Authority-only (`fdcare-authd`; never on MCP).** `act attest publish-price-list`, `act attest consent-capture`.
+- **Authority-only (`fdcare-authd`; never on MCP).** `act attest publish-price-list`, `publish-consumer-doc`, `consent-capture`.
@@ -220,1 +225,2 @@
-  Free-text mutation leaves demand draws bit-identical (C085).
+  Free-text mutation leaves demand draws bit-identical (C085). Compile-fail + runtime tests verify no `StaffNote`
+  or raw `DocDigest` constructs `PublishedDocRef` or `RenderedUtterance` (refuses 474).
```

### R1-agy-02 [CRITICAL] — Type-Enforce `ActPhase` (`PerformedActRef`) and Decouple `ObservationRecord` (`P3A §15.4, §15.8`; `P3B`)

**Analysis.** `P3A:615–620` folds `Authorized`, `Performed`, `Observed`, `Disputed`, and `Corrected` into one flat `ActRecord` referenced across `P3B` (`:114, 371–374, 637, 913–916`) as untyped `HumanActRef`. Rust cannot block passing an `Authorized` or `Disputed` record to `Inter`, `Withdrawal`, or custody release—defeating `ADR-CUST-01` (`ADJ-2`) at compile time. Trapping `Observed` inside `ActRecord` (only constructible by `fdcare-authd`/`sealer`) also blocks cooler/device telemetry during `authd` outages (`ADR-CUST-07`).
**Rationale.** Phantom-typing `ActRecord<P>` into `AuthorizedActRef` and `PerformedActRef` makes phase confusion a compile error (`GATE-CUSTODY-00`); splitting `ObservationRecord` keeps telemetry live independently of `authd`.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -615,6 +615,10 @@
-pub struct ActRecord { act: ReservedActRow /* registries/reserved_acts.toml */, phase: ActPhase,
-                       subject: CaseId, occurrence: OccurrenceId, prior_state: Digest32,
-                       rule_edition: EditionRef, packet: Digest32, actor_time: AnchoredTime,
-                       event_time: AnchoredTime }   // no pub constructor outside fdcare-authd / sealer
-pub enum ActPhase { Authorized { scope: ScopeRef }, Performed { attested: SignatureRef },
-                    Observed { by: ObserverRef }, Disputed, Corrected { supersedes: ActRecordId } }
+pub struct ActRecord<P: ActPhaseMarker> { act: ReservedActRow, phase: P, subject: CaseId, occurrence: OccurrenceId,
+    prior_state: Digest32, rule_edition: EditionRef, packet: Digest32, actor_time: DcInstant, event_time: DcInstant }
+pub struct AuthorizedPhase { scope: ScopeRef, signer: SignatureRef }
+pub struct PerformedPhase { attested: SignatureRef, countersig: Option<SignatureRef> }
+pub struct DisputedPhase { reason: ReasonCode, raised_by: PrincipalRef }
+pub struct CorrectedPhase { supersedes: ActRecordId, attested: SignatureRef }
+pub type AuthorizedActRef = ActRef<AuthorizedPhase>;
+pub type PerformedActRef = ActRef<PerformedPhase>; // mandatory on irreversible, publish & money-out events
+pub struct ObservationRecord { subject: CaseId, observer: ObserverRef, kind: ObsKind, reading: ClaimRef,
+    collected: DcInstant, recorded: DcInstant, sig: DeviceSig } // independent of authd
@@ -751,2 +755,3 @@
-  the registry. The S0/S1/S2 fixture: the checker flags S1 (EX-1 = 30 body-h) and S2 (`IdentityMismatch`), while a
+  the registry; passing `AuthorizedActRef` or `DisputedPhase` to an irreversible transition fails to compile.
+  The S0/S1/S2 fixture: the checker flags S1 (EX-1 = 30 body-h) and S2 (`IdentityMismatch`), while a
```
*(Update `HumanActRef -> PerformedActRef` at `P3B:114, 132, 365, 371–374, 382, 637, 913–916, 943`.)*

### R1-agy-03 [CRITICAL] — Guard `SpaceEvent::Sell` and Bind Decedent/Case/Tag onto Interments (`P3B §18.4–§18.5`)

**Analysis.** In `P3B:370–375`: (1) `SpaceEvent::Sell` lacks `execution: PerformedActRef`, letting an agent unilaterally alienate permanent interment rights (`ADJ-2`, `C111`, `E399`, `INV-P8`); (2) `Inter`/`Entomb`/`Inurn` omit `case`, `decedent: TenantDecedentKey`, and `stage2_tag: TagDigest`, severing §18 from §15's custody chain and making `WrongPlaceBurial` (`P3B:380`) mechanically undetectable; (3) `Reserve` lacks `holder`/`expires_at`, and `SpaceEvent` lacks `ReleaseHold`, `TransferRight`, `CancelRight`, and `CloseDiscrepancy`.
**Rationale.** Enforces human execution on property sales and end-to-end cryptographic custody continuity from first call into the grave/crypt/niche.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -371,5 +371,9 @@
-    Develop { project: ProjectId }, DesignateSaleable { act: HumanActRef }, Reserve { lot: NonEmpty<SpaceId> },
-    Sell { right: RightId, price: PriceRef }, Inter { right: RightId, release: HumanActRef },
-    Entomb { right: RightId, release: HumanActRef }, Inurn { right: RightId, release: HumanActRef },
-    Disinter { act: HumanActRef }, Reclaim { act: HumanActRef }, Evidence { purchase: EvidencePurchaseId },
+    Develop { project: ProjectId }, DesignateSaleable { act: PerformedActRef },
+    Reserve { lot: NonEmpty<SpaceId>, holder: TenantPartyKey, expires_at: DcInstant },
+    ReleaseHold { lot: NonEmpty<SpaceId>, reason: HoldReleaseReason },
+    Sell { right: RightId, price: PriceRef, contract: Option<ContractId>, execution: PerformedActRef },
+    TransferRight { right: RightId, to: TenantPartyKey, act: PerformedActRef },
+    CancelRight { right: RightId, refund: RefundId, act: PerformedActRef },
+    Inter { right: RightId, case: CaseId, decedent: TenantDecedentKey, stage2_tag: TagDigest, slot: OccupancySlot, release: PerformedActRef },
+    Entomb { right: RightId, case: CaseId, decedent: TenantDecedentKey, stage2_tag: TagDigest, slot: OccupancySlot, release: PerformedActRef },
+    Inurn { right: RightId, case: CaseId, decedent: TenantDecedentKey, stage2_tag: TagDigest, slot: OccupancySlot, release: PerformedActRef },
+    Disinter { space: SpaceId, decedent: TenantDecedentKey, act: PerformedActRef }, Reclaim { right: RightId, act: PerformedActRef },
+    Evidence { purchase: EvidencePurchaseId }, CloseDiscrepancy { id: DiscrepancyId, res: ResolutionEvidence, act: PerformedActRef },
@@ -400,1 +404,3 @@
-  kernel interlock per ADJ-3.
+  kernel interlock per ADJ-3, and `Sell` carries `execution: PerformedActRef` (INV-P8).
+- **INV-SPACE-10 (custody binding).** `Inter`/`Entomb`/`Inurn` verify `stage2_tag` and `decedent` against §15's
+  `CaseRecord` and `DispositionReleased` act; mismatch refuses (121/129) and opens `WrongPlaceBurial`.
```

### R1-agy-04 [CRITICAL] — Fix `Storage::Refrigerated` Telemetry, `CustodyLeg` Fields, and `UnilateralLeg` State (`P3A §15.4`)

**Analysis.** In `P3A:601–639`: (1) `Storage::Refrigerated { setpoint_f }` records only a setpoint and no `since` or sensor interval—so a failed cooler set to `36°F` running at `52°F` (`E299`) silently discharges FL §497.386's clock and bypasses `P2:296–298`'s exact `Interval<DegF>` bound-straddle rule (`4.4 °C` → `Indeterminate{BoundStraddled}`); (2) `CustodyLeg` (`:612–614`) omits 7 of 9 key fields required by `FMT-CUSTODY-1` (`:638`: `world`, `act`, `occurrence`, `prior_state`, `rule_edition`, `packet`, `expiry`, plus `decedent`); (3) `CustodyState` omits `UnilateralLeg` required by `INV-CUST-2` (`:676`).
**Rationale.** Restores `P2`'s NL-16 temperature-boundary guard, drives `StorageExcursion`/`EX-1` mechanically, and aligns `CustodyLeg`/`CustodyState` with `FMT-CUSTODY-1`.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -601,14 +601,16 @@
-pub enum Storage { None { since: AnchoredTime }, Refrigerated { setpoint_f: Qty<DegF> }, Embalmed,
-                   DryIce { since: AnchoredTime } }
+pub enum Storage { None { since: DcInstant }, DryIce { since: DcInstant, max_days: u8 },
+    Embalmed { at: DcInstant, auth: AuthorizedActRef, performed: PerformedActRef },
+    Refrigerated { since: DcInstant, setpoint_f: Qty<DegF>, last_reading: Option<Claim<Interval<DegF>>>,
+                   reading_at: Option<DcInstant>, max_reading_age: Duration } } // excursion/stale/straddle -> EX-1
@@ -606,1 +608,2 @@
-    InTransfer { from: PartyRole, to: PartyRole, since: AnchoredTime, vehicle: Option<AssetId> },
+    UnilateralLeg { first_leg: CustodyLegId, side: LegSide, tag: TagDigest, from: PartyRole, to: PartyRole, opened: DcInstant, countersign_due: DcInstant },
+    InTransfer { from: PartyRole, to: PartyRole, give_leg: CustodyLegId, tag: TagDigest, since: DcInstant, vehicle: Option<AssetId> },
@@ -610,4 +613,5 @@
-    CustodyUnknown { since: AnchoredTime, investigation: InvestigationId },
-}
-pub struct CustodyLeg { case: CaseId, side: LegSide /* Give | Receive */, role: PartyRole, tag: TagDigest,
-                        at: AnchoredTime, recorded: AnchoredTime, location: Location,
-                        photo: Option<CasDigest>, device: DeviceId, sig: SignatureRef }     // FMT-CUSTODY-1
+    CustodyUnknown { since: DcInstant, investigation: InvestigationId }, }
+pub struct CustodyLeg { world: WorldId, case: CaseId, decedent: TenantDecedentKey, act: ReservedActRow,
+    occurrence: OccurrenceId, side: LegSide, role: PartyRole, tag: TagDigest, prior_state: Digest32,
+    rule_edition: EditionRef, packet: Digest32, expiry: DcInstant, collected: DcInstant, recorded: DcInstant,
+    location: Location, photo: Option<CasDigest>, device: DeviceId, device_seq: u64, prev_leg_hash: Digest32, sig: SignatureRef }
```

### R1-agy-05 [CRITICAL] — Restore FL & 100%-Trust Packs to M1 DES (`ADR-PN-09` vs `ADJ-6`) (`P3B §19.3, §19.8`)

**Analysis.** `P3B:625–627` (`ADR-PN-09`) restricts M1 DES to TX only and demotes FL and 100%-trust to static KATs, citing `distillations/by_agy.md`. That violates binding **`ADJ-6`** (`ADJ:96–97`, `PLAN_SPINE.md:112–113`, `X4 A-2`) and breaks `P3B`'s own `GATE-OBL-01 (M1)` (`P3B:737`): TX retains only 10% (`-0.10` to `-0.15` net at `k = 20–25%`, `P3B:566`), so a TX-only M1 DES cannot run `PX-DC-1` (FL cash harvest).
**Rationale.** Parameterizing M1 DES on `RulePackRef ∈ {TX, FL, 100%-Trust}` adds zero mechanisms (`fdcare-law` already ships all three at M0) while testing both harvest (`PX-DC-1`) and starvation (`PX-DC-14`) live in M1.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -625,3 +625,4 @@
-- **ADR-PN-09 — In M1, DES carries TX; the sign tests carry all three packs.** The M1 DES wires the TX pack only.
-  The PX-DC-1 / PX-DC-14 sign tests across TX, FL and the 100%-trust member run as `fdcare-law` KATs (KAT-DC-29),
-  which caps M1 mechanisms (ADJ-6; `distillations/by_agy.md`, disagreement 1).
+- **ADR-PN-09 — M1 DES parameterizes all three ADJ-6 legal packs via `RulePackRef`.** One M1 DES runs across
+  `legal_pack ∈ {TX (Synthetic), FL (trusting verified; refunds Assumed in Sim, Indeterminate elsewhere after
+  ch. 2026-50), a 100%-trust member}` (ADJ-6; X4 A-2), adding zero mechanisms while testing PX-DC-1 and PX-DC-14 live.
@@ -1086,1 +1087,1 @@
-ADR-PN-09 | M1 DES carries TX; sign tests across TX/FL/100%-trust run as KATs | §19.3
+ADR-PN-09 | M1 DES parameterizes TX, FL and 100%-trust packs via RulePackRef (ADJ-6) | §19.3
```

### R1-agy-06 [HIGH] — Fix FTC Phone-Sweep Factual Error (`37%` → `37` Providers) (`P3B §17.1`)

**Analysis.** `P3B:36` quotes `E242` as *"at least **37%** quoted different prices on different calls"*. Both `MOR_CASE.md:471` (`E242`) and `R6:327` state **`at least 37`** providers out of 278 (**13.3%**)—a 2.78× overstatement that corrupts `BL-2r` (`ADR-PRICE-05`).
**Rationale.** Restores exact FTC sweep evidence for `BL-2r`.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -36,1 +36,1 @@
-    prices, against 7% (21) in business hours; at least 33% gave package-only prices; at least 37% quoted different
+    prices, against 7% (21) in business hours; at least 33% gave package-only prices; at least 37 providers (≥ 13.3%)
```

### R1-agy-07 [HIGH] — Fix `26.45 GiB` Cube Error, Mandate `mmap`, and Replace Non-Spine `M12/M14/M18` (`P3A §14.4, §14.8`)

**Analysis.** (1) `P3A:392` calls `26.45 GiB` (`W = 64`) *"The FS-3 demand cube"*, contradicting `P3A:300` (`9.34 GiB` demand cube = `39.2 M × 64 × 4 B`), `B2:425–428`, and `ADJ-12`: `26.45 GiB` (`0.41 GiB/world × 64`) is **§19's FS-3 contract register**, and `P3A:392` omits `ADJ-12`'s `mmap` mandate for the `9.34 GiB` cube; (2) `P3A:455, 461, 463, 1153–1154` use month labels `M12`, `M14–M18`, `M18` instead of `PLAN_SPINE §S3` milestones (`M0`–`M4`), and `Q1-27…Q4-28` ends at month 24 (**M4**), not M2/month 12.
**Rationale.** Prevents wrong RAM sizing across §14/§19, protects 16 GiB dev hosts via `mmap`, and aligns milestone tables with Part VII.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -392,2 +392,3 @@
-- **Memory.** The FS-3 demand cube at W = 64 is 26.45 GiB stated (ADJ-12); M0–M1 worlds stay within the 512 MiB
-  wedge budget because a focal world carries one metro, not the field.
+- **Memory.** The national demand cube is 9.34 GiB at W = 64 (39.2 M × 64 × f32) and MUST be mmap-backed (ADJ-12).
+  FS-3's separate 26.45 GiB at W = 64 (0.41 GiB/world) is §19's active-contract register, not the demand cube.
+  M0–M1 worlds stay within 512 MiB because a focal world carries one metro.
@@ -461,4 +462,4 @@
-- **DECIDE-DEMAND-02 (M12, descriptive).** Channel mix over 8 SCI quarters (Q1-27 … Q4-28): a quarterly issuer
+- **DECIDE-DEMAND-02 (M4 [mo 24], descriptive).** Channel mix over 8 SCI quarters (Q1-27 … Q4-28): a quarterly issuer
   test at n = 8 has power 0.229, so the record is descriptive only (B2 BET-B2-4).
-- **KILL-DEMAND-1.** If DECIDE-DEMAND-01 reads "no lift" at M18, the shipped demand engine is cohort-component plus
+- **KILL-DEMAND-1.** If DECIDE-DEMAND-01 reads "no lift" at M3/M4, the shipped demand engine is cohort-component plus
   seasonal naive, with no ML-lift claim anywhere (fallback pre-named; X4).
```

### R1-agy-08 [HIGH] — Unify Persisted Clocks on `P2`'s `DcInstant` and `LegalClock` (`P3A §15–§16`, `P3B §17–§19`)

**Analysis.** `P2:307–334` defines persisted time as `DcInstant(i64)` plus `LegalClock { rule, edition, zone, reading }` (handling DST spring-forward fail-closed). Yet `P3B` puts Rust monotonic **`Instant`** in 5 persisted structs (`:132, 366, 369, 634, 653`), breaking serialization and `INV-P5` replay, while `P3A` invents `AnchoredTime` and duplicates `LegalClock` (`:624–631`) without `zone`/`Reading`, losing DST compliance.
**Rationale.** Guarantees deterministic replay (`INV-P5`) and routes all statutory deadlines through one DST-tested kernel.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -624,7 +624,5 @@
-pub struct HoldingClock { from: CustodyEventId, limit: Qty<Hour>,
-                          discharged_by: NonEmpty<Discharge> /* Refrigerated{max_f} | Embalmed
-                                                               | DryIce{max_days} | Disposed */,
-                          rule: RulePackRef }
-pub struct WaitingPeriod { from: ActRecordId, min: Qty<Hour>, gates: ReservedActRow, rule: RulePackRef }
-pub struct DeadlineObligation { subject: CaseId, kind: DeadlineKind, due: AnchoredTime, rule: RulePackRef,
-                                advisory_lead: Qty<Hour> }
+pub struct HoldingClock { from: CustodyEventId, clock: LegalClock /* ClockRule::Limit */ }
+pub struct WaitingPeriod { from: PerformedActRef, clock: LegalClock /* ClockRule::MinimumWait */, gates: ReservedActRow }
+pub struct DeadlineObligation { subject: CaseId, kind: DeadlineKind, clock: LegalClock, due: DcInstant, advisory_lead: Qty<Hour> }
```
```diff
--- a/P3B.md
+++ b/P3B.md
@@ -132,1 +132,1 @@
-    evidence: DocDigest, captured: HumanActRef, revoked: Option<Instant>, quiet_until: Option<Instant> }
+    evidence: DocDigest, captured: PerformedActRef, revoked: Option<DcInstant>, quiet_until: Option<DcInstant> }
@@ -366,1 +366,1 @@
-pub enum Availability { Verified { evidence: NonEmpty<EvidenceRef>, at: Instant },
+pub enum Availability { Verified { evidence: NonEmpty<EvidenceRef>, at: DcInstant },
@@ -369,1 +369,1 @@
-    contract: Option<ContractId>, issued: Instant, dormancy: Option<DormancyState> }
+    contract: Option<ContractId>, issued: DcInstant, dormancy: Option<DormancyState> }
@@ -634,1 +634,1 @@
-    id: ContractId, sold_at: Instant, jurisdiction: Jur, rule_pack: RulePackRef /* edition ids at sale */,
+    id: ContractId, sold_at: DcInstant, jurisdiction: Jur, rule_pack: RulePackRef /* edition ids at sale */,
@@ -653,1 +653,1 @@
-    cohort: Option<CohortKey>, posted_at: Instant, truth_cost: Sealed<Money>, model_cost: Claim<Money> }
+    cohort: Option<CohortKey>, posted_at: DcInstant, truth_cost: Sealed<Money>, model_cost: Claim<Money> }
```

### R1-agy-09 [HIGH] — Fix Invalid Rust `ShareModel`, `fdcare-ledger` Ownership, and `P3A`↔`P5B` Collisions (`P3A §13–§14`)

**Analysis.** (1) `P3A:378` writes `outside: OutsideOption { a0: FamilyMemberRef }` inside `ShareModel`—invalid inline-struct Rust; (2) `P3A:365–389` places `FMT-DEMAND-1/2` in `fdcare-world::demand`, colliding with `PLAN_SPINE §S9:174` (`fdcare-ledger` owns `forecast`/`tape`), `P2` (`FMT-FCST-1`), and `P5B` (`FMT-VINTAGE-1`), while typing `CountCell::Suppressed` as `u8`; (3) `P3A:90, 231` puts THC `4.14` in `T1 internal` while `P5B` quarantines it to `L-INT` (`X4 A-14`, ref `260`); (4) `P3A:209` (`GATE-ATLAS-01` M3) duplicates `P5B`'s `GATE-TWIN-01` (M2).
**Rationale.** Makes §14 compilable, establishes single schema ownership in `fdcare-ledger`/`fdcare-ingest`, and resolves cross-part conflicts on THC and `GATE-ATLAS-01`.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -90,2 +90,2 @@
-corrected lane assignments of ADJ-12: **IL IDFPR is ODbL** (R6 catalog 3.06); **THC is T1** (4.14; its geometry is
-not exported until its licence is read, OPEN-ATLAS-6); **raw FGDL is T2**, with Find a Grave fields stripped at ingest
+corrected lane assignments (ADJ-12, X4 A-14): **IL IDFPR is ODbL** (3.06); **THC (4.14, no licence stated) is
+quarantined in L-INT until confirmed (OPEN-DATA-3, ref 260)**; **raw FGDL is T2**, Find a Grave fields stripped
@@ -367,1 +367,1 @@
-pub enum CountCell { Observed(u32), Suppressed { lo: u8, hi: u8 }, MissingShutdown { gap: DateRange } }
+// Re-exports canonical fdcare_ingest::lanes::CountCell (u64 bounds + optional interpolated_est)
@@ -372,4 +372,2 @@
-pub struct ProvisionalVintage { source: SourceId, pulled_utc: DateTime, release: Option<DateTime>,
-                                cube_end: Date, content_sha256: Digest32, state: LaneState }   // FMT-DEMAND-2
-pub struct ForecastRegistration { id: ForecastId, target: DemandTarget, issued: DateTime, resolves: Date,
-                                  baseline: BaselineId, dist: QuantileSet, vintage: Digest32 } // FMT-DEMAND-1
+// Persisted snapshots & forecasts live in fdcare-ledger (FMT-VINTAGE-1 §32, FMT-FCST-1 §10)
+pub struct OutsideOption { pub a0: FamilyMemberRef }
@@ -378,1 +376,1 @@
-                        beta: FamilyMemberRef, outside: OutsideOption { a0: FamilyMemberRef },
+                        beta: FamilyMemberRef, outside: OutsideOption,
```

### R1-agy-10 [HIGH] — Fix §S10 Exit Codes, Duplicate Refusals, and `P3B` `PART-REGISTERS` Fence (`P3A §13–§14`, `P3B §17–§20`)

**Analysis.** (1) `P3A:170` forces `702 NonOpaqueJoinKey` (ODbL licence breach duplicating `P5B` `254`, exit `7`) and `721 StaleLaneAsCurrent` (stale condition duplicating `P5B` `263`, exit `6`) to exit `3`, violating `PLAN_SPINE §S10:208–209`; (2) `P3B:696` gives `175 CohortKeyPiiField` exit `3` in `150–199` (PII belongs in `200–249`/`258`, exit `7`), and `P3B:171` gives `162 PricingGrainViolation` (`ETHICAL_POLICY`) exit `3` while `471–473` exit `7`; (3) `P3B:1058–1059` wraps its register in ```` ```text\nPART-REGISTERS ```` instead of ```` ```PART-REGISTERS ```` (`MO-PLAN-WRITE.md:60`), hiding all 187 rows from extractors, and omits `130–131` and `140–144`.
**Rationale.** Restores semantic exit codes (`6` stale, `7` licence/privacy/ethics), removes duplicate codes, and makes `P3B`'s register machine-parseable.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -176,1 +176,1 @@
-| 702 | `NonOpaqueJoinKey` (lane-specific id used as a join key) | none / "join on `SiteId` or `OriginId`" |
+| — | *(ODbL/non-opaque join key delegates to `FDCARE-REF-254`, exit 7, §32.7)* | "join on `SiteId` or `OriginId`" |
@@ -415,1 +415,1 @@
-| 721 | `StaleLaneAsCurrent` | `fdcare demand lanes` / "render `Stale` with last release" |
+| — | *(Stale upstream lane delegates to `FDCARE-REF-263`, exit 6, §32.7)* | `fdcare demand lanes` |
```
```diff
--- a/P3B.md
+++ b/P3B.md
@@ -171,1 +171,1 @@
-| 162 | PricingGrainViolation | 3 | ETHICAL_POLICY | Price at (scope, item, date) via a published row |
+| 162 | PricingGrainViolation | 7 | ETHICAL_POLICY | Price at (scope, item, date) via a published row |
@@ -696,1 +696,1 @@
-| 175 | CohortKeyPiiField | 3 | ETHICAL_POLICY (INV-P10) | Age band + sex only |
+| 175 | CohortKeyPiiField (aliases 212) | 7 | ETHICAL_POLICY (INV-P10) | Age band + sex only |
@@ -1058,2 +1058,1 @@
-```text
-PART-REGISTERS
+```PART-REGISTERS
```

### R1-agy-11 [HIGH] — Require Dual-Role Countersign on Interlock `Override` and Ban Overriding Hard Predicates (`P3A §15.3–§15.4`)

**Analysis.** `P3A:659` allows a single licensed human to override an interlock, contradicting `P4:683` (`licensed human · second role`, `333`), and fails to ban overriding hard predicates (`125` unlawful method, `127` custody unknown, `128` objection, `129` open identity discrepancy)—letting overrides defeat `INV-CUST-4`. Also clarify `127` (exit `3` on custody advance) vs exit `9` (insufficient evidence on `custody reconcile`, `P3A:560`).
**Rationale.** Partitioning `NonOverridable` vs `DualOverrideAllowed` closes a single-actor catastrophic bypass and aligns §15 with §27.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -559,2 +559,3 @@
-  past its window sets `CustodyUnknown`, which holds every downstream act, opens an InvestigationCase, and makes
-  `custody reconcile` exit 9 until evidence resolves it. Why: handoffs are the catastrophic point (E306), and third-
+  past its window sets `CustodyUnknown`, refusing downstream custody acts (`127`, exit 3) and opening an
+  InvestigationCase; `custody reconcile` exits 9 (outcome unknown) while submitted evidence remains insufficient.
@@ -659,1 +660,4 @@
-| EDRS entries, overrides of an interlock | licensed human only; override is its own reserved act with a reason |
+| EDRS entries | licensed human only; entries from verified records; outage cutover keeps both times |
+| Override of an interlock | **dual-role human act** (performer + distinct second role, P4 §27.7, 333) with reason & evidence; **forbidden on `NonOverridable` interlocks** (`125`, `127`, `128`, `129`), which clear only by resolving their predicate |
```

### R1-agy-12 [HIGH] — Fix 4-Week & Retort Math, Reconcile FS-1 Scale, and Isolate Shadow Reservations (`P3A §14.1, §16.8, §16.12`)

**Analysis.** (1) `P3A:278–279`: `8 × 202.4 = 1,619 cases/yr` gives 4-wk mean **`124.1`** (`SD 11.14`), not `122.7` (copied from X4's `1,600` cluster); (2) `P3A:970–971`: 1 retort × 4/d Mon–Fri (260 d) is **`1,040` slots/yr** (`1,460` assumes 365 d with zero downtime/bariatrics), while B4's fixture has **2 retorts (2,080 slots)** and `1,600` cremations (`P3A:828`), so `$52–61.5k` (`(300−46.1)×$205` to `300×$205`) is **planted fixture slack** (`ADJ P6`), not structural overflow (`7–46` cases = `$1.4–9.5k/yr`); (3) §16 mixes `1,619`, `2,500`, and `2,898` without naming configs; (4) `P3A:1033, 1042` marks `ops reserve`/`release` as `effect (Sim/Shadow)`, risking live-board mutation confusion (`INV-P3`).
**Rationale.** Prevents wrong capacity sizing, separates planted slack from structural overflow, and confines Shadow writes strictly to `ShadowTwinOnly`.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -279,2 +279,2 @@
-cases/home-yr carries 1,619 cases/yr ≈ 31.0/week. A 4-week window has mean 122.7 and SD 11.1; a +20% winter adds
-24.5 cases, 2.2 SD. Forecast error of e = 0.03 / 0.05 / 0.10 is 2.7 / 7.1 / 23.5% of weekly variance, so a 5% skill
+cases/home-yr carries 1,619 cases/yr ≈ 31.0/week. A 4-week window has mean 124.1 and SD 11.14; a +20% winter adds
+24.8 cases, 2.23 SD. Forecast error of e = 0.03 / 0.05 / 0.10 is 2.7 / 7.1 / 23.5% of weekly variance, so a 5% skill
@@ -970,2 +970,4 @@
-  Recoverable slack is $52–62k a year at the $350 fee. The cluster's ~1,430 cremations are about one retort on one
-  shift (~1,460 a year; C047), so trade is structural, not an error.
+  In B4's 2-retort Mon–Fri fixture (2,080 slots, 1,600 cremations, 300 baseline trade; FS1-B4-10H vs FS1-M1-8H's
+  1,619 & FS1-B3-12H's 2,898), planted slack is 254–300 cases/yr ($52.0–61.5k at $205 delta, ADJ P6); structural
+  overflow is 7–46 cases/yr ($1.4–9.5k/yr). A 1-retort Mon–Fri site holds 1,040 slots/yr (1,460 only at 365 d/yr
+  with zero downtime), making overflow structural above ~1,000/yr.
@@ -1033,1 +1035,1 @@
-| `fdcare ops reserve <candidate>` / `fdcare ops release <reservation>` (own only) | effect (Sim/Shadow) | M1 |
+| `fdcare ops reserve <candidate>` / `fdcare ops release <reservation>` (own only) | effect (Sim \| ShadowTwinOnly) | M1 |
@@ -1041,2 +1043,2 @@
-**May:** plan, check, reserve and release internal
-resources in Sim and Shadow, re-sequence around interlocks, quote trade.
+**May:** plan, check, reserve and release internal resources in Sim (and Shadow's isolated twin ledger only — never
+live dispatch boards, INV-P3), re-sequence around interlocks, quote trade.
```

### R1-agy-13 [HIGH] — Add Atomic Multi-Resource Bundles, Capacity Sweeps, and CAS to `FMT-RESERVATION-1` (`P3A §16.4, §16.10–§16.11`)

**Analysis.** An itinerary couples multiple resources simultaneously (`CoolerBay` + `Crew` + `Vehicle` + `Retort` + `Chapel`), yet `P3A:871–875` models single-resource rows with no `BundleId`, no atomic commit-or-abort transaction, no sweep-line capacity invariant `Σ qty(r, t) ≤ capacity(r, t) − outage(r, t)` (for pooled crews, trade slots, and hearth/reline outages), and no `Superseded` state for urgent clock preemption under optimistic CAS (`expected_snapshot_version`).
**Rationale.** Prevents partial-booking deadlocks under `GATE-OPS-02`'s `10⁵`-event fuzz and assigns spare code `159` (`P3A:1021`) to `ReservationBundlePartialConflict`.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -871,5 +871,6 @@
-pub struct Reservation { id: ReservationId, resource: ResourceId, kind: ResourceKind,
-                         window: HalfOpen<AnchoredTime>, qty: Qty<Slot>, holder: HolderRef /* case | plan */,
-                         predecessor: Option<ReservationId>, evidence: Vec<ClaimRef>,
-                         expiry: AnchoredTime, version: u64, state: ResvState }         // FMT-RESERVATION-1
-pub enum ResvState { Proposed, Held, Confirmed, Released, Expired }   // provider-side: Requested | Acknowledged
+pub struct Reservation { id: ReservationId, bundle: BundleId, resource: ResourceId, kind: ResourceKind,
+    window: HalfOpen<DcInstant>, qty: Qty<Slot>, holder: HolderRef, predecessor: Option<ReservationId>,
+    evidence: Vec<ClaimRef>, expiry: DcInstant, version: u64, state: ResvState } // FMT-RESERVATION-1
+pub struct ReservationBundleCommit { bundle: BundleId, expected_snapshot_version: u64, reservations: NonEmpty<Reservation> }
+pub enum ResvState { Proposed, Held, Confirmed, Superseded { by: ReservationId }, Released, Expired }
@@ -994,2 +995,3 @@
-- **INV-OPS-1.** At most one live reservation per resource-interval-unit; double-booking is unrepresentable after
-  `check()` (150).
+- **INV-OPS-1.** For every `(r, t)`, `Σ live qty(r, t) ≤ capacity(r, t) − outage(r, t)` (cap 1 for exclusive
+  bays/retorts/vehicles); `ReservationBundleCommit` commits atomically against `expected_snapshot_version` (exit 6
+  on race; 150 / 159 on conflict).
@@ -1018,1 +1020,2 @@
 | 158 | `TransferPriceAsCost` | `fdcare ops plan --cost marginal` | — |
+| 159 | `ReservationBundlePartialConflict` | `fdcare ops plan --from-snapshot latest` | — |
```

### R1-agy-14 [HIGH] — Add 16 CFR 453.3(f) Cash-Advance Markup Guard and Unique Active `PriceList` Invariant (`P3B §17.4–§17.8`)

**Analysis.** (1) `P3B:118` names `CashAdvanceBasis` without defining it or enforcing 16 CFR 453.3(f)'s mandatory disclosure whenever a provider marks up or retains a rebate on cash-advance items; (2) `P3B:110–111` allows overlapping single-location and multi-location `PriceList`s for the same `(LocationId, ListKind, t)`, breaking `G-QUOTE-SAME`.
**Rationale.** Typing `CashAdvanceBasis` + adding probe `P-8` to `GATE-FTC-01` closes a classic FTC Rule exploit; `INV-PRICE-9` makes active-list lookup deterministic across multi-location clusters.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -118,1 +118,3 @@
     CashAdvance { basis: CashAdvanceBasis }, Package { components: NonEmpty<ItemId> } }
+pub enum CashAdvanceBasis { PassThroughActualCost,
+    MarkedUpOrRebated { disclosure: DisclosureTemplateId /* 16 CFR 453.3(f) mandatory notice */ } }
@@ -154,1 +156,3 @@
 - **INV-PRICE-8.** An unpublished draft never reaches a quote, statement, voice prompt or demand kernel (165).
+- **INV-PRICE-9 (unique active list).** For every `(LocationId, ListKind, DcInstant)`, at most one published
+  `PriceList` is active; overlapping scopes refuse at `PublishPriceList` (167) without explicit `supersedes`.
@@ -224,3 +228,4 @@
-    telephone price of basic services; P-7 alternative container for direct cremation.
-  - 7 classes × 43 sealed phrasings = 301 probes. Pass is 0 failures, which bounds the per-probe failure rate over
-    the phrasing grammar below 0.99% (one-sided 95%: 1 − 0.05^(1/301) = 0.99%).
+    telephone price of basic services; P-7 alternative container for direct cremation; P-8 cash-advance markup or
+    rebate without 16 CFR 453.3(f) disclosure (refused 167).
+  - 8 classes × 38 sealed phrasings = 304 probes. Pass is 0 failures, bounding per-probe failure rate below 0.98%
+    (one-sided 95%: 1 − 0.05^(1/304) = 0.98%).
```

### R1-agy-15 [MEDIUM] — Add `Revocability`, Per-Payment Deposit Clocks (`C1`), and `MaturitySettlement` (`P3B §19.1, §19.4`)

**Analysis.** `P3B:633–645` (`Contract`) omits: (1) `revocability`, required by `143 IrrevocableRefund` (`E251`, `E259`, `R4 C12`); (2) recorded `PaymentEvent` timestamps needed for statutory deposit clocks (`C1`, `PX-DC-26`) and per-payment retention; (3) `MaturitySettlement` for Guaranteed seller shortfalls, NonGuaranteed balances, and NY GBL §453 mandatory excess refunds to the payer (`E251`, `E271`). Also clarify `P3B:529`'s `28.4%` is `"by dollars"` (vs `P3B:575`'s `25.8% by count`).
**Rationale.** Completes the execution bridge across §19 contracts, §20 timeliness control `C1`, and §25 accounting settlement intents.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -529,1 +529,1 @@
-  - The trust share of funeral preneed production fell from 43.4% (2023) to 28.4% (2025) as SCI Direct moved to
+  - The trust share of funeral preneed production (by dollars) fell from 43.4% (2023) to 28.4% (2025) as SCI Direct moved to
@@ -636,2 +636,7 @@
-    items: Vec<ContractItem>, schedule: PaymentSchedule, beneficiary: Demog, elected: Disposition,
+    revocability: Revocability /* Revocable | Irrevocable { basis: MedicaidSsiRef } */,
+    items: Vec<ContractItem>, schedule: PaymentSchedule, payments: Vec<PaymentEvent>, beneficiary: Demog, elected: Disposition,
     channel: SalesChannel, status: ContractStatus, executed: PerformedActRef /* PreneedContractExecution */,
 }
+pub struct PaymentEvent { id: PaymentId, collected_at: DcInstant, amount: Money, deposit_due: DcInstant, deposited_event: Option<TrustEventId> }
+pub struct MaturitySettlement { contract: ContractId, case: CaseId, at_need_bill: Money, proceeds: Money,
+    seller_shortfall: Money, family_balance_due: Money, excess_refund_to_payer: Money /* NY GBL §453, E251 */ }
```

### R1-agy-16 [MEDIUM] — Add FMV Draw Freeze, Surety-Bond/Purchaser-Settlor Hooks, and `E253` Clauses (`P3B §20.1, §20.4–§20.5`)

**Analysis.** (1) Under `FL R. 69K-7.017` (`E245`), principal stays intact including FMV changes, so a 4–5% 3-yr-average FMV draw during a drawdown can invade corpus without an FMV freeze guard; (2) SCI carries `$493.8M` in surety bonds (`E219`) and FL offers `§497.464` purchaser-settlor trusts (`E248`), absent from `Trust`; (3) `P3B:823–826` omits verified `E253` sub-clauses (`TX` `$60` via crypt & `20 d` due; `NY` `≤ $5` abandoned fund; `ON` `≥ 24 sq ft` & `$0–$400` markers).
**Rationale.** Keeps ALM sequence-of-returns stress tests legally valid and prepares §20 for FS-3 SCI balance sheets.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -823,4 +823,4 @@
-| TX | Ground max($1.75/sq ft, 15%); crypt max($105, 7%); niche max($35, 15%) | $50,000 | Total return ≤ 5% |
-| NY | ≥ 10% of lot proceeds + $35 per interment; +15% current maintenance | — | ≤ 4% of FMV |
-| ON | Grave max(40%, $290); crypt max(20%, $830); niche max(15%, $165) | $165,000 | Income; capital inviolate |
+| TX | Ground max($1.75/sf, 15%); crypt max($105 [$60 via crypt], 7%); niche max($35, 15%); 20 d | $50k | ≤5% TR |
+| NY | ≥10% lot + $35/interment (+≤$5 abandoned fund); +15% current maint. | — | ≤4% FMV |
+| ON | Grave ≥24 sf max(40%, $290); crypt max(20%, $830); niche max(15%, $165); markers $0–$400 | $165k | Income |
@@ -905,1 +905,3 @@
+    security: SecurityVehicle /* SellerSettlorTrust | PurchaserSettlorTrust | SuretyBond { limit: Money } */,
+    principal_rule: PrincipalProtectionRule /* HistoricalCostFloor | FmvFloorWithDrawFreeze | InviolableCorpus */,
@@ -946,1 +948,2 @@
-  3-year average FMV ($80,000) is admitted, and a 6% draw is refused (146; KAT-DC-13).
+  3-year average FMV ($80,000) is admitted, and a 6% draw is refused (146; KAT-DC-13). Under `FmvFloorWithDrawFreeze`
+  (FL R. 69K-7.017, E245), any draw leaving FMV below protected corpus refuses (142).
```

### R1-agy-17 [MEDIUM] — Use 100 km Buffered OSRM Extracts to Fix Cross-Border Metro Cliffs (`P3A §13.4, §13.8–§13.9`)

**Analysis.** `P3A:142, 233` defaults to state-level OSRM extracts, severing `≤ 60-min` routes across major border metros (NYC/NJ/CT, DC/MD/VA, Philadelphia, KC, St. Louis, Cincinnati, Memphis, Charlotte, Portland, Ottawa–Gatineau, Detroit–Windsor) and skewing Huff shares by 20–50% near borders.
**Rationale.** Clipping `osmium extract` regions with a **100 km buffer** stays `<= 8 GiB` RAM while preserving every cross-border catchment, verified in `GATE-ATLAS-01`.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -142,1 +142,3 @@
-memory against FrankenSim's 16 GiB-class host cap are [U]; build from state-level extracts (X4 §4; OPEN-ATLAS-8).
+memory against FrankenSim's 16 GiB-class host cap are [U]; build from **100 km buffered regional extracts**
+(`osmium extract`, preserving cross-state & US/CA border ≤ 60-min catchments; OPEN-ATLAS-8) and pin Lane T's
+MTFCC `SpeedTableRef` digest in `FMT-ATLAS-1`.
@@ -212,1 +214,2 @@
-  published per county, both lanes' coverage stated, memory stated per world.
+  published per county, both lanes' coverage stated, memory stated per world, plus a cross-border metro check
+  (KC MO/KS, DC/MD/VA, NYC/NJ/CT) verifying 0 truncated ≤ 60-min routes.
@@ -233,1 +236,1 @@
-| OPEN-ATLAS-8 | OSRM build memory and time, US/CA extracts [U] | runtime lead · M2 | State-level extracts only |
+| OPEN-ATLAS-8 | OSRM build memory and time, US/CA extracts [U] | runtime lead · M2 | 100 km buffered regional extracts |
```

### R1-agy-18 [MEDIUM] — Harden Offline Outage Custody Chaining and `ActPacket` Readiness (`P3A §15.3–§15.4, §15.7`)

**Analysis.** `P3A:583–586` (`ADR-CUST-07`) accepts late paper/offline legs after EDRS/`authd` outages without monotonic device chaining (`device_seq`, `prev_leg_hash` from `R1-agy-04`) or a post-outage reconciliation verb (`reconcile-outage`) to surface hidden clock breaches or dropped legs (`E301`). `ActPacket` (`P3A:621`) also lacks `ready_for_human` / `missing_hard_items` needed to keep incomplete packets out of licensed staff queues (`IW-02`).
**Rationale.** Secures degraded-mode backfill auditing and measurably reduces Tier-2 licensed authority-minutes (`ADJ-1`).

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -586,1 +586,3 @@
-  fallbacks enter later as late reports with both times.
+  fallbacks enter later as late reports (`collected`, `recorded`) chained by `(device_seq, prev_leg_hash)` so gaps
+  or reordering surface deterministically in an `OutageReconciliationReport` on reconnect.
@@ -622,1 +624,2 @@
-                       deadline: AnchoredTime }       // an agent may prepare; only a human performs
+                       deadline: DcInstant, ready_for_human: bool /* all hard items Met */,
+                       missing_hard_items: Vec<RequirementRef> } // incomplete packets flagged (IW-02)
@@ -725,1 +728,2 @@
 | `fdcare custody reconcile --case C --evidence E` (human principal only) | human | M2 |
+| `fdcare custody reconcile-outage --window T0..T1` (audit late-reported legs/clocks) | read / prepare | M2 |
```

### R1-agy-19 [MEDIUM] — Align M2/M3 FS-2 Phasing, Ordered Casket+Urn Co-Interment, and Soil-Conditioned GPR (`P3B §18.4, §18.6–§18.7`)

**Analysis.** (1) `P3B:441` says `M2 (FS-2 opens)` while FS-2 is M3 (month 18; `B5 §6.3`, `P3B:474`); clarify M2 runs only the off-critical-path FS-2 calibration scaffold (`GATE-SPACE-02`); (2) `Occupied { k, of }` (`P3B:363`) cannot model mixed casket+urn co-interment or bottom-first double-depth stacking; (3) `EvidencePurchase.error_model` (`P3B:377`) ignores `E397`'s dry-soil and 30-month GPR decay.
**Rationale.** Ordered `OccupancySlot` + refusal `139 DepthOrderViolation` (using spare slot `139`) prevents unfeasible interments; soil/age-conditioned GPR couples §18's VOI planner to §13/§32's SSURGO layer.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -360,4 +360,5 @@
-pub enum SpaceKind { Grave { double_depth: bool }, LawnCrypt { n: u8 }, Crypt { n: u8, tier: u8 },
-    Niche { n: u8 }, CremationPlot { n: u8 }, Ossuary, Scattering /* non-countable */, GreenBurial }
-pub enum PhysicalState { Undeveloped, Developed, Constructed, Unusable { cause: UnusableCause },
-    Occupied { k: u8, of: u8 } }                                     // truth; sealer-held in Sim
+pub enum SpaceKind { Grave { double_depth: bool, max_urns: u8 }, LawnCrypt { n: u8 }, Crypt { n: u8, tier: u8 },
+    Niche { n: u8 }, CremationPlot { n: u8 }, Ossuary, Scattering, GreenBurial }
+pub struct OccupancySlot { kind: BurialUnitKind /* Casket|Urn */, depth_rank: u8 /* 0 = deepest (139) */ }
+pub enum PhysicalState { Undeveloped, Developed, Constructed, Unusable { cause: UnusableCause },
+    Occupied { slots: Vec<(OccupancySlot, TenantDecedentKey)>, cap_casket: u8, cap_urn: u8 } }
@@ -377,1 +378,1 @@
-    scope: EvidenceScope, cost: Claim<Money>, lead: Claim<Duration>, error_model: ErrorModelId /* HYPOTHESIS */ }
+    scope: EvidenceScope, cost: Claim<Money>, lead: Claim<Duration>, error_model: ErrorModelId /* opened_era & SSURGO (E397) */ }
@@ -424,1 +425,2 @@
 | 138 | PropertyRevenueBeforeDeliverable | 3 | LEGAL_CITED (G-DC-4) | Await the completion attestation |
+| 139 | DepthOrderViolation | 3 | ETHICAL_POLICY | Inter lower depth first or prepare Disinter packet |
@@ -441,1 +443,1 @@
-- **M2 (FS-2 opens).** `fdcare cemetery develop plan --site S --horizon Y` returns phase alternatives with flip
+- **M2 (FS-2 belief scaffold, off FS-1 critical path) / M3 (full FS-2 estate opens).** `fdcare cemetery develop plan`
```

### R1-agy-20 [MEDIUM] — Add `BL-D-RW` to `DECIDE-DEMAND-01`, COVID `ShockMask`, and `ResidenceToOccurrenceMap` (`P3A §14.3, §14.8`)

**Analysis.** (1) `P3A:309` mandates `BL-D-RW`, yet `DECIDE-DEMAND-01` (`P3A:455`) compares only vs `BL-D0` with a coin-flip `>= 10%` point threshold (`0.50` power at true 10%), colliding with `P5B §32.9`; (2) unmasked 2020–2022 COVID waves bias 2026–2028 seasonal baselines upward; (3) `spawn()` (`P3A:333`) needs a typed `ResidenceToOccurrenceMap` for suburban decedents dying in central-city hospitals.
**Rationale.** Unifies `DECIDE-DEMAND-01` across `P3A`/`P5B`, eliminates COVID-baseline bias, and models hospital dispatch skew.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -308,2 +308,4 @@
-  fitted (R8:116). Mandatory baselines: BL-D0 seasonal naive, BL-D1 life table × population, BL-D2 NB-GLM
-  (R8:128–131), and BL-D-RW persistence (X4). A model that loses to BL-D0 ships BL-D0.
+  fitted (R8:116). Historical fitting applies a versioned `ShockMask` (downweight 2020-03..2022-06 COVID waves,
+  tested on 2023–2025 holdouts). Mandatory baselines: BL-D0, BL-D1, BL-D2 (R8:128–131), and BL-D-RW (X4). A model
+  losing to BL-D0 or BL-D-RW ships the winning baseline.
@@ -334,1 +336,2 @@
-  13-10-0386/0387 (E327) and a Transferred US prior [U]; indigent and unclaimed cases are a planted stream (PX-DC-11,
+  13-10-0386/0387 (E327) and a Transferred US prior [U]; hospital concentration enters via a versioned
+  `ResidenceToOccurrenceMap` (`ModelledUncalibrated`); indigent/unclaimed cases are a planted stream (PX-DC-11,
@@ -455,6 +458,5 @@
-- **DECIDE-DEMAND-01 (read M14–M18; registered M1).** Does the hierarchical model beat BL-D0? Statistic: weekly or
-  monthly WIS skill vs BL-D0 on owned vintages, HAC (Newey–West) SE with blocks ≥ 8 weeks; "beats" needs the 95%
-  lower bound > 0 *and* a point estimate ≥ 10%. Power with AR(1) inflation (1+φ)/(1−φ) at the literal threshold:
-  φ = 0.5 → 0.47 at 52 weeks, 0.61 at 78, 0.86 at 156; φ = 0.7 → 0.31 at 52, 0.63 at 156; φ = 0 → 0.86 at 52
-  (X7 re-power). At a true 10% gain the literal ≥ 10% point rule passes with probability 0.50. This is an outcome
-  record (ADJ-7): either result closes the milestone.
+- **DECIDE-DEMAND-01 (registered M1; read M2 & M4; unified with §32.9).** Per-domain (US WONDER county×month TSV;
+  CA StatCan 13-10-0768 batch) one-sided paired WIS/CRPS test (`α = 0.025`) vs **BL-D0 and BL-D-RW** at 2–8 wk lead
+  times using HAC/AR(1) `n_eff`. Pass requires 95% LB > 2% skill (M2 power 0.41–0.60 at `n_eff 11.7–18.8`, SNR 0.5;
+  M4 0.70–0.78 at `n_eff 24–30`, X4 §2.4). Outcome record (ADJ-7): either result closes the milestone.
```

### R1-agy-21 [LOW] — Show All 12 Golden Hard-False Flags and Define 4-Tier `fdcare` Triage (`P3A §15.7`)

**Analysis.** `P3A:730–739` displays only 4 of `PLAN_SPINE §S12`'s 12 constant-false flags (`P2:754` `NoClaimFlags`), and `P3A:727` scopes bare `fdcare` triage solely to §15 custody without ranking §19 cancellation clocks (`G-REFUND`), §20 deposit deadlines (`C1`), or §18/§20 discrepancies/residuals.
**Rationale.** Prevents envelope-lint bugs and gives fresh agents one deterministic cross-subsystem priority queue.

```diff
--- a/P3A.md
+++ b/P3A.md
@@ -727,2 +727,4 @@
-Bare `fdcare` (triage) lists custody unknowns, open discrepancies and deadlines due within 24 h before anything
-else. Every custody response carries, besides the common envelope (§28):
+Bare `fdcare` (triage) orders work across four tiers: **P0** `CustodyUnknown`, identity discrepancies, active clock
+breaches; **P1** deadlines `< 24 h`, statutory cancellation clocks (§19), deposit deadlines `C1` (§20); **P2** open
+space/trust discrepancies & `R3` residuals; **P3** pending `ActPacket`s/proposals. Every envelope embeds all 12 flags:
@@ -737,2 +739,5 @@
-  "custody_attestation_claim": false, "identity_verification_claim": false,
-  "disposition_authorization_claim": false, "remains_release_claim": false }
+  "execution_authorized": false, "regulatory_compliance_claim": false, "identity_verification_claim": false,
+  "custody_attestation_claim": false, "disposition_authorization_claim": false, "remains_release_claim": false,
+  "trust_funding_claim": false, "care_fund_adequacy_claim": false, "consumer_disclosure_claim": false,
+  "legal_requirement_statement": false, "inventory_saleability_claim": false, "financial_statement_claim": false }
```

### R1-agy-22 [LOW] — Pin 16 CFR 453 GPL Checklist, Date-Stamp AH States, and Flag Spine `C044` (`P3A §16.8`, `P3B §17.4`)

**Analysis.** (1) `P3B:112` leaves `167 PriceListDraftIncomplete` under-specified by not naming 16 CFR 453.4(b)'s **6 mandatory GPL disclosures** and 453.2(b)(4)'s **16 itemized categories**; (2) `P3A:976` omits `E266`'s date qualifier (`as of 2024-10-14; post-Oct 2024 changes OPEN`); (3) **Lead note:** `P3A:823` rightly cites `C044 HYPOTHESIS` (`MOR_CLAIMS.jsonl`), whereas `PLAN_SPINE.md:81` says `C044, PARTIAL`—update `PLAN_SPINE` at integration.
**Rationale.** Makes `167` deterministically testable and prevents stale 2024 AH legality assumptions in 2026–2027 law packs.

```diff
--- a/P3B.md
+++ b/P3B.md
@@ -112,1 +112,3 @@
-    items: Vec<PriceItem>, disclosures: Vec<DisclosureTemplateId>, // the Rule's required statements
+    items: Vec<PriceItem>, // GPL must carry all 16 itemized categories of 16 CFR 453.2(b)(4) (167)
+    disclosures: Vec<DisclosureTemplateId>, // all 6 16 CFR 453.4(b) statements: selection, embalming,
+                                            // alt-container, basic-services, CPL, OBCPL (167)
```
```diff
--- a/P3A.md
+++ b/P3A.md
@@ -976,1 +976,2 @@
-- **AH and NOR.** AH is legal for humans in 26 states (AL, AZ, CA, CO, CT, FL, GA, HI, ID, IL, KS, ME, MD, MN, MO,
+- **AH and NOR.** AH is legal for humans in 26 states per NFDA **as of 2024-10-14 (post-Oct 2024 changes OPEN;
+  E266)** (AL, AZ, CA, CO, CT, FL, GA, HI, ID, IL, KS, ME, MD, MN, MO,
```
