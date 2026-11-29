# R3 dispositions: integrator I5 (§32 public-data lane, App. E, App. F)

File edited: `planning/plan_parts/P5B.md` (783 → 1,312 lines). `phij_refresh.py` was run because refusal rows
changed. `assemble.py --check` prints no CHECK lines. `refusal_catalog.py --checks` raises nothing for 265–271.
No round-2 `FOR OTHER PARTS` item in R2_dispositions_A/B is addressed to §32, App. E or App. F.

Counts: 13 items: 8 applied, 5 adapted, 0 already present.

| Item | Disposition | How | Where |
|---|---|---|---|
| R04 (§32 side) | applied | Versioned CDC source-edition adapter (`WonderEdition`, `WonderCell`). Separate fields for released count, source support, project `[0, 9]` interval, unreliable or not-shown rate, population vintage, report lag, coding, signed revision and withdrawn status. Reliability rule is `MaxRelativeCiWidth{160}` from the Feb-2026 release and `MinDeaths(20)` before it. Infant rules kept separate. The < 20 floor is named FDC program policy, applied at release and never written as the source's verdict (271). A released zero is distinct from a suppressed cell. A coarser total is used at its own support; "backfill" of a protected cell is withdrawn (§14's ADR-DEMAND-05). Data-use terms read: no statistics on ≤ 9 deaths, no re-identification research, so red-team tests use synthetic data only. Garwood widths recomputed with `python3 -I`: 7 deaths → 166%, 8 → 154%, 20 → 93%. GATE-DATA-02 covers R3's six acceptance cases plus the floor case. | §32.1 mortality clocks; §32.2; ADR-DATA-09; §32.4 CDC adapter, FMT-SUPP-CELL-1; INV-DATA-3, INV-DATA-11; G-SUPP, G-EDITION; 271; GATE-DATA-02; OPEN-DATA-1, OPEN-DATA-9; §32.11; App. E row contracts; App. F.4 CDC row |
| R02 (data side) | adapted | §14 owns `BenchmarkSpec`, `Denominator` and refusal 729, so §32 does not define a second type. Source rows in `registries/sources.toml` carry the BenchmarkSpec fields (denominator, coverage, date, selection). The §32.5 table maps every benchmark to §14's `Denominator` variant and states what it does not measure. CBP establishment / primary-activity facts are cited from the R3 URL. Linked episodes are never counted as deaths. | §32.1 denominators fact; §32.2; ADR-DATA-10; §32.5 table; §32.6 pointer to INV-DEMAND-10; App. E row contracts |
| S04 (§32 entity resolution) | adapted | §13 already defines `ExternalIdentifier`, `SameAs::{Site, LegalEntity}`, `RelationClaim` (FMT-ATLAS-3), INV-ATLAS-9, 708 and GATE-ATLAS-02. Ingest runs two typed cascades (site identity; legal entity) and writes those types. A licence match is scoped to jurisdiction, class, subject kind and validity. An EIN/BN never alone proposes a site merge. Natural-person rows yield no core relation. GATE-TWIN-01 gains the per-relation-type 60-label sample; a type below 57/60 stays unmerged (Req. J "selects"). | ADR-DATA-05; §32.2; §32.4 note; §32.6 pointer; §32.7 note; §32.9 GATE-TWIN-01 |
| S05 | applied | `SourceRights` (an obligation set; purposes, export forms, retention, terms, lineage) is the licence component of §7.4's `Label`. Derivation unites obligations and retention, intersects purposes and export forms, and treats terms as confirmed only when every input's are. The lane is derived by `storage_lane(label, shape)` and never set. `Excluded` is a disposition with a recorded ground. Natural-person IL rows are Internal × ODbL (R-04). Derived moments keep their obligations. App. F.2 lists 12 label classes. GATE-DATA-01 arm B (384 cells, verdicts computed as meets) and arm C (47 drop-one mutants refuse 265) extend the existing lane gate; arm A's 224 cells stay. | ADR-DATA-01, ADR-DATA-06; §32.4 rights block; INV-DATA-1, -5, -6, -9; G-LANE; 265; §32.8 `data rights show`, `rights[]`; GATE-DATA-01; App. E key; App. F.2 classes; F.4 lattice |
| S06 | applied | `LineageNode` (FMT-LINEAGE-1) records each input and its role (selection, deduplication, entity match, coordinate correction, value source, routing, key-only join, rendering), and `OdblClass` is computed from it. Only a key-only join over non-ODbL keys leaves a Collective component. Public use, not only distribution, triggers the duties. The ODbL release bundle is a product route (267). Uncertain classes are `RulingPending`, treated as Derivative (OPEN-DATA-10). Arm D covers the R3 counterexamples (OSM-subtracted selection, OSM-filled coordinates, OSM-only SiteId, derivative map with and without bundle, independent NSD record). | ADR-DATA-07; §32.4 lineage; INV-DATA-2, INV-DATA-10; G-LINEAGE; 266, 267; GATE-DATA-01 arm D; GATE-DATA-03 (d); F.2 rules 1–5; OPEN-DATA-10; §32.11 |
| S07 | applied | One FMT-TERMS-1 `TermsRow` per theme × provider/source × region × release. Overture Places is permissive per provider; Addresses is permissive per country or US state, so it is not ODbL; Base, Buildings, Divisions and Transportation are ODbL. An unrecognized combination or release is held by G-TERMS-DRIFT (260). One Transportation source row with no stated licence is held (OPEN-DATA-11). Read against R3's Overture URLs on 2026-11-29. | ADR-DATA-01, ADR-DATA-08; §32.4 TermsRow; G-TERMS-DRIFT; GATE-DATA-01 arm D; App. E row contracts; F.1 row and bullet; F.2 rule 1; OPEN-DATA-11 |
| S14 (§32 routing lane) | adapted | §13 owns `RoutingQualification`, `RoutingUse`, 709, GATE-ATLAS-03, DECIDE-ATLAS-01 and OPEN-ATLAS-10. `fdcare-ingest::routing` builds each artifact under that qualification. OPEN-DATA-4 now closes on topology and use fitness (RNF lacks one-way streets and dead ends, and is not for dispatch); the default is no Canadian dispatch use. BET-DATA-2 now needs the tail, top-5 recall, top-1 ranking and worst-area thresholds, not the 2 pp median alone. | ADR-DATA-03; §32.2; §32.6 pointer; BET-DATA-2; OPEN-DATA-4; F.1 RNF bullet; App. E row contracts |
| M19 (data-release side) | applied | Field-level release contract: `FieldClass` (DirectIdentifier, Pseudonym, QuasiIdentifier, ProtectedCount, Aggregate, PublicFact), plus `ReleaseField` purpose and retention and the FMT-RELEASE-1 `ReleasePlan`. A pseudonym is potentially personal information. A public release admits only PublicFact and Aggregate fields, and an aggregate only after a recorded re-identification assessment (OPEN-DATA-12). The release register reaches §12's erasure closure. The red-team attack (obituaries, unique times, small sites) runs on synthetic tenants. | ADR-DATA-12; §32.4 release types; INV-DATA-12; G-RELEASE; 268; GATE-DATA-03 (a)(b); OPEN-DATA-12; F.4 lattice and PIPEDA row; §32.11 |
| M20 (data-release side) | applied | Release timing is bounded: a published calendar slot, never a data-dependent trigger. Public artifacts are computed from public-label inputs only, so a tenant acquisition never moves a public count, state or release time (269). The no-claim says the timing channel is bounded, not absent. | ADR-DATA-11, ADR-DATA-12; INV-DATA-12; 269; GATE-DATA-03 (c); GATE-DATA-04 (d); §32.8 permissions; §32.11 |
| Suite B attachment | adapted | The typed acquisition action is §13's `AcquisitionOpportunity` (FMT-ATLAS-4) and EVSI is §26's, so §32 owns the data side. Review-then-import (`ImportReview`, FMT-IMPORT-1): received rights, measured scope only, and a named human reviewer (270). Each exclusion records its ground (PolicyForbidden / LicenceRequired). No-fetch stays the default under either ground, and a negotiated licence is a new source row. Success is measured as decision-relevant closures per acquisition dollar (DECIDE-DATA-01, BET-DATA-3). | §32.1; §32.2; ADR-DATA-11; §32.4 ImportReview, FMT-IMPORT-1; INV-DATA-13; G-IMPORT; 270; §32.8 `data import review`; GATE-DATA-04; DECIDE-DATA-01; BET-DATA-3; F.3 Ground column |
| Req. G | applied | Confidentiality, tenant scope, purposes, obligations, export and retention are independently enforceable. Derivation preserves obligations and intersects purposes. Key substitution keeps lineage. Organization ids never alone merge sites. The storage lane is derived and is not proof of independence. | ADR-DATA-05, -06, -07; INV-DATA-1, -9, -10; §32.6 identity pointer; GATE-DATA-01; F.2, F.4 |
| T-B (§32 evidence-acquisition side) | adapted | The catalog and EVSI are §13's and §26's. §32 imports what comes back. Example: Texas HSC §712.041(d) public-on-request care-fund statement, entering as an edition row awaiting a non-author verifier. It enters with source and period and terms `Unconfirmed`, and no contract-level balance is inferred (262). A confidential-information fixture is kept apart (R3-D04 tests). App. E explains why acquisition-reachable evidence leaves the 143-source census unchanged. | ADR-DATA-11; GATE-DATA-04 (e); App. E row contracts; §32.11 |
| T-H (data-contract side) | applied | Every FMT-CROSS-1 manifest carries a `CrossingContract`: schema, rights, lineage, manifests, determinism class, producer closure, uncertainty form, and `VerificationStatus` (SourceInspected < Compiled < ContractTested < FaultTested < OperationallyObserved). A changed input invalidates exactly its lineage closure (GATE-DATA-03 (e)). | ADR-DATA-13; §32.4 crossing types; FMT-CROSS-1 row; GATE-DATA-03 (e) |

Also applied to §32's own gates, as L9 directs: requirement J. Every §32.9 row states blocks / disables / selects /
diagnostic, and GATE-TWIN-01's relation sample selects a route instead of failing the run.

New IDs: ADR-DATA-06…13; INV-DATA-9…13; G-LINEAGE, G-EDITION, G-RELEASE, G-IMPORT; FDCARE-REF-265…271 (sub-families
DATA-RIGHTS 265–270 exit 7, DATA-EDITION 271 exit 3); FMT-LINEAGE-1, FMT-TERMS-1, FMT-IMPORT-1, FMT-RELEASE-1;
GATE-DATA-02, -03, -04; DECIDE-DATA-01; BET-DATA-3; OPEN-DATA-10, -11, -12. Label classes R-01…R-12 are App. F.2 table
rows, not registered IDs.

## FOR OTHER PARTS

- **App. L (lead).** Add these R3 sources with their R3 URLs:
  - CDC provisional mortality help: https://wonder.cdc.gov/wonder/help/mcd-provisional.html (R3-R04)
  - CDC data-use restrictions: https://wonder.cdc.gov/datause.html (R3-R04)
  - ODbL 1.0: https://opendatacommons.org/licenses/odbl/1-0/ (R3-S06)
  - OSMF horizontal map layers guideline:
    https://osmfoundation.org/wiki/License/Community_Guidelines/Horizontal_Map_Layers_-_Guideline (R3-S06)
  - OSMF collective database guideline:
    https://osmfoundation.org/wiki/Licence/Community_Guidelines/Collective_Database_Guideline_Guideline (R3-S06)
  - Overture attribution: https://docs.overturemaps.org/attribution/ (R3-S07)
  - Overture Places guide: https://docs.overturemaps.org/guides/places/ (R3-S07)
  - IRS valid EINs: https://www.irs.gov/businesses/small-businesses-self-employed/valid-eins (R3-S04)
  - IRS Publication 4485: https://www.irs.gov/pub/irs-pdf/p4485.pdf (R3-S04)
  - StatCan 2025 RNF guide: https://www150.statcan.gc.ca/n1/pub/92-500-g/92-500-g2025001-eng.htm (R3-S14)
  - OPC PIPEDA interpretation bulletin:
    https://www.priv.gc.ca/en/privacy-topics/privacy-laws-in-canada/the-personal-information-protection-and-electronic-documents-act-pipeda/pipeda-compliance-help/pipeda-interpretation-bulletins/interpretations_02/
    (R3-M19)
  - Census CBP glossary: https://www.census.gov/programs-surveys/cbp/about/glossary.html (R3-R02)
  - Texas HSC ch. 712 (DS01): https://tcss.legis.texas.gov/resources/HS/htm/HS.712.htm. It is law, so it enters as
    an edition row awaiting a non-author verifier.
  - PHS Act §308(d), which OPEN-DATA-9 names as the basis of the CDC terms, needs a source and an edition row. R3
    gives no URL for it.
- **Spine §S9 / §30.5.** `fdcare-core` gains module `rights`. It is S0 and sits beside `count`, holding
  `SourceRights`, `LineageNode`, `WonderCell` and `CrossingContract`. This adds no crate.
- **Spine §S10 / App. I.4.** Block 250–299 now uses 265–271. Add DATA-RIGHTS (265–270, exit 7) and DATA-EDITION
  (271, exit 3) to I.4's DECL table if it is meant to list part-declared sub-families. `phij_refresh.py` was run.
- **P2 §7.4 / §11.4 (I1).**
  - §7.4's `Label` should name `SourceRights` (§32.4) as its licence component.
  - 214 ConfidentialityJoinViolated should cite §32's 265: confidentiality and rights are two components of one
    join.
  - §12's erasure closure should list FMT-RELEASE-1 exports (the release register).
  - §12's tenant compartment holds class R-11 imports.
  - §12.4 `DocRef.lane` stays `LicenceLane`, but that lane is now derived from the label.
- **P3A §13.4 (I2).**
  - `AcquisitionOpportunity.rights: LabelRef` should say "§7.4 Label with §32's SourceRights", not "lane".
  - `AccessState::Forbidden{policy}` corresponds to §32's `ExclusionGround::PolicyForbidden`. LicenceRequired
    corresponds to an unheld `Licensed`.
  - GATE-DEMO-11 (d)'s "§32's review-then-import" is `ImportReview` (FMT-IMPORT-1), refusal 270 and GATE-DATA-04.
  - `SourceManifest.acquisition` uses §13's `AcquisitionId`.
- **P3A §14.4 (I2).**
  - `Denominator` has no variant for mapped features (NSD/GNIS points are not operating sites) or for nonemployer
    firms. §32.5 currently maps these to `Sites` and `LegalEntities` with a qualifier; consider adding
    `MapFeatures`.
  - `RevisionStep`/`ReliabilityTag` derive from `WonderCell.revision` (signed) and the edition's rule.
  - 271 (ingest) and 728 (forecast) should cite each other.
- **P3B §20 (I3).** The §20.10 statement that per-entity balances are not observable should cite `AccessState::
  PublicOnRequest` and §32's import path for Texas §712.041 statements (R3-D04).
- **P5A §29/§33 (I4).** The suite-level contract should reuse §32's `VerificationStatus` and `CrossingContract`
  field names, or name the one canonical type. §29's closure record is `CrossingContract.producer`.
- **App. H (lead).**
  - H.7 `sources.toml`: replace `licence_confirmed` with the `rights` label (terms status, purposes,
    obligations, export, retention). Add `edition`, `access`, the BenchmarkSpec fields, terms rows (FMT-TERMS-1)
    and the exclusion `ground`.
  - H.8 `LicenceLane`: drop `ExcludedT3`, because exclusion is a disposition, and say the lane is derived.
  - `lane_sink_matrix.toml` lint: 224 rows (arm A) plus 384 label-class rows (arm B).
- **Part VI (gates).**
  - Register GATE-DATA-02 (M0, blocks), GATE-DATA-03 and GATE-DATA-04 (M2, admission, disable),
    DECIDE-DATA-01 (M3, diagnostic) and BET-DATA-3.
  - GATE-DATA-01 is now arms A–D: 224 + 384 cells, 47 mutants and 9 fixtures. Update the cell counts quoted in
    P6_lead.md lines 292, 311 and 718, App. D (ABCDG.md line 1171) and App. H (HIJ.md line 284).
- **Part VII (beads).** Append beads with dependency edges:
  - M0: FMT-LINEAGE-1 and FMT-TERMS-1; the CDC edition adapter with GATE-DATA-02; `fdcare data rights show`;
    GATE-DATA-01 arms B–D.
  - M2: FMT-IMPORT-1 with `data import review` and GATE-DATA-04; FMT-RELEASE-1 with `data release plan` and
    GATE-DATA-03.
  - M3: DECIDE-DATA-01.
  - Update the "224 cells" text in BD-036 and line 74/472.
- **App. D.**
  - Garwood exact Poisson 95% relative widths: 7 → 166%, 8 → 154%, 20 → 93%. The current rule flags ≤ 7 deaths
    and the program floor withholds 8–19.
  - Arm B: 12 × 8 × 2 × 2 = 384.
  - Arm C: drop-one mutants 0+1+2+6+4+5+5+4+5+2+6+7 = 47.
