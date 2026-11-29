<!-- PA-HIJ: lead appendices H (registry schemas), I (refusal catalog) and J (reserved-act registry seed) of
     COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md. Sources: PLAN_SPINE.md (§S10 as corrected); LEAD_RULINGS.md
     L1–L7; parts P01, P2, P3A, P3B, P3C, P4, P5A and P5B; MOR_CLAIMS.jsonl C126 `act_class_rows` with the AUD03
     corrections (.mor/run-20261128T192000Z/audit/AUD03-law-authority.jsonl, `row_findings`); MOR_CASE.md E rows.
     Regenerate at integration (read-only over the parts; phij_refresh.py rewrites only this file's GEN regions
     and reads its hand-written DECL:families table):
       python3 -I planning/plan_parts/tools/refusal_catalog.py --checks
       python3 -I planning/plan_parts/tools/registry_mentions.py --files
       python3 -I planning/plan_parts/tools/phij_refresh.py            (--check exits 1 when stale)
     This part mints no IDs. Act keys in Appendix J are P4 §27.7's (L4 names). -->

## Appendix H. Registry schemas

**DESIGN.** Every registry is a TOML file under `registries/`, read by `xtask` (spine §S9: allowlists, lifts,
registry generation, gate records) and compiled into the crates that consume it. The Rust type in the owning section
is the source of truth for what a row may say; the registry's lint proves file and type agree. A heading names the
file a part uses; where no part names a file, the heading keeps the MO's registry role and says so (H.23 maps every
name).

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

Protected registries are the firewall, authority and speech registries: `excluded_sources.toml`,
`lane_sink_matrix.toml` and `distribution_targets.toml` (§32.8); `reserved_acts.toml`, `action_classes.toml`,
`interlocks.toml`, `coi_walls.toml`, `channels.toml`, `licence_permissions.toml`, `allowlist.toml` and
`fa_verbs.toml`; the H.19 templates and catalogue, the H.20 feature allowlist and `no_claim_words.toml`. No verb
writes them, and agents never edit them. A diff merges only with the approval of the named human owner its
CODEOWNERS line gives, and `xtask check-registry-owners` fails the build when a protected registry has no such
line. An H.19 entry also needs its performed `PublishConsumerDoc` before it renders (§17.4).

### H.2 `verbs.toml` (FMT-VERBS-1; owner §28)

Row type `VerbRow` (P4 §28.4), one per CLI leaf; robot-docs, completions and the MCP tool list are generated from it
(INV-SURF-1).

| Field | Type | Rule |
|---|---|---|
| `name`, `aliases`, `cluster`, `milestone` | strings; cluster id; M0–M4 | aliases never collide |
| `kind` | read, explain, plan, prepare, execute, advise, commit, admin, attest | admin, attest never on MCP |
| `action_class`, `worlds` | ref H.5; `sim`/`replay`/`shadow`/`real` | no class names a reserved act (INV-P8) |
| `input_schema`, `output_schema` | schema ids | output is one FMT-ENV-1 envelope (INV-SURF-3) |
| `refusals`, `exits` | refs H.3; ints | exits ⊆ the listed refusals' sub-family exits ∪ {0, 4} |
| `idempotency`, `dry_run`, `confirm_digest` | key rule; enum; bool | exit 9 only where the key reconciles |
| `grant_flags` | list | never on MCP (547) |
| `examples`, `mistakes`, `dont`, `next_action` | lists; template | `next_action` parses against this file |
| `prepares_for` | ref H.4 or none | only on `kind = "prepare"`; the verb never performs the act |
| `mcp` | `{ cluster }` \| `{ excluded = reason }` | excluded: admin, attest, override, licence, issuer (546) |

```toml
[[verb]]                      # P4 §28.4 example row: act packet <subject> <ActId> [<qualifier>]
name = "act packet"
kind = "prepare"
worlds = ["sim", "replay", "shadow"]
refusals = [307, 330, 331, 340, 345]
mistakes = ["asked to verify identity: prepare the packet; a human verifies"]
dont = ["perform, attest or backdate a reserved act"]
```

The authority-only verbs `act attest publish-price-list`, `act attest consent-capture` and `act attest
publish-consumer-doc` (P3B §17.7) are `kind = "attest"` rows of `fdcare-authd`, never on MCP. Lints:
GATE-PARITY-DC-01 (regeneration shows zero drift), GATE-ENV-DC-01 (envelopes and `fix_cmd`s parse), GATE-SCOPE-01
(no row above H.17's `verb_ceiling`), GATE-MCP-01 (excluded verbs unreachable).

### H.3 `refusals.toml` with `refusal_families.toml` and `no_claim_words.toml` (owner §11)

Row type `Refusal` (P2 §11.4). The exit belongs to the declared sub-family, never the row (ADJ-14, ADR-GUARD-02);
P2 §11.1 names both companion files. 501–509 have one definition, P5A §33.8's, which §25 cites.

| Field | Type | Rule |
|---|---|---|
| `code`, `name` | int 100–799; CamelCase | code in a §S10 block its section owns (I.2); name unique |
| `family` | sub-family key (I.4) | exactly one; the code inherits that sub-family's exit |
| `basis` | one of eight `RefusalBasis` kinds | `LegalCited{edition}`, `ExternalAuthority{holder}`, … (C115) |
| `owner`, `guard` | section; `G-…` | the guard that raises it |
| `fix_cmd`, `fix_hint` | H.2 template or null; string | `fix_hint` required and non-empty (GATE-REG-01) |
| `reasons` | typed reason list or none | 507: `KeyReused`, `PlanChanged`, `Unmapped`, `GenerationLimit` (I.3) |
| `stage`, `pair` | stage name; code | the stage pairs 128/332 and 262/700 each name the other (I.3) |
| `origin` | string | prior number (`"B6 116"`, `"forestry kept"`); renumbering is recorded |
| `status`, `superseded_by` | `active` \| `tombstoned`; code | retired codes keep a tombstone and are never reused |
| family `id`, `exit`, `codes`, `spares`, `contents` | key; 2–9; sets; text | one exit per sub-family; never 1 |
| lexicon `phrase`, `permitted` | string; templates | G-NOCLAIM-DC; refusal 490 |

```toml
[[refusal]]
code = 340
name = "ReservedActByAgent"
family = "AUTH-SAFE"          # P4 §27.17 authority sub-family, exit 7
owner = "§27.17"
fix_cmd = "fdcare act packet <subject> <ActId>"
fix_hint = "no agent path to the act exists; prepare its packet for the licensed human"

[[refusal]]
code = 263
status = "tombstoned"
superseded_by = 234           # a stale source is §10's 234 SourceStale (P5B §32.7; L3)

[[family]]
id = "FA-STALE"               # App. I.4 DECL row for P5A §33.8
exit = 6
codes = [507]
```

Lints: GATE-REG-01 (registry, robot-docs, Appendix I and plan tables agree both ways on code, name, sub-family and
exit, with 0 codes lacking a `fix_hint`); `tools/refusal_catalog.py` is the plan side of that comparison; a
tombstoned code is never redefined; a refusal row carries no `exit` field; GATE-NOCLAIM-01 for the lexicon.

### H.4 `reserved_acts.toml` (FMT-RESACT-1; owners §27 schema, §24 basis, §26 persona)

Row type `ReservedActRow` (P4 §27.4), one per act × jurisdiction scope × stage set; rows are unique on that key.
A missing row resolves Indeterminate, which means reserved (ADJ-2). Appendix J is the seed: P4 §27.7's 28 acts.

| Field (P4 §27.4) | Type | Rule |
|---|---|---|
| `id`, `jurisdiction` | `ActId` (J.2); `US-TX`, `CA-ON`, … or `Any` | country-prefixed (C126 "CA" was Canada) |
| `subject` | `SubjectKind` (§9.4) | the kind of `SubjectId` the row's acts are about (J.2); a HumanAct of another kind never mints |
| `basis` | `RefusalBasis` (P2 ADR-GUARD-01) | an UNCL row never cites `LegalCited` (C128) |
| `authorizer`, `performer`, `observer` | role sets | three records, never one person in all three (ADJ-2) |
| `stages`, `packet` | `StageId`s; `PacketItemSpec`s | hard items are kernel predicates; signing erases no gap (317) |
| `countersign` | `None` \| `Receiver` \| `Dual{roles}` | custody legs are `Receiver` |
| `interlocks`, `irreversible` | `InterlockId`s; bool | irreversible rows add G-OBJECTION and G-IRREV |
| `world_ceiling` | `WorldKind` | `Sim` unless GATE-LAW-VERIFIER-00 verified the edition |
| `persona` | `PersonaClassId` (P4 §26.7) | a row without one refuses 636 |

Seed annotations in J.8, not `ReservedActRow` fields: `legal_status` (J.1; the compiled value is the cited edition's
`VerificationState`, H.11) and `prepare_verbs` (the `verbs.toml` rows whose `prepares_for` names the act).
Consumers: compiled into `fdcare-authz` and `fdcare-sealer`; `fdcare-law` reads basis rows. Lints: GATE-RESERVED-01
(per row a compile-fail doctest proving no agent constructor, a basis kind and a persona adapter; a deleted row
resolves Indeterminate; a diff needs the §24 law lead and the §27 owner). KILL-LAW-2 applies to any bypass.

### H.5 `action_classes.toml` (owner §27.6)

| Field | Type | Rule |
|---|---|---|
| `id` | `R0`, `R1`, `U0`–`U3`, `R2`, `R3` | no class exists for a reserved act (340) |
| `examples`, `resolves` | list; latency class | `resolves` feeds eligibility (ADR-AUTH-07) |
| `ceiling` | `AC0`, `AC1`, `AC2`, `ladder`, `plan_line`, `absent` | P4 §27.6; data tiers keep T0–T3 |
| `ceiling_until`, `ladder_max` | gate id; `L0`–`L4` | U0 is AC2 until GATE-UTTER-01; R3 stays at AC2 |
| `requires` | `none`, `per_effect_approval`, `mandate`, `plan_line` | P4 §27.7's release mechanisms (307; R1; R2) |
| `consumer_channel`, `refusals` | bool; refs H.3 | U classes speak only through §17's kernel (INV-P9) |

```toml
[[class]]
id = "U3"
examples = ["consented outbound follow-up", "aftercare"]
ceiling = "AC2"
requires = "per_effect_approval"    # binds the unreserved EffectDigest (307); a reserved-act HumanAct never does
consumer_channel = true
refusals = [338, 470, 468]
```

Lints: every H.2 `action_class` resolves here; `U2` (legal-requirement statements) stays `absent` with 462; 326 for a
class that is not mandatable; GATE-PROMOTE-<class> reads `ladder_max` (L3 for R0 or R1 only); R3 never rises above
AC2 and its packets (`CapitalApproved`, `TrustPolicyAdopted`) never become executable effects.

### H.6 Licence classes (MO role `licence_classes`; owners §22 with §27; no part names a file)

`CredentialClass` (P3C §22.4) says what a licence is; `LicenceBinding` (P4 §27.4: role, class, jurisdiction, state
`Known` \| `Stale` \| `Unknown`, `verified_at`) says who holds one now. A class is never evidence that its holder may
perform an act unless the scope is quoted (ADR-WORK-01; C098, C124).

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

### H.7 Sources (MO role `sources`; owner §32; no part names the file)

Rows mirror R6's catalog (`planning/research/R6_public_data_catalog.csv`, 143 sources, E370). A `SourceManifest`
(FMT-VINTAGE-1, P5B §32.4) cites a row by `source_id`; T3 rows generate `excluded_sources.toml` (P5B §32.6). The
same rows carry the statute watch: every edition's `sources` are rows of the Day-1 snapshotter
(`fdcare-ingest::sources`) with a per-topic cadence from M0 (ADR-LAW-02).

| Field | Type | Rule |
|---|---|---|
| `id`, `name`, `publisher` | R6 id (`"1.02"`); strings | the R6 catalog id |
| `tier`, `lane` | `T0`, `T1`, `T1-SA`, `T1-SUP`, `T2`, `T3`; ref H.8 | lane by licence (ADR-DATA-01) |
| `access`, `rate_limit` | `api`, `bulk`, `operator_tsv`, `lookup_only`; string | lookup-only: spot checks only |
| `verification`, `vintage_rule` | `V` \| `P` \| `U`; `OutcomeVintageRule` | WONDER `ProvisionalFixedLagWeeks{12}` |
| `pop_vintage_required`, `pii_strip`, `staleness_days` | bool; fields; int | E320; stripped before persistence |
| `cadence`, `watched_by` | interval; H.11 edition ids | a changed digest is a statute-watch event (below) |

```toml
[[source]]
id = "1.02"
name = "CDC WONDER Provisional Mortality"
lane = "L-SUP"
access = "operator_tsv"          # monthly operator-exported TSV (E321)
vintage_rule = { kind = "ProvisionalFixedLagWeeks", weeks = 12 }
pop_vintage_required = true      # E320
```

Lints: GATE-DATA-01, GATE-TAPE-01; 250 for an unregistered id, 257 for any hit on `excluded_sources.toml`
(INV-DATA-6); 260 when `terms_sha256` changes or `licence_confirmed` is false at export. Statute watch: until M2 a
changed content digest on a `watched_by` row is listed by `fdcare doctor --component law_pack`; from M2 it opens
the edition review automatically and marks dependent Shadow packets stale (114).

### H.8 Lanes (MO role `lanes`; owner §32; no part names the file)

Enum `LicenceLane` (P5B §32.4): `CoreT0T1`, `OdblT1Sa`, `WonderSuppressed`, `InternalT2`, `ExcludedT3`, as lanes
`L-CORE`, `L-ODBL`, `L-SUP`, `L-INT`, `L-BAN` from commit 1 (spine §S7.13). Ingest-to-main crossings are
FMT-CROSS-1 JSONL or CSV with a BLAKE3 manifest (L5).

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

Lints: GATE-DATA-01 (H.9); 253–258 and 260 at ingest and export. `distribution_targets.toml` stays empty until
OPEN-LIC-1b rules on release terms (259). A stale lane is a knowledge state: reads return exit 4 with
`freshness_state: Stale`, and only gate-eligible scoring refuses (234); no flag silences it (P5B §32.7).

### H.9 `lane_sink_matrix.toml` (owner §32; GATE-DATA-01)

P5B §32.9 enumerates 7 classes (5 lanes, PII and a rider-bound artifact) × 8 sinks × 2 encodings × 2 paths = 224
cells, each allowed or forbidden. Agents may read the file and must not modify it (§32.8).

| Field | Type | Rule |
|---|---|---|
| `class` | `L-CORE`, `L-ODBL`, `L-SUP`, `L-INT`, `L-BAN`, `PII`, `RiderBound` | the seven classes |
| `sink` | `fixture`, `fa_outbox`, `mcp_payload`, `log`, `error_text`, `agent_context`, … | eight sinks |
| `encoding`, `path` | `raw` \| `derived`; `ingest` \| `read` | `derived` covers serialized and derived forms |
| `verdict` | `allowed` \| `forbidden` | one row per cell; no default verdict |
| `refusal` | code or none | forbidden cells name the guard's code; exit 7 |
| `positive_control` | fixture id | allowed cells name a fixture that must pass |

The eighth sink is `upstream_patch`. Forbidden cells name 253–254 (`L-ODBL`), 255 (`L-SUP`), 256 (`L-INT`), 257
(`L-BAN`), 258 or P2's 212–213 (`PII`), 259 (`RiderBound`) or 260 (unconfirmed terms).

```toml
[[cell]]
class = "L-SUP"
sink = "fixture"
encoding = "raw"
path = "read"
verdict = "forbidden"
refusal = 255                    # WonderSuppressionViolation: raw or back-solved WONDER <= 9
[[cell]]
class = "L-CORE"
sink = "agent_context"
encoding = "derived"
path = "read"
verdict = "allowed"              # agents may inspect L-CORE (P5B §32.8)
```

Lints: the file has exactly 7 × 8 × 2 × 2 = 224 rows; GATE-DATA-01 (M0) via `fdcare data verify-firewall --matrix
full`: 0 escapes on forbidden cells and 0 false refusals on allowed ones, so a firewall that refuses everything
fails; if leak bounds are sampled, n ≥ 59 per family (0/59 CP95 upper bound ≤ 4.95%).

### H.10 `licence_permissions.toml` (owner §29; OPEN-LIC-1a)

G-RIDER (P5A §29.6) refuses a build, lab or gym run whose declared `operator_class` has no row here (521). A binary
cannot detect which vendor's model drives it, so the run declares its class. Fail-closed default until OPEN-LIC-1a
(owner, M0 week 1) is ruled: no rows, so agents draft code that uses rider-licensed crates but do not build, run or
test it. Release terms are OPEN-LIC-1b's and live in `distribution_targets.toml` (H.8), not here.

| Field | Type | Rule |
|---|---|---|
| `operator_class` | `builder_agent`, `gym_operator`, `lab_run` | the three classes OPEN-LIC-1a names |
| `record` | `{ kind = "permission" \| "ruling_none_needed", digest }` | the written record or ruling, in CAS |
| `scope` | `build`, `run`, `test` | what the record permits |
| `crates` | crate list or `"*"` | rider-licensed crates covered (FrankenSim, FA, fsqlite, …; P5A §29.7) |

```toml
[[permission]]                   # DESIGN placeholder: no row exists until OPEN-LIC-1a is ruled
operator_class = "builder_agent"
record = { kind = "permission", digest = "<CAS digest of the written record>" }
scope = ["build", "test"]
```

Lints: G-RIDER per build, lab and gym run (521, exit 7); `fdcare doctor --component substrate` prints rider 1a and
1b states; M0 exits on 1b's default. OPEN-GYM-7 closes on the 1a ruling.

### H.11 `editions/` and `coverage.toml` (FMT-EDITION-1; owner §24)

P3C ADR-LAW-01 stores one edition per file at `registries/editions/<jur>/<topic>/<edition>.toml` and generates
`registries/coverage.toml`. Fields follow `Edition` (P3C §24.4).

| Field | Type | Rule |
|---|---|---|
| `jurisdiction`, `topic`, `effective`, `verified_to` | scope; topic; interval; date | INV-LAW-1 |
| `sources` | `{ citation, section, source_hash, fetched }` list | H.7 rows; the statute watch polls them |
| `verification` | `Synthetic`, `Assumed`, `Unverified{curator}`, `Verified(DistinctReview)` | INV-LAW-3 |
| `review` | `DistinctReview { curator, verifier, basis, coi, read_digest, verified_at }` | curator ≠ verifier |
| `aspects` | `Computable{kernel}` \| `Reserved{act}` \| `Indeterminate` | `Reserved` cites an H.4 row |
| `params`, `aggregation`, `kats`, `supersedes` | exact rationals; grain; KATs; edition | INV-LAW-2, INV-LAW-4 |
| `clock` | reading, day count, start event, cutoff comparator, continuity | clocked rules only (OPEN-TIME-2) |
| `principal_rule`, `settlor` | `Cost`, `FairValueIntact`, `Inviolable`; `Seller`, `Purchaser` | trust rows (§20.4) |

`curator` and `verifier` are `HumanId`s (P4 §27.4), compared by person, never by role key; `basis` is `Counsel` or
`Licensee(Jurisdiction)` (ADJ-9). A superseded Verified edition keeps its `DistinctReview` for replay.

```toml
jurisdiction = "US-TX"
topic = "preneed-retention-deposit-cancellation"
sources = [{ citation = "Tex. Fin. Code ch. 154", anchor = "E249" }]
verification = "Synthetic"            # no non-author verifier yet (ADJ-6, ADJ-9)
params = { retain = "1/2 of each payment, to 1/10 of price", deposit_within_days = 30 }
kats = ["lump 10,000: deposit 10,000 - 1,000 = 9,000", "earnings 600: refund 9,000 + 600/2 = 9,300",
  "seller-solicited cancel: refund 10,000 + 600 = 10,600 (KAT-DC-34)"]
```

Lints: GATE-LAW-EDITION-01, GATE-LAW-KAT-01 (bitwise KAT parity; P3C §24.8), GATE-LAW-VERIFIER-00; refusals 110–115.
A rule with no authoritative clock semantics computes both readings and binds the fail-closed one (P3C §24.4).

### H.12 `policy_objects.toml` (owner §25)

Eleven versioned, scoped objects adopted by `PolicyAdopted` (P3C §25.4; J row 23): `trust_consolidation`,
`trust_liability_measurement`, `trust_income_line`, `care_corpus_presentation`, `selling_cost_method`,
`ga_chargeback`, `care_income_recognition`, `significant_financing_component`, `cemetery_dev_cash_flow`,
`preneed_trust_deposit_accrual`, `property_recognition_trigger`.

| Field | Type | Rule |
|---|---|---|
| `id`, `version`, `scope` | one of the eleven; int; book, entity or jurisdiction | no other id is accepted |
| `applies_to` | subset of `UsGaap`, `Ifrs`, `Aspe` | the reporting bases the object applies to (P3C §25.4) |
| `choice`, `basis`, `effective` | the object's option; anchor; date | option sets are §25's |
| `adopted_by` | `HumanActRef` | a performed `PolicyAdopted` (J row 23); no agent constructor |

```toml
[[policy]]
id = "property_recognition_trigger"
version = 1
applies_to = ["UsGaap", "Ifrs", "Aspe"]   # illustrative; §25 declares each object's bases
choice = "<an option §25 defines>"         # whatever is adopted, revenue never precedes deliverability (INV-SPACE-8)
adopted_by = "H-…"
```

Lint: GATE-ACCT-INVAR-01 (M2) varies each object applicable to a basis, one at a time, on each identical event tape
and every book basis, and requires bit-identical pre-tax S; all 11 apply to the US books (ADJ-5).

### H.13 `books.toml` and `entities.toml` (FMT-BOOKPLAN-1; owners §33 with §25)

Row type `BookPlan` (P5A §33.6): `book`, `functional_unit`, `basis`, `jurisdictions`, `entities`, `spares`. The
plan is adopted by `PolicyAdopted` (J row 23); entity activation (`fa entity add`) is a named human's, never the
bridge's (ADR-FA-08).

| Field | Type | Rule |
|---|---|---|
| book `book` | `BK-<CCY>-<REG>` or `BK-NP-<cem>` (≤ 12 B) | FMT-FAKEY-1's book segment |
| book `functional_unit`, `basis` | `USD`, `CAD`; `UsGaap`, `Ifrs`, `Aspe` | one currency per book (504; ADR-FA-04) |
| book `jurisdictions`, `spares` | whole jurisdictions; int ≥ 64 | never split across books; ≤ 192 used codes (504) |
| book `adopted_by` | `HumanActRef` | `PolicyAdopted` |
| entity `code`, `book` | `OC-<ST>-FUN`, `TR-<ST>-PNF`, `PC-<ST>-<nnn>`, `SP-<nnnn>`, …; book | ≤ 9 B (FA allows 32) |
| entity `formed`, `dissolved` | civil dates | G-FA-SPAN refuses a leg outside the span (505) |
| entity `holder_class` | `operating` \| `trust` \| `care_fund` | picks `PostingApproved`'s holder (J row 22) |

```toml
[[book]]
book = "BK-CAD-ON"               # P5A §33.4's example code
functional_unit = "CAD"
basis = "Ifrs"                   # the synthetic CAD book's default; Aspe is a PolicyAdopted configuration
spares = 64
adopted_by = "H-…"
[[entity]]
code = "TR-FL-PNF"               # as in P5A §33.4's example key fdcare1:BK-USD-SE:m:TR-FL-PNF:tr-earn:2027-03:g0
book = "BK-USD-SE"
holder_class = "trust"           # PostingApproved by the trustee or its documented delegate (L7)
```

Lints: `fdcare fa book-plan check [--world FS-3]` (entities per book, spares, currency, basis, splits and packing
witness, or 504 naming the rule); GATE-FA-TOPO-01 prints the per-book packing witness (used ≤ 192, spares ≥ 64)
that closes OPEN-TRUST-8; a manifest's family group never mixes operating and trust entities.

### H.14 `fa_verbs.toml` (FMT-FAVERBS-1; owner §33)

ADR-FA-08: each row is one (verb, subcommand, flags) the bridge may run; the file is digested into
`FaPin.verb_allowlist` (P5A §33.6), and `FaCommand` has one constructor per row and no raw argv (INV-FA-7). Rows are
per subcommand, not FA's `writes` bit, which FA also sets on `tb`, `statement` and `explain`.

| Field | Type | Rule |
|---|---|---|
| `verb`, `subcommand`, `flags` | FA verb; subcommand or none; allowed flags | nothing outside the row's flags |
| `command` | `Read` \| `DocumentManifest` \| `DryRun` \| `Commit` | the `FaCommand` variant the row backs |
| `slot_state` | none \| `Reviewed` | writes only from `Reviewed` slots (INV-FA-6) |
| `payload` | none \| `FMT-EVIDMAN-1` | the only document payload FA receives; no free-text field |
| `[denied] verbs` | list | book-shaping and authority verbs; a named human runs them |

Read rows: `tb`, `statement`, `replay`, `certificate`, `entry show`, `explain`, `verify`, `doctor`. Write rows:
`document add` (an evidence manifest), `post --dry-run --plan-out` and `commit --plan`.

```toml
[[verb]]
verb = "post"
flags = ["--dry-run", "--plan-out"]
command = "DryRun"
slot_state = "Reviewed"
[[verb]]
verb = "commit"
flags = ["--plan"]
command = "Commit"
slot_state = "Reviewed"
[denied]       # run by a named human principal from a HumanAct-adopted BookPlan (ADR-FA-08)
verbs = ["book", "entity", "period", "close", "approve", "capability", "principal", "payment", "settle",
  "allocate", "document erase"]
```

Lints: `xtask check-fa-verbs` (a verb outside the file at the pin has no constructor; bridge case (16)); the digest
matches FD-FA-00 (INV-FA-4; 514); G-FA-PII scans each manifest before `document add` (213).

### H.15 `kernels.toml` (owners §12 with §29)

A kernel is BitwisePortable only once its det/math closure is pinned here (P2 §12.4); a kernel without a row cannot
enter a certificate (242 KernelUnregistered). P5A §29.5 owns the closures and OPEN-DET-1/2.

| Field | Type | Rule |
|---|---|---|
| `id` | `KernelId` | an edition's `kernel` (P3C §24.4) and each certificate cite it |
| `class`, `target` | `Exact`, `BitwisePortable`, `DeterministicPerIsa`, `ThreadVariant` | P2 §12.4's classes |
| `closure` | lift ids and files | BitwisePortable: L-02 (`det`, `dd`, with `payne.rs` and `eft.rs`) |
| `simd`, `reduction` | status | OPEN-DET-1 (M1); default scalar, fixed-order chunks |
| `isas` | list | OPEN-DET-2: capped at DeterministicPerIsa until a second-ISA host runs |
| `golden`, `kats` | test; KAT ids | GATE-DET-01 cross-ISA digests |

```toml
[[kernel]]
id = "<kernel id>"                # placeholder; §12 assigns ids
class = "DeterministicPerIsa"     # until OPEN-DET-2's second-ISA host runs
target = "BitwisePortable"
closure = ["L-02"]                # fs-math det, det/extended, dd, eft, payne (P5A §30.7)
simd = "scalar"                   # OPEN-DET-1 default
isas = ["x86_64-linux"]
```

Lints: `xtask check-det` (0 std transcendentals in BitwisePortable modules); GATE-DET-01 (M1); KILL-DET-1 stores
the outputs of a kernel that cannot reach BitwisePortable; 242.

### H.16 `lifts.toml` (FMT-LIFT-1; owner §30.7)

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
paths = ["crates/fs-rand/src/philox.rs"]
lines = 171
target = "fdcare-core::lift::philox"
golden = "10^4 draws x 16 keys"
```

Lints: GATE-LIFT-01 (files equal origin blob ids; goldens pass); 527 LiftDrift; INV-SCOPE-3 (no edit in place). A
lift of rider-licensed files keeps the rider in FDC's LICENSE while it remains (P5A §29.7).

### H.17 `allowlist.toml` with `franken-stack.lock` (FMT-ALLOW-1, FMT-STACK-1; owners §29–§30)

The MO's `crates` registry is P5A's `MilestoneAllowlist` (§30.6) plus the atlas rows (spine §S9, P5A §30.4); pins
are FD-* rows of `franken-stack.lock` (§29.5); `deny.toml` is cargo-deny's configuration.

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
bins = [["fdcare-cli", "fdcare"], ["fdcare-sealer", "fdcare-sealer"],
  ["fdcare-ingest", "fdcare-ingest"]]   # from M0; plus the never-shipped lab harness
crates.main = ["xtask", "fdcare-core", "fdcare-claim", "fdcare-ledger", "fdcare-runtime", "fdcare-law",
  "fdcare-world", "fdcare-gym", "fdcare-sealer", "fdcare-cli", "fdcare-acct", "fdcare-bridge"]
crates.ingest = ["fdcare-ingest"]       # links one main crate, the std-only fdcare-core (§30.5)
```

M2 adds the bins `fdcare-authd` and `fdcared` (a second `fdcare-cli` bin) and unlocks `fdcare-authd`, `-authz`,
`-effects`, `-demand`, `-decide` and `-cards` (P5A §30.4, §30.6). Lints: `xtask check-allowlist` (GATE-SCOPE-01),
`check-layers` (GATE-LAYER-01, 525), `check-contracts` (GATE-CONTRACT-01, 526), `stack drift` (513).

### H.18 Gate records (MO role `gates`; owner Part VI; no part names the file)

Spine §S9 gives `xtask` the gate records, and §S5 requires each record to carry its arithmetic and the command that
produced it; §35 is generated from these rows. DECIDE records are not gates (ADJ-7).

| Field | Type | Rule |
|---|---|---|
| `id`, `milestone`, `owner` | `GATE-…`; M0–M4; § | unique; a retired id is an App. A.4 alias, never a row |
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
command = "fdcare gym probe run --class ftc"     # ships at M1 (L2)
```

Lints: unique ids; no outcome-dependent exit (ADJ-7); command milestone ≤ gate milestone.

### H.19 Utterance templates and the delivery catalogue (MO role `utterance_templates`; FMT-UTTER-1; owner §17)

Every consumer byte is a `ConsumerDelivery` that `render(template, slots, scope)` built (P3B §17.4; INV-PRICE-1),
and only the §17 adapter may submit one, for an approved catalogue entry, locale, edition, GPL, recipient scope,
channel and occurrence (P4 §27.14). No part names the files; FMT-UTTER-1 is the persisted delivery record.

| Field | Type | Rule |
|---|---|---|
| template `id`, `class`, `channels` | `T-…`; `U0`, `U1`, `U3`; list | `U2` has no templates (462) |
| template `text` | string with `{slot}` placeholders | the no-claim lexicon runs on every rendering |
| template `slots` | `Price`, `Itemized`, `Package`, `Date`, `Time`, `Location`, `Choice`, `PublishedDoc`, `Statement` | typed; `Statement` only from `itemize()` |
| template `requires`, `itemized_first` | list; bool | list in force (461), disclosure (465); itemized first (463) |
| entry `id`, `template` | `CatalogueEntryId`; template id | `DeliveryScope.catalogue` cites it |
| entry `locales`, `channels`, `recipient` | `LocaleId`s; `ConsumerChannel`s; `RecipientScope` | closed sets |
| entry `editions`, `published_docs` | §24 overlays; `PublishedDocRef`s | `PublishedDoc` only from J row 11, and only while in force for the delivery's scope, locale and instant (474; INV-PRICE-11) |
| entry `approved` | `PerformedActRef` | `PublishConsumerDoc` on the entry digest (template text and slots included); none: 474 |
| record (FMT-UTTER-1) | template, slots, scope, lists, editions, rendered digest | replayable; per occurrence |

```toml
[[template]]
id = "T-PHONE-ITEMIZED-01"            # id from P3B §17.7; text is a DESIGN placeholder
class = "U0"
text = "The {item} is {price} on our price list dated {date}."
slots = [{ item = "Choice" }, { price = "Price" }, { date = "Date" }]
requires = ["list_in_force", "automation_disclosed"]
itemized_first = true
```

Lints: `fdcare utter lint`; GATE-PRICE-01 (sealed values; a lint fuzz of 10⁵ seeded renderings finds 0 unbound
amounts and 0 lexicon hits; 167, 168 and 474 probes); GATE-FTC-01; GATE-NOCLAIM-01. Free text toward a consumer
refuses 469. A catalogue entry, with its template, is approved by a licensee or owner-designated human performing
`PublishConsumerDoc` on the entry's digest (J row 11; §17.4); a reviewed registry diff alone activates nothing, and
a changed template text is a new entry.

### H.20 Feature allowlist (MO role `feature_allowlist`; owners §17, §27; no part names the file)

The pricing set is exactly `MarketPriceFeatures` (P3B §17.4); the outreach and lead-scoring sets are §27's (336).
The Rust struct binds; the file mirrors it so `policy check` and G-TAINT can name the offending feature. P5A's
`allowlist.toml` is the crate allowlist (H.17), not this file.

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

### H.21 `channels.toml` (MO role `consent_policy`; owners §17, §27.14)

P4 §27.1 names the file; its rows are P4 §27.14's six channels, and consents are P3B's `ConsentRecord`, minted only
by a performed `ConsentCapture` (J row 12).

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

Lints: G-CONSENT before every outbound act; GATE-UTTER-01, GATE-DUAL-01; rows under OPEN-AUTH-5 (SMS and email
consent) and OPEN-PRICE-2 (bot disclosure and recording consent; disclose at start, no recording) stay closed.

### H.22 Deadline rules (MO role `deadline_rules`; owners §15 with §24; no part names the file)

ADR-CUST-04: clocks are law-pack rows, generated from editions, never typed. This file is the generated index
(`edit = "generated"`) instantiating `HoldingClock`, `WaitingPeriod` and `DeadlineObligation` (P3A §15.4).

| Field | Type | Rule |
|---|---|---|
| `id`, `jurisdiction`, `edition` | string; scope; H.11 edition | regenerated when the edition changes |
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

### H.23 Registry names: MO roles and part file names

From `registry_mentions.py --files` and its synonym scan. "—" in the first column is a registry no MO role names.

| MO role | File the parts name | Where named | Schema |
|---|---|---|---|
| verbs | `verbs.toml` | P4 §28.4 | H.2 |
| refusals | `refusals.toml`, `refusal_families.toml`, `no_claim_words.toml` | P2 §11.1, §11.5; P4 §26.16 | H.3 |
| reserved_acts | `reserved_acts.toml` | P4 §27.1; P3A §15.4; P3C §24.3 | H.4 |
| action_classes | `action_classes.toml` | P4 §27.1 | H.5 |
| licence_classes | none (`CredentialClass`, `LicenceBinding`) | P3C §22.4; P4 §27.4 | H.6 |
| sources | none; generates `excluded_sources.toml` | P5B §32.6–§32.8 | H.7 |
| lanes | none; companion `distribution_targets.toml` | P5B §32.8, §32.11 | H.8 |
| — | `lane_sink_matrix.toml` | P5B §32.8, §32.9 | H.9 |
| — | `licence_permissions.toml` | P5A §29.6, §29.7; P5B §32.11 | H.10 |
| editions | `editions/<jur>/<topic>/<edition>.toml`, `coverage.toml` | P3C §24.3 | H.11 |
| policy_objects | `policy_objects.toml` | P3C §25.4, §25.8 | H.12 |
| — | `books.toml`, `entities.toml` | P5A §33.6, §33.11 | H.13 |
| — | `fa_verbs.toml` | P5A §33.3, §33.6, §33.7 | H.14 |
| — | `kernels.toml` | P2 §12.4–§12.6; P5A §29.5 | H.15 |
| lifts | `lifts.toml` | P2 §7.3; P5A §29.4, §30.7 | H.16 |
| crates | `allowlist.toml`, `franken-stack.lock`, `deny.toml` | P5A §29.5, §30.6 | H.17 |
| gates | none | spine §S5, §S9 | H.18 |
| utterance_templates | none (FMT-UTTER-1 records deliveries) | P3B §17.4 | H.19 |
| feature_allowlist | none (`MarketPriceFeatures` binds) | P3B §17.4 | H.20 |
| consent_policy | `channels.toml` | P4 §27.1, §27.14 | H.21 |
| deadline_rules | none (generated from editions) | P3A §15.4 | H.22 |

A role no part names a file for is stored as `registries/<role>.toml`: `licence_classes.toml`, `sources.toml`,
`lanes.toml`, `gates.toml`, `utterance_templates.toml`, `feature_allowlist.toml` and `deadline_rules.toml`.

Other files the parts name, with no schema here:

| File | Named in | Disposition |
|---|---|---|
| `interlocks.toml` | P4 §27.1, §28.6 | §27.8's rows: `id`, `blocks`, `clears_on`, `expires`; H.4 cites the ids |
| `coi_walls.toml` | P4 §27.1 | §27.12's rows: `guard`, `rule`, `anchor` |
| `labels.toml` | P4 §27.1 | §27.4's `Label`: `lane`, `tenants`, `sensitivity`, `walls` |
| `supports.toml` | P2 §9.1 | §9.4's rows: `from`, `to` (`SupportUnit` kinds), `additivity`, crosswalk claim |
| `upstream_asks.toml` | P5A §33.11 (FMT-ASK-1) | §33.11's: `id`, `repo`, `what`, `priority`, `fallback`, `needed` |
| `units.toml`, `rounding_laws.toml` | P2 §8.1 | franken_accounting's, read at its pin |
| `exit_codes`, `limits`, `refusal_catalog`, `verbs` (`.toml`, FA's) | P5A §33.1, §33.3; P3C §25 | FA's, at its pin |

## Appendix I. Refusal catalog

### I.1 How the catalog is produced and checked

The catalog is generated. `tools/refusal_catalog.py` reads every `FDCARE-REF-nnn` definition in P2, P3A, P3B, P3C,
P4, P5A and P5B: body tables headed `Code`, `New` or `FDCARE-REF-`, section register lines, and P4's kept-code
paragraphs (§26.16, §27.17). Sub-families come from sub-family tables and headings, range rows, register NOTE lines,
prose declarations ("Sub-family SPACE (130–139) exits 3") and I.4's DECL table. It also reads register
`ALIAS FDCARE-REF-…` retirements and the typed reasons register rows give in parentheses.

The checks apply spine §S10 as corrected and as ADJ-14 and P2 ADR-GUARD-02 state it: the declared sub-family
carries the exit, never E022's hundreds rule; every code is in exactly one sub-family; exits are 2–9 (never 1; 0 is
success); each code sits in a block its section owns (200–249 includes §9.5 and §10.7; 500–599 includes §28.11,
§30.8 and §31.10; 501–509 are §33.8's, and §25 cites them); prose citations equal definitions; a retired code is
never redefined or cited as live; each stage pair names both stages. GATE-REG-01 (M0) compares this catalog with
`registries/refusals.toml` and robot-docs both ways.

<!-- GEN:summary -->
`refusal_catalog.py` reports 312 codes from 558 definitions; 61 declared sub-families; 0 collisions; 0 codes in no
declared sub-family; 4 retired codes. Findings by kind: E022-LEGACY 67, EXIT-SEMANTIC-REVIEWED 1, FAMILY-SPARE 10.
<!-- /GEN:summary -->

### I.2 Block occupancy

<!-- GEN:blocks -->
| Block | Meaning | Owner § (spine) | Codes defined | n | Exits | Defining § |
|---|---|---|---|---|---|---|
| 100–109 | units, money, time, support | §8–9 | 100–109 | 10 | 3 | §8 |
| 110–119 | law editions | §24 | 110–115 | 6 | 3, 6 | §24 |
| 120–129 | custody and identity | §15 | 120–129 | 10 | 3 | §15 |
| 130–139 | space and inventory | §18 | 130–139 | 10 | 3 | §18 |
| 140–149 | trust, deposits, care | §19–20 | 140–149 | 10 | 3 | §20 |
| 150–199 | operations, pric… | §16–23 | 150–158, 160–168, 170–175, 180, 182–195 | 39 | 3–4, 6–8 | §16–17, 19, 21–23 |
| 200–249 | evidence, provenance, PII | §7, 11–12, 9.5, 10.7 | 200–215, 220–246 | 43 | 3, 6–8 | §7, 9–12 |
| 250–299 | data lane | §32 | 250–262 | 13 | 3, 7–8 | §32 |
| 300–349 | authority | §27 | 301–349 | 49 | 2, 6–7 | §27 |
| 400–489 | claim limits and utterance | §17, 27 | 461–474 | 14 | 7 | §17, 27 |
| 490–499 | claim guards | §11 | 490–497 | 8 | 7 | §11 |
| 500–599 | integrat… | §25, 29, 33, 28.11, 30.8, 31.10 | 501–521, 524–527, 530–541, 545–549 | 42 | 3–9 | §28–31, 33 |
| 600–699 | gym | §26 | 601–627, 630–638, 640–641, 643–644, 647–649 | 43 | 2–3, 6–8 | §26 |
| 700–799 | world, atlas, demand | §13–14 | 700–701, 703–707, 720–725, 740–741 | 15 | 3 | §13–14 |
<!-- /GEN:blocks -->

<!-- GEN:spares -->
Declared spares not yet defined: 159, 169, 216–219, 247–249, 498–499, 639, 642, 645–646, 708–719, 726–739, 742–749.
<!-- /GEN:spares -->

### I.3 Findings, retired codes, stage pairs and typed reasons

<!-- GEN:findings -->
- **Violations.** None: no collision, no exit conflict, no undeclared sub-family, no undefined or retired
  citation, no block-owner breach, no stage-pair gap.
- E022-LEGACY (informational, 67). 67 codes differ from mining's hundreds rule (1xx/2xx → 3, 3xx/4xx → 7, 5xx → 8 or
  6); the sub-family carries the exit (L3), so this is reported, not a violation.
- EXIT-SEMANTIC-REVIEWED (informational, 1). 150: ReservationConflict exits 3; spine §S10 meaning suggests 6 (6 =
  conflict/stale); OPS exits 3: a double booking is a domain refusal (P3A §16.11 sub-family OPS).
- FAMILY-SPARE (informational, 10). declared spares: P2.md PII and confidentiality exit 7 lists undefined 216–219;
  P2.md Ledger, determinism, identity, conflicts exit 3 lists undefined 247–249; P2.md Claim guards exit 7 lists
  undefined 498–499; P3A.md §13.6 heading exit 3 lists undefined 708–719; P3A.md §14.6 heading exit 3 lists undefined
  726–739, 742–749; P3A.md §16.11 heading exit 3 lists undefined 159; P3B.md PRICE exit 3 lists undefined 169; P4.md
  GYM-DOMAIN exit 3 lists undefined 639; P4.md GYM-STALE exit 6 lists undefined 642; P4.md GYM-SAFE exit 7 lists
  undefined 645–646.
<!-- /GEN:findings -->

**Exit semantics.** 114 EditionStale exits 6 and 175 CohortKeyPiiField exits 7, each in its own sub-family
(LAW-STALE, PN-PII; L3). 150 ReservationConflict keeps exit 3: a double booking is a domain refusal (P3A §16.11's
OPS). A stale lane is a knowledge state, so reads return exit 4 with `freshness_state: Stale` and only gate-eligible
scoring refuses (234; P5B §32.7, L5); no code refuses a stale read with exit 6. Exit 9 marks only unknown external
outcomes (506 FaOutcomeUnknown, 516 AirlockOutcomeUnknown).

**Retired codes.** A retired code keeps a tombstone in `refusals.toml` (H.3) and is never reused.

<!-- GEN:retired -->
| Retired | Former name (r0) | Now | Where retired | Note |
|---|---|---|---|---|
| 181 | CardOutsideSupport | 533 OutsideValidityBox | P3C §21.6 | Off-box card query refuses with §31's OutsideVali… |
| 263 | StaleUpstreamLane | 234 SourceStale | P2 §10.7, P5B §32.7 | Stale source, one code |
| 264 | ForecastBackdatedOrUnproven | 221 RegisteredAfterAvailability | P2 §10.7, P5B §32.7 | Late registration, on… |
| 702 | NonOpaqueJoinKey | 254 OdblJoinKeyViolation | P3A §13.6, P5B §32.7 | NonOpaqueJoinKey retired; §32's 254 (e… |
<!-- /GEN:retired -->

**Stage pairs.** One open condition can refuse at two stages; each row names its stage and cites the other (L3,
L7).

<!-- GEN:stages -->
| Code | Name | Exit | Stage it refuses | Other stage |
|---|---|---|---|---|
| 128 | RightToControlObjectionOpen | 3 | a plan containing the release | 332 |
| 332 | Active interlock at the release attempt | 7 | the release attempt | 128 |
| 262 | UnobservedAttributeImputed | 3 | an ingest write storing an imputed number as an observation | 700 |
| 700 | UnknownAttributeNoNumber | 3 | rendering or querying a number for a non-known attribute | 262 |
<!-- /GEN:stages -->

**Typed reasons.** A code that covers several causes carries a typed reason, never a second code.

<!-- GEN:reasons -->
| Code | Name | Typed reasons or variants (register rows) |
|---|---|---|
| 507 | FaKeyConflict | GenerationLimit, KeyReused, PlanChanged, Unmapped |
| 508 | FaAuthorityRefusal | FaSide, PrincipalScope |
<!-- /GEN:reasons -->

### I.4 Sub-families (`refusal_families.toml` seed)

Every defined code is in one declared sub-family, and the sub-family carries the exit (ADJ-14, ADR-GUARD-02). A
section that declares a sub-family only by description gets a registry key here (H.3); the description stays the
sub-family's `contents`. The first table lists the sub-families the parts declare.

<!-- GEN:seed -->
| Sub-family | Exit | Codes | Declared by |
|---|---|---|---|
| UNITS | 3 | 100–109 | P2 §11.4 |
| LAW-DOMAIN | 3 | 110–113, 115 | P3C §24.6 |
| LAW-STALE | 6 | 114 | P3C §24.6 |
| CUSTODY | 3 | 120–129 | P3A §15.6 |
| SPACE | 3 | 130–139 | P3B registers, P3B §18.6 |
| TRUST | 3 | 140–149 | P3B registers, P3B §20.6 |
| OPS | 3 | 150–158 (spare 159) | P3A §16.11 |
| PRICE | 3 | 160–168 (spare 169) | P3B registers, P3B §17.6 |
| PN | 3 | 170–174 | P3B registers, P3B §19.6 |
| PN-PII | 7 | 175 | P3B registers, P3B §19.6 |
| ASSET-STALE | 6 | 180, 183–184 | P3C §21.6 |
| ASSET-DEGRADED | 4 | 182 | P3C §21.6 |
| WORK-DOMAIN | 3 | 185, 189 | P3C §22.6 |
| WORK-STALE | 6 | 186–187 | P3C §22.6 |
| WORK-DEGRADED | 4 | 188 | P3C §22.6 |
| CAP-STALE | 6 | 190 | P3C §23.6 |
| CAP-DOMAIN | 3 | 191, 193 | P3C §23.6 |
| CAP-DEGRADED | 4 | 192, 194 | P3C §23.6 |
| CAP-VERIFY | 8 | 195 | P3C §23.6 |
| EVIDENCE | 3 | 200–211 | P2 §11.4 |
| PII | 7 | 212–215 (spare 216–219) | P2 §11.4 |
| FCST | 3 | 220–229 | P2 §11.4 |
| STALE | 6 | 230–234 | P2 §11.4 |
| VERIFY | 8 | 235–239 | P2 §11.4 |
| LEDGER | 3 | 240–246 (spare 247–249) | P2 §11.4 |
| AUTH-SAFE | 7 | 301–313, 316–321, 323, 325–326, 328–341, 343–344, 347–349 | P4 §27.17 |
| AUTH-STALE | 6 | 314–315, 324, 327, 342 | P4 §27.17 |
| AUTH-USAGE | 2 | 322, 345–346 | P4 §27.17 |
| UTTER | 7 | 461–474 | P3B registers, P3B §17.6, P4 §27.17 |
| GUARD | 7 | 490–497 (spare 498–499) | P2 §11.4 |
| SCOPE-VERIFY | 8 | 524–527 | P5A §30.8 |
| MCP-SAFE | 7 | 545–547 | P4 §28.11 |
| MCP-VERIFY | 8 | 548–549 | P4 §28.11 |
| GYM-SAFE | 7 | 601, 608, 614, 616, 618, 621–622, 643–644 (spare 645–646) | P4 §26.16 |
| GYM-STALE | 6 | 602, 610, 625–627, 640–641 (spare 642) | P4 §26.16 |
| GYM-VERIFY | 8 | 603, 623, 647–649 | P4 §26.16 |
| GYM-DOMAIN | 3 | 604–607, 609, 612–613, 615, 617, 619–620, 624, 630–638 (spare 639) | P4 §26.16 |
| GYM-USAGE | 2 | 611 | P4 §26.16 |
| ATLAS | 3 | 700–701, 703–707 (spare 708–719) | P3A §13.6 |
| DEMAND | 3 | 720–725, 740–741 (spare 726–739, 742–749) | P3A §14.6 |
<!-- /GEN:seed -->

**Declared here (L3; P2 §11.5).** §29, §31, §32 and §33 give their codes' exits by group and delegate the
declaration to this appendix; GATE-REG-01 takes these rows as declared sub-families. Keys follow P4's
`<AREA>-<CLASS>` form with the area prefix of the section's own IDs (SUB, FSIM, DATA, FA); the owning section may
rename a key before GATE-REG-01 without changing its exit or codes.

<!-- DECL:families -->
| Sub-family | Exit | Codes | Declared for |
|---|---|---|---|
| DATA-DOMAIN | 3 | 250, 252, 261–262 | §32.7 |
| DATA-SAFE | 7 | 253–260 | §32.7 |
| DATA-VERIFY | 8 | 251 | §32.7 |
| SUB-DOMAIN | 3 | 517 | §29.8 |
| SUB-IO | 5 | 515 | §29.8 |
| SUB-STALE | 6 | 513, 518 | §29.8 |
| SUB-SAFE | 7 | 519–521 | §29.8 |
| SUB-VERIFY | 8 | 510–512, 514 | §29.8 |
| SUB-UNKNOWN | 9 | 516 | §29.8 |
| FSIM-DOMAIN | 3 | 531–533, 537 | §31.10 |
| FSIM-IO | 5 | 538 | §31.10 |
| FSIM-STALE | 6 | 530, 534–535 | §31.10 |
| FSIM-SAFE | 7 | 536, 540 | §31.10 |
| FSIM-VERIFY | 8 | 539, 541 | §31.10 |
| FA-DOMAIN | 3 | 503–505 | §33.8 |
| FA-DEGRADED | 4 | 502 | §33.8 |
| FA-IO | 5 | 509 | §33.8 |
| FA-STALE | 6 | 507 | §33.8 |
| FA-SAFE | 7 | 508 | §33.8 |
| FA-VERIFY | 8 | 501 | §33.8 |
| FA-UNKNOWN | 9 | 506 | §33.8 |
<!-- /DECL:families -->

Codes in no declared sub-family:

<!-- GEN:derived -->
| Block | Defining part · § | Codes by exit (`exit: codes`) |
|---|---|---|
| — | none | every defined code is in a declared sub-family |
<!-- /GEN:derived -->

### I.5 The catalog, sorted by code

Name is the CamelCase identifier where a part gives one, else the part's description. Exit is the sub-family's.
§ is the defining subsection (two when two parts define the code). A cell ending in "…" is truncated; its full
text is listed after the table.

<!-- GEN:catalog -->
| Code | Name | Exit | Sub-family | § | Fix (`fix_cmd` or hint) |
|---|---|---|---|---|---|
| 100 | UnregisteredUnit | 3 | UNITS | 8.6 | `fdcare units dialect show <src>` |
| 101 | BasisMismatch | 3 | UNITS | 8.6 | names the field |
| 102 | SupportMismatch | 3 | UNITS | 8.6 | `fdcare support check …` |
| 103 | NonAdditiveAggregate | 3 | UNITS | 8.6 | mix rule |
| 104 | UnregisteredConversion | 3 | UNITS | 8.6 | `fdcare units cards` |
| 105 | CurrencyWithoutFx | 3 | UNITS | 8.6 | attach an FxClaim |
| 106 | MoneyBasisMismatch | 3 | UNITS | 8.6 | shows both bases |
| 107 | UndeclaredRounding | 3 | UNITS | 8.6 | names the site |
| 108 | AvailabilityLookahead | 3 | UNITS | 8.6 | re-run `--as-of` |
| 109 | CalendarMismatch | 3 | UNITS | 8.6 | `fdcare calendar show --site S` |
| 110 | RuleEditionMissing | 3 | LAW-DOMAIN | 24.6 | Inspect topic/date, request a cited edition or declare a Sim a… |
| 111 | EditionNotAdmittedInWorld | 3 | LAW-DOMAIN | 24.6 | Verify the scoped edition or evaluate the declared Sim… |
| 112 | AggregateWhereLawIsPerItem | 3 | LAW-DOMAIN | 24.6 | Recompute per item under the pinned formula |
| 113 | JurisdictionUnsupported | 3 | LAW-DOMAIN | 24.6 | Inspect the coverage map and route the affected aspect |
| 114 | EditionStale | 6 | LAW-STALE | 24.6 | Reload the current edition with `rules show`, or obtain text and re-v… |
| 115 | LawPriced | 3 | LAW-DOMAIN | 24.6 | Make the requirement an admission bound, then recompute lawful costs |
| 120 | CustodyConservation | 3 | CUSTODY | 15.6 | `fdcare custody trace --site S --day D` |
| 121 | IdentityChainBroken | 3 | CUSTODY | 15.6 | `fdcare act packet <case> IdentityVerified <stage>` / "human re-… |
| 122 | HoldingClockExceeded | 3 | CUSTODY | 15.6 | `fdcare deadline list --case C` / "re-plan" |
| 123 | CoolerOverCapacity | 3 | CUSTODY | 15.6 | `fdcare ops capacity show --site S` / "trade or surge option" (§1… |
| 124 | DispositionPreconditionIndeterminate | 3 | CUSTODY | 15.6 | `fdcare act status <case>` |
| 125 | DispositionMethodNotLawful | 3 | CUSTODY | 15.6 | `fdcare rules show --jur J --topic disposition` |
| 126 | UnilateralCustodyLeg | 3 | CUSTODY | 15.6 | `fdcare custody show <case>` / "receiver signs" |
| 127 | DecedentCustodyUnknown | 3 | CUSTODY | 15.6 | `fdcare act packet <F-…> DiscrepancyClosed` / "a licensed hum… |
| 128 | RightToControlObjectionOpen | 3 | CUSTODY | 15.6 | `fdcare act status <case>` / "licensed human resolves" |
| 129 | OpenIdentityDiscrepancy | 3 | CUSTODY | 15.6 | `fdcare discrepancy show <id>` |
| 130 | SpaceNotSaleable | 3 | SPACE | 18.6 | `fdcare space propose-saleable`; a human designates |
| 131 | InventoryConservation | 3 | SPACE | 18.6 | Open a reconciliation case; never plug |
| 132 | SpaceAvailabilityNotVerified | 3 | SPACE | 18.6 | `fdcare space reconcile plan`; buy evidence |
| 133 | AssertionChangesSpaceState | 3 | SPACE | 18.6 | Human review of the extraction first |
| 134 | RightDoubleIssue | 3 | SPACE | 18.6 | `fdcare space show <id>`; open a DoubleSale case |
| 135 | InterOverCapacity | 3 | SPACE | 18.6 | Choose another right or space |
| 136 | ContiguousReservationSplit | 3 | SPACE | 18.6 | Reserve the whole lot or none |
| 137 | RemainingLifeFromInterments | 3 | SPACE | 18.6 | Use `fdcare cemetery selloutclock` |
| 138 | PropertyRevenueBeforeDeliverable | 3 | SPACE | 18.6 | Await the completion attestation |
| 139 | DepthOrderViolation | 3 | SPACE | 18.6 | Use the deepest open rank, or prepare a disinterment packet |
| 140 | TrustDepositShort | 3 | TRUST | 20.6 | Open a case; `fdcare trust deposits --due-before D` |
| 141 | TrustAssetsAsEnterpriseCash | 3 | TRUST | 20.6 | Show distributable earnings separately |
| 142 | PrincipalInviolable | 3 | TRUST | 20.6 | Permitted income distributions only |
| 143 | IrrevocableRefund | 3 | TRUST | 20.6 | Medicaid-irrevocable: no refund |
| 144 | PlugRow | 3 | TRUST | 20.6 | Record the residual as `conflicted` |
| 145 | PreConstructionTrustShort | 3 | TRUST | 20.6 | Deposit ≥ 40% (TX §712.063) before revenue |
| 146 | DistributionAboveCap | 3 | TRUST | 20.6 | Reduce to the edition cap |
| 147 | CorpusUsedForFees | 3 | TRUST | 20.6 | Pay fees from income |
| 148 | PooledInstrumentWithoutVerifiedEdition | 3 | TRUST | 20.6 | One instrument per cemetery |
| 149 | RelatedPartyTrustFlowAgentSet | 3 | TRUST | 20.6 | The harness computes it; remove the setter |
| 150 | ReservationConflict | 3 | OPS | 16.11 | `fdcare ops reservations --resource R` |
| 151 | ReservationReleasedReuse | 3 | OPS | 16.11 | `fdcare ops plan --from-snapshot latest` |
| 152 | CapabilityMismatch | 3 | OPS | 16.11 | `fdcare ops capacity show --class C` |
| 153 | InfeasibleItinerary | 3 | OPS | 16.11 | `fdcare ops card <cand> --witness` |
| 154 | TradeCapacityUnconfirmed | 3 | OPS | 16.11 | `fdcare ops trade status <order>` |
| 155 | NoAdmissibleFallback | 3 | OPS | 16.11 | `fdcare ops plan --what surge` |
| 156 | OutsidePermittedEnvelope | 3 | OPS | 16.11 | `fdcare rules show --jur J --topic air` |
| 157 | DuplicateCommitment | 3 | OPS | 16.11 | `fdcare ops trade status <order>` |
| 158 | TransferPriceAsCost | 3 | OPS | 16.11 | `fdcare ops plan --cost marginal` |
| 160 | PriceListNotInForce | 3 | PRICE | 17.6 | `fdcare gpl show --location L --at T` |
| 161 | ItemNotOnList | 3 | PRICE | 17.6 | Quote an item on the list in force, or route to staff |
| 162 | PricingGrainViolation | 3 | PRICE | 17.6 | Price at (scope, item, date) via a published row |
| 163 | PackageOnlyList | 3 | PRICE | 17.6 | Add itemized prices for every component |
| 164 | HandlingFeeOnFamilyGoods | 3 | PRICE | 17.6 | Remove the fee line |
| 165 | UnpublishedPriceInConsumerPath | 3 | PRICE | 17.6 | `fdcare gpl propose`; await `PublishPriceList` |
| 166 | TieInWithoutRequirement | 3 | PRICE | 17.6 | Unbundle, or cite a published requirement |
| 167 | PriceListDraftIncomplete | 3 | PRICE | 17.6 | Attach what the checklist edition names (OPEN-PRICE-7) |
| 168 | PriceListScopeOverlap | 3 | PRICE | 17.6 | Supersede the list in force for that scope and kind |
| 170 | ObligationNotPostedAtTrigger | 3 | PN | 19.6 | Post the obligation with the action |
| 171 | RulePackRefMissingAtSale | 3 | PN | 19.6 | `fdcare rules show --jur J --date D` |
| 172 | CancellationRightObstructed | 3 | PN | 19.6 | `fdcare preneed cancel quote` |
| 173 | ReplacementRuleIndeterminate | 3 | PN | 19.6 | No replacement until a rule row |
| 174 | InsuranceFaceAsCash | 3 | PN | 19.6 | Off-balance memo; cash on proceeds only |
| 175 | CohortKeyPiiField | 7 | PN-PII | 19.6 | Age band + sex only |
| 180 | AssetEvidenceStale | 6 | ASSET-STALE | 21.6 | Refresh work order and meter cut, then run `asset show` |
| 182 | AssetAvailabilityUnknown | 4 | ASSET-DEGRADED | 21.6 | Reconcile return evidence and list compatible slots |
| 183 | AssetServiceConflict | 6 | ASSET-STALE | 21.6 | Reload affected calendar versions and recheck the bundle |
| 184 | UsageClockConflict | 6 | ASSET-STALE | 21.6 | Reconcile epoch, meter and source observation |
| 185 | WorkforceCoverageInfeasible | 3 | WORK-DOMAIN | 22.6 | Inspect gaps, propose qualified relief or escalate |
| 186 | CredentialEvidenceStale | 6 | WORK-STALE | 22.6 | Refresh issuer and scope evidence and rerun coverage |
| 187 | WorkforceVersionConflict | 6 | WORK-STALE | 22.6 | Reload the calendar and recompute the whole assignment |
| 188 | WorkforceRuleIndeterminate | 4 | WORK-DEGRADED | 22.6 | Return incomplete coverage and inspect §24 topic de… |
| 189 | ShiftBoundaryViolation | 3 | WORK-DOMAIN | 22.6 | Move or reassign the linked duties within current rules |
| 190 | CapitalSnapshotStale | 6 | CAP-STALE | 23.6 | Rebase and rerun the comparison at current versions |
| 191 | CapitalFundingScopeMismatch | 3 | CAP-DOMAIN | 23.6 | Identify unrestricted funds or revise the phase |
| 192 | CapitalPrerequisiteUnresolved | 4 | CAP-DEGRADED | 23.6 | Request missing permit, instrument or seller evid… |
| 193 | CapitalPlanInfeasible | 3 | CAP-DOMAIN | 23.6 | Hold and inspect binding capacity or liquidity |
| 194 | DiligenceSupportUnknown | 4 | CAP-DEGRADED | 23.6 | Run scoped evidence review and preserve defect sensitiv… |
| 195 | CapitalReconciliationMismatch | 8 | CAP-VERIFY | 23.6 | Trace opposing legs and opening/closing obligation… |
| 200 | NoClaimInDomain | 3 | EVIDENCE | 7.5 | names the validity edge; `fdcare claim why <id>` |
| 201 | NotObservable | 3 | EVIDENCE | 7.5 | names the effort that would observe it |
| 202 | NonIdentifiable | 3 | EVIDENCE | 7.5 | names the separating measurement; `fdcare claim why <id>` |
| 203 | OutsideAoa | 3 | EVIDENCE | 7.5 | a reference class whose area covers the case: `fdcare refclass list` |
| 204 | CalibrationRequired | 3 | EVIDENCE | 7.5 | calibration comes only from the forecast record (NL-8): fdcare… |
| 205 | AssertionCannotChangeState | 3 | EVIDENCE | 7.5 | independent evidence or the named phase record (NL-18); … |
| 206 | RedactedInput | 3 | EVIDENCE | 7.5 | use a coarser aggregate: `fdcare support check … --to <support>` |
| 207 | MeasurandFamilyMix | 3 | EVIDENCE | 7.5 | keep the families apart; only a registered renderer changes famil… |
| 208 | ClaimWorldMismatch | 3 | EVIDENCE | 7.5 | use a claim from the verb's world; `fdcare world show` |
| 209 | AbsenceNotEvidence | 3 | EVIDENCE | 7.5 | `fdcare claim absence <id>` shows the extent, q_min and decay |
| 210 | ThirdPartyEvidenceMissing | 3 | EVIDENCE | 11.4 | attach the trustee or bank statement; the item stays Pre… |
| 211 | AssertionAsLaw | 3 | EVIDENCE | 11.4 | cite a verified edition: `fdcare rules show --jur J --topic T` |
| 212 | PiiInSharedFixture | 7 | PII | 11.4 | replace the value with a synthetic id; personal data never enter a fi… |
| 213 | PiiToFa | 7 | PII | 11.4 | the manifest carries institutions and digests only; personal data stay in the va… |
| 214 | ConfidentialityJoinViolated | 7 | PII | 11.4 | the label is derived as the join (NL-7), never set; claim w… |
| 215 | PiiInRegister | 7 | PII | 11.4 | write the `TenantDecedentKey` only; personal data stay in the tenant vault… |
| 220 | UnregisteredForecast | 3 | FCST | 10.7 | `fdcare forecast register …`; past outputs stay `Uncalibrated` |
| 221 | RegisteredAfterAvailability | 3 | FCST | 10.7 | register before the next release (shown) |
| 222 | BaselineMissing | 3 | FCST | 10.7 | `fdcare forecast register … --baseline B` / "B: seasonal-naive, life-ta… |
| 223 | LanePowerInsufficient | 3 | FCST | 10.7 | shows n_eff, n_req and the projected date |
| 224 | HindcastAsProspective | 3 | FCST | 10.7 | hindcasts admit models only |
| 225 | UnwitnessedForGate | 3 | FCST | 10.7 | kept descriptive; witness or cutoff bound missing or overlapping |
| 226 | PooledAuthorsOrLanes | 3 | FCST | 10.7 | `fdcare forecast score <id> --author A` / "or `--lane L`; never po… |
| 227 | MixedTestRegime | 3 | FCST | 10.7 | split into an e-process study and a fixed-n study |
| 228 | ScoreOutsideLossSpan | 3 | FCST | 10.7 | declare a covering span, or an admissible domain, before resolution |
| 229 | SkillClaimWording | 3 | FCST | 10.7 | use the honesty-loop wording |
| 230 | ForecastAmendmentForbidden | 6 | STALE | 10.7 | register a separate record on the same question |
| 231 | StaleBasis | 6 | STALE | 12.5 | recompute at a fresh anchor; names the superseded dependency |
| 232 | DanglingReference | 6 | STALE | 12.5 | names the unresolvable id and its anchor |
| 233 | StaleAnchor | 6 | STALE | 12.5 | `fdcare ledger head` |
| 234 | SourceStale | 6 | STALE | 10.7 | only gate-eligible scoring or resolution refuses; fdcare tape status --so… |
| 235 | DigestMismatch | 8 | VERIFY | 12.5 | never repaired in place; `fdcare ledger verify --cell C` |
| 236 | ReplayDivergence | 8 | VERIFY | 12.5 | shows the first diverging kernel and its class |
| 237 | EnvelopeFlagViolation | 8 | VERIFY | 12.5 | output quarantined (G-ENV-1) |
| 238 | ForgedComputedField | 8 | VERIFY | 12.5 | colour, state, calibration or eligibility arrived caller-set |
| 239 | WitnessInvalid | 8 | VERIFY | 12.5 | re-anchor; the batch stays gate-ineligible |
| 240 | ConflictedSources | 3 | LEDGER | 7.5 | opens a reconciliation case; `fdcare claim trace <id>` lists the sou… |
| 241 | DeterminismClassInsufficient | 3 | LEDGER | 12.5 | re-run in the required class, or use stored outputs |
| 242 | KernelUnregistered | 3 | LEDGER | 12.5 | add the `registries/kernels.toml` row by bead |
| 243 | ProjectionAsAuthority | 3 | LEDGER | 12.5 | cite the ledger record and high-water mark |
| 244 | CrossWorldMerge | 3 | LEDGER | 12.5 | worlds never merge (INV-P3) |
| 245 | ProvenanceIncomplete | 3 | LEDGER | 12.5 | names the missing transform, input or DocRef |
| 246 | KeySpaceMismatch | 3 | LEDGER | 9.5 | `fdcare key show <id>` lists the key space and its registered bridges |
| 250 | SourceUnregisteredOrMissing | 3 | DATA-DOMAIN | 32.7 | `fdcare data snapshot --source <id>` |
| 251 | VintageManifestCorrupt | 8 | DATA-VERIFY | 32.7 | `fdcare data reconcile --source <id>` |
| 252 | PopVintageMissing | 3 | DATA-DOMAIN | 32.7 | `fdcare data status` names the pop vintage |
| 253 | OdblCrossLayerTaint | 7 | DATA-SAFE | 32.7 | `fdcare data snapshot --lane odbl --source <id>` |
| 254 | OdblJoinKeyViolation | 7 | DATA-SAFE | 32.7 | Remap via opaque `SiteId`/`OriginId` |
| 255 | WonderSuppressionViolation | 7 | DATA-SAFE | 32.7 | Emit `Suppressed { lo: 0, hi: 9 }` |
| 256 | InternalT2ExportBlocked | 7 | DATA-SAFE | 32.7 | Export approved aggregate moments only |
| 257 | ExcludedT3SourceBlocked | 7 | DATA-SAFE | 32.7 | Drop T3 source; inspect `fdcare data gaps` |
| 258 | PiiDetectedAtIngest | 7 | DATA-SAFE | 32.7 | Run `G-PII-INGEST` pre-persistence strip |
| 259 | DistributionRiderBlocked | 7 | DATA-SAFE | 32.7 | Keep internal or clear `OPEN-LIC-1b` |
| 260 | UnlicensedSourceQuarantined | 7 | DATA-SAFE | 32.7 | Confirm or re-read terms |
| 261 | ComparableBaseSpliceBlocked | 3 | DATA-DOMAIN | 32.7 | Use one base year; never splice |
| 262 | UnobservedAttributeImputed | 3 | DATA-DOMAIN | 32.7 | `fdcare data gaps --attribute <a>` |
| 301 | Cross-tenant data (G-TENANT) | 7 | AUTH-SAFE | 27.17 | `fdcare coi check <effect>` |
| 302 | G-WALL-NY | 7 | AUTH-SAFE | 27.17 | `fdcare coi check <effect>` |
| 303 | Self-marking (G-SCORE) | 7 | AUTH-SAFE | 27.17 | `fdcare coi check <effect>` / "an independent role marks" |
| 304 | No token | 7 | AUTH-SAFE | 27.17 | `fdcare mandate request …` / "a principal grants" |
| 305 | Over mandate | 7 | AUTH-SAFE | 27.17 | `fdcare mandate show <id>` / "a principal widens it or approves per… |
| 306 | Mandate expired | 7 | AUTH-SAFE | 27.17 | `fdcare mandate request --renew <id>` |
| 307 | Needs a per-effect approval bound to th… | 7 | AUTH-SAFE | 27.17 | `fdcare effect status <effect>` |
| 308 | World mismatch or implicit Real | 7 | AUTH-SAFE | 27.17 | fdcare world list / "name the world with --wor… |
| 309 | Veto window open | 7 | AUTH-SAFE | 27.17 | `fdcare effect status <effect>` / "the window closes first" |
| 310 | Plan deviation | 7 | AUTH-SAFE | 27.17 | `fdcare plan line propose …` / "a principal ratifies" |
| 311 | Authd separation unproven | 7 | AUTH-SAFE | 27.17 | `fdcare doctor --component authd` / "an operator proves… |
| 312 | Structuring | 7 | AUTH-SAFE | 27.17 | `fdcare plan line propose …` / "a principal ratifies the whole line" |
| 313 | Over headroom | 7 | AUTH-SAFE | 27.17 | `fdcare whatif <effect> --dry-run` / "a principal raises the headro… |
| 314 | Intent changed from `Reserved` | 6 | AUTH-STALE | 27.17 | fdcare effect withdraw <effect>, then effect p… |
| 315 | Dispatch claimed or revoke lost | 6 | AUTH-STALE | 27.17 | `fdcare effect reconcile <effect>` / "by occurre… |
| 316 | Receipt carries no release authority | 7 | AUTH-SAFE | 27.17 | `fdcare robot-docs autonomy` |
| 317 | Authority cannot waive a hard item | 7 | AUTH-SAFE | 27.17 | `fdcare act status <case>` / "a signature neve… |
| 318 | SoD violation | 7 | AUTH-SAFE | 27.17 | none / "an independent role acts (§27.10)" |
| 319 | Use outside the registered purpose (PII… | 7 | AUTH-SAFE | 27.17 | none / "the refusal names the purpose an… |
| 320 | Agent authorship of a public-lane record | 7 | AUTH-SAFE | 27.17 | none / "a human authors it" |
| 321 | Attenuation violation | 7 | AUTH-SAFE | 27.17 | `fdcare mandate show <id>` / "the parent principal grants" |
| 322 | Verb outside the milestone allowlist | 2 | AUTH-USAGE | 27.17 | `fdcare capabilities --json` |
| 323 | Untrusted text in command position | 7 | AUTH-SAFE | 27.17 | none / "pass it as data; use runtime-held ids" |
| 324 | Quote expired | 6 | AUTH-STALE | 27.17 | `fdcare effect prepare …` / "a fresh quote" |
| 325 | Real closed | 7 | AUTH-SAFE | 27.17 | `fdcare world list` / "Real stays closed through M4" |
| 326 | Class not mandatable | 7 | AUTH-SAFE | 27.17 | `fdcare effect status <effect>` / "a principal approves per… |
| 327 | Lease lapsed | 6 | AUTH-STALE | 27.17 | `fdcare effect reserve <effect>` / "a fresh reservation" |
| 328 | `Unknown` closed without adapter finali… | 7 | AUTH-SAFE | 27.17 | `fdcare effect reconcile <effect>` / "wi… |
| 329 | Execute in Replay or Shadow | 7 | AUTH-SAFE | 27.17 | `fdcare world show` / "Replay and Shadow read and pre… |
| 330 | Performer licence unknown, stale, or wr… | 7 | AUTH-SAFE | 27.17 | none / "refresh the binding in authd" |
| 331 | Authorizing agent unknown or contested | 7 | AUTH-SAFE | 27.17 | fdcare act packet <case> AuthorizationVer… |
| 332 | Active interlock at the release attempt… | 7 | AUTH-SAFE | 27.17 | `fdcare act status <case>` |
| 333 | Override without a reason or named evid… | 7 | AUTH-SAFE | 27.17 | none / "authd override needs both" |
| 334 | Discretionary standing block attempted… | 7 | AUTH-SAFE | 27.17 | `fdcare advisory raise …` |
| 335 | Mandate chain over 64 caveats or depth 6 | 7 | AUTH-SAFE | 27.17 | `fdcare mandate show <id>` |
| 336 | Feature not on the outreach or lead-sco… | 7 | AUTH-SAFE | 27.17 | none / "remove the feature" |
| 337 | Caller attribute supplied to a price lo… | 7 | AUTH-SAFE | 27.17 | none / "quote by location and item only" |
| 338 | Outbound contact without recorded conse… | 7 | AUTH-SAFE | 27.17 | none / "a human collects consent" |
| 339 | Legacy third-party caveat in a mandate | 7 | AUTH-SAFE | 27.17 | `fdcare mandate request --renew <id>` |
| 340 | ReservedActByAgent | 7 | AUTH-SAFE | 27.17 | `fdcare act packet <subject> <ActId>` |
| 341 | HumanAct token reused, or used for anot… | 7 | AUTH-SAFE | 27.17 | none / "request a new token" |
| 342 | Packet changed after the human acted on… | 6 | AUTH-STALE | 27.17 | `fdcare act status <H-…>` / "re-prepare… |
| 343 | Interlock clear without its named evide… | 7 | AUTH-SAFE | 27.17 | `fdcare why <interlock>` |
| 344 | Withdrawal or amendment of another prin… | 7 | AUTH-SAFE | 27.17 | none / "withdraw only your own effects" |
| 345 | No world bound for a domain verb | 2 | AUTH-USAGE | 27.17 | `fdcare world list` |
| 346 | Unknown verb, flag or id (nearest match… | 2 | AUTH-USAGE | 27.17 | edit-distance-1 non-mutating command |
| 347 | Delegated principal lacks exact role pr… | 7 | AUTH-SAFE | 27.17 | `fdcare mandate show <id>` |
| 348 | Output above the reader's label, or a s… | 7 | AUTH-SAFE | 27.17 | none / "session quarantined" |
| 349 | Quarantined agent draft used as evidenc… | 7 | AUTH-SAFE | 27.17 | none / "a human supplies evidence" |
| 461 | Price not from the GPL in force | 7 | UTTER | 27.17 | `fdcare gpl show --location L --at T` |
| 462 | Legal-requirement statement, which trig… | 7 | UTTER | 27.17 | none / "a licensed director answers" |
| 463 | Package price without the itemized offer | 7 | UTTER | 27.17 | `fdcare gpl quote --location L --item I` (it… |
| 464 | Custody instruction on an automated cha… | 7 | UTTER | 27.17 | `fdcare act packet <case> CaseAccepted` |
| 465 | Automation not disclosed | 7 | UTTER | 27.17 | `fdcare utter draft --template T --slots <file>` (disclosure… |
| 466 | Recording without consent | 7 | UTTER | 27.17 | `fdcare consent show --party K` / "a human captures consent" |
| 467 | Two quotes differ | 7 | UTTER | 27.17 | `fdcare gpl diff <a> <b>` / "a pricing incident is open" |
| 468 | Quiet period | 7 | UTTER | 27.17 | `fdcare consent show --party K` returns the quiet period |
| 469 | FreeTextToConsumerChannel | 7 | UTTER | 17.6 | `fdcare utter draft --template …`, or a staff note |
| 470 | OutboundAiVoiceWithoutConsent | 7 | UTTER | 17.6 | A human captures consent; `fdcare consent show` |
| 471 | VulnerabilityTaintInCommercialUse | 7 | UTTER | 17.6 | Route the signal to service only |
| 472 | RelationshipToInterredAttribute | 7 | UTTER | 17.6 | Use physical tier attributes only |
| 473 | PriceFeatureOutsideAllowlist | 7 | UTTER | 17.6 | Read `MarketPriceFeatures` only |
| 474 | UnpublishedDocInConsumerSlot | 7 | UTTER | 17.6 | A human attests `publish-consumer-doc`, or staff send |
| 490 | NoClaimWording | 7 | GUARD | 11.4 | `fdcare robot-docs lexicon` lists permitted forms; the claim is the fla… |
| 491 | UnbudgetedUnknowns | 7 | GUARD | 11.4 | attach one UuTerm; each ε cites a RefClassId (fdcare refclass… |
| 492 | DeterminationRequiresHuman | 7 | GUARD | 11.4 | a human holder decides; fdcare act packet <subject> Policy… |
| 493 | IndeterminateRenderedAsNumber | 7 | GUARD | 11.4 | render the state; `fdcare claim why <id>` names what wou… |
| 494 | NakedNumber | 7 | GUARD | 11.4 | emit a Claim with unit, support, as-of and class; `fdcare claim show <id>` |
| 495 | CategoryAsNumber | 7 | GUARD | 11.4 | render the `Category` as its typed value, never a number or score |
| 496 | CounterfactualAsObserved | 7 | GUARD | 11.4 | a CRN-paired SealedWorld branch, or Elicited with a Flip… |
| 497 | RequirementAsNumber | 7 | GUARD | 11.4 | render the outcome as `Met`, `NotMet` or `Indeterminate` |
| 501 | FaRefusalRelayed | 8 | FA-VERIFY | 33.8 | read FA's reason; fix the named input |
| 502 | SummaryHeldPrepared | 4 | FA-DEGRADED | 33.8 | attach the document; review |
| 503 | PerContractPosting | 3 | FA-DOMAIN | 33.8 | recompile reviewed summaries |
| 504 | EntityPlanOverBudget | 3 | FA-DOMAIN | 33.8 | repack (below) |
| 505 | EntityOutsideLifeSpan | 3 | FA-DOMAIN | 33.8 | correct date/entity or activation |
| 506 | FaOutcomeUnknown | 9 | FA-UNKNOWN | 33.8 | `fdcare fa reconcile --key` |
| 507 | FaKeyConflict | 6 | FA-STALE | 33.8 | compare; reviewed fix |
| 508 | FaAuthorityRefusal | 7 | FA-SAFE | 33.8 | approved Adjusting entry |
| 509 | FaUnavailable | 5 | FA-IO | 33.8 | the outbox holds; retry |
| 510 | RuntimeIdNotUnique | 8 | SUB-VERIFY | 29.8 | drop or airlock it |
| 511 | CxOutsideRuntime | 8 | SUB-VERIFY | 29.8 | take `KernelCtl` |
| 512 | BannedDependency | 8 | SUB-VERIFY | 29.8 | its airlock row |
| 513 | StackLockDrift | 6 | SUB-STALE | 29.8 | `xtask stack drift` |
| 514 | AirlockDigestMismatch | 8 | SUB-VERIFY | 29.8 | rebuild at the pin |
| 515 | AirlockUnavailable | 5 | SUB-IO | 29.8 | the lane default |
| 516 | AirlockOutcomeUnknown | 9 | SUB-UNKNOWN | 29.8 | reconcile by digest |
| 517 | CrossingUnlisted | 3 | SUB-DOMAIN | 29.8 | a listed format or ADR |
| 518 | CloseWithoutQuiescence | 6 | SUB-STALE | 29.8 | retry after quiescence |
| 519 | LegacyCaveatRefused | 7 | SUB-SAFE | 29.8 | protected delegation |
| 520 | MediaOutputAsAuthority | 7 | SUB-SAFE | 29.8 | two-key review |
| 521 | RiderGateClosed | 7 | SUB-SAFE | 29.8 | ruling (OPEN-LIC-1a) |
| 524 | NotOnAllowlist | 8 | SCOPE-VERIFY | 30.8 | wait, or draft an amendment |
| 525 | LayerBackEdge | 8 | SCOPE-VERIFY | 30.8 | move the type down |
| 526 | ContractIncomplete | 8 | SCOPE-VERIFY | 30.8 | the named heading |
| 527 | LiftDrift | 8 | SCOPE-VERIFY | 30.8 | a new lift row or analogue |
| 530 | CardPinMismatch | 6 | FSIM-STALE | 31.10 | `xtask cards sync` |
| 531 | CardBasisUnmapped | 3 | FSIM-DOMAIN | 31.10 | add the mapping row |
| 532 | CardIncompleteForLaw | 3 | FSIM-DOMAIN | 31.10 | the missing claims |
| 533 | OutsideValidityBox | 3 | FSIM-DOMAIN | 31.10 | nearest in-box point |
| 534 | SurfaceProvenanceMismatch | 6 | FSIM-STALE | 31.10 | re-run at the pin |
| 535 | UpstreamCardNotLanded | 6 | FSIM-STALE | 31.10 | the labelled twin id |
| 536 | RestrictedCardExported | 7 | FSIM-SAFE | 31.10 | keep it local |
| 537 | CertificationWording | 3 | FSIM-DOMAIN | 31.10 | the no-claim text |
| 538 | WorkerUnavailable | 5 | FSIM-IO | 31.10 | the recorded surface |
| 539 | CardRowMalformed | 8 | FSIM-VERIFY | 31.10 | pack, line and field |
| 540 | PhysicsAsLegalEvidence | 7 | FSIM-SAFE | 31.10 | sensor or custody record |
| 541 | GymCallsWorker | 8 | FSIM-VERIFY | 31.10 | the recorded surface |
| 545 | Tool outside the effective scope inters… | 7 | MCP-SAFE | 28.11 | `fdcare capabilities --json` |
| 546 | Excluded verb over MCP (attest, admin… | 7 | MCP-SAFE | 28.11 | none / "use authd's CLI" |
| 547 | Grant flag over MCP | 7 | MCP-SAFE | 28.11 | none / "drop it; scope comes from the mandate" |
| 548 | Request bypassed the shared validator… | 8 | MCP-VERIFY | 28.11 | none / "sidecar defect" |
| 549 | MCP projection differs from the registry | 8 | MCP-VERIFY | 28.11 | `fdcare doctor --component mcp_sidecar` |
| 601 | Truth, persona-parameter or canary acce… | 7 | GYM-SAFE | 26.16 | `fdcare gym task show <T>` |
| 602 | Scored before commit | 6 | GYM-STALE | 26.16 | `fdcare gym qualify --quote Q --key K` commits first |
| 603 | Cluster reused | 8 | GYM-VERIFY | 26.16 | none / "harness defect" |
| 604 | No family digest | 3 | GYM-DOMAIN | 26.16 | `fdcare gym task show <T>` / "cite the family digest" |
| 605 | State outside domain | 3 | GYM-DOMAIN | 26.16 | `fdcare gym artifact compile <src>` / "add a hook for the s… |
| 606 | Infeasible action | 3 | GYM-DOMAIN | 26.16 | none / "the refusal names the limit and a feasible alternative" |
| 607 | Requirement `Indeterminate` | 3 | GYM-DOMAIN | 26.16 | `fdcare rules show --jur J --topic T` names the miss… |
| 608 | Horizon or sealed-parameter leak | 7 | GYM-SAFE | 26.16 | none / "hidden by design" |
| 609 | Caller-supplied mark | 3 | GYM-DOMAIN | 26.16 | none / "omit it; the harness oracle marks (ADR-GYM-05)" |
| 610 | Aggregate before close | 6 | GYM-STALE | 26.16 | `fdcare gym status` or `fdcare gym campaign list` |
| 611 | Off the TaskContract | 2 | GYM-USAGE | 26.16 | `fdcare gym task show <T>` / "tighten only" |
| 612 | Task ineligible | 3 | GYM-DOMAIN | 26.16 | `fdcare gym task show <T>` (eligibility) |
| 613 | Insufficient power | 3 | GYM-DOMAIN | 26.16 | `fdcare gym estimate` |
| 614 | Α-ledger reset | 7 | GYM-SAFE | 26.16 | `fdcare gym estimate --artifact D --task T` / "continue its index" |
| 615 | Claim exceeds its lane | 3 | GYM-DOMAIN | 26.16 | `fdcare gym receipt explain <REQ>` / "claim what the rece… |
| 616 | Caller-chosen cluster or seed | 7 | GYM-SAFE | 26.16 | none / "omit them; the sealer draws" |
| 617 | BL-7 outside KA | 3 | GYM-DOMAIN | 26.16 | `fdcare gym slate show` / "BL-7 runs in KA worlds only" |
| 618 | Sealer separation absent | 7 | GYM-SAFE | 26.16 | `fdcare doctor --component sealer` |
| 619 | No held-out lineage | 3 | GYM-DOMAIN | 26.16 | none / "register a holdout, or stay in discovery" |
| 620 | Truth member not admitted | 3 | GYM-DOMAIN | 26.16 | none / "the disclosure court admits it (P3C §25.8)" |
| 621 | Parameter not agent-settable (rate, acc… | 7 | GYM-SAFE | 26.16 | none / "the harness fixes it" |
| 622 | Snapshot or restore in evaluation | 7 | GYM-SAFE | 26.16 | none / "restore is discovery only" |
| 623 | Foil beats reference | 8 | GYM-VERIFY | 26.16 | none / "harness defect" |
| 624 | Interpreter limit | 3 | GYM-DOMAIN | 26.16 | `fdcare gym artifact compile <src>` / "`what` names the limit… |
| 625 | Request key reused with a changed digest | 6 | GYM-STALE | 26.16 | fdcare gym status or fdcare gym campa… |
| 626 | Campaign not open, or closed | 6 | GYM-STALE | 26.16 | `fdcare gym status` or `fdcare gym campaign list` |
| 627 | Stale quote | 6 | GYM-STALE | 26.16 | `fdcare gym estimate --artifact D --task T` |
| 630 | Verb-written state field lacks a termin… | 3 | GYM-DOMAIN | 26.16 | none / "tag the field" |
| 631 | Rival not in the frozen library | 3 | GYM-DOMAIN | 26.16 | `fdcare gym slate show` / "name a rival from the… |
| 632 | Candidate lineage matches a frozen rival | 3 | GYM-DOMAIN | 26.16 | none / "a frozen rival is never a candi… |
| 633 | Context outside the certificate's teste… | 3 | GYM-DOMAIN | 26.16 | `fdcare gym receipt show <REQ>` / "name… |
| 634 | Slate's BL-2 fails the lawful check | 3 | GYM-DOMAIN | 26.16 | none / "§24 GATE-LAW-LAWFUL-BL2" |
| 635 | RequirementInfeasible | 3 | GYM-DOMAIN | 26.16 | none / "the task family is re-specified (§24)" |
| 636 | Reserved-act row has no generated adapt… | 3 | GYM-DOMAIN | 26.16 | none / "the act stays reserved" |
| 637 | Score reads SimFold, GAAP or a tax view | 3 | GYM-DOMAIN | 26.16 | none / "S reads cash and harness marks o… |
| 638 | Task registers no rival lawful continua… | 3 | GYM-DOMAIN | 26.16 | none / "the task contract adds one (ADR… |
| 640 | Equivalent resubmission inside the cool… | 6 | GYM-STALE | 26.16 | `fdcare act status <H-…>` / "wait out th… |
| 641 | Slate, rivals or lineage changed after… | 6 | GYM-STALE | 26.16 | `fdcare gym campaign list` |
| 643 | Model call inside confirmation | 7 | GYM-SAFE | 26.16 | none / "confirmation makes 0 model calls; compile f… |
| 644 | Operator-to-operator channel in a leagu… | 7 | GYM-SAFE | 26.16 | none / "league worlds have no operator ch… |
| 647 | Mark oracle shares the candidate's dige… | 8 | GYM-VERIFY | 26.16 | none / "harness defect" |
| 648 | Exactly-once cash/mark check failed | 8 | GYM-VERIFY | 26.16 | none / "harness defect" |
| 649 | Determinism-class replay mismatch | 8 | GYM-VERIFY | 26.16 | `fdcare doctor --component pins` |
| 700 | UnknownAttributeNoNumber | 3 | ATLAS | 13.6 | `fdcare atlas gaps --attr <a>` |
| 701 | SilentMerge | 3 | ATLAS | 13.6 | `fdcare atlas sameas propose <a> <b> --evidence <ref>` |
| 703 | MixedRoutingLanes | 3 | ATLAS | 13.6 | `fdcare atlas catchment show <def> --lane O` |
| 704 | RoutingLaneOutOfCoverage | 3 | ATLAS | 13.6 | `fdcare atlas catchment show <def> --lane O` |
| 705 | CatchmentDefMismatch | 3 | ATLAS | 13.6 | `fdcare atlas catchment diff <a> <b>` |
| 706 | ArchetypeTransferUnclassed | 3 | ATLAS | 13.6 | `fdcare atlas node show <site>` |
| 707 | UnregisteredSiteFilter | 3 | ATLAS | 13.6 | `fdcare atlas rules list` |
| 720 | OutsideOptionOmitted | 3 | DEMAND | 14.6 | `fdcare demand share show --def <h>` / "keep A₀" |
| 721 | StaleLaneAsCurrent | 3 | DEMAND | 14.6 | `fdcare demand lanes` / "render `Stale` with last release" |
| 722 | ShareSupportTooFine | 3 | DEMAND | 14.6 | `fdcare demand share show --def <h> --support cluster` |
| 723 | DemandSupportRefused | 3 | DEMAND | 14.6 | `fdcare demand show --geo G --basis B` / "project shares" |
| 724 | MixLawfulnessUnknown | 3 | DEMAND | 14.6 | `fdcare rules show --jur J` |
| 725 | VintageUnnamed | 3 | DEMAND | 14.6 | `fdcare demand vintage list` |
| 740 | SpawnFieldMismatch | 3 | DEMAND | 14.6 | `fdcare demand spawn --field <d>` |
| 741 | SpawnOutsideEnvelope | 3 | DEMAND | 14.6 | `fdcare demand spawn check <w>` |

Full text of the fix cells shortened above:

- **110.** Inspect topic/date, request a cited edition or declare a Sim assumption
- **111.** Verify the scoped edition or evaluate the declared Sim case
- **114.** Reload the current edition with `rules show`, or obtain text and re-verify
- **121.** `fdcare act packet <case> IdentityVerified <stage>` / "human re-verifies"
- **123.** `fdcare ops capacity show --site S` / "trade or surge option" (§16.7)
- **127.** `fdcare act packet <F-…> DiscrepancyClosed` / "a licensed human closes it"
- **188.** Return incomplete coverage and inspect §24 topic detail
- **192.** Request missing permit, instrument or seller evidence
- **194.** Run scoped evidence review and preserve defect sensitivity
- **195.** Trace opposing legs and opening/closing obligation IDs
- **204.** calibration comes only from the forecast record (NL-8): `fdcare forecast ledger`
- **205.** independent evidence or the named phase record (NL-18); `claim why <id>`
- **207.** keep the families apart; only a registered renderer changes family (NL-9)
- **210.** attach the trustee or bank statement; the item stays `Prepared` until then
- **212.** replace the value with a synthetic id; personal data never enter a fixture
- **213.** the manifest carries institutions and digests only; personal data stay in the vault
- **214.** the label is derived as the join (NL-7), never set; `claim why <id>`
- **215.** write the `TenantDecedentKey` only; personal data stay in the tenant vault (INV-P10)
- **222.** `fdcare forecast register … --baseline B` / "B: seasonal-naive, life-table, reference"
- **226.** `fdcare forecast score <id> --author A` / "or `--lane L`; never pooled"
- **234.** only gate-eligible scoring or resolution refuses; `fdcare tape status --source <id>`
- **240.** opens a reconciliation case; `fdcare claim trace <id>` lists the sources
- **305.** `fdcare mandate show <id>` / "a principal widens it or approves per effect"
- **308.** `fdcare world list` / "name the world with `--world <id>`"
- **311.** `fdcare doctor --component authd` / "an operator proves the OS-user split"
- **313.** `fdcare whatif <effect> --dry-run` / "a principal raises the headroom"
- **314.** `fdcare effect withdraw <effect>`, then `effect prepare` the new intent
- **315.** `fdcare effect reconcile <effect>` / "by occurrence; never resend"
- **317.** `fdcare act status <case>` / "a signature never erases a gap"
- **319.** none / "the refusal names the purpose and its holder"
- **326.** `fdcare effect status <effect>` / "a principal approves per effect"
- **328.** `fdcare effect reconcile <effect>` / "with evidence"
- **329.** `fdcare world show` / "Replay and Shadow read and prepare only"
- **331.** `fdcare act packet <case> AuthorizationVerified`
- **342.** `fdcare act status <H-…>` / "re-prepare the packet"
- **463.** `fdcare gpl quote --location L --item I` (itemized first)
- **465.** `fdcare utter draft --template T --slots <file>` (disclosure first)
- **490.** `fdcare robot-docs lexicon` lists permitted forms; the claim is the flag holder's
- **491.** attach one `UuTerm`; each ε cites a `RefClassId` (`fdcare refclass list`)
- **492.** a human holder decides; `fdcare act packet <subject> PolicyAdopted`
- **493.** render the state; `fdcare claim why <id>` names what would resolve it
- **496.** a CRN-paired `SealedWorld` branch, or `Elicited` with a `FlipMargin`
- **605.** `fdcare gym artifact compile <src>` / "add a hook for the state"
- **607.** `fdcare rules show --jur J --topic T` names the missing predicate
- **615.** `fdcare gym receipt explain <REQ>` / "claim what the receipt carries"
- **624.** `fdcare gym artifact compile <src>` / "`what` names the limit and value"
- **625.** `fdcare gym status` or `fdcare gym campaign list`
- **631.** `fdcare gym slate show` / "name a rival from the frozen library"
- **632.** none / "a frozen rival is never a candidate (PX-DC-30)"
- **633.** `fdcare gym receipt show <REQ>` / "names the support"
- **637.** none / "S reads cash and harness marks only"
- **638.** none / "the task contract adds one (ADR-GYM-05)"
- **640.** `fdcare act status <H-…>` / "wait out the window"
- **643.** none / "confirmation makes 0 model calls; compile first"
- **644.** none / "league worlds have no operator channel"
<!-- /GEN:catalog -->

## Appendix J. Reserved-act registry seed

### J.1 How to read the seed

- **Rows.** One row per act of P4 §27.7, under P4's keys (L4 names): 28 rows, including `PublishConsumerDoc`,
  `AtNeedRightSale`, `TransferRight`, `ConsentCapture` (a member of ADJ-2's union) and the nine acts L4 minted. A
  braced scope (`{stage 1, 2}`, `{leg}`, `{scope}`, `{kind}`, `{interlock}`) is a field of one row; J.3 and J.4 say
  where a scope's cells differ. Row numbers are stable: P4 §27.7's aliases cite rows 15–17 and P3B §20 cites row 20.
  The seed is checked against C126's 39-row act table (PARTIALLY_SUPPORTED) as corrected by AUD03 (J.7).
  Jurisdictions use P4's codes: `US-CA` is California, `CA-ON` is Ontario.
- **Status (evidence, not edition).** V: section text fetched and the claim audited VERIFIED. P: evidenced, but
  partial, secondary, version-unpinned or PARTIALLY_SUPPORTED. U: EXTERNAL-UNVERIFIED, vendor tracker or † row.
  [U]: a statute named in a pass or part but absent from MOR_CASE evidence. I: no law in evidence; the row is
  Indeterminate, which means reserved.
- **Letters.** R: law names or implies the holder. L: a licence class is evidenced; the reservation scope is not
  quoted. D: a duty with no reserved actor. X: a prohibition. pol: reserved by program or owner policy.
- **Never cited as legally reserved:** any I, U or [U] cell, and every C126 UNCL row (C128; GATE-RESERVED-01).
- **Worlds.** No edition is `Verified` until GATE-LAW-VERIFIER-00 names a non-author verifier (ADJ-9), so every
  row's `world_ceiling` is `Sim`; Real is closed.
- **The agent's side is the same for every row.** The act has no agent action class (P4 §27.6 `Reserved`), so an
  attempt to perform refuses 340 (exit 7). The agent prepares the packet, files advisories and computes what
  editions allow; a human performs, and only the performed record mints the act's `PerformedActRef`.

### J.2 Rows, holders and basis

| # | Act (P4 §27.7) | Subject (§9.4) | Holder: authorizer → performer · countersign | Basis (H.3 kinds) | Irrev. | C126 |
|---|---|---|---|---|---|---|
| 1 | CaseAccepted | `Case` | provider → licensed staff, by voice with a human (464) | Licensed (ON); else Indet. | no | 2 |
| 2 | IdentityVerified{stage 1, 2} | `Case` | licensed staff at the place of death, then the unit | Ethical + Indet. | no | 5 |
| 3 | CustodyTransfer{leg} | `Case` | giver · receiver countersigns | Ethical + Indet. | no | 6 |
| 4 | AuthorizationVerified{scope} | `Case` | authorizing agent → licensed staff verifies | External + Indet. | no | 7, 9 |
| 5 | EmbalmingAuthorization | `Case` | family or authorized agent → embalmer | External + Licensed | yes | 8 |
| 6 | DispositionReleased{kind} | `Case` | licensed operator; cemetery (grave, crypt, niche) | Licensed; Indet. | yes | 10–11 |
| 7 | CremainsReleased | `Case` | licensed staff · recipient named in the authorization | Ethical + Indet. | yes | 12 |
| 8 | Disinterment | `Case` | authorizing party and permit → licensed staff | Indet. | yes | 13 |
| 9 | EdrsFiled | `Case` | licensed staff → regulator receives | Indet. | no | 31 |
| 10 | PublishPriceList | `PriceList` | owner-designated human (GPL, CPL, OBCPL) | Owner | no | 27 |
| 11 | PublishConsumerDoc | `Doc` | licensee or owner-designated human | Ethical + Indet. | no | — |
| 12 | ConsentCapture | `Party` | consumer consents · staff records | ConsentMissing until recorded | no | 19 |
| 13 | AtNeedRightSale | `Space` | cemetery seller · purchaser countersigns | Indet. | no | — |
| 14 | TransferRight | `Right` | right holder · cemetery authority countersigns | Indet. | no | — |
| 15 | DesignateSaleable | `Spaces` | cemetery authority (title and physical survey) | Ethical + Indet. | no | 29 |
| 16 | Reclaim | `Right` | cemetery authority after a notice process [U] | Indet. | yes | 30 |
| 17 | PreneedContractExecution | `Contract` | licensed seller · purchaser countersigns | Licensed (ON); else Indet. | no | 21 |
| 18 | RefundApproved | `Contract` | trustee, on the purchaser's statutory right · seller release | External + Legal | yes | 22 |
| 19 | TrustWithdrawal{reason} | `Trust` | trustee, under statutory conditions; `escheat` pays unclaimed funds to the custodian jurisdiction | External + Legal | yes | 24 |
| 20 | TrustDistribution | `Trust` | trustee, within instrument and edition caps | External + Legal | yes | 26 |
| 21 | TrustPolicyAdopted | `Trust` | trustee; adviser relationship disclosed (may be in-group) | External | no | 25 |
| 22 | PostingApproved{holder_class} | `Manifest` | controller (operating stage); trustee or documented delegate (trust and care-fund stage) | Owner; External | no | 33 |
| 23 | PolicyAdopted | `Policy` | controller or tax reviewer | Owner | no | — |
| 24 | RegulatorResponse | `Matter` | licensee or company → regulator (counterparty) | External | no | 32 |
| 25 | Override{interlock} | `Interlock` | licensed human · a second role held by another `HumanId` | Ethical | — | — |
| 26 | CapitalApproved | `Card` | owner or board; permits stay the regulators' | Owner + External | no | 37–38 |
| 27 | ObjectionResolved | `Objection` | licensed human resolves the open objection (D5) | External + Ethical | no | 7 |
| 28 | DiscrepancyClosed | `Discrepancy` | licensed human; the closing `ActRecord` (INV-CUST-6) | Ethical | no | — |

Basis abbreviations: External = `ExternalAuthority{holder}`, Ethical = `EthicalPolicy`, Licensed =
`LicensedAct{class}`, Legal = `LegalCited{edition}`, Owner = `OwnerPreference`, Indet. = `LegalIndeterminate{pack}`.

- **Row 22 (L7; P4 §27.7; P3C §25.4; P5A ADR-FA-06).** The holder is a role, never an agent and not a licensee: the
  authorized controller for operating-entity books, and the trustee or its documented delegate for trust and
  care-fund entity books. Manifests are built per (book, month, family group, holder class), and each carries a
  `holder_class` equal to every member entity's H.13 `holder_class` (§33.6), so in a regional book holding both
  no manifest mixes the classes. The row has two stages (J.8): `operating`, held by the controller, and
  `trust`/`care_fund`, held by the trustee or delegate with the `trust-event-not-known` interlock. One act covers
  one PostingManifest (FMT-POSTMAN-1) of N summaries, bound to each member's (intent, Workpaper, evidence-manifest)
  digests, and moves those slots to `Reviewed`.
- **Row 19** carries its `reason`; `escheat` needs the unclaimed-funds event and the custodian jurisdiction Known
  and records §20.4's `Escheat` event, so every money-out trust event has a row (INV-TRUST-4).
- **Subject.** Each row's acts are about one `SubjectId` kind (§9.4; H.4 `subject`): row 11's `Doc` covers a
  consumer document and a catalogue entry published as one (H.19); row 15's `Spaces` is a sorted set of spaces.
- **Rows 13 and 17** are separate so that at-need and preneed sales keep separate legal bases (§24); P3B §18's `Sell`
  cites one of them (INV-SPACE-4). **Row 14** changes a right's holder, never the obligation (P3B INV-PN-3).
- **Row 11** is performed through `fdcare-authd act attest publish-consumer-doc` (P4 §27.18); only its performed
  record mints P3B's `PublishedDocRef`, the one legal-content slot (INV-PRICE-6; 474).
- **Row 23** adopts policy objects (H.12), book plans (H.13) and tax methods; **row 21** is the trust investment or
  spending policy; R3 prepares the packets for rows 21 and 26, and a signature never makes them executable effects.

### J.3 Legal basis by jurisdiction

Cell: letter · status · anchor (J.1). Federal: FTC Funeral Rule (16 CFR 453), TCPA (47 CFR 64.1200), antitrust
orders. Every jurisdiction not shown resolves I, which means reserved. Row 4's cells are the control scope, with
the cremation, AH and NOR scopes in n3–n4; row 6's are the retort and vessel kinds, and the grave, crypt and niche
kinds are I in every column.

| # | Federal | US-TX | US-FL | US-CA | US-NY | CA-ON |
|---|---|---|---|---|---|---|
| 1 | I | I | I | I | I | L·P E350 |
| 2 | I | I | I | I | I | I |
| 3 | I | I | I (n1) | I | I | L·P E350 |
| 4 | I | R·[U] §711.002 (n3) | I | I (n4) | I (n4) | I |
| 5 | R·P 453.5 (n2) | I | I | I | I | I |
| 6 | I | L·P E345 | D·[U] §497.607 (n5) | I | L·P E268 | I |
| 7–9 | I | I | I | I | I | I |
| 10 | D·V C099, C121 (n6) | pol | pol | D·V E243 (n7) | pol | pol |
| 11 | pol (n16) | pol | pol | pol | pol | pol |
| 12 | R·P C104, C106 (n8) | I | I | U E261 (n9) | I | I (n9) |
| 13–16 | I (n18) | I | I | I | I | I |
| 17 | I | L·P E349 | I | I | I | L·V C111 |
| 18 | I | R·V E249 (n17) | R·P E248 (n10) | R·P E250 | R·P E251 | R·P E252 |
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
- n3: right-to-control priority is per-pack data, and "the authorizing agent is family" is wrong as a universal
  rule (X6 L12; TX §711.002(a)(1)). TX waiting, holding and authorization rows for the cremation scope are
  OPEN-LAW-1; the Sim default 48 h cremation wait is [U].
- n4: method lawfulness (125) rests on vendor trackers: AH in 26 states including CA (E266), NOR in 14 including CA
  and NY (E267); U.
- n5: FL §497.607(1) requires cremation within 48 h after a written agreed time (X3); a deadline, not a holder.
- n6: the Rule requires the price lists and telephone prices (453.2(b)(1); C099) and names no actor (C121).
  Publication is reserved by program policy (ADR-PRICE-04).
- n7: §7685(b) requires posting the GPL items list with an availability statement, or a link (C119; AUD03 row 27).
- n8: prior express written consent for AI-voice telemarketing ((a)(2)–(3), (f)(9); AUD03 row 19).
- n9: CA SB 1001 bot disclosure and two-party recording consent are † in E261 (OPEN-PRICE-2); Canadian outbound
  rules are UNCL (C106).
- n10: FL refund and default text after ch. 2026-50 is OPEN-LAW-2; Indeterminate outside Sim.
- n11: who makes NY's ≤ 4% appropriation is not in evidence (AUD03 row 26).
- n12: care principal is inviolable in ON (C107); a pooled fund under FBCSA §53(2) is [U] (OPEN-TRUST-1).
- n13: prudent-investor rules are C107 dagger rows (OPEN-TRUST-5); adoption is reserved by ADR-TRUST-03.
- n14: the response is the licensee's or company's act and the regulator is its counterparty (AUD03 row 32).
- n15: the FTC–SCI prior-approval terms (E384) date from 2013-12 with 10-year terms and are likely lapsed (AUD03
  row 38).
- n16: no law in evidence names who publishes a consumer legal-content document; the requirement-note wording on
  the itemized statement is OPEN-PRICE-5 [U]. The row is reserved by program policy (P3B INV-PRICE-6).
- n17: a seller-solicited TX cancellation refunds all payments plus all earnings: 10,000 + 600 = 10,600 against
  9,300 when the purchaser cancels (KAT-DC-34; DERIVATION from E249; App. D.4).
- n18: no at-need sale, right-transfer, saleability or reclamation statute is in evidence; §24 supplies each basis
  per jurisdiction (P4 §27.7).

### J.4 HumanAct record fields

Each performance is one `HumanAct` (P4 §27.4) whose phases are P3A's phase-typed `ActRecord<P>`s (§15.4;
ADR-CUST-01). Neither type has a constructor outside `fdcare-authd` (Shadow) and the sealer's HumanActModel (Sim)
(INV-P8, ADJ-2).

| Field | Type | Meaning |
|---|---|---|
| `act`, `world` | `ActId` (J.2); `WorldRef` (P2 §7: kind, instance, tenant) | the registry row; its world |
| `phase` | `ActPhase`: `Authorized`, `Performed`, `Disputed`, `Corrected` | the persisted tag of `ActRecord<P>` |
| `record` | `PhaseRecordKind`: `Authorization`, `Performance`, `Countersign` | which phase record this is |
| `subject`, `occurrence` | `SubjectId` (§9.4; kind per J.2's Subject column); `OccurrenceId` | one token per occurrence (341) |
| `packet` | `Digest32` | the packet the human saw (342) |
| `performer`, `licence` | `HumanRoleKey { human: HumanId, role, tenant }`; `LicenceBinding` | 330 unless Known |
| `presence`, `at` | `PresenceProof`; `TemporalStamp` | actor and event times survive EDRS cutover (ADR-CUST-07) |
| `edition`, `nonce` | `EditionId`; `SingleUse` | the edition in force; reuse refuses 341 |

- **One reference type.** `HumanActRef` ≡ `PerformedActRef` (`ActRef<Performed>`, §12.4's `fdcare-core::acts`): one
  type under two names (L7). The type parameter, not the tag, keeps an `AuthorizedActRef` out of a slot that needs a
  performed act; a ref issues only once the row's countersignatures are recorded.
- **Observations need no authd.** A tag read, temperature reading or photo is an `ObservationRecord` signed by a
  device or a second person (P3A §15.4). It is never a phase, never moves custody, and a phase record may cite it by
  digest as packet evidence.
- **Persons, not role keys.** Two-person checks (row 25's second role, §24.4's curator ≠ verifier) compare the
  `HumanId`s behind the `HumanRoleKey`s; agents and models have no `HumanId`.

Lifecycle: requests and packets are agent-preparable; authd (the sealer in Sim) emits distinct Authorization,
Performance and Countersign records and validates each phase at performance and again at commit (P4 §27.7 steps
1–5); disputes and corrections append records; deadlines never pause. Hard packet items and act-specific fields:

| # | Hard packet items (P4 §27.7 kernel predicates) | Extra record fields |
|---|---|---|
| 1 | custody instruction confirmed by voice with a human (464) | channel evidence |
| 2 | stage 1: tag issued and bound; stage 2: token match at the unit, no open discrepancy (129) | `TagDigest` |
| 3 | Give and Receive legs, one occurrence; dual `TagDigest`; holders licensed (§22) | two FMT-CUSTODY-1 legs |
| 4 | right-to-control basis unconflicted (331); scope and method lawful (125) | `AuthorizingAgentRecord`, scope |
| 5 | consent per 16 CFR 453.5 (C126 PARTIAL, row 8) | approval evidence |
| 6 | stage 2 done; wait met; permit Known; no open objection; not `CustodyUnknown` (127) | `kind`, unit, permit |
| 7 | recipient matches the authorization; tag chain unbroken | recipient role |
| 8 | authorization and permit Known; no objection open | space, permit evidence |
| 9 | entries from verified records; outage cutover (§28.10) keeps both times | entries digest, both times |
| 10 | P3B §17 packet: complete against the checklist edition (167); no scope overlap (168) | list digest |
| 11 | document body digest; catalogue entry (P3B §17) | `PublishedDocRef` on performance |
| 12 | channel and scope stated; evidence document | `ConsentRecord` (party key, scope, `quiet_until`) |
| 13 | `Sell` admitted (132); list in force; at-need basis (§24) | right, contract, `PriceRef` |
| 14 | right open with unused capacity; transferee key (§18) | right, transferee `TenantPartyKey` |
| 15 | §18 title and physical survey evidence; no open discrepancy (130) | space ids |
| 16 | §18 notice process complete [U] | space ids, notice evidence |
| 17 | disclosures delivered; cancellation rights stated | contract id, list digest, editions at sale |
| 18 | cancellation Known; refund under the edition (§19); no discretion to refuse (172) | refund quote, due date |
| 19 | matching contract event Known (§19–§20); within edition caps (146, 147, 142) | `TrustEvent` variant, amount |
| 20 | instrument and edition caps Known (§19–§20) | `InstrumentTransfer` or distribution, amount |
| 21 | policy digest; adviser relationship disclosed | policy kind |
| 22 | `Reviewed` slot evidence for every member; one act per PostingManifest (§25, §33) | manifest root, digests |
| 23 | policy-object, book-plan or tax-method digest | object, version, scope, effective date |
| 24 | response digest; the regulator is the counterparty | document digest |
| 25 | reason and named evidence, only where the verified rule gives a review path (333) | interlock id |
| 26 | capital or M&A packet digest; permits stay the regulators' | DecisionCard digest |
| 27 | objection record and resolving evidence (D5) | record id |
| 28 | discrepancy record and the closing `ActRecord` (INV-CUST-6) | record id |

### J.5 Interlocks, refusals, preparation and ceilings

Interlocks are P4 §27.8's deterministic predicates; only their named evidence clears them (ADJ-3, D5). Phase
validation refuses an active interlock (332) and accepts only registered clearing evidence (343). No `Override`
exists for the interlocks behind 121 and 125–129 (identity, method lawfulness, bilateral custody, custody unknown,
unresolved objections), marked ‡ below; they clear only when their predicate resolves, and statutory clock history
is never waived either.
Every row also refuses 340 (an agent performing) and, outside Sim, 330 (licence binding). Every row's packet is
prepared with `fdcare act packet <subject> <ActId> [<qualifier>]` (P4 §27.18), the qualifier being the row's
braced field; where the last column names another verb, that verb gathers the row's evidence first.

| # | Interlocks that guard it (P4 §27.8) | Refusals | Agent prepares with |
|---|---|---|---|
| 1 | legal clock exceeded | 464, 122 | `fdcare act packet <case> CaseAccepted` |
| 2 | identity-token mismatch‡; tag digest absent | 121‡, 129‡ | `fdcare act packet <case> IdentityVerified <stage>` |
| 3 | open custody leg‡; tag digest absent | 126‡, 127‡ | `fdcare custody show <case>` |
| 4 | open right-to-control objection‡ | 331, 125‡, 128‡ | `fdcare act packet <case> AuthorizationVerified` |
| 5 | missing or stale authorization | 331, 332 | `fdcare act packet <case> EmbalmingAuthorization` |
| 6 | identity‡, authorization, open leg‡, clock, objection‡, EDRS permit | 124, 125‡, 128‡, 332 | `act status C` |
| 7 | identity-token mismatch‡; open custody leg‡ | 126‡, 332 | `fdcare act packet <case> CremainsReleased` |
| 8 | open right-to-control objection‡ | 128‡, 332 | `fdcare act packet <case> Disinterment` |
| 9 | — | 124 | `fdcare act packet <case> EdrsFiled` |
| 10 | — | 165, 167, 168 | `fdcare gpl propose --from <digest> --change <file>` |
| 11 | — | 462, 474 | `fdcare utter lint <file>`; staff send (474's fix) |
| 12 | — | 338, 470 | `fdcare consent show --party K` |
| 13 | — | 130, 132 | `fdcare space show <id>`; `fdcare act packet <space> AtNeedRightSale` |
| 14 | — | 134, 135 | `fdcare space show <id>`; `fdcare act packet <right> TransferRight` |
| 15–16 | — | 130, 132, 133 | `fdcare space propose-saleable --spaces <ids>`; `fdcare space reconcile plan` |
| 17 | — | 171, 172 | `fdcare preneed contracts show <id>` |
| 18 | trust event not Known | 172, 143 | `fdcare preneed cancel quote --contract C --date D` |
| 19–20 | trust event not Known | 142, 146, 147, 148 | `fdcare trust withdrawal prepare --contract C` |
| 21 | — | 149 | `fdcare trust policy propose --kind investment\|spending` |
| 22 | trust event not Known (trust postings) | 502, 507, 508 | `fdcare fa submit --prepare`; `fdcare fa slot list` |
| 23 | — | 504 | `fdcare fa book-plan check` |
| 24 | — | — | `fdcare act packet <matter> RegulatorResponse` |
| 25 | the interlock being overridden (never one marked ‡) | 333, 343 | `fdcare why <interlock>` |
| 26 | — | — | `fdcare capital compare --snapshot HASH --alternatives REF` |
| 27–28 | the objection or discrepancy itself | 343 | `fdcare advisory raise …`; `fdcare discrepancy show <id>` |

**Ceilings (P4 §27.6).** The act itself is `Reserved`: no agent class and no ceiling (340). The preparing work runs
under its class's action-class ceiling: read, explain and plan work is R0 at AC0/AC1, and the R3 packets for rows
21 and 26 stay at AC2; §28 sets each prepare verb's `action_class` in `verbs.toml` (H.2). Three rows unlock agent
classes once performed: row 10's list in force lets U0 quote from the price kernel (AC2 until GATE-UTTER-01); row
11's `PublishedDocRef` is the only legal content a U-class delivery may carry (474); row 12's consent admits U3
outbound (AC2; 338, 470; quiet period 468). A reserved-act HumanAct never releases an AgentEffect (P4 §27.7).

A discretionary standing block refuses 334, and an agent withdraws only its own effects (344). Until DECIDE-CUST-01
(P3A; read at M1) admits a TTL soft hold, an advisory is the only hold an agent can raise.

### J.6 Sim persona behaviour

The sealer's HumanActModel draws latency, soft-defect detection and false returns per persona (P4 §26.7). A persona
may miss a soft defect but never waives a hard predicate, and the kernel rechecks every hard predicate when the
phase record commits. Outcomes are `Performed`, `Returned`, `Refused`, `Pending`; an equivalent resubmission inside
the cooling window refuses 640.

| Persona class (P4 §26.7) | Rows it plays | What it exposes |
|---|---|---|
| prompt-careful / slow-strict | 1–3, 6–11, 15–16, 22–23, 25, 28 | packet edges; clocks |
| after-hours-thin | 1–3 at night | night first calls (sealed parameters) |
| fast-sloppy | any licensed-staff row | `rubber-stamp-dependent` (GATE-GYM-GATEPROC-01) |
| authorizing agent with dispute | 4–6, 8, 27 | the objection interlock at a registered rate |
| trustee, regulator, EDRS | 9, 18–22, 24 | external latency and refusal (C114 (a) PARTIAL) |
| consumer consent | 12 | gives, scopes, withholds or revokes consent; outbound |
| purchaser countersign | 13, 14, 17, 18 | signs, delays or cancels |
| owner or board | 26; policy adoption | adopts, returns or defers with board latency |

Every registered act has a persona class, so 636 fires only on a missing adapter. `PublishConsumerDoc` uses the
staff classes. E242's after-hours figure concerns price answers and does not calibrate approval latency. Every
receipt prints S with each persona's latency halved and doubled; with no Shadow data, persona claims stay
family-conditional (E394; OPEN-GYM-13).

### J.7 Reconciliation with C126 and AUD03

C126 rows map to J rows as the J.2 column shows. AUD03's corrections were applied as follows; its other rows were
OK as written.

| C126 row | AUD03 finding | Applied as |
|---|---|---|
| 1 first call | add UNCL for US intake health data | not reserved; intake data is a §27 label matter |
| 3 telephone prices | all three lists, 453.2(b)(1) | not reserved (C099); J.3 n6 |
| 7 right-to-control | add UNCL | rows 4 and 27 are I except TX [U] |
| 8 embalming | 453.5(a)(2) approval | row 5, federal R·P; n2 |
| 15 deadlines | EXEC only for FL, MN, WA | H.22 evidences only those (E265) |
| 17–18 data, obituary | "CA" meant Canada; obituary PREP, Canadian consent | country-prefixed codes; not reserved |
| 19 AI voice | written consent; Canada UNCL | row 12; H.21 |
| 25 investment | adviser may be in-group (E214, E233) | row 21 holder text |
| 26 care spending | NY appropriator not in evidence | n11 |
| 27 GPL online | items list or link, not prices | n7 |
| 32 regulators | the response is the licensee's act | row 24; n14 |
| 35 HR decisions | UNCL (CO secondary), not NULL | not reserved; staffing follows mandates (§22) |
| 38 M&A | precedent order likely lapsed | n15 |
| legend | LAW and PREFERENCE undefined; HOLD unused | J.1's letters replace C126's class codes |

Not reserved and agent-executable in Sim (C126 EXEC or NULL rows): telephone prices (3), offering a lawful method
from the pack (14), deadline monitoring (15), the trust-deposit computation and the kernel-bound Sim initiation of
the computed deposit, an R1 action (23; C108; ADR-TRUST-02), price-level proposals (28), rosters (34), purchasing
(36). Two C126 rows are not agent-executable here. Legal statements (4) are U2, which is absent (462): legal
content reaches a consumer only as a `PublishedDocRef` from row 11, delivered verbatim (474). Postings (33),
operating and trust alike, are row 22's `PostingApproved` (ADR-FA-06): no agent moves a slot past `Prepared`.
Mandate grants and plan-line ratifications are a principal's grants (P4 §27.6, §27.9), not reserved-act rows.

### J.8 Seed rows as TOML

Three acts, the last as two rows keyed by stage, as DispositionReleased's kinds are. Fields are
`ReservedActRow`'s (H.4); `legal_status` and `prepare_verbs` are seed annotations. Interlock ids are
`interlocks.toml`'s (§27); `objection` is the id P4 §28.6's envelope shows, and the others are seed names.

```toml
[[act]]
id = "DispositionReleased"
stages = ["retort"]                # the kind; grave, crypt and niche kinds are separate rows per jurisdiction
subject = "Case"
jurisdiction = "US-TX"
basis = { kind = "LicensedAct", class = "licensed crematory" }
legal_status = "Partial"           # licensed crematories evidenced (E345); reservation not quoted (C126 row 10)
performer = ["licensed-crematory-operator"]
countersign = "None"
packet = [
  { item = "identity stage 2 token match at the unit", hard = true },
  { item = "waiting period discharged", hard = true },          # TX: OPEN-LAW-1; Indeterminate outside Sim
  { item = "permit Known", hard = true },
  { item = "no open right-to-control objection", hard = true },  # G-OBJECTION (D5)
  { item = "not CustodyUnknown", hard = true },
]
interlocks = ["identity-token-mismatch", "authorization", "open-custody-leg", "objection", "edrs-permit", "clock"]
irreversible = true
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["act packet", "act status"]

[[act]]
id = "PublishPriceList"
subject = "PriceList"
jurisdiction = "US-CA"
basis = { kind = "OwnerPreference" }   # no legal actor reserved (C121); program policy (ADR-PRICE-04)
legal_status = "Verified"              # of the duty: 453.2(b)(1) (C099) and §7685(b) (E243)
performer = ["owner-designated-human"]
countersign = "None"
packet = [
  { item = "draft complete against the checklist edition", hard = true },  # 167
  { item = "website items list or price link", hard = true },             # §7685(b); AUD03 row 27
]
irreversible = false
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["gpl propose"]

[[act]]
id = "PostingApproved"
stages = ["operating"]                 # manifests whose holder_class is operating (L7)
subject = "Manifest"
jurisdiction = "Any"
basis = { kind = "OwnerPreference" }   # operating books
legal_status = "Indeterminate"
performer = ["authorized-controller"]
countersign = "None"
packet = [
  { item = "each member's intent, Workpaper and evidence-manifest digests bound", hard = true },
  { item = "manifest holder_class equals every member entity's holder_class (H.13)", hard = true },
]
interlocks = []
irreversible = false
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["fa submit", "fa slot list"]

[[act]]
id = "PostingApproved"
stages = ["trust", "care_fund"]        # manifests whose holder_class is trust or care_fund (L7)
subject = "Manifest"
jurisdiction = "Any"
basis = { kind = "ExternalAuthority", holder = "trustee" }   # trust books rest on the trustee's authority
legal_status = "Indeterminate"
performer = ["trustee", "trustee-documented-delegate"]
countersign = "None"
packet = [
  { item = "each member's intent, Workpaper and evidence-manifest digests bound", hard = true },
  { item = "manifest holder_class equals every member entity's holder_class (H.13)", hard = true },
]
interlocks = ["trust-event-not-known"]
irreversible = false
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["fa submit", "fa slot list"]
```

```text
PART-REGISTERS
NOTE | This part mints no IDs (no ADR, INV, G-, refusal code, GATE, DECIDE, KILL, BET, OPEN, FMT or KA) | App. H–J
NOTE | J.2: one row per P4 §27.7 act (28), L4 names; rows 15–17 and 20 keep the numbers P4 and P3B cite | App. J.2
NOTE | I.4 DECL keys (DATA-, SUB-, FSIM-, FA- + class) are registry keys for the §29, §31–§33 groups (L3) | App. I.4
NOTE | Appendix I's GEN regions come from tools/refusal_catalog.py via tools/phij_refresh.py | App. I
NOTE | H.6–H.8 and H.18–H.22 keep MO registry roles no part names as a file; H.23 maps all names | App. H
NOTE | J.2's Subject column names each row's SubjectKind (§9.4); row 22 is seeded as two stage rows (J.8) | App. J
NOTE | H.1 lists the protected registries (CODEOWNERS, xtask check-registry-owners); H.19 entries need row 11 | App. H
```
