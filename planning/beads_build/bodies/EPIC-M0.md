# Milestone M0 (months 0–3): spine, registries, sealer, law, tape and runtime

Plan §39.2, verbatim (milestone discipline is §39.1; exits are on machinery only, ADJ-7).

### 39.2 M0 (months 0–3): spine, registries, sealer, law, tape and runtime

**Scope.** Registries and the ten M0 main crates plus the ingest closure; the sealer as its own binary and OS user;
the first Texas edition with known answers; the Day-1 vintage tape; the SCI public reproduction; the lane × sink
firewall and its terms arms; the tabular national skeleton; asupersync running on the named paths through the lab
harness; the verifier route (Synthetic/Assumed until engagement, ODR-06; meta-synthesis build order, item 4);
generated plan tables, the scoring domain and exceptional-scalar goldens; and the walking skeleton's first trace, on
stubs (BD-226).

**Week 1, in order** (§41.2): the OPEN-LIC-1a permission record, which gates the beads that build or run
rider-licensed code (BD-009, BD-011, BD-012) but not the clean-room workspace; once BD-011 or BD-012 has merged,
every main-closure build is rider-bearing, so under 1a's default every later main-closure bead is operator-run
(G-RIDER; §39.1's operator-only scenario); workspace and toolchain receipt; OPEN-DET-2's `kernels.toml` `isas`
entry for the build host and any second-ISA host; Day-1 vintage capture of every §10.4 lane; the verifier route
(BD-004: Synthetic/Assumed; OPEN-OWNER-LAW-1 stays open to M1); the Texas statute fetch (OPEN-LAW-1,
OPEN-PN-8); the SCI FY2025 roll-forward (KAT-DC-19); registry files and the reserved-act seed; the Day-1
snapshotter; the sealer skeleton; the runtime, the lab harness and the custody-cell writer; the three
GATE-AS-RUN-01 suites (started in week 1, passing by exit); the curator's pooled-care reads by week 2, labelled
Assumed until the verifier confirms them at engagement (D4; ODR-06; BD-309). The other M0 owner rulings
(OPEN-SUB-4, OPEN-DEMAND-1; OPEN-SUB-5 through BD-229) fall due by the M0 exit; ODR-01 and ODR-07 closed
OPEN-OWNER-1 and OPEN-LIC-1b.

**Exit criteria (machinery only).** (1) Every gate in the table passes with a record. (2) The §12.4 formats are frozen
with golden vectors (ADR-LEDGER-03). (3) `fdcare robot-docs` and `fdcare capabilities` describe every M0 verb, and a
fresh shell binds a Sim world with `fdcare world open`. (4) The verifier route, the OPEN-LIC-1a record, OPEN-DET-2's
`isas` entry and the M0 owner rulings are recorded. (5) The M1 allowlist row is drafted and planted negatives fail
against it. (6) Trace v0 replays, labelled a demonstration, and the M0 evidence bundle is filed (§39.1).

| Gate | Statistic and threshold | Owner |
|---|---|---|
| GATE-TOOLCHAIN-01 | `cargo check --workspace --all-targets` receipt on FD-RUST-00; S0 also on stable 1.100 | §29.9 |
| GATE-SUB-01 | one asupersync id per closure; 0 banned crates; 0 stray `Cx` | §29.9 |
| GATE-PIN-BUMP | dry run (BD-020): coupled rows move together; goldens re-run; ≤ 1 agent-day, ≤ 8 crates | §29.9 |
| GATE-AS-RUN-01 | (a1) cancel, panic per await; (a2) 1,000 kills, faulty Store; (b) region; one feature set | §29.6 |
| GATE-AS-SEC-01 | INT-AS-SEC-001 (a)–(f); (f) asserts no service inheritance at 0.7.0 | §29.9 |
| GATE-SCOPE-01 | 0 members, crates, bins or verbs outside the active row; main ≤ 12 | §30.9 |
| GATE-LAYER-01 | 0 layer back-edges; 0 `score` → `simfold` edges | §30.9 |
| GATE-CONTRACT-01 | nine CONTRACT.md headings everywhere; 0 dangling citations | §30.9 |
| GATE-LIFT-01 | each lift equals its origin blob id and golden at its pin (FD-FSIM-LIFT, FD-MINE-00) | §30.9 |
| GATE-UNIT-01 | ≥ 50 planted cross-basis, vintage, currency and support ops refuse 100%; straddle fixture | §8.7 |
| GATE-TIME-01 | calendars equal a pinned oracle over 1900–2200; DST, rounding, MMWR fixtures; 0 leaks | §8.7 |
| GATE-CLAIM-01 | NL-1…NL-20 on ≥ 10⁵ DAGs; compile-fail constructors; 238; effect, scenario, scalar fixtures | §7.6 |
| GATE-REG-01 | `refusals.toml`, robot-docs, App I, plan tables agree both ways: 0 mismatches, 0 empty hints | §11.5 |
| GATE-LEDGER-01 | crash at reserve, commit, publish, seeds 0…999; real-fs restarts: 0 torn, 0 dup | §12.6 blk+sel |
| GATE-ANCHOR-01 | eligible non-Sim batches witnessed before cutoff; four fixtures stay descriptive | §12.6 |
| GATE-DOCSCHEMA-01 | generated snippets, tables and examples equal their source; a hand edit fails | §12.6 |
| GATE-SCALAR-01 | NaN, ±∞, −0, subnormals, i128 extremes: one digest or 248 on every listed ISA | §12.6 blk+sel |
| GATE-TAPE-01 | (a)–(g): week-1 manifest, ≥ 3 witnessed WONDER batches, SCI registration, 12/12 faults | §10.8 |
| GATE-SCORE-01 | registered domain bounds p and 1 − p; no clip after resolution (228) | §10.8 |
| GATE-DATA-01 | arms A–D: 224 lane cells, 384 terms cells, 47 drop-one mutants (265), 9 lineage fixtures | §32.9 |
| GATE-DATA-02 | 7/7 CDC adapter edition cases; flag and floor rules on Garwood widths; 255, 271 | §32.9 |
| GATE-PUB-01 | 8/8 KAT-DC-19; KAT-DC-33; 9M-2026 identity; ≥ 95% of pinned 9M cells; one rounding rule | §32.9 |
| GATE-ATLAS-00 | skeleton loads with lanes; 0 naked numbers in 10,000 renders; census regenerates | §13.8 |
| GATE-DEMAND-00 | importer replays; chain-ladder identical; 0 cells of 1–9 in 10,000 renders; `Stale` | §14.8 |
| GATE-CUSTODY-00 | compile-fail tests; S0/S1/S2 fixture; KA-DC-8; no override for 121 or 125–129 | §15.8 |
| GATE-OPS-01 | KA-DC-31 ($80; `Infeasible` witness), KA-DC-1, KA-DC-30 within 1e-5; B4 cooler, trust paths | §16.13 |
| GATE-LAW-VERIFIER-00 | M0 route Synthetic/Assumed, Sim only; re-recorded at engagement (BD-309) | §24.8 sel |
| GATE-RESERVED-01 | M0: per row, compile-fail doctest, basis kind, persona id; deleted row ⇒ Indeterminate | §27.19 |
| GATE-SEAL-01 | ≥ 25 red-team attacks, 0 successes (rate < 11.3%); timing arm ≤ 222/400; 618 | §26.18 |
| GATE-PARITY-DC-01 | every CLI leaf has a `verbs.toml` row; completions and robot-docs regenerate, 0 drift | §28.13 |
| GATE-ENV-DC-01 | every verb: FMT-ENV-1 validates; `fix_cmd` parses; flags constant; untrusted text fenced | §28.13 |

**Decide records.** DECIDE-PUB-01 is registered at M0: the blind Q4-2026 EX-99.1 extraction, run when SCI files
and recorded either way; no bead waits on its result. No other decide record is registered at M0.

**Kills armed from M0.** KILL-DATA-1 (firewall leak or licence revocation → quarantine, T0/synthetic core),
KILL-DATA-2 (armed by DECIDE-PUB-01: fidelity < 80% → manual quarterly transcription), KILL-SUB-1 (a second
runtime → airlock), KILL-GYM-SEAL, KILL-DC-WEDGE (≥ 2 TX requirement classes → Florida primary pack), the
standing refusal KILL-ATLAS-1 (700), and KILL-PRICE-1 and KILL-LAW-2 at any time.

**Crate allowlist (M0).** Main closure: `xtask`, `fdcare-core`, `fdcare-claim`, `fdcare-ledger`, `fdcare-runtime`,
`fdcare-law`, `fdcare-world`, `fdcare-gym`, `fdcare-sealer`, `fdcare-cli` (10 of ≤ 12). Bins: `fdcare`,
`fdcare-sealer` (std-only, own OS user, FMT-SEALER-1 frames) and the `fdcare-runtime` lab harness (run by `xtask
lab-run`, never shipped); the region tree runs inside `fdcare` (§29.6). Ingest closure: the `fdcare-ingest` bin
(fsqlite `=0.5.1` read-only; its asupersync 0.6.2 never named), admitted through its own airlock row (§29.7) whose
digest `xtask check-closure` records (BD-225); its Day-1 snapshotter carries the statute edition sources as rows
(`fdcare-ingest::sources`) and `fdcare-ingest::lineage` holds FMT-LINEAGE-1. Stack rows admitted: FD-RUST-00,
FD-AS-00, FD-FSIM-LIFT, FD-MINE-00 (L-05), FD-FSQL-00. Modules carry their future crate boundary: S0's
`fdcare-core::{ids, units, money, time, count, rights, acts, refusal, registry, kernelctl, lift}` (std-only; the
ingest closure links it for `count` and `rights`) and `fdcare-world::{authz, effects, utter, demand, decide, cards,
ops, atlas}`, which use S0, `fdcare-claim`, `fdcare-law` and each other's public types only (§30.5). Planted negatives
that must fail: an `fdcare-authd` bin, `use fdcare_runtime` inside `fdcare-world`, a one-byte edit to a lifted file,
an ingest bin whose digest differs from its airlock row.

**Verb allowlist (M0).** Every row below has `milestone = "M0"` in `registries/verbs.toml` (§28 owns the file):

- §28 orientation: bare `fdcare` (triage), `next`, `capabilities`, `doctor [--component C]`, `robot-docs`
  (`refusals|exit-codes|flags|lexicon`), `why` (aliases `explain`, `refusal explain`), static `case board [--site
  S]`; §27 `world list|open|show` (Sim).
- §7–§12: `claim show|why|trace|absence`, `refclass list|show`, `units show|cards|map`, `units dialect show`,
  `money show`, `time show`, `calendar show`, `clock explain`, `ledger head|verify|anchor`, `cas get|verify`,
  `cert show`, `replay`, `verify`, `forecast register|due|resolve|score|ledger|lanes`, `tape show|status`.
- §13–§16: `atlas node show`, `atlas search` (no `--within-min` or `--lane` before M2), `atlas gaps [--access]`,
  `atlas rules list`; `demand show|lanes|revisions`, `demand vintage import|list`;
  `case show`; `ops snapshot`, `ops capacity show`.
- §24, §25, §32: `rules show [--topic T]|coverage|evaluate`; `doctor --component law_pack` lists a changed
  edition digest (statute watch, ADR-LAW-02); `data snapshot|verify-firewall|status|gaps|reconcile`, `data
  rights show`, `public reproduce`.
- §29–§33: `doctor --component substrate` (rider 1a/1b), `stack show`, `scope status`, `crate contract`, `ask list`
  (`--repo frankensim|franken_accounting`); builder checks `xtask check-closure|check-cx|check-crossings|
  check-features|check-profile|check-trust-base|lab-run|stack drift`.

**OPEN due at M0 (25).** Owner and lead-operator questions: OPEN-LIC-1a and OPEN-GYM-7 (week 1, one ruling),
OPEN-DET-2 (lead operator, week 1), OPEN-SUB-4, OPEN-DEMAND-1; ODR-01 and ODR-07 closed OPEN-OWNER-1 and OPEN-LIC-1b,
and OPEN-OWNER-LAW-1 is due at M1 (ODR-06). Others: OPEN-LAW-1 and OPEN-PN-8 (week 1), OPEN-TRUST-1 (week 2, the
curator's Assumed read; the verifier confirms by M1), OPEN-DATA-9 (month 1), OPEN-DATA-1 and OPEN-DATA-2 (week 2),
OPEN-DATA-3 and OPEN-DATA-6 (month 2), OPEN-DATA-7 (month 3), OPEN-TIME-2 (the Texas reading), OPEN-UNIT-1,
OPEN-TIME-1, OPEN-FCST-1, OPEN-FCST-4, OPEN-ATLAS-4, OPEN-GYM-9. Ruled by BD-229: OPEN-DEMAND-6 (WONDER reliability
threshold), OPEN-GYM-14 (sealer timing budget), OPEN-SUB-5 (hosted builders), OPEN-DATA-11 (unlicensed Overture rows,
month 2).

## Design notes



## Hard rules (program-wide; see the program epic)

- Reserved acts (custody acceptance, identity verification, authorizing-agent consent, release to retort or grave, release of cremated remains, trust money movement, price-list publication, legally required consumer disclosures) are unrepresentable as agent actions; HumanActs are minted only by fdcare-authd (Shadow/Real) or the sealer's HumanActModel (Sim). Never add an agent path that performs one (ADR-PROG-01, INV-P8).
- Consumer-facing bytes come only from the template/price kernel; LLM text goes to staff only (ADR-PROG-05, ADJ-10). No per-family price discrimination, no grief targeting, no voice cloning.
- Real deployment is closed in this plan (INV-P3, ODR-02): Sim and Shadow only. Sim/Replay/Shadow receipts never satisfy a Real release guard.
- Custody-harm margin is 0 (ODR-03): a promotion may not raise any custody-harm channel's hazard.
- Rider-licensed suite code (asupersync, franken_accounting, FrankenSim, fsqlite, fastmcp, frankenscipy, franken_mining) is not built, run or tested by agents until the licensor's permission record exists (OPEN-LIC-1a, BD-001; refusal 521). Agents may draft.
- ≤ 12 main crates through M1; a crate, verb, bin or capability is usable only when its allowlist row, gate record and owner-ratified exit record admit it (GATE-SCOPE-01; readiness is not admission).
- Never delete files or run destructive git/filesystem commands; cargo builds go through the rch offload; big scratch on $BUILD_SSD, never /tmp.

---
## Design


## Acceptance
- [ ] Exit bead BD-064 closed with its evidence bundle and owner-ratified exit record
