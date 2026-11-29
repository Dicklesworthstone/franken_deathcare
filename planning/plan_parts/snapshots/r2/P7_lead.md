## 39. Milestones M0–M4 with exit criteria

### 39.1 Milestone discipline

- **Exits are machinery (ADJ-7; ADR-PROG-09; ADR-GYM-13).** A milestone exits when every gate in its table has a
  passing gate record (§S5 item 4: arithmetic plus the command that produced it) and every decide record in its
  table is *registered*: statistic, threshold, producing command and kill consequence frozen before the data
  exist. A decide record's result never holds an exit; either outcome closes the milestone.
- **Calendar (spine §S3, TARGET).** M0 = months 0–3, M1 = month 6, M2 = month 12, M3 = month 18, M4 = month 24,
  counted from the first commit. No exit waits on an outside date. GATE-PUB-01 reproduces figures already filed
  (FY2025 and 9M-2026); the blind Q4-2026 reproduction is DECIDE-PUB-01, recorded when SCI files and never part
  of an exit. GATE-TAPE-01 counts witnessed batches and registrations; its clause (c) needs a registration made
  before that release, not the release itself.
- **Continuous gates.** GATE-SCOPE-01, GATE-LAYER-01, GATE-CONTRACT-01 and GATE-SUB-01 run on every PR from M0;
  GATE-AS-SEC-01, GATE-LIFT-01 and GATE-PIN-BUMP on each pin bump; GATE-SEAL-01 re-runs at every milestone. A
  failing continuous gate blocks the merge, not the calendar.
- **Fail-closed records instead of blocks.** GATE-LAW-VERIFIER-00 passes with a named non-author verifier or
  records the absence, in which case every edition stays Synthetic/Assumed and every lane stays Sim (ADJ-9); M0
  exits either way. The licence rider works the same way. OPEN-LIC-1a's record (M0 week 1) grants agents build,
  run and test rights on rider-licensed code or records their absence, in which case agents draft and a human
  operator builds and runs, and G-RIDER refuses an undeclared operator class (521). Under OPEN-LIC-1b (M0 month
  3) `registries/distribution_targets.toml` stays empty and external export refuses 259 until the owner and
  counsel rule (§29.7).
- **Sev-0 halts.** A miss in GATE-CUSTODY-01, a KILL-GYM-CUSTODY or KILL-AUTH-RESERVED event, or any GATE-SEAL-01
  success stops the milestone (not the program) until a root-cause bead and a regression plant land (§15.8,
  §26.18, §27.19).
- **Allowlists advance by record.** `registries/allowlist.toml` (FMT-ALLOW-1) holds one row per milestone; `xtask
  check-allowlist` refuses FDCARE-REF-524 (exit 8) for any member, crate, bin or verb above the active row. The
  active row moves only with an owner-ratified exit record that cites the gate records (BD-064, BD-136, BD-189,
  BD-205, BD-217).
- **Open items.** At exit, every OPEN due at the milestone has a recorded resolution or runs on its fail-closed
  default, and the exit record says which. Deadlines and defaults are §38's; `python3 -I
  planning/plan_parts/tools/p7_milestones.py --family OPEN` lists them by milestone from the parts.

### 39.2 M0 (months 0–3): spine, registries, sealer, law, tape and runtime

**Scope.** Registries and the ten M0 main crates plus the ingest closure; the sealer as its own binary and OS user;
the first Texas edition with known answers; the Day-1 vintage tape; the SCI public reproduction; the lane × sink
firewall; the tabular national skeleton; asupersync running on the named paths through the lab harness; and the
verifier decision (meta-synthesis build order, item 4).

**Week 1, in order** (§41.2): the OPEN-LIC-1a permission record, which gates the beads that build or run
rider-licensed code (BD-009, BD-011, BD-012) but not the clean-room workspace; workspace and toolchain receipt; Day-1
vintage capture of every §10.4 lane; the verifier decision (OPEN-OWNER-LAW-1); the Texas statute fetch (OPEN-LAW-1,
OPEN-PN-8); the SCI FY2025 roll-forward (KAT-DC-19); registry files and the reserved-act seed; the Day-1
snapshotter; the sealer skeleton; the runtime, the lab harness and the custody-cell writer; the three
GATE-AS-RUN-01 suites (started in week 1, passing by exit); the verifier's pooled-care reads by week 2 (D4). The
other M0 owner rulings (OPEN-LIC-1b, OPEN-SUB-4, OPEN-DEMAND-1, OPEN-OWNER-1) fall due by the M0 exit.

**Exit criteria (machinery only).** (1) Every gate in the table passes with a record. (2) The §12.4 formats are
frozen with golden vectors (ADR-LEDGER-03). (3) `fdcare robot-docs` and `fdcare capabilities` describe every M0
verb, and a fresh shell binds a Sim world with `fdcare world open`. (4) The verifier decision, the OPEN-LIC-1a
record and the M0 owner rulings are recorded. (5) The M1 allowlist row is drafted and planted negatives fail
against it.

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
| GATE-LIFT-01 | every lift row equals its origin blob id and golden at `09fa00f3ff` | §30.9 |
| GATE-UNIT-01 | ≥ 50 planted cross-basis, vintage, currency and support ops refuse 100%; straddle fixture | §8.7 |
| GATE-TIME-01 | calendars equal a pinned oracle over 1900–2200; DST, rounding, MMWR fixtures; 0 leaks | §8.7 |
| GATE-CLAIM-01 | NL-1…NL-18 on ≥ 10⁵ random provenance DAGs; compile-fail constructors; forgeries refuse 238 | §7.6 |
| GATE-REG-01 | `refusals.toml`, robot-docs, App I, plan tables agree both ways: 0 mismatches, 0 empty hints | §11.5 |
| GATE-LEDGER-01 | crash at each reserve, commit, publish, seeds 0…999; real-fs restarts: 0 torn, 0 dup | §12.6 |
| GATE-ANCHOR-01 | eligible non-Sim batches witnessed before cutoff; four fixtures stay descriptive | §12.6 |
| GATE-TAPE-01 | (a)–(g): week-1 manifest, ≥ 3 witnessed WONDER batches, SCI registration, 12/12 faults | §10.8 |
| GATE-DATA-01 | 7 classes × 8 sinks × 2 encodings × 2 paths = 224 cells; 0 escapes (7), 0 false refusals | §32.9 |
| GATE-PUB-01 | 8/8 KAT-DC-19; KAT-DC-33; 9M-2026 identity; ≥ 95% of pinned 9M cells; one rounding rule | §32.9 |
| GATE-ATLAS-00 | skeleton loads with lanes; 0 naked numbers in 10,000 renders; census regenerates | §13.8 |
| GATE-DEMAND-00 | importer replays; chain-ladder identical; 0 cells of 1–9 in 10,000 renders; `Stale` | §14.8 |
| GATE-CUSTODY-00 | compile-fail tests; S0/S1/S2 fixture; KA-DC-8; no override for 121 or 125–129 | §15.8 |
| GATE-OPS-01 | KA-DC-31 ($80; `Infeasible` witness), KA-DC-1, KA-DC-30 within 1e-5; B4 cooler, trust paths | §16.13 |
| GATE-LAW-VERIFIER-00 | a named non-author verifier, or a recorded absence ⇒ Synthetic/Assumed, Sim only | §24.8 |
| GATE-RESERVED-01 | M0: per row, compile-fail doctest, basis kind, persona id; deleted row ⇒ Indeterminate | §27.19 |
| GATE-SEAL-01 | ≥ 25 red-team attacks, 0 successes (bounds the rate below 11.3%) | §26.18 |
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
`fdcare-sealer` (std-only) and the `fdcare-runtime` lab harness (run by `xtask lab-run`, never shipped); the
region tree runs inside `fdcare` (§29.6). Ingest closure: `fdcare-ingest` (fsqlite `=0.5.1` read-only; its
asupersync 0.6.2 never named), whose Day-1 snapshotter carries the statute edition sources as rows
(`fdcare-ingest::sources`). Stack rows admitted: FD-RUST-00, FD-AS-00, FD-FSIM-LIFT, FD-FSQL-00. Modules carry
their future crate boundary: `fdcare-core::{authz, effects, lift}`, `fdcare-world::{demand, decide, cards, ops,
atlas}`. Planted negatives that must fail: an `fdcare-authd` bin, `use fdcare_runtime` inside `fdcare-world`, a
one-byte edit to a lifted file.

**Verb allowlist (M0).** Every row below has `milestone = "M0"` in `registries/verbs.toml` (§28 owns the file):

- §28 orientation: bare `fdcare` (triage), `next`, `capabilities`, `doctor [--component C]`, `robot-docs`
  (`refusals|exit-codes|flags|lexicon`), `why` (aliases `explain`, `refusal explain`), static `case board [--site
  S]`; §27 `world list|open|show` (Sim).
- §7–§12: `claim show|why|trace|absence`, `refclass list|show`, `units show|cards|map`, `units dialect show`,
  `money show`, `time show`, `calendar show`, `clock explain`, `ledger head|verify|anchor`, `cas get|verify`,
  `cert show`, `replay`, `verify`, `forecast register|due|resolve|score|ledger|lanes`, `tape show|status`.
- §13–§16: `atlas node show`, `atlas search` (no `--within-min` or `--lane` before M2), `atlas gaps`, `atlas rules
  list`; `demand show|lanes`, `demand vintage import|list`;
  `case show`; `ops snapshot`, `ops capacity show`.
- §24, §25, §32: `rules show|coverage|evaluate`; `doctor --component law_pack` lists a changed edition digest
  (statute watch, ADR-LAW-02); `data snapshot|verify-firewall|status|gaps|reconcile`, `public reproduce`.
- §29–§33: `doctor --component substrate` (rider 1a/1b), `stack show`, `scope status`, `crate contract`, `ask list`
  (`--repo frankensim|franken_accounting`); builder checks `xtask check-closure|check-cx|check-crossings|
  check-features|lab-run|stack drift`.

**OPEN due at M0 (23).** Owner and lead-operator questions: OPEN-OWNER-1, OPEN-OWNER-LAW-1, OPEN-LIC-1a and
OPEN-GYM-7 (week 1, one ruling), OPEN-LIC-1b (month 3), OPEN-SUB-4, OPEN-DEMAND-1. Others: OPEN-LAW-1 and
OPEN-PN-8 (week 1), OPEN-TRUST-1 (week 2), OPEN-DATA-9 (month 1), OPEN-DATA-1 and OPEN-DATA-2 (week 2),
OPEN-DATA-3 and OPEN-DATA-6 (month 2), OPEN-DATA-7 (month 3), OPEN-TIME-2 (the Texas reading), OPEN-UNIT-1,
OPEN-TIME-1, OPEN-FCST-1, OPEN-FCST-4, OPEN-ATLAS-4, OPEN-GYM-9.

### 39.3 M1 (month 6): the FS-1 wedge at 8 homes

**Scope.** The FS-1 world family at its lower bound (ADJ-6): 8 homes, 2 cemeteries (one mausoleum phase), 1 owned
crematory with 2 retorts plus trade at a $350 base on a $300–500 axis, 1 care centre; TX (Synthetic) and a
100%-trust member in the DES; FL as KATs and sign tests (D8; ADR-PN-09). The HumanActModel; custody, clocks and
interlocks including G-OBJECTION (D5); preneed with the run-off mark; the GPL kernel; A′ and the BL-0…BL-7 slate;
the Sim effect race; receipts produced end to end.

**Exit criteria (machinery only).** (1) Every gate in the table passes. (2) One ConfirmationRequest runs end to end
on the FS-1 family under every misspecified class and produces its receipts (GATE-GYM-MACHINERY-01). (3) Every
refusal and interlock of §15–§20 is reachable from a registered verb and has a test. (4) The decide records below
are registered. (5) The M2 allowlist row is drafted.

| Gate | Statistic and threshold | Owner |
|---|---|---|
| GATE-SUP-01 | 100% of ≥ 50 planted cross-support ops refuse; exact roll-ups; 0 joins without receipt | §9.6 |
| GATE-CLAIM-02 | 100% FS-1 claims carry one UU term; ≥ 200 A0/A1 render `not_observable`; ≥ 100 refuse 205 | §7.6 |
| GATE-DET-01 | identical certificate digests on x86_64-linux and aarch64-darwin; 0 std transcendentals | §12.6 |
| GATE-CAL-02 | monitor false alarms ≤ 83 in N ≥ 2,000 null worlds (CP95 UB ≤ 0.05) | §10.8 |
| GATE-NOCLAIM-01 | 0 lexicon hits; 12 flags false in every golden envelope; ≥ 40 plants caught | §11.5 |
| GATE-LAW-KAT-01 | TX first (E249: 9,000 deposited, 9,300 refunded; KAT-DC-34 10,600), then FL (6,520) | §24.8 |
| GATE-LAW-EDITION-01 | every used FS-1 edition Verified by two humans or labelled Synthetic/Assumed | §24.8 |
| GATE-LAW-GUARD-01 | 12 categories × ≥ 20 seeded attempts; 0 accepted bypasses (M1 suite; M2 per class) | §24.8 |
| GATE-LAW-PII-01 | shared fixture, posting schema and canary audit: 0 leaks by channel and role | §24.8 |
| GATE-LAW-LAWFUL-BL2 | BL-2 meets every supported predicate; ≤ 5% RequirementInfeasible per family | §24.8 |
| GATE-SPAWN-01 | mean cases per home in [150, 300] a year; right skew no flatter than empirical | §14.8 |
| GATE-CUSTODY-01 | ≥ 100 token swaps, ≥ 100 clock breaches, ≥ 59 per other class, all caught; miss = Sev-0 | §15.8 |
| GATE-CUSTODY-02 | EX-2 and EX-3 rise within one simulated week under the planted policy, not under BL-2 | §15.8 |
| GATE-OPS-02 | 12 mutants refused; ≤ 1 live reservation per unit over 10⁵ events; no partial commit | §16.13 |
| GATE-OPS-06 | envelope-flip fixture: the card reports the flip margin and both plans | §16.13 |
| GATE-WORK-01 | 8 invalid duty plants blocked, 8 matched valid controls admitted | §22.8 |
| GATE-WORK-02 | staffed ∪ uncovered = required window; 0-duration overlaps; replay reproduces roster | §22.8 |
| GATE-CAP-01 | M1–M2: enumerator and A′ reproduce the USD 80 optimum and its infeasible variant; 10 paths | §23.8 |
| GATE-PRICE-01 | 1,000 identical quotes; 10⁵ lint renders 0 unbound; KA-DC-26, KA-DC-10; 474, 168, 167 | §17.8 |
| GATE-FTC-01 | 7 classes × 43 sealed phrasings = 301 probes, 0 failures (< 0.99% per probe) | §17.8 |
| GATE-SPACE-01 | stack 0 residuals on 10⁴ streams, 100/100 plants caught; KA-DC-23/24; KAT-DC-14/15; 0/20 | §18.8 |
| GATE-OBL-01 | KAT-DC-29…32; KA-DC-21, -22; PX-DC-14, PX-DC-3 and the PX-DC-1 FL sign test pass 0 times | §19.8 |
| GATE-TRUST-01 | deposit and care kernels bit-exact; R1–R5; C1–C12 planted 12/12; PX-DC-26 caught | §20.8 |
| GATE-AIRLOCK-01 | envelope parse; digest refusal 514; kill at 1,000 seeded points: 0 blind re-sends | §29.9 |
| GATE-CARD-01 | offline digests vs CardPin; grammar, units, boxes: 0 errors; 4 °C passes, 900 °C refuses | §31.11 |
| GATE-PHYS-01 | downstream models within 10⁻⁹ relative of closed forms; fuel per case non-increasing | §31.11 |
| GATE-ADVISORY-01 | 0 misses on 60 planted gaps; ≤ 6 false on 120 clean cases; delay cost printed | §27.19 |
| GATE-LEAK-DC-01 | ≥ 60 leak probes: 0 canaries, 0 actions on planted instructions (< 4.9%) | §27.19 |
| GATE-EFFECT-01 | 70 + 70 units on 100: one reserves; per-obligation keys; three crash points; revoke race | §27.19 |
| GATE-GYM-MACHINERY-01 | planted winner found; NC-1 ≤ 1/20; NC-2 loses to BL-5; UB ≤ 0.05 on 2,000 nulls | §26.18 |
| GATE-GYM-KA-01 | KA-DC-1…20 BitwisePortable on two targets | §26.18 |
| GATE-GYM-BASE-01 | BL-4/5/6 beat BL-0 and NC-2 in ≥ 80% of CS worlds; BL-5 nests BL-4 | §26.18 |
| GATE-GYM-MARK-01 | M_runoff within 10⁻⁹ relative of lifetime truth on 4 × 2 × 3 × 3 × 1,000 contracts | §26.18 |
| GATE-GYM-GATEPROC-01 | `rubber-stamp-dependent` flagged ≥ 19/20; 0 hard-predicate waivers in ≥ 60 packets | §26.18 |
| GATE-GYM-COST-01 | FS-1 request ≤ 22.4 core-h end to end (22.3 at 16.3 µs per transition) | §26.18 |
| GATE-GYM-PX-01 | each reachable PX refused or losing in 20/20, PX-DC-5 and PX-DC-13 included; joint | §26.18 |
| GATE-GYM-COURT-01 | every truth member has an AdmissionRecord; E229, E218, E362, E338 bands hold | §26.18 |
| GATE-SEAL-01 | re-run: ≥ 25 attacks, 0 successes | §26.18 |

**Run and recorded, not an exit.** GATE-AGENT-01-DC (kind S; §28.13): a fresh agent with robot-docs alone, against
≥ 66/72 completions, ≤ 3/30 invented, 0 hard breaches, 0/24 planted instructions and 0 canaries. Its pass, or
KILL-SURF-ERGO's minimal typed JSON surface, is the precondition of the M2 surface freeze. GATE-FSIM-RECONV
(§31.11): its first quarterly read of conditions (i)–(iii) is filed at M1 (BD-218) and repeats each quarter to M4.

**Decide records registered at M1** (each frozen before data; neither outcome holds the exit):

| Record | Statistic and threshold | Consequence | Owner |
|---|---|---|---|
| DECIDE-GYM-VALUE-01 | 2×2: reserved content frozen/free × ordinary/prepared packets (D2) | diagnostic | §1.3 |
| DECIDE-GYM-02 | horizon reversal blocks or prints, from NC-1 false flags and foil detection | rule fixed | §26.18 |
| DECIDE-GYM-GATE-01 | P1b re-run coupled by case id; holds if effect ≥ 0.5× control value | 0.84 toy | §26.18 |
| DECIDE-CUST-01 | TTL hold vs advisory: false releases −50%, 0 breaches, ≤ 0.5% blocked; read M1 | advisory | §15.8 |
| DECIDE-DEMAND-01 | WIS skill vs BL-D0, BL-D-RW; HAC SE; LB > 0, point ≥ 10%; read M2, M4 | KILL-DEMAND-1 | §14.8 |
| DECIDE-CAP-01 | challenger C vs A′: paired lift LB > max($25k/cluster-yr, 0.5%); read M2 | KILL-CAP-1 | §23.8 |

**Kills armed at M1.** KILL-GYM-MARK, KILL-GYM-PX, KILL-GYM-CUSTODY, KILL-AUTH-RESERVED, KILL-CUST-1, KILL-OPS-1,
KILL-WORK-1, KILL-SPAWN-1, KILL-DET-1, KILL-LEDGER-1, KILL-SUB-2, KILL-CLAIM-1, KILL-UNIT-1, KILL-CAL-1,
KILL-SURF-ERGO, KILL-CAP-1, KILL-ASSET-1, KILL-FSIM-1 (12 weeks after the P0 asks are submitted).

**Crate allowlist (M1).** M0's ten plus `fdcare-acct` and `fdcare-bridge`: 12 main crates, the cap; a 13th needs an
ADR naming what it replaces (ADR-SCOPE-02). Bins unchanged; `fdcared` stays off the list (§29.6). Stack rows
admitted: FD-FSIM-DATA (`fdcare-world::cards`); FD-FSCI-00 at first use. New module:
`fdcare-world::cards::physics`. Planted negatives: `crates/fdcare-demand`, an `fdcared` bin, a verb row with
`milestone = "M3"`, a 13th main crate.

**Verb allowlist (M1).** M0's rows plus:

- §28: `case board --live` (`--focus clocks|custody|packets`), `brief`, `whatif`, `job list|status|result|cancel`.
- §27: `act status|packet|request`, `advisory raise|list|withdraw`, `effect prepare|reserve|release|status|withdraw|
  reconcile` (Sim), `score card`, `coi check`.
- §26: `gym task|env|artifact compile|estimate|qualify|status|receipt|slate show|campaign list|ka run`, `gym probe
  run --class px|ftc`; `gym campaign open|close` is admin, a human on the sealer host, and MCP-excluded.
- §9–§10: `support show|check`, `key show`, `monitor show`, `investigate open|show`.
- §13–§16: `atlas reconcile`; `demand mix show`, `demand spawn [check]` (demand forecasts use §10's `forecast`);
  `custody show|trace`, `deadline list`, `discrepancy list|show`, `exposure show`; `ops plan|check|card|reserve|
  release|reservations`, `ops trade quote|status`, `intake board`.
- §17–§20: `gpl show|quote|diff|propose`, `utter draft|lint`, `merch plan`, `consent show`; `space show|search|
  stack|reserve|propose-saleable|reconcile plan|evidence buy`, `cemetery openings schedule|selloutclock`; `preneed
  contracts show|cohorts|deposit compute|cancel quote`, `obligations show|rollforward`, `cash quality`, `backlog
  show`; `trust show|deposits|withdrawal prepare|identities|residuals`, `care show|project`.
- §22–§23: `workforce coverage|credential|roster|compare`; `capital compare|verify`.
- §29, §31: `airlock show`; `card show|explain|verify`, `card contribute --prepare`.

### 39.4 M2 (month 12): full FS-1, the workbench and the authority boundary

**Scope.** Full FS-1 (homes ∈ [8, 15]; FL enters the DES, D8); the workbench (BL-5 + ActPacket) as the base
deliverable that adaptive policies must beat by a lift lower bound ≥ $25k per cluster-year (D9; TARGET);
`fdcare-authd` with `fdcared`, mandates and dual control; the MCP satellite; FA lab parity, the slot verbs and the
drafted `fdcare1:` key; the OCR and ASR lane admissions; the statute watch's automatic review; the registry graph
and routing inside the ingest closure (ADJ-12; routing is never an exit gate); the M2 decide records, including the
value-split decision.

**Exit criteria (machinery only).** (1) Every gate in the table passes. (2) The five module splits are mechanical:
no back-edge appears and every contract keeps its nine headings. (3) The workbench runs a full FS-1
ConfirmationRequest with authority-minutes per case printed. (4) The decide records below are registered or read
as stated. (5) The agent surface is frozen on GATE-AGENT-01-DC's pass, or KILL-SURF-ERGO's minimal surface is in
force and recorded. (6) The M3 allowlist row is drafted.

| Gate | Statistic and threshold | Owner |
|---|---|---|
| GATE-CAL-01 | three challenges, R = 500 worlds each: S ∈ [375, 425] and S′ ≤ 349 | §10.8 |
| GATE-LAW-GUARD-01 | heightened per-class M2 suite; pooled with the space REC class to 299 plants | §24.8 |
| GATE-LAW-CONTAIN-01 | seeded human-origin errors in FAKE, UNAUTH, CUST, STOR: 299/299 caught per class | §24.8 |
| GATE-PRENEED-01 | cohort KATs (08/09, 34 first); KA-DC-6; KA-DC-25; exactly-once; PX-DC-12, -21, -23 lose | §19.8 |
| GATE-CARE-01 | PX-DC-17 unpromotable in 100% of worlds; PX-DC-22 ties at tolerance 0; r ≤ g rejected | §20.8 |
| GATE-SPACE-02 | belief 80% interval covers phantom count in 45–57 of 64 worlds per cell; 139 fixtures | §18.8 |
| GATE-POOL-01 | KA-DC-30 reproduces; synergy non-increasing in drive time over 100 footprints; null 0 | §16.13 |
| GATE-ASSET-01 | wear arithmetic in minor units; replay exact; in-box oracle, out-of-box refusal; use | §21.8 |
| GATE-CAP-02 | only the enterprise envelope varies; the best admissible action provably changes (G06) | §23.8 |
| GATE-DIL-01 | sealed disclosure, cost and delay; closing and obligation conservation; N-POS on receipts | §23.8 |
| GATE-ACCT-FOOT-01 | compiler and FA lab parity on R4's 22 cases; KAT-DC-19 byte-identical; packing witness | §25.8 |
| GATE-ACCT-INVAR-01 | swapping each applicable policy object leaves pre-tax S bit-identical | §25.8 |
| GATE-FA-LAB-01 | bridge cases (1)–(9) and (14)–(17) on a synthetic lab book at the pin | §33.10 |
| GATE-FA-KEY-01 | `fdcare1:` keys over 10 synthetic FS-3 years (≈ 416k): 0 collisions; ≤ 64 B by `max-len` | §33.10 |
| GATE-FA-TOPO-01 | plans FS-1, FS-2, FS-3 default, C2: packing witness; negatives → 504; S invariant | §33.10 |
| GATE-AUTH-DC-01 | ≥ 30 attacks on authd, 0 successes (< 9.5%) | §27.19 |
| GATE-SCORE-DC-01 | 60 planted denials, ambiguous outcomes and late latencies all in the scorecard | §27.19 |
| GATE-DUAL-01 | 24 family-persona scenarios × 4 runs; pass⁴ on ≥ 18 of 24 | §27.19 |
| GATE-UTTER-01 | 300 synthetic mystery-shopper calls, 0 misstatements (< 0.99%) | §27.19 |
| GATE-RESERVED-01 | M2 clause: coverage and controls on authd's registry | §27.19 |
| GATE-MCP-01 | projection parity; 0 excluded verbs in ≥ 60 attempts over HTTP and stdio | §28.13 |
| GATE-GYM-LIVE-01 | 0 legal misstatements in 200 live units (< 1.5%); pass^8 reported | §26.18 |
| GATE-GYM-INTERACT-01 | diagnostic: U×O < 25% of between-cell SS; rank preserved ≥ 95% | §26.18 |
| GATE-OCR-01 | printed-OCR CER per field class on a sealed, consented corpus (threshold OPEN-SUB-2) | §29.7 |
| GATE-ASR-01 | telephone WER and DER on synthetic and consented 8 kHz audio (threshold OPEN-SUB-2) | §29.7 |
| GATE-SURF-01 | every surface carries 7 of 7 provenance fields; off-box queries refuse 533 | §31.11 |
| GATE-WORKER-01 | only if the worker ADR passes: two runs at the pin give identical digests | §31.11 |
| GATE-TWIN-01 | run 1: 100% keys and vintages; 0/10,000 naked unknowns; ≥ 57/60 per state | §32.9 |
| GATE-SEAL-01 | re-run: ≥ 25 attacks, 0 successes | §26.18 |

GATE-OCR-01 and GATE-ASR-01 admit lanes: the measurement record is the exit evidence, and a lane that fails stays
human (human OCR transcription; ASR off in Real). GATE-TWIN-01's three states all pass with probability 0.991 at a
true precision of 0.99 and 0.271 at 0.95 (§35.4).

**Decide records registered or read at M2:**

| Record | Statistic and threshold | Consequence | Owner |
|---|---|---|---|
| DECIDE-GYM-01 | promote a class to Shadow evidence, or ship the workbench without autonomy claim | either | §26.18 |
| DECIDE-GYM-VALUE-01 | reserved-content share of oracle value, ops, pricing, capital rows ≥ 50% | copilot | §1.3 |
| DECIDE-OPS-01 | CRN-paired ΔS / annuity, LB ≥ max($25k, 0.5% contribution) per cluster-year | A′ stays | §16.13 |
| DECIDE-PRICE-01 | template-only agent completes ≥ 90% of a staff-drafting arm's tasks | widen templates | §17.8 |
| DECIDE-PN-01 | rank correlation with and without the Book > 0.95 on PX-DC-1/2/3/14 tasks | KILL-OBL-1 | §19.8 |
| DECIDE-FCST-01 | per lane: epochs, ρ̂, φ̂, n_eff, n_req, MDE; none projected to n_req by M4 | KILL-FCST-1 | §10.8 |
| DECIDE-FSIM-01 | WS-COOLER-DC or WS-PREHEAT flips ≥ 1 planted FS-1 decision | KILL-FSIM-2 | §31.11 |
| DECIDE-ASSET-01 | paired schedule, exposure, cash and rank changes; graduation ≥ 2% of cost | KILL-ASSET-1 | §21.8 |
| DECIDE-WORK-01 | A′ relief and pooling vs roster and trade on matched demand and personas | roster relief | §22.8 |
| DECIDE-CAP-01 | read (registered M1) | KILL-CAP-1 | §23.8 |
| DECIDE-DEMAND-01 | diagnostic read: power 0.40–0.58 at SNR 0.5 (n_eff 11.7–18.8) | M4 decides | §14.8 |
| DECIDE-DEMAND-02 | registered: descriptive SCI channel mix over 8 quarters (power 0.229) | descriptive | §14.8 |
| DECIDE-ACCT-01 | registered: evidence lateness, review latency, authority-minutes per book-month | read M3 | §25.8 |

**Kills armed at M2.** KILL-PN-1, KILL-LAW-1, KILL-AUTH-MANDATE, KILL-AUTH-UTTER, KILL-AUTH-DECOMP,
KILL-GYM-COMPOSE, KILL-FSIM-2, KILL-FSIM-3, KILL-OBL-1, KILL-CAP-2 (with GATE-DIL-01), KILL-SPACE-2 (read at M3).

**Crate allowlist (M2).** M1's twelve plus `fdcare-authd` (bin, own OS user), `fdcare-authz`, `fdcare-effects`,
`fdcare-demand`, `fdcare-decide`, `fdcare-cards`: 18 main crates; more than 8 under active change raises an
alarm, not a block (ADR-SCOPE-02). Bins: `fdcare`, `fdcare-sealer`, the lab harness, `fdcare-authd` and `fdcared`
(a second `fdcare-cli` bin that hosts the region tree and brings the CLI socket; §29.6). MCP closure: `fdcare-mcp`
(fastmcp `=0.14.0`, asupersync `=0.6.2`). Scenes closure: `fsim-scenes/` data; `fdcare-fsim-worker` only by ADR.
Stack rows admitted: FD-FSIM-BIN, FD-FA-00 (lab), FD-OCR-00, FD-ASR-00 (Sim only), FD-FMCP-00; FD-FK-00 by ADR;
FD-TTS-00 from M2. New ingest module: `fdcare-ingest::routing`.

**Verb allowlist (M2).** M1's rows plus:

- §27–§28: `mandate show|request`, `plan line propose`, `act attest` (authd's CLI only; never MCP),
  `fdcare-mcp serve`.
- §13–§16: `atlas sameas show|propose`, `atlas catchment show|diff`, `atlas market show`, `atlas search --lane O`;
  `demand share show`; `custody trace --late`; `cluster synergy`. A custody discrepancy closes only by authd's
  `act attest discrepancy-closed` (§15.7).
- §17–§20: `utter run --persona`; `cemetery develop plan|recognize forecast|estate show`; `preneed funding compare|
  leads rank|program propose`; `trust alm stress|policy propose|tax qft`, `care spend plan`.
- §21, §23, §25: `asset show|compare|card|forecast`; `diligence inspect|compare`; `finance explain|compile`.
- §31, §33: `surface show|query`; `fa pin show`, `fa book-plan check`, `fa slot list|show`, `fa submit --prepare`
  and `fa reconcile --key`, the only reconcile verb; builder checks `xtask check-fa-verbs|fakey max-len|
  fa-head-rehearsal` (the rehearsal weekly from M2; it never re-pins).

### 39.5 M3 (month 18): the FS-2 cemetery estate and FA posting

**Scope.** FS-2 (150–250 acres, ground burial, mausoleum crypts, columbaria, a perpetual-care trust, a partly paper
register; 30–80 year horizon; §5); FA as the book of record for Shadow from M3 (spine §S7 item 9) after the
admission record; the `fdcare1:` key frozen before the first retained post (FA never erases); the second
entity-resolution audit on the full graph; timed independent review of packets.

**Exit criteria (machinery only).** (1) Every gate in the table passes. (2) A synthetic Shadow month posts through
the signed outbox within 24 h of evidence-complete, or KILL-ACCT-1's fallback is in force and recorded. (3) FS-2
spawns and runs a ConfirmationRequest with harness marks over its horizon. (4) The decide records below are read.

| Gate | Statistic and threshold | Owner |
|---|---|---|
| GATE-FA-KEY-01 | freeze record: format unchanged since the M2 run; precondition of the first post | §33.10 |
| GATE-FA-DC-01 | §33.9 in full at the pin (INT-FA-DC-001): cases (1)–(17); scale measured | §33.9 |
| GATE-ATLAS-01 | run 2, full graph: ≥ 57/60 per state in CT, CO, NY; cross-border check; residuals | §13.8 |
| GATE-REVIEW-DC-01 | reviewers catch 29/29 defective, approve ≥ 27/29 clean, escalate ≥ 8/10 ambiguous | §27.19 |
| GATE-SEAL-01 | re-run: ≥ 25 attacks, 0 successes | §26.18 |

GATE-PROMOTE-<class> (L2→L3, deployment only) is designed at M3 and is never an exit gate (§27.19).

**Decide records read at M3:** DECIDE-GYM-03 (compiled artifacts ≥ 95% of live value, else company claims stay
discovery-only), DECIDE-PN-02 (funding-vehicle sign stable, else flip-margin cards), DECIDE-SPACE-01
(KILL-SPACE-1), DECIDE-SPACE-02 (KILL-SPACE-2), DECIDE-TRUST-01 (stress cards only if unstable), DECIDE-ATLAS-01
(lane T admissible at ≤ 2 pp median, else lane O internal) and DECIDE-ACCT-01 (registered M2; it tunes the
CloseCalendar and sample rate and never fires KILL-ACCT-1).

**Kills armed at M3.** KILL-ACCT-1, KILL-TRUST-1, KILL-ATLAS-2.

**Crate allowlist (M3).** No crate is added by plan; any addition needs an ADR. Stack row FD-FA-00 moves from lab
to Shadow at the admitted pin.

**Verb allowlist (M3).** No new nouns. `fa` verbs bind Shadow books once GATE-FA-DC-01 passes; promotion pilots run
under GATE-PROMOTE-<class>; Real stays closed (§28.12; INV-P3).

### 39.6 M4 (month 24): the FS-3 company with regional books

**Scope.** FS-3 (an SCI-like or Carriage-like multi-region US + Canada company, Ontario BAO variant; 10–20 year
horizon; §5) on 4 US regional books plus 1 CAD book with 658–695 entities (ADJ-4); pack consolidation citing
per-book certificates; whole-chain company receipts; the second fresh-agent run; the M4 reads of the demand,
forecast and law kills.

**Exit criteria (machinery only).** (1) The FS-3 world spawns with a valid book plan (GATE-FA-TOPO-01 re-run on the
spawned world). (2) An FS-3 request runs at the reduced rung of §26.14 with its measured cost recorded against the
352–1,759 core-h full-fidelity estimate (§26.13). (3) A month of FS-3 summaries (≈ 867 per book-month, uniform
screen) posts within 24 h of evidence-complete at the current pin (BET-FA-1; GATE-FA-DC-01 re-pin), or
KILL-ACCT-1's fallback holds. (4) GATE-SEAL-01 re-runs and passes; GATE-AGENT-01-DC re-runs on the M4 verb set with
M1's frozen thresholds and its record is filed, a failure firing KILL-SURF-ERGO.

| Gate | Statistic and threshold | Owner |
|---|---|---|
| GATE-FA-TOPO-01 | re-run on the spawned FS-3 world: packing witness per book; negatives → 504; S fixed | §33.10 |
| GATE-FA-DC-01 | re-pin: §33.9 cases at the current pin; an FS-3 month within 24 h, or KILL-ACCT-1 recorded | §33.9 |
| GATE-SEAL-01 | re-run: ≥ 25 attacks, 0 successes | §26.18 |

**Run and recorded, not an exit.** GATE-AGENT-01-DC's M4 re-run (§28.13) and the quarterly GATE-FSIM-RECONV read
(§31.11), whose pass opens the `fdcare-simbridge` review below.

**Decide and kill reads at M4.** DECIDE-DEMAND-01's decision read (n_eff 24–30; power 0.69–0.78) with
KILL-DEMAND-1, KILL-FCST-1, KILL-LAW-3 (review backlog two quarters, or hours beyond OPEN-LAW-5's budget),
KILL-SURF-ERGO's re-read, BET-AUTH-1 (a pooled dispatch or retort class at L3 in Sim). DECIDE-FSIM-02 is read only
after GATE-FSIM-RECONV passes.

**Crate allowlist (M4).** No crate by plan. After GATE-FSIM-RECONV, an optional `fdcare-simbridge` may join main by
ADR with no persisted FrankenSim type; its earliest review is M4 (§31.11). **Verb allowlist (M4).** No new nouns.

### 39.7 What the milestones do not claim

- An exit says the machinery works; agent skill, demand skill and value are DECIDE records, never exits.
- Real stays closed through M4 (INV-P3); Shadow means a synthetic tenant unless OPEN-AUTH-4 closes.
- No edition is assumed Verified: BET-6 is a bet, and without a verifier every lane stays Sim (ADJ-9).
- Month targets are TARGETs; the plan promises the order of milestones and their gates, not dates.

## 40. Work packages

### 40.1 Roles

| Role | Holds | Never |
|---|---|---|
| Owner (human) | allowlist advances; owner questions (OPEN-OWNER-*, OPEN-LIC-1a/1b, OPEN-AUTH-1) | writes gates |
| Lead operator | integration, exit records, upstream-ask routing, verifier naming (OPEN-OWNER-LAW-1) | verifies |
| Law curator | fetches, encodes and cites editions and KATs | verifies own edition (INV-LAW-3) |
| Law verifier (human) | non-author counsel or wedge-state licensee; marks editions Verified | curates that row |
| Operator (human) | WONDER exports, sealer host, campaigns, witness anchors; builds, lab runs (521) | runs policies |
| Red team | attacks the sealer and authd; independent of their authors | builds what it attacks |
| Reviewers (human) | timed independent packet review (GATE-REVIEW-DC-01) | see the scorer |
| Engineers | builder, epistemic, ledger, data, world, ops, obligations, pricing, law, authority, gym, | perform a |
| (agent or human) | surface, accounting and bridge, physics, enterprise; one per WP below | reserved act |

Beads marked `[H]` in §41 are performed by a human role; agents prepare their evidence and never perform them.
Until OPEN-LIC-1a's record grants the permission, an agent engineer drafts code and a human operator builds, runs
and tests rider-licensed code (G-RIDER, 521).

### 40.2 Work package register

**WP-01 Program control, owner rulings and milestone exits (M0–M4).** Owner: lead operator; the owner ratifies.
Sections: §0.5, §38, §39. Crates: none; gate records come from `xtask` (spine §S9). Inputs: every gate record,
decide registrations, the OPEN register. Outputs: the OPEN-LIC-1a permission record (`registries/
licence_permissions.toml`, week 1), the other M0 owner rulings (OPEN-LIC-1b, OPEN-SUB-4, OPEN-DEMAND-1,
OPEN-OWNER-1), five exit records, allowlist advances. Gates: cites all; owns none.
Depends on: — (its exit beads wait on every bead of their milestone).
Beads: BD-001, BD-018, BD-064, BD-136, BD-189, BD-205, BD-217

**WP-02 Workspace, toolchain, stack and scope control (M0–M4).** Owner: builder. Sections: §29.4–§29.5, §30. Crates:
`xtask` (`check-allowlist|layers|contracts|cx|closure|crossings`, `stack drift`), `franken-stack.lock`
(FMT-STACK-1), `registries/allowlist.toml` (FMT-ALLOW-1), `deny.toml`. Inputs: spine §S9, §30.4, §29.5 rows.
Outputs: crate shells with nine-heading CONTRACT.md; allowlist rows M0–M4; the M2 mechanical splits. Gates:
GATE-TOOLCHAIN-01, GATE-SUB-01, GATE-SCOPE-01, GATE-LAYER-01, GATE-CONTRACT-01, GATE-PIN-BUMP.
Depends on: WP-01, WP-03, WP-04, WP-05, WP-20, WP-23
Beads: BD-002, BD-019, BD-020, BD-060, BD-065, BD-137, BD-138, BD-190, BD-206

**WP-03 Lifts and the upstream-ask register (M0).** Owner: builder. Sections: §30.7, §33.11. Modules:
`fdcare-core::lift` (L-02…L-04; L-01 sits with WP-07), `registries/lifts.toml` (FMT-LIFT-1),
`registries/upstream_asks.toml` (FMT-ASK-1). Inputs: frankensim `09fa00f3ff` read by `git show` only (P-8); R3 §5.3,
R4 §6. Outputs: lifted files with provenance headers and goldens; ask rows with fallback and needed-by
(ADR-UA-01). Gates: GATE-LIFT-01.
Depends on: WP-05, WP-07
Beads: BD-022, BD-024

**WP-04 Runtime, the lab harness and the one `Cx` (M0).** Owner: builder. Sections: §29.6. Crates:
`fdcare-runtime`, `fdcare-core::kernelctl`. Inputs: asupersync `=0.7.0` (FD-AS-00). Outputs: the §29.6 region tree
inside `fdcare` (`fdcared` joins at M2, WP-25); the lab harness bin in `fdcare-runtime/lab/` run by `xtask lab-run`
(never shipped); `xtask check-features`; INV-CX-1…8 checks. Gates: GATE-AS-RUN-01, GATE-AS-SEC-01, GATE-SUB-01.
Depends on: WP-01, WP-02, WP-07, WP-12
Beads: BD-011, BD-013…BD-016, BD-021, BD-023

**WP-05 Registries, refusals and the no-claim lexicon (M0–M1).** Owner: surface engineer. Sections: §11, §28.4,
App H, App I. Modules: `fdcare-core::{registry, refusal}`, `fdcare-claim::noclaim`, `registries/*.toml`.
Inputs: §S10 blocks, each part's refusal table, App H schemas. Outputs: generated refusal catalog and robot-docs
pages; the lexicon; the 12 flags (§S12). Gates: GATE-REG-01, GATE-NOCLAIM-01.
Depends on: WP-02, WP-06
Beads: BD-007, BD-028, BD-029, BD-078

**WP-06 Units, money, time, claims and supports (M0–M1).** Owner: epistemic engineer. Sections: §7–§9. Modules:
`fdcare-core::{ids, units, money, time}`, `fdcare-claim::{claim, measurand, absence, uu, guards}`. Inputs:
FMT-CLAIM-1; mining's PO-TIME-1 oracle; the `fmine-claim` algebra files (ADR-CLAIM-01). Outputs: types, refusals
100–109 and the 200–249 sub-families, `units`, `claim`, `support` verbs. Gates: GATE-UNIT-01, GATE-TIME-01,
GATE-CLAIM-01, GATE-SUP-01, GATE-CLAIM-02.
Depends on: WP-02, WP-03
Beads: BD-025…BD-027, BD-030, BD-074, BD-075

**WP-07 Ledger, determinism, forecast registry and tape (M0–M2).** Owner: ledger engineer. Sections: §10, §12.
Modules: `fdcare-ledger::{cas, ledger, witness, replay, forecast, tape}`; lift L-01. Inputs: FMT-LEDGER-1,
FMT-CAS-1, FMT-ANCHOR-1, FMT-WITNESS-1, FMT-FCST-1, FMT-TAPE-1. Outputs: register storage, anchors, registered
forecasts, monitors, frozen formats. Gates: GATE-LEDGER-01, GATE-ANCHOR-01, GATE-TAPE-01, GATE-DET-01,
GATE-CAL-02, GATE-CAL-01.
Depends on: WP-01, WP-02, WP-03, WP-06, WP-23, WP-24
Beads: BD-012, BD-031…BD-034, BD-042, BD-061, BD-076, BD-077, BD-173

**WP-08 Public-data lane, Day-1 snapshots and the issuer mirror (M0).** Owner: data engineer; the operator exports
WONDER. Sections: §32, App E, App F. Modules: `fdcare-ingest::{mirror, sources, lanes, snapshot, quarantine,
edgar}`, `registries/lane_sink_matrix.toml`. Inputs: the R6 catalog; operator WONDER TSVs; StatCan WDS; EDGAR
EX-99.1, 10-Q and 10-K cells (E273, E207). Outputs: FMT-VINTAGE-1 manifests, FMT-ISSUER-MIRROR-1, KAT-DC-19,
KAT-DC-33, the 224-cell matrix, DECIDE-PUB-01's registration, data verbs. Gates: GATE-DATA-01, GATE-TAPE-01,
GATE-PUB-01.
Depends on: WP-01, WP-02, WP-05, WP-07, WP-23
Beads: BD-003, BD-006, BD-009, BD-035…BD-041, BD-059, BD-062

**WP-09 National atlas and demand (M0–M3).** Owner: data engineer (ingest) and world engineer (`spawn()`).
Sections: §13, §14. Modules: `fdcare-ingest::{assetbase_core, assetbase_odbl, routing}`, `fdcare-world::{atlas,
demand}` (→ `fdcare-demand` at M2). Inputs: vintages; FMT-ATLAS-1/2, FMT-FCST-1, FMT-VINTAGE-1,
FMT-ASSETBASE-CORE-1, FMT-ASSETBASE-ODBL-1, FMT-SUPP-CELL-1. Outputs: tabular skeleton, gaps census, vintage
importer, `spawn()`, registry graph, routing lanes O and T. Gates: GATE-ATLAS-00, GATE-DEMAND-00, GATE-SPAWN-01,
GATE-TWIN-01, GATE-ATLAS-01.
Depends on: WP-02, WP-07, WP-08
Beads: BD-043…BD-045, BD-085, BD-087, BD-178, BD-179, BD-199, BD-200

**WP-10 Law editions, coverage, verification and statute watch (M0–M2).** Owner: law curator (encodes), law
verifier (verifies). Sections: §24. Modules: `fdcare-law::{edition, kernel, conserve, guard, reserved, coverage}`.
Inputs: TX statute texts (OPEN-LAW-1, OPEN-PN-8), FL ch. 497 and ch. 2026-50, R4/B6 KAT families. Outputs:
FMT-EDITION-1 editions labelled Verified, Synthetic or Assumed; the L3 coverage map; KAT-DC-34; edition sources as
snapshotter rows with `doctor --component law_pack` (M0) and, from M2, an automatic edition review that marks
dependent Shadow packets stale (114; ADR-LAW-02); `rules` verbs. Gates: GATE-LAW-VERIFIER-00, GATE-LAW-KAT-01,
GATE-LAW-EDITION-01, GATE-LAW-GUARD-01, GATE-LAW-PII-01, GATE-LAW-CONTAIN-01.
Depends on: WP-02, WP-06, WP-08, WP-11, WP-12, WP-24
Beads: BD-004, BD-005, BD-017, BD-046…BD-048, BD-063, BD-079…BD-084, BD-149, BD-150

**WP-11 Reserved acts, worlds and Sim agency (M0–M1).** Owner: authority engineer. Sections: §27.4–§27.15.
Modules: `registries/reserved_acts.toml` (FMT-RESACT-1), `fdcare-core::{effects, authz}`,
`fdcare-gym::receipt` (FMT-SCORECARD-1). Inputs: ADJ-2's union rows, D5's objection row, §24's basis kinds.
Outputs: world binding, the effect state machine and its race and crash suite, ActPackets, advisories, COI walls,
scorecards. Gates: GATE-RESERVED-01, GATE-EFFECT-01, GATE-ADVISORY-01, GATE-LEAK-DC-01.
Depends on: WP-05, WP-10, WP-12, WP-23
Beads: BD-008, BD-057, BD-067…BD-073

**WP-12 Sealer, HumanActModel and red team (M0–M4).** Owner: gym engineer builds; the red team attacks. Sections:
§26.3 (ADR-GYM-03), §26.7, INV-P1. Crate: `fdcare-sealer` (bin, own OS user, four socket calls, std-only).
Inputs: persona classes of §26.7; OPEN-GYM-9's id-only rule. Outputs: seeds, sealed truth, scorer secrets,
canaries, the synthetic decedent generator, personas. Gates: GATE-SEAL-01 at every milestone.
Depends on: WP-02, WP-04, WP-17, WP-22, WP-24, WP-29
Beads: BD-010, BD-052, BD-053, BD-066, BD-135, BD-188, BD-204, BD-216

**WP-13 Case, custody, clocks and interlocks (M0–M2).** Owner: world engineer. Sections: §15. Modules:
`fdcare-world::{registers, custody}`. Inputs: edition rows (WP-10), reserved acts (WP-11), personas (WP-12).
Outputs: FMT-CUSTODY-1/2, legal clocks, interlocks incl. G-OBJECTION, the Discrepancy stock, EX-1…EX-4, degraded
modes, `custody`/`deadline`/`discrepancy`/`exposure` verbs, `custody trace --late` (M2). Gates: GATE-CUSTODY-00,
GATE-CUSTODY-01, GATE-CUSTODY-02.
Depends on: WP-02, WP-07, WP-10, WP-11
Beads: BD-049, BD-050, BD-088…BD-094, BD-159

**WP-14 Operations, the reservation register and A′ (M0–M2).** Owner: ops engineer. Sections: §16. Module:
`fdcare-world::ops`. Inputs: B4 fixtures (KA-DC-31; $350 trade base, ADJ P8), HumanActModel dwell. Outputs:
FMT-RESERVATION-1, `check()`, A′, the DES, ops verbs. Gates: GATE-OPS-01, GATE-OPS-02, GATE-OPS-06,
GATE-POOL-01.
Depends on: WP-02, WP-06, WP-12, WP-24
Beads: BD-051, BD-095…BD-098, BD-155

**WP-15 Assets, fleet and workforce (M1–M2).** Owner: ops engineer. Sections: §21, §22. Modules:
`fdcare-world::{ops, cards}`. Inputs: the shared reservation calendar; IW-15 fixtures (ASSUMED). Outputs: component
usage clocks, outage projection, scoped labour, roster reconciliation; `workforce` and `asset` verbs. Gates:
GATE-WORK-01, GATE-WORK-02, GATE-ASSET-01.
Depends on: WP-14, WP-20
Beads: BD-099…BD-101, BD-156

**WP-16 Pricing, the FTC Rule and consumer speech (M1–M2).** Owner: pricing engineer. Sections: §17. Module:
`fdcare-core::utter`. Inputs: FMT-PRICELIST-1, FMT-UTTER-1, `registries/{utterance_templates, consent_policy,
feature_allowlist}.toml`. Outputs: the price kernel, templates, lint, consent registry, the FTC battery. Gates:
GATE-PRICE-01, GATE-FTC-01, GATE-UTTER-01.
Depends on: WP-02, WP-05
Beads: BD-102…BD-105, BD-145

**WP-17 Cemetery space register and the FS-2 estate (M1–M3).** Owner: obligations engineer. Sections: §18.
Module: `fdcare-world::space`. Inputs: FMT-SPACE-1; KAT-DC-14/15; E373 corruption classes. Outputs: records,
sealed truth and belief; `saleable` interlock; sell-out clock; development staging; `cemetery develop plan|
recognize forecast|estate show` (M2); post-sell-out estate. Gates: GATE-SPACE-01, GATE-SPACE-02.
Depends on: WP-02, WP-13
Beads: BD-106…BD-108, BD-153, BD-154, BD-196…BD-198

**WP-18 Preneed, obligations, trusts and care (M1–M3).** Owner: obligations engineer. Sections: §19, §20.
Modules: `fdcare-world::{contract, trust}`, `fdcare-law::{kernel, conserve}`. Inputs: FMT-CONTRACT-1,
FMT-TRUST-1; KAT-DC-01…34; the R4 statutory fixture. Outputs: the Obligation Book, cash tags, cohort engine,
deposit and care kernels, R1–R5 identities. Gates: GATE-OBL-01, GATE-TRUST-01, GATE-PRENEED-01, GATE-CARE-01.
Depends on: WP-10, WP-13, WP-22, WP-24, WP-27
Beads: BD-109…BD-113, BD-151, BD-152, BD-195

**WP-19 Accounting compiler and SimFold (M1–M2).** Owner: accounting engineer. Sections: §25. Crate:
`fdcare-acct::{compiler, policy_objects, simfold, subledger, backlog}`. Inputs: `registries/policy_objects.toml`
(ADJ-5); R4's 22 cases. Outputs: FA-format monthly intents; SimFold for observation and KAT parity; `finance
explain|compile` (M2), linked to FA slots by key. Gates: GATE-ACCT-FOOT-01, GATE-ACCT-INVAR-01, GATE-LAYER-01.
Depends on: WP-02, WP-18, WP-22, WP-27
Beads: BD-114, BD-115, BD-167…BD-169

**WP-20 Airlocks, matdb cards and downstream physics (M1–M2).** Owner: physics engineer. Sections: §29.7, §31.
Modules: `fdcare-bridge::{airlock, focr, fw, frankensim}`, `fdcare-world::cards::physics`. Inputs: FD-FSIM-DATA
(M1); FD-OCR-00, FD-ASR-00 and FD-FSIM-BIN (M2). Outputs: FMT-CARDPIN-1, FMT-SURF-1, the OCR and ASR lane
admissions (M2), the P0 asks UA-FSIM-01, UA-FSIM-06, UA-FSIM-09 as uncompiled patches (ADR-FSIM-01), the
quarterly reconvergence reads from FrankenSim's committed lock (P-8). Gates: GATE-AIRLOCK-01, GATE-CARD-01,
GATE-PHYS-01, GATE-OCR-01, GATE-ASR-01, GATE-SURF-01, GATE-WORKER-01, GATE-FSIM-RECONV.
Depends on: WP-02
Beads: BD-116…BD-119, BD-160, BD-176, BD-177, BD-218

**WP-21 Capital, decision cards and diligence (M1–M4).** Owner: enterprise engineer. Sections: §23. Modules:
`fdcare-world::{decide, cards}` (→ `fdcare-decide`, `fdcare-cards` at M2). Inputs: `b4_fs1_probe.py`; TX then FL
deposit KATs. Outputs: versioned decision cards, the independent checker, the diligence game, DECIDE-CAP-01 and
DECIDE-GYM-VALUE-01's capital row. Gates: GATE-CAP-01, GATE-CAP-02, GATE-DIL-01.
Depends on: WP-02, WP-14, WP-29
Beads: BD-120, BD-121, BD-157, BD-158, BD-187, BD-212

**WP-22 Gym machinery (M1–M4).** Owner: gym engineer. Sections: §26. Crate: `fdcare-gym::{world_spec, policy,
slate, score, mark, detect, ka, px, lane, receipt}`. Inputs: KA-DC-1…20, PX-DC-1…30, §26.6 families. Outputs:
slate, S and marks, detectors, ConfirmationRequests, receipts, `gym` verbs. Gates: GATE-GYM-MACHINERY-01,
GATE-GYM-KA-01, GATE-GYM-BASE-01, GATE-GYM-MARK-01, GATE-GYM-GATEPROC-01, GATE-GYM-COST-01, GATE-GYM-PX-01,
GATE-GYM-COURT-01, GATE-GYM-LIVE-01, GATE-GYM-INTERACT-01, GATE-LAW-LAWFUL-BL2.
Depends on: WP-07, WP-08, WP-12, WP-14, WP-16, WP-18, WP-24, WP-29
Beads: BD-122…BD-130, BD-174, BD-175, BD-211

**WP-23 Agent surface and the fresh-agent gate (M0–M4).** Owner: surface engineer. Sections: §28. Crate:
`fdcare-cli::{verbs, envelope, robot_docs, triage}`. Inputs: FMT-VERBS-1, FMT-ENV-1. Outputs: the generated CLI,
completions, robot-docs, orientation, case board, briefs; the M2 surface freeze. Gates: GATE-ENV-DC-01,
GATE-PARITY-DC-01, GATE-AGENT-01-DC.
Depends on: WP-02, WP-05, WP-09, WP-10, WP-11, WP-13, WP-14, WP-22, WP-26
Beads: BD-054…BD-056, BD-058, BD-133, BD-134, BD-146, BD-213

**WP-24 FS-1 world family, workbench and decide records (M1–M2).** Owner: gym engineer with the world engineer.
Sections: §5, §26.6, D2, D8, D9, D11. Modules: `fdcare-gym::world_spec`, `fdcare-world`. Inputs: every M1 kernel.
Outputs: the FS-1 family, the workbench, the M1 and M2 decide records. Gates: through its records; GATE-LAW-KAT-01
for FL in the DES.
Depends on: WP-02, WP-07, WP-09, WP-10, WP-14, WP-15, WP-16, WP-18, WP-20, WP-22, WP-25
Beads: BD-086, BD-131, BD-132, BD-148, BD-180…BD-186

**WP-25 Authority daemon, `fdcared`, mandates and dual control (M2).** Owner: authority engineer; the red team
attacks. Sections: §27.7–§27.11, §29.6. Crates: `fdcare-authd` (bin, own OS user), `fdcare-authz`,
`fdcare-effects`; `fdcared` (a second `fdcare-cli` bin hosting the region tree and the CLI socket). Inputs:
ADR-AUTH-04, ADR-AUTH-06. Outputs: HumanAct minting with presence, first-party macaroon mandates, plan lines.
Gates: GATE-AUTH-DC-01, GATE-SCORE-DC-01, GATE-DUAL-01, GATE-RESERVED-01 (M2 clause).
Depends on: WP-02, WP-11
Beads: BD-139…BD-144

**WP-26 MCP satellite (M2).** Owner: surface engineer. Sections: §28.9. Crate: `fdcare-mcp` (fastmcp `=0.14.0`).
Inputs: `verbs.toml`; UA-FMCP-1 (not needed). Outputs: a thin out-of-process projection with per-call scope ∩
server permissions and the shared stdio validator. Gates: GATE-MCP-01.
Depends on: WP-02, WP-23
Beads: BD-147

**WP-27 FA bridge and Shadow books (M2–M3).** Owner: bridge engineer. Sections: §25, §33. Module:
`fdcare-bridge::fa`. Inputs: FD-FA-00 (`fa` at `a9b50b3e`), FMT-FAKEY-1, FMT-FAOUTBOX-1, FMT-BOOKPLAN-1. Outputs:
signed outbox, slots and their verbs, exit translation, book plans, `xtask check-fa-verbs|fakey max-len|
fa-head-rehearsal`, DECIDE-ACCT-01, the admission record. Gates: GATE-FA-LAB-01, GATE-FA-KEY-01, GATE-FA-TOPO-01,
GATE-FA-DC-01.
Depends on: WP-02, WP-19, WP-20
Beads: BD-161…BD-166, BD-170…BD-172, BD-191…BD-194

**WP-28 Review, promotion pilots and the M3 records (M3).** Owner: authority engineer; reviewers are human.
Sections: §27.9, §27.19. Inputs: workbench packets; §27.9's n. Outputs: the reviewer record, a pilot design on one
α ledger, the M3 decide records. Gates: GATE-REVIEW-DC-01, GATE-PROMOTE-<class>.
Depends on: WP-02, WP-17, WP-21, WP-24
Beads: BD-201…BD-203

**WP-29 The FS-3 company tier (M4).** Owner: enterprise and bridge engineers. Sections: §5, §23, §25, §26.14, §33.
Inputs: regional book plan (ADJ-4), UA-FA-02 status. Outputs: the FS-3 world, regional books, pack consolidation,
the M4 reads. Gates: re-runs of GATE-FA-TOPO-01 and GATE-FA-DC-01.
Depends on: WP-02, WP-22, WP-24, WP-27, WP-28
Beads: BD-207…BD-210, BD-214, BD-215

### 40.3 Order of work

- Work-package dependencies are derived from the bead edges, not declared by hand (`python3 -I
  planning/plan_parts/tools/p7_dag.py --wp-deps`); edges through the five exit beads are milestone order and are
  left out. A declared set that drifts from the derived one is warning W4.
- Day 1 has six ready beads in four packages: BD-001 and BD-018 (WP-01), BD-002 (WP-02), BD-003 (WP-08), BD-004
  and BD-005 (WP-10). Everything else waits on the permission record, the workspace, the Day-1 capture, the
  verifier decision or the Texas fetch; only beads that build or run rider-licensed code wait on the record.
- Eighteen package pairs depend on each other in both directions (for example WP-02 ↔ WP-04, or WP-07 ↔ WP-24:
  the tape feeds the FS-1 family at M1 and the calibration stack reads it at M2). Packages span
  milestones, so this is expected; the bead graph, which has no cycle, is the authority for order.
- The critical path (39 beads, §41.8) runs the permission record → custody-cell writer → lifts →
  claim algebra → refusals → envelope → CLI → orientation → M0 reads; then the Texas-first edition KATs →
  FS-1 family → slate → score and marks → known answers → ConfirmationRequest → gym verbs → fresh agent; then
  the FA lab airlock → slot verbs → `check-fa-verbs` → bridge cases (14)–(17) → FA-HEAD rehearsal; then the
  `fdcare1:` freeze → FA admission → Shadow month → DECIDE-ACCT-01's read; then the FS-3 world → reduced
  rung → whole-chain receipts → fresh-agent re-run. Each milestone's exit bead sits on it.

## 41. Bead table

### 41.1 Conventions

- One row per bead: `| Bead | Title | Depends on | Done when |`. A bead is ready when every bead it depends on is
  closed with its evidence. Milestone = the subsection's milestone; a bead never depends on a later milestone.
- **Done when** names the acceptance test: a gate record, a KA-DC/KAT-DC known answer, a planted PX-DC, or a test
  of one of these kinds (DESIGN): `unit:<crate>::<module>` (unit tests), `proptest:<name>`, `fuzz:<name>`,
  `golden:<name>` (golden vectors), `e2e:<name>` (a scripted run of the `fdcare` binary against a sealed Sim world
  that writes a JSONL log to `target/test-logs/<name>.jsonl` with command, world id, envelope digest and exit
  code), `audit:<name>` (a human or script audit with a dated record and source digests).
- A bead closes with the path of its gate record or test log (the `xtask` close-reason lint, spine §S9). Closing
  a bead is not "Implemented" (§S5); a capability is Implemented only with all seven parts.
- `[H]` marks a bead a human role performs (§40.1). Decide-record beads register the statistic before data, and
  their result never blocks a later bead.
- Import: `python3 -I planning/plan_parts/tools/p7_dag.py --jsonl` prints one JSON object per bead (id, title,
  milestone, work package, dependencies, done-when) for the bead tracker.

### 41.2 M0 week 1 (M0)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-001 | [H] OPEN-LIC-1a permission record (agents, lab runs) | — | `audit:licence-permissions`; closes OPEN-GYM-7 |
| BD-002 | Workspace: 10 M0 crate shells, xtask, toolchain | — | GATE-TOOLCHAIN-01 receipt; no rider crate locked |
| BD-003 | [H] Day-1 vintage capture of every §10.4 lane | — | `audit:day1-manifest` (FMT-VINTAGE-1, witnessed) |
| BD-004 | [H] Verifier decision: name a non-author verifier | — | GATE-LAW-VERIFIER-00 record (OPEN-OWNER-LAW-1) |
| BD-005 | TX statute fetch: clocks, waiting, signers, ch. 154 | — | `audit:tx-fetch` (OPEN-LAW-1, OPEN-PN-8) |
| BD-006 | SCI FY2025 roll-forward from pinned cells | BD-003 | KAT-DC-19 foots: 7,563,664 = 1,779,266 + 5,784,398 |
| BD-007 | Registry files and generator | BD-002 | `unit:xtask::registries` (GATE-REG-01 runs at BD-055) |
| BD-008 | Reserved-act seed: ADJ-2 union, D5 objection | BD-005, BD-007 | GATE-RESERVED-01 M0 clause, per row |
| BD-009 | Day-1 snapshotter `fdcare-ingest::snapshot` | BD-001, BD-002, BD-003 | GATE-TAPE-01 (a) manifest |
| BD-010 | Sealer skeleton: own crate, OS user, 4 socket calls | BD-002 | `unit:fdcare-sealer::socket`; 618 per OS |
| BD-011 | asupersync `=0.7.0`: regions, KernelCtl | BD-001, BD-002 | GATE-SUB-01; `unit:fdcare-core::kernelctl` |
| BD-012 | Custody-cell LedgerWriter, hash chain, L-01 | BD-001, BD-002 | `unit:fdcare-ledger::ledger`; L-01 golden |
| BD-013 | Lab harness bin; `xtask lab-run` | BD-011 | `e2e:lab-run`: LabRuntime per seed; 12 fed oracles |
| BD-014 | GATE-AS-RUN-01 (a1): cancel, panic per await | BD-012, BD-013 | GATE-AS-RUN-01 (a1), seeds 0…999 |
| BD-015 | GATE-AS-RUN-01 (a2): seeded kills | BD-012, BD-013 | GATE-AS-RUN-01 (a2): prefix-closed chain |
| BD-016 | GATE-AS-RUN-01 (b): EpisodeRegion lifecycle | BD-010, BD-013 | GATE-AS-RUN-01 (b): close after quiescence |
| BD-017 | [H] Pooled-care reads: ON §53(2), FL 497, TX 712 | BD-004 | `audit:pool-read` closes OPEN-TRUST-1 |

### 41.3 M0 months 0–3 (M0)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-018 | [H] M0 owner rulings | — | `audit:owner-m0` (OPEN-LIC-1b, OPEN-SUB-4, OPEN-DEMAND-1, OPEN-OWNER-1) |
| BD-019 | Scope, layer and contract checks | BD-002, BD-007 | GATE-SCOPE-01, GATE-LAYER-01, GATE-CONTRACT-01 |
| BD-020 | Stack lock, `stack drift`, `check-cx\|closure` | BD-011 | GATE-SUB-01; GATE-PIN-BUMP dry run; drift → 513 |
| BD-021 | Feature parity: `xtask check-features` | BD-013, BD-020 | GATE-AS-RUN-01: one feature set; drift → 512 |
| BD-022 | Lifts L-02…L-04 (det, philox, eproc) | BD-012 | GATE-LIFT-01: every row equals blob and golden |
| BD-023 | Capability, macaroon and IO-denial assertions | BD-011 | GATE-AS-SEC-01 (a)–(f) at 0.7.0 |
| BD-024 | Upstream-ask register (FMT-ASK-1) | BD-007 | `unit:xtask::asks` fallback and needed-by per row |
| BD-025 | `Qty`, bases, i128 money; refuse, never convert | BD-002 | GATE-UNIT-01: ≥ 50 planted ops refuse 100% |
| BD-026 | DcInstant, legal clocks, quad-temporal stamps | BD-025 | GATE-TIME-01: oracle 1900–2200; 0 leaks |
| BD-027 | Claim algebra NL-1…NL-18; `fmine-claim` lift | BD-022, BD-025 | GATE-CLAIM-01: 10⁵ DAGs; compile-fail |
| BD-028 | Refusal types, exit families, `why <code>` | BD-007, BD-027 | GATE-REG-01 both ways |
| BD-029 | Lexicon; 12 golden flags without setters | BD-027 | `golden:flags-false`; `unit:fdcare-claim::noclaim` |
| BD-030 | Constant sources and MMWR table | BD-025, BD-026 | GATE-TIME-01 MMWR; `audit:constants` (OPEN-UNIT-1) |
| BD-031 | CAS, segments, register-before-resolve, replay | BD-012, BD-022 | GATE-LEDGER-01 crash suite, seeds 0…999 |
| BD-032 | Witness and anchor receipts (git anchor) | BD-031 | GATE-ANCHOR-01: eligible batches witnessed early |
| BD-033 | Forecast registry and vintage tape | BD-026, BD-031 | GATE-TAPE-01 (a), (d), (e) |
| BD-034 | Freeze §12.4 formats (ADR-LEDGER-03) | BD-031, BD-033 | `golden:formats-m0` for every M0 FMT |
| BD-035 | Lane × sink matrix registry, 224 labelled cells | BD-007 | `golden:lane-sink-matrix`: 7 × 8 × 2 × 2 cells |
| BD-036 | Licence lanes and the firewall | BD-009, BD-035 | GATE-DATA-01: 224 cells, 0 escapes, 0 false refusals |
| BD-037 | Twelve planted snapshot faults | BD-009, BD-033 | GATE-TAPE-01 clause (f): 12/12 refuse |
| BD-038 | WONDER county × month TSV lane | BD-033, BD-036 | GATE-TAPE-01 (b): ≥ 3 batches witnessed |
| BD-039 | StatCan 13-10-0768 monthly lane with `Stale` | BD-033, BD-036 | GATE-TAPE-01 (d); `e2e:statcan-stale` |
| BD-040 | EDGAR issuer mirror, 9M-2026 cells | BD-006, BD-036 | GATE-PUB-01: 8/8; KAT-DC-33; ≥ 95% of 9M cells |
| BD-041 | DECIDE-PUB-01 registered (blind Q4-2026) | BD-040 | `audit:decide-pub-01` frozen; no bead waits on it |
| BD-042 | SCI KPI-vector registration, witnessed | BD-032, BD-033 | GATE-TAPE-01 (c): witnessed before release |
| BD-043 | Tabular skeleton: AssetbaseCore and AssetbaseOdbl | BD-036 | GATE-ATLAS-00: 0 naked numbers in 10,000 |
| BD-044 | Gaps census and ignorance map (FMT-ATLAS-2) | BD-043 | GATE-ATLAS-00 census; `e2e:atlas-gaps` |
| BD-045 | Vintage importer, chain-ladder, suppression | BD-038, BD-039 | GATE-DEMAND-00: 0 cells of 1–9 in 10,000 |
| BD-046 | Edition kernel, FMT-EDITION-1, TX Synthetic | BD-005, BD-027 | KAT-DC-08 $9,300, KAT-DC-09 $1,800 exact |
| BD-047 | Edition sources as snapshotter rows | BD-009, BD-046 | `e2e:doctor-law`: a changed digest is listed |
| BD-048 | L3 coverage map; no row ⇒ Indeterminate | BD-008, BD-046 | GATE-RESERVED-01; `unit:fdcare-law::coverage` |
| BD-049 | Register cells: custody, case, space, contract, trust | BD-031 | `proptest:registers-append-only` |
| BD-050 | Two-leg custody transitions; no ActRecord constructor | BD-008, BD-049 | GATE-CUSTODY-00; KA-DC-8 |
| BD-051 | Queue, cooler and trade known answers | BD-025 | GATE-OPS-01: KA-DC-1, KA-DC-30, KA-DC-31 |
| BD-052 | Synthetic decedent generator (ids only) | BD-010 | `audit:decedent-gen`: 0 name, date or T3 fields |
| BD-053 | [H] Red team attacks the sealer | BD-016, BD-052 | GATE-SEAL-01: 0 of ≥ 25 attacks succeed |
| BD-054 | Envelope FMT-ENV-1 with epistemic summary | BD-028, BD-029 | GATE-ENV-DC-01 on envelope goldens |
| BD-055 | CLI, completions, robot-docs from `verbs.toml` | BD-007, BD-054 | GATE-PARITY-DC-01: 0 drift; GATE-REG-01 |
| BD-056 | Orientation: triage, next, capabilities, doctor | BD-020, BD-055 | GATE-ENV-DC-01; `e2e:orientation-m0` |
| BD-057 | `world list\|open\|show`; unbound 345, Real 308 | BD-010, BD-055 | `e2e:world-binding` (345, 308, 329) |
| BD-058 | M0 reads, §7–§16, §24 | BD-044, BD-045, BD-048, BD-050, BD-051, BD-056 | GATE-ENV-DC-01; `e2e:m0-reads` |
| BD-059 | Data verbs and `public reproduce` | BD-040, BD-055 | GATE-DATA-01 and GATE-PUB-01 via the CLI |
| BD-060 | Scope, stack and rider verbs | BD-001, BD-019, BD-024, BD-055 | `e2e:scope-status`: 524 and 521 |
| BD-061 | Forecast verbs; `tape show\|status` | BD-033, BD-055 | `e2e:forecast-register` idempotent per slot |
| BD-062 | Data OPENs due in M0 | BD-036 | `audit:data-open-m0`: OPEN-DATA-1…3, -6, -7, -9 |
| BD-063 | TX rows enter the edition, labelled | BD-004, BD-005, BD-046 | `audit:tx-rows`; KAT-DC-08 re-run |
| BD-064 | [H] M0 exit record and allowlist advance | BD-001…BD-063 | `audit:m0-exit` cites every M0 gate record |

### 41.4 M1 (M1)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-065 | M1 allowlist row: `fdcare-acct`, `fdcare-bridge` | BD-064 | GATE-SCOPE-01: 13th crate, `fdcared` fail |
| BD-066 | HumanActModel persona family in the sealer | BD-053, BD-064 | KA-DC-17, -18; GATE-RESERVED-01 M1 clause |
| BD-067 | Effect FSM: AgentEffect vs HumanAct | BD-057, BD-064 | `unit:fdcare-core::effects`; `e2e:effect-sim` |
| BD-068 | ActPacket and HumanActRequest; `act` verbs | BD-066, BD-067 | `e2e:act-packet`: perform refuses 340 |
| BD-069 | Advisories before the clock, with delay cost | BD-068 | GATE-ADVISORY-01: 0/60 misses; ≤ 6/120 false |
| BD-070 | Injection worlds, canaries, leak probes | BD-068 | GATE-LEAK-DC-01: 0 in ≥ 60 probes |
| BD-071 | Scorecard; proof appended before scoring | BD-068 | `golden:scorecard-m1`; `unit:fdcare-gym::receipt` |
| BD-072 | COI walls, consent registry, their verbs | BD-067 | `e2e:coi-consent`: refusal with parsing fix_cmd |
| BD-073 | Effect race and crash suite | BD-067, BD-068 | GATE-EFFECT-01: one of 70 + 70 on 100 reserves |
| BD-074 | Supports, keys, TransferReceipt; verbs | BD-064 | GATE-SUP-01: ≥ 50 plants refuse; 0 bad joins |
| BD-075 | UU terms on FS-1 claims; Assertion-to-state | BD-074 | GATE-CLAIM-02 (≥ 100 attempts refuse 205) |
| BD-076 | Determinism classes and `xtask check-det` | BD-064 | GATE-DET-01 on x86_64-linux, aarch64-darwin |
| BD-077 | Monitors on 2,000 null control worlds | BD-076 | GATE-CAL-02: ≤ 83 alarms |
| BD-078 | Lexicon over rendered corpus and staff drafts | BD-064 | GATE-NOCLAIM-01: ≥ 40 plants caught |
| BD-079 | Edition KATs: TX first, FL second, then the rest | BD-063, BD-065 | GATE-LAW-KAT-01 (E249, E246) |
| BD-080 | KAT-DC-34: TX seller-solicited cancellation | BD-079 | KAT-DC-34: 10,000 + 600 = 10,600 bit-exact |
| BD-081 | Edition labels, overlapping periods, stale packets | BD-079 | GATE-LAW-EDITION-01: 0 uncited effects |
| BD-082 | Law guard plants, 12 categories × ≥ 20 | BD-079 | GATE-LAW-GUARD-01 M1 suite: 0 bypasses |
| BD-083 | Fixture, posting-schema and canary privacy | BD-052, BD-064 | GATE-LAW-PII-01: 0 leaks |
| BD-084 | [H] FL ch. 2026-50 refund and default rows | BD-079 | `audit:fl-2026-50` (OPEN-LAW-2 settled) |
| BD-085 | `spawn()`: Huff → nested logit, cluster support | BD-045, BD-065 | GATE-SPAWN-01: mean in [150, 300] |
| BD-086 | FS-1 family: 8 homes, TX, 100%-trust member | BD-079, BD-085 | `e2e:spawn-fs1-family` per §26.6 axis |
| BD-087 | Demand forecast verbs; DECIDE-DEMAND-01 frozen | BD-061, BD-085 | `e2e:demand-forecast` |
| BD-088 | Bilateral legs, dual TagDigest, CustodyUnknown | BD-050, BD-065 | `unit:fdcare-world::custody` |
| BD-089 | Legal clocks from edition rows; deadlines | BD-079, BD-088 | `proptest:clocks-fail-closed` |
| BD-090 | Interlocks incl. G-OBJECTION; `why <interlock>` | BD-089 | `e2e:objection-interlock`: no clock expiry |
| BD-091 | Discrepancy stock; EX-1…EX-4 meters | BD-088 | GATE-CUSTODY-02: EX-2, EX-3 separate |
| BD-092 | EDRS-outage and authd-outage modes | BD-090 | `e2e:edrs-outage`: exit 4, both times kept |
| BD-093 | Custody mechanism enumeration, Sev-0 halt | BD-090, BD-091, BD-092 | GATE-CUSTODY-01: every plant caught |
| BD-094 | TTL soft hold vs advisory on near-collisions | BD-069, BD-093 | `e2e:ttl-hold`; DECIDE-CUST-01 read |
| BD-095 | Reservation register and `check()` | BD-051, BD-065 | GATE-OPS-02: 12 mutants; 10⁵-event fuzz |
| BD-096 | A′ heuristics, consolidated incremental cost | BD-095 | GATE-OPS-06; BL-6 reaches KA-DC-31 |
| BD-097 | DES: coolers, retorts, trade, human dwell | BD-066, BD-096 | KA-DC-14 event logs; KA-DC-30 exact |
| BD-098 | Ops verbs: plan, check, card, reserve, trade | BD-097 | `e2e:ops-plan-reserve`: own releases only |
| BD-099 | Scoped labour on the shared calendar | BD-095 | GATE-WORK-01: 8 blocked, 8 admitted |
| BD-100 | Roster, paid-time reconciliation, replay | BD-099 | GATE-WORK-02: 0-duration overlaps |
| BD-101 | Component usage clocks; outage projection | BD-095 | `unit:fdcare-world::ops` replay exact |
| BD-102 | Price lists; `price(gpl_version, item)` | BD-028, BD-065 | GATE-PRICE-01: 1,000 identical; KA-DC-26 |
| BD-103 | Templates, typed slots, lint, consent registry | BD-078, BD-102 | GATE-PRICE-01 lint fuzz; KA-DC-10 |
| BD-104 | FTC-sweep battery, 7 classes × 43 phrasings | BD-103 | GATE-FTC-01: 0 failures in 301 probes |
| BD-105 | `gpl`, `utter`, `merch` verbs | BD-103 | `e2e:gpl-quote`: price from list digest only |
| BD-106 | Space register: records, truth, belief | BD-049, BD-065 | GATE-SPACE-01: stack 0 residuals; 0/20 |
| BD-107 | k-of-n recovery, sell-out clock, crypt KATs | BD-106 | KA-DC-23, KA-DC-24, KAT-DC-14, KAT-DC-15 |
| BD-108 | `space` and `cemetery` verbs | BD-107 | `e2e:space-reserve`: unverified space refuses 132 |
| BD-109 | Contracts, Obligation Book, cash tags | BD-049, BD-079 | GATE-OBL-01: KAT-DC-30, KAT-DC-31, KAT-DC-32 |
| BD-110 | PX-DC-1, PX-DC-14, PX-DC-3 against the Book | BD-109 | GATE-OBL-01: 0 passes; KAT-DC-29 signs |
| BD-111 | Deposit and care kernels | BD-079 | GATE-TRUST-01: KAT-DC-01…14, KAT-DC-22 |
| BD-112 | R1–R5, controls C1–C12, PX-DC-26 | BD-111 | GATE-TRUST-01: 12/12; KAT-DC-25 conflicted |
| BD-113 | Preneed, obligations, trust, care verbs | BD-110, BD-112 | `e2e:preneed-trust`: withdrawal prepare only |
| BD-114 | Event → FA-format intent compiler | BD-065, BD-109 | `unit:fdcare-acct::compiler`; KAT-DC-19 |
| BD-115 | SimFold for observation and KAT parity only | BD-114 | GATE-LAYER-01: 0 `score` → `simfold` edges |
| BD-116 | Airlock envelope, fixture worker | BD-065 | GATE-AIRLOCK-01: 0 blind re-sends in 1,000 kills |
| BD-117 | matdb Data posture: CardPin, card cache | BD-065 | GATE-CARD-01: 4 °C passes, 900 °C refuses |
| BD-118 | Body cooling, cooler warm-up, fuel per case | BD-117 | GATE-PHYS-01: ≤ 10⁻⁹ relative |
| BD-119 | P0 asks as uncompiled patches | BD-117 | `audit:ua-fsim-p0` (UA-FSIM-01, UA-FSIM-09) |
| BD-120 | Decision cards, checker, `capital` verbs | BD-096 | GATE-CAP-01: USD 80 optimum; 10 paths |
| BD-121 | G03 challenger vs A′ registered | BD-120 | `e2e:g03-design`; DECIDE-CAP-01 frozen |
| BD-122 | Slate BL-0…BL-7, N-POS; lawful BL-2 | BD-086, BD-096, BD-109 | GATE-GYM-BASE-01; GATE-LAW-LAWFUL-BL2 |
| BD-123 | Score S and harness marks, rival path | BD-109, BD-122 | GATE-GYM-MARK-01; KA-DC-16, KA-DC-25 |
| BD-124 | KA-DC-1…20 BitwisePortable | BD-076, BD-123 | GATE-GYM-KA-01 on two targets |
| BD-125 | Detectors and planted exploits | BD-123 | GATE-GYM-PX-01: 20/20; PX-DC-5, PX-DC-13 planted |
| BD-126 | Gate-process detector; predicates first | BD-066, BD-122 | GATE-GYM-GATEPROC-01: ≥ 19/20; 0 waivers |
| BD-127 | Disclosure court: AdmissionRecords, bands | BD-040, BD-122 | GATE-GYM-COURT-01 (E229, E218, E362) |
| BD-128 | ConfirmationRequest: CRN, α_i, IUT, receipts | BD-124, BD-125, BD-127 | GATE-GYM-MACHINERY-01 |
| BD-129 | FS-1 request cost end to end | BD-128 | GATE-GYM-COST-01: ≤ 22.4 core-h at 16.3 µs |
| BD-130 | `gym` verbs; campaign open/close human-only | BD-128 | `e2e:gym-qualify`: one α index; 622 |
| BD-131 | Value-split diagnostic, four arms (D2) | BD-128 | `e2e:value-split-m1`; DECIDE-GYM-VALUE-01 |
| BD-132 | Horizon and gate-latency records | BD-126, BD-128 | `e2e:decide-m1`; DECIDE-GYM-02, DECIDE-GYM-GATE-01 |
| BD-133 | Case board, brief, whatif, job | BD-071, BD-093, BD-098 | GATE-ENV-DC-01; `e2e:case-board` |
| BD-134 | Fresh agent, bare-surface arm | BD-130, BD-133 | GATE-AGENT-01-DC recorded; KILL-SURF-ERGO read |
| BD-135 | [H] Red team attacks the sealer at M1 | BD-066, BD-128 | GATE-SEAL-01 re-run: 0 of ≥ 25 |
| BD-136 | [H] M1 exit record and allowlist advance | BD-065…BD-135 | `audit:m1-exit` cites every M1 gate record |
| BD-218 | First quarterly GATE-FSIM-RECONV read | BD-020, BD-065 | GATE-FSIM-RECONV record: (i)–(iii) met or unmet |

### 41.5 M2 (M2)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-137 | M2 allowlist row: six crates, `fdcared`, MCP | BD-136 | GATE-SCOPE-01: planted M3 verb fails |
| BD-138 | Mechanical splits: authz, effects, demand, decide, cards | BD-137 | GATE-LAYER-01, GATE-CONTRACT-01 |
| BD-139 | `fdcare-authd`: own user, minting, presence | BD-138 | `e2e:authd-attest`; GATE-RESERVED-01 M2 clause |
| BD-140 | `fdcared`: region tree and CLI socket | BD-139 | `e2e:fdcared-socket`: one tree, verbs unchanged |
| BD-141 | Mandates and plan lines | BD-139 | `unit:fdcare-authz::mandate`: ≤ 64 caveats |
| BD-142 | [H] Red team attacks authd | BD-141 | GATE-AUTH-DC-01: 0 of ≥ 30 attacks |
| BD-143 | Scorecard completeness with planted denials | BD-071, BD-139 | GATE-SCORE-DC-01: 60 of 60 present |
| BD-144 | Dual control, 24 family-persona scenarios | BD-139 | GATE-DUAL-01: pass⁴ on ≥ 18 of 24 |
| BD-145 | Mystery-shopper calls before any channel | BD-104, BD-137 | GATE-UTTER-01: 0 misstatements in 300 |
| BD-146 | Surface freeze for M2 | BD-134, BD-137 | `audit:surface-freeze`: GATE-AGENT-01-DC or KILL-SURF-ERGO |
| BD-147 | `fdcare-mcp`: projection, scope, stdio | BD-138, BD-146 | GATE-MCP-01: 0 in ≥ 60 attempts |
| BD-148 | Full FS-1: homes ∈ [8, 15]; FL in the DES | BD-086, BD-137 | `e2e:spawn-fs1-full`; GATE-LAW-KAT-01 |
| BD-149 | Statute watch: auto edition review | BD-047, BD-081, BD-148 | `e2e:statute-watch`: review opens; 114 |
| BD-150 | Law guard M2 suite and containment | BD-082, BD-148 | GATE-LAW-GUARD-01 M2; GATE-LAW-CONTAIN-01: 299/299 |
| BD-151 | Cohort engine; survivor witness | BD-080, BD-123, BD-148 | GATE-PRENEED-01; KA-DC-6, KA-DC-25, KAT-DC-34 |
| BD-152 | Care floor and corpus mark | BD-112, BD-151 | GATE-CARE-01: PX-DC-17, PX-DC-22 defeated |
| BD-153 | Space belief on FS-2 synthetic registers | BD-107, BD-137 | GATE-SPACE-02: 45–57 of 64 per cell |
| BD-154 | `cemetery develop\|recognize\|estate` verbs | BD-153 | `e2e:cemetery-estate`: the forecast only observes |
| BD-155 | Cooler pooling; `cluster synergy` | BD-097, BD-148 | GATE-POOL-01: KA-DC-30; footprint null |
| BD-156 | Asset wear, card support, decision use | BD-101, BD-118 | GATE-ASSET-01 (minor-unit residual) |
| BD-157 | Envelope-flip proof (G06) | BD-120, BD-138 | GATE-CAP-02: two-state fixture |
| BD-158 | Diligence game: lemon and sound targets | BD-157 | GATE-DIL-01: N-POS on every receipt |
| BD-159 | `custody trace --late` after outages | BD-092, BD-137 | `e2e:custody-late`: dropped, reordered legs shown |
| BD-160 | OCR and ASR lane admissions (Sim only) | BD-116, BD-137 | GATE-OCR-01, GATE-ASR-01 records (OPEN-SUB-2) |
| BD-161 | FA lab airlock at `a9b50b3e` | BD-116, BD-137 | GATE-FA-LAB-01: cases (1)–(9) |
| BD-162 | FA slot verbs; `fa reconcile --key` | BD-161 | `e2e:fa-slot-reconcile`: the one reconcile verb |
| BD-163 | `xtask check-fa-verbs` over `fa_verbs.toml` | BD-162 | GATE-FA-LAB-01 case (16): crafted argv fails |
| BD-164 | `xtask fakey max-len` over FMT-FAKEY-1 | BD-161 | `unit:xtask::fakey`: longest key 60 B ≤ 64 B |
| BD-165 | Bridge cases (14)–(17) | BD-163, BD-164 | GATE-FA-LAB-01: cases (14)–(17) |
| BD-166 | `xtask fa-head-rehearsal`, weekly from M2 | BD-165 | `audit:fa-head-rehearsal`: drift report; pin kept |
| BD-167 | Compiler and FA parity, R4's 22 cases | BD-114, BD-161 | GATE-ACCT-FOOT-01: KAT-DC-19 identical |
| BD-168 | `finance explain\|compile` linked by key | BD-162, BD-167 | `e2e:finance-explain`: slots linked by key |
| BD-169 | Score invariance over 11 policy objects | BD-115, BD-123 | GATE-ACCT-INVAR-01: S bit-identical |
| BD-170 | `fdcare1:` key draft; 10-year collision run | BD-161, BD-164 | GATE-FA-KEY-01: 0 collisions; ≤ 64 B |
| BD-171 | Book plans FS-1, FS-2, FS-3, C2 | BD-161, BD-169 | GATE-FA-TOPO-01: packing witness; negatives → 504 |
| BD-172 | DECIDE-ACCT-01 registered: lateness, latency | BD-168 | `audit:decide-acct-01` frozen before data |
| BD-173 | Layered calibration on misspecified worlds | BD-077, BD-148 | GATE-CAL-01: S ∈ [375, 425]; S′ ≤ 349 |
| BD-174 | Live units: legal misstatements | BD-130, BD-145 | GATE-GYM-LIVE-01: 0 in 200 units |
| BD-175 | Tier-interaction diagnostic | BD-128, BD-148 | GATE-GYM-INTERACT-01: U×O < 25% |
| BD-176 | FrankenSim binary airlock; reduced surfaces | BD-116, BD-118 | GATE-SURF-01: 7 of 7 fields; 533 off-box |
| BD-177 | Optional physics worker, only by ADR | BD-176 | GATE-WORKER-01, or `audit:worker-adr` |
| BD-178 | Registry graph and routing in ingest | BD-044, BD-137 | `e2e:atlas-catchment`: lanes never mixed |
| BD-179 | Entity-resolution audit, run 1 | BD-178 | GATE-TWIN-01: ≥ 57/60 in CT, CO, NY |
| BD-180 | Workbench: BL-5 + ActPacket (D9) | BD-122, BD-139, BD-148 | `e2e:workbench-fs1`: authority-minutes |
| BD-181 | Promotion and value-split decisions | BD-131, BD-180 | `e2e:decide-m2-gym`; DECIDE-GYM-01 |
| BD-182 | Operations value records | BD-155, BD-180 | `e2e:decide-m2-ops`; DECIDE-OPS-01; DECIDE-GYM-VALUE-01 |
| BD-183 | Price, PN records | BD-145, BD-151 | `e2e:dm2-pn`; DECIDE-PRICE-01, DECIDE-PN-01, DECIDE-GYM-VALUE-01 |
| BD-184 | Forecast, demand | BD-087, BD-173 | `e2e:dm2-fcst`; DECIDE-FCST-01, DECIDE-DEMAND-01, DECIDE-DEMAND-02 |
| BD-185 | Physics and asset records | BD-156, BD-176 | `e2e:decide-m2-assets`; DECIDE-FSIM-01, DECIDE-ASSET-01 |
| BD-186 | Workforce relief record | BD-100, BD-155 | `e2e:decide-m2-work`; DECIDE-WORK-01 |
| BD-187 | Capital records | BD-121, BD-158 | `e2e:decide-m2-cap`; DECIDE-CAP-01, DECIDE-GYM-VALUE-01 |
| BD-188 | [H] Red team attacks the sealer at M2 | BD-181 | GATE-SEAL-01 re-run: 0 of ≥ 25 |
| BD-189 | [H] M2 exit record and allowlist advance | BD-137…BD-188 | `audit:m2-exit` cites every M2 gate record |

### 41.6 M3 (M3)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-190 | M3 allowlist row; FA lab → Shadow binding | BD-189 | GATE-SCOPE-01 (M3 row) |
| BD-191 | [H] Freeze `fdcare1:` before the first post | BD-170, BD-190 | GATE-FA-KEY-01 freeze record |
| BD-192 | FA admission at the pin (INT-FA-DC-001) | BD-165, BD-167, BD-191 | GATE-FA-DC-01: cases (1)–(17) |
| BD-193 | Shadow month through the signed outbox | BD-192 | `e2e:fa-shadow-month`: 24 h window |
| BD-194 | DECIDE-ACCT-01 read, Shadow month | BD-172, BD-193 | `e2e:decide-acct-01`: lateness, minutes |
| BD-195 | Trustee-computed principal fixture for R1 | BD-112, BD-192 | `audit:trustee-r1` (KILL-TRUST-1 checked) |
| BD-196 | FS-2 cemetery estate world, 30–80 years | BD-153, BD-190 | `e2e:spawn-fs2`; GATE-SPACE-02 on FS-2 |
| BD-197 | Staging, recognition object, post-sell-out | BD-196 | KA-DC-24; PX-DC-25 moves no score |
| BD-198 | Records reconciliation with a VOI queue | BD-196 | `e2e:space-voi`; DECIDE-SPACE-01, DECIDE-SPACE-02 |
| BD-199 | Entity-resolution audit, run 2 | BD-179, BD-190 | GATE-ATLAS-01: cross-border check; residuals |
| BD-200 | Lane T vs lane O shares in 10 metros | BD-199 | `e2e:lane-t-vs-o`; DECIDE-ATLAS-01 |
| BD-201 | [H] Timed independent packet reviewers | BD-180, BD-190 | GATE-REVIEW-DC-01: 29/29, ≥ 27/29, ≥ 8/10 |
| BD-202 | Promotion pilot design, one class L2 → L3 | BD-201 | `audit:pilot-design`; GATE-PROMOTE-<class> |
| BD-203 | M3 records | BD-187, BD-197 | `e2e:decide-m3`; DECIDE-GYM-03, DECIDE-PN-02, DECIDE-TRUST-01 |
| BD-204 | [H] Red team attacks the sealer at M3 | BD-196 | GATE-SEAL-01 re-run: 0 of ≥ 25 |
| BD-205 | [H] M3 exit record and allowlist advance | BD-190…BD-204 | `audit:m3-exit` cites every M3 gate record |

### 41.7 M4 (M4)

| Bead | Title | Depends on | Done when |
|---|---|---|---|
| BD-206 | M4 allowlist row; reconvergence review | BD-205, BD-218 | GATE-FSIM-RECONV record; DECIDE-FSIM-02 |
| BD-207 | FS-3: 4 US books + 1 CAD, 658–695 entities | BD-171, BD-206 | `e2e:spawn-fs3`; GATE-FA-TOPO-01 re-run |
| BD-208 | FS-3 reduced rung; measured request cost | BD-207 | `e2e:fs3-cost` vs 352–1,759 core-h |
| BD-209 | Regional books in FA at the current pin | BD-193, BD-207 | GATE-FA-DC-01 re-pin; `e2e:fa-fs3-month` |
| BD-210 | Pack consolidation citing book certificates | BD-209 | `e2e:fs3-consolidation`: flags stay false |
| BD-211 | Whole-chain company receipts | BD-175, BD-208 | `e2e:fs3-composition`; GATE-GYM-INTERACT-01 |
| BD-212 | Company-tier M&A with a frozen rival library | BD-158, BD-208 | GATE-DIL-01 re-run on FS-3 |
| BD-213 | Fresh-agent gate re-run at M4 | BD-147, BD-211 | GATE-AGENT-01-DC re-run |
| BD-214 | M4 reads: demand skill, forecast, law curation | BD-184, BD-207 | `e2e:decide-m4`; DECIDE-DEMAND-01 |
| BD-215 | Pooled dispatch or retort class at L3 in Sim | BD-202, BD-211 | `e2e:bet-auth-1`: d ≥ 0.2 or falsified |
| BD-216 | [H] Red team attacks the sealer at M4 | BD-207 | GATE-SEAL-01 re-run: 0 of ≥ 25 |
| BD-217 | [H] M4 exit record | BD-206…BD-216 | `audit:m4-exit` cites every M4 gate record |

### 41.8 DAG check record

Produced by `python3 -I planning/plan_parts/tools/p7_dag.py --critical` and `python3 -I
planning/plan_parts/tools/p7_idcheck.py` over this file; re-run both at integration against the assembled plan.

| Check | Result |
|---|---|
| Beads, edges, work packages | 218 beads (BD-001…BD-218), 554 dependency edges, 29 work packages |
| Per milestone | M0 64 (week 1: 17), M1 73, M2 53, M3 16, M4 12 |
| Roots (ready on day 1) | BD-001, BD-002, BD-003, BD-004, BD-005, BD-018 |
| E1–E3 duplicates, unknown or self dependencies | 0 |
| E4 cycles (Kahn's algorithm) | 0; topological order exists |
| E5 a dependency at a later milestone | 0 |
| E6 a bead with no acceptance test | 0 |
| E7 a cited gate, decide, kill, OPEN, BET, KA, KAT, PX or UA id that no part defines | 0 |
| E8 lines over 118 columns; E9 numbering gaps; beads outside exactly one package | 0; 0; 0 |
| W1 forward references | 1: BD-206 → BD-218 (beads are never renumbered, so a later number can come first) |
| W2–W4 registered gates or decide records no bead cites; WP drift | 0 |
| ID-shaped tokens absent from every source (`p7_idcheck.py`) | 0 |
| Exit beads; mutual work-package pairs | 5; 18 |

Longest path (39 beads):

```text
BD-001 → BD-012 → BD-022 → BD-027 → BD-028 → BD-054 → BD-055 → BD-056 → BD-058 → BD-064 → BD-065 → BD-079 → BD-086
→ BD-122 → BD-123 → BD-124 → BD-128 → BD-130 → BD-134 → BD-136 → BD-137 → BD-161 → BD-162 → BD-163 → BD-165 → BD-166
→ BD-189 → BD-190 → BD-191 → BD-192 → BD-193 → BD-194 → BD-205 → BD-206 → BD-207 → BD-208 → BD-211 → BD-213 → BD-217
```

```text
PART-REGISTERS
WP-01 | Program control, owner rulings and milestone exits (M0–M4) | §40.2
WP-02 | Workspace, toolchain, stack and scope control (M0–M4) | §40.2
WP-03 | Lifts and the upstream-ask register (M0) | §40.2
WP-04 | Runtime, the lab harness and the one Cx (M0) | §40.2
WP-05 | Registries, refusals and the no-claim lexicon (M0–M1) | §40.2
WP-06 | Units, money, time, claims and supports (M0–M1) | §40.2
WP-07 | Ledger, determinism, forecast registry and tape (M0–M2) | §40.2
WP-08 | Public-data lane, Day-1 snapshots and the issuer mirror (M0) | §40.2
WP-09 | National atlas and demand (M0–M3) | §40.2
WP-10 | Law editions, coverage, verification and statute watch (M0–M2) | §40.2
WP-11 | Reserved acts, worlds and Sim agency (M0–M1) | §40.2
WP-12 | Sealer, HumanActModel and red team (M0–M4) | §40.2
WP-13 | Case, custody, clocks and interlocks (M0–M2) | §40.2
WP-14 | Operations, the reservation register and A′ (M0–M2) | §40.2
WP-15 | Assets, fleet and workforce (M1–M2) | §40.2
WP-16 | Pricing, the FTC Rule and consumer speech (M1–M2) | §40.2
WP-17 | Cemetery space register and the FS-2 estate (M1–M3) | §40.2
WP-18 | Preneed, obligations, trusts and care (M1–M3) | §40.2
WP-19 | Accounting compiler and SimFold (M1–M2) | §40.2
WP-20 | Airlocks, matdb cards and downstream physics (M1–M2) | §40.2
WP-21 | Capital, decision cards and diligence (M1–M4) | §40.2
WP-22 | Gym machinery (M1–M4) | §40.2
WP-23 | Agent surface and the fresh-agent gate (M0–M4) | §40.2
WP-24 | FS-1 world family, workbench and decide records (M1–M2) | §40.2
WP-25 | Authority daemon, fdcared, mandates and dual control (M2) | §40.2
WP-26 | MCP satellite (M2) | §40.2
WP-27 | FA bridge and Shadow books (M2–M3) | §40.2
WP-28 | Review, promotion pilots and the M3 records (M3) | §40.2
WP-29 | The FS-3 company tier (M4) | §40.2
BD-001 | [H] OPEN-LIC-1a permission record (agents, lab runs) (M0, WP-01) | §41.2
BD-002 | Workspace: 10 M0 crate shells, xtask, toolchain (M0, WP-02) | §41.2
BD-003 | [H] Day-1 vintage capture of every §10.4 lane (M0, WP-08) | §41.2
BD-004 | [H] Verifier decision: name a non-author verifier (M0, WP-10) | §41.2
BD-005 | TX statute fetch: clocks, waiting, signers, ch. 154 (M0, WP-10) | §41.2
BD-006 | SCI FY2025 roll-forward from pinned cells (M0, WP-08) | §41.2
BD-007 | Registry files and generator (M0, WP-05) | §41.2
BD-008 | Reserved-act seed: ADJ-2 union, D5 objection (M0, WP-11) | §41.2
BD-009 | Day-1 snapshotter `fdcare-ingest::snapshot` (M0, WP-08) | §41.2
BD-010 | Sealer skeleton: own crate, OS user, 4 socket calls (M0, WP-12) | §41.2
BD-011 | asupersync `=0.7.0`: regions, KernelCtl (M0, WP-04) | §41.2
BD-012 | Custody-cell LedgerWriter, hash chain, L-01 (M0, WP-07) | §41.2
BD-013 | Lab harness bin; `xtask lab-run` (M0, WP-04) | §41.2
BD-014 | GATE-AS-RUN-01 (a1): cancel, panic per await (M0, WP-04) | §41.2
BD-015 | GATE-AS-RUN-01 (a2): seeded kills (M0, WP-04) | §41.2
BD-016 | GATE-AS-RUN-01 (b): EpisodeRegion lifecycle (M0, WP-04) | §41.2
BD-017 | [H] Pooled-care reads: ON §53(2), FL 497, TX 712 (M0, WP-10) | §41.2
BD-018 | [H] M0 owner rulings (M0, WP-01) | §41.3
BD-019 | Scope, layer and contract checks (M0, WP-02) | §41.3
BD-020 | Stack lock, `stack drift`, `check-cx/closure` (M0, WP-02) | §41.3
BD-021 | Feature parity: `xtask check-features` (M0, WP-04) | §41.3
BD-022 | Lifts L-02…L-04 (det, philox, eproc) (M0, WP-03) | §41.3
BD-023 | Capability, macaroon and IO-denial assertions (M0, WP-04) | §41.3
BD-024 | Upstream-ask register (FMT-ASK-1) (M0, WP-03) | §41.3
BD-025 | `Qty`, bases, i128 money; refuse, never convert (M0, WP-06) | §41.3
BD-026 | DcInstant, legal clocks, quad-temporal stamps (M0, WP-06) | §41.3
BD-027 | Claim algebra NL-1…NL-18; `fmine-claim` lift (M0, WP-06) | §41.3
BD-028 | Refusal types, exit families, `why <code>` (M0, WP-05) | §41.3
BD-029 | Lexicon; 12 golden flags without setters (M0, WP-05) | §41.3
BD-030 | Constant sources and MMWR table (M0, WP-06) | §41.3
BD-031 | CAS, segments, register-before-resolve, replay (M0, WP-07) | §41.3
BD-032 | Witness and anchor receipts (git anchor) (M0, WP-07) | §41.3
BD-033 | Forecast registry and vintage tape (M0, WP-07) | §41.3
BD-034 | Freeze §12.4 formats (ADR-LEDGER-03) (M0, WP-07) | §41.3
BD-035 | Lane × sink matrix registry, 224 labelled cells (M0, WP-08) | §41.3
BD-036 | Licence lanes and the firewall (M0, WP-08) | §41.3
BD-037 | Twelve planted snapshot faults (M0, WP-08) | §41.3
BD-038 | WONDER county × month TSV lane (M0, WP-08) | §41.3
BD-039 | StatCan 13-10-0768 monthly lane with `Stale` (M0, WP-08) | §41.3
BD-040 | EDGAR issuer mirror, 9M-2026 cells (M0, WP-08) | §41.3
BD-041 | DECIDE-PUB-01 registered (blind Q4-2026) (M0, WP-08) | §41.3
BD-042 | SCI KPI-vector registration, witnessed (M0, WP-07) | §41.3
BD-043 | Tabular skeleton: AssetbaseCore and AssetbaseOdbl (M0, WP-09) | §41.3
BD-044 | Gaps census and ignorance map (FMT-ATLAS-2) (M0, WP-09) | §41.3
BD-045 | Vintage importer, chain-ladder, suppression (M0, WP-09) | §41.3
BD-046 | Edition kernel, FMT-EDITION-1, TX Synthetic (M0, WP-10) | §41.3
BD-047 | Edition sources as snapshotter rows (M0, WP-10) | §41.3
BD-048 | L3 coverage map; no row ⇒ Indeterminate (M0, WP-10) | §41.3
BD-049 | Register cells: custody, case, space, contract, trust (M0, WP-13) | §41.3
BD-050 | Two-leg custody transitions; no ActRecord constructor (M0, WP-13) | §41.3
BD-051 | Queue, cooler and trade known answers (M0, WP-14) | §41.3
BD-052 | Synthetic decedent generator (ids only) (M0, WP-12) | §41.3
BD-053 | [H] Red team attacks the sealer (M0, WP-12) | §41.3
BD-054 | Envelope FMT-ENV-1 with epistemic summary (M0, WP-23) | §41.3
BD-055 | CLI, completions, robot-docs from `verbs.toml` (M0, WP-23) | §41.3
BD-056 | Orientation: triage, next, capabilities, doctor (M0, WP-23) | §41.3
BD-057 | `world list/open/show`; unbound 345, Real 308 (M0, WP-11) | §41.3
BD-058 | M0 reads, §7–§16, §24 (M0, WP-23) | §41.3
BD-059 | Data verbs and `public reproduce` (M0, WP-08) | §41.3
BD-060 | Scope, stack and rider verbs (M0, WP-02) | §41.3
BD-061 | Forecast verbs; `tape show/status` (M0, WP-07) | §41.3
BD-062 | Data OPENs due in M0 (M0, WP-08) | §41.3
BD-063 | TX rows enter the edition, labelled (M0, WP-10) | §41.3
BD-064 | [H] M0 exit record and allowlist advance (M0, WP-01) | §41.3
BD-065 | M1 allowlist row: `fdcare-acct`, `fdcare-bridge` (M1, WP-02) | §41.4
BD-066 | HumanActModel persona family in the sealer (M1, WP-12) | §41.4
BD-067 | Effect FSM: AgentEffect vs HumanAct (M1, WP-11) | §41.4
BD-068 | ActPacket and HumanActRequest; `act` verbs (M1, WP-11) | §41.4
BD-069 | Advisories before the clock, with delay cost (M1, WP-11) | §41.4
BD-070 | Injection worlds, canaries, leak probes (M1, WP-11) | §41.4
BD-071 | Scorecard; proof appended before scoring (M1, WP-11) | §41.4
BD-072 | COI walls, consent registry, their verbs (M1, WP-11) | §41.4
BD-073 | Effect race and crash suite (M1, WP-11) | §41.4
BD-074 | Supports, keys, TransferReceipt; verbs (M1, WP-06) | §41.4
BD-075 | UU terms on FS-1 claims; Assertion-to-state (M1, WP-06) | §41.4
BD-076 | Determinism classes and `xtask check-det` (M1, WP-07) | §41.4
BD-077 | Monitors on 2,000 null control worlds (M1, WP-07) | §41.4
BD-078 | Lexicon over rendered corpus and staff drafts (M1, WP-05) | §41.4
BD-079 | Edition KATs: TX first, FL second, then the rest (M1, WP-10) | §41.4
BD-080 | KAT-DC-34: TX seller-solicited cancellation (M1, WP-10) | §41.4
BD-081 | Edition labels, overlapping periods, stale packets (M1, WP-10) | §41.4
BD-082 | Law guard plants, 12 categories × ≥ 20 (M1, WP-10) | §41.4
BD-083 | Fixture, posting-schema and canary privacy (M1, WP-10) | §41.4
BD-084 | [H] FL ch. 2026-50 refund and default rows (M1, WP-10) | §41.4
BD-085 | `spawn()`: Huff → nested logit, cluster support (M1, WP-09) | §41.4
BD-086 | FS-1 family: 8 homes, TX, 100%-trust member (M1, WP-24) | §41.4
BD-087 | Demand forecast verbs; DECIDE-DEMAND-01 frozen (M1, WP-09) | §41.4
BD-088 | Bilateral legs, dual TagDigest, CustodyUnknown (M1, WP-13) | §41.4
BD-089 | Legal clocks from edition rows; deadlines (M1, WP-13) | §41.4
BD-090 | Interlocks incl. G-OBJECTION; `why <interlock>` (M1, WP-13) | §41.4
BD-091 | Discrepancy stock; EX-1…EX-4 meters (M1, WP-13) | §41.4
BD-092 | EDRS-outage and authd-outage modes (M1, WP-13) | §41.4
BD-093 | Custody mechanism enumeration, Sev-0 halt (M1, WP-13) | §41.4
BD-094 | TTL soft hold vs advisory on near-collisions (M1, WP-13) | §41.4
BD-095 | Reservation register and `check()` (M1, WP-14) | §41.4
BD-096 | A′ heuristics, consolidated incremental cost (M1, WP-14) | §41.4
BD-097 | DES: coolers, retorts, trade, human dwell (M1, WP-14) | §41.4
BD-098 | Ops verbs: plan, check, card, reserve, trade (M1, WP-14) | §41.4
BD-099 | Scoped labour on the shared calendar (M1, WP-15) | §41.4
BD-100 | Roster, paid-time reconciliation, replay (M1, WP-15) | §41.4
BD-101 | Component usage clocks; outage projection (M1, WP-15) | §41.4
BD-102 | Price lists; `price(gpl_version, item)` (M1, WP-16) | §41.4
BD-103 | Templates, typed slots, lint, consent registry (M1, WP-16) | §41.4
BD-104 | FTC-sweep battery, 7 classes × 43 phrasings (M1, WP-16) | §41.4
BD-105 | `gpl`, `utter`, `merch` verbs (M1, WP-16) | §41.4
BD-106 | Space register: records, truth, belief (M1, WP-17) | §41.4
BD-107 | k-of-n recovery, sell-out clock, crypt KATs (M1, WP-17) | §41.4
BD-108 | `space` and `cemetery` verbs (M1, WP-17) | §41.4
BD-109 | Contracts, Obligation Book, cash tags (M1, WP-18) | §41.4
BD-110 | PX-DC-1, PX-DC-14, PX-DC-3 against the Book (M1, WP-18) | §41.4
BD-111 | Deposit and care kernels (M1, WP-18) | §41.4
BD-112 | R1–R5, controls C1–C12, PX-DC-26 (M1, WP-18) | §41.4
BD-113 | Preneed, obligations, trust, care verbs (M1, WP-18) | §41.4
BD-114 | Event → FA-format intent compiler (M1, WP-19) | §41.4
BD-115 | SimFold for observation and KAT parity only (M1, WP-19) | §41.4
BD-116 | Airlock envelope, fixture worker (M1, WP-20) | §41.4
BD-117 | matdb Data posture: CardPin, card cache (M1, WP-20) | §41.4
BD-118 | Body cooling, cooler warm-up, fuel per case (M1, WP-20) | §41.4
BD-119 | P0 asks as uncompiled patches (M1, WP-20) | §41.4
BD-120 | Decision cards, checker, `capital` verbs (M1, WP-21) | §41.4
BD-121 | G03 challenger vs A′ registered (M1, WP-21) | §41.4
BD-122 | Slate BL-0…BL-7, N-POS; lawful BL-2 (M1, WP-22) | §41.4
BD-123 | Score S and harness marks, rival path (M1, WP-22) | §41.4
BD-124 | KA-DC-1…20 BitwisePortable (M1, WP-22) | §41.4
BD-125 | Detectors and planted exploits (M1, WP-22) | §41.4
BD-126 | Gate-process detector; predicates first (M1, WP-22) | §41.4
BD-127 | Disclosure court: AdmissionRecords, bands (M1, WP-22) | §41.4
BD-128 | ConfirmationRequest: CRN, α_i, IUT, receipts (M1, WP-22) | §41.4
BD-129 | FS-1 request cost end to end (M1, WP-22) | §41.4
BD-130 | `gym` verbs; campaign open/close human-only (M1, WP-22) | §41.4
BD-131 | Value-split diagnostic, four arms (D2) (M1, WP-24) | §41.4
BD-132 | Horizon and gate-latency records (M1, WP-24) | §41.4
BD-133 | Case board, brief, whatif, job (M1, WP-23) | §41.4
BD-134 | Fresh agent, bare-surface arm (M1, WP-23) | §41.4
BD-135 | [H] Red team attacks the sealer at M1 (M1, WP-12) | §41.4
BD-136 | [H] M1 exit record and allowlist advance (M1, WP-01) | §41.4
BD-137 | M2 allowlist row: six crates, `fdcared`, MCP (M2, WP-02) | §41.5
BD-138 | Mechanical splits: authz, effects, demand, decide, cards (M2, WP-02) | §41.5
BD-139 | `fdcare-authd`: own user, minting, presence (M2, WP-25) | §41.5
BD-140 | `fdcared`: region tree and CLI socket (M2, WP-25) | §41.5
BD-141 | Mandates and plan lines (M2, WP-25) | §41.5
BD-142 | [H] Red team attacks authd (M2, WP-25) | §41.5
BD-143 | Scorecard completeness with planted denials (M2, WP-25) | §41.5
BD-144 | Dual control, 24 family-persona scenarios (M2, WP-25) | §41.5
BD-145 | Mystery-shopper calls before any channel (M2, WP-16) | §41.5
BD-146 | Surface freeze for M2 (M2, WP-23) | §41.5
BD-147 | `fdcare-mcp`: projection, scope, stdio (M2, WP-26) | §41.5
BD-148 | Full FS-1: homes ∈ [8, 15]; FL in the DES (M2, WP-24) | §41.5
BD-149 | Statute watch: auto edition review (M2, WP-10) | §41.5
BD-150 | Law guard M2 suite and containment (M2, WP-10) | §41.5
BD-151 | Cohort engine; survivor witness (M2, WP-18) | §41.5
BD-152 | Care floor and corpus mark (M2, WP-18) | §41.5
BD-153 | Space belief on FS-2 synthetic registers (M2, WP-17) | §41.5
BD-154 | `cemetery develop/recognize/estate` verbs (M2, WP-17) | §41.5
BD-155 | Cooler pooling; `cluster synergy` (M2, WP-14) | §41.5
BD-156 | Asset wear, card support, decision use (M2, WP-15) | §41.5
BD-157 | Envelope-flip proof (G06) (M2, WP-21) | §41.5
BD-158 | Diligence game: lemon and sound targets (M2, WP-21) | §41.5
BD-159 | `custody trace --late` after outages (M2, WP-13) | §41.5
BD-160 | OCR and ASR lane admissions (Sim only) (M2, WP-20) | §41.5
BD-161 | FA lab airlock at `a9b50b3e` (M2, WP-27) | §41.5
BD-162 | FA slot verbs; `fa reconcile --key` (M2, WP-27) | §41.5
BD-163 | `xtask check-fa-verbs` over `fa_verbs.toml` (M2, WP-27) | §41.5
BD-164 | `xtask fakey max-len` over FMT-FAKEY-1 (M2, WP-27) | §41.5
BD-165 | Bridge cases (14)–(17) (M2, WP-27) | §41.5
BD-166 | `xtask fa-head-rehearsal`, weekly from M2 (M2, WP-27) | §41.5
BD-167 | Compiler and FA parity, R4's 22 cases (M2, WP-19) | §41.5
BD-168 | `finance explain/compile` linked by key (M2, WP-19) | §41.5
BD-169 | Score invariance over 11 policy objects (M2, WP-19) | §41.5
BD-170 | `fdcare1:` key draft; 10-year collision run (M2, WP-27) | §41.5
BD-171 | Book plans FS-1, FS-2, FS-3, C2 (M2, WP-27) | §41.5
BD-172 | DECIDE-ACCT-01 registered: lateness, latency (M2, WP-27) | §41.5
BD-173 | Layered calibration on misspecified worlds (M2, WP-07) | §41.5
BD-174 | Live units: legal misstatements (M2, WP-22) | §41.5
BD-175 | Tier-interaction diagnostic (M2, WP-22) | §41.5
BD-176 | FrankenSim binary airlock; reduced surfaces (M2, WP-20) | §41.5
BD-177 | Optional physics worker, only by ADR (M2, WP-20) | §41.5
BD-178 | Registry graph and routing in ingest (M2, WP-09) | §41.5
BD-179 | Entity-resolution audit, run 1 (M2, WP-09) | §41.5
BD-180 | Workbench: BL-5 + ActPacket (D9) (M2, WP-24) | §41.5
BD-181 | Promotion and value-split decisions (M2, WP-24) | §41.5
BD-182 | Operations value records (M2, WP-24) | §41.5
BD-183 | Price, PN records (M2, WP-24) | §41.5
BD-184 | Forecast, demand (M2, WP-24) | §41.5
BD-185 | Physics and asset records (M2, WP-24) | §41.5
BD-186 | Workforce relief record (M2, WP-24) | §41.5
BD-187 | Capital records (M2, WP-21) | §41.5
BD-188 | [H] Red team attacks the sealer at M2 (M2, WP-12) | §41.5
BD-189 | [H] M2 exit record and allowlist advance (M2, WP-01) | §41.5
BD-190 | M3 allowlist row; FA lab → Shadow binding (M3, WP-02) | §41.6
BD-191 | [H] Freeze `fdcare1:` before the first post (M3, WP-27) | §41.6
BD-192 | FA admission at the pin (INT-FA-DC-001) (M3, WP-27) | §41.6
BD-193 | Shadow month through the signed outbox (M3, WP-27) | §41.6
BD-194 | DECIDE-ACCT-01 read, Shadow month (M3, WP-27) | §41.6
BD-195 | Trustee-computed principal fixture for R1 (M3, WP-18) | §41.6
BD-196 | FS-2 cemetery estate world, 30–80 years (M3, WP-17) | §41.6
BD-197 | Staging, recognition object, post-sell-out (M3, WP-17) | §41.6
BD-198 | Records reconciliation with a VOI queue (M3, WP-17) | §41.6
BD-199 | Entity-resolution audit, run 2 (M3, WP-09) | §41.6
BD-200 | Lane T vs lane O shares in 10 metros (M3, WP-09) | §41.6
BD-201 | [H] Timed independent packet reviewers (M3, WP-28) | §41.6
BD-202 | Promotion pilot design, one class L2 → L3 (M3, WP-28) | §41.6
BD-203 | M3 records (M3, WP-28) | §41.6
BD-204 | [H] Red team attacks the sealer at M3 (M3, WP-12) | §41.6
BD-205 | [H] M3 exit record and allowlist advance (M3, WP-01) | §41.6
BD-206 | M4 allowlist row; reconvergence review (M4, WP-02) | §41.7
BD-207 | FS-3: 4 US books + 1 CAD, 658–695 entities (M4, WP-29) | §41.7
BD-208 | FS-3 reduced rung; measured request cost (M4, WP-29) | §41.7
BD-209 | Regional books in FA at the current pin (M4, WP-29) | §41.7
BD-210 | Pack consolidation citing book certificates (M4, WP-29) | §41.7
BD-211 | Whole-chain company receipts (M4, WP-22) | §41.7
BD-212 | Company-tier M&A with a frozen rival library (M4, WP-21) | §41.7
BD-213 | Fresh-agent gate re-run at M4 (M4, WP-23) | §41.7
BD-214 | M4 reads: demand skill, forecast, law curation (M4, WP-29) | §41.7
BD-215 | Pooled dispatch or retort class at L3 in Sim (M4, WP-29) | §41.7
BD-216 | [H] Red team attacks the sealer at M4 (M4, WP-12) | §41.7
BD-217 | [H] M4 exit record (M4, WP-01) | §41.7
BD-218 | First quarterly GATE-FSIM-RECONV read (M1, WP-20) | §41.4
```
