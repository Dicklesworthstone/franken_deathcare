# Marching order: write one part of COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md

Root: `/Users/jemanuel/projects/franken_deathcare`. You write ONE part file in `planning/plan_parts/`. The lead
integrates all parts into the final plan, so write final plan prose, not notes about the plan.

## What the plan is

FrankenDeathcare: a complete bottom-up simulation system, national digital twin and "gym" for doing and studying
every aspect of US and Canadian deathcare management — decedents in custody, funeral homes, care centres,
crematories (flame, alkaline hydrolysis, natural organic reduction), cemeteries and their finite inventories,
fleets and equipment, preneed contracts and statutory trusts, perpetual-care funds, markets and catchments,
workforce and licensing, pricing under the FTC Funeral Rule, accounting and capital — built so AI agents can manage
deathcare assets and whole deathcare companies (up to Service Corporation International scale) end to end, with
sealed-truth worlds that score agents honestly and a legal authority model that keeps licensed humans and families
in control of every reserved act. Built in Rust on asupersync and the franken suite, consuming franken_accounting
by subprocess and leveraging and expanding FrankenSim and its materials database (matdb). franken_mining's plan is
the worked example of the pattern: `~/projects/franken_mining/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENMINING.md`
(9,496 lines; read its Part 0 §0.1–§0.7 at lines 22–215 and one Part III subsystem section for style; grep, never
read whole). The newest sibling, `~/projects/franken_forestry/COMPREHENSIVE_PLAN_FOR_FRANKEN_FORESTRY.md`
(1.1 MB; grep and read ranges only), is the template for the gym (§27), agency (§28) and agent surface (§29).

## Read first (mandatory, in this order)

1. `planning/PLAN_SPINE.md` — binding names, labels, ID families, settled choices (§S7), outline (§S8), crate atlas
   (§S9), refusal blocks and exit codes (§S10), program invariants (§S11), golden flags (§S12). Never contradict it;
   if you must, write `SPINE-CONFLICT:` at the top of your file with the reason and continue with the spine's choice.
2. `planning/brenner/analyses/ADJ_lead_X1-X7.md` — adjudicated rulings ADJ-1…ADJ-14. **Rulings override pass text.**
3. Your part's sources (table below): Brenner passes `planning/brenner/analyses/B*.md` and their cross-exams `X*.md`;
   distillations `planning/brenner/distillations/*.md` (if present); MOR raw passes
   `.mor/run-20261128T192000Z/raw/P0*.md`; the audited ledger `MOR_CLAIMS.jsonl` (cite claims as `C###` with their
   audited status and use the audited `statement`, which already carries corrections); `MOR_CASE.md` (E001–E399,
   owner facts, AS-01…09, PU-1…8); `planning/idea_wizard/IDEA_WIZARD_30_5_15.md` (fold in the IW ideas mapped to your
   part; its §5 table maps IW-01…IW-15 to sections); research digests `planning/research/R1, R3–R8` (+ the R6 CSV)
   — secondary; MOR_CASE and the audits record their known errors. The owner's dossier
   `deep-research-results-chatgpt.md` is REPORT (unverified; known errors: NFDA 64.3% unverified, its $6,400 FL
   deposit uses a different contract from KAT's $6,520, "healthy 2026" omits SCI's guidance cut, the CA law date).
   `deep_research_prompt.md` is misfiled (byte-identical to the waste-management prompt, E005): do not use it.

## Content rules

- Section template per subsystem (spine §S6). Agent ergonomics is first class: for each subsystem say what an agent
  sees (verbs, envelope fields, refusals with fixes, `next_actions`) and what it may and may not do.
- Labels FACT / DESIGN / HYPOTHESIS / TARGET / OPEN / [U]. Every load-bearing FACT carries an anchor: `E###`,
  `path:line`, a command, or a URL. Never invent a citation, number, statute or URL. If you cannot verify something
  cheaply, mark it [U] or OPEN. Cheap read-only checks are allowed (grep, sed, git show, `python3 -I` on probe
  scripts in `planning/brenner/deliverables/scripts/`). Sibling repos are read-only. No cargo builds (the host is
  overloaded). Never delete any file. No web requests containing personal details.
- Numbers carry units, support, basis and label; show arithmetic for gates or cite the probe script.
- Deathcare ethics are hard rules: no agent action on identity, custody, authorization, disposition, release of
  remains, trust money, price-list publication or legal-requirement statements to consumers; no per-family price
  discrimination or grief targeting; no relationship-to-interred price attribute; no decedent PII in fixtures;
  no scraping of sites whose terms forbid it (Find a Grave, FamilySearch, BillionGraves, LADMF, NHGIS, Regrid,
  SEDAR+ are T3 excluded).
- Use the spine's crate homes (module vs crate) and names (`fdcare-`, `FDCARE-REF-`). Allocate refusal codes only
  inside your §S10 blocks.
- Decisions, not essays: short paragraphs, tables for registers, bullets for lists. Lines ≤ 118 columns. No
  process history ("pass B4 said…") in body prose beyond anchor tags; state the decision and cite the anchor.
- Use `##` for section titles exactly as numbered in spine §S8 (e.g. `## 16. Operations: …`) and `###` for numbered
  subsections (`### 16.3 Cremation scheduling and trade`). Do not write Part headings (`#`).
- End your file with a fenced block `PART-REGISTERS` listing every new ID you defined (ADR, INV, G-, refusal codes,
  GATE, DECIDE, KILL, BET, OPEN, FMT, UA-, PX-DC, KA-DC/KAT-DC) one per line as `ID | one-line meaning | section`.

## Parts

| Part id | Writer | Sections (spine §S8) | Target lines | Primary sources |
|---|---|---|---|---|
| P2 | subagent | Part II §7–§12 epistemic core | 800–1,000 | R1, mining plan Part II, forestry plan Part II (grep), B2 claim additions + X7, B6 tri-state/guards/flags + X5, B7 envelope + X6, B3 forecast lane + X1, B5 vintage/firewall types + X4, P00, IW-06 |
| P3A | cc_2 | §13 atlas, §14 demand, §15 case and custody, §16 operations | 1,000–1,250 | B2 + X7, B4 + X3 (A′, reservation register, DES), B5 data lane + X4, B3 P1 + X1, B7 custody FSM + X6, R6, R7 §2–§3, R8, P01, IW-03, IW-07, IW-13 |
| P3B | cc_3 | §17 pricing/FTC and consumer speech, §18 cemeteries, §19 preneed, §20 trusts and perpetual care | 1,000–1,250 | B6 + X5, B4 §6.5–6.6 + X3, B2 space register + X7, B3 marks/PX + X1, R4, R7 §1/§5, P01, P02, P03, IW-01, IW-04, IW-05, IW-14 |
| P3C | cod_1 | §21 assets/equipment/fleet, §22 workforce and licensing, §23 capital and the company tier, §24 law and regulation, §25 accounting, tax and the FA bridge | 1,000–1,250 | B4 + X3, B6 + X5, B1 accounting + X2, R4, R7, R8, P01, P03, IW-08, IW-09, IW-10, IW-12, IW-15 |
| P4 | cc_1 | Part IV §26 gym, §27 agency and assurance, §28 agent surface | 1,100–1,300 | B3 + X1, B7 + X6, B5 gates + X4, B6 interfaces + X5, forestry §27–§29 (grep), P02, P03, IW-02, IW-11 |
| P5A | subagent | Part V §29 postures/closures/pins, §30 crate atlas and scope control, §31 FrankenSim and matdb expansion, §33 FA bridge and upstream asks | 750–950 | B1 + X2, R3, R5, R4, B6 §6.10 + X5, P00, MOR_CASE Part B, IW-10, IW-15 |
| P5B | agy_1 | Part V §32 public-data lane + Appendix E public-data catalog + Appendix F licensing and confidentiality register | 650–850 | R6 (+ CSV), B5 + X4, B2 lanes + X7, MOR_CASE Part C (E320–E379), P00, IW-06, IW-13 |

Lead writes Part 0, Part I, Part VI, Part VII and Appendices A–D, G–J, and integrates.

When done, print exactly: `PART <id> DONE planning/plan_parts/<id>.md <line count>`.
