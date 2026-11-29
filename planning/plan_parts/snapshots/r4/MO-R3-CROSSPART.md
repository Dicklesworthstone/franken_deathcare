# Marching order: round-3 cross-part pass

Root `/Users/jemanuel/projects/franken_deathcare`. Planning only. The five round-3 integrators (I1–I5) finished their
own parts and recorded edits needed in OTHER parts under `FOR OTHER PARTS` in
`planning/reviews/R3_dispositions_I{1,2,3,4,5}.md`. Apply every item addressed to your files, in place.

Binding: `planning/plan_parts/LEAD_RULINGS.md` (L6, L8, L9), `planning/plan_parts/MO-R3-INTEGRATE.md` ("How to
integrate"), `planning/PLAN_SPINE.md`, and `planning/reviews/R3_external.md` for the substance of each R3 item.

| Agent | Files (edit only these) |
|---|---|
| X1 | `planning/plan_parts/P2.md` (§7–§12), `P4.md` (§26–§28) |
| X2 | `planning/plan_parts/P3A.md` (§13–§16), `P3B.md` (§17–§20) |
| X3 | `planning/plan_parts/P3C.md` (§21–§25), `P5A.md` (§29–§31, §33), `P5B.md` (§32, App. E, F) |

Known cross-part items (non-exhaustive; read all five FOR OTHER PARTS sections):

- **Reserved acts (X1, §27.7):** mint rows the sections now need — remains division and reuniting, container
  assignment, device removal, hazard clearance, process output (§15); `EmbalmingPerformed` already minted;
  MaturityMatchAttested, BenefitClaimSubmitted, AssistanceAwarded, SubstituteRight (§19–§20); ResolutionIssued,
  ResolutionVerified and the post-restore reconciliation record (§29); `Unit` subjects via `SubjectSpec`. Phase
  rule 3 applies to the unsafe effect an interlock blocks, never to the evidence act that clears it (D15); add the
  hazard interlock and the safeguarding receive leg to §27.8. Recovery semantics stay typed (S16).
- **Types (X1 owns §7–§12):** define `TenantPartyKey` in §9.4; `Label` names `SourceRights`; `KernelCtl` single
  definition in §12.4 (others cite); `EffectClass` on the effect outbox; refusal 637 exempts `TaxCashPath`;
  §26.9 marks the care tail at m/(ρ−g) and keeps r ≤ g worlds as distress cases; §26's observatory takes
  `PhysicsDiscrepancy`; GATE-DOCSCHEMA-01's snippet sites match where snippets really are.
- **Custody and ops (X2, §15–§16):** use `RemainsUnitId` and `Unit`/`SubjectId` subjects; `Storage::Embalmed` →
  the D21 split types citing `EmbalmingPerformed`; expected incidents Λ = Σ_j ∫ β_j dA_j (recompute any number);
  reservations go through §12's commit sequencer; `AcquisitionOpportunity.value` from ADR-GYM-20; every citation of
  `ServicePromiseDropped` is refusal **199** (196–197 are §22's exposure codes); `ContinuityPacket` signing key
  from §29.11; GATE-DEMO-09 consumes `SiteResilienceEnvelope` and GATE-ASSET-02; §13.4's layout row cites §29.5.
- **Cemeteries and preneed (X2, §18–§20):** §18 inter/inurn events take a remains unit; ADR-PN-01 cites
  `ApplicableRuleSet` (ADR-LAW-04); D24/D29 link `CorrectionIntent` and GATE-ACCT-SETTLE-01.
- **Law, accounting, substrate, data (X3):** §24.4 regime-specific `PrincipalRule` (Inviolable{regime,
  exceptions}, OwnerStricter) and edition rows for Texas ch. 712, Ontario's 2012 guaranteed-only rule and day-30
  retention, NY/FL surplus routes, dated FTC constants, DS11–DS16 law and safety rows (each awaiting a non-author
  verifier); §25 compiles SurplusDisposition, PaymentAllocation and the CashLine dimensions; UA-FA-14 "falls only
  by a permitted draw"; §29.6 cites §12.4's `KernelCtl`; `NoisePlan` in §21; `HighWaterWitness` and the 233
  quarantine for S11 and GATE-DEMO-10; `IdentificationStatus` on §23's DecisionCard; §31's physics rule by decision
  sensitivity and the lumped-cooler adequacy test; one canonical `VerificationStatus` and `CrossingContract`;
  §32.5 maps map points to the `MapFeatures` denominator and 271 ↔ 728 cite each other; App. F.4 classes persistent
  keys as `Pseudonym` fields.
- **Collisions to clear:** KA-DC-45 is defined in two parts (keep §26's; give the other the next free KA-DC id in
  that section's range and update citations); refusal 507's reason names match between §25 and §33.

Finish: `python3 -I planning/plan_parts/tools/refusal_catalog.py --checks` (no collisions, no undeclared family for
your codes), `python3 -I planning/plan_parts/tools/phij_refresh.py` if refusal rows changed, and
`python3 -I planning/plan_parts/tools/assemble.py --check` (no CHECK line). Write
`planning/reviews/R3_crosspart_<X-id>.md`: `source file | item | applied / already present / not applied (why) |
where`. Lines ≤ 118 columns; no part-file names in body text; never delete files; no cargo; edit only your files.
Part 0/I, Part VI/VII and the appendices are the lead's next pass: leave their items alone.
