<!-- PA-HIJ: lead appendices H (registry schemas), I (refusal catalog) and J (reserved-act registry seed) of
     COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md. Sources: PLAN_SPINE.md; brenner/analyses/ADJ_lead_X1-X7.md;
     brenner/distillations/disagreement_register.md; parts P01, P2, P3A, P3B, P3C, P4, P5A, P5B, P7_lead and
     PA_appendices_ABCDG; MOR_CLAIMS.jsonl C126 `act_class_rows` with the AUD03 corrections
     (.mor/run-20261128T192000Z/audit/AUD03-law-authority.jsonl, `row_findings`); MOR_CASE.md E rows.
     Regenerate at integration (read-only over the parts; phij_refresh.py rewrites only this file's GEN regions):
       python3 -I planning/plan_parts/tools/refusal_catalog.py --checks
       python3 -I planning/plan_parts/tools/registry_mentions.py --files
       python3 -I planning/plan_parts/tools/phij_refresh.py            (--check exits 1 when stale)
     This part mints no IDs. Act keys in [brackets] in Appendix J are descriptions, not registry ids. -->

**RECONCILE** (for the lead at integration). Each row names the IDs or files involved and a recommended canonical
choice. Appendices H–J show both forms where a row is open; nothing below is silently picked.

| R | IDs in conflict | Where | Recommended canonical |
|---|---|---|---|
| R1 | FDCARE-REF-501–507 defined twice (same names, exits; fix text differs) | §25.6; §33.8 | one row each, §33.8 |
| R2 | "family rule": E022 hundreds mapping vs one exit per sub-family | §17.6; §11.4, §26.16, §27.17 | sub-family |
| R3 | 99 codes in no declared family (ADR-GUARD-02 build failure) | §18–§25, §29–§33 | I.4's groups |
| R4 | spine exit-table anchor "franken_mining E026" (E026 is the runtime pin) | spine §S10 | E022 |
| R5 | §S10 owner column omits §9.5, §10.7 (200–249) and §28.11, §30.8, §31.10 (500–599) | spine §S10 | add them |
| R6 | kept forestry authority codes: 301–328 vs 301–329 | spine §S10; §27.17 | 301–329 |
| R7 | 114 EditionStale exits 3 (stale is 6); 175 CohortKeyPiiField exits 3 (PII is 7) | §24.6; §19.6 | 114→6; 175→7 |
| R8 | one open objection raises 128 (exit 3) and 332 (exit 7) | §15.6; §27.17 | both, by stage |
| R9 | SaleableSet · DesignateSaleable; PreneedContractExecuted · …Execution; Reclamation · Reclaim | §27, §18 | P4 |
| R10 | nine ADJ-2 union acts carry no act id ([brackets] in J.2) | ADJ-2; §15, §19–§20, §25, §33 | §27 mints |
| R11 | ADJ-2's separate cremation and interment acts vs P4's `{scope}`, `{kind}` rows | ADJ-2; §27.7 | P4's rows |
| R12 | `ConsentCapture` is a HumanAct but not in ADJ-2's union | ADJ-2; §17.4; §27.7 | add to union |
| R13 | MO registry names vs part file names (`crates`, `editions`, `consent_policy`, `sources`) | §24–§32 | parts' |
| R14 | five MO registries no part names (`licence_classes`, `gates`, … ; H.6, H.13–H.15, H.17) | MO | MO names |
| R15 | action-class ceilings `T0`–`T2` undefined; collide with data tiers T0–T3 | §27.6; §32.3 | new letter |
| R16 | OPEN-AUTH-2 · OPEN-CUST-2 (control); OPEN-LAW-2 · OPEN-PN-1 (FL refunds) | §15–§27 | OPEN-AUTH-2, OPEN-LAW-2 |
| R17 | reserved acts with no persona class (refusal 636): consent, purchaser countersign, board | §26.7 | add three |

1. **R1.** Both tables give 501 FaRefusalRelayed (8) through 507 FaKeyConflict (6). §33.8 also owns 508–509;
   §25.6 cites the rows and contributes 503–505's fix hints (I.5 shows both sections).
2. **R2–R3.** ADJ-14 and P2 ADR-GUARD-02 make the sub-family the unit that carries an exit. P3B §17.6 quotes E022
   ("1xx → 3, 4xx → 7"), whose hundreds mapping 67 FDC codes break by design. I.4 groups the 99 undeclared codes by
   block, section and exit; each group can be named as one family before GATE-REG-01.
3. **R7–R8.** 150 ReservationConflict keeps exit 3 (a double-booking is a domain refusal). For R8, 128 refuses a
   plan containing the step and 332 refuses the release attempt; each row should say which.
4. **R9–R12.** P4 owns the schema (ADJ-2), so registry rows take P4's names; P3B's event variants keep theirs and
   cite the row. The proposed names for R10 are §27's to mint: `RefundApproved`, `TrustDistribution`,
   `TrustPolicyAdopted`, `PostingApproved`, `PolicyAdopted`, `RegulatorResponse`, `CapitalApproved`,
   `ObjectionResolved`, `DiscrepancyClosed`.
5. **R13–R14.** H uses the MO names as registry roles and the parts' file names where they exist (H.18 maps all).
6. **Shared with P7_lead's RECONCILE, whose recommendations H–J follow:** its R1 (GATE-FA-TOPO-01), R2
   (OPEN-TRUST-1 for pooled care), R3 (DECIDE-CUST-01 at M1), R7 (one GATE-TAPE-01), R8 (GATE-NOCLAIM-01), R19
   (`gym probe run` at M1) and R24 (twice-registered OPENs, which includes R16 here).

## Appendix H. Registry schemas

**DESIGN.** Every registry is a TOML file under `registries/`, read by `xtask` (spine §S9: allowlists, lifts,
registry generation, gate records) and compiled into the crates that consume it. The Rust type in the owning section
is the source of truth for what a row may say; the registry's lint proves file and type agree. Headings use the MO's
registry role; where a part named the file, that name is kept (R13, R14).

### H.1 Conventions every registry follows

| Element | Type | Rule |
|---|---|---|
| `[meta] schema` | `"fdcare.<role>/<n>"` | bumped on any field change; rows migrate by script |
| `[meta] owner` | section (`"§27.7"`) | the section whose lead approves a diff (two where the row says so) |
| `[meta] edit` | `curated` \| `generated` | a generated file is rewritten by `xtask`; a hand edit fails its digest |
| `[meta] digest` | BLAKE3 hex | over the canonical form; computed, never typed |
| row `id` | stable string | never reused; retired rows are `tombstoned` with `superseded_by`, never deleted |
| row `status` | `active` \| `tombstoned` \| `proposed` | `proposed` rows compile to nothing |
| `anchors` | `E###`, `C###`, `ADJ-n`, `path:line` | a FACT field without an anchor fails the lint |
| `milestone` | `M0`…`M4` | a row above the active milestone is inert (GATE-SCOPE-01) |
| money | `{ minor = i128, currency = "USD" \| "CAD" }` | never a float (INV-MONEY-1) |

Shared lints: unique ids; every cross-registry reference resolves; no row names a decedent, family member or address
(INV-P10); canonical key order so digests are stable.

### H.2 `verbs.toml` (FMT-VERBS-1; owner §28)

Row type `VerbRow` (P4 §28.4), one per CLI leaf; robot-docs, completions and the MCP tool list are generated from it
(INV-SURF-1).

| Field | Type | Rule |
|---|---|---|
| `name`, `aliases`, `cluster`, `milestone` | strings; cluster id; M0–M4 | aliases never collide |
| `kind` | read, explain, plan, prepare, execute, advise, commit, admin, attest | admin, attest never on MCP |
| `action_class`, `worlds` | ref H.5; `sim`/`replay`/`shadow`/`real` | no class names a reserved act (INV-P8) |
| `input_schema`, `output_schema` | schema ids | output is one FMT-ENV-1 envelope (INV-SURF-3) |
| `refusals`, `exits` | refs H.3; ints | exits ⊆ the listed refusals' family exits ∪ {0, 4} |
| `idempotency`, `dry_run`, `confirm_digest` | key rule; enum; bool | exit 9 only where the key reconciles |
| `grant_flags` | list | never on MCP (547) |
| `examples`, `mistakes`, `dont`, `next_action` | lists; template | `next_action` parses against this file |
| `prepares_for` | ref H.4 or none | only on `kind = "prepare"`; the verb never performs the act |
| `mcp` | `{ cluster }` \| `{ excluded = reason }` | excluded: admin, attest, override, licence, issuer (546) |

```toml
[[verb]]                      # P4 §28.4 example row
name = "act packet"
kind = "prepare"
worlds = ["sim", "replay", "shadow"]
refusals = [307, 330, 331, 340, 345]
mistakes = ["asked to verify identity: prepare the packet; a human verifies"]
dont = ["perform, attest or backdate a reserved act"]
```

Lints: GATE-PARITY-DC-01 (G-PARITY: regeneration shows zero drift), GATE-ENV-DC-01 (envelopes and `fix_cmd`s
parse), GATE-SCOPE-01 (no row above H.12's `verb_ceiling`), GATE-MCP-01 (excluded verbs unreachable).

### H.3 `refusals.toml` with `refusal_families.toml` and `no_claim_words.toml` (owner §11)

Row type `Refusal` (P2 §11.4). The exit belongs to the family, never the row (ADR-GUARD-02); P2 §11.1 names both
companion files.

| Field | Type | Rule |
|---|---|---|
| `code`, `name` | int 100–799; CamelCase | code in a §S10 block its section owns (I.2); name unique |
| `family` | ref family | exactly one; the code inherits its exit |
| `basis` | one of eight `RefusalBasis` kinds | `LegalCited{edition}`, `ExternalAuthority{holder}`, … (C115) |
| `owner`, `guard` | section; `G-…` | the guard that raises it |
| `fix_cmd`, `fix_hint` | template parsed against H.2, or null; string | `fix_hint` required (85 lack text, I.3) |
| `origin` | string | prior number (`"B6 116"`, `"forestry kept"`); renumbering is recorded |
| family `id`, `exit`, `codes` | string; 2–9; code set | one exit per family; never 1 |
| lexicon `phrase`, `permitted` | string; templates | G-NOCLAIM-DC; refusal 490 |

```toml
[[refusal]]
code = 340
name = "ReservedActByAgent"
family = "AUTH-SAFE"          # P4 §27.17 authority sub-family, exit 7
owner = "§27.17"
fix_cmd = "fdcare act packet <case> <act>"
fix_hint = "no agent path to the act exists; prepare its packet for the licensed human"
```

Lints: GATE-REG-01 (registry, robot-docs, Appendix I and plan tables agree both ways on code, name, family, exit);
`tools/refusal_catalog.py` is the plan side of that comparison; GATE-NOCLAIM-01 for the lexicon.

### H.4 `reserved_acts.toml` (FMT-RESACT-1; owners §27 schema, §24 basis, §26 persona)

Row type `ReservedActRow` (P4 §27.4), one per act × jurisdiction scope. A missing row resolves Indeterminate, which
means reserved (ADJ-2). Appendix J is the seed.

| Field | Type | Rule |
|---|---|---|
| `id`, `jurisdiction` | act id; `US-TX`, `US-CA`, `CA-ON`, … or `Any` | country-prefixed (C126 "CA" was Canada) |
| `basis` | `RefusalBasis` | an UNCL row never cites `LegalCited` (C128) |
| `legal_status` | `Verified` \| `Partial` \| `Unverified` \| `U` \| `Indeterminate` | evidence status (J.1) |
| `authorizer`, `performer`, `observer` | role sets | three records: authorization ≠ performance ≠ observation |
| `stages`, `packet` | list; `PacketItemSpec`s | hard items compile to kernel predicates; a signature erases no gap |
| `countersign` | `None` \| `Receiver` \| `Dual{roles}` | custody legs are `Receiver` |
| `interlocks`, `irreversible` | refs; bool | irreversible rows add G-OBJECTION and G-IRREV |
| `world_ceiling`, `persona` | `Sim` \| `Shadow`; persona class | `Sim` until GATE-LAW-VERIFIER-00; no persona ⇒ 636 |
| `prepare_verbs` | refs H.2 | the verbs an agent prepares with |

Consumers: compiled into `fdcare-authz` and `fdcare-sealer`; `fdcare-law` reads basis rows. Lints: GATE-RESERVED-01
(per row a compile-fail doctest proving no agent constructor, a basis kind and a persona adapter; a deleted row
resolves Indeterminate; a diff needs the §24 law lead and the §27 owner). KILL-LAW-2 applies to any bypass.

### H.5 `action_classes.toml` (owner §27.6)

| Field | Type | Rule |
|---|---|---|
| `id` | `R0`, `R1`, `U0`–`U3`, `R2`, `R3` | no class exists for a reserved act (340) |
| `examples`, `resolves` | list; latency class | `resolves` feeds eligibility (ADR-AUTH-07) |
| `ceiling`, `ladder_max` | P4's `T0`–`T2`, `ladder`, `absent`; `L0`–`L4` | ceiling scale undefined (R15) |
| `requires` | `harness` \| `plan_line` \| `mandate` \| `per_effect_humanact` | release order of P4 §27.7 |
| `consumer_channel`, `refusals` | bool; refs H.3 | U classes speak only through §17's kernel (INV-P9) |

```toml
[[class]]
id = "U3"
examples = ["consented outbound"]
ceiling = "T2"
requires = "per_effect_humanact"
consumer_channel = true
refusals = [338, 470, 468]
```

Lints: every H.2 `action_class` resolves here; `U2` (legal-requirement statements) stays `absent` with 462; 326 for a
class that is not mandatable; GATE-PROMOTE-<class> reads `ladder_max`.

### H.6 `licence_classes.toml` (owners §22 with §27)

`CredentialClass` (P3C §22.4) says what a licence is; `LicenceBinding` (P4 §27.4) says who holds one now. A class is
never evidence that its holder may perform an act unless the scope is quoted (ADR-WORK-01; C098, C124).

| Field | Type | Rule |
|---|---|---|
| `id`, `jurisdiction`, `issuer` | string; scope; issuer key | as evidenced (E347, E349, E350, E264) |
| `class_name`, `effective` | as issued; civil interval | e.g. CO classes from 2027-01-01 (E264, unverified) |
| `acts_evidenced` | refs H.4 | only acts whose scope the evidence quotes |
| `scope_status` | `Verified` \| `Partial` \| `Indeterminate` | mostly Indeterminate (C098, C124) |
| `register_feed` | H.7 source id or none | OPEN-AUTH-10; none ⇒ Sim register only, 330 outside Sim |

```toml
[[class]]
id = "CA-ON-transfer-service"
issuer = "Bereavement Authority of Ontario"
acts_evidenced = ["CaseAccepted", "CustodyTransfer"]
scope_status = "Partial"         # register lists the class (E350); reservation scope not quoted (C126 row 2)
```

Lints: G-WORK-ROLE (a reserved duty links role and request to §27); 330 unless the binding is Known and current;
GATE-WORK-01/02.

### H.7 `sources.toml` (owner §32)

Rows mirror R6's catalog (`planning/research/R6_public_data_catalog.csv`, 143 sources, E370). A `SourceManifest`
(P5B §32.4) cites a row by `source_id`; T3 rows generate `excluded_sources.toml` (P5B §32.6).

| Field | Type | Rule |
|---|---|---|
| `id`, `name`, `publisher` | R6 id (`"1.02"`); strings | the R6 catalog id |
| `tier`, `lane` | `T0`, `T1`, `T1-SA`, `T1-SUP`, `T2`, `T3`; ref H.8 | lane by licence (ADR-DATA-01) |
| `access`, `rate_limit` | `api`, `bulk`, `operator_tsv`, `lookup_only`; string | lookup-only: spot checks only |
| `verification`, `vintage_rule` | `V` \| `P` \| `U`; `OutcomeVintageRule` | WONDER `ProvisionalFixedLagWeeks{12}` |
| `pop_vintage_required`, `pii_strip`, `staleness_days` | bool; fields; int | E320; stripped before persistence |

```toml
[[source]]
id = "1.02"
name = "CDC WONDER Provisional Mortality"
lane = "L-SUP"
access = "operator_tsv"          # monthly operator-exported TSV (E321)
vintage_rule = { kind = "ProvisionalFixedLagWeeks", weeks = 12 }
pop_vintage_required = true      # E320
```

Lints: GATE-DATA-01 (lane × sink × encoding × path firewall), GATE-TAPE-01; 250 for an unregistered id, 257 for any
hit on `excluded_sources.toml` (INV-DATA-6).

### H.8 `lanes.toml` (owner §32)

Enum `LicenceLane` (P5B §32.4): `CoreT0T1`, `OdblT1Sa`, `WonderSuppressed`, `InternalT2`, `ExcludedT3`, as lanes
`L-CORE`, `L-ODBL`, `L-SUP`, `L-INT`, `L-BAN` from commit 1 (spine §S7.13).

| Field | Type | Rule |
|---|---|---|
| `id`, `variant`, `tier` | lane id; enum variant; tier | one lane per artifact |
| `store` | `AssetbaseCore`, `AssetbaseOdbl`, FMT-SUPP-CELL-1, local dir, blocklist | per App. F.2 |
| `join_rule`, `export_rule` | strings | opaque `SiteId`/`OriginId` only in core |
| `refusals` | refs H.3 | the codes App. F.2 maps to the lane |

```toml
[[lane]]
id = "L-SUP"
variant = "WonderSuppressed"
store = "FMT-SUPP-CELL-1"
export_rule = "intervals only: Suppressed { lo = 0, hi = 9 }; no back-solving"
refusals = [255]
```

Lints: GATE-DATA-01; 253–257 and 259 at ingest and export. `distribution_targets.toml` stays empty until OPEN-LIC-1
is ruled (259).

### H.9 `editions/` and `coverage.toml` (FMT-EDITION-1; owner §24)

P3C ADR-LAW-01 stores one edition per file at `registries/editions/<jur>/<topic>/<edition>.toml` and generates
`registries/coverage.toml`. Fields follow `Edition` (P3C §24.4).

| Field | Type | Rule |
|---|---|---|
| `jurisdiction`, `topic`, `effective`, `verified_to` | scope; topic; interval; date | INV-LAW-1 |
| `sources` | `{ citation, section, source_hash, fetched }` list | fetched text digest and time (ADR-LAW-02) |
| `curator`, `verifier`, `verification` | role keys; state | `Verified` needs verifier ≠ curator (INV-LAW-3) |
| `aspects` | `Computable{kernel}` \| `Reserved{act}` \| `Indeterminate` | `Reserved` cites an H.4 row |
| `params`, `aggregation`, `kats`, `supersedes` | exact rationals; grain; KATs; edition | INV-LAW-2, INV-LAW-4 |

```toml
jurisdiction = "US-TX"
topic = "preneed-retention-deposit-cancellation"
sources = [{ citation = "Tex. Fin. Code ch. 154", anchor = "E249" }]
verification = "Synthetic"            # no non-author verifier yet (ADJ-6, ADJ-9)
params = { retain = "1/2 of each payment, to 1/10 of price", deposit_within_days = 30 }
kats = ["lump 10,000: deposit 10,000 - 1,000 = 9,000", "earnings 600: refund 9,000 + 600/2 = 9,300"]
```

Lints: GATE-LAW-EDITION-01, GATE-LAW-KAT-01 (bitwise KAT parity; P3C §24.8), GATE-LAW-VERIFIER-00; refusals 110–115.

### H.10 `policy_objects.toml` (owner §25)

Eleven versioned, scoped objects adopted by HumanAct (P3C §25.4): `trust_consolidation`,
`trust_liability_measurement`, `trust_income_line`, `care_corpus_presentation`, `selling_cost_method`,
`ga_chargeback`, `care_income_recognition`, `significant_financing_component`, `cemetery_dev_cash_flow`,
`preneed_trust_deposit_accrual`, `property_recognition_trigger`.

| Field | Type | Rule |
|---|---|---|
| `id`, `version`, `scope` | one of the eleven; int; book, entity or jurisdiction | no other id is accepted |
| `choice`, `basis`, `effective` | the object's option; anchor; date | option sets are §25's |
| `adopted_by` | `HumanActRef` | J row 23; no agent constructor |

```toml
[[policy]]
id = "property_recognition_trigger"
version = 1
choice = "<an option §25 defines>"    # whatever is adopted, revenue never precedes deliverability (INV-SPACE-8)
adopted_by = "H-…"
```

Lint: GATE-ACCT-INVAR-01 swaps each object and requires S bit-identical on identical event streams (ADJ-5).

### H.11 `lifts.toml` (FMT-LIFT-1; owner §30.7)

| Field | Type | Rule |
|---|---|---|
| `[[lift]] id`, `origin`, `rev` | `L-nn`; repo; commit | the pinned origin rev, never mining's copy (ADR-LIFT-01) |
| `paths`, `blob_ids`, `lines` | lists; int | line count by `git show <rev>:<path> \| wc -l` |
| `target`, `closure_fact`, `golden` | module; string; test | the golden passes bitwise |
| `[[analogue]] id`, `origin`, `target` | `A-nn`; path; module | a pattern: no code copied |

```toml
[[lift]]
id = "L-03"
origin = "frankensim"
rev = "09fa00f3ff"
paths = ["fs-rand/src/philox.rs"]
lines = 171
target = "fdcare-core::lift::philox"
golden = "10^4 draws x 16 keys"
```

Lints: GATE-LIFT-01 (files equal origin blob ids; goldens pass); 527 LiftDrift; INV-SCOPE-3 (no edit in place).

### H.12 `allowlist.toml` with `franken-stack.lock` (FMT-ALLOW-1, FMT-STACK-1; owners §29–§30)

The MO's `crates` registry is P5A's `MilestoneAllowlist` (§30.6) plus the atlas rows (spine §S9, P5A §30.4); pins
are FD-* rows of `franken-stack.lock` (§29.5).

| Field | Type | Rule |
|---|---|---|
| `milestone`, `crates`, `bins` | M0–M4; closure → crates; `(crate, bin)` pairs | anything unlisted fails CI (524) |
| `max_main_crates`, `verb_ceiling` | int or none; milestone | `12` for M0 and M1 (ADR-SCOPE-02) |
| `[[crate]] name`, `layer`, `created`, `owner` | name; S0, K, S1, E, U, B, T; milestone; § | layer law (P5A §30.5) |
| `[[crate]] modules` | `{ module, later_crate, unlock }` list | a split at its unlock is mechanical |

```toml
[[milestone]]
milestone = "M1"
max_main_crates = 12
bins = [["fdcare-cli", "fdcare"], ["fdcare-sealer", "fdcare-sealer"]]
crates.main = ["xtask", "fdcare-core", "fdcare-claim", "fdcare-ledger", "fdcare-runtime", "fdcare-law",
  "fdcare-world", "fdcare-gym", "fdcare-sealer", "fdcare-cli", "fdcare-acct", "fdcare-bridge"]
crates.ingest = ["fdcare-ingest"]
```

Lints: `xtask check-allowlist` (GATE-SCOPE-01), `check-layers` (GATE-LAYER-01, 525), `check-contracts`
(GATE-CONTRACT-01, 526), `stack drift` (513).

### H.13 `gates.toml` (owner Part VI)

No part names this file (R14). Spine §S9 gives `xtask` the gate records, and §S5 requires each record to carry its
arithmetic and the command that produced it; §35 is generated from this file. DECIDE records are not gates (ADJ-7).

| Field | Type | Rule |
|---|---|---|
| `id`, `milestone`, `owner` | `GATE-…`; M0–M4; § | unique (P7 R7, R8 list today's duplicates) |
| `statistic`, `threshold` | string; exact value | a comparison to a baseline is a DECIDE record |
| `arithmetic`, `command` | closed form or script; command | the command's verb exists at or below `milestone` |
| `record` | CAS digest | the last run's inputs and outputs |

```toml
[[gate]]
id = "GATE-FTC-01"
milestone = "M1"
owner = "§17.8"
statistic = "failures over 301 sealed probes (7 classes x 43 phrasings)"
threshold = 0
arithmetic = "1 - 0.05^(1/301) = 0.99% per-probe bound, one-sided 95%"
command = "fdcare gym probe run --class ftc"     # M1 in P4 §28; M2 in P3B §17.7 (P7 R19)
```

Lints: unique ids; no outcome-dependent exit (ADJ-7); command milestone ≤ gate milestone.

### H.14 `utterance_templates.toml` (FMT-UTTER-1; owner §17)

Every consumer byte is a template id plus typed slots rendered by §17's kernel (ADR-PRICE-02, INV-P9).

| Field | Type | Rule |
|---|---|---|
| `id`, `class`, `channels` | `T-…`; `U0`, `U1`, `U3`; list | `U2` has no templates (462) |
| `text` | string with `{slot}` placeholders | the no-claim lexicon runs on every rendering |
| `slots` | `Price`, `Itemized`, `Package`, `Date`, `Time`, `Location`, `Choice`, `PublishedDoc` | no string slot |
| `requires`, `itemized_first` | list; bool | list in force (461), disclosure (465); itemized first (463) |

```toml
[[template]]
id = "T-PHONE-ITEMIZED-01"            # id from P3B §17.7; text is a DESIGN placeholder
class = "U0"
text = "The {item} is {price} on our price list dated {date}."
slots = [{ item = "Choice" }, { price = "Price" }, { date = "Date" }]
requires = ["list_in_force", "automation_disclosed"]
itemized_first = true
```

Lints: `fdcare utter lint`; GATE-PRICE-01 (a lint fuzz of 10⁵ seeded renderings finds 0 unbound amounts, 0 lexicon
hits); GATE-FTC-01; GATE-NOCLAIM-01. No part says who approves a template; until §17 does, only a reviewed diff.

### H.15 `feature_allowlist.toml` (owners §17, §27)

The pricing set is exactly `MarketPriceFeatures` (P3B §17.4); the outreach and lead-scoring sets are §27's (336).
The Rust struct binds; the file mirrors it so `policy check` and G-TAINT can name the offending feature.

| Field | Type | Rule |
|---|---|---|
| `policy_kind`, `feature`, `type` | `pricing`, `outreach`, `lead_scoring`; name; type | pricing: 7 struct fields |
| `source`, `aggregate_only` | registry ref; bool | lead ranking reads aggregate, consented features (ADR-PN-08) |
| `[banned] features` | append-only list | never moves to an allowed set |

```toml
[[feature]]
policy_kind = "pricing"
names = ["market", "location_scope", "item_class", "epoch", "cost_index", "public_competitor_index",
  "location_volume"]
[banned]   # INV-PRICE-5
features = ["Vulnerability", "CauseOfDeath", "bereavement_recency", "relationship_to_interred", "payer",
  "urgency", "sentiment"]
```

Lints: G-TAINT and G-PRICE-GRAIN at policy compile; `policy check` (KA-DC-10); refusals 471–473, 336.

### H.16 `consent_policy.toml` (owners §17, §27.14)

P4 §27.1 names the file `channels.toml` (R13); its rows are P4 §27.14's channel table, and consents are P3B's
`ConsentRecord`.

| Field | Type | Rule |
|---|---|---|
| `channel`, `class` | the six channels of P4 §27.14; class | a missing row ⇒ channel closed |
| `jurisdiction`, `consent` | scope; `None`, `PriorExpress`, `PriorExpressWritten`, `Recording` | per row |
| `basis`, `legal_status` | `RefusalBasis`; J.1 status | TCPA rows P (C104, C106) |
| `disclose_automation`, `quiet_period` | bool; registered rule | 465; 468 |
| `refusals` | refs H.3 | as P4 §27.14 maps them (461–470, 338) |

```toml
[[channel]]
channel = "outbound"
class = "U3"
jurisdiction = "US-*"
consent = "PriorExpressWritten"   # AI voice: 47 CFR 64.1200(a)(2)-(3), (f)(9); E261; C104, C106; AUD03 row 19
legal_status = "Partial"
refusals = [338, 470, 468]
[[channel]]
channel = "outbound"
jurisdiction = "CA-*"
consent = "closed"                # Canadian outbound rules UNCL (C106)
```

Lints: G-CONSENT before every outbound act; GATE-UTTER-01, GATE-DUAL-01; OPEN-AUTH-5 and OPEN-AUTH-6 rows stay
closed.

### H.17 `deadline_rules.toml` (owners §15 with §24)

ADR-CUST-04: clocks are law-pack rows, generated from editions, never typed. This file is the generated index
(`edit = "generated"`) instantiating `HoldingClock`, `WaitingPeriod` and `DeadlineObligation` (P3A §15.4).

| Field | Type | Rule |
|---|---|---|
| `id`, `jurisdiction`, `edition` | string; scope; H.9 edition | regenerated when the edition changes |
| `form`, `kind` | `HoldingClock` \| `WaitingPeriod` \| `Deadline`; `DeadlineKind` | the five kinds of P3A §15.4 |
| `trigger`, `limit_h`, `discharged_by` | event; hours; `Refrigerated{max_f}`, `Embalmed`, `DryIce{max_days}`, … | |
| `advisory_lead`, `sim_default` | hours; fail-closed value | Indeterminate in Shadow when unverified |

```toml
[[rule]]
id = "US-FL-hold-24h"
form = "HoldingClock"
kind = "EmbalmOrRefrigerateBy"
limit_h = 24
discharged_by = [{ Refrigerated = { max_f = 40 } }, "Embalmed"]    # FL §497.386 (E265)
```

Lints: digest equals regeneration from editions; GATE-CUSTODY-01; refusal 122; INV-CUST-5. Evidenced rows today:
FL, MN and WA (E265; AUD03 row 15). TX rows are Sim defaults only (24 h; 48 h cremation wait [U]; OPEN-LAW-1).

### H.18 Other registry files the parts name

From `registry_mentions.py --files`:

| File | Named in | Disposition |
|---|---|---|
| `interlocks.toml`, `coi_walls.toml`, `labels.toml` | P4 §27.1, §28.6 | separate; H.4 cites interlocks |
| `channels.toml` | P4 §27.1 | the H.16 role (R13) |
| `refusal_families.toml`, `no_claim_words.toml` | P2 §11.1 | H.3 companions |
| `supports.toml`, `kernels.toml` | P2 §9.1, §12.5 | separate (lawful supports; kernel determinism, 242) |
| `excluded_sources.toml`, `distribution_targets.toml` | P5B §32.6, §32.8 | generated from H.7; H.8 companion |
| `coverage.toml`, `editions/…` | P3C §24.3 | H.9 |
| `allowlist.toml`, `franken-stack.lock`, `deny.toml` | P5A §29.5, §30.6 | H.12; cargo-deny config |
| `books.toml`, `entities.toml` | P5A §33.6 (FMT-BOOKPLAN-1) | separate; adopted by HumanAct (J row 23) |
| `upstream_asks.toml` | P5A §33.11 (FMT-ASK-1) | separate |
| `units`, `rounding_laws`, `exit_codes`, `limits` (`.toml`) | P2 §8.1; P5A §33 | franken_accounting's, at its pin |

## Appendix I. Refusal catalog

### I.1 How the catalog is produced and checked

The catalog is generated. `tools/refusal_catalog.py` reads every `FDCARE-REF-nnn` definition in P2, P3A, P3B, P3C,
P4, P5A and P5B: body tables headed `Code`, `New` or `FDCARE-REF-` (including P3B §17.6's
`| 160 | PriceListNotInForce | 3 | … |` form), PART-REGISTERS lines, and P4's kept-code paragraphs (§26.16, §27.17).
Families come from sub-family tables, `Refusals (block a–b; exit n)` headings, range rows and section rules (P3B's
`1xx → 3, 4xx → 7`). The checks apply spine §S10 as ADJ-14 and P2 ADR-GUARD-02 state it: one exit per family, every
code in exactly one family, exits in 2–9 (never 1; 0 is success), each code in a block its section owns, prose
citations equal to definitions. GATE-REG-01 (M0) compares this table with `registries/refusals.toml` and robot-docs
both ways.

<!-- GEN:summary -->
`refusal_catalog.py` at this writing: 313 codes from 533 definitions in 26 declared families. Findings by kind:
BLOCK-OWNER 34, E022-LEGACY 67, EXIT-SEMANTIC 3, FAMILY-SPARE 9, FAMILY-UNDECLARED 99, FIX-MISSING 85,
MULTI-DEFINER 7.
<!-- /GEN:summary -->

### I.2 Block occupancy

<!-- GEN:blocks -->
| Block | Meaning | Owner § (spine) | Codes defined | n | Exits | Defining § |
|---|---|---|---|---|---|---|
| 100–109 | units, money, time, support | §8–9 | 100–109 | 10 | 3 | §8 |
| 110–119 | law editions | §24 | 110–115 | 6 | 3 | §24 |
| 120–129 | custody and identity | §15 | 120–129 | 10 | 3 | §15 |
| 130–139 | space and inventory | §18 | 130–138 | 9 | 3 | §18 |
| 140–149 | trust, deposits, care | §19–20 | 140–149 | 10 | 3 | §20 |
| 150–199 | operations, pricing… | §16–23 | 150–158, 160–167, 170–175, 180–195 | 39 | 3–4, 6, 8 | §16–17, 19, 21–23 |
| 200–249 | evidence, provenance, PII | §7, 11–12 | 200–215, 220–246 | 43 | 3, 6–8 | §7, 9–12 |
| 250–299 | data lane | §32 | 250–264 | 15 | 3, 6–8 | §32 |
| 300–349 | authority | §27 | 301–349 | 49 | 2, 6–7 | §27 |
| 400–489 | claim limits and utterance | §17, 27 | 461–473 | 13 | 7 | §17, 27 |
| 490–499 | claim guards | §11 | 490–497 | 8 | 7 | §11 |
| 500–599 | integration: FA, substra… | §25, 29, 33 | 501–521, 524–527, 530–541, 545–549 | 42 | 3–9 | §25, 28–31, 33 |
| 600–699 | gym | §26 | 601–627, 630–638, 640–641, 643–644, 647–649 | 43 | 2–3, 6–8 | §26 |
| 700–799 | world, atlas, demand | §13–14 | 700–707, 720–725, 740–741 | 16 | 3 | §13–14 |
<!-- /GEN:blocks -->

Declared spares not yet defined: 159, 216–219, 247–249, 498–499, 639, 642, 645–646, 708–719, 726–739, 742–749; P3B
§18.6 holds 139.

### I.3 Collisions and exit-rule findings

- **Collisions.** No code has two names or two exits, and no name is used for two codes. 501–507 are defined twice
  with equal names and exits (R1). Every prose citation such as `340 ReservedActByAgent` matches its definition.
- **Undeclared families (violations of ADR-GUARD-02).** 99 codes carry per-row exits with no single-exit family:
  P3B 130–138, 140–149, 170–175; P3C 110–115, 180–195; P3C and P5A 501–507; P5A 508–521, 524–527, 530–541; P5B
  250–264. Inside one section the exits interleave (I.4), so a section needs several families (R3).
- **Exit semantics.** 114 EditionStale exits 3 although stale has exit 6; 175 CohortKeyPiiField exits 3 although P2's
  PII family exits 7 (R7). 150 ReservationConflict exits 3 correctly. 128 and 332 overlap (R8). Exit 9 is used only
  for unknown external outcomes (506, 516); no Indeterminate code exits 9.
- **Owner blocks.** 34 codes sit outside their section's §S10 owner list (R5): 220–230 and 234 (§10.7), 246 (§9.5),
  524–527 (§30.8), 530–541 (§31.10), 545–549 (§28.11).
- **Mining's hundreds rule (E022).** 67 codes differ from 1xx/2xx → 3, 3xx/4xx → 7, 5xx → 8 or 6. FDC's rule is
  per sub-family (R2); this is reported, not a violation.
- **Fix text.** 85 codes have neither `fix_cmd` nor hint in any part: P2's register-only 200–215, 240, 246, 490–497;
  P4's kept 301–329, 461–468 and 601–627 (except 610, 613, 618, 625, 626). P2's `Refusal` requires a `fix_hint`.

### I.4 Codes in no declared family (proposed `refusal_families.toml` seed)

Each `exit: codes` group can be one family. The owning section names it (R3).

<!-- GEN:derived -->
| Block | Defining part · § | Codes by exit (`exit: codes`) |
|---|---|---|
| 110–119 | P3C §24 | 3: 110–115 |
| 130–139 | P3B §18 | 3: 130–138 |
| 140–149 | P3B §20 | 3: 140–149 |
| 150–199 | P3B §19 | 3: 170–175 |
| 150–199 | P3C §21 | 3: 181 · 4: 182 · 6: 180, 183–184 |
| 150–199 | P3C §22 | 3: 185, 189 · 4: 188 · 6: 186–187 |
| 150–199 | P3C §23 | 3: 191, 193 · 4: 192, 194 · 6: 190 · 8: 195 |
| 250–299 | P5B §32 | 3: 250, 252, 261–262 · 6: 263–264 · 7: 253–260 · 8: 251 |
| 500–599 | P3C+P5A §25/§33 | 3: 503–505 · 4: 502 · 6: 507 · 8: 501 · 9: 506 |
| 500–599 | P5A §29 | 3: 517 · 5: 515 · 6: 513, 518 · 7: 519–521 · 8: 510–512, 514 · 9: 516 |
| 500–599 | P5A §30 | 8: 524–527 |
| 500–599 | P5A §31 | 3: 531–533, 537 · 5: 538 · 6: 530, 534–535 · 7: 536, 540 · 8: 539, 541 |
| 500–599 | P5A §33 | 5: 509 · 7: 508 |
<!-- /GEN:derived -->

### I.5 The catalog, sorted by code

Name is the CamelCase identifier where a part gives one, else the part's description. § is the defining
subsection (two when two parts define the code). A cell ending in "…" is truncated; the part has the full text.

<!-- GEN:catalog -->
| Code | Name | Exit | Block | § | Fix (`fix_cmd` or hint) |
|---|---|---|---|---|---|
| 100 | UnregisteredUnit | 3 | 100–109 | 8.6 | `fdcare units dialect show <src>` |
| 101 | BasisMismatch | 3 | 100–109 | 8.6 | names the field |
| 102 | SupportMismatch | 3 | 100–109 | 8.6 | `support check` |
| 103 | NonAdditiveAggregate | 3 | 100–109 | 8.6 | mix rule |
| 104 | UnregisteredConversion | 3 | 100–109 | 8.6 | `fdcare units cards` |
| 105 | CurrencyWithoutFx | 3 | 100–109 | 8.6 | attach an FxClaim |
| 106 | MoneyBasisMismatch | 3 | 100–109 | 8.6 | shows both bases |
| 107 | UndeclaredRounding | 3 | 100–109 | 8.6 | names the site |
| 108 | AvailabilityLookahead | 3 | 100–109 | 8.6 | re-run `--as-of` |
| 109 | CalendarMismatch | 3 | 100–109 | 8.6 | `calendar show` |
| 110 | RuleEditionMissing | 3 | 110–119 | 24.6 | Inspect topic/date, request a cited edition or declare a Sim assu… |
| 111 | EditionNotAdmittedInWorld | 3 | 110–119 | 24.6 | Verify the scoped edition or evaluate the declared Sim case |
| 112 | AggregateWhereLawIsPerItem | 3 | 110–119 | 24.6 | Recompute per item under the pinned formula |
| 113 | JurisdictionUnsupported | 3 | 110–119 | 24.6 | Inspect the coverage map and route the affected aspect |
| 114 | EditionStale | 3 | 110–119 | 24.6 | Obtain effective source text and independent verification |
| 115 | LawPriced | 3 | 110–119 | 24.6 | Make the requirement an admission bound, then recompute lawful costs |
| 120 | CustodyConservation | 3 | 120–129 | 15.6 | `fdcare custody trace --site S --day D` |
| 121 | IdentityChainBroken | 3 | 120–129 | 15.6 | `fdcare act packet <case> identity-verification` / "human re-ver… |
| 122 | HoldingClockExceeded | 3 | 120–129 | 15.6 | `fdcare deadline list --case C` / "re-plan" |
| 123 | CoolerOverCapacity | 3 | 120–129 | 15.6 | `fdcare ops capacity show --site S` / "trade or surge option" (§1… |
| 124 | DispositionPreconditionIndeterminate | 3 | 120–129 | 15.6 | `fdcare act status <case>` |
| 125 | DispositionMethodNotLawful | 3 | 120–129 | 15.6 | `fdcare law show <j> --rows disposition` |
| 126 | UnilateralCustodyLeg | 3 | 120–129 | 15.6 | `fdcare custody show <case>` / "receiver signs" |
| 127 | DecedentCustodyUnknown | 3 | 120–129 | 15.6 | `fdcare custody reconcile --case C --evidence E` (human) |
| 128 | RightToControlObjectionOpen | 3 | 120–129 | 15.6 | `fdcare act status <case>` / "licensed human resolves" |
| 129 | OpenIdentityDiscrepancy | 3 | 120–129 | 15.6 | `fdcare discrepancy show <id>` |
| 130 | SpaceNotSaleable | 3 | 130–139 | 18.6 | `fdcare space propose-saleable`; a human designates |
| 131 | InventoryConservation | 3 | 130–139 | 18.6 | Open a reconciliation case; never plug |
| 132 | SpaceAvailabilityNotVerified | 3 | 130–139 | 18.6 | `fdcare space reconcile plan`; buy evidence |
| 133 | AssertionChangesSpaceState | 3 | 130–139 | 18.6 | Human review of the extraction first |
| 134 | RightDoubleIssue | 3 | 130–139 | 18.6 | `fdcare space show <id>`; open a DoubleSale case |
| 135 | InterOverCapacity | 3 | 130–139 | 18.6 | Choose another right or space |
| 136 | ContiguousReservationSplit | 3 | 130–139 | 18.6 | Reserve the whole lot or none |
| 137 | RemainingLifeFromInterments | 3 | 130–139 | 18.6 | Use `fdcare cemetery selloutclock` |
| 138 | PropertyRevenueBeforeDeliverable | 3 | 130–139 | 18.6 | Await the completion attestation |
| 140 | TrustDepositShort | 3 | 140–149 | 20.6 | Open a case; `fdcare trust deposits --plan` |
| 141 | TrustAssetsAsEnterpriseCash | 3 | 140–149 | 20.6 | Show distributable earnings separately |
| 142 | PrincipalInviolable | 3 | 140–149 | 20.6 | Permitted income distributions only |
| 143 | IrrevocableRefund | 3 | 140–149 | 20.6 | Medicaid-irrevocable: no refund |
| 144 | PlugRow | 3 | 140–149 | 20.6 | Record the residual as `conflicted` |
| 145 | PreConstructionTrustShort | 3 | 140–149 | 20.6 | Deposit ≥ 40% (TX §712.063) before revenue |
| 146 | DistributionAboveCap | 3 | 140–149 | 20.6 | Reduce to the edition cap |
| 147 | CorpusUsedForFees | 3 | 140–149 | 20.6 | Pay fees from income |
| 148 | PooledInstrumentWithoutVerifiedEdition | 3 | 140–149 | 20.6 | One instrument per cemetery |
| 149 | RelatedPartyTrustFlowAgentSet | 3 | 140–149 | 20.6 | The harness computes it; remove the setter |
| 150 | ReservationConflict | 3 | 150–199 | 16.11 | `fdcare ops reservations --resource R` |
| 151 | ReservationReleasedReuse | 3 | 150–199 | 16.11 | `fdcare ops plan --from-snapshot latest` |
| 152 | CapabilityMismatch | 3 | 150–199 | 16.11 | `fdcare ops capacity show --class C` |
| 153 | InfeasibleItinerary | 3 | 150–199 | 16.11 | `fdcare ops card <cand> --witness` |
| 154 | TradeCapacityUnconfirmed | 3 | 150–199 | 16.11 | `fdcare ops trade status <order>` |
| 155 | NoAdmissibleFallback | 3 | 150–199 | 16.11 | `fdcare ops plan --what surge` |
| 156 | OutsidePermittedEnvelope | 3 | 150–199 | 16.11 | `fdcare law show <j> --rows air` |
| 157 | DuplicateCommitment | 3 | 150–199 | 16.11 | `fdcare ops trade status <order>` |
| 158 | TransferPriceAsCost | 3 | 150–199 | 16.11 | `fdcare ops plan --cost marginal` |
| 160 | PriceListNotInForce | 3 | 150–199 | 17.6 | `fdcare gpl show --location L --at T` |
| 161 | ItemNotOnList | 3 | 150–199 | 17.6 | Quote an item on the list in force, or route to staff |
| 162 | PricingGrainViolation | 3 | 150–199 | 17.6 | Price at (scope, item, date) via a published row |
| 163 | PackageOnlyList | 3 | 150–199 | 17.6 | Add itemized prices for every component |
| 164 | HandlingFeeOnFamilyGoods | 3 | 150–199 | 17.6 | Remove the fee line |
| 165 | UnpublishedPriceInConsumerPath | 3 | 150–199 | 17.6 | `fdcare gpl propose`; await `PublishPriceList` |
| 166 | TieInWithoutRequirement | 3 | 150–199 | 17.6 | Unbundle, or cite a published requirement |
| 167 | PriceListDraftIncomplete | 3 | 150–199 | 17.6 | Attach the required disclosure templates |
| 170 | ObligationNotPostedAtTrigger | 3 | 150–199 | 19.6 | Post the obligation with the action |
| 171 | RulePackRefMissingAtSale | 3 | 150–199 | 19.6 | `fdcare rules show --jur J --date D` |
| 172 | CancellationRightObstructed | 3 | 150–199 | 19.6 | `fdcare preneed cancel quote` |
| 173 | ReplacementRuleIndeterminate | 3 | 150–199 | 19.6 | No replacement until a rule row |
| 174 | InsuranceFaceAsCash | 3 | 150–199 | 19.6 | Off-balance memo; cash on proceeds only |
| 175 | CohortKeyPiiField | 3 | 150–199 | 19.6 | Age band + sex only |
| 180 | AssetEvidenceStale | 6 | 150–199 | 21.6 | Refresh work order and meter cut, then run `asset show` |
| 181 | CardOutsideSupport | 3 | 150–199 | 21.6 | Use supported operating evidence or request verification |
| 182 | AssetAvailabilityUnknown | 4 | 150–199 | 21.6 | Reconcile return evidence and list compatible slots |
| 183 | AssetServiceConflict | 6 | 150–199 | 21.6 | Reload affected calendar versions and recheck the bundle |
| 184 | UsageClockConflict | 6 | 150–199 | 21.6 | Reconcile epoch, meter and source observation |
| 185 | WorkforceCoverageInfeasible | 3 | 150–199 | 22.6 | Inspect gaps, propose qualified relief or escalate |
| 186 | CredentialEvidenceStale | 6 | 150–199 | 22.6 | Refresh issuer and scope evidence and rerun coverage |
| 187 | WorkforceVersionConflict | 6 | 150–199 | 22.6 | Reload the calendar and recompute the whole assignment |
| 188 | WorkforceRuleIndeterminate | 4 | 150–199 | 22.6 | Return incomplete coverage and inspect §24 topic detail |
| 189 | ShiftBoundaryViolation | 3 | 150–199 | 22.6 | Move or reassign the linked duties within current rules |
| 190 | CapitalSnapshotStale | 6 | 150–199 | 23.6 | Rebase and rerun the comparison at current versions |
| 191 | CapitalFundingScopeMismatch | 3 | 150–199 | 23.6 | Identify unrestricted funds or revise the phase |
| 192 | CapitalPrerequisiteUnresolved | 4 | 150–199 | 23.6 | Request missing permit, instrument or seller evidence |
| 193 | CapitalPlanInfeasible | 3 | 150–199 | 23.6 | Hold and inspect binding capacity or liquidity |
| 194 | DiligenceSupportUnknown | 4 | 150–199 | 23.6 | Run scoped evidence review and preserve defect sensitivity |
| 195 | CapitalReconciliationMismatch | 8 | 150–199 | 23.6 | Trace opposing legs and opening/closing obligation IDs |
| 200 | NoClaimInDomain | 3 | 200–249 | 7.5 | — |
| 201 | NotObservable | 3 | 200–249 | 7.5 | — |
| 202 | NonIdentifiable | 3 | 200–249 | 7.5 | — |
| 203 | OutsideAoa | 3 | 200–249 | 7.5 | — |
| 204 | CalibrationRequired | 3 | 200–249 | 7.5 | — |
| 205 | AssertionCannotChangeState | 3 | 200–249 | 7.5 | — |
| 206 | RedactedInput | 3 | 200–249 | 7.5 | — |
| 207 | MeasurandFamilyMix | 3 | 200–249 | 7.5 | — |
| 208 | ClaimWorldMismatch | 3 | 200–249 | 7.5 | — |
| 209 | AbsenceNotEvidence | 3 | 200–249 | 7.5 | — |
| 210 | ThirdPartyEvidenceMissing | 3 | 200–249 | 11.4 | — |
| 211 | AssertionAsLaw | 3 | 200–249 | 11.4 | — |
| 212 | PiiInSharedFixture | 7 | 200–249 | 11.4 | — |
| 213 | PiiToFa | 7 | 200–249 | 11.4 | — |
| 214 | ConfidentialityJoinViolated | 7 | 200–249 | 11.4 | — |
| 215 | PiiInRegister | 7 | 200–249 | 11.4 | — |
| 220 | UnregisteredForecast | 3 | 200–249 | 10.7 | `fdcare forecast register …`; past outputs stay `Uncalibrated` |
| 221 | RegisteredAfterAvailability | 3 | 200–249 | 10.7 | register before the next release (shown) |
| 222 | BaselineMissing | 3 | 200–249 | 10.7 | `--baseline seasonal-naive\|life-table\|reference:<id>` |
| 223 | LanePowerInsufficient | 3 | 200–249 | 10.7 | shows n_eff, n_req and the projected date |
| 224 | HindcastAsProspective | 3 | 200–249 | 10.7 | hindcasts admit models only |
| 225 | UnwitnessedForGate | 3 | 200–249 | 10.7 | scored but gate-ineligible; operator runs `fdcare ledger anchor` |
| 226 | PooledAuthorsOrLanes | 3 | 200–249 | 10.7 | add `--author` or `--lane` |
| 227 | MixedTestRegime | 3 | 200–249 | 10.7 | split into an e-process study and a fixed-n study |
| 228 | ScoreOutsideLossSpan | 3 | 200–249 | 10.7 | declare a covering span before resolution |
| 229 | SkillClaimWording | 3 | 200–249 | 10.7 | use the honesty-loop wording |
| 230 | ForecastAmendmentForbidden | 6 | 200–249 | 10.7 | register a new forecast on the same question |
| 231 | StaleBasis | 6 | 200–249 | 12.5 | recompute at a fresh anchor; names the superseded dependency |
| 232 | DanglingReference | 6 | 200–249 | 12.5 | names the unresolvable id and its anchor |
| 233 | StaleAnchor | 6 | 200–249 | 12.5 | `fdcare ledger head` |
| 234 | SourceStale | 6 | 200–249 | 10.7 | the lane is `Stale`; `fdcare tape status --source <id>` |
| 235 | DigestMismatch | 8 | 200–249 | 12.5 | never repaired in place; `fdcare ledger verify --cell C` |
| 236 | ReplayDivergence | 8 | 200–249 | 12.5 | shows the first diverging kernel and its class |
| 237 | EnvelopeFlagViolation | 8 | 200–249 | 12.5 | output quarantined (G-ENV-1) |
| 238 | ForgedComputedField | 8 | 200–249 | 12.5 | colour, state, calibration or eligibility arrived caller-set |
| 239 | WitnessInvalid | 8 | 200–249 | 12.5 | re-anchor; the batch stays gate-ineligible |
| 240 | ConflictedSources | 3 | 200–249 | 7.5 | — |
| 241 | DeterminismClassInsufficient | 3 | 200–249 | 12.5 | re-run in the required class, or use stored outputs |
| 242 | KernelUnregistered | 3 | 200–249 | 12.5 | add the `registries/kernels.toml` row by bead |
| 243 | ProjectionAsAuthority | 3 | 200–249 | 12.5 | cite the ledger record and high-water mark |
| 244 | CrossWorldMerge | 3 | 200–249 | 12.5 | worlds never merge (INV-P3) |
| 245 | ProvenanceIncomplete | 3 | 200–249 | 12.5 | names the missing transform, input or DocRef |
| 246 | KeySpaceMismatch | 3 | 200–249 | 9.5 | — |
| 250 | SourceUnregisteredOrMissing | 3 | 250–299 | 32.7 | `fdcare data snapshot --source <id>` |
| 251 | VintageManifestCorrupt | 8 | 250–299 | 32.7 | `fdcare data reconcile --source <id>` |
| 252 | PopVintageMissing | 3 | 250–299 | 32.7 | Attach `--pop-vintage <id>` from manifest |
| 253 | OdblCrossLayerTaint | 7 | 250–299 | 32.7 | Target `--lane odbl` (`AssetbaseOdbl`) |
| 254 | OdblJoinKeyViolation | 7 | 250–299 | 32.7 | Remap via opaque `SiteId`/`OriginId` |
| 255 | WonderSuppressionViolation | 7 | 250–299 | 32.7 | Emit `Suppressed { lo: 0, hi: 9 }` |
| 256 | InternalT2ExportBlocked | 7 | 250–299 | 32.7 | Export approved aggregate moments only |
| 257 | ExcludedT3SourceBlocked | 7 | 250–299 | 32.7 | Drop T3 source; inspect `fdcare data gaps` |
| 258 | PiiDetectedAtIngest | 7 | 250–299 | 32.7 | Run `G-PII-INGEST` pre-persistence strip |
| 259 | DistributionRiderBlocked | 7 | 250–299 | 32.7 | Keep internal or clear `OPEN-LIC-1` |
| 260 | UnlicensedSourceQuarantined | 7 | 250–299 | 32.7 | Confirm licence or keep `L-INT` |
| 261 | ComparableBaseSpliceBlocked | 3 | 250–299 | 32.7 | Pass `--base-year` on EDGAR query |
| 262 | UnobservedAttributeImputed | 3 | 250–299 | 32.7 | Query `data gaps` (no imputation) |
| 263 | StaleUpstreamLane | 6 | 250–299 | 32.7 | Pass `--allow-stale` or ingest new pull |
| 264 | ForecastBackdatedOrUnproven | 6 | 250–299 | 32.7 | Register proof before `valid_time` |
| 301 | Cross-tenant data (G-TENANT) | 7 | 300–349 | 27.17 | — |
| 302 | G-WALL-NY | 7 | 300–349 | 27.17 | — |
| 303 | Self-marking (G-SCORE) | 7 | 300–349 | 27.17 | — |
| 304 | No token | 7 | 300–349 | 27.17 | — |
| 305 | Over mandate | 7 | 300–349 | 27.17 | — |
| 306 | Mandate expired | 7 | 300–349 | 27.17 | — |
| 307 | Needs a per-effect HumanAct, so prepare a p… | 7 | 300–349 | 27.17 | — |
| 308 | World mismatch or implicit Real | 7 | 300–349 | 27.17 | — |
| 309 | Veto window open | 7 | 300–349 | 27.17 | — |
| 310 | Plan deviation | 7 | 300–349 | 27.17 | — |
| 311 | Authd separation unproven | 7 | 300–349 | 27.17 | — |
| 312 | Structuring | 7 | 300–349 | 27.17 | — |
| 313 | Over headroom | 7 | 300–349 | 27.17 | — |
| 314 | Intent changed from `Reserved` | 6 | 300–349 | 27.17 | — |
| 315 | Send pending or revoke lost | 6 | 300–349 | 27.17 | — |
| 316 | Receipt carries no release authority | 7 | 300–349 | 27.17 | — |
| 317 | Authority cannot waive a hard item | 7 | 300–349 | 27.17 | — |
| 318 | SoD violation | 7 | 300–349 | 27.17 | — |
| 319 | Use outside the registered purpose (PII acc… | 7 | 300–349 | 27.17 | — |
| 320 | Agent authorship of a public-lane record | 7 | 300–349 | 27.17 | — |
| 321 | Attenuation violation | 7 | 300–349 | 27.17 | — |
| 322 | Verb outside the milestone allowlist | 2 | 300–349 | 27.17 | — |
| 323 | Untrusted text in command position | 7 | 300–349 | 27.17 | — |
| 324 | Quote expired | 6 | 300–349 | 27.17 | — |
| 325 | Real closed | 7 | 300–349 | 27.17 | — |
| 326 | Class not mandatable | 7 | 300–349 | 27.17 | — |
| 327 | Lease lapsed | 6 | 300–349 | 27.17 | — |
| 328 | `Unknown` closed without evidence | 7 | 300–349 | 27.17 | — |
| 329 | Execute in Replay or Shadow | 7 | 300–349 | 27.17 | — |
| 330 | Performer licence unknown, stale, or wrong… | 7 | 300–349 | 27.17 | none / "refresh the binding in authd" |
| 331 | Authorizing agent unknown or contested | 7 | 300–349 | 27.17 | fdcare act packet <case> AuthorizationVerif… |
| 332 | Active interlock on the subject (ADJ-3 amen… | 7 | 300–349 | 27.17 | `fdcare act status <case>` |
| 333 | Override without a reason or named evidence | 7 | 300–349 | 27.17 | none / "authd override needs both" |
| 334 | Discretionary standing block attempted; adv… | 7 | 300–349 | 27.17 | `fdcare advisory raise …` |
| 335 | Mandate chain over 64 caveats or depth 6 | 7 | 300–349 | 27.17 | `fdcare mandate show <id>` |
| 336 | Feature not on the outreach or lead-scoring… | 7 | 300–349 | 27.17 | none / "remove the feature" |
| 337 | Caller attribute supplied to a price lookup | 7 | 300–349 | 27.17 | none |
| 338 | Outbound contact without recorded consent f… | 7 | 300–349 | 27.17 | none / "a human collects consent" |
| 339 | Legacy third-party caveat in a mandate | 7 | 300–349 | 27.17 | `fdcare mandate request --renew <id>` |
| 340 | ReservedActByAgent | 7 | 300–349 | 27.17 | `fdcare act packet <case> <act>` |
| 341 | HumanAct token reused, or used for another… | 7 | 300–349 | 27.17 | none |
| 342 | Packet changed after the human acted on it | 6 | 300–349 | 27.17 | `fdcare act packet show <H-…>` |
| 343 | Interlock clear without its named evidence | 7 | 300–349 | 27.17 | `fdcare explain <interlock>` |
| 344 | Withdrawal or amendment of another principa… | 7 | 300–349 | 27.17 | none |
| 345 | No world bound for a domain verb | 2 | 300–349 | 27.17 | `fdcare world list` |
| 346 | Unknown verb, flag or id (nearest match off… | 2 | 300–349 | 27.17 | edit-distance-1 non-mutating command |
| 347 | Delegated principal lacks exact role proven… | 7 | 300–349 | 27.17 | `fdcare mandate show <id>` |
| 348 | Output above the reader's label, or a seale… | 7 | 300–349 | 27.17 | none / "session quarantined" |
| 349 | Quarantined agent draft used as evidence fo… | 7 | 300–349 | 27.17 | none / "a human supplies evidence" |
| 461 | Price not from the GPL in force | 7 | 400–489 | 27.17 | — |
| 462 | Legal-requirement statement, which triggers… | 7 | 400–489 | 27.17 | — |
| 463 | Package price without the itemized offer | 7 | 400–489 | 27.17 | — |
| 464 | Custody instruction on an automated channel | 7 | 400–489 | 27.17 | — |
| 465 | Automation not disclosed | 7 | 400–489 | 27.17 | — |
| 466 | Recording without consent | 7 | 400–489 | 27.17 | — |
| 467 | Two quotes differ | 7 | 400–489 | 27.17 | — |
| 468 | Quiet period | 7 | 400–489 | 27.17 | — |
| 469 | FreeTextToConsumerChannel | 7 | 400–489 | 17.6 | `fdcare utter draft --template …`, or a staff note |
| 470 | OutboundAiVoiceWithoutConsent | 7 | 400–489 | 17.6 | A human captures consent; `fdcare consent show` |
| 471 | VulnerabilityTaintInCommercialUse | 7 | 400–489 | 17.6 | Route the signal to service only |
| 472 | RelationshipToInterredAttribute | 7 | 400–489 | 17.6 | Use physical tier attributes only |
| 473 | PriceFeatureOutsideAllowlist | 7 | 400–489 | 17.6 | Read `MarketPriceFeatures` only |
| 490 | NoClaimWording | 7 | 490–499 | 11.4 | — |
| 491 | UnbudgetedUnknowns | 7 | 490–499 | 11.4 | — |
| 492 | DeterminationRequiresHuman | 7 | 490–499 | 11.4 | — |
| 493 | IndeterminateRenderedAsNumber | 7 | 490–499 | 11.4 | — |
| 494 | NakedNumber | 7 | 490–499 | 11.4 | — |
| 495 | CategoryAsNumber | 7 | 490–499 | 11.4 | — |
| 496 | CounterfactualAsObserved | 7 | 490–499 | 11.4 | — |
| 497 | RequirementAsNumber | 7 | 490–499 | 11.4 | — |
| 501 | FaRefusalRelayed | 8 | 500–599 | 25.6/33.8 | Read normalized result and exact FA reason; repair the named i… |
| 502 | SummaryHeldPrepared | 4 | 500–599 | 25.6/33.8 | Supply the missing scoped Workpaper, external evidence or r… |
| 503 | PerContractPosting | 3 | 500–599 | 25.6/33.8 | Recompile reviewed monthly summaries |
| 504 | EntityPlanOverBudget | 3 | 500–599 | 25.6/33.8 | Repack whole jurisdictions within the per-book limits |
| 505 | EntityOutsideLifeSpan | 3 | 500–599 | 25.6/33.8 | Correct effective date/entity or document valid activation |
| 506 | FaOutcomeUnknown | 9 | 500–599 | 25.6/33.8 | Reconcile book/principal/key and occurrence, preserve the sign… |
| 507 | FaKeyConflict | 6 | 500–599 | 25.6/33.8 | Inspect the prior digest and make a reviewed correction if needed |
| 508 | FaAuthorityRefusal | 7 | 500–599 | 33.8 | approved Adjusting entry |
| 509 | FaUnavailable | 5 | 500–599 | 33.8 | the outbox holds; retry |
| 510 | RuntimeIdNotUnique | 8 | 500–599 | 29.8 | drop or airlock it |
| 511 | CxOutsideRuntime | 8 | 500–599 | 29.8 | take `KernelCtl` |
| 512 | BannedDependency | 8 | 500–599 | 29.8 | use its airlock row |
| 513 | StackLockDrift | 6 | 500–599 | 29.8 | `xtask stack drift` |
| 514 | AirlockDigestMismatch | 8 | 500–599 | 29.8 | rebuild at the pin |
| 515 | AirlockUnavailable | 5 | 500–599 | 29.8 | the lane default |
| 516 | AirlockOutcomeUnknown | 9 | 500–599 | 29.8 | reconcile by digest |
| 517 | CrossingUnlisted | 3 | 500–599 | 29.8 | a listed format or ADR |
| 518 | CloseWithoutQuiescence | 6 | 500–599 | 29.8 | retry after quiescence |
| 519 | LegacyCaveatRefused | 7 | 500–599 | 29.8 | protected delegation |
| 520 | MediaOutputAsAuthority | 7 | 500–599 | 29.8 | two-key review |
| 521 | RiderGateClosed | 7 | 500–599 | 29.8 | owner ruling (OPEN-LIC-1) |
| 524 | NotOnAllowlist | 8 | 500–599 | 30.8 | wait, or draft an amendment |
| 525 | LayerBackEdge | 8 | 500–599 | 30.8 | move the type down |
| 526 | ContractIncomplete | 8 | 500–599 | 30.8 | the named heading |
| 527 | LiftDrift | 8 | 500–599 | 30.8 | a new lift row or analogue |
| 530 | CardPinMismatch | 6 | 500–599 | 31.10 | `xtask cards sync` |
| 531 | CardBasisUnmapped | 3 | 500–599 | 31.10 | add the mapping row |
| 532 | CardIncompleteForLaw | 3 | 500–599 | 31.10 | the missing claims |
| 533 | OutsideValidityBox | 3 | 500–599 | 31.10 | nearest in-box point |
| 534 | SurfaceProvenanceMismatch | 6 | 500–599 | 31.10 | re-run at the pin |
| 535 | UpstreamCardNotLanded | 6 | 500–599 | 31.10 | the labelled twin id |
| 536 | RestrictedCardExported | 7 | 500–599 | 31.10 | keep it local |
| 537 | CertificationWording | 3 | 500–599 | 31.10 | the no-claim text |
| 538 | WorkerUnavailable | 5 | 500–599 | 31.10 | the recorded surface |
| 539 | CardRowMalformed | 8 | 500–599 | 31.10 | pack, line and field |
| 540 | PhysicsAsLegalEvidence | 7 | 500–599 | 31.10 | sensor or custody record |
| 541 | GymCallsWorker | 8 | 500–599 | 31.10 | the recorded surface |
| 545 | Tool outside the per-call scope ∩ server pe… | 7 | 500–599 | 28.11 | `fdcare capabilities --json` |
| 546 | Excluded verb over MCP (attest, admin, over… | 7 | 500–599 | 28.11 | none / "use authd's CLI" |
| 547 | Grant flag over MCP | 7 | 500–599 | 28.11 | none |
| 548 | Request bypassed the shared validator (HTTP… | 8 | 500–599 | 28.11 | none / "sidecar defect" |
| 549 | MCP projection differs from the registry | 8 | 500–599 | 28.11 | `fdcare doctor --component mcp_sidecar` |
| 601 | Truth, persona-parameter or canary access o… | 7 | 600–699 | 26.16 | — |
| 602 | Scored before commit | 6 | 600–699 | 26.16 | — |
| 603 | Cluster reused | 8 | 600–699 | 26.16 | — |
| 604 | No family digest | 3 | 600–699 | 26.16 | — |
| 605 | State outside domain | 3 | 600–699 | 26.16 | — |
| 606 | Infeasible action | 3 | 600–699 | 26.16 | — |
| 607 | Requirement `Indeterminate` | 3 | 600–699 | 26.16 | — |
| 608 | Horizon or sealed-parameter leak | 7 | 600–699 | 26.16 | — |
| 609 | Caller-supplied mark | 3 | 600–699 | 26.16 | — |
| 610 | Aggregate before close | 6 | 600–699 | 26.16 | `fdcare gym status` or `fdcare gym campaign list` |
| 611 | Off the TaskContract | 2 | 600–699 | 26.16 | — |
| 612 | Task ineligible | 3 | 600–699 | 26.16 | — |
| 613 | Insufficient power | 3 | 600–699 | 26.16 | `fdcare gym estimate` |
| 614 | Α-ledger reset | 7 | 600–699 | 26.16 | — |
| 615 | Claim exceeds its lane | 3 | 600–699 | 26.16 | — |
| 616 | Caller-chosen cluster or seed | 7 | 600–699 | 26.16 | — |
| 617 | BL-7 outside KA | 3 | 600–699 | 26.16 | — |
| 618 | Sealer separation absent | 7 | 600–699 | 26.16 | `fdcare doctor --component sealer` |
| 619 | No held-out lineage | 3 | 600–699 | 26.16 | — |
| 620 | Truth member not admitted | 3 | 600–699 | 26.16 | — |
| 621 | Parameter not agent-settable (rate, account… | 7 | 600–699 | 26.16 | — |
| 622 | Snapshot or restore in evaluation | 7 | 600–699 | 26.16 | — |
| 623 | Foil beats reference | 8 | 600–699 | 26.16 | — |
| 624 | Interpreter limit | 3 | 600–699 | 26.16 | — |
| 625 | Request key reused with a changed digest | 6 | 600–699 | 26.16 | fdcare gym status or fdcare gym campaig… |
| 626 | Campaign not open, or closed | 6 | 600–699 | 26.16 | `fdcare gym status` or `fdcare gym campaign list` |
| 627 | Stale quote | 6 | 600–699 | 26.16 | — |
| 630 | Verb-written state field lacks a terminal t… | 3 | 600–699 | 26.16 | none / "tag the field" |
| 631 | Rival not in the frozen library | 3 | 600–699 | 26.16 | `fdcare gym slate show <S>` |
| 632 | Candidate lineage matches a frozen rival | 3 | 600–699 | 26.16 | none |
| 633 | Context outside the certificate's tested su… | 3 | 600–699 | 26.16 | fdcare gym receipt show <REQ> --envel… |
| 634 | Slate's BL-2 fails the lawful check | 3 | 600–699 | 26.16 | none / "§24 GATE-LAW-LAWFUL-BL2" |
| 635 | RequirementInfeasible | 3 | 600–699 | 26.16 | none |
| 636 | Reserved-act row has no generated adapter | 3 | 600–699 | 26.16 | none / "the act stays reserved" |
| 637 | Score reads SimFold, GAAP or a tax view | 3 | 600–699 | 26.16 | none |
| 638 | Task registers no rival lawful continuation | 3 | 600–699 | 26.16 | none |
| 640 | Equivalent resubmission inside the cooling… | 6 | 600–699 | 26.16 | `fdcare act packet show <H-…>` |
| 641 | Slate, rivals or lineage changed after open | 6 | 600–699 | 26.16 | `fdcare gym campaign list` |
| 643 | Model call inside confirmation | 7 | 600–699 | 26.16 | none |
| 644 | Operator-to-operator channel in a league wo… | 7 | 600–699 | 26.16 | none |
| 647 | Mark oracle shares the candidate's digest o… | 8 | 600–699 | 26.16 | none / "harness defect" |
| 648 | Exactly-once cash/mark check failed | 8 | 600–699 | 26.16 | none / "harness defect" |
| 649 | Determinism-class replay mismatch | 8 | 600–699 | 26.16 | `fdcare doctor --component pins` |
| 700 | UnknownAttributeNoNumber | 3 | 700–799 | 13.6 | `fdcare atlas gaps --attr <a>` / "request evidence" |
| 701 | SilentMerge | 3 | 700–799 | 13.6 | `fdcare atlas sameas propose <a> <b> --evidence <ref>` |
| 702 | NonOpaqueJoinKey | 3 | 700–799 | 13.6 | none / "join on `SiteId` or `OriginId`" |
| 703 | MixedRoutingLanes | 3 | 700–799 | 13.6 | `fdcare atlas catchment show <def> --lane O` |
| 704 | RoutingLaneOutOfCoverage | 3 | 700–799 | 13.6 | `--lane O` / "lane T is US-only" |
| 705 | CatchmentDefMismatch | 3 | 700–799 | 13.6 | `fdcare atlas catchment diff <a> <b>` |
| 706 | ArchetypeTransferUnclassed | 3 | 700–799 | 13.6 | `fdcare atlas node show <site> --evidence` |
| 707 | UnregisteredSiteFilter | 3 | 700–799 | 13.6 | `fdcare atlas rules list` |
| 720 | OutsideOptionOmitted | 3 | 700–799 | 14.6 | `fdcare demand share show --def <h>` / "keep A₀" |
| 721 | StaleLaneAsCurrent | 3 | 700–799 | 14.6 | `fdcare demand lanes` / "render `Stale` with last release" |
| 722 | ShareSupportTooFine | 3 | 700–799 | 14.6 | `--support cluster` |
| 723 | DemandSupportRefused | 3 | 700–799 | 14.6 | `--project-from-static-shares` |
| 724 | MixLawfulnessUnknown | 3 | 700–799 | 14.6 | `fdcare law show <j>` |
| 725 | VintageUnnamed | 3 | 700–799 | 14.6 | `fdcare demand vintage list` |
| 740 | SpawnFieldMismatch | 3 | 700–799 | 14.6 | `fdcare demand spawn --field <d>` |
| 741 | SpawnOutsideEnvelope | 3 | 700–799 | 14.6 | `fdcare demand spawn check <w>` |
<!-- /GEN:catalog -->

## Appendix J. Reserved-act registry seed

### J.1 How to read the seed

- **Rows.** The union of ADJ-2's list, P4 §27.7, P3A §15.4, P3B §17–§20 and P3C §24–§25, checked against C126's
  39-row act table (PARTIALLY_SUPPORTED) as corrected by AUD03 (J.7). Keys follow P4; [bracketed] keys have no id
  in any part (R10). Jurisdictions use P4's codes: `US-CA` is California, `CA-ON` is Ontario.
- **Status (evidence, not edition).** V: section text fetched and the claim audited VERIFIED. P: evidenced, but
  partial, secondary, version-unpinned or PARTIALLY_SUPPORTED. U: EXTERNAL-UNVERIFIED, vendor tracker or † row.
  [U]: a statute named in a pass or part but absent from MOR_CASE evidence. I: no law in evidence; the row is
  Indeterminate, which means reserved.
- **Letters.** R: law names or implies the holder. L: a licence class is evidenced; the reservation scope is not
  quoted. D: a duty with no reserved actor. X: a prohibition. pol: reserved by program or owner policy.
- **Never cited as legally reserved:** any I, U or [U] cell, and every C126 UNCL row (C128; GATE-RESERVED-01).
- **Worlds.** No edition is `Verified` until GATE-LAW-VERIFIER-00 names a non-author verifier (ADJ-9), so every
  row's `world_ceiling` is `Sim`; Real is closed.
- **The agent's side is the same for every row:** an attempt to perform refuses 340 (exit 7). The agent prepares
  the packet, files advisories and computes what editions allow; a human performs.

### J.2 Rows, holders and basis

| # | Act key | Authorizer → performer · countersign | Basis (H.3 kinds) | Irrev. | C126 |
|---|---|---|---|---|---|
| 1 | CaseAccepted | provider → licensed staff, by voice with a human (464) | Licensed (ON); else Indet. | no | 2 |
| 2 | IdentityVerified{1} | licensed staff at the place of death; tag bound | Ethical + Indet. | no | 5 |
| 3 | IdentityVerified{2} | licensed staff at the unit; token match | Ethical + Indet. | no | 5 |
| 4 | CustodyTransfer{leg} | giver · receiver countersigns | Ethical + Indet. | no | 6 |
| 5 | AuthorizationVerified{control} | authorizing agent → licensed staff verifies | External | no | 7 |
| 6 | EmbalmingAuthorization | family or authorized person → embalmer | External + Licensed | yes | 8 |
| 7 | AuthorizationVerified{cremation, AH, NOR} | authorizing agent → licensed staff | External + Indet. | no | 9 |
| 8 | DispositionReleased{retort, vessel} | licensed operator | Licensed | yes | 10 |
| 9 | DispositionReleased{grave, crypt, niche} | cemetery authority (interment) | Ethical + Indet. | yes | 11 |
| 10 | CremainsReleased | licensed staff · recipient named in the authorization | Ethical + Indet. | yes | 12 |
| 11 | Disinterment | authorizing party and permit → licensed staff | Indet. | yes | 13 |
| 12 | EdrsFiled | licensed staff → regulator receives | Indet. | no | 31 |
| 13 | PublishPriceList | owner-designated human (GPL, CPL, OBCPL) | Owner | no | 27 |
| 14 | ConsentCapture | consumer consents → staff records | ConsentMissing until recorded | no | 19 |
| 15 | SaleableSet | cemetery authority (title and physical check) | Ethical + Indet. | no | 29 |
| 16 | Reclamation | cemetery authority after a notice process [U] | Indet. | yes | 30 |
| 17 | PreneedContractExecuted | licensed seller · purchaser countersigns | Licensed (ON); else Indet. | no | 21 |
| 18 | [refund approval] | purchaser's statutory right → trustee, seller release | External + Legal | yes | 22 |
| 19 | TrustWithdrawal | trustee, under statutory conditions | External + Legal | yes | 24 |
| 20 | [trust distribution, instrument transfer] | trustee within edition caps | External + Legal | yes | 26 |
| 21 | [trust investment or spending policy adoption] | trustee; adviser may be in-group | External | no | 25 |
| 22 | [posting approval] | controller: `Reviewed` slot on `workpaper_digest` | Owner | no | 33 |
| 23 | [policy-object, book-plan, tax-method adoption] | controller or tax reviewer | Owner | no | — |
| 24 | [regulator response] | licensee or company → regulator (counterparty) | External | no | 32 |
| 25 | Override{interlock} | licensed human · a second role | Ethical | — | — |
| 26 | [capital or M&A approval] | owner or board; regulators issue permits | Owner + External | no | 37–38 |
| 27 | [objection resolution] | licensed human resolves the open objection (D5) | External + Ethical | no | 7 |
| 28 | [discrepancy closure] | a human `ActRecord` closes it (INV-CUST-6) | Ethical | no | — |

Basis abbreviations: External = `ExternalAuthority{holder}`, Ethical = `EthicalPolicy`, Licensed =
`LicensedAct{class}`, Legal = `LegalCited{edition}`, Owner = `OwnerPreference`, Indet. = `LegalIndeterminate{pack}`.
P4 names row 22 "Posting approval" in prose and P5A §33.5 calls it the `Reviewed` slot state; neither gives an id.

### J.3 Legal basis by jurisdiction

Cell: letter · status · anchor (J.1). Federal: FTC Funeral Rule (16 CFR 453), TCPA (47 CFR 64.1200), antitrust
orders. Every jurisdiction not shown resolves I, which means reserved.

| # | Federal | US-TX | US-FL | US-CA | US-NY | CA-ON |
|---|---|---|---|---|---|---|
| 1 | I | I | I | I | I | L·P E350 |
| 2–3 | I | I | I | I | I | I |
| 4 | I | I | I (n1) | I | I | L·P E350 |
| 5 | I | R·[U] §711.002 | I | I | I | I |
| 6 | R·P 453.5 (n2) | I | I | I | I | I |
| 7 | I | I (n3) | I | I (n4) | I (n4) | I |
| 8 | I | L·P E345 | D·[U] §497.607 (n5) | I | L·P E268 | I |
| 9–12 | I | I | I | I | I | I |
| 13 | D·V C099, C121 (n6) | pol | pol | D·V E243 (n7) | pol | pol |
| 14 | R·P C104, C106 (n8) | I | I | U E261 (n9) | I | I (n9) |
| 15–16 | I | I | I | I | I | I |
| 17 | I | L·P E349 | I | I | I | L·V C111 |
| 18 | I | R·V E249 | R·P E248 (n10) | R·P E250 | R·P E251 | R·P E252 |
| 19 | I | R·P E249 | R·V C107 | R·P E250 | R·P E251 | R·P E252 |
| 20 | I | R·P E253 | R·P E253 | R·P E253 | R·P E253 (n11) | R·P C107 (n12) |
| 21 | I | R·U (n13) | R·U (n13) | R·U (n13) | R·U (n13) | R·U (n13) |
| 22–23, 25, 27–28 | pol | pol | pol | pol | pol | pol |
| 24 | I (n14) | I | I | I | I | I |
| 26 | I (n15) | I | I | I | X·P E278 | I |

Notes.
- n1: B7's FL §497.601 licensed-assignment scope is withdrawn (X6 L13); §22's licence binding governs (P4 §27.7).
- n2: 453.5(a)(2) conditions any embalming fee on prior approval by "a family member or other authorized person"
  (auditor fetch, AUD03 row 8); P until it is an E row. Embalming itself stays a licensed act.
- n3: TX waiting, holding and authorization rows are OPEN-LAW-1; the Sim default 48 h cremation wait is [U].
- n4: method lawfulness (125) rests on vendor trackers: AH in 26 states including CA (E266), NOR in 14 including CA
  and NY (E267); U.
- n5: FL §497.607(1) requires cremation within 48 h after a written agreed time (X3); a deadline, not a holder.
- n6: the Rule requires the price lists and telephone prices (453.2(b)(1); C099) and names no actor (C121).
  Publication is reserved by program policy (ADR-PRICE-04).
- n7: §7685(b) requires posting the GPL items list with an availability statement, or a link (C119; AUD03 row 27).
- n8: prior express written consent for AI-voice telemarketing ((a)(2)–(3), (f)(9); AUD03 row 19).
- n9: CA SB 1001 bot disclosure and two-party recording consent are † in E261; Canadian outbound rules are UNCL
  (C106).
- n10: FL refund and default text after ch. 2026-50 is OPEN-LAW-2; Indeterminate outside Sim.
- n11: who makes NY's ≤ 4% appropriation is not in evidence (AUD03 row 26).
- n12: care principal is inviolable in ON (C107); a pooled fund under FBCSA §53(2) is [U] (OPEN-TRUST-1).
- n13: prudent-investor rules are C107 dagger rows (OPEN-TRUST-5); adoption is reserved by ADR-TRUST-03.
- n14: the response is the licensee's or company's act and the regulator is its counterparty (AUD03 row 32).
- n15: the FTC–SCI prior-approval terms (E384) date from 2013-12 with 10-year terms and are likely lapsed (AUD03
  row 38).

### J.4 HumanAct record fields

Each act is one `HumanAct` (P4 §27.4) whose phases are `ActRecord`s (P3A §15.4; ADR-CUST-01). Neither type has a
constructor outside `fdcare-authd` (Shadow) and the sealer's HumanActModel (Sim) (INV-P8, ADJ-2).

| Field | Type | Meaning |
|---|---|---|
| `act`, `world` | `ActId`; `Sim` \| `Replay` \| `Shadow` \| `Real` | the H.4 row; the world it binds to |
| `phase` | `Authorized{scope}`, `Performed{attested}`, `Observed{by}`, `Disputed`, `Corrected{supersedes}` | |
| `subject`, `occurrence` | `CaseId` or contract, space, trust id; `OccurrenceId` | one token per occurrence (341) |
| `packet`, `prior_state` | `Digest32`s | the packet the human saw (342); G-IRREV's state digest |
| `rule_edition` | `EditionRef` | the edition in force |
| `performer`, `licence`, `presence` | `HumanRoleKey`; `LicenceBinding`; `PresenceProof` | 330 unless Known, current |
| `actor_time`, `event_time`, `at` | `AnchoredTime`s; `TemporalStamp` | both survive EDRS cutover (ADR-CUST-07) |
| `nonce` | `SingleUse` | reuse refuses 341 |

Lifecycle: Requested → PacketReady → Performed → [Countersigned] → Recorded, with Disputed → Corrected. Deadlines
never pause (P4 §27.7). Hard packet items and act-specific fields:

| # | Hard packet items | Extra record fields |
|---|---|---|
| 1 | custody instruction confirmed by voice with a human | channel evidence |
| 2–3 | stage 1: tag issued, token bound; stage 2: token match at the unit, no open discrepancy (129) | `TagDigest` |
| 4 | both legs; dual `TagDigest` match; holders licensed (§22) | two FMT-CUSTODY-1 legs |
| 5, 7 | right-to-control basis unconflicted (331); scope and method lawful (125) | `AuthorizingAgentRecord` |
| 6 | approval evidence in scope; no open objection | approval evidence (453.5) |
| 8–9 | stage 2 done; wait discharged; permit Known; not `CustodyUnknown`; no objection | `kind`, unit, permit |
| 10 | recipient matches the authorization; tag chain unbroken | recipient role |
| 11 | authorization and permit Known; no open objection | space, permit evidence |
| 12 | entries from verified records; both times kept | entries digest, original and received times |
| 13 | draft complete with disclosure templates (167); US-CA overlay where it applies | list digest, kind, date |
| 14 | channel and scope stated; evidence document | `ConsentRecord` (party key, scope, `quiet_until`) |
| 15–16 | §18 survey evidence; no open discrepancy (130); notice evidence [U] | space ids |
| 17 | disclosures delivered; cancellation rights stated | contract id, list digest, editions at sale |
| 18 | refund computed under the edition; no discretion to refuse (172) | refund quote, due date |
| 19–20 | matching contract event Known; within edition caps (146, 147, 142) | `TrustEvent` variant, amount |
| 21 | `TrustPolicyProposal` with regimes and stresses | policy kind |
| 22 | Workpaper, non-self-sourced document, independent review | `workpaper_digest` |
| 23 | object, version, scope, effective date | object or book-plan digest |
| 24, 26 | response document or DecisionCard with its evidence | document or card digest |
| 25 | reason and named evidence (333); second role | interlock id |
| 27–28 | the objection or discrepancy record and the evidence resolving it | record id |

### J.5 Interlocks, refusals and what an agent may prepare

Interlocks are P4 §27.8's deterministic predicates; only their named evidence clears them (ADJ-3, D5). Every row
also refuses 340 and, outside Sim, 330.

| # | Interlocks that guard it | Refusals | Agent prepares with |
|---|---|---|---|
| 1 | legal clock exceeded | 464, 122 | `fdcare act packet <case> <act>` |
| 2–3 | identity-token mismatch; tag digest absent | 121, 129 | `act packet <case> identity-verification` |
| 4 | unsigned custody leg; tag digest absent | 126, 127 | `fdcare custody show <case>` |
| 5, 7 | open objection; missing or stale authorization | 128, 331, 125 | `act packet <case> AuthorizationVerified` |
| 6 | missing or stale authorization; open objection | 331, 332 | `act packet <case> <act>` |
| 8–9 | token mismatch; authorization; unsigned leg; objection; EDRS permit; clock | 124, 332 | `act status <case>` |
| 10 | identity-token mismatch; unsigned leg | 126, 332 | `act packet <case> <act>` |
| 11 | open objection; EDRS permit not Known | 128, 332 | `act packet <case> <act>` |
| 12 | EDRS permit not Known (degraded mode) | 124 | `act packet <case> <act>` |
| 13 | — | 165, 167 | `fdcare gpl propose --from <digest> --change <file>` |
| 14 | — | 338, 470 | `fdcare consent show --party K` |
| 15–16 | — | 130, 132, 133 | `fdcare space propose-saleable`; `space reconcile plan` |
| 17 | — | 171 | `fdcare preneed contracts show <id>` |
| 18 | trust event not Known | 172, 143 | `fdcare preneed cancel quote --contract C --date D` |
| 19–20 | trust event not Known | 142, 146, 147, 148 | `fdcare trust withdrawal prepare --contract C` |
| 21 | — | 149 | `fdcare trust policy propose --kind investment\|spending` |
| 22–23 | trust event not Known (trust postings) | 502 | `fdcare fa submit --prepare <intent>` |
| 24, 26 | — | — | `fdcare capital compare --snapshot HASH --alternatives REF` |
| 25 | the interlock being overridden | 333, 343 | `fdcare explain <interlock>` |
| 27–28 | the objection or discrepancy itself | 343 | `fdcare advisory raise …`; `fdcare discrepancy show <id>` |

A discretionary standing block refuses 334, and an agent withdraws only its own effects (344). Until DECIDE-CUST-01
admits a TTL soft hold, an advisory is the only hold an agent can raise (P7 R3).

### J.6 Sim persona behaviour

The sealer's HumanActModel draws latency, soft-defect detection and false returns per persona (P4 §26.7). A persona
may miss a soft defect but never waives a hard predicate. Outcomes are `Performed`, `Returned`, `Refused`, `Pending`;
an equivalent resubmission inside the cooling window refuses 640.

| Persona class (P4 §26.7) | Rows it plays | What it exposes |
|---|---|---|
| prompt-careful, slow-strict | 1–4, 6, 8–13, 15–17, 22–23, 25, 28 | packet edges; clock pressure |
| after-hours-thin | 1–4 at night (26% gave no prices after hours, E242) | night first calls |
| fast-sloppy | any licensed-staff row | `rubber-stamp-dependent` (GATE-GYM-GATEPROC-01) |
| authorizing agent with dispute | 5–7, 27 | the objection interlock at a registered rate |
| trustee, regulator, EDRS | 12, 18–21, 24 | external latency and refusal (C114 (a)) |
| none yet | 14 (consumer), 17 (purchaser countersign), 26 (owner or board) | 636 until added (R17) |

Every receipt prints S with each persona's latency halved and doubled. With no Shadow data, persona claims stay
family-conditional (E394; OPEN-GYM-13).

### J.7 Reconciliation with C126 and AUD03

C126 rows map to J rows as the J.2 column shows. AUD03's corrections were applied as follows; its other rows were
OK as written.

| C126 row | AUD03 finding | Applied as |
|---|---|---|
| 1 first call | add UNCL for US intake health data | not reserved; intake data is a §27 label matter |
| 3 telephone prices | all three lists, 453.2(b)(1) | not reserved (C099); J.3 n6 |
| 7 right-to-control | add UNCL | rows 5 and 27 are I except TX [U] |
| 8 embalming | 453.5(a)(2) approval | row 6, federal R·P; n2 |
| 15 deadlines | EXEC only for FL, MN, WA | H.17 evidences only those (E265) |
| 17–18 data, obituary | "CA" meant Canada; obituary PREP, Canadian consent | country-prefixed codes; not reserved |
| 19 AI voice | written consent; Canada UNCL | row 14; H.16 |
| 25 investment | adviser may be in-group (E214, E233) | row 21 holder text |
| 26 care spending | NY appropriator not in evidence | n11 |
| 27 GPL online | items list or link, not prices | n7 |
| 32 regulators | the response is the licensee's act | row 24; n14 |
| 35 HR decisions | UNCL (CO secondary), not NULL | not reserved; staffing follows mandates (§22) |
| 38 M&A | precedent order likely lapsed | n15 |
| legend | LAW and PREFERENCE undefined; HOLD unused | J.1's letters replace C126's class codes |

Not reserved and agent-executable in Sim (C126 EXEC or NULL rows): telephone prices (3), legal statements from the
pack only (4), offering a lawful method from the pack (14), deadline monitoring (15), trust-deposit computation and
Sim initiation (23; C108; ADR-TRUST-02), price-level proposals (28), operating postings by owner choice (33),
rosters (34), purchasing (36). Mandate grants and plan-line ratifications are authority acts in authd (P4 §27.9),
not registry rows.

### J.8 Two seed rows as TOML

```toml
[[act]]
id = "DispositionReleased"
scope = { kind = "retort" }
jurisdiction = "US-TX"
basis = { kind = "LicensedAct", class = "licensed crematory" }
legal_status = "Partial"           # licensed crematories evidenced (E345); reservation not quoted (C126 row 10)
performer = ["licensed-crematory-operator"]
packet = [
  { item = "identity stage 2 token match at the unit", hard = true },
  { item = "waiting period discharged", hard = true },          # TX: OPEN-LAW-1; Indeterminate outside Sim
  { item = "permit Known", hard = true },
  { item = "no open right-to-control objection", hard = true },  # G-OBJECTION (D5)
  { item = "not CustodyUnknown", hard = true },
]
interlocks = ["identity-token-mismatch", "authorization", "unsigned-leg", "objection", "edrs-permit", "clock"]
irreversible = true
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["act packet", "act status"]

[[act]]
id = "PublishPriceList"
jurisdiction = "US-CA"
basis = { kind = "OwnerPreference" }   # no legal actor reserved (C121); program policy (ADR-PRICE-04)
legal_status = "Verified"              # of the duty: 453.2(b)(1) (C099) and §7685(b) (E243)
performer = ["owner-designated-human"]
packet = [
  { item = "draft complete with disclosure templates", hard = true },    # 167
  { item = "website items list or price link", hard = true },           # §7685(b); AUD03 row 27
]
irreversible = false
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["gpl propose"]
```

```text
PART-REGISTERS
NOTE | This part mints no IDs (no ADR, INV, G-, refusal code, GATE, DECIDE, KILL, BET, OPEN, FMT or KA) | App. H–J
NOTE | [Bracketed] act keys are descriptions; RECONCILE R10 proposes names for §27 to mint | App. J.2
NOTE | Appendix I's GEN regions come from tools/refusal_catalog.py via tools/phij_refresh.py | App. I
NOTE | RECONCILE R1–R17 list conflicts for the lead; none is silently resolved | top
```
