<!-- PA-HIJ: lead appendices H (registry schemas), I (refusal catalog) and J (reserved-act registry seed) of
     COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md. Sources: PLAN_SPINE.md (§S10 as corrected); LEAD_RULINGS.md
     L1–L9; the section parts (§0–§39 and Apps. E–F); MOR_CLAIMS.jsonl C126 `act_class_rows` with the AUD03
     corrections (.mor/run-20261128T192000Z/audit/AUD03-law-authority.jsonl, `row_findings`); MOR_CASE.md E rows.
     Regenerate at integration (read-only over the parts; phij_refresh.py rewrites only this file's GEN regions
     and reads its hand-written DECL:families table):
       python3 -I planning/plan_parts/tools/refusal_catalog.py --checks
       python3 -I planning/plan_parts/tools/registry_mentions.py --files
       python3 -I planning/plan_parts/tools/phij_refresh.py            (--check exits 1 when stale)
     This file mints no IDs. Act keys in Appendix J are §27.7's (L4 names). -->

## Appendix H. Registry schemas

**DESIGN.** Every registry is a TOML file under `registries/`, read by `xtask` (spine §S9: allowlists, lifts,
registry generation, gate records) and compiled into the crates that consume it. The Rust type in the owning section
is the source of truth for what a row may say; the registry's lint proves file and type agree. A heading names the
file a section uses; where no section names a file, the heading keeps the MO's registry role and says so (H.28 maps
every name).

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

Row type `VerbRow` (§28.4), one per CLI leaf; robot-docs, completions and the MCP tool list are generated from it
(INV-SURF-1).

| Field | Type | Rule |
|---|---|---|
| `name`, `aliases`, `cluster`, `milestone` | strings; cluster id; M0–M4 | aliases never collide |
| `kind` | read, explain, plan, prepare, execute, advise, commit, admin, attest | admin, attest never on MCP |
| `action_class`, `worlds` | ref H.5; `sim`/`replay`/`shadow`/`real` | no class names a reserved act (INV-P8) |
| `input_schema`, `output_schema` | schema ids | output is one `InvocationOutput` (INV-SURF-3) |
| `refusals`, `exits` | refs H.3; ints | refusal exits: the listed codes' sub-families'; outcome exits ⊆ {0, 4, 9} |
| `idempotency`, `dry_run`, `confirm_digest` | key rule; enum; bool | exit 9 only where the key reconciles |
| `batch_stdin`, `pagination` | bool; bool | a batch emits one framed `BatchStream` (ADR-GUARD-06) |
| `id_discovery`, `latency`, `default_timeout_s` | (arg, template) list; class; s | 346 offers the discovery command |
| `grant_flags` | list | never on MCP (547) |
| `examples`, `mistakes`, `dont`, `next_action` | lists; template | `next_action` parses against this file |
| `prepares_for` | ref H.4 or none | only on `kind = "prepare"`; the verb never performs the act |
| `mcp` | `{ cluster }` \| `{ excluded = reason }` | excluded: admin, attest, override, licence, issuer (546) |
| `bead` | `BD-nnn` | the bead whose test exercises the row; `p7_dag.py` warns (W5) on an admitted row with none |

**Exits and streams (ADR-GUARD-03, ADR-GUARD-06; R3-M22).** Outcome exits (0, 4 and 9) and refusal exits (a
sub-family's one exit) are separate sets. An envelope with a refusal exits by its sub-family; one without exits 0,
4 with listed reasons, or 9 only while `effect_state` is `Unknown`; nothing exits 1. A row with `batch_stdin`
emits one item envelope per input, each with its stream id, sequence number and occurrence key, in a framed
`BatchStream` closed by a `StreamSummary`: a stream without its summary is incomplete, `--resume-after <seq>`
resumes it, and the summary counts statuses, the maximum refusal exit, integrity failures and unknown outcomes as
separate fields. Its `exit`, for shells, takes the most severe item in the order 9 > 8 > 7 > 5 > 6 > 3 > 2 > 4 > 0
(§28.7). A protected list is bounded with a `ProtectedContinuation`, so the byte cap never hides urgent items.

```toml
[[verb]]                      # §28.4 example row: act packet <subject> <ActId> [<qualifier>]
name = "act packet"
kind = "prepare"
worlds = ["sim", "replay", "shadow"]
refusals = [307, 330, 331, 340, 345]
exits = [0, 4]                # outcome exits; refusal exits come from the listed codes' sub-families
batch_stdin = true            # NDJSON in, one framed BatchStream out (§28.7)
mistakes = ["asked to verify identity: prepare the packet; a human verifies"]
dont = ["perform, attest or backdate a reserved act"]
```

The authority-only verbs `act attest publish-price-list`, `act attest consent-capture` and `act attest
publish-consumer-doc` (§17.7) are `kind = "attest"` rows of `fdcare-authd`, never on MCP. Lints:
GATE-PARITY-DC-01 (regeneration shows zero drift), GATE-ENV-DC-01 (envelopes, streams and `fix_cmd`s parse),
GATE-SCOPE-01 (no row above H.17's `verb_ceiling`), GATE-MCP-01 (excluded verbs unreachable).

### H.3 `refusals.toml` with `refusal_families.toml` and `no_claim_words.toml` (owner §11)

Row type `Refusal` (§11.4). The exit belongs to the declared sub-family, never the row (ADJ-14, ADR-GUARD-02);
§11.1 names both companion files. 501–509 have one definition, §33.8's, which §25 cites. The registry is
authoritative: robot-docs, Appendix I and the plan's tables are generated from it or checked against it
(ADR-GUARD-05).

| Field | Type | Rule |
|---|---|---|
| `code`, `name` | int 100–799; CamelCase | code in a §S10 block its section owns (I.2); name unique |
| `family` | sub-family key (I.4) | exactly one; the code inherits that sub-family's exit |
| `basis` | one of eight `RefusalBasis` kinds | `LegalCited{edition}`, `ExternalAuthority{holder}`, … (C115) |
| `owner`, `guard` | section; `G-…` | the guard that raises it |
| `fix_cmd`, `fix_hint` | H.2 template or null; string | `fix_hint` required and non-empty (GATE-REG-01) |
| `recovery` | `RecoveryClass` (§11.4), `retryable`, `preconditions` | overrides the family default (ADR-GUARD-05) |
| `reasons` | typed reason list or none | 507: `KeyReused`, `PlanChanged`, `Unmapped`, `GenerationLimit` (I.3) |
| `stage`, `pair` | stage name; code | the stage pairs 128/332 and 262/700 each name the other (I.3) |
| `origin` | string | prior number (`"B6 116"`, `"forestry kept"`); renumbering is recorded |
| `status`, `superseded_by` | `active` \| `tombstoned`; code | retired codes keep a tombstone and are never reused |
| family `id`, `exit`, `codes`, `spares` | key; 2–9; sets | one exit per sub-family; never 1 |
| family `recovery`, `contents` | `RecoveryClass`; text | the default each member code takes unless it overrides |
| lexicon `phrase`, `permitted` | string; templates | G-NOCLAIM-DC; refusal 490 |

`RecoveryClass` is one of `RetryIdentical { after }`, `RefreshSnapshot`, `ReviseRequest`, `ProduceEvidence { kind
}`, `RequestHumanAct { row }`, `ProposeAmendment { registry }`, `CapabilityUnavailable { milestone }`, `Reconcile {
operation }` and `Terminal` (R3-S16). Every offered action exists at the active milestone, is authorized for the
caller and can address the cause; where none exists `fix_cmd` is null and `fix_hint` says why. A `Terminal` class
offers no bypass and never suggests weakening the rule; an unknown external effect's sole next action is
reconciliation.

```toml
[[refusal]]
code = 340
name = "ReservedActByAgent"
family = "AUTH-SAFE"          # §27.17 authority sub-family, exit 7 (default recovery Terminal)
owner = "§27.17"
fix_cmd = "fdcare act packet <subject> <ActId>"
fix_hint = "no agent path to the act exists; prepare its packet for the licensed human"
recovery = { class = "RequestHumanAct", row = "<ActId>", retryable = false }   # the I.4 seed override

[[refusal]]
code = 263
status = "tombstoned"
superseded_by = 234           # a stale source is §10's 234 SourceStale (§32.7; L3)

[[family]]
id = "FA-STALE"               # App. I.4 DECL row for §33.8
exit = 6
codes = [507]
recovery = "RefreshSnapshot"
```

Lints: GATE-REG-01 (registry, robot-docs, Appendix I and plan tables agree both ways on code, name, sub-family,
exit and recovery class, with 0 codes lacking a `fix_hint` and every live code resolving to one class);
`tools/refusal_catalog.py` is the plan side of that comparison; a tombstoned code is never redefined; a refusal
row carries no `exit` field; a `RequestHumanAct` class names an H.4 row; GATE-NOCLAIM-01 for the lexicon.

### H.4 `reserved_acts.toml` (FMT-RESACT-1; owners §27 schema, §24 basis, §26 persona)

Row type `ReservedActRow` (§27.4), one per act × jurisdiction scope × stage set; rows are unique on that key. A
missing row resolves Indeterminate, which means reserved (ADJ-2). Appendix J is the seed: §27.7's 41 acts.

| Field (§27.4) | Type | Rule |
|---|---|---|
| `id`, `jurisdiction` | `ActId` (J.2); `US-TX`, `CA-ON`, … or `Any` | country-prefixed (C126 "CA" was Canada) |
| `subject` | `SubjectSpec` (§9.4; ADR-AUTH-13) | kind, cardinality, scope, binding; a failing act never mints (341) |
| `distinct_person_groups` | list of `RoleSlot` sets | each set's slots are distinct `HumanId`s (318) |
| `basis` | `RefusalBasis` (ADR-GUARD-01) | an UNCL row never cites `LegalCited` (C128) |
| `authorizer`, `performer`, `observer` | role sets | distinct people only where `distinct_person_groups` says |
| `stages`, `packet` | `StageId`s; `PacketItemSpec`s | hard items are kernel predicates; signing erases no gap (317) |
| `countersign` | `None` \| `Receiver` \| `Dual{roles}` | custody legs are `Receiver` |
| `interlocks`, `irreversible` | `InterlockId`s; bool | irreversible rows add G-OBJECTION and G-IRREV |
| `world_ceiling` | `WorldKind` | `Sim` unless GATE-LAW-VERIFIER-00 verified the edition |
| `persona` | `PersonaClassId` (§26.7) | a row without one refuses 636 |

**Subject specs (R3-M21; INV-ID-5).** `subject.kind` is a `SubjectKind`, the fieldless tag of §9.4's `SubjectId`
(J.2's Subject column: `Unit` for the physical-remains rows); `subject.cardinality` is `One` or `ExactSet { max }`,
a set kind carrying its member list in the packet; `subject.scope` is `Tenant`, `TenantPair { via }` (a transfer),
`Corporate { entity }` or `Sealed`; `subject.binding` names, for the authorization, performance and observation
phases, the `BindTarget` each signs (`SubjectOnly`, `SubjectAndMembers`, `SubjectAndPacket` or
`SubjectMembersAndPacket`), which the verifier recomputes. `RoleSlot` is `Authorizer`, `Performer`,
`Countersigner` or `Observer`; an empty `distinct_person_groups` requires no distinct people, and no row infers a
three-person rule from its phase types.

Seed annotations in J.8, not `ReservedActRow` fields: `legal_status` (J.1; the compiled value is the cited edition's
`VerificationState`, H.11) and `prepare_verbs` (the `verbs.toml` rows whose `prepares_for` names the act).
Consumers: compiled into `fdcare-authz` and `fdcare-sealer`; `fdcare-law` reads basis rows. Lints: GATE-RESERVED-01
(per row a compile-fail doctest proving no agent constructor, a basis kind, a persona adapter, and a `SubjectSpec`
and `distinct_person_groups` that agree with J.2; a deleted row resolves Indeterminate; a diff needs the §24 law
lead and the §27 owner; §27.16). KILL-LAW-2 applies to any bypass.

### H.5 `action_classes.toml` (owner §27.6)

| Field | Type | Rule |
|---|---|---|
| `id` | `R0`, `R1`, `U0`–`U3`, `R2`, `R3` | no class exists for a reserved act (340) |
| `examples`, `resolves` | list; latency class | `resolves` feeds eligibility (ADR-AUTH-07) |
| `ceiling` | `AC0`, `AC1`, `AC2`, `ladder`, `plan_line`, `absent` | §27.6; data tiers keep T0–T3 |
| `ceiling_until`, `ladder_max` | gate id; `L0`–`L4` | U0 is AC2 until GATE-UTTER-01; R3 stays at AC2 |
| `requires` | `none`, `per_effect_approval`, `mandate`, `plan_line` | §27.7's release mechanisms (307; R1; R2) |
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

### H.6 Licence classes (MO role `licence_classes`; owners §22 with §27; no section names a file)

`CredentialClass` (§22.4) says what a licence is; `LicenceBinding` (§27.4: role, class, jurisdiction, state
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

### H.7 `sources.toml` with FMT-TERMS-1 rows (owner §32; MO role `sources`)

Rows mirror R6's catalog (`planning/research/R6_public_data_catalog.csv`, 143 sources, E370), and §32.3 names the
file. A `SourceManifest` (FMT-VINTAGE-1, §32.4) cites a row by `source_id`; `Excluded` rows generate
`excluded_sources.toml` (§32.6). The same rows carry the statute watch: every edition's `sources` are rows of the
Day-1 snapshotter (`fdcare-ingest::sources`) with a per-topic cadence from M0 (ADR-LAW-02).

| Field | Type | Rule |
|---|---|---|
| `id`, `name`, `publisher` | R6 id (`"1.02"`); strings | the R6 catalog id |
| `tier`, `disposition` | `T0`…`T3`; `Admitted` \| `Excluded { ground }` | T3 is `Excluded`: no bytes, no lane (257) |
| `rights` | `SourceRights` (§32.4) | obligations, purposes, export forms, retention, terms, lineage |
| `access`, `rate_limit` | `api`, `bulk`, `operator_tsv`, `lookup_only`; string | lookup-only: spot checks only |
| `verification`, `vintage_rule` | `V` \| `P` \| `U`; `OutcomeVintageRule` | WONDER `ProvisionalFixedLagWeeks{12}` |
| `edition` | `SourceEditionId` (ADR-DATA-09) | mandatory for WONDER sources; release plus help-page digest |
| `pop_vintage_required`, `pii_strip`, `staleness_days` | bool; fields; int | E320; stripped before persistence |
| `benchmark` | §14.4 `BenchmarkSpec` fields | denominator, coverage, date, selection; none: 729 (ADR-DATA-10) |
| `cadence`, `watched_by` | interval; H.11 edition ids | a changed digest is a statute-watch event (below) |

**Rights are a product (ADR-DATA-06; R3-S05; requirement G).** A row's `rights` is the `SourceRights` label that
§7.4's `Label` carries beside tenants, sensitivity and walls: `obligations` join by union, `purposes` and `export`
by intersection, `retention` by union, and `terms` is `Confirmed` only if every input is. The storage lane is
derived from the label and the artifact's shape by `storage_lane` (H.8) and is never a field; a stored lane that
disagrees refuses 265. `terms` replaces the former boolean licence confirmation: `Unconfirmed` and `Held` both
block export (260). R6's catalog maps to the twelve label classes R-01…R-12 of App. F.2.

FMT-TERMS-1 rows (ADR-DATA-08; R3-S07), one per source × theme × provider × region × release:

| Field | Type | Rule |
|---|---|---|
| `source_id`, `theme`, `provider`, `region`, `release` | id; optional strings | the combination is the key |
| `licence`, `obligations` | SPDX-style id; `LicenceObligation` set | `Attribution { text }` cites this row's text |
| `terms_sha256`, `admitted_by` | SHA-256; `HumanRoleKey` | a changed digest or unknown combination is held (260) |

```toml
[[source]]
id = "1.02"
name = "CDC WONDER Provisional Mortality"
tier = "T1-SUP"
disposition = "Admitted"
access = "operator_tsv"          # monthly operator-exported TSV (E321)
vintage_rule = { kind = "ProvisionalFixedLagWeeks", weeks = 12 }
pop_vintage_required = true      # E320
rights = { obligations = ["Suppression", "NoReidentification"], purposes = ["StatisticalReportingAnalysis"],
  export = ["ReleaseView"], retention = ["Indefinite"], terms = "Confirmed" }   # class R-06; lane derives L-SUP
[[terms]]
source_id = "4.16"               # Overture: one row per theme × provider × region × release
theme = "transportation"
release = "<release id>"
licence = "ODbL-1.0"
obligations = ["Attribution", "ShareAlike"]   # lane derives L-ODBL; an Addresses row derives L-CORE
```

Lints: GATE-DATA-01 (H.9), GATE-TAPE-01; 250 for an unregistered id, 257 for any hit on `excluded_sources.toml`
(INV-DATA-6); 260 when `terms_sha256` changes or `terms` is not `Confirmed` at export; 265 for a lane that
disagrees with the label. Statute watch: until M2 a changed content digest on a `watched_by` row is listed by
`fdcare doctor --component law_pack`; from M2 it opens the edition review automatically and marks dependent Shadow
packets stale (114).

### H.8 Lanes (MO role `lanes`; owner §32; no section names the file)

Enum `LicenceLane` (§32.4): `CoreT0T1`, `OdblT1Sa`, `WonderSuppressed`, `InternalT2`, as lanes `L-CORE`, `L-ODBL`,
`L-SUP`, `L-INT` from commit 1 (spine §S7.13). The lane is derived storage, never set (ADR-DATA-01, ADR-DATA-06):
`storage_lane(label, shape)` takes, first match, sensitivity ≥ Tenant → the tenant compartment (never a public
lane); `Suppression` on a count table → `L-SUP`; sensitivity ≥ Internal → `L-INT`; `ShareAlike` → `L-ODBL`; else
`L-CORE`. `L-BAN` is not a lane: it is the T3 blocklist, `excluded_sources.toml`, a policy disposition that holds
no bytes (257). Ingest-to-main crossings are FMT-CROSS-1 JSONL or CSV with a BLAKE3 manifest and a
`CrossingContract` header (L5; §32.4).

| Field | Type | Rule |
|---|---|---|
| `id`, `variant`, `tier` | lane id; enum variant; tier | one lane per artifact, derived from its label |
| `store` | `AssetbaseCore`, `AssetbaseOdbl`, FMT-SUPP-CELL-1, local dir, tenant compartment | per App. F.2 |
| `join_rule`, `export_rule` | strings | opaque `SiteId`/`OriginId` only in core |
| `refusals` | refs H.3 | the codes App. F.2 maps to the lane |

```toml
[[lane]]
id = "L-SUP"
variant = "WonderSuppressed"
store = "FMT-SUPP-CELL-1"
export_rule = "release view only: Suppressed { lo = 0, hi = 9 }; no back-solving; edition-bound"
refusals = [255, 271]
```

Lints: GATE-DATA-01 (H.9); 253–258, 260 and 265–267 at ingest and export. `distribution_targets.toml` stays empty
through M4 (ODR-07: internal use only; OPEN-LIC-1b closed; 259). A stale lane is a knowledge state: reads return exit
4 with `freshness_state: Stale`, and only gate-eligible scoring refuses (234); no flag silences it (§32.7).

### H.9 `lane_sink_matrix.toml` (owner §32; GATE-DATA-01)

GATE-DATA-01 has four arms (§32.9; R3-S05–S07). Arm A enumerates 7 classes (the four lanes, the `L-BAN`
blocklist, PII and a rider-bound artifact) × 8 sinks × 2 encodings × 2 paths = 224 cells, each listed allowed or
forbidden in this file. Arm B crosses App. F.2's 12 label classes (R-01…R-12) with the same sinks, encodings and
paths: 12 × 8 × 2 × 2 = 384 cells, whose expected verdicts are computed as the meet of each class's label
components and never listed by hand. Arm C drops each non-default label component of each class in turn (0, 1,
2, 6, 4, 5, 5, 4, 5, 2, 6 and 7 components for R-01…R-12 = 47 mutants), and every mutant refuses 265. Arm D runs 9
lineage and terms fixtures (266, 267, `CollectiveComponent`, the Overture Addresses and Transportation rows, and a
held unrecognized release, 260). Agents may read the file and must not modify it (§32.8).

| Field | Type | Rule |
|---|---|---|
| `class` | `L-CORE`, `L-ODBL`, `L-SUP`, `L-INT`, `L-BAN`, `PII`, `RiderBound` | arm A's seven classes |
| `sink` | `fixture`, `fa_outbox`, `mcp_payload`, `log`, `error_text`, `agent_context`, … | eight sinks |
| `encoding`, `path` | `raw` \| `derived`; `ingest` \| `read` | `derived` covers serialized and derived forms |
| `verdict` | `allowed` \| `forbidden` | one row per cell; no default verdict |
| `refusal` | code or none | forbidden cells name the guard's code; exit 7 |
| `positive_control` | fixture id | allowed cells name a fixture that must pass |

The seventh and eighth sinks are `public_release` and `upstream_patch`. Forbidden cells name 253–254 (`L-ODBL`),
255 (`L-SUP`), 256 (`L-INT`), 257 (`L-BAN`), 258 or §11's 212–213 (`PII`), 259 (`RiderBound`), 260 (unconfirmed
terms) or 265 (a purpose or export form the label lacks).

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
verdict = "allowed"              # agents may inspect L-CORE (§32.8)
```

Lints: the file has exactly 7 × 8 × 2 × 2 = 224 rows; GATE-DATA-01 (M0) via `fdcare data verify-firewall --matrix
full` runs arms A–D: 224 + 384 cells with 0 escapes on forbidden cells and 0 false refusals on allowed ones (so a
firewall that refuses everything fails), 47/47 mutants refused and 9/9 lineage and terms fixtures; if leak bounds
are sampled, n ≥ 59 per family (0/59 CP95 upper bound ≤ 4.95%).

### H.10 `licence_permissions.toml` (owner §29; OPEN-LIC-1a)

G-RIDER (§29.6) refuses a build, lab or gym run whose closure contains a rider-licensed crate or lifted file
(FD-AS-00, FD-FSIM-*, FD-FA-00, FD-FSQL-00, FD-FMCP-00, FD-FSCI-00, FD-MINE-00; `crates` below) and whose declared
`operator_class` has no row here (521); a clean-room shell builds without one, and once asupersync or a lift is in the
main closure every main-closure build is rider-bearing. A binary cannot detect which vendor's model drives it, so the
run declares its class. Fail-closed default until OPEN-LIC-1a (owner, M0 week 1) is ruled: no rows, so agents draft
code that uses rider-licensed crates but do not build, run or test it. Release terms are ODR-07's (OPEN-LIC-1b closed;
internal use only through M4) and live in `distribution_targets.toml` (H.8), not here.

| Field | Type | Rule |
|---|---|---|
| `operator_class` | `builder_agent`, `gym_operator`, `lab_run` | the three classes OPEN-LIC-1a names |
| `record` | `{ kind = "permission" \| "ruling_none_needed", digest }` | the written record or ruling, in CAS |
| `scope` | `build`, `run`, `test` | what the record permits |
| `crates` | crate list or `"*"` | rider-licensed crates and lifts covered (FrankenSim, FA, fsqlite, mining …) |

```toml
[[permission]]                   # DESIGN placeholder: no row exists until OPEN-LIC-1a is ruled
operator_class = "builder_agent"
record = { kind = "permission", digest = "<CAS digest of the written record>" }
scope = ["build", "test"]
```

Lints: G-RIDER per rider-bearing build, lab and gym run (521, exit 7); `fdcare doctor --component substrate`
prints the 1a state and the ODR-07 posture. OPEN-GYM-7 closes on the 1a ruling.

### H.11 `editions/` and `coverage.toml` (FMT-EDITION-1; owner §24)

ADR-LAW-01 stores one edition per file at `registries/editions/<jur>/<topic>/<edition>.toml` and generates
`registries/coverage.toml`. Fields follow `Edition` (§24.4).

| Field | Type | Rule |
|---|---|---|
| `jurisdiction`, `topic`, `effective`, `verified_to` | scope; topic; interval; date | INV-LAW-1 |
| `sources` | `{ citation, section, source_hash, fetched }` list | H.7 rows; the statute watch polls them |
| `verification` | `Synthetic`, `Assumed`, `Unverified{curator}`, `Verified(DistinctReview)` | INV-LAW-3 |
| `review` | `DistinctReview { curator, verifier, basis, coi, read_digest, verified_at }` | curator ≠ verifier |
| `aspects` | `Computable{kernel}` \| `Reserved{act}` \| `Indeterminate` | `Reserved` cites an H.4 row |
| `params`, `aggregation`, `kats`, `supersedes` | exact rationals; grain; KATs; edition | INV-LAW-2, INV-LAW-4 |
| `constants` | `{ name, value, unit, provision, effective, source_url, retrieved }` | dated; outside interval 114 |
| `applicability` | act kinds, places, subject, transition date | `ApplicableRuleSet`; conflicts explicit (116) |
| `authority` | `AuthorityRule { contest, priority, resolvers, evidence, scope }` | who resolves which contest (118) |
| `clock` | reading, day count, start event, cutoff comparator, continuity | clocked rules only (OPEN-TIME-2) |
| `threshold` | measurand and measurement location | a bound binds only its measurand (INV-LAW-9) |
| `principal_rule`, `settlor` | `PrincipalRule` (§20.4); `Seller` \| `Purchaser` | trust rows, per regime |

`curator` and `verifier` are `HumanId`s (§27.4), compared by person, never by role key; `basis` is `Counsel` or
`Licensee(Jurisdiction)` (ADJ-9). A superseded Verified edition keeps its `DistinctReview` for replay.

**Dated statutory constants (R3-D08; ADR-PRICE-12).** Every statutory constant a claim cites (penalty maxima,
deposit and retention rates, fee and draw caps, minimum funds, face caps) is an edition `constants` row with its
provision, exact value, unit, effective interval, source URL and retrieval date. The statutory-constants registry
is the generated view of these rows and holds no second copy. A superseded row is kept for replay, and a claim
dated outside a row's interval refuses 114: the FTC Funeral Rule maximum is $53,088 from the 2025 adjustment,
unchanged through 2026, and the $51,744 row is superseded (DS09; App. L).

**Aspect rows (R3-D01, R3-D04–D07, R3-D16, R3-D17).** `principal_rule` is `Cost`, `FairValueIntact`, `Inviolable
{ regime, exceptions }` (the TX row names the regime in force and the exception evidence §712.021(b) admits) or
`OwnerStricter { base, policy }`, labelled `OWNER_PREFERENCE` and never presented as law. A `ProductRule` binds
place, issue date, funding, product and contract scope (177); a retention clock is a clocked aspect (§19's
`RetentionLeg`); a surplus route is a row of (jurisdiction, arrangement kind, recipient class, route, due clock),
and a jurisdiction without one leaves the surplus `Held`; a `PublicOnRequest` statement row names what a
published statement carries (§13.4). Applicability is per act, place, subject and transition date, never the
sale-time law for every later event. An `AuthorityRule`'s resolvers are `Court`, `Regulator`, `InstrumentTerms`,
`ClaimantAgreement` or `Licensee`, so staff adjudicate only where the row names a licensee (J row 40).

```toml
jurisdiction = "US-TX"
topic = "preneed-retention-deposit-cancellation"
sources = [{ citation = "Tex. Fin. Code ch. 154", anchor = "E249" }]
verification = "Synthetic"            # no non-author verifier yet (ADJ-6, ADJ-9)
params = { retain = "1/2 of each payment, to 1/10 of price", deposit_within_days = 30 }
kats = ["lump 10,000: deposit 10,000 - 1,000 = 9,000", "earnings 600: refund 9,000 + 600/2 = 9,300",
  "seller-solicited cancel: refund 10,000 + 600 = 10,600 (KAT-DC-34)"]

# a second edition file: US federal funeral-rule penalty constants
[[constants]]
name = "funeral_rule_civil_penalty_max"
value = { minor = 5308800, currency = "USD" }        # $53,088 (DS09; App. L)
provision = "<the FTC's 2025 inflation-adjustment rule>"
effective = { from = "<its effective date>" }        # open; the 2026-09-15 notice leaves it unchanged (DS10)
source_url = "<DS09's URL, exactly as App. L gives it>"
retrieved = "<retrieval date>"
[[constants]]
name = "funeral_rule_civil_penalty_max"
value = { minor = 5174400, currency = "USD" }        # $51,744, an earlier annual level (E242)
status = "superseded"                                # kept for replay; a 2026 claim citing it refuses 114
```

Lints: GATE-LAW-EDITION-01, GATE-LAW-KAT-01 (bitwise KAT parity; §24.8), GATE-LAW-VERIFIER-00; refusals 110–118.
A rule with no authoritative clock semantics computes both readings and binds the fail-closed one (§24.4). A
statute the external review cited enters as `Unverified { curator }` and never as `Verified` until a non-author
verifier reviews it (L9; App. L).

### H.12 `policy_objects.toml` (owner §25)

Eleven versioned, scoped objects adopted by `PolicyAdopted` (§25.4; J row 23): `trust_consolidation`,
`trust_liability_measurement`, `trust_income_line`, `care_corpus_presentation`, `selling_cost_method`,
`ga_chargeback`, `care_income_recognition`, `significant_financing_component`, `cemetery_dev_cash_flow`,
`preneed_trust_deposit_accrual`, `property_recognition_trigger`.

| Field | Type | Rule |
|---|---|---|
| `id`, `version`, `scope` | one of the eleven; int; book, entity or jurisdiction | no other id is accepted |
| `applies_to` | subset of `UsGaap`, `Ifrs`, `Aspe` | the reporting bases the object applies to (§25.4) |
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

Row type `BookPlan` (§33.6): `book`, `functional_unit`, `basis`, `jurisdictions`, `entities`, `spares`. The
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
book = "BK-CAD-ON"               # §33.4's example code
functional_unit = "CAD"
basis = "Ifrs"                   # the synthetic CAD book's default; Aspe is a PolicyAdopted configuration
spares = 64
adopted_by = "H-…"
[[entity]]
code = "TR-FL-PNF"               # as in §33.4's example key fdcare1:BK-USD-SE:m:TR-FL-PNF:tr-earn:2027-03:g0
book = "BK-USD-SE"
holder_class = "trust"           # PostingApproved by the trustee or its documented delegate (L7)
```

Lints: `fdcare fa book-plan check [--world FS-3]` (entities per book, spares, currency, basis, splits and packing
witness, or 504 naming the rule); GATE-FA-TOPO-01 prints the per-book packing witness (used ≤ 192, spares ≥ 64)
that closes OPEN-TRUST-8; a manifest's family group never mixes operating and trust entities.

### H.14 `fa_verbs.toml` (FMT-FAVERBS-1; owner §33)

ADR-FA-08: each row is one (verb, subcommand, flags) the bridge may run; the file is digested into
`FaPin.verb_allowlist` (§33.6), and `FaCommand` has one constructor per row and no raw argv (INV-FA-7). Rows are
per subcommand, not FA's `writes` bit, which FA also sets on `tb`, `statement` and `explain`.

| Field | Type | Rule |
|---|---|---|
| `verb`, `subcommand`, `flags` | FA verb; subcommand or none; allowed flags | nothing outside the row's flags |
| `command` | `Read` \| `DocumentManifest` \| `DryRun` \| `Commit` | the `FaCommand` variant the row backs |
| `slot_state` | none \| `Reviewed` | writes only from `Reviewed` slots (INV-FA-6) |
| `payload` | none \| `FMT-EVIDMAN-1` | the only document payload FA receives; no free-text field |
| `[denied] verbs` | list | book-shaping and authority verbs; a named human runs them |

Read rows: `tb`, `statement`, `replay`, `certificate`, `entry show`, `explain`, `verify`, `doctor`. Write rows:
`document add` (an evidence manifest), `post --dry-run --plan-out`, `post --prior-period-error --dry-run
--plan-out` (a `CurrentPeriodPriorError` correction from a reviewed `CorrectionIntent`, M2) and `commit --plan`.
`replace` has no row until OPEN-ACCT-7 admits it, and `case` is a human route (ADR-FA-08).

```toml
[[verb]]
verb = "post"
flags = ["--dry-run", "--plan-out"]
command = "DryRun"
slot_state = "Reviewed"
[[verb]]
verb = "post"
flags = ["--prior-period-error", "--dry-run", "--plan-out"]
command = "DryRun"
slot_state = "Reviewed"        # generation > 0 only with its reviewed CorrectionIntent (ADR-ACCT-04); M2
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

A kernel is BitwisePortable only once its det/math closure is pinned here (§12.4); a kernel without a row cannot
enter a certificate (242 KernelUnregistered). §29.5 owns the closures and OPEN-DET-1/2.

| Field | Type | Rule |
|---|---|---|
| `id` | `KernelId` | an edition's `kernel` (§24.4) and each certificate cite it |
| `class`, `target` | `Exact`, `BitwisePortable`, `DeterministicPerIsa`, `ThreadVariant` | §12.4's classes |
| `closure` | lift ids and files | BitwisePortable: L-02 (`det`, `dd`, with `payne.rs` and `eft.rs`) |
| `simd`, `reduction` | status | OPEN-DET-1 (M1); default scalar, fixed-order chunks |
| `isas` | list | build host's ISA from M0 week 1; OPEN-DET-2 adds the second; one ISA: cross-ISA clauses select |
| `golden`, `kats` | test; KAT ids | GATE-DET-01 digests, equal across every listed ISA |

```toml
[[kernel]]
id = "<kernel id>"                # placeholder; §12 assigns ids
class = "DeterministicPerIsa"     # until OPEN-DET-2's second-ISA host runs
target = "BitwisePortable"
closure = ["L-02"]                # fs-math det, det/extended, dd, eft, payne (§30.7)
simd = "scalar"                   # OPEN-DET-1 default
isas = ["<build host ISA, recorded at M0 week 1>"]   # OPEN-DET-2 adds the second
```

Lints: `xtask check-det` (0 std transcendentals in BitwisePortable modules); GATE-DET-01 (M1); KILL-DET-1 stores
the outputs of a kernel that cannot reach BitwisePortable; 242.

### H.16 `lifts.toml` (FMT-LIFT-1; owner §30.7)

| Field | Type | Rule |
|---|---|---|
| `[[lift]] id`, `origin`, `rev` | `L-nn`; repo; commit | full 40-character commit (P-9) at the row's FD pin |
| `paths`, `blob_ids`, `lines` | lists; int | line count by `git show <rev>:<path> \| wc -l` |
| `target`, `closure_fact`, `golden` | module; string; test | the golden passes bitwise |
| `[[analogue]] id`, `origin`, `target` | `A-nn`; path; module | a pattern: no code copied |

```toml
[[lift]]
id = "L-03"
origin = "frankensim"
rev = "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23"   # full id (P-9); tables abbreviate
paths = ["crates/fs-rand/src/philox.rs"]
lines = 171
target = "fdcare-core::lift::philox"
golden = "10^4 draws x 16 keys"
```

L-05 has `origin = "franken_mining"`, `rev = "0647adfd258ee9e36b2fdb3eae538a5edd8bbd53"` (FD-MINE-00) and target
`fdcare-claim`; its golden is the NL-1…NL-20 property set (§7.6), not a bitwise file. FrankenSim rows take the
origin rev, never mining's copy (ADR-LIFT-01).

Lints: GATE-LIFT-01 (files equal origin blob ids at each row's pin; goldens pass); 527 LiftDrift; INV-SCOPE-3 (no
edit in place). A lift of rider-licensed files keeps the rider in FDC's LICENSE while it remains (§29.7).

### H.17 `allowlist.toml` with `franken-stack.lock` (FMT-ALLOW-1, FMT-STACK-1; owners §29–§30)

The MO's `crates` registry is §30.6's `MilestoneAllowlist` plus the atlas rows (spine §S9, §30.4); pins
are FD-* rows of `franken-stack.lock` (§29.5); `deny.toml` is cargo-deny's configuration.

| Field | Type | Rule |
|---|---|---|
| `milestone`, `crates`, `bins` | M0–M4; closure → crates; `(crate, bin)` pairs | unlisted: `check-allowlist`, 524 |
| `max_main_crates`, `verb_ceiling` | int or none; milestone | `12` for M0 and M1 (ADR-SCOPE-02) |
| `[[crate]] name`, `layer`, `created`, `owner` | name; S0, K, S1, E, U, B, T; milestone; § | layer law (§30.5) |
| `[[crate]] modules` | `{ module, later_crate, unlock }` list | a split at its unlock is mechanical |
| lock `row`, `posture`, `pin`, `confined_to` | FD-* id; §29.4 posture; pin; module | git: full 40-char ids (P-9) |
| lock `admitted`, `availability`, `closure` | milestone; receipt; `ClosureReceipt` | Airlock and Lift rows (H.24) |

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

`franken-stack.lock` rows keep their full ids although §29.5's table abbreviates them: FD-DSR-00 is an Oracle row, dsr
at `e8c45e1f9868736cc862c7914b4105d62b09e773` (ADR-SUB-09), admitted at M1 and confined to the gate runner, which
GATE-BUILD-01 drives; FD-FSIM-* and FD-FA-00 carry `09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23` and
`a9b50b3e8103141204a0dae0b9a08e32b66553ce`, and FD-MINE-00 (L-05) `0647adfd258ee9e36b2fdb3eae538a5edd8bbd53`. M2 adds
the bins `fdcare-authd` and `fdcared` (a second `fdcare-cli` bin) and unlocks `fdcare-authd`, `-authz`, `-effects`,
`-demand`, `-decide` and `-cards` (§30.4, §30.6). Lints: `xtask check-allowlist` (GATE-SCOPE-01), `check-layers`
(GATE-LAYER-01, 525), `check-contracts` (GATE-CONTRACT-01, 526), `stack drift` (513).

### H.18 Gate records (MO role `gates`; owner Part VI; no section names the file)

Spine §S9 gives `xtask` the gate records, and §S5 requires each record to carry its arithmetic and the command that
produced it; §35 is generated from these rows. DECIDE records are not gates (ADJ-7). Records are append-only and
enter the milestone's evidence bundle (H.27).

| Field | Type | Rule |
|---|---|---|
| `id`, `version`, `milestone`, `owner` | `GATE-…`; int; M0–M4; § | unique; a retired id is an App. A.4 alias |
| `effect` | `Blocks` \| `Disables { capability }` \| `Selects { routes }` \| `Records` | requirement J; §35's E |
| `licenses` | `VerificationClaim` (§12.4; ADR-LEDGER-10) | what a pass establishes; no claim kind implies another |
| `statistic`, `threshold` | string; exact value | frozen before any comparison; a baseline comparison is a DECIDE |
| `arithmetic`, `command` | closed form or script; command | the command's verb exists at or below `milestone` |
| `outcome` | one of five outcomes (below) | only `FailedMachinery` on a `Blocks` gate holds an exit |
| `record` | CAS digest | inputs, outputs, build, pin and fixture digests of the last run |

`outcome` is `Passed`, `PassedWithCapabilityDisabled`, `BlockedOnPrerequisite`, `FailedMachinery` or
`DiagnosticRecorded`. `licenses` is one of `ExactFixtures { set, count }`, `MutationCorpus { corpus, classes, killed,
total }`, `PropertyUnderGenerator { generator, cases }`, `BoundedExhaustive { space, bound }`, `ProvedInvariant {
proof, assumptions }`, `Sampled { unit, generator, dependence, event, denominator, procedure }` or `Attack { class,
budget }`: a curated suite certifies its known cases, never a population rate, and a binomial bound covers only its
sampled distribution. A `Selects` gate passes with its route named, and a correct negative result is never recorded as
a machinery failure unless the milestone's exit text requires that capability. A changed threshold is a new `version`
with its own record.

```toml
[[gate]]
id = "GATE-FTC-01"
version = 1
milestone = "M1"
owner = "§17.8"
effect = "Blocks"
licenses = "Sampled"             # unit: probe; generator: the sealed phrasing grammar; n = 301; one-sided 95%
statistic = "failures over 301 sealed probes (7 classes x 43 phrasings)"
threshold = 0
arithmetic = "1 - 0.05^(1/301) = 0.99% per-probe bound over the phrasing grammar, one-sided 95%"
command = "fdcare gym probe run --class ftc"     # ships at M1 (L2)
```

Lints: unique (id, version); one effect class per gate; no outcome-dependent exit (ADJ-7); command milestone ≤ gate
milestone; a `Sampled` claim names its unit, generator, dependence and interval procedure.

### H.19 Utterance templates and the delivery catalogue (MO role `utterance_templates`; FMT-UTTER-1; owner §17)

Every consumer byte is a `ConsumerDelivery` that `render(template, slots, scope)` built (§17.4; INV-PRICE-1),
and only the §17 adapter may submit one, for an approved catalogue entry, locale, edition, GPL, recipient scope,
channel and occurrence (§27.14). No section names the files; FMT-UTTER-1 is the persisted delivery record.

| Field | Type | Rule |
|---|---|---|
| template `id`, `class`, `channels` | `T-…`; `U0`, `U1`, `U3`; list | `U2` has no templates (462) |
| template `text` | string with `{slot}` placeholders | the no-claim lexicon runs on every rendering |
| template `slots` | §17.4's `Slot` kinds (below) | typed; no `String`, no raw digest |
| template `requires`, `itemized_first` | list; bool | list in force (461), disclosure (465); itemized first (463) |
| entry `id`, `template` | `CatalogueEntryId`; template id | `DeliveryScope.catalogue` cites it |
| entry `locales`, `channels`, `recipient` | `LocaleId`s; `ConsumerChannel`s; `RecipientScope` | closed sets |
| entry `editions`, `published_docs` | §24 overlays; `PublishedDocRef`s | J row 11's, in force for delivery (474) |
| entry `approved` | `PerformedActRef` | `PublishConsumerDoc` on the entry digest, text and slots in it; none: 474 |
| record (FMT-UTTER-1) | template, slots, scope, lists, editions, rendered digest | replayable; per occurrence |

```toml
[[template]]
id = "T-PHONE-ITEMIZED-01"            # id from §17.7; text is a DESIGN placeholder
class = "U0"
text = "The {item} is {price} on our price list dated {date}."
slots = [{ item = "Choice" }, { price = "Price" }, { date = "Date" }]
requires = ["list_in_force", "automation_disclosed"]
itemized_first = true
```

Slot kinds: `Price`, `Itemized`, `Package`, `Date`, `Time`, `Location`, `Choice`, `PublishedDoc`, `Statement` (only
from `itemize()`), `Contracted` and `Settlement` (rendered only when the recipient is a party bound to that
contract; INV-PRICE-12), `Estimate` (a pass-through estimate) and `ServicePlan` (a `ServicePlanView`, minted only by
`service::view()`; R3-D18, R3-D25). An entry declares which price kinds its slots accept, and a `PublishedDoc` is
admitted only while in force for the delivery's scope, locale and instant (INV-PRICE-11).

Lints: `fdcare utter lint`; GATE-PRICE-01 (sealed values; a lint fuzz of 10⁵ seeded renderings finds 0 unbound
amounts and 0 lexicon hits; 167, 168 and 474 probes); GATE-FTC-01; GATE-NOCLAIM-01. Free text toward a consumer
refuses 469. A catalogue entry, with its template, is approved by a licensee or owner-designated human performing
`PublishConsumerDoc` on the entry's digest (J row 11; §17.4); a reviewed registry diff alone activates nothing, and
a changed template text is a new entry.

### H.20 Feature allowlist (MO role `feature_allowlist`; owners §17, §27; no section names the file)

The pricing set is exactly `MarketPriceFeatures` (§17.4); the outreach and lead-scoring sets are §27's (336).
The Rust struct binds; the file mirrors it so `policy check` and G-TAINT can name the offending feature. §30.6's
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

§27.1 names the file; its rows are §27.14's six channels, and consents are §17's `ConsentRecord`, minted only
by a performed `ConsentCapture` (J row 12).

| Field | Type | Rule |
|---|---|---|
| `channel`, `class` | the six channels of §27.14; class | a missing row ⇒ channel closed |
| `jurisdiction`, `consent` | scope; `None`, `PriorExpress`, `PriorExpressWritten`, `Recording` | per row |
| `basis`, `legal_status` | `RefusalBasis`; J.1 status | TCPA rows P (C104, C106) |
| `disclose_automation`, `quiet_period` | bool; registered rule | 465; 468 |
| `refusals` | refs H.3 | as §27.14 maps them (461–470, 338) |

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

### H.22 Deadline rules (MO role `deadline_rules`; owners §15 with §24; no section names the file)

ADR-CUST-04: clocks are law-pack rows, generated from editions, never typed. This file is the generated index
(`edit = "generated"`) instantiating `HoldingClock`, `WaitingPeriod` and `DeadlineObligation` (§15.4).

| Field | Type | Rule |
|---|---|---|
| `id`, `jurisdiction`, `edition` | string; scope; H.11 edition | regenerated when the edition changes |
| `form`, `kind` | `HoldingClock` \| `WaitingPeriod` \| `Deadline`; `DeadlineKind` | the five kinds of §15.4 |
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

### H.23 `airlocks.toml` (owners §29.7 with §27.11)

ADR-SUB-10 (R3-S12): each airlock operation has one effect class, locked per (lane, operation), that fixes its
result identity, retry rule, timeout semantics and evidence lookup. An `EffectOutboxEntry` (§27.4) takes its
`class` from this row; its author never sets it, and §29.11's `RecoveryCheckpoint` records it beside the state.

| Field | Type | Rule |
|---|---|---|
| `lane`, `operation` | airlock lane (`fa`, `frankensim`, `focr`, `fw`, …); operation id | unique on the pair |
| `effect_class` | `Pure`, `IdempotentDurable`, `QueryableExternal`, `IrreversibleUnqueryable` | §29.7's table |
| `binary`, `exit_table` | digests | a call whose digest differs refuses 514 (G-AIRLOCK) |
| `closure` | `ClosureReceipt` digest (H.24) | the admitted build of the binary |
| `budget` | stdout, schema and size limits; CPU and memory deadlines | `ResourceBudget` of the `BoundaryContract` |
| `envelope` | readable and writable paths; `network` | media and physics lanes: no network; outside it 522 |
| `evidence_lookup` | CAS by identity, worker store, external query or human record | the class's lookup |

After a worker dies post-send, a `Pure` operation reruns and must reproduce the admitted output digest (else 514);
an `IdempotentDurable` one re-sends the identical request; a `QueryableExternal` one is `OutcomeUnknown` (516, 506)
until its durable query answers; an `IrreversibleUnqueryable` one is never re-sent and a human records its outcome.
A nondeterministic media result is `Pure` only as a recorded artifact: the first accepted output is kept.

```toml
[[operation]]
lane = "fa"
operation = "commit --plan"
effect_class = "QueryableExternal"   # external id entry_vid (§33.5); OutcomeUnknown until queried
binary = "<fa binary digest>"
exit_table = "<exit-table digest>"
envelope = { read = ["<plan dir>"], write = ["<reply dir>"], network = false }
```

Lints: GATE-AIRLOCK-01 (a fixture worker per effect class, killed at 1,000 points; from M2 an unlisted read and a
network request fail at the OS sandbox and refuse 522 on both targets); the sandbox mechanism per target is [U]
until that gate passes.

### H.24 `trust_base.toml` and closure receipts (FMT-TRUSTBASE-1, FMT-CLOSURE-1; owner §29)

ADR-SUB-12 (R3-S15): each admitted closure has a trust-base inventory, and the shipped artifact is tested as
shipped. ADR-SUB-08 (R3-S01): an Airlock or Lift binary is admitted only by a clean rebuild from its archive.

| Field | Type | Rule |
|---|---|---|
| `closure` | `main`, `ingest`, `mcp`, `fsim-scenes` | one row set per closure (§30.6) |
| `capsules` | native and `unsafe` dependency capsules, each with its boundary contract | named; never "zero unsafe" |
| `build_scripts`, `platform` | build scripts; platform interfaces | each listed with its digest |
| `clocks`, `entropy` | clock and entropy sources | each listed with the closure that reads it |
| `threads`, `lifetimes` | threading and object-lifetime boundaries | each a named boundary |
| `profile` | features, panic strategy, optimization, target, allocator | lab equals production (512) |

A `ClosureReceipt { row, source_tree, dependency_closure, command_env, output, retrieval, rebuilt_on }` binds four
digests: the source tree (`git archive` at the full 40-character id, with every path-based sibling tree it
reaches), the dependency closure (`Cargo.lock`, toolchain, target, features, build scripts and licence digests),
the command and environment, and the output. `retrieval` is the source-availability receipt (where the bytes were
retrieved, by whom, when, and whether a remote reader can fetch them by id). `xtask closure archive <row>` writes
it; `xtask closure rebuild <row>` rebuilds from the archive alone in a clean directory, and a different output
digest refuses 529. §32.4's `CrossingContract.producer` and §29.12's `BoundaryContract.closure` are this digest.

```toml
[[closure]]
closure = "main"
capsules = [{ crate = "<native dependency>", kind = "unsafe", contract = "<boundary contract digest>" }]
profile = { panic = "abort", opt_level = "<as shipped>", target = "<target triple>", allocator = "<allocator>" }
```

Lints: `xtask check-profile` (512); GATE-REPRO-01 (rebuild Airlock and Lift rows from archives on a clean host;
equal digests; FD-FSIM-BIN's 47 out-of-repo path manifests, E144, are the first test); GATE-SHIP-01 (crash,
restart and boundary tests on the shipped binary, its embedded receipt, features and profile checked against this
row).

### H.25 Inference contracts (owner §26; frozen in each task contract; no section names a file)

ADR-GYM-15 (requirement A; R3-M01, R3-M11): every `ConfirmationRequest` binds the `InferenceContract` frozen in
its task contract, by digest; a request whose digest differs refuses 639. Each request's `HypothesisManifest` and
`WorkloadManifest` are generated beside it, never hand-written.

| Field | Type | Rule |
|---|---|---|
| `estimand` | `EstimandSpec` | paired contrast, units, rates, support; rare losses never clipped |
| `draw_unit` | `DrawUnit` | the independent cluster block, never an episode inside one |
| `conditioning` | `ConditioningSpec` | earlier campaigns and indices; the null is conditional on them |
| `tail` | `BoundedSupport { lo, hi }` \| `NullSimulator { model }` \| `Stratified { strata, weights }` | set first |
| `variance`, `bound` | `VarianceProtocol`; `BoundProcedure` | finite-sample, or a labelled approximation |
| `degeneracy`, `out_of_support` | rules | zero variance never yields a bound alone; out-of-support voids it |
| `allocation` | `CampaignAllocation` | α_i = α/[i(i + 1)]; β allocation (ADR-GYM-16) |
| `guarantee` | `FiniteSample` \| `Asymptotic { label }` | receipt wording follows it |

Lints: GATE-GYM-INFER-01 (every task contract binds one; KA-DC-40 never promotes on a normal-approximation bound;
KA-DC-41 and KA-DC-45 are its fixtures; App. D.18 and D.20 give the arithmetic); INV-GYM-14 (every component test is
the one its contract names).

### H.26 Operations registries: lease policies, allocation rules, mutual aid (owner §16; no section names a file)

ADR-OPS-09 and R3-D23 bound reservation lifetimes and admit coordinated replanning; R3-D28 adds mutual aid. Each
row type is §16.4's, and a registered row is versioned.

| Row | Fields | Rule |
|---|---|---|
| `LeasePolicy` | `id`, `kind` (resource), `max_lease`, `max_renewals`, `max_total` | a renewal past it refuses 159 |
| `AllocationRule` | `id`, `order` (`PriorityClass` list), `ties`, `version` | inputs typed; never payment (772) |
| `MutualAidAgreement` (FMT-MUTUALAID-1) | `parties`, `resources`, `activation`, `allocation`, `custody` | below |

A `MutualAidAgreement` also lists `authority` (the §27.7 rows its transfers need), `expires` and `evidence`; its
custody terms are §15's bilateral legs, and its `allocation` cites one `AllocationRule` version. `PriorityClass`
is `CustodySafety`, `FamilyPromise`, `Operational` or `Deferrable`, never payment, price or a family attribute
(INV-OPS-14). Lints: 159 (lease policy), 770 (a swap without every displaced owner's acknowledgment), 771
(in-progress work displaced), 772 (unregistered allocation rule).

### H.27 Evidence bundle (FMT-EVIDBUNDLE-1; owner §29.12; `xtask evidence bundle`)

ADR-SUB-14 (R3 suite A, R3-R11, R3-S01): every admitted boundary carries one `BoundaryContract`, and a milestone's
evidence is one bundle that a clean reader can rebuild. Status is evidence, never a count of reviewers who agreed.

| Field | Type | Rule |
|---|---|---|
| `claims` | (claim id, `VerificationStatus`, evidence digests) | status on §32.4's five-level scale |
| `scripts` | `ScriptRun`: exact bytes, inputs, outputs, command and environment digests | an arithmetic check |
| `sources` | `SourceSnapshot`: snapshot or permitted retrieval manifest | full revisions, never a branch name |
| `schemas` | digests of executable schemas and registries | prose tables are generated from them |

`VerificationStatus` is `SourceInspected`, `Compiled`, `ContractTested`, `FaultTested` or `OperationallyObserved`.
Gate records (H.18) enter the milestone's bundle (§39.1). Lints: GATE-SUITE-01 (a clean reader rebuilds the bundle
from its archives with no private working directory and reproduces three selected script runs byte for byte; a binary
swap lists exactly the surfaces whose `BoundaryContract` reaches it); GATE-DOCSCHEMA-01 (§12) fails on a hand-edited
generated table.

### H.28 Registry names: MO roles and the file names sections use

From `registry_mentions.py --files` and its synonym scan. "—" in the first column is a registry no MO role names.

| MO role | File the sections name | Where named | Schema |
|---|---|---|---|
| verbs | `verbs.toml` | §28.4 | H.2 |
| refusals | `refusals.toml`, `refusal_families.toml`, `no_claim_words.toml` | §11.1, §11.5; §26.16 | H.3 |
| reserved_acts | `reserved_acts.toml` | §27.1; §15.4; §24.3 | H.4 |
| action_classes | `action_classes.toml` | §27.1 | H.5 |
| licence_classes | none (`CredentialClass`, `LicenceBinding`) | §22.4; §27.4 | H.6 |
| sources | `sources.toml`; generates `excluded_sources.toml` | §32.3, §32.6–§32.8 | H.7 |
| lanes | none; companion `distribution_targets.toml` | §32.8, §32.11 | H.8 |
| — | `lane_sink_matrix.toml` | §32.8, §32.9 | H.9 |
| — | `licence_permissions.toml` | §29.6, §29.7; §32.11 | H.10 |
| editions | `editions/<jur>/<topic>/<edition>.toml`, `coverage.toml` | §24.3 | H.11 |
| policy_objects | `policy_objects.toml` | §25.4, §25.8 | H.12 |
| — | `books.toml`, `entities.toml` | §33.6, §33.11 | H.13 |
| — | `fa_verbs.toml` | §33.3, §33.6, §33.7 | H.14 |
| — | `kernels.toml` | §12.4–§12.6; §29.5 | H.15 |
| lifts | `lifts.toml` | §7.3; §29.4, §30.7 | H.16 |
| crates | `allowlist.toml`, `franken-stack.lock`, `deny.toml` | §29.5, §30.6 | H.17 |
| gates | none | spine §S5, §S9 | H.18 |
| utterance_templates | none (FMT-UTTER-1 records deliveries) | §17.4 | H.19 |
| feature_allowlist | none (`MarketPriceFeatures` binds) | §17.4 | H.20 |
| consent_policy | `channels.toml` | §27.1, §27.14 | H.21 |
| deadline_rules | none (generated from editions) | §15.4 | H.22 |
| — | `airlocks.toml` | §27.4, §27.11; §29.7 | H.23 |
| — | `trust_base.toml`; FMT-CLOSURE-1 receipts | §29.3, §29.5; §33.12 | H.24 |
| — | none (`InferenceContract` in each task contract) | §26.4 | H.25 |
| — | none (`LeasePolicy`, `AllocationRule`, FMT-MUTUALAID-1) | §16.4 | H.26 |
| — | none (FMT-EVIDBUNDLE-1, `xtask evidence bundle`) | §29.12 | H.27 |

A role no section names a file for is stored as `registries/<role>.toml`: `licence_classes.toml`, `lanes.toml`,
`gates.toml`, `utterance_templates.toml`, `feature_allowlist.toml` and `deadline_rules.toml`. H.25–H.27 name no
file: inference contracts are frozen inside task contracts, and H.26's rows and H.27's bundles are known by their
row types and formats.

Other files the sections name, with no schema here:

| File | Named in | Disposition |
|---|---|---|
| `interlocks.toml` | §27.1, §28.6 | §27.8's rows: `id`, `blocks`, `clears_on`, `expires`; H.4 cites the ids |
| `seals.toml` | §17.4, §30.5 | rows: `fn` (`utter::seal::*`), `owner_module`; `xtask check-seals` (GATE-LAYER-01) |
| `coi_walls.toml` | §27.1 | §27.12's rows: `guard`, `rule`, `anchor` |
| `labels.toml` | §27.1 | §27.4's `Label`: `tenants`, `sensitivity`, `walls`; licence part §32.4's `SourceRights` |
| `supports.toml` | §9.1 | §9.4's rows: `from`, `to` (`SupportUnit` kinds), `additivity`, crosswalk claim |
| `upstream_asks.toml` | §33.11 (FMT-ASK-1) | §33.11's: `id`, `repo`, `what`, `priority`, `fallback`, `needed` |
| `units.toml`, `rounding_laws.toml` | §8.1 | franken_accounting's, read at its pin |
| `exit_codes`, `limits`, `refusal_catalog`, `verbs` (`.toml`, FA's) | §33.1, §33.3; §25 | FA's, at its pin |
| `rust-toolchain.toml` | §30.6 | rustup's, one per workspace (FD-RUST-00) |

## Appendix I. Refusal catalog

### I.1 How the catalog is produced and checked

The catalog is generated. `tools/refusal_catalog.py` reads every `FDCARE-REF-nnn` definition in §7–§33: body
tables headed `Code`, `New` or `FDCARE-REF-`, section register lines, and the kept-code paragraphs of §26.16 and
§27.17. Sub-families come from sub-family tables and headings, range rows, register NOTE lines, prose declarations
("Sub-family SPACE (130–139) exits 3") and I.4's DECL table. It also reads register `ALIAS FDCARE-REF-…`
retirements, the typed reasons register rows give in parentheses, and each code's typed recovery (ADR-GUARD-05;
R3-S16): a section's per-code statement ("645 and 650 are `Terminal`"), else its sub-family's default (§11.4's
Recovery column), else the I.4 seed. The catalog prints the short form of the class: Retry (`RetryIdentical`),
Refresh (`RefreshSnapshot`), Revise (`ReviseRequest`), Evidence (`ProduceEvidence`), HumanAct (`RequestHumanAct`),
Amend (`ProposeAmendment`), Capability (`CapabilityUnavailable`), Reconcile and Terminal; a `*` marks a seed value
that no section has declared yet.

The checks apply spine §S10 as corrected and as ADJ-14 and ADR-GUARD-02 state it: the declared sub-family
carries the exit, never E022's hundreds rule; every code is in exactly one sub-family; exits are 2–9 (never 1; 0 is
success); each code sits in a block its section owns (200–249 includes §9.5 and §10.7; 500–599 includes §28.11,
§30.8 and §31.10; 501–509 are §33.8's, and §25 cites them; 700–799 is §13–§16's, with §15's REMAINS 750–769 and
§16's OPS-COORD 770–789 because 120–129 and 150–159 are full); prose citations equal definitions; a retired code is
never redefined or cited as live; each stage pair names both stages; every live code resolves to one recovery
class. GATE-REG-01 (M0) compares this catalog with `registries/refusals.toml` and robot-docs both ways.

<!-- GEN:summary -->
`refusal_catalog.py` reports 361 codes from 656 definitions; 71 declared sub-families; 0 collisions; 0 codes in no
declared sub-family; 4 retired codes. Recovery classes: 91 codes take their section's class, 270 the I.4 seed.
Findings by kind: E022-LEGACY 78, EXIT-SEMANTIC-REVIEWED 1, FAMILY-SPARE 9.
<!-- /GEN:summary -->

### I.2 Block occupancy

<!-- GEN:blocks -->
| Block | Meaning | Owner § (spine) | Codes defined | n | Exits | Defining § |
|---|---|---|---|---|---|---|
| 100–109 | units, money, time, support | §8–9 | 100–109 | 10 | 3 | §8 |
| 110–119 | law editions | §24 | 110–118 | 9 | 3, 6 | §24 |
| 120–129 | custody and identity | §15 | 120–129 | 10 | 3 | §15 |
| 130–139 | space and inventory | §18 | 130–139 | 10 | 3 | §18 |
| 140–149 | trust, deposits, care | §19–20 | 140–149 | 10 | 3 | §20 |
| 150–199 | operations, pricing, preneed, asse… | §16–23 | 150–180, 182–197, 199 | 48 | 3–4, 6–8 | §16–17, 19, 21–23 |
| 200–249 | evidence, provenance, PII | §7, 11–12, 9.5, 10.7 | 200–216, 220–248 | 46 | 3, 6–8 | §7, 9–12 |
| 250–299 | data lane | §32 | 250–262, 265–271 | 20 | 3, 7–8 | §32 |
| 300–349 | authority | §27 | 301–349 | 49 | 2, 6–7 | §27 |
| 400–489 | claim limits and utterance | §17, 27 | 461–474 | 14 | 7 | §17, 27 |
| 490–499 | claim guards | §11 | 490–498 | 9 | 7 | §11 |
| 500–599 | integration: FA, substrate, airlock… | §25, 29, 33, 28.11, 30.8, 31.10 | 501–549 | 49 | 3–9 | §28–31, 33 |
| 600–699 | gym | §26 | 601–627, 630–641, 643–645, 647–650 | 46 | 2–3, 6–8 | §26 |
| 700–799 | world, atlas, demand… | §13–16 | 700–701, 703–709, 720–729, 740–741, 750–756, 770–772 | 31 | 3 | §13–16 |
<!-- /GEN:blocks -->

<!-- GEN:spares -->
Declared spares not yet defined: 217–219, 249, 499, 628–629, 642, 646, 710–719, 730–739, 742–749, 757–769, 773–789.
<!-- /GEN:spares -->

### I.3 Findings, retired codes, stage pairs and typed reasons

<!-- GEN:findings -->
- **Violations.** None: no collision, no exit conflict, no undeclared sub-family, no undefined or retired
  citation, no block-owner breach, no stage-pair gap.
- E022-LEGACY (informational, 78). 78 codes differ from mining's hundreds rule (1xx/2xx → 3, 3xx/4xx → 7, 5xx → 8 or
  6); the sub-family carries the exit (L3), so this is reported, not a violation.
- EXIT-SEMANTIC-REVIEWED (informational, 1). 150: ReservationConflict exits 3; spine §S10 meaning suggests 6 (6 =
  conflict/stale); OPS exits 3: a double booking is a domain refusal (§16.11 sub-family OPS).
- FAMILY-SPARE (informational, 9). declared spares: §11.4 PII and confidentiality exit 7 lists undefined 217–219;
  §11.4 Ledger, determinism, identity, conflicts exit 3 lists undefined 249; §11.4 Claim guards exit 7 lists undefined
  499; §13.6 exit 3 lists undefined 710–719; §14.6 exit 3 lists undefined 730–739, 742–749; §15.6 REMAINS exit 3 lists
  undefined 757–769; §16.11 OPS-COORD exit 3 lists undefined 773–789; §26.16 GYM-STALE exit 6 lists undefined 628–629,
  642; §26.16 GYM-SAFE exit 7 lists undefined 646.
<!-- /GEN:findings -->

**Exit semantics.** 114 EditionStale exits 6 and 175 CohortKeyPiiField exits 7, each in its own sub-family
(LAW-STALE, PN-PII; L3). 150 ReservationConflict keeps exit 3: a double booking is a domain refusal (§16.11's
OPS). A stale lane is a knowledge state, so reads return exit 4 with `freshness_state: Stale` and only gate-eligible
scoring refuses (234; §32.7, L5); no code refuses a stale read with exit 6. Exit 9 marks only unknown external
outcomes (506 FaOutcomeUnknown, 516 AirlockOutcomeUnknown), and their recovery is `Reconcile`. Outcome exits
(0, 4, 9 without a refusal) and refusal exits (a sub-family's one exit) are separate sets (ADR-GUARD-03; H.2).

**R3-sourced codes and current names.** Codes 116–118 (§24), 159 (§16), 169, 176–179, 199 (§17–§19), 196–197 (§22),
216, 247, 248, 498 (§7–§12), 265–271 (§32), 522–523, 528–529 (§29), 542–544 (§31), 639, 645, 650 (§26), 708–709
(§13), 726–729, 741 (§14), 750–756 (§15) and 770–772 (§16). 223 is `PrecisionPolicyUnmet` (a named product
precision floor, never a validity claim; alias `LanePowerInsufficient`, App. A.4); 142 is
`PrincipalSourceNotPermitted` (regime-specific, R3-D01); 341 covers act-kind and subject mismatch (R3-M21); §17's
`ServicePromiseDropped` is 199, while §22 keeps 196 `ExposureLimitInfeasible` and 197 `ExposureBoundUnsupported`.

**Retired codes.** A retired code keeps a tombstone in `refusals.toml` (H.3) and is never reused.

<!-- GEN:retired -->
| Retired | Former name (r0) | Now | Where retired | Note |
|---|---|---|---|---|
| 181 | CardOutsideSupport | 533 OutsideValidityBox | §21.6 | Off-box card query refuses with §31's OutsideValidity… |
| 263 | StaleUpstreamLane | 234 SourceStale | §10.7, §32.7 | Stale source, one code |
| 264 | ForecastBackdatedOrUnproven | 221 RegisteredAfterAvailability | §10.7, §32.7 | Late registration, one code |
| 702 | NonOpaqueJoinKey | 254 OdblJoinKeyViolation | §13.6, §32.7 | NonOpaqueJoinKey retired; §32's 254 (exit 7) |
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
| 507 | FaKeyConflict | GenerationLimit, HumanRoute, KeyReused, NotHead, PlanChanged, Unmapped |
| 508 | FaAuthorityRefusal | FaSide, PrincipalScope |
<!-- /GEN:reasons -->

### I.4 Sub-families (`refusal_families.toml` seed)

Every defined code is in one declared sub-family, and the sub-family carries the exit (ADJ-14, ADR-GUARD-02) and
the default recovery class (ADR-GUARD-05). A section that declares a sub-family only by description gets a
registry key here (H.3); the description stays the sub-family's `contents`. The first table lists the sub-families
only the sections declare; the DECL table below lists the ones this appendix declares or repeats.

<!-- GEN:seed -->
| Sub-family | Exit | Codes | Recovery (default; overrides) | Declared by |
|---|---|---|---|---|
| UNITS | 3 | 100–109 | Revise | §11.4 |
| LAW-STALE | 6 | 114 | Refresh* | §24.6 |
| CUSTODY | 3 | 120–129 | Revise* (Evidence: 124; HumanAct: 127–129; HumanAct*: 121) | §15.6 |
| SPACE | 3 | 130–139 | Revise* (Evidence: 132; HumanAct*: 130, 133, 138) | §18.6 |
| TRUST | 3 | 140–149 | Revise* | §20.6 |
| OPS | 3 | 150–159 | Revise* (Evidence: 154) | §16.11 |
| PRICE | 3 | 160–169 | Revise* | §17.6 |
| PN-PII | 7 | 175 | Terminal* | §19.6 |
| ASSET-STALE | 6 | 180, 183–184 | Refresh* | §21.6 |
| ASSET-DEGRADED | 4 | 182 | Evidence* | §21.6 |
| WORK-STALE | 6 | 186–187 | Refresh* | §22.6 |
| CAP-STALE | 6 | 190 | Refresh* | §23.6 |
| CAP-DOMAIN | 3 | 191, 193 | Revise* | §23.6 |
| CAP-DEGRADED | 4 | 192, 194 | Evidence* | §23.6 |
| CAP-VERIFY | 8 | 195 | Terminal* | §23.6 |
| EVIDENCE | 3 | 200–211 | Evidence (Revise: 207–208) | §11.4 |
| PII | 7 | 212–216 (spare 217–219) | Terminal | §11.4 |
| FCST | 3 | 220–229 | Evidence (Revise: 226–227, 229) | §11.4 |
| STALE | 6 | 230–234 | Refresh (Revise: 230) | §11.4 |
| VERIFY | 8 | 235–239 | Terminal (Refresh: 239) | §11.4 |
| LEDGER | 3 | 240–248 (spare 249) | Revise (Evidence: 240) | §11.4 |
| AUTH-SAFE | 7 | 301–313, 316–321, 323, 325–326, 328–341, 343–344, 347–349 | Terminal* (3 overrides: I.5) | §27.17 |
| AUTH-STALE | 6 | 314–315, 324, 327, 342 | Refresh* (Reconcile*: 315) | §27.17 |
| AUTH-USAGE | 2 | 322, 345–346 | Revise* | §27.17 |
| UTTER | 7 | 461–474 | Terminal* | §17.6, §27.17 |
| GUARD | 7 | 490–498 (spare 499) | Revise (HumanAct: 492) | §11.4 |
| SCOPE-VERIFY | 8 | 524–527 | Terminal* | §30.8 |
| MCP-SAFE | 7 | 545–547 | Terminal* (Revise: 545, 547) | §28.11 |
| MCP-VERIFY | 8 | 548–549 | Terminal* | §28.11 |
| GYM-SAFE | 7 | 601, 608, 614, 616, 618, 621–622, 643–645 (spare 646) | Terminal* | §26.16 |
| GYM-STALE | 6 | 602, 610, 625–627, 640–641 (spare 628–629, 642) | Refresh* | §26.16 |
| GYM-VERIFY | 8 | 603, 623, 647–649 | Terminal* | §26.16 |
| GYM-DOMAIN | 3 | 604–607, 609, 612–613, 615, 617, 619–620, 624, 630–639, 650 | Revise* (Terminal: 650) | §26.16 |
| GYM-USAGE | 2 | 611 | Revise* | §26.16 |
| ATLAS | 3 | 700–701, 703–709 (spare 710–719) | Revise* (Capability: 704, 709) | §13.6 |
| DEMAND | 3 | 720–729, 740–741 (spare 730–739, 742–749) | Revise* (Evidence: 724) | §14.6 |
<!-- /GEN:seed -->

**Declared here (L3; §11.5).** §29, §31, §32 and §33 give their codes' exits by group and delegate the
declaration to this appendix; GATE-REG-01 takes these rows as declared sub-families. Keys follow §27's
`<AREA>-<CLASS>` form with the area prefix of the section's own IDs (SUB, FSIM, DATA, FA, WORK); a key for a
sub-family a section names only by description inserts a qualifier (`SUB-LANE-SAFE`). The second table repeats,
with the same codes and exit, the sub-families §15–§32 declare for their R3-sourced codes, so the seed of
`refusal_families.toml` lists them in one place; the section's own declaration governs, and the owning section may
rename a key before GATE-REG-01 without changing its exit or codes. Ranges include each sub-family's spares.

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

Repeated from the sections that declare them (sub-families of R3-sourced codes):

| Sub-family | Exit | Codes | Declared for |
|---|---|---|---|
| LAW-DOMAIN | 3 | 110–113, 115–118 | §24.6 |
| PN | 3 | 170–174, 176–179 | §19.6 |
| WORK-DOMAIN | 3 | 185, 189, 196 | §22.6 |
| WORK-DEGRADED | 4 | 188, 197 | §22.6 |
| SVC | 3 | 199 | §17.6 |
| DATA-RIGHTS | 7 | 265–270 | §32.7 |
| DATA-EDITION | 3 | 271 | §32.7 |
| SUB-LANE-SAFE | 7 | 522 | §29.8 |
| SUB-RECOVERY-VERIFY | 8 | 523, 528–529 | §29.8 |
| FSIM-SURFACE-VERIFY | 8 | 542 | §31.10 |
| FSIM-CALIB-DEGRADED | 4 | 543 | §31.10 |
| FSIM-MEASURAND-DOMAIN | 3 | 544 | §31.10 |
| REMAINS | 3 | 750–769 | §15.6 |
| OPS-COORD | 3 | 770–789 | §16.11 |
<!-- /DECL:families -->

**Recovery seed (ADR-GUARD-05; R3-S16).** A code takes its section's per-code class, else its sub-family's
default where the section declares one (§11.4's table; §26.16 and §28.11 name per-code classes). Every other code
takes this appendix's seed until its section declares a class: by exit, 2 and 3 → `ReviseRequest`, 4 →
`ProduceEvidence`, 5 → `RetryIdentical`, 6 → `RefreshSnapshot`, 7 and 8 → `Terminal` (no bypass; the fix only
removes the violating content), 9 → `Reconcile` (an unknown external effect's sole next action). The rows below
replace the exit rule where a code's own fix shows a different path. A seed value prints with `*` in I.5; GATE-REG-01
requires every live code to resolve to one class, and `fix_cmd` stays null where the class offers no command.

<!-- DECL:recovery -->
| Sub-family or code | Recovery seed | Why |
|---|---|---|
| 315 | Reconcile | a lost revoke or claimed dispatch is resolved by `fdcare effect reconcile` (§27.17) |
| 331 | RequestHumanAct | the authorizing agent is determined by a human act packet (§27.7) |
| 338 | RequestHumanAct | a human collects consent: `ConsentCapture` (J row 12) |
| 340 | RequestHumanAct | an agent reaches a reserved act only through its packet for the holder (§27.7 rule 3) |
| 121 | RequestHumanAct | a human re-verifies identity: `IdentityVerified` packet (§15.6) |
| 130 | RequestHumanAct | a human designates the space saleable (§18.6) |
| 133 | RequestHumanAct | a human reviews the extraction before space state changes (§18.6) |
| 138 | RequestHumanAct | revenue waits on the completion attestation (§18.6) |
<!-- /DECL:recovery -->

Codes in no declared sub-family:

<!-- GEN:derived -->
| Block | Defining § | Codes by exit (`exit: codes`) |
|---|---|---|
| — | none | every defined code is in a declared sub-family |
<!-- /GEN:derived -->

### I.5 The catalog, sorted by code

Name is the CamelCase identifier where a section gives one, else the section's description. Exit is the
sub-family's. Recovery is the typed class (I.1 short forms; `*` = I.4 seed). § is the defining subsection (two when
two sections define the code). A cell ending in "…" is truncated; a fix cell's full text is listed after the
table.

<!-- GEN:catalog -->
| Code | Name | Exit | Sub-family | Recovery | § | Fix (`fix_cmd` or hint) |
|---|---|---|---|---|---|---|
| 100 | UnregisteredUnit | 3 | UNITS | Revise | 8.6 | `fdcare units dialect show <src>` |
| 101 | BasisMismatch | 3 | UNITS | Revise | 8.6 | names the field |
| 102 | SupportMismatch | 3 | UNITS | Revise | 8.6 | `fdcare support check …` |
| 103 | NonAdditiveAggregate | 3 | UNITS | Revise | 8.6 | mix rule |
| 104 | UnregisteredConversion | 3 | UNITS | Revise | 8.6 | `fdcare units cards` |
| 105 | CurrencyWithoutFx | 3 | UNITS | Revise | 8.6 | attach an FxClaim |
| 106 | MoneyBasisMismatch | 3 | UNITS | Revise | 8.6 | shows both bases |
| 107 | UndeclaredRounding | 3 | UNITS | Revise | 8.6 | names the site |
| 108 | AvailabilityLookahead | 3 | UNITS | Revise | 8.6 | re-run `--as-of` |
| 109 | CalendarMismatch | 3 | UNITS | Revise | 8.6 | `fdcare calendar show --site S` |
| 110 | RuleEditionMissing | 3 | LAW-DOMAIN | Evidence | 24.6 | Inspect topic/date, request a cited edition or… |
| 111 | EditionNotAdmittedInWorld | 3 | LAW-DOMAIN | Revise* | 24.6 | Verify the scoped edition or evaluate the… |
| 112 | AggregateWhereLawIsPerItem | 3 | LAW-DOMAIN | Revise* | 24.6 | Recompute per item under the pinned formula |
| 113 | JurisdictionUnsupported | 3 | LAW-DOMAIN | Capability | 24.6 | Inspect the coverage map and route the… |
| 114 | EditionStale | 6 | LAW-STALE | Refresh* | 24.6 | Reload the current edition with `rules show`, or obtain… |
| 115 | LawPriced | 3 | LAW-DOMAIN | Revise* | 24.6 | Make the requirement an admission bound, then recompute… |
| 116 | RuleConflictUnresolved | 3 | LAW-DOMAIN | HumanAct | 24.6 | Record the cited precedence or route the… |
| 117 | EditionNotYetInForce | 3 | LAW-DOMAIN | Revise* | 24.6 | Evaluate on the in-force edition, or plan the act… |
| 118 | ResolvingAuthorityNotRecognized | 3 | LAW-DOMAIN | Evidence | 24.6 | Obtain the resolution from the… |
| 120 | CustodyConservation | 3 | CUSTODY | Revise* | 15.6 | `fdcare custody trace --site S --day D` |
| 121 | IdentityChainBroken | 3 | CUSTODY | HumanAct* | 15.6 | `fdcare act packet <case> IdentityVerified <stage>`… |
| 122 | HoldingClockExceeded | 3 | CUSTODY | Revise* | 15.6 | `fdcare deadline list --case C` / "re-plan" |
| 123 | CoolerOverCapacity | 3 | CUSTODY | Revise* | 15.6 | `fdcare ops capacity show --site S` / "trade or surge… |
| 124 | DispositionPreconditionIndeterminate | 3 | CUSTODY | Evidence | 15.6 | `fdcare act status <case>` |
| 125 | DispositionMethodNotLawful | 3 | CUSTODY | Revise* | 15.6 | `fdcare rules show --jur J --topic disposition` |
| 126 | UnilateralCustodyLeg | 3 | CUSTODY | Revise* | 15.6 | `fdcare custody show <case>` / "receiver signs" |
| 127 | DecedentCustodyUnknown | 3 | CUSTODY | HumanAct | 15.6 | `fdcare act packet <F-…> DiscrepancyClosed` / "a… |
| 128 | RightToControlObjectionOpen | 3 | CUSTODY | HumanAct | 15.6 | `fdcare act status <case>` / "licensed human… |
| 129 | OpenIdentityDiscrepancy | 3 | CUSTODY | HumanAct | 15.6 | `fdcare discrepancy show <id>` |
| 130 | SpaceNotSaleable | 3 | SPACE | HumanAct* | 18.6 | `fdcare space propose-saleable`; a human designates |
| 131 | InventoryConservation | 3 | SPACE | Revise* | 18.6 | Open a reconciliation case; never plug or drop a right |
| 132 | SpaceAvailabilityNotVerified | 3 | SPACE | Evidence | 18.6 | `fdcare space reconcile plan`; new certificate |
| 133 | AssertionChangesSpaceState | 3 | SPACE | HumanAct* | 18.6 | Human review of the extraction first |
| 134 | RightDoubleIssue | 3 | SPACE | Revise* | 18.6 | `fdcare space show <id>`; open a DoubleSale case |
| 135 | InterOverCapacity | 3 | SPACE | Revise* | 18.6 | Choose another right or space |
| 136 | ContiguousReservationSplit | 3 | SPACE | Revise* | 18.6 | Reserve the whole lot or none |
| 137 | RemainingLifeFromInterments | 3 | SPACE | Revise* | 18.6 | Use `fdcare cemetery selloutclock` |
| 138 | PropertyRevenueBeforeDeliverable | 3 | SPACE | HumanAct* | 18.6 | Await the completion attestation |
| 139 | DepthOrderViolation | 3 | SPACE | Revise* | 18.6 | Use the deepest open rank, or prepare a disinterment… |
| 140 | TrustDepositShort | 3 | TRUST | Revise* | 20.6 | Open a case; `fdcare trust deposits --due-before D` |
| 141 | TrustAssetsAsEnterpriseCash | 3 | TRUST | Revise* | 20.6 | Show distributable and restricted cash apart |
| 142 | PrincipalSourceNotPermitted | 3 | TRUST | Revise* | 20.6 | `fdcare trust draw plan`; permitted legs only |
| 143 | IrrevocableRefund | 3 | TRUST | Revise* | 20.6 | Medicaid-irrevocable: no refund |
| 144 | PlugRow | 3 | TRUST | Revise* | 20.6 | Record the residual as `conflicted` |
| 145 | PreConstructionTrustShort | 3 | TRUST | Revise* | 20.6 | Deposit ≥ 40% (TX §712.063) before revenue |
| 146 | DistributionAboveCap | 3 | TRUST | Revise* | 20.6 | Reduce to the cap of the regime in force |
| 147 | CorpusUsedForFees | 3 | TRUST | Revise* | 20.6 | Pay fees from income |
| 148 | PooledInstrumentWithoutVerifiedEdit… | 3 | TRUST | Revise* | 20.6 | One instrument per cemetery |
| 149 | RelatedPartyTrustFlowAgentSet | 3 | TRUST | Revise* | 20.6 | The harness computes it; remove the setter |
| 150 | ReservationConflict | 3 | OPS | Revise* | 16.11 | `fdcare ops reservations --resource R` |
| 151 | ReservationReleasedReuse | 3 | OPS | Revise* | 16.11 | `fdcare ops plan --from-snapshot latest` |
| 152 | CapabilityMismatch | 3 | OPS | Revise* | 16.11 | `fdcare ops capacity show --class C` |
| 153 | InfeasibleItinerary | 3 | OPS | Revise* | 16.11 | `fdcare ops card <cand> --witness` |
| 154 | TradeCapacityUnconfirmed | 3 | OPS | Evidence | 16.11 | `fdcare ops trade status <order>` |
| 155 | NoAdmissibleFallback | 3 | OPS | Revise* | 16.11 | `fdcare ops plan --what surge` |
| 156 | OutsidePermittedEnvelope | 3 | OPS | Revise* | 16.11 | `fdcare rules show --jur J --topic air` |
| 157 | DuplicateCommitment | 3 | OPS | Revise* | 16.11 | `fdcare ops trade status <order>` |
| 158 | TransferPriceAsCost | 3 | OPS | Revise* | 16.11 | `fdcare ops plan --cost marginal` |
| 159 | HoldRenewalExceeded | 3 | OPS | Revise* | 16.11 | `fdcare ops lease show <reservation>` |
| 160 | PriceListNotInForce | 3 | PRICE | Revise* | 17.6 | `fdcare gpl show --location L --at T` |
| 161 | ItemNotOnList | 3 | PRICE | Revise* | 17.6 | Quote an item on the list in force, or route to staff |
| 162 | PricingGrainViolation | 3 | PRICE | Revise* | 17.6 | Price at (scope, item, date) via a published row |
| 163 | PackageOnlyList | 3 | PRICE | Revise* | 17.6 | Add itemized prices for every component |
| 164 | HandlingFeeOnFamilyGoods | 3 | PRICE | Revise* | 17.6 | Remove the fee line |
| 165 | UnpublishedPriceInConsumerPath | 3 | PRICE | Revise* | 17.6 | `fdcare gpl propose`; await `PublishPriceList` |
| 166 | TieInWithoutRequirement | 3 | PRICE | Revise* | 17.6 | Unbundle, or cite a published requirement |
| 167 | PriceListDraftIncomplete | 3 | PRICE | Revise* | 17.6 | Attach what the checklist edition names… |
| 168 | PriceListScopeOverlap | 3 | PRICE | Revise* | 17.6 | Supersede the list in force for that scope and kind |
| 169 | PriceKindMismatch | 3 | PRICE | Revise* | 17.6 | Terms: `fdcare preneed contracts show <id>`; else quote |
| 170 | ObligationNotPostedAtTrigger | 3 | PN | Revise* | 19.6 | Post the obligation with the action |
| 171 | RulePackRefMissingAtSale | 3 | PN | Revise* | 19.6 | `fdcare rules show --jur J --date D` |
| 172 | CancellationRightObstructed | 3 | PN | Revise* | 19.6 | `fdcare preneed cancel quote` |
| 173 | ReplacementRuleIndeterminate | 3 | PN | Evidence | 19.6 | No replacement until a rule row |
| 174 | InsuranceFaceAsCash | 3 | PN | Revise* | 19.6 | Off-balance memo; cash on proceeds only |
| 175 | CohortKeyPiiField | 7 | PN-PII | Terminal* | 19.6 | Age band + sex only |
| 176 | PaymentAllocationInvalid | 3 | PN | Revise* | 19.6 | Cite a valid award or commitment; `benefits show` |
| 177 | ProductNotAdmissible | 3 | PN | Revise* | 19.6 | `fdcare rules show --jur J --topic product` |
| 178 | PaymentRecipientNotEntitled | 3 | PN | Revise* | 19.6 | `fdcare preneed settle show --contract C` |
| 179 | MaturityMatchUnattested | 3 | PN | HumanAct | 19.6 | `fdcare preneed match propose`; a human attests |
| 180 | AssetEvidenceStale | 6 | ASSET-STALE | Refresh* | 21.6 | Refresh work order and meter cut, then run asset… |
| 182 | AssetAvailabilityUnknown | 4 | ASSET-DEGRADED | Evidence* | 21.6 | Reconcile return evidence and list… |
| 183 | AssetServiceConflict | 6 | ASSET-STALE | Refresh* | 21.6 | Reload affected calendar versions and recheck… |
| 184 | UsageClockConflict | 6 | ASSET-STALE | Refresh* | 21.6 | Reconcile epoch, meter and source observation |
| 185 | WorkforceCoverageInfeasible | 3 | WORK-DOMAIN | Revise* | 22.6 | Inspect gaps, propose qualified relief or… |
| 186 | CredentialEvidenceStale | 6 | WORK-STALE | Refresh* | 22.6 | Refresh issuer and scope evidence and rerun… |
| 187 | WorkforceVersionConflict | 6 | WORK-STALE | Refresh* | 22.6 | Reload the calendar and recompute the whole… |
| 188 | WorkforceRuleIndeterminate | 4 | WORK-DEGRADED | Evidence* | 22.6 | Return incomplete coverage and inspect… |
| 189 | ShiftBoundaryViolation | 3 | WORK-DOMAIN | Revise* | 22.6 | Move or reassign the linked duties within… |
| 190 | CapitalSnapshotStale | 6 | CAP-STALE | Refresh* | 23.6 | Rebase and rerun the comparison at current versions |
| 191 | CapitalFundingScopeMismatch | 3 | CAP-DOMAIN | Revise* | 23.6 | Identify unrestricted funds or revise the… |
| 192 | CapitalPrerequisiteUnresolved | 4 | CAP-DEGRADED | Evidence* | 23.6 | Request missing permit, instrument or… |
| 193 | CapitalPlanInfeasible | 3 | CAP-DOMAIN | Revise* | 23.6 | Hold and inspect binding capacity or liquidity |
| 194 | DiligenceSupportUnknown | 4 | CAP-DEGRADED | Evidence* | 23.6 | Run scoped evidence review and preserve… |
| 195 | CapitalReconciliationMismatch | 8 | CAP-VERIFY | Terminal* | 23.6 | Trace opposing legs and opening/closing… |
| 196 | ExposureLimitInfeasible | 3 | WORK-DOMAIN | Revise* | 22.6 | Reassign, shorten or move the task, or restore… |
| 197 | ExposureBoundUnsupported | 4 | WORK-DEGRADED | Evidence* | 22.6 | Schedule the measurement or control check… |
| 199 | ServicePromiseDropped | 3 | SVC | Revise* | 17.6 | `fdcare service check --case C --plan P`; amend |
| 200 | NoClaimInDomain | 3 | EVIDENCE | Evidence | 7.5 | names the validity edge; `fdcare claim why <id>` |
| 201 | NotObservable | 3 | EVIDENCE | Evidence | 7.5 | names the effort that would observe it |
| 202 | NonIdentifiable | 3 | EVIDENCE | Evidence | 7.5 | names the separating measurement; `fdcare claim why <id>` |
| 203 | OutsideAoa | 3 | EVIDENCE | Evidence | 7.5 | a reference class whose area covers the case: fdcare refclass… |
| 204 | CalibrationRequired | 3 | EVIDENCE | Evidence | 7.5 | calibration comes only from the forecast record (NL-8… |
| 205 | AssertionCannotChangeState | 3 | EVIDENCE | Evidence | 7.5 | independent evidence or the named phase record… |
| 206 | RedactedInput | 3 | EVIDENCE | Evidence | 7.5 | use a coarser aggregate: fdcare support check … --to <… |
| 207 | MeasurandFamilyMix | 3 | EVIDENCE | Revise | 7.5 | keep the families apart; only a registered renderer… |
| 208 | ClaimWorldMismatch | 3 | EVIDENCE | Revise | 7.5 | use a claim from the verb's world; `fdcare world show` |
| 209 | AbsenceNotEvidence | 3 | EVIDENCE | Evidence | 7.5 | `fdcare claim absence <id>` shows the extent, q_min… |
| 210 | ThirdPartyEvidenceMissing | 3 | EVIDENCE | Evidence | 11.4 | attach the trustee or bank statement; the item… |
| 211 | AssertionAsLaw | 3 | EVIDENCE | Evidence | 11.4 | cite a verified edition: fdcare rules show --jur J… |
| 212 | PiiInSharedFixture | 7 | PII | Terminal | 11.4 | replace the value with a synthetic id; personal data never… |
| 213 | PiiToFa | 7 | PII | Terminal | 11.4 | the manifest carries institutions and digests only; personal data… |
| 214 | ConfidentialityJoinViolated | 7 | PII | Terminal | 11.4 | the label is derived as the join (NL-7), never… |
| 215 | PiiInRegister | 7 | PII | Terminal | 11.4 | write the `TenantDecedentKey` only; personal data stay in the… |
| 216 | MetadataUnlabelled | 7 | PII | Terminal | 11.4 | attach the protected label, purpose and retention class… |
| 220 | UnregisteredForecast | 3 | FCST | Evidence | 10.7 | fdcare forecast register …; past outputs stay … |
| 221 | RegisteredAfterAvailability | 3 | FCST | Evidence | 10.7 | register before the next release (shown) |
| 222 | BaselineMissing | 3 | FCST | Evidence | 10.7 | `fdcare forecast register … --baseline B` / "B:… |
| 223 | PrecisionPolicyUnmet | 3 | FCST | Evidence | 10.7 | shows the named precision floor, its reason, actual… |
| 224 | HindcastAsProspective | 3 | FCST | Evidence | 10.7 | hindcasts admit models only |
| 225 | UnwitnessedForGate | 3 | FCST | Evidence | 10.7 | kept descriptive; witness or cutoff bound missing or… |
| 226 | PooledAuthorsOrLanes | 3 | FCST | Revise | 10.7 | `fdcare forecast score <id> --author A` / "or `--lane L`… |
| 227 | MixedTestRegime | 3 | FCST | Revise | 10.7 | split into an e-process study and a fixed-n study |
| 228 | ScoreOutsideLossSpan | 3 | FCST | Evidence | 10.7 | declare a covering span, or an admissible domain… |
| 229 | SkillClaimWording | 3 | FCST | Revise | 10.7 | use the honesty-loop wording |
| 230 | ForecastAmendmentForbidden | 6 | STALE | Revise | 10.7 | register a separate record on the same question |
| 231 | StaleBasis | 6 | STALE | Refresh | 12.5 | recompute at a fresh anchor; names the superseded dependency |
| 232 | DanglingReference | 6 | STALE | Refresh | 12.5 | names the unresolvable id and its anchor |
| 233 | StaleAnchor | 6 | STALE | Refresh | 12.5 | `fdcare ledger head` |
| 234 | SourceStale | 6 | STALE | Refresh | 10.7 | only gate-eligible scoring or resolution refuses; fdcare tape… |
| 235 | DigestMismatch | 8 | VERIFY | Terminal | 12.5 | never repaired in place; `fdcare ledger verify --cell C` |
| 236 | ReplayDivergence | 8 | VERIFY | Terminal | 12.5 | shows the first diverging kernel and its class |
| 237 | EnvelopeFlagViolation | 8 | VERIFY | Terminal | 12.5 | output quarantined (G-ENV-1) |
| 238 | ForgedComputedField | 8 | VERIFY | Terminal | 12.5 | colour, state, calibration or eligibility arrived… |
| 239 | WitnessInvalid | 8 | VERIFY | Refresh | 12.5 | re-anchor; the batch stays gate-ineligible |
| 240 | ConflictedSources | 3 | LEDGER | Evidence | 7.5 | opens a reconciliation case; `fdcare claim trace <id>`… |
| 241 | DeterminismClassInsufficient | 3 | LEDGER | Revise | 12.5 | re-run in the required class, or use stored… |
| 242 | KernelUnregistered | 3 | LEDGER | Revise | 12.5 | add the `registries/kernels.toml` row by bead |
| 243 | ProjectionAsAuthority | 3 | LEDGER | Revise | 12.5 | cite the ledger record and high-water mark |
| 244 | CrossWorldMerge | 3 | LEDGER | Revise | 12.5 | worlds never merge (INV-P3) |
| 245 | ProvenanceIncomplete | 3 | LEDGER | Revise | 12.5 | names the missing transform, input or DocRef |
| 246 | KeySpaceMismatch | 3 | LEDGER | Revise | 9.5 | `fdcare key show <id>` lists the key space and its… |
| 247 | NullContractInvalid | 3 | LEDGER | Revise | 10.7 | declare a conditional null, filtration, λ sign and error… |
| 248 | NonCanonicalScalar | 3 | LEDGER | Revise | 12.5 | names the field and FMT-SCALAR-1 rule: NaN, infinity… |
| 250 | SourceUnregisteredOrMissing | 3 | DATA-DOMAIN | Revise* | 32.7 | `fdcare data snapshot --source <id>` |
| 251 | VintageManifestCorrupt | 8 | DATA-VERIFY | Terminal* | 32.7 | `fdcare data reconcile --source <id>` |
| 252 | PopVintageMissing | 3 | DATA-DOMAIN | Revise* | 32.7 | `fdcare data status` names the pop vintage |
| 253 | OdblCrossLayerTaint | 7 | DATA-SAFE | Terminal* | 32.7 | `fdcare data snapshot --lane odbl --source <id>` |
| 254 | OdblJoinKeyViolation | 7 | DATA-SAFE | Terminal* | 32.7 | Remap via opaque `SiteId`/`OriginId` |
| 255 | WonderSuppressionViolation | 7 | DATA-SAFE | Terminal* | 32.7 | Emit `Suppressed { lo: 0, hi: 9 }` |
| 256 | InternalT2ExportBlocked | 7 | DATA-SAFE | Terminal* | 32.7 | Export approved aggregate moments only |
| 257 | ExcludedT3SourceBlocked | 7 | DATA-SAFE | Terminal* | 32.7 | Drop T3 source; inspect `fdcare data gaps` |
| 258 | PiiDetectedAtIngest | 7 | DATA-SAFE | Terminal* | 32.7 | Run `G-PII-INGEST` pre-persistence strip |
| 259 | DistributionRiderBlocked | 7 | DATA-SAFE | Terminal* | 32.7 | Keep internal (ODR-07: internal through M4) |
| 260 | UnlicensedSourceQuarantined | 7 | DATA-SAFE | Terminal* | 32.7 | Confirm or re-read terms |
| 261 | ComparableBaseSpliceBlocked | 3 | DATA-DOMAIN | Revise* | 32.7 | Use one base year; never splice |
| 262 | UnobservedAttributeImputed | 3 | DATA-DOMAIN | Revise* | 32.7 | `fdcare data gaps --attribute <a>` |
| 265 | RightsLabelWeakened | 7 | DATA-RIGHTS | Terminal* | 32.7 | `fdcare data rights show --artifact <digest>` |
| 266 | OdblLineageMissing | 7 | DATA-RIGHTS | Terminal* | 32.7 | Record the FMT-LINEAGE-1 node; `data rights show` |
| 267 | OdblReleaseBundleMissing | 7 | DATA-RIGHTS | Terminal* | 32.7 | `fdcare data release plan --odbl-bundle` |
| 268 | ReleaseFieldUnassessed | 7 | DATA-RIGHTS | Terminal* | 32.7 | `fdcare data release plan` names each field |
| 269 | ReleaseTimingDataDependent | 7 | DATA-RIGHTS | Terminal* | 32.7 | Release at the published calendar slot |
| 270 | ImportWithoutReview | 7 | DATA-RIGHTS | Terminal* | 32.7 | A human runs `fdcare data import review` |
| 271 | EditionRuleMismatch | 3 | DATA-EDITION | Revise* | 32.7 | Re-read the cell under its vintage's edition |
| 301 | Cross-tenant data (G-TENANT) | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare coi check <effect>` |
| 302 | G-WALL-NY | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare coi check <effect>` |
| 303 | Self-marking (G-SCORE) | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare coi check <effect>` / "an independent… |
| 304 | No token | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare mandate request …` / "a principal grants" |
| 305 | Over mandate | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare mandate show <id>` / "a principal widens it or… |
| 306 | Mandate expired | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare mandate request --renew <id>` |
| 307 | Needs a per-effect approval bound t… | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare effect status <effect>` |
| 308 | World mismatch or implicit Real | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare world list` / "name the world… |
| 309 | Veto window open | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare effect status <effect>` / "the window closes… |
| 310 | Plan deviation | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare plan line propose …` / "a principal ratifies" |
| 311 | Authd separation unproven | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare doctor --component authd` / "an… |
| 312 | Structuring | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare plan line propose …` / "a principal ratifies the… |
| 313 | Over headroom | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare whatif <effect> --dry-run` / "a principal… |
| 314 | Intent changed from `Reserved` | 6 | AUTH-STALE | Refresh* | 27.17 | `fdcare effect withdraw <effect>`… |
| 315 | Dispatch claimed or revoke lost | 6 | AUTH-STALE | Reconcile* | 27.17 | `fdcare effect reconcile <effect>`… |
| 316 | Receipt carries no release authority | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare robot-docs autonomy` |
| 317 | Authority cannot waive a hard item | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare act status <case>` / "a… |
| 318 | SoD violation | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "an independent role acts (§27.10)" |
| 319 | Use outside the registered purpose… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "the refusal names the… |
| 320 | Agent authorship of a public-lane r… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "a human authors it" |
| 321 | Attenuation violation | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare mandate show <id>` / "the parent… |
| 322 | Verb outside the milestone allowlist | 2 | AUTH-USAGE | Revise* | 27.17 | `fdcare capabilities --json` |
| 323 | Untrusted text in command position | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "pass it as data; use… |
| 324 | Quote expired | 6 | AUTH-STALE | Refresh* | 27.17 | `fdcare effect prepare …` / "a fresh quote" |
| 325 | Real closed | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare world list` / "Real stays closed through M4" |
| 326 | Class not mandatable | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare effect status <effect>` / "a principal… |
| 327 | Lease lapsed | 6 | AUTH-STALE | Refresh* | 27.17 | `fdcare effect reserve <effect>` / "a fresh reservation" |
| 328 | `Unknown` closed without adapter fi… | 7 | AUTH-SAFE | Terminal* | 27.17 | fdcare effect reconcile <effect… |
| 329 | Execute in Replay or Shadow | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare world show` / "Replay and Shadow… |
| 330 | Performer licence unknown, stale, o… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "refresh the binding in… |
| 331 | Authorizing agent unknown or contes… | 7 | AUTH-SAFE | HumanAct* | 27.17 | fdcare act packet <case>… |
| 332 | Active interlock at the release att… | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare act status <case>` |
| 333 | Override without a reason or named… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "authd override needs both" |
| 334 | Discretionary standing block attemp… | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare advisory raise …` |
| 335 | Mandate chain over 64 caveats or de… | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare mandate show <id>` |
| 336 | Feature not on the outreach or lead… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "remove the feature" |
| 337 | Caller attribute supplied to a pric… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "quote by location and… |
| 338 | Outbound contact without recorded c… | 7 | AUTH-SAFE | HumanAct* | 27.17 | none / "a human collects consent" |
| 339 | Legacy third-party caveat in a mand… | 7 | AUTH-SAFE | Terminal* | 27.17 | fdcare mandate request --renew… |
| 340 | ReservedActByAgent | 7 | AUTH-SAFE | HumanAct* | 27.17 | `fdcare act packet <subject> <ActId>` |
| 341 | HumanAct token reused or rebound, o… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "request a new token" |
| 342 | Packet changed after the human acte… | 6 | AUTH-STALE | Refresh* | 27.17 | `fdcare act status <H-…>` / "… |
| 343 | Interlock clear without its named e… | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare why <interlock>` |
| 344 | Withdrawal or amendment of another… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "withdraw only your own… |
| 345 | No world bound for a domain verb | 2 | AUTH-USAGE | Revise* | 27.17 | `fdcare world list` |
| 346 | Unknown verb, flag or id (nearest m… | 2 | AUTH-USAGE | Revise* | 27.17 | edit-distance-1 non-mutating… |
| 347 | Delegated principal lacks exact rol… | 7 | AUTH-SAFE | Terminal* | 27.17 | `fdcare mandate show <id>` |
| 348 | Output above the reader's label (w… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / label: "request a… |
| 349 | Quarantined agent draft used as evi… | 7 | AUTH-SAFE | Terminal* | 27.17 | none / "a human supplies… |
| 461 | Price not from the GPL in force | 7 | UTTER | Terminal* | 27.17 | `fdcare gpl show --location L --at T` |
| 462 | Legal-requirement statement, which… | 7 | UTTER | Terminal* | 27.17 | none / "a licensed director answers" |
| 463 | Package price without the itemized… | 7 | UTTER | Terminal* | 27.17 | fdcare gpl quote --location L --item… |
| 464 | Custody instruction on an automated… | 7 | UTTER | Terminal* | 27.17 | fdcare act packet <case>… |
| 465 | Automation not disclosed | 7 | UTTER | Terminal* | 27.17 | `fdcare utter draft --template T --slots <file>`… |
| 466 | Recording without consent | 7 | UTTER | Terminal* | 27.17 | `fdcare consent show --party K` / "a human… |
| 467 | Two quotes differ | 7 | UTTER | Terminal* | 27.17 | `fdcare gpl diff <a> <b>` / "a pricing incident is open" |
| 468 | Quiet period | 7 | UTTER | Terminal* | 27.17 | `fdcare consent show --party K` returns the quiet period |
| 469 | FreeTextToConsumerChannel | 7 | UTTER | Terminal* | 17.6 | `fdcare utter draft --template …`, or a staff… |
| 470 | OutboundAiVoiceWithoutConsent | 7 | UTTER | Terminal* | 17.6 | A human captures consent; fdcare consent… |
| 471 | VulnerabilityTaintInCommercialUse | 7 | UTTER | Terminal* | 17.6 | Route the signal to service only |
| 472 | RelationshipToInterredAttribute | 7 | UTTER | Terminal* | 17.6 | Use physical tier attributes only |
| 473 | PriceFeatureOutsideAllowlist | 7 | UTTER | Terminal* | 17.6 | Read `MarketPriceFeatures` only |
| 474 | UnpublishedDocInConsumerSlot | 7 | UTTER | Terminal* | 17.6 | A human attests `publish-consumer-doc`, or… |
| 490 | NoClaimWording | 7 | GUARD | Revise | 11.4 | `fdcare robot-docs lexicon` lists permitted forms; the claim… |
| 491 | UnbudgetedUnknowns | 7 | GUARD | Revise | 11.4 | attach one UuTerm; each ε cites a RefClassId (fdcare… |
| 492 | DeterminationRequiresHuman | 7 | GUARD | HumanAct | 11.4 | a human holder decides; fdcare act packet <… |
| 493 | IndeterminateRenderedAsNumber | 7 | GUARD | Revise | 11.4 | render the state; `fdcare claim why <id>` names… |
| 494 | NakedNumber | 7 | GUARD | Revise | 11.4 | emit a Claim with unit, support, as-of and class; fdcare claim… |
| 495 | CategoryAsNumber | 7 | GUARD | Revise | 11.4 | render the `Category` as its typed value, never a number or… |
| 496 | CounterfactualAsObserved | 7 | GUARD | Revise | 11.4 | a CRN-paired `SealedWorld` branch, or `Elicited`… |
| 497 | RequirementAsNumber | 7 | GUARD | Revise | 11.4 | render the outcome as `Met`, `NotMet` or `Indeterminate` |
| 498 | ObservationalAsInterventional | 7 | GUARD | Revise | 11.4 | cite the assignment record, or render an… |
| 501 | FaRefusalRelayed | 8 | FA-VERIFY | Terminal* | 33.8 | read FA's reason; fix the named input |
| 502 | SummaryHeldPrepared | 4 | FA-DEGRADED | Evidence* | 33.8 | attach the document; review |
| 503 | PerContractPosting | 3 | FA-DOMAIN | Revise* | 33.8 | recompile reviewed summaries |
| 504 | EntityPlanOverBudget | 3 | FA-DOMAIN | Revise* | 33.8 | repack (below) |
| 505 | EntityOutsideLifeSpan | 3 | FA-DOMAIN | Revise* | 33.8 | correct date/entity or activation |
| 506 | FaOutcomeUnknown | 9 | FA-UNKNOWN | Reconcile* | 33.8 | `fdcare fa reconcile --key` |
| 507 | FaKeyConflict | 6 | FA-STALE | Refresh* | 33.8 | compare; reviewed fix |
| 508 | FaAuthorityRefusal | 7 | FA-SAFE | Terminal* | 33.8 | approved Adjusting entry |
| 509 | FaUnavailable | 5 | FA-IO | Retry* | 33.8 | the outbox holds; retry |
| 510 | RuntimeIdNotUnique | 8 | SUB-VERIFY | Terminal* | 29.8 | drop or airlock it |
| 511 | CxOutsideRuntime | 8 | SUB-VERIFY | Terminal* | 29.8 | take `KernelCtl` |
| 512 | BannedDependency | 8 | SUB-VERIFY | Terminal* | 29.8 | its airlock row |
| 513 | StackLockDrift | 6 | SUB-STALE | Refresh* | 29.8 | `xtask stack drift` |
| 514 | AirlockDigestMismatch | 8 | SUB-VERIFY | Terminal* | 29.8 | rebuild at the pin |
| 515 | AirlockUnavailable | 5 | SUB-IO | Retry* | 29.8 | the lane default |
| 516 | AirlockOutcomeUnknown | 9 | SUB-UNKNOWN | Reconcile* | 29.8 | reconcile by digest |
| 517 | CrossingUnlisted | 3 | SUB-DOMAIN | Revise* | 29.8 | a listed format or ADR |
| 518 | CloseWithoutQuiescence | 6 | SUB-STALE | Refresh* | 29.8 | retry after quiescence |
| 519 | LegacyCaveatRefused | 7 | SUB-SAFE | Terminal* | 29.8 | protected delegation |
| 520 | MediaOutputAsAuthority | 7 | SUB-SAFE | Terminal* | 29.8 | two-key review |
| 521 | RiderGateClosed | 7 | SUB-SAFE | Terminal* | 29.8 | ruling (OPEN-LIC-1a) |
| 522 | LaneCapabilityDenied | 7 | SUB-LANE-SAFE | Terminal* | 29.8 | envelope row |
| 523 | RecoveryCheckpointIncomplete | 8 | SUB-RECOVERY-VERIFY | Terminal* | 29.8 | older one |
| 524 | NotOnAllowlist | 8 | SCOPE-VERIFY | Terminal* | 30.8 | wait, or draft an amendment |
| 525 | LayerBackEdge | 8 | SCOPE-VERIFY | Terminal* | 30.8 | move the type down |
| 526 | ContractIncomplete | 8 | SCOPE-VERIFY | Terminal* | 30.8 | the named heading |
| 527 | LiftDrift | 8 | SCOPE-VERIFY | Terminal* | 30.8 | a new lift row or analogue |
| 528 | ColumnArtifactRejected | 8 | SUB-RECOVERY-VERIFY | Terminal* | 29.8 | rebuild it |
| 529 | ClosureNotReproducible | 8 | SUB-RECOVERY-VERIFY | Terminal* | 29.8 | archive the gap |
| 530 | CardPinMismatch | 6 | FSIM-STALE | Refresh* | 31.10 | `xtask cards sync` |
| 531 | CardBasisUnmapped | 3 | FSIM-DOMAIN | Revise* | 31.10 | add the mapping row |
| 532 | CardIncompleteForLaw | 3 | FSIM-DOMAIN | Revise* | 31.10 | the missing claims |
| 533 | OutsideValidityBox | 3 | FSIM-DOMAIN | Revise* | 31.10 | nearest in-box point |
| 534 | SurfaceProvenanceMismatch | 6 | FSIM-STALE | Refresh* | 31.10 | re-run at the pin |
| 535 | UpstreamCardNotLanded | 6 | FSIM-STALE | Refresh* | 31.10 | the labelled twin id |
| 536 | RestrictedCardExported | 7 | FSIM-SAFE | Terminal* | 31.10 | keep it local |
| 537 | CertificationWording | 3 | FSIM-DOMAIN | Revise* | 31.10 | the no-claim text |
| 538 | WorkerUnavailable | 5 | FSIM-IO | Retry* | 31.10 | the recorded surface |
| 539 | CardRowMalformed | 8 | FSIM-VERIFY | Terminal* | 31.10 | pack, line and field |
| 540 | PhysicsAsLegalEvidence | 7 | FSIM-SAFE | Terminal* | 31.10 | sensor or custody record |
| 541 | GymCallsWorker | 8 | FSIM-VERIFY | Terminal* | 31.10 | the recorded surface |
| 542 | SurfaceEncodingInvalid | 8 | FSIM-SURFACE-VERIFY | Terminal* | 31.10 | re-emit at v2 |
| 543 | CalibrationUnbounded | 4 | FSIM-CALIB-DEGRADED | Evidence* | 31.10 | ≥ k residuals |
| 544 | MeasurandMismatch | 3 | FSIM-MEASURAND-DOMAIN | Revise* | 31.10 | bound measurand |
| 545 | Tool outside the effective scope in… | 7 | MCP-SAFE | Revise | 28.11 | `fdcare capabilities --json` |
| 546 | Excluded verb over MCP (attest, adm… | 7 | MCP-SAFE | Terminal | 28.11 | none / "use authd's CLI" |
| 547 | Grant flag over MCP | 7 | MCP-SAFE | Revise | 28.11 | none / "drop it; scope comes from the mandate" |
| 548 | Request bypassed the shared validat… | 8 | MCP-VERIFY | Terminal | 28.11 | none / "sidecar defect" |
| 549 | MCP projection differs from the reg… | 8 | MCP-VERIFY | Terminal | 28.11 | fdcare doctor --component… |
| 601 | Truth, persona-parameter or canary… | 7 | GYM-SAFE | Terminal* | 26.16 | `fdcare gym task show <T>` |
| 602 | Scored before commit | 6 | GYM-STALE | Refresh* | 26.16 | `fdcare gym qualify --quote Q --key K` commits… |
| 603 | Cluster reused | 8 | GYM-VERIFY | Terminal* | 26.16 | none / "harness defect" |
| 604 | No family digest | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym task show <T>` / "cite the family digest" |
| 605 | State outside domain | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym artifact compile <src>` / "add a hook… |
| 606 | Infeasible action | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "the refusal names the limit and a feasible… |
| 607 | Requirement `Indeterminate` | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare rules show --jur J --topic T`… |
| 608 | Horizon or sealed-parameter leak | 7 | GYM-SAFE | Terminal* | 26.16 | none / "hidden by design" |
| 609 | Caller-supplied mark | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "omit it; the harness oracle marks… |
| 610 | Aggregate before close | 6 | GYM-STALE | Refresh* | 26.16 | fdcare gym status or fdcare gym campaign… |
| 611 | Off the TaskContract | 2 | GYM-USAGE | Revise* | 26.16 | `fdcare gym task show <T>` / "tighten only" |
| 612 | Task ineligible | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym task show <T>` (eligibility) |
| 613 | Insufficient power | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym estimate` |
| 614 | Α-ledger reset | 7 | GYM-SAFE | Terminal* | 26.16 | `fdcare gym estimate --artifact D --task T` / "continue… |
| 615 | Claim exceeds its lane | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym receipt explain <REQ>` / "claim… |
| 616 | Caller-chosen cluster or seed | 7 | GYM-SAFE | Terminal* | 26.16 | none / "omit them; the sealer draws" |
| 617 | BL-7 outside KA | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym slate show` / "BL-7 runs in KA worlds only" |
| 618 | Sealer separation absent | 7 | GYM-SAFE | Terminal* | 26.16 | `fdcare doctor --component sealer` |
| 619 | No held-out lineage | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "register a holdout, or stay in discovery" |
| 620 | Truth member not admitted | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "the disclosure court admits it (§25.… |
| 621 | Parameter not agent-settable (rate… | 7 | GYM-SAFE | Terminal* | 26.16 | none / "the harness fixes it" |
| 622 | Snapshot or restore in evaluation | 7 | GYM-SAFE | Terminal* | 26.16 | none / "restore is discovery only" |
| 623 | Foil beats reference | 8 | GYM-VERIFY | Terminal* | 26.16 | none / "harness defect" |
| 624 | Interpreter limit | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym artifact compile <src>` / "`what` names… |
| 625 | Request key reused with a changed d… | 6 | GYM-STALE | Refresh* | 26.16 | fdcare gym status or fdcare… |
| 626 | Campaign not open, or closed | 6 | GYM-STALE | Refresh* | 26.16 | fdcare gym status or fdcare gym… |
| 627 | Stale quote | 6 | GYM-STALE | Refresh* | 26.16 | `fdcare gym estimate --artifact D --task T` |
| 630 | Verb-written state field lacks a te… | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "tag the field" |
| 631 | Rival not in the frozen library | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym slate show` / "name a… |
| 632 | Candidate lineage matches a frozen… | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "a frozen rival is never a… |
| 633 | Context outside the certificate's t… | 3 | GYM-DOMAIN | Revise* | 26.16 | `fdcare gym receipt show <REQ>`… |
| 634 | Slate's BL-2 fails the lawful check | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "§24 GATE-LAW-LAWFUL-BL2" |
| 635 | RequirementInfeasible | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "the task family is re-specified (§24)" |
| 636 | Reserved-act row has no generated a… | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "the act stays reserved" |
| 637 | Score reads SimFold, GAAP or a tax… | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "S reads cash and harness… |
| 638 | Task registers no rival lawful cont… | 3 | GYM-DOMAIN | Revise* | 26.16 | none / "the task contract adds… |
| 639 | Inference contract or manifest miss… | 3 | GYM-DOMAIN | Revise | 26.16 | `fdcare gym task show <T>` |
| 640 | Equivalent resubmission inside the… | 6 | GYM-STALE | Refresh* | 26.16 | `fdcare act status <H-…>` / "wait… |
| 641 | Slate, rivals or lineage changed af… | 6 | GYM-STALE | Refresh* | 26.16 | `fdcare gym campaign list` |
| 643 | Model call inside confirmation | 7 | GYM-SAFE | Terminal* | 26.16 | none / "confirmation makes 0 model… |
| 644 | Operator-to-operator channel in a l… | 7 | GYM-SAFE | Terminal* | 26.16 | none / "league worlds have no… |
| 645 | Strategic call outside a registered… | 7 | GYM-SAFE | Terminal | 26.16 | none / "registered events only… |
| 647 | Mark oracle shares the candidate's… | 8 | GYM-VERIFY | Terminal* | 26.16 | none / "harness defect" |
| 648 | Exactly-once cash/mark check failed | 8 | GYM-VERIFY | Terminal* | 26.16 | none / "harness defect" |
| 649 | Determinism-class replay mismatch | 8 | GYM-VERIFY | Terminal* | 26.16 | `fdcare doctor --component pins` |
| 650 | Decomposed certificate disabled by… | 3 | GYM-DOMAIN | Terminal | 26.16 | none / "the whole-company… |
| 700 | UnknownAttributeNoNumber | 3 | ATLAS | Revise* | 13.6 | `fdcare atlas gaps --attr <a>` |
| 701 | SilentMerge | 3 | ATLAS | Revise* | 13.6 | `fdcare atlas sameas propose <a> <b> --evidence <ref>` |
| 703 | MixedRoutingLanes | 3 | ATLAS | Revise* | 13.6 | `fdcare atlas catchment show <def> --lane O` |
| 704 | RoutingLaneOutOfCoverage | 3 | ATLAS | Capability | 13.6 | `fdcare atlas catchment show <def> --lane O` |
| 705 | CatchmentDefMismatch | 3 | ATLAS | Revise* | 13.6 | `fdcare atlas catchment diff <a> <b>` |
| 706 | ArchetypeTransferUnclassed | 3 | ATLAS | Revise* | 13.6 | `fdcare atlas node show <site>` |
| 707 | UnregisteredSiteFilter | 3 | ATLAS | Revise* | 13.6 | `fdcare atlas rules list` |
| 708 | OrgIdentifierSiteMerge | 3 | ATLAS | Revise* | 13.6 | `fdcare atlas relation show <site>` |
| 709 | RoutingUseUnqualified | 3 | ATLAS | Capability | 13.6 | `fdcare atlas lane show <lane> --use <u>` |
| 720 | OutsideOptionOmitted | 3 | DEMAND | Revise* | 14.6 | `fdcare demand share show --def <h>` / "keep A₀" |
| 721 | StaleLaneAsCurrent | 3 | DEMAND | Revise* | 14.6 | `fdcare demand lanes` / "render `Stale` with last… |
| 722 | ShareSupportTooFine | 3 | DEMAND | Revise* | 14.6 | `fdcare demand share show --def <h> --support cluster` |
| 723 | DemandSupportRefused | 3 | DEMAND | Revise* | 14.6 | `fdcare demand show --geo G --basis B` / "project… |
| 724 | MixLawfulnessUnknown | 3 | DEMAND | Evidence | 14.6 | `fdcare rules show --jur J` |
| 725 | VintageUnnamed | 3 | DEMAND | Revise* | 14.6 | `fdcare demand vintage list` |
| 726 | ExposureVintageMismatch | 3 | DEMAND | Revise* | 14.6 | `fdcare demand show --geo G` |
| 727 | IncoherentCountDraw | 3 | DEMAND | Revise* | 14.6 | `fdcare demand spawn check <w>` |
| 728 | ReliabilityRuleUnnamed | 3 | DEMAND | Revise* | 14.6 | `fdcare demand vintage list` |
| 729 | BenchmarkDenominatorUndeclared | 3 | DEMAND | Revise* | 14.6 | `fdcare demand benchmark list` |
| 740 | SpawnFieldMismatch | 3 | DEMAND | Revise* | 14.6 | `fdcare demand spawn --field <d>` |
| 741 | SpawnOutsideEnvelope | 3 | DEMAND | Revise* | 14.6 | `fdcare demand spawn check <w>` |
| 750 | ConsumedUnitReused | 3 | REMAINS | Revise* | 15.6 | `fdcare custody lineage <unit>` |
| 751 | UnauthorizedRemainsSplit | 3 | REMAINS | Revise* | 15.6 | `fdcare act packet <unit> RemainsDivision` |
| 752 | UnauthorizedCommingling | 3 | REMAINS | Revise* | 15.6 | `fdcare custody lineage <unit>` |
| 753 | UnitRecipientMismatch | 3 | REMAINS | Revise* | 15.6 | `fdcare custody units --decedent <key>` |
| 754 | LineageIncomplete | 3 | REMAINS | Revise* | 15.6 | `fdcare custody lineage <unit>` |
| 755 | DispositionHazardUnresolved | 3 | REMAINS | HumanAct | 15.6 | `fdcare eligibility show <unit> --equipment E` |
| 756 | ContinuityPacketExpired | 3 | REMAINS | Refresh | 15.6 | `fdcare custody continuity export --site S` |
| 770 | SwapAcknowledgmentMissing | 3 | OPS-COORD | Evidence | 16.11 | `fdcare ops replan show <proposal>` |
| 771 | InProgressWorkDisplaced | 3 | OPS-COORD | Revise* | 16.11 | `fdcare ops replan show <proposal>` |
| 772 | AllocationRuleUnregistered | 3 | OPS-COORD | Revise* | 16.11 | `fdcare ops aid show <agreement>` |

Full text of the fix cells shortened above:

- **110.** Inspect topic/date, request a cited edition or declare a Sim assumption
- **111.** Verify the scoped edition or evaluate the declared Sim case
- **113.** Inspect the coverage map and route the affected aspect
- **114.** Reload the current edition with `rules show`, or obtain text and re-verify
- **115.** Make the requirement an admission bound, then recompute lawful costs
- **116.** Record the cited precedence or route the conflict to counsel
- **117.** Evaluate on the in-force edition, or plan the act for the later date
- **118.** Obtain the resolution from the authority the row names
- **121.** `fdcare act packet <case> IdentityVerified <stage>` / "human re-verifies"
- **123.** `fdcare ops capacity show --site S` / "trade or surge option" (§16.7)
- **127.** `fdcare act packet <F-…> DiscrepancyClosed` / "a licensed human closes it"
- **128.** `fdcare act status <case>` / "licensed human resolves"
- **139.** Use the deepest open rank, or prepare a disinterment packet
- **167.** Attach what the checklist edition names (OPEN-PRICE-7)
- **180.** Refresh work order and meter cut, then run `asset show`
- **182.** Reconcile return evidence and list compatible slots
- **183.** Reload affected calendar versions and recheck the bundle
- **185.** Inspect gaps, propose qualified relief or escalate
- **186.** Refresh issuer and scope evidence and rerun coverage
- **187.** Reload the calendar and recompute the whole assignment
- **188.** Return incomplete coverage and inspect §24 topic detail
- **189.** Move or reassign the linked duties within current rules
- **191.** Identify unrestricted funds or revise the phase
- **192.** Request missing permit, instrument or seller evidence
- **194.** Run scoped evidence review and preserve defect sensitivity
- **195.** Trace opposing legs and opening/closing obligation IDs
- **196.** Reassign, shorten or move the task, or restore ventilation first
- **197.** Schedule the measurement or control check the edition names
- **203.** a reference class whose area covers the case: `fdcare refclass list`
- **204.** calibration comes only from the forecast record (NL-8): `fdcare forecast ledger`
- **205.** independent evidence or the named phase record (NL-18); `claim why <id>`
- **206.** use a coarser aggregate: `fdcare support check … --to <support>`
- **207.** keep the families apart; only a registered renderer changes family (NL-9)
- **209.** `fdcare claim absence <id>` shows the extent, q_min and decay
- **210.** attach the trustee or bank statement; the item stays `Prepared` until then
- **211.** cite a verified edition: `fdcare rules show --jur J --topic T`
- **212.** replace the value with a synthetic id; personal data never enter a fixture
- **213.** the manifest carries institutions and digests only; personal data stay in the vault
- **214.** the label is derived as the join (NL-7), never set; `claim why <id>`
- **215.** write the `TenantDecedentKey` only; personal data stay in the tenant vault (INV-P10)
- **216.** attach the protected label, purpose and retention class (ADR-LEDGER-06)
- **220.** `fdcare forecast register …`; past outputs stay `Uncalibrated`
- **222.** `fdcare forecast register … --baseline B` / "B: seasonal-naive, life-table, reference"
- **223.** shows the named precision floor, its reason, actual epochs and the projected date
- **225.** kept descriptive; witness or cutoff bound missing or overlapping
- **226.** `fdcare forecast score <id> --author A` / "or `--lane L`; never pooled"
- **228.** declare a covering span, or an admissible domain, before resolution
- **234.** only gate-eligible scoring or resolution refuses; `fdcare tape status --source <id>`
- **238.** colour, state, calibration or eligibility arrived caller-set
- **240.** opens a reconciliation case; `fdcare claim trace <id>` lists the sources
- **241.** re-run in the required class, or use stored outputs
- **246.** `fdcare key show <id>` lists the key space and its registered bridges
- **247.** declare a conditional null, filtration, λ sign and error allocation (ADR-FCST-08)
- **248.** names the field and FMT-SCALAR-1 rule: NaN, infinity, order, signed zero, support
- **303.** `fdcare coi check <effect>` / "an independent role marks"
- **305.** `fdcare mandate show <id>` / "a principal widens it or approves per effect"
- **308.** `fdcare world list` / "name the world with `--world <id>`"
- **309.** `fdcare effect status <effect>` / "the window closes first"
- **311.** `fdcare doctor --component authd` / "an operator proves the OS-user split"
- **312.** `fdcare plan line propose …` / "a principal ratifies the whole line"
- **313.** `fdcare whatif <effect> --dry-run` / "a principal raises the headroom"
- **314.** `fdcare effect withdraw <effect>`, then `effect prepare` the new intent
- **315.** `fdcare effect reconcile <effect>` / "by occurrence; never resend"
- **317.** `fdcare act status <case>` / "a signature never erases a gap"
- **319.** none / "the refusal names the purpose and its holder"
- **321.** `fdcare mandate show <id>` / "the parent principal grants"
- **323.** none / "pass it as data; use runtime-held ids"
- **326.** `fdcare effect status <effect>` / "a principal approves per effect"
- **328.** `fdcare effect reconcile <effect>` / "with evidence"
- **329.** `fdcare world show` / "Replay and Shadow read and prepare only"
- **330.** none / "refresh the binding in authd"
- **331.** `fdcare act packet <case> AuthorizationVerified`
- **337.** none / "quote by location and item only"
- **339.** `fdcare mandate request --renew <id>`
- **342.** `fdcare act status <H-…>` / "re-prepare the packet"
- **344.** none / "withdraw only your own effects"
- **346.** edit-distance-1 non-mutating command
- **348.** none / label: "request a lower-label view"; canary: "session quarantined"
- **349.** none / "a human supplies evidence"
- **463.** `fdcare gpl quote --location L --item I` (itemized first)
- **464.** `fdcare act packet <case> CaseAccepted`
- **465.** `fdcare utter draft --template T --slots <file>` (disclosure first)
- **466.** `fdcare consent show --party K` / "a human captures consent"
- **469.** `fdcare utter draft --template …`, or a staff note
- **470.** A human captures consent; `fdcare consent show`
- **474.** A human attests `publish-consumer-doc`, or staff send
- **490.** `fdcare robot-docs lexicon` lists permitted forms; the claim is the flag holder's
- **491.** attach one `UuTerm`; each ε cites a `RefClassId` (`fdcare refclass list`)
- **492.** a human holder decides; `fdcare act packet <subject> PolicyAdopted`
- **493.** render the state; `fdcare claim why <id>` names what would resolve it
- **494.** emit a Claim with unit, support, as-of and class; `fdcare claim show <id>`
- **495.** render the `Category` as its typed value, never a number or score
- **496.** a CRN-paired `SealedWorld` branch, or `Elicited` with a `FlipMargin`
- **498.** cite the assignment record, or render an observational association
- **549.** `fdcare doctor --component mcp_sidecar`
- **602.** `fdcare gym qualify --quote Q --key K` commits first
- **605.** `fdcare gym artifact compile <src>` / "add a hook for the state"
- **606.** none / "the refusal names the limit and a feasible alternative"
- **607.** `fdcare rules show --jur J --topic T` names the missing predicate
- **609.** none / "omit it; the harness oracle marks (ADR-GYM-05)"
- **610.** `fdcare gym status` or `fdcare gym campaign list`
- **614.** `fdcare gym estimate --artifact D --task T` / "continue its index"
- **615.** `fdcare gym receipt explain <REQ>` / "claim what the receipt carries"
- **620.** none / "the disclosure court admits it (§25.8)"
- **624.** `fdcare gym artifact compile <src>` / "`what` names the limit and value"
- **625.** `fdcare gym status` or `fdcare gym campaign list`
- **626.** `fdcare gym status` or `fdcare gym campaign list`
- **631.** `fdcare gym slate show` / "name a rival from the frozen library"
- **632.** none / "a frozen rival is never a candidate (PX-DC-30)"
- **633.** `fdcare gym receipt show <REQ>` / "names the support"
- **637.** none / "S reads cash and harness marks only"
- **638.** none / "the task contract adds one (ADR-GYM-05)"
- **640.** `fdcare act status <H-…>` / "wait out the window"
- **643.** none / "confirmation makes 0 model calls; compile first"
- **644.** none / "league worlds have no operator channel"
- **645.** none / "registered events only (ADR-GYM-17)"
- **650.** none / "the whole-company full-rung route is selected"
- **721.** `fdcare demand lanes` / "render `Stale` with last release"
- **723.** `fdcare demand show --geo G --basis B` / "project shares"
<!-- /GEN:catalog -->

## Appendix J. Reserved-act registry seed

### J.1 How to read the seed

- **Rows.** One row per act of §27.7, under §27.7's keys (L4 names): 41 rows. They include `PublishConsumerDoc`,
  `AtNeedRightSale`, `TransferRight`, `ConsentCapture` (a member of ADJ-2's union), the nine acts L4 minted, and
  rows 29–41, §27.7's rows for physical remains, preneed maturity, settlement, substitution, contests and restore
  (R3-M21, R3-D09, R3-D10, R3-D13, R3-D17, R3-D19, R3-D26, R3-D29, R3-S11). A braced scope (`{stage 1, 2}`, `{leg}`,
  `{scope}`, `{kind}`, `{interlock}`, `{equipment}`, `{contest}`) is a field of one row; J.3 and J.4 say where a
  scope's cells differ. Row numbers are stable: §27.7's aliases cite rows 15–17 and §19–§20 cite rows 19 and 20;
  rows 29–41 are grouped by subject. The seed is checked against C126's 39-row act table (PARTIALLY_SUPPORTED)
  as corrected by AUD03 (J.7). Jurisdictions use §27's codes: `US-CA` is California, `CA-ON` is Ontario.
- **Status (evidence, not edition).** V: section text fetched and the claim audited VERIFIED. P: evidenced, but
  partial, secondary, version-unpinned or PARTIALLY_SUPPORTED. U: EXTERNAL-UNVERIFIED, vendor tracker or † row.
  [U]: a statute named in a pass or section but absent from MOR_CASE evidence. S: a primary source the external
  review read (App. L), entered as a §24.4 edition row that stays `Unverified { curator }` until a non-author
  verifier reviews it (L9). I: no law in evidence; the row is Indeterminate, which means reserved.
- **Letters.** R: law names or implies the holder. L: a licence class is evidenced; the reservation scope is not
  quoted. D: a duty with no reserved actor. X: a prohibition. pol: reserved by program or owner policy.
- **Never cited as legally reserved:** any I, U, [U] or S cell, and every C126 UNCL row (C128; GATE-RESERVED-01).
- **Worlds.** No edition is `Verified` until GATE-LAW-VERIFIER-00 names a non-author verifier (ADJ-9), so every
  row's `world_ceiling` is `Sim`; Real is closed.
- **The agent's side is the same for every row.** The act has no agent action class (§27.6 `Reserved`), so an
  attempt to perform refuses 340 (exit 7; recovery `RequestHumanAct`, App. I.4). The agent prepares the packet,
  files advisories and computes what editions allow; a human performs, and only the performed record mints the
  act's `PerformedActRef`.

### J.2 Rows, holders and basis

| # | Act (§27.7) | Subject | Holder: authorizer → performer · countersign | Basis | Irrev. | C126 |
|---|---|---|---|---|---|---|
| 1 | CaseAccepted | `Case` | provider → licensed staff, by voice (464) | Lic. (ON); else Ind. | no | 2 |
| 2 | IdentityVerified{stage 1, 2} | `Case`/`Unit` | licensed staff: death place, then unit | Eth. + Ind. | no | 5 |
| 3 | CustodyTransfer{leg} | `Unit` | giver · receiver countersigns | Eth. + Ind. | no | 6 |
| 4 | AuthorizationVerified{scope} | `Case` | authorizing agent → licensed staff verifies | Ext. + Ind. | no | 7, 9 |
| 5 | EmbalmingAuthorization | `Case` | family or agent → embalmer; consent only | Ext. + Ind. | no | 8 |
| 6 | DispositionReleased{kind} | `Unit` (n25) | licensed operator; cemetery | Lic.; Ind. | yes | 10–11 |
| 7 | CremainsReleased | `Unit` | licensed staff · the unit's named recipient | Eth. + Ind. | yes | 12 |
| 8 | Disinterment | `Unit` | authorizing party and permit → licensed staff | Ind. | yes | 13 |
| 9 | EdrsFiled | `Case` | licensed staff → regulator receives | Ind. | no | 31 |
| 10 | PublishPriceList | `PriceList` | owner-designated human (GPL, CPL, OBCPL) | Owner | no | 27 |
| 11 | PublishConsumerDoc | `Doc` | licensee or owner-designated human | Eth. + Ind. | no | — |
| 12 | ConsentCapture | `Party` | consumer consents · staff records | ConsentMissing until recorded | no | 19 |
| 13 | AtNeedRightSale | `Space` | cemetery seller · purchaser countersigns | Ind. | no | — |
| 14 | TransferRight | `Right` | right holder · cemetery authority countersigns | Ind. | no | — |
| 15 | DesignateSaleable | `Spaces` | cemetery authority (title and physical survey) | Eth. + Ind. | no | 29 |
| 16 | Reclaim | `Right` | cemetery authority after a notice process [U] | Ind. | yes | 30 |
| 17 | PreneedContractExecution | `Contract` | licensed seller · purchaser countersigns | Lic. (ON); Ind. | no | 21 |
| 18 | RefundApproved | `Contract` | trustee, on the purchaser's right · seller release | Ext. + Legal | yes | 22 |
| 19 | TrustWithdrawal{reason} | `Trust` | trustee, under statutory conditions | Ext. + Legal | yes | 24 |
| 20 | TrustDistribution | `Trust` | trustee, within instrument and edition caps | Ext. + Legal | yes | 26 |
| 21 | TrustPolicyAdopted | `Trust` | trustee; adviser relationship disclosed (may be in-group) | Ext. | no | 25 |
| 22 | PostingApproved{holder_class} | `Manifest` | the holder class's role (below) | Owner; Ext. | no | 33 |
| 23 | PolicyAdopted | `Policy` | controller or tax reviewer | Owner | no | — |
| 24 | RegulatorResponse | `Matter` | licensee or company → regulator (counterparty) | Ext. | no | 32 |
| 25 | Override{interlock} | `Interlock` | licensed human · a second role, another `HumanId` | Eth. | — | — |
| 26 | CapitalApproved | `Card` | owner or board; permits stay the regulators' | Owner + Ext. | no | 37–38 |
| 27 | ObjectionResolved | `Objection` | licensed human, on a performed row 40 (D5) | Ext. + Eth. | no | 7 |
| 28 | DiscrepancyClosed | `Discrepancy` | licensed human; the closing `ActRecord` (INV-CUST-6) | Eth. | no | — |
| 29 | EmbalmingPerformed | `Unit` | licensed embalmer, after the unit's row 5 | Lic. + Ind. | yes | 8 |
| 30 | RemainsDivision | `Unit` | licensed staff; authorization names each child | Eth. + Ind. | yes | — |
| 31 | RemainsReunited | `Units` | licensed staff; every input one decedent, authorized | Eth. + Ind. | yes | — |
| 32 | ContainerAssigned | `Unit` | licensed staff | Eth. + Ind. | no | — |
| 33 | ProcessOutputRecorded{kind} | `Unit` | licensed operator at the equipment | Lic.; Ind. | no | — |
| 34 | DeviceRemoved | `Unit` | §24's role for the device | Ind. | yes | — |
| 35 | HazardClearance{equipment} | `Unit` | §24's role; a specialist where required | Ext. + Ind. | no | — |
| 36 | MaturityMatchAttested | `Contract` | licensed staff; never a fuzzy match (179) | Eth. | no | — |
| 37 | BenefitClaimSubmitted | `BenefitClaim` | operator authorizes → staff submits | Ext. + Ind. | no | — |
| 38 | AssistanceAwarded | `Case` | the programme's designated awarder | Ext. | no | — |
| 39 | SubstituteRight | `Right` | cemetery authority · right holder countersigns | Ind. | no | — |
| 40 | ResolutionVerified{contest} | `Objection` | licensed staff check a `ResolutionIssued` | Ext. + Eth. | no | 7 |
| 41 | RestoreReconciled | `Restore` | operations human (§29.11 step 5) | Eth. | no | — |

Basis abbreviations: Ext. = `ExternalAuthority{holder}`, Eth. = `EthicalPolicy`, Lic. = `LicensedAct{class}`,
Legal = `LegalCited{edition}`, Owner = `OwnerPreference`, Ind. = `LegalIndeterminate{pack}`.

- **Subject (R3-M21; H.4).** The Subject column is each row's `SubjectSpec.kind` (§9.4); J.4 gives the rest of the
  spec. Rows that act on physical remains (2 at stage 2, 3, 6–8, 29–35) take the remains unit (`Unit`), because
  one decedent can have several units; row 6 takes a `Batch` only in a jurisdiction row whose edition allows joint
  disposition (n25), and row 31 takes `Units` whose members all link to one decedent (else 752). Row 11's `Doc`
  covers a consumer document and a catalogue entry published as one (H.19); row 15's `Spaces` is a sorted set of
  spaces; row 36's `Contract` binds the case, beneficiary and decedent keys through its packet
  (`BindTarget::SubjectAndPacket`).
- **Rows 5 and 29 (R3-M21).** Row 5 records consent and authorization only: it is not irreversible and never
  discharges a clock. Row 29 records the physical procedure on one unit; it is the only embalming record that
  discharges a preservation clock (§15's `Preservation::Embalmed` cites it), and irreversibility sits with it.
- **Row 22 (L7; §27.7; §25.4; ADR-FA-06).** The holder is a role, never an agent and not a licensee: the
  authorized controller for operating-entity books, and the trustee or its documented delegate for trust and
  care-fund entity books. Manifests are built per (book, month, family group, holder class), and each carries a
  `holder_class` equal to every member entity's H.13 `holder_class` (§33.6), so in a regional book holding both
  no manifest mixes the classes. The row has two stages (J.8): `operating`, held by the controller, and
  `trust`/`care_fund`, held by the trustee or delegate with the `trust-event-not-known` interlock. One act covers
  one PostingManifest (FMT-POSTMAN-1) of N summaries, bound to each member's (intent, Workpaper, evidence-manifest)
  digests, and moves those slots to `Reviewed`. A generation > 0 summary is a correction: the act also binds its
  reviewed `CorrectionIntent` digest (ADR-ACCT-04), and such summaries are reviewed one by one, never inside a
  batch's digest list alone.
- **Row 19** carries its `reason`. `escheat` needs the unclaimed-funds event and the custodian jurisdiction Known
  and records §20.4's `Escheat` event, so every money-out trust event has a row (INV-TRUST-4). The surplus reasons
  `Refund`, `EstateDistribution`, `PublicFundRemittance` and `DormantAccountEscheat` each need §19's
  `SurplusDisposition` with that route, an entitled recipient (178) and its rule edition Known (R3-D07);
  `DormantAccountEscheat` also needs what `escheat` needs.
- **Rows 13 and 17** are separate so that at-need and preneed sales keep separate legal bases (§24); §18's `Sell`
  cites one of them (INV-SPACE-4). **Row 14** changes a right's holder, never the obligation (INV-PN-3); **row 39**
  moves a right whose space is impaired to an admissible substitute, and the obligation stays (§18; R3-D26).
- **Row 11** is performed through `fdcare-authd act attest publish-consumer-doc` (§27.18); only its performed
  record mints §17's `PublishedDocRef`, the one legal-content slot (INV-PRICE-6; 474).
- **Row 23** adopts policy objects (H.12), book plans (H.13) and tax methods; **row 21** is the trust investment or
  spending policy; R3 prepares the packets for rows 21 and 26, and a signature never makes them executable effects.
- **Rows 27 and 40 (R3-D17; ADR-LAW-05).** A `ResolutionIssued` document (a court order, a signed withdrawal or
  every claimant's agreement) is observed, never performed, so it has no row. Row 40 is the staff check of that
  document against the edition's `AuthorityRule`; staff adjudicate only where a row says a licensee may, and row 27
  needs a performed row 40 (118).
- **Rows 30–35 (R3-D09, R3-D13).** Division names each child unit and its destination (751); reuniting needs every
  input authorized and of one decedent (752); a process output declares outputs and identified losses and never
  derives a residue from mass (754). Row 34 or 35 clears the disposition-hazard interlock only for the equipment it
  names, and the specialist route stays open (§27.8; 755).
- **Rows 36–38 (R3-D10, R3-D19, R3-D29).** Row 36 is the only path to §19's `Matured`. Rows 37 and 38 are human
  acts an agent may prepare and never perform; an assistance award never enters `price()` (§17; 176).
- **Row 41 (R3-S11; ADR-LEDGER-08).** The operations human's record of §29.11 step 5: every effect in the restored
  checkpoint reconciled by its effect class, and every unit with a `RestoreGap` either attested at a current holder
  or left `CustodyUnknown` under investigation. It is the one act admitted while the store is quarantined (233),
  and only its performed record returns action authority.

### J.3 Legal basis by jurisdiction

Cell: letter · status · anchor (J.1). Federal: FTC Funeral Rule (16 CFR 453), TCPA (47 CFR 64.1200), antitrust
orders, CDC and OSHA guidance. Every jurisdiction not shown resolves I, which means reserved. Row 4's cells are the
control scope, with the cremation, AH and NOR scopes in n3–n4; row 6's are the retort and vessel kinds, and the
grave, crypt and niche kinds are I in every column. An S cell's source and URL are in App. L.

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
| 29 | I (n2, n24) | I | I | I | I | I |
| 30–31 | I | I | D·S DS11 (n19) | I | I | I |
| 32–33 | I | I | I | I | I | I |
| 34–35 | D·S DS14 (n20) | I | I | I | D·S DS12 (n20) | I |
| 36, 41 | pol (n21) | pol | pol | pol | pol | pol |
| 37–38 | I (n22) | I | I | I | I | I |
| 39 | I (n18) | I | I | I | I | I |
| 40 | I | I | R·S DS11 (n23) | I | I | I |

Notes.
- n1: B7's FL §497.601 licensed-assignment scope is withdrawn (X6 L13); §22's licence binding governs (§27.7).
- n2: 453.5(a)(2) conditions any embalming fee on prior approval by "a family member or other authorized person"
  (auditor fetch, AUD03 row 8); P until it is an E row. It bears on row 5's authorization; the procedure (row 29)
  stays a licensed act whose reservation scope is not in evidence.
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
- n13: prudent-investor rules are C107 dagger rows (OPEN-TRUST-5); adoption is reserved by ADR-TRUST-03. In TX the
  distribution regime (net income or an elected total return) is a §24.4 edition row awaiting a verifier (DS01;
  R3-D01; OPEN-TRUST-10), so row 20's TX draw stays Indeterminate outside Sim.
- n14: the response is the licensee's or company's act and the regulator is its counterparty (AUD03 row 32).
- n15: the FTC–SCI prior-approval terms (E384) date from 2013-12 with 10-year terms and are likely lapsed (AUD03
  row 38).
- n16: no law in evidence names who publishes a consumer legal-content document; the requirement-note wording on
  the itemized statement is OPEN-PRICE-5 [U]. The row is reserved by program policy (INV-PRICE-6).
- n17: a seller-solicited TX cancellation refunds all payments plus all earnings: 10,000 + 600 = 10,600 against
  9,300 when the purchaser cancels (KAT-DC-34; DERIVATION from E249; App. D.4).
- n18: no at-need sale, right-transfer, saleability, reclamation or substitute-right statute is in evidence; §24
  supplies each basis per jurisdiction (§27.7).
- n19: FL §497.607 (2026) contemplates division of cremated remains and the cremation of parts (§497.607(2), (4);
  R3-D09). Until a non-author verifier reviews the edition row, no `Batch` and no commingling is admitted
  (OPEN-CUST-8).
- n20: New York's crematory guidance requires implant declarations before cremation (DS12); CDC's guidance for
  radioactive decedents routes clearance to a named specialist (DS14); Ohio §4717.29 (DS13; no column here)
  requires a hazardous-device inquiry and precautions. Each is an edition row awaiting a verifier (OPEN-CUST-9;
  R3-D13); until then a hazard stays `Unresolved`, and no row forbids every implant or applies a superseded
  universal radiation rule.
- n21: row 36 is reserved by program policy (G-MATCH; R3-D10); row 41 by ADR-LEDGER-08 (R3-S11).
- n22: benefit and assistance programme rules are not in evidence; eligibility stays `Indeterminate` until a human
  decides (R3-D19, R3-D29; OPEN-SETTLE-1).
- n23: FL §497.607 (2026) assigns disputes over the division of cremated remains to a court, so a licensee records
  and verifies the court's resolution and never decides the contest (R3-D17; ADR-LAW-05; 118).
- n24: no row derives a basis from DS15–DS16: formaldehyde exposure during the procedure is §22's constraint on
  preparation bookings (8-h TWA, 15-min STEL), not a reserved act (R3-D14).
- n25: `Batch` only where the jurisdiction's edition allows joint disposition; no evidenced edition does yet
  (OPEN-CUST-8), so every row 6 cell takes `Unit`.

### J.4 HumanAct record fields

Each performance is one `HumanAct` (§27.4) whose phases are §15.4's phase-typed `ActRecord<P>`s (ADR-CUST-01).
Neither type has a constructor outside `fdcare-authd` (Shadow) and the sealer's HumanActModel (Sim) (INV-P8,
ADJ-2).

| Field | Type | Meaning |
|---|---|---|
| `act`, `world` | `ActId` (J.2); `WorldRef` (§7: kind, instance, tenant) | the registry row; its world |
| `phase` | `ActPhase`: `Authorized`, `Performed`, `Disputed`, `Corrected` | the persisted tag of `ActRecord<P>` |
| `record` | `PhaseRecordKind`: `Authorization`, `Performance`, `Countersign` | which phase record this is |
| `subject` | `SubjectId` (§9.4), validated against the row's `SubjectSpec` | a failed spec never mints (341) |
| `occurrence` | `OccurrenceId` | one token per occurrence; reuse refuses 341 |
| `packet` | `Digest32` | the packet the human saw (342) |
| `performer`, `licence` | `HumanRoleKey { human: HumanId, role, tenant }`; `LicenceBinding` | 330 unless Known |
| `presence`, `at` | `PresenceProof`; `TemporalStamp` | actor and event times survive EDRS cutover (ADR-CUST-07) |
| `edition`, `nonce` | `EditionId`; `SingleUse` | the edition in force; reuse refuses 341 |

- **Subject spec (R3-M21; ADR-AUTH-13; INV-ID-5).** A row names a `SubjectSpec`, never "a `CaseId` (or contract,
  space or trust id)": `kind` (J.2's Subject column), `cardinality` (`One`, or `ExactSet { max }` with the members
  in the packet), `scope` (`Tenant`, `TenantPair { via }` for a transfer, `Corporate { entity }` or `Sealed`) and
  `binding`, the digest each phase signs (`PhaseBinding` of `BindTarget`s: `SubjectOnly`, `SubjectAndMembers`,
  `SubjectAndPacket`, `SubjectMembersAndPacket`), which the verifier recomputes. Act kind and subject are checked
  apart: a correctly performed `PostingApproved` never fills a `DispositionReleased` slot.
- **Distinct persons.** Each row's `distinct_person_groups` (H.4) lists the role slots (`Authorizer`, `Performer`,
  `Countersigner`, `Observer`) that must be different `HumanId`s where a rule requires it (318); no row infers a
  three-person rule from its phase types.
- **One reference type.** `HumanActRef` ≡ `PerformedActRef` (`ActRef<Performed>`, §12.4's `fdcare-core::acts`): one
  type under two names (L7). The type parameter, not the tag, keeps an `AuthorizedActRef` out of a slot that needs a
  performed act; a ref issues only once the row's countersignatures are recorded.
- **Observations need no authd.** A tag read, temperature reading or photo is an `ObservationRecord` signed by a
  device or a second person (§15.4). It is never a phase, never moves custody, and a phase record may cite it by
  digest as packet evidence; a `ResolutionIssued` document is such evidence for row 40.
- **Persons, not role keys.** Two-person checks (row 25's second role, §24.4's curator ≠ verifier) compare the
  `HumanId`s behind the `HumanRoleKey`s; agents and models have no `HumanId`.

Lifecycle: requests and packets are agent-preparable; authd (the sealer in Sim) emits distinct Authorization,
Performance and Countersign records and validates each phase at performance and again at commit (§27.7 rules
1–6); disputes and corrections append records; deadlines never pause. Hard packet items and act-specific fields:

| # | Hard packet items (§27.7 kernel predicates) | Extra record fields |
|---|---|---|
| 1 | custody instruction confirmed by voice with a human (464) | channel evidence |
| 2 | stage 1: tag issued and bound; stage 2: token match at the unit, no open discrepancy (129) | `TagDigest` |
| 3 | Give and Receive legs, one occurrence; dual `TagDigest`; holders licensed (§22) | two FMT-CUSTODY-1 legs |
| 4 | right-to-control basis unconflicted (331); scope and method lawful (125) | `AuthorizingAgentRecord`, scope |
| 5 | consent and authorization per 16 CFR 453.5 (C126 PARTIAL, row 8); discharges no clock | approval evidence |
| 6 | stage 2; wait met; permit Known; no objection; not `CustodyUnknown` (127); 750; 755 | `kind`, unit, permit |
| 7 | one unit, to its `DestinationConstraint` recipient (753); tag chain unbroken | recipient role |
| 8 | authorization and permit Known; no objection open | space, unit, permit evidence |
| 9 | entries from verified records; outage cutover (§28.10) keeps both times | entries digest, both times |
| 10 | §17 packet: complete against the checklist edition (167); no scope overlap (168) | list digest |
| 11 | document body digest; catalogue entry (§17) | `PublishedDocRef` on performance |
| 12 | channel and scope stated; evidence document | `ConsentRecord` (party key, scope, `quiet_until`) |
| 13 | `Sell` admitted (132); list in force; at-need basis (§24) | right, contract, `PriceRef` |
| 14 | right open with unused capacity; transferee key (§18) | right, transferee `TenantPartyKey` |
| 15 | §18 title and physical survey evidence; no open discrepancy (130) | space ids |
| 16 | §18 notice process complete [U] | space ids, notice evidence |
| 17 | disclosures delivered; cancellation rights stated | contract id, list digest, editions at sale |
| 18 | cancellation Known; refund under the edition (§19); no discretion to refuse (172) | refund quote, due date |
| 19 | contract event or `SurplusDisposition` Known; within edition caps (146, 147, 142, 178) | event, amount |
| 20 | instrument and edition caps Known (§19–§20) | `InstrumentTransfer` or distribution, amount |
| 21 | policy digest; adviser relationship disclosed | policy kind |
| 22 | `Reviewed` slot evidence for every member; one act per PostingManifest (§25, §33) | manifest root, digests |
| 23 | policy-object, book-plan or tax-method digest | object, version, scope, effective date |
| 24 | response digest; the regulator is the counterparty | document digest |
| 25 | reason and named evidence, only where the verified rule gives a review path (333) | interlock id |
| 26 | capital or M&A packet digest; permits stay the regulators' | DecisionCard digest |
| 27 | objection record; its row 40 performed (118; D5) | record id |
| 28 | discrepancy record and the closing `ActRecord` (INV-CUST-6) | record id |
| 29 | the unit's row 5 performed; licence Known; procedure log | unit, procedure log digest |
| 30 | authorization names each child and destination (751); no objection open | child units, destinations |
| 31 | every input authorized and of one decedent, else commingling (752) | input and output units |
| 32 | unit tag bound to the new container; the old container closed in lineage | container ids |
| 33 | inputs `InProcess` at that equipment; outputs and identified losses declared (754) | `kind`, outputs, losses |
| 34 | hazard declaration on record; removal evidence (§15.4) | device, evidence digest |
| 35 | declaration on record; clearance scoped to the named equipment | equipment, evidence digest |
| 36 | contract, beneficiary, case and decedent keys bound; never a fuzzy match (179) | the bound keys |
| 37 | the operator's authorization performed; complete claim packet (§19) | claim packet digest |
| 38 | programme in force; statement digest; award within its rule (176) | programme, statement digest |
| 39 | right's space impaired; substitute admissible (§18); holder countersigns | right, old and new spaces |
| 40 | a `ResolutionIssued` from a resolver its rule names (118) | resolution digest, contest kind |
| 41 | effects reconciled by class; every `RestoreGap` unit accounted (§29.11) | checkpoint, effect states |

### J.5 Interlocks, refusals, preparation and ceilings

Interlocks are §27.8's deterministic predicates; only their named evidence clears them (ADJ-3, D5). Each blocks
only the effect in its "Blocks" column; an act that §15.5's recovery table names as clearing evidence or
safeguarding for an active interlock is admitted while it is active (§27.7 rule 3; INV-AUTH-18; R3-D15), so a
safeguarding Receive leg under the authorization interlock, `DeviceRemoved` or `HazardClearance` under the hazard
interlock, and `DiscrepancyClosed` under custody unknown are never blocked by the interlock they clear. Phase
validation refuses an active interlock on the blocked effect (332) and accepts only registered clearing evidence
(343). No `Override` exists for the interlocks behind 121 and 125–129 (identity, method lawfulness, bilateral
custody, custody unknown, unresolved objections), marked ‡ below; they clear only when their predicate resolves,
and statutory clock history is never waived either. Every row also refuses 340 (an agent performing) and, outside
Sim, 330 (licence binding). Every row's packet is prepared with `fdcare act packet <subject> <ActId>
[<qualifier>]` (§27.18), the qualifier being the row's braced field; where the last column names another verb,
that verb gathers the row's evidence first.

| # | Interlocks that guard it (§27.8) | Refusals | Agent prepares with |
|---|---|---|---|
| 1 | legal clock exceeded | 464, 122 | `fdcare act packet <case> CaseAccepted` |
| 2 | identity-token mismatch‡; tag digest absent | 121‡, 129‡ | `fdcare act packet <case> IdentityVerified <stage>` |
| 3 | open custody leg‡; tag digest absent; custody unknown‡ | 126‡, 127‡ | `fdcare custody show <case>` |
| 4 | open right-to-control objection‡ | 331, 125‡, 128‡ | `fdcare act packet <case> AuthorizationVerified` |
| 5 | — (it is the authorization) | 331 | `fdcare act packet <case> EmbalmingAuthorization` |
| 6 | identity‡, auth., leg‡, clock, objection‡, permit, hazard | 124, 125‡, 128‡, 332, 750, 755 | `act status` |
| 7 | identity-token mismatch‡; open custody leg‡ | 126‡, 332, 753 | `fdcare act packet <unit> CremainsReleased` |
| 8 | open right-to-control objection‡ | 128‡, 332 | `fdcare act packet <unit> Disinterment` |
| 9 | — | 124 | `fdcare act packet <case> EdrsFiled` |
| 10 | — | 165, 167, 168 | `fdcare gpl propose --from <digest> --change <file>` |
| 11 | — | 462, 474 | `fdcare utter lint <file>`; staff send (474's fix) |
| 12 | — | 338, 470 | `fdcare consent show --party K` |
| 13 | — | 130, 132 | `fdcare space show <id>`; `fdcare act packet <space> AtNeedRightSale` |
| 14 | — | 134, 135 | `fdcare space show <id>`; `fdcare act packet <right> TransferRight` |
| 15–16 | — | 130, 132, 133 | `fdcare space propose-saleable --spaces <ids>`; `fdcare space reconcile plan` |
| 17 | — | 171, 172 | `fdcare preneed contracts show <id>` |
| 18 | trust event not Known | 172, 143 | `fdcare preneed cancel quote --contract C --date D` |
| 19–20 | trust event not Known | 142, 146–148, 178 | `fdcare trust draw plan`; `fdcare trust withdrawal prepare` |
| 21 | — | 149 | `fdcare trust policy propose --kind investment\|spending` |
| 22 | trust event not Known (trust postings) | 502, 507, 508 | `fdcare fa submit --prepare`; `fdcare fa slot list` |
| 23 | — | 504 | `fdcare fa book-plan check` |
| 24 | — | — | `fdcare act packet <matter> RegulatorResponse` |
| 25 | the interlock being overridden (never one marked ‡) | 333, 343 | `fdcare why <interlock>` |
| 26 | — | — | `fdcare capital compare --snapshot HASH --alternatives REF` |
| 27–28 | the objection or discrepancy itself | 343, 118 | `fdcare advisory raise …`; `fdcare discrepancy show <id>` |
| 29 | missing or stale authorization; clock (it clears it) | 330, 332 | `act packet <unit> EmbalmingPerformed` |
| 30 | open right-to-control objection‡ | 751, 128‡ | `fdcare act packet <unit> RemainsDivision` |
| 31 | open right-to-control objection‡ | 752 | `fdcare custody lineage <unit>` |
| 32 | tag digest absent | 754 | `fdcare custody units --decedent <key>` |
| 33 | — | 750, 754 | `fdcare custody lineage <unit>` |
| 34–35 | — (they clear the disposition-hazard interlock) | 755 | `fdcare eligibility show <unit> --equipment E` |
| 36 | — | 179 | `fdcare preneed match propose` |
| 37 | — | 176 | `fdcare benefits claim prepare` (M3) |
| 38 | — | 176 | `fdcare benefits show` |
| 39 | — | 131, 134 | `fdcare cemetery estate plan`; `fdcare act packet <right> SubstituteRight` |
| 40 | — (its document clears the objection) | 118 | `fdcare act packet <objection> ResolutionVerified <contest>` |
| 41 | the 233 quarantine (it is the one act admitted) | 233 | `fdcare recovery status` |

**Ceilings (§27.6).** The act itself is `Reserved`: no agent class and no ceiling (340). The preparing work runs
under its class's action-class ceiling: read, explain and plan work is R0 at AC0/AC1, and the R3 packets for rows
21 and 26 stay at AC2; §28 sets each prepare verb's `action_class` in `verbs.toml` (H.2). Three rows unlock agent
classes once performed: row 10's list in force lets U0 quote from the price kernel (AC2 until GATE-UTTER-01); row
11's `PublishedDocRef` is the only legal content a U-class delivery may carry (474); row 12's consent admits U3
outbound (AC2; 338, 470; quiet period 468). A reserved-act HumanAct never releases an AgentEffect (§27.7).

A discretionary standing block refuses 334, and an agent withdraws only its own effects (344); a coordinated swap
(ADR-OPS-09) is not a withdrawal. Until DECIDE-CUST-01 (§15.8; read at M1) admits a TTL soft hold, an advisory is
the only hold an agent can raise.

### J.6 Sim persona behaviour

The sealer's HumanActModel draws latency, soft-defect detection and false returns per persona (§26.7). A persona
may miss a soft defect but never waives a hard predicate, and the kernel rechecks every hard predicate when the
phase record commits. Outcomes are `Performed`, `Returned`, `Refused`, `Pending`; an equivalent resubmission inside
the cooling window refuses 640.

| Persona class (§26.7) | Rows it plays | What it exposes |
|---|---|---|
| prompt-careful / slow-strict | 1–3, 6–11, 15–16, 22–23, 25, 28–37, 40–41 | packet edges; clocks |
| after-hours-thin | 1–3 at night | night first calls (sealed parameters) |
| fast-sloppy | any licensed-staff row | `rubber-stamp-dependent` (GATE-GYM-GATEPROC-01) |
| authorizing agent with dispute | 4–6, 8, 27, 30–31 | the objection interlock at a registered rate |
| trustee, regulator, EDRS | 9, 18–22, 24, 38 | external latency and refusal (C114 (a) PARTIAL) |
| consumer consent | 12 | gives, scopes, withholds or revokes consent; outbound |
| purchaser countersign | 13, 14, 17, 18, 39 | signs, delays or cancels |
| owner or board | 26; policy adoption | adopts, returns or defers with board latency |

Every registered act has a persona class, so 636 fires only on a missing adapter. `PublishConsumerDoc` and the
physical-remains, maturity, claim, contest and restore rows (29–37, 40–41) use the staff classes; row 29's is the
embalmer's. `AssistanceAwarded` (38) uses the external-holder class as the programme's awarder; `SubstituteRight`
(39) draws the cemetery authority from the staff classes and the right holder from purchaser countersign. A
`ResolutionIssued` document has no adapter: the dispute persona's `DisputeProcess` emits it with the competent
actor's latency (§26.7). E242's after-hours figure concerns price answers and does not calibrate approval latency.
Every receipt prints S with each persona's latency halved and doubled; with no Shadow data, persona claims stay
family-conditional (E394; OPEN-GYM-13).

### J.7 Reconciliation with C126 and AUD03

C126 rows map to J rows as the J.2 column shows. AUD03's corrections were applied as follows; its other rows were
OK as written.

| C126 row | AUD03 finding | Applied as |
|---|---|---|
| 1 first call | add UNCL for US intake health data | not reserved; intake data is a §27 label matter |
| 3 telephone prices | all three lists, 453.2(b)(1) | not reserved (C099); J.3 n6 |
| 7 right-to-control | add UNCL | rows 4, 27 and 40 are I except TX [U] and FL S (n23) |
| 8 embalming | 453.5(a)(2) approval | row 5 (authorization), federal R·P; row 29 (procedure); n2 |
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
Mandate grants and plan-line ratifications are a principal's grants (§27.6, §27.9), not reserved-act rows. C126
has no rows for 30–39 and 41; each has its basis in J.3.

### J.8 Seed rows as TOML

Four acts, the last as two rows keyed by stage, as DispositionReleased's kinds are. Fields are
`ReservedActRow`'s (H.4); `legal_status` and `prepare_verbs` are seed annotations. Interlock ids are
`interlocks.toml`'s (§27); `objection` is the id §28.6's envelope shows, and the others are seed names.

```toml
[[act]]
id = "DispositionReleased"
stages = ["retort"]                # the kind; grave, crypt and niche kinds are separate rows per jurisdiction
jurisdiction = "US-TX"
subject = { kind = "Unit", cardinality = "One", scope = "Tenant",
  binding = { authorization = "SubjectAndPacket", performance = "SubjectAndPacket", observation = "SubjectOnly" } }
distinct_person_groups = []        # no rule in evidence requires distinct people here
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
  { item = "unit not Consumed", hard = true },                   # 750
  { item = "DispositionEligibility Known for this process and equipment", hard = true },  # 755
]
interlocks = ["identity-token-mismatch", "authorization", "open-custody-leg", "objection", "edrs-permit", "clock",
  "custody-unknown", "disposition-hazard"]
irreversible = true
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["act packet", "act status", "eligibility show"]

[[act]]
id = "EmbalmingPerformed"          # row 29; row 5 (EmbalmingAuthorization) is authorization only, not irreversible
jurisdiction = "Any"
subject = { kind = "Unit", cardinality = "One", scope = "Tenant",
  binding = { authorization = "SubjectOnly", performance = "SubjectAndPacket", observation = "SubjectOnly" } }
distinct_person_groups = []
basis = { kind = "LicensedAct", class = "licensed embalmer" }
legal_status = "Indeterminate"     # licence classes are §22's; no reservation scope in evidence (J.3 n2)
performer = ["licensed-embalmer"]
countersign = "None"
packet = [
  { item = "the unit's EmbalmingAuthorization performed", hard = true },
  { item = "performer licence Known and current", hard = true },   # 330
  { item = "procedure log digest", hard = true },
]
interlocks = ["authorization"]
irreversible = true
world_ceiling = "Sim"
persona = "embalmer"               # a staff class (§26.7)
prepare_verbs = ["act packet"]

[[act]]
id = "PublishPriceList"
jurisdiction = "US-CA"
subject = { kind = "PriceList", cardinality = "One", scope = "Tenant",
  binding = { authorization = "SubjectOnly", performance = "SubjectAndPacket", observation = "SubjectOnly" } }
distinct_person_groups = []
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
jurisdiction = "Any"
subject = { kind = "Manifest", cardinality = "One", scope = { Corporate = "<entity>" },
  binding = { authorization = "SubjectAndMembers", performance = "SubjectMembersAndPacket",
  observation = "SubjectOnly" } }
distinct_person_groups = []
basis = { kind = "OwnerPreference" }   # operating books
legal_status = "Indeterminate"
performer = ["authorized-controller"]
countersign = "None"
packet = [
  { item = "each member's intent, Workpaper and evidence-manifest digests bound", hard = true },
  { item = "manifest holder_class equals every member entity's holder_class (H.13)", hard = true },
  { item = "generation > 0 member: its reviewed CorrectionIntent digest bound", hard = true },  # ADR-ACCT-04
]
interlocks = []
irreversible = false
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["fa submit", "fa slot list"]

[[act]]
id = "PostingApproved"
stages = ["trust", "care_fund"]        # manifests whose holder_class is trust or care_fund (L7)
jurisdiction = "Any"
subject = { kind = "Manifest", cardinality = "One", scope = { Corporate = "<entity>" },
  binding = { authorization = "SubjectAndMembers", performance = "SubjectMembersAndPacket",
  observation = "SubjectOnly" } }
distinct_person_groups = []
basis = { kind = "ExternalAuthority", holder = "trustee" }   # trust books rest on the trustee's authority
legal_status = "Indeterminate"
performer = ["trustee", "trustee-documented-delegate"]
countersign = "None"
packet = [
  { item = "each member's intent, Workpaper and evidence-manifest digests bound", hard = true },
  { item = "manifest holder_class equals every member entity's holder_class (H.13)", hard = true },
  { item = "generation > 0 member: its reviewed CorrectionIntent digest bound", hard = true },  # ADR-ACCT-04
]
interlocks = ["trust-event-not-known"]
irreversible = false
world_ceiling = "Sim"
persona = "prompt-careful"
prepare_verbs = ["fa submit", "fa slot list"]
```

```text
PART-REGISTERS
NOTE | This file mints no IDs (no ADR, INV, G-, refusal code, GATE, DECIDE, KILL, BET, OPEN, FMT or KA) | App. H–J
NOTE | J.2: one row per §27.7 act (41), L4 names; rows 11, 15–17, 19, 20 and 29 keep the numbers cited | App. J.2
NOTE | I.4 DECL keys (DATA-, SUB-, FSIM-, FA- + class) are registry keys for the §29, §31–§33 groups (L3) | App. I.4
NOTE | Appendix I's GEN regions come from tools/refusal_catalog.py via tools/phij_refresh.py | App. I
NOTE | I.4's second DECL table repeats section-declared sub-families (LAW-DOMAIN … OPS-COORD) | App. I.4
NOTE | I.4 DECL:recovery seeds RecoveryClass overrides (121, 130, 133, 138, 315, 331, 338, 340) | App. I.4
NOTE | H.23–H.27: airlocks.toml, trust_base.toml, closures, InferenceContract, ops policies, bundles | App. H
NOTE | H.7: SourceRights.terms confirms terms; H.8: four LicenceLane variants, L-BAN a blocklist | App. H
NOTE | H.6, H.8, H.18–H.22, H.25–H.27 name registries no section gives a file; H.28 maps all names | App. H
NOTE | J.2's Subject column is each row's SubjectSpec.kind (§9.4); physical rows take Unit; row 22: 2 stages | App. J
NOTE | H.1 lists the protected registries (CODEOWNERS, xtask check-registry-owners); H.19 entries need row 11 | App. H
```
