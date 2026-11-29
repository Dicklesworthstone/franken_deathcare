# R4 dispositions — J3 (§29–§41, Appendices A–L, tools; the bead table)

Status: DONE (2026-11-29). Scope: every change in R4_sub_A, R4_sub_B and R4_sub_C located in §29–§41, the appendices or
`planning/plan_parts/tools/`, plus the §35/§38/§39/§41 side of changes located elsewhere, plus the FOR J3 items of
R4_dispositions_J1.md and R4_dispositions_J2.md (all applied; each is folded into its finding's row below). Every
figure written was recomputed with `python3 -I`. No body prose names a part file or a review id; new register rows
end with `(R4-<id>)`.

Counts: 58 rows — 48 applied, 9 adapted, 1 rejected. Findings with no J3 edit are listed after the table.

## Bead renumbering (one sequence from BD-305; milestone order)

| New id | M | Source | Proposed as | Title (short) |
|---|---|---|---|---|
| BD-305 | M0 | R4A-10 | R4A "BD-306" | S0 `fdcare-core::ids` and `::count` |
| BD-306 | M0 | R4C-23 | BD-058 split | M0 reads: atlas and demand |
| BD-307 | M0 | R4C-23 | BD-058 split | M0 reads: custody and operations |
| BD-308 | M0 | R4C-23 | BD-058 split | M0 reads: law |
| BD-309 | M1 | R4A-01 | R4A "BD-305" | [H] Engage the wedge-state verifier (ODR-06) |
| BD-310 | M1 | R4C-07 | R4C "BD-305" | `monitor show`, `investigate open\|show` |
| BD-311 | M1 | R4C-07 | R4C "BD-306" | Custody read verbs |
| BD-312 | M1 | R4C-07 | R4C "BD-307" | `atlas reconcile`, `demand mix show`, `demand benchmark list` |
| BD-313 | M1 | R4C-07 | R4C "BD-308" | `workforce` verbs |
| BD-314 | M1 | R4C-19 | R4C "BD-309" | High-water witnesses, 233 quarantine, `RestoreReconciled` |
| BD-315 | M1 | R4C-23 | BD-105 split | `utter draft\|lint`, `merch plan` |
| BD-316 | M1 | R4C-23 | BD-113 split | Preneed, obligations and backlog verbs |
| BD-317 | M2 | R4C-19 | R4C "BD-310" | Identity vault, per-subject keys, erasure closure |
| BD-318 | M2 | R4B-13 | R4B "BD-305" | ON dated legs, admissibility, parties, carrier policies |
| BD-319 | M2 | R4B-13 | R4B "BD-306" | Lapse prior: admission and transport |
| BD-320 | M2 | R4B-13 | R4B "BD-307" | Preneed and M2 KAT records (GATE-PRENEED-01; GATE-LAW-KAT-01 at M2) |
| BD-321 | M2 | R4C-23 | BD-183 split | DECIDE-PN-01 record |
| BD-322 | M2 | R4C-23 | BD-183 split | DECIDE-GYM-VALUE-01 pricing row |
| BD-323 | M2 | R4C-23 | BD-184 split | DECIDE-DEMAND-01 diagnostic read |
| BD-324 | M2 | R4C-23 | BD-184 split | DECIDE-DEMAND-02 registered |

Every review citation of a proposed number was mapped to the id above. J1 and J2 cite these numbers (§9.1 BD-305;
§20.9, §27.1, ODR-11 BD-309). Each new bead names its acceptance test in its row and its package in §40.2; the P7
register rows carry `(Mx, WP-nn) (R4-<id>)`.

## Dispositions

| change | applied / adapted / rejected (why) | where |
|---|---|---|
| R4A-01 verifier engagement after ODR-06 | adapted: the engagement bead is BD-309 (M1), not the review's "BD-305"; BD-004 records the M0 Synthetic/Assumed route; curator reads at M0 week 2 are labelled Assumed until the verifier confirms them | BD-309 (§41.4); §39.1 fail-closed bullet; §39.2 route text and D4; §39.3 exit; §40.1 lead-operator row; §35.2 GATE-LAW-VERIFIER-00 row and note; §36 PM-8; §38 OPEN-TRUST-1; App B ADJ-9; App D row D4 |
| R4A-04 / R4B-01 plan of record stale | applied (tool side): `assemble.py --check --fresh` adds a CHECK when the plan of record differs from a fresh assembly; plain `--check` stays parts-only | tools/assemble.py |
| R4A-05 items closed by ODR-01/ODR-07 still open | adapted: OPEN-SUB-5 stays with its own bead BD-229 instead of joining BD-018's list; ODR-01 and ODR-07 are recorded, not ruled again | §37 RISK-28; BD-018; §39.2 and §39.6 owner-ruling lists; §40.2 WP-01; refusal 259 (§32.7) and App I; App F; App A alias text; ADR-SUB-07, ADR-SUB-09 |
| R4A-07 stray Contents bullet from a fenced `#` | applied: the Contents loop and the H2 checks skip fenced lines | tools/assemble.py |
| R4A-10 S0 ids and count built at M0 | adapted: number is BD-305 (review "BD-306"); edges from BD-027, BD-038, BD-049 and the other M0 users | BD-305 (§41.3); §30.5 S0 rule; §41.3 edges |
| R4A-11 K-layer names S1/world types | applied: §30.5 lists the S0 newtypes (canonical home); LicenceLane and DocRef in S0 `rights`; AnchorRef; planted negative `ClaimView { at: fdcare_ledger::Anchor }` | §30.5; §30.9 GATE-LAYER-01; §32 LicenceLane comment; BD-305 acceptance |
| R4A-12 cross-ISA clauses block with one ISA | applied: GATE-SCALAR-01, GATE-DET-01, GATE-GYM-KA-01 are `blk+sel`; OPEN-DET-2 is the lead operator's, M0 week 1, default one ISA; `kernels.toml` seeds the build host's ISA | §34.5; §35.2/§35.3 rows and note; §38 OPEN-DET-2; §37 RISK-29; §39.2/§39.3 rows; §29.5; App H.15; App G BitwisePortable |
| R4A-13 GATE-CLAIM-01 as NL-1…NL-18 | applied: NL-1…NL-20 plus effect, scenario and scalar fixtures (498, 207, 248) | §35.2; §39.2; BD-027 |
| R4A-14 "0.962 for nine independent bands" | adapted: the union bound gives 1 − 9·(1 − 0.99566) = 0.96094, so "≥ 0.9609"; "≥ 0.961" would be false | §35 GATE-CAL-01 note |
| R4A-19 ODR-03 per-channel custody certificate | applied: per-channel intersection–union test, margin 0, total Λ printed never certified; KA-DC-47 (Λ 0.040 → 0.035 while EX-6 rises 0.010; refused); joint power 0.85084² = 0.72393 | §34.5; §35 GATE-GYM-INFER-01; §39.3; BD-230; App D.18; App C (C064/C065, C092 ruled); App A.3 ADR-GYM-18, ADR-CUST-06 (regenerated); tools/appD_checks.py |
| R4A-23 refusal 348's two conditions | applied: App I regenerated with 348's two `what` values | App I (phij_refresh) |
| R4A-24 codes 628–629 in no sub-family | applied: App I regenerated; 628–629 shown as declared spares | App I (phij_refresh) |
| R4A-25 part-name citations | applied: pass run over §29–§41 and the appendices; no part-file citation remains (the hits are UA priorities P2/P3, App B premises P1–P7 and INV-P ids; "Decision Contract (P00)" names a source document) | §29–§41; App A–L |
| R4B-02 GATE-ATLAS-01 implementability | applied: pass/fail reads 60 `SameAs::Site` labels per state; ≤ 2 frozen-matcher attempts on disjoint draws; per-type samples select; P(pass within two) = 1.000 / 0.919 / 0.469 / 0.005 | §35.5 row; §36 KILL-ATLAS-2; §32.9 GATE-TWIN-01; §39.5; BD-199; App D.19; tools/p6_gate_arith.py (4 checks) |
| R4B-03 GATE-DEMO-11 (d) `known` | applied: a 90% observation enters `estimated`; App D.26's worked value is `estimated` (re-run regret 4.4, not 0) | §32.9 GATE-DATA-04 (d); App D.26 |
| R4B-05 GATE-SPAWN-01 owns a fallback | applied: `sel`; ≤ 2 attempts, else KILL-SPAWN-1's footprint-prior worlds in the same bands | §35.3; §36.3 KILL-SPAWN-1; §39.3 row and armed kills; BD-085 |
| R4B-06 (b) BD-236 "three fixtures" | applied: fixtures (a)–(e); 741 | BD-236 |
| R4B-07 KILL-CUST-1 and the Sev-0 halt | applied: "halt stands"; OPEN-CUST-13 (owner, M1; M1 held; human-scheduled) | §36.3 row and note; §38; §39.3 |
| R4B-09 / R4C-12 GATE-OPS-09 estimands | applied: 4.52% of removals (9.14 a year) meet a first call, 9.35 first calls a year arrive during removals; 50.98% (103.2 removals) meet some contact, 144.3 contacts a year; the DES reports both | §35 GATE-OPS-09 note; App D.6; tools/appD_checks.py |
| R4B-10 sealed price kinds vs the edge law | applied: sibling modules mint `utter`'s sealed kinds only through `utter::seal`, call sites checked by `xtask check-seals`; `seals.toml` registry | §30.5; §30.9 GATE-LAYER-01 and planted negative; App H.28 |
| R4B-12 KAT-DC-43 at the day-31 default | applied: 350·(1 − 1.06^(−31/365)) = $1.73 at the day-31 default; $1.67 at day 30 once a verified row admits it | App D.5; tools/appD_checks.py |
| R4B-13 GATE-PRENEED-01 closable by beads | adapted: numbers BD-318…BD-320 (review BD-305…BD-307); the review's "E10" check is E11 (E10 is package membership): a whole-gate bead needs every same-or-earlier clause bead among its ancestors; BD-151 narrowed; BD-279 depends on BD-318 | BD-151, BD-279, BD-318…BD-320; §41.1 rule; tools/p7_dag.py E11; §41.8 |
| R4B-14 M1 `blk` gates with M2 clauses | applied: `TrustScope` fixtures at M1; statement fixtures move to GATE-CARE-01 (102) | BD-111; BD-152 (+BD-264); BD-281 (+BD-110; (f)); §35 GATE-TRUST-01, GATE-CARE-01; §39.4 |
| R4B-15 (3) C1 dates | applied: March 2027 collection due 2027-04-30; 2027-05-02 fails C1 | §35 GATE-TRUST-01 note |
| R4B-16 sensor and ventilation state unbuilt | applied: BD-101 builds `SensorBinding`, `VentilationState` with INV-ASSET-6 fixtures | BD-093 (+BD-101); BD-101; BD-273 (+BD-101); §40.2 WP-15 |
| R4B-17 (2) allocation spike | applied: cumulative rounding round(k·C/n) − round((k−1)·C/n) | §35 GATE-ASSET-01 note |
| R4B-18 BD-120 inputs; milestone range | applied: BD-120 depends on BD-079, BD-109; "M1 (re-run M2)" for GATE-CAP-01 and GATE-LAW-GUARD-01 | BD-120; §35.3; §39.3 |
| R4B-19 GATE-LAW-KAT-01 scope | adapted: milestone-scoped run ("registered for ≤ this milestone"); §34.5 gains a "First gate · M" column, a KAT-DC-06 row and the consumption sentence; the M2 run is recorded by BD-320 after every M2 KAT bead, KAT-DC-40 once OPEN-PN-12 admits its study | §34.5; §35.3; §39.3 "KATs marked ≤ M1"; BD-320 |
| R4B-20 BD-242 TX draw; 1910.1048 edition | applied: BD-242 acceptance names the GATE-LAW-EDITION-01 TX-draw clause and KAT-DC-41's principal leg (142); OPEN-WORK-6 (law verifier, M2; Sim; 188) | BD-242; §38; §39.4 |
| R4B-22 gates with fallbacks registered `blk` | applied: §34.3 rule (a §36.3/§36.4 kill triggered by a pure-`blk` gate is an error; §36.2 Sev-0 kills exempt) and its check; classes GATE-OPS-02 dis, GATE-ASSET-01 blk+dis, GATE-WORK-03 dis, GATE-CAP-02 sel, GATE-ACCT-CORR-01 dis, GATE-PRENEED-01 blk+dis; "Disabled until pass" list; KILL-PN-1, KILL-ASSET-1, KILL-CAP-1 triggers; RISK-39. The new check found two more: GATE-LEDGER-01 → blk+sel (KILL-LEDGER-1) and GATE-AUTH-DC-01 → blk+dis (KILL-AUTH-MANDATE) | §34.3; §35.1–§35.5 and notes; §36.3; §37 RISK-39; §39.1 class sentence; §39.2–§39.4 Owner cells; tools/p7_idcheck.py `kill_rule` |
| R4B-23 guard ids missing from K.3 | applied (generated): App K.3 now lists 103 guards from the section registers, G-RIDER, G-UTTER and G-NOCLAIM-DC included | App K.3 (assemble.py) |
| R4B-24 seed recovery classes vs fix text | adapted: the check is in `refusal_catalog.py --checks` (RECOVERY-FIX: a fix naming a human act, attestation or counsel cannot recover by ReviseRequest); App I's DECL:recovery rows seed RequestHumanAct for 121, 130, 133, 138, which the check found; App I regenerated (0 RECOVERY-FIX) | tools/refusal_catalog.py; App I.4 |
| R4C-01 GATE-FA-DC-01 "(1)–(17)" | applied: (1)–(21), (11) and (21) if proposed | §35.5; §39.5; BD-192 |
| R4C-02 BD-165 without BD-281 | applied: BD-165 depends on BD-281 | BD-165 |
| R4C-03 lift archive arrives at M1 | applied: a Lift row is admitted at M0 with its origin blobs archived and a source-availability receipt (BD-022); GATE-REPRO-01 re-proves it at M1 | §29.9; BD-022; §40.2 WP-03; §39 GATE-REPRO-01 |
| R4C-04 BD-176 without the closure archive | applied: BD-176 depends on BD-247 | BD-176 |
| R4C-05 G-RIDER scope | applied: G-RIDER applies to a run whose closure holds a rider-licensed crate or lifted file (FD-AS-00, FD-FSIM-*, FD-FA-00, FD-FSQL-00, FD-FMCP-00, FD-FSCI-00, FD-MINE-00); a clean-room shell builds without a row, and after BD-011/BD-012 every main-closure build is rider-bearing | §29.6 and register; App H.10; App G; §36 PM-12; §38 OPEN-LIC-1a text |
| R4C-06 `fmine-claim` lift unregistered | applied: L-05 (6 files, 4,968 lines at franken_mining `0647adfd258ee9e36b2fdb3eae538a5edd8bbd53`, confirmed with `git rev-parse`; golden NL-1…NL-20), FD-MINE-00, per-row pins | §30.7; §29.5; §29.7; §30.9 and §35/§39 GATE-LIFT-01; App F; App H.16, H.17 |
| R4C-07 admitted M1 verbs with no bead | applied: BD-310…BD-313 (BD-315, BD-316 from the splits cover `utter`, `merch`, preneed verbs); `verbs.toml` `bead` field; W5 warning in p7_dag | §41.4; App H.2; tools/p7_dag.py W5 |
| R4C-08 GATE-FA-LAB-01 note | applied: (18)–(20) are §33.9's correction cases | §35.4 note |
| R4C-09 RISK-34 bridge case | applied: cases (18)–(20) and GATE-FA-DC-01 case (21) | §37 RISK-34 |
| R4C-10 RISK-21 rank agreement | applied: a surrogate only on GATE-GYM-FIDELITY-01, never rank agreement | §37 RISK-21 |
| R4C-11 KA/KAT register not closed | adapted: KAT-DC-12, -14…16 (13 defined once); KAT-DC-06, -17, -18, -21, -23, -24, -26 one row each with App K.6's meanings; KA-DC-30 adds GATE-OPS-01 | §34.5 |
| R4C-11 new rows for KA-DC-3, -4, -9 | rejected: already registered by the range rows "KA-DC-2…4" and "KA-DC-5, 9" (present before R4); separate rows would define them twice, defect (a) of the same finding | §34.5 (unchanged rows) |
| R4C-13 AR(1) power curve α and effect | applied: one-sided α = 0.05, weekly standardized effect ≈ 0.378 | §32 demand note |
| R4C-14 FD-DSR-00 admitted M0, used M1 | applied: admitted at M1 | §29.5; App H.17; §39.3 stack row |
| R4C-15 "in CI" | applied: "on the declared runner (ADR-SUB-09)"; "fails the declared runner's `xtask` graph"; GATE-DATA-01 on the declared runner | §29.6; §30.3; §35.2; §32 GATE-DATA-01; App H.17 |
| R4C-16 ADR-FA-02 four digests | applied: five digests, as `FaPin` | §33.3 |
| R4C-17 needed-by not a milestone | adapted: UA-FSIM-13 → M3, UA-FA-02 → M4, `real` added to FMT-ASK-1's needed-by enum (UA-FA-05); combined ids whose fields differ are split, the rest are declared one FMT-ASK-1 row per id | §31.6; §33.11; P5 register NOTE |
| R4C-18 BD-002 title | applied: 10 M0 shells incl. xtask; ingest shell; toolchain | BD-002 |
| R4C-19 ledger side of requirement H | applied: BD-314 (M1) and BD-317 (M2); BD-284 depends on both | BD-314, BD-317, BD-284; §40.2 WP-36 |
| R4C-20 skeleton v1 without the custody kernel | applied: BD-251 depends on BD-093 (and BD-316 after the split) | BD-251 |
| R4C-21 exit beads do not audit OPENs | applied: each exit bead's `audit:m<n>-exit` checks the gate records and the milestone's OPEN list | §39.1 open-items bullet; exit-bead rows |
| R4C-22 WP edges would cycle | applied: packages convert without edges; the bead graph is the authority for order | §40.3; §41.1 |
| R4C-23 five coarse beads | applied: BD-058 → BD-058, BD-306, BD-307, BD-308; BD-105 → +BD-315; BD-113 → +BD-316; BD-183 → +BD-321, BD-322; BD-184 → +BD-323, BD-324 | §41.2–§41.5; §40.2 |
| R4C-24 BD-243 on an M2 gate | applied: BD-243 closes on KA-DC-60/61 and PX-DC-44; GATE-CARE-01 stays M2 through BD-152 | BD-243 |
| R4C-25 short lift pin | applied: full 40-character commit (P-9); tables abbreviate | App H.16 |
| R4C-26 §41.8 and §39.1 numbers | applied: regenerated from `p7_dag.py --critical` and `p7_schedule.py` | §41.8; §39.1 table and scenarios |

No J3 edit: R4A-02 (App K.1 is generated from §1's new INV-P rows), R4A-03 and R4A-20 (§35, §39 and BD-230 already
read as the owning sections now do), R4A-22 (App J.2 carries no `TagDigest` text; nothing to regenerate), R4B-04,
-06 (a, c, d), -08, -11, -15 (1, 2), -17 (1), -21 and R4A-06, -08, -09, -15…-18, -21, -26, -27 (no §29–§41, appendix
or tool side).

## Results

- `assemble.py --check`: no CHECK line (20,790 lines, 55 H2, 606 App K rows). `--check --fresh`: no CHECK line.
- `p7_dag.py --critical`: 324 beads, 857 edges, 38 packages, 6 roots; M0 79 (week 1: 17), M1 107, M2 102, M3 22,
  M4 14; 0 cycles; longest path 40 beads (through BD-306); 0 errors; 142 warnings (128 W1, 14 W5); mutual pairs 29.
- `p7_idcheck.py`: 0 tokens missing; 0 kills triggered by a pure-`blk` gate.
- `p6_gate_arith.py`: 163 checks, 0 mismatches. `appD_checks.py`: pass. `appendix_ids.py`: 0 unknown in the three
  appendix parts. `alias_map.py --check`: 61 aliases, 0 flagged (A.4 row OPEN-LAW-TX-1 regenerated).
- `refusal_catalog.py --checks`: E022-LEGACY 78, EXIT-SEMANTIC-REVIEWED 1, FAMILY-SPARE 11; 0 RECOVERY-FIX.
  `phij_refresh.py --check`: fresh. p6_extract/open_table/coverage: 0 problems; §34.8 counts updated (147 GATE incl.
  the GATE-PROMOTE-<class> template, 29 DECIDE, 46 KILL, 180 OPEN; 42 KA, 26 KAT, 36 PX).
- Lines ≤ 118 in every changed line of the seven parts (30 rows in §32 and Apps E–F and 46 in App L are wide tables that R4
  did not touch; they are byte-identical to the pre-R4 parts).

## FOR LEAD

- GATE-LEDGER-01 (§12.6) and GATE-AUTH-DC-01 (§27.19) are now `blk+sel` and `blk+dis` in §35 and §39, because their
  fallback kills (KILL-LEDGER-1, KILL-AUTH-MANDATE) would otherwise break the §34.3 rule. The owning sections should
  say which clauses select or disable; §35.2 and §35.4 notes state it meanwhile. J1 had finished before the check
  found them.
- Plan of record: `assemble.py` was run once with an unrecognized flag (`--help`), which fell through to the write
  path and regenerated COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md from the parts as they stood at 13:52; the 11:55
  file was not kept. `--check --fresh` now passes. `assemble.py` now prints its usage and exits 2 on any unknown
  flag. Re-run it after review if any part changes.
- ADR-GYM-18's register row (§26) is long enough that A.3's generated row is cut at 118 columns ("(R3-M03, R4-A…");
  shorten the register row.
- W5's 14 warnings are verbs.toml rows with no `bead` yet (several are covered under other names, e.g. `custody
  continuity export` by BD-285); each `bead` is filled when the rows are cut.
