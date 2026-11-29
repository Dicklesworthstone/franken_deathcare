# R1 dispositions: P5A (Part V §29–§31, §33) and P5B (§32, App. E, App. F)

Review integrated: `R1_sub.md` (R1-sub-01…37). Binding inputs: PLAN_SPINE §S7, ADJ-1…14 as amended by D1–D11,
`plan_parts/LEAD_RULINGS.md` L1–L6. Every factual correction was checked against its MOR_CASE `E###`, a sibling
`path:line` read with `git show`/`sed`/`grep` only, or a `python3 -I` recomputation before it was applied. No
cargo was run and no file outside P5A.md, P5B.md and this file was edited. No ruling was found to conflict with
the spine (no SPINE-CONFLICT). Changes whose target is only P3C or the spine are counted as `defer` and listed
under FOR OTHER PARTS; for the spanning changes the P5A/P5B side is complete and the other side is recorded there.

Counts: **accept 25 · modify 9 · reject 0 · defer 3.** Rejected sub-parts are named in the Reason column.

## Review changes

| Change | Disposition | Reason | Where applied |
|---|---|---|---|
| R1-sub-01 | accept | Verified at `asupersync@v0.7.0`: `#[lab_test]` re-export under `proc-macros` (`src/lib.rs:528`; `Cargo.toml:143, 273`), expands to `test_utils` (`asupersync-macros/src/lab_test.rs:226, 316`) gated on `test`/`test-internals` (`src/lib.rs:418-419`; `Cargo.toml:213-221`); `lab`, `LabRuntime`, `LabConfig` ungated (`src/lib.rs:215`; `src/lab/mod.rs:139, 250`). Harness drives `LabRuntime` directly; `xtask check-features` compares against the production `fdcare` build (not `fdcared`, which is not allowlisted through M1, L2); harness bin added to the M0 allowlist as never-shipped | P5A §29.1, §29.3 ADR-SUB-02, §29.5 P-3, §29.6, §29.8 (512, verbs), §29.9, §30.6 |
| R1-sub-02 | accept | Verified `franken_accounting@a9b50b3e:registries/verbs.toml:1491` (self-sourced attestation "not yet enforced") and E090 V18. Review before any FA write; only a PII-free evidence manifest (FMT-EVIDMAN-1) is imported, by the bridge principal; G-FA-PII (213); INV-FA-6 | P5A §33.1, §33.3 ADR-FA-06, §33.5, §33.6, §33.7, §33.9 (17) |
| R1-sub-03 | accept | Verified `exit_codes.toml` code 6, `verbs.toml:411` and `refusal_catalog.toml:267-288` (FA-REF-032/033/034). Exit 6 split by refusal id: 034 → internal re-dry-run at the same key and generation (auto only if `changed` is head-only, else Held PlanChanged); 032/033 → 507 KeyReused, Held; any other id → 507 Unmapped, Held. Refused returns at the same generation; only the reviewed correction mints a generation and marks the predecessor `Superseded` | P5A §33.1, §33.3 ADR-FA-03/07, §33.5, §33.6, §33.8, §33.9 (3), (14) |
| R1-sub-04 | modify | Verified LICENSE `:18-22`, `:24-27`, `:34-39`, `:41-44`; same rider header in FrankenSim, FA, fsqlite, fastmcp, frankenscipy, franken_mining; `franken_mining/Cargo.toml:58` and frankenscipy `:29` say "MIT". Per L5: OPEN-LIC-1a (build-time permission, M0 week 1) and 1b (release, M0 month 3). The review's separate 1c is folded into a DESIGN statement (FDC's LICENSE carries the rider while lifts remain) rather than a third OPEN. False "std-only, packaging not code" sentence removed; G-RIDER checks a declared `operator_class` against `registries/licence_permissions.toml`; `cargo deny` clarifies by LICENSE digest | P5A §29.3 ADR-SUB-07, §29.6, §29.7, §29.8 (521), §29.10, §33.11; P5B §32.7 (259), §32.11, App F.1 |
| R1-sub-05 | accept | §10 owns the forecast registry, tape and their refusals; §14 owns demand decisions. Duplicated types, verbs, 263/264, GATE-TAPE-01 and DECIDE-DEMAND-01 bodies removed from §32; §32 contributes GATE-TAPE-01 (a) manifest and (f) probes, per-domain tapes and power | P5B §32.1, §32.4, §32.7, §32.8, §32.9, registers |
| R1-sub-06 | modify | Problem verified (P5A §29.4 bans arrow/parquet in main). Per L5 the crossing format is canonical JSONL or RFC 4180 CSV plus a BLAKE3 manifest (FMT-CROSS-1), not the review's FDC columnar FMT-COLS-1; main builds its own mmap files from crossings. SHA-256 (publisher) vs BLAKE3 (CAS) split adopted | P5A §29.4 INV-SUB-1, §29.5; P5B §32.4, registers |
| R1-sub-07 | accept | Verified X5:241 (≈ 41.6k posts/yr → ≈ 3,467/month, 867 per book-month) and the §27.7 holder. One `PostingApproved` may cover a PostingManifest (FMT-POSTMAN-1) with exceptions reviewed one by one and a sealed sample; holder is the controller as §27.7 registers it; BET-FA-1's window runs from evidence-complete E. P3C side recorded | P5A §33.3, §33.4, §33.5, §33.6, §33.10 |
| R1-sub-08 | accept | Verified 61 `writes = true` verbs (incl. `approve`, `capability`, `principal`, `period`, `close`, `payment`, `settle`, `allocate`, `entity`, `book`; `erase` aliases `document erase`, `verbs.toml:1129-1130`). Allowlist rows are per (verb, subcommand, flags), not FA's `writes` bit, because FA also marks `tb`, `statement`, `explain` as writes. ADR-FA-08, `FaCommand`, INV-FA-7, `xtask check-fa-verbs`, FaPin digest | P5A §33.1, §33.3, §33.6, §33.7, §33.8, §33.9 (16) |
| R1-sub-09 | modify | Purpose clause modelled (`PurposeClause`, `purpose_restriction`, G-LANE per sink) and OPEN-DATA-9 (counsel, M0 month 1); §308(d) wording kept [U]. 1.07 moves to `L-INT` but keeps catalog tier T1 (footnote ‖): re-tiering it to T2 would falsify the R6 census FACT (T1 32, T2 35) | P5B §32.3, §32.4, §32.10, App E |
| R1-sub-10 | accept | Verified `crates/fa-model/src/ids.rs:156-158`. `principal_scope` on OutboxRecord; G-FA-PRINCIPAL (508 PrincipalScope); reconciliation by `fa entry show <vid>` (`verbs.toml:997-1005`) under the recorded principal | P5A §33.1, §33.5, §33.6, §33.7, §33.8, §33.9 (15) |
| R1-sub-11 | defer | Targets P3C §24 only | FOR OTHER PARTS |
| R1-sub-12 | accept | 7 classes × 8 sinks × 2 × 2 = 224 cells in `registries/lane_sink_matrix.toml`, allowed cells as positive controls | P5B §32.6, §32.8, §32.9, registers |
| R1-sub-13 | modify | Verified: frankensqlite `2fd94f0f7` (2026-11-27) moves to asupersync `0.7.0`; no tag contains it (latest v0.5.1, which pins 0.6.2). Fallback is projections inside the existing ingest closure on fsqlite `=0.5.1`, not a new `projection` closure on an untagged 0.7 line (P-1 forbids git revisions for Consume rows; L5 forbids new mechanisms). fsqlite enters main only by an ADR amending §29.4 | P5A §29.9 KILL-SUB-2, §33.11 UA-FSQL-1, registers |
| R1-sub-14 | accept | P5A side: one card route (`fdcare-world::cards`, `fdcare-cards` from M2), binary only via the M2 bridge as FMT-SURF-1, 533 the single off-box refusal, DECIDE-FSIM-02 absorbs GATE-FSIM-GRAD (L1 #31). P3C §21 side recorded | P5A §31.3, §31.5, §31.11, registers |
| R1-sub-15 | modify | Joint probabilities re-derived (exact binomial, independent states): ≥ 57/60 gives 0.991/0.715/0.271/0.003; ≥ 56/60 gives 0.999/0.901/0.551/0.020. Printed. Threshold kept at 57/60: L1 #9 fixes one protocol for both runs, and 56/60 would pass a 95% resolver 55% of the time | P5B §32.9 |
| R1-sub-16 | modify | Per L5: GATE-PUB-01 (M0) reproduces already-published FY2025 and 9M-2026 SCI figures; the blind Q4-2026 extraction is DECIDE-PUB-01, run when the filing lands; KILL-DATA-2 arms on it. The review's sealed Q3 holdout and GATE-PUB-02 are not adopted | P5B §32.9, registers |
| R1-sub-17 | accept | Stale is a knowledge state: reads exit 4 with `freshness_state: Stale`; only gate-eligible scoring refuses (234); no `--allow-stale` | P5B §32.7, §32.9 |
| R1-sub-18 | modify | Superseded by L1 #25: THC 4.14 is T1 (`L-CORE`) for internal use, quarantine withdrawn; with no licence stated (E353) its export, fixtures and release refuse (260, `licence_confirmed = false`) until OPEN-DATA-3. No lead ask needed | P5B §32.3, §32.4, §32.7, §32.8, §32.10, App E, F.2 |
| R1-sub-19 | accept | Verified R6 rows 3.06 (licensee, ODbL), 3.08 (licensee address), 3.09 (licensee city/ZIP). Natural-person rows only in `L-INT`; IL rows keep ODbL obligations | P5B §32.3, §32.6 INV-DATA-7, App E ¶, F.2, F.4 |
| R1-sub-20 | modify | Packing witness per book in GATE-FA-TOPO-01 and C2 on the default's books adopted (C2 in one book leaves 12–49 spares). The 4-book default of ADJ-4 and the spine is kept and proved by the witness; the minimal whole-jurisdiction n (5 expected) is the pre-named fallback by ADR, not the definition of the default | P5A §33.3 ADR-FA-04, §33.4, §33.10 |
| R1-sub-21 | accept | Verified R4 §3.3 (Park Lawn IFRS) and R4:445 (`BK-CAD-IFRS`). `BookPlan.basis` (UsGaap / Ifrs / Aspe); synthetic CAD book defaults to IFRS, ASPE a configuration. GATE-ACCT-INVAR-01 side recorded for P3C | P5A §33.3, §33.6, §33.10 |
| R1-sub-22 | accept | `fdcare fa reconcile --key` is the only reconcile verb; `finance` verbs link by key. P3C §25.7 side recorded | P5A §33.8 |
| R1-sub-23 | accept | (a1)/(a2) with a fault-injecting `Store`; 12 fed oracles named (E110). Nuance: v0.7.0's lab has `HostCrash`/`HostRestart` (`src/lab/scenario.rs:501-504`), but they are simulated-network faults that clear a host's inbox (`src/lab/network/network.rs:66-74, 369-380`), so no storage crash is simulated and the review's point stands | P5A §29.1, §29.6 |
| R1-sub-24 | accept | Grammar with `m`/`e`+index slots and `g0`…`g99` (100 refused, 507 GenerationLimit), `Gen(u8)`, `xtask fakey max-len`. Book code generalised to `BK-` + ≤ 9 characters so FS-2's `BK-NP-<cem>` still fits; new example counted at 48 B (`len(bytes)`) | P5A §33.4, §33.6, §33.8 |
| R1-sub-25 | accept | R6 row 9.09 reads "Google Trends API (alpha) / pytrends (archived)", "Google ToS". pytrends listed as excluded tooling (257); "unofficial UI client" marked [U] | P5B App E 9.09, F.3 |
| R1-sub-26 | accept | No crate, M0–M2 snapshotter reuse (L5 new-feature rule). G-TERMS-DRIFT holds a changed-terms pull (260); the snapshotter may register law-edition sources. ADR-LAW-02's automatic review is P3C's | P5B §32.3, §32.4, §32.6, §32.7, registers |
| R1-sub-27 | accept | Verified E180 (T_box 268.15–293.15 K) and E181 (T_cold 233.15–288.15 K). Trajectories truncate with `valid_until` and an Indeterminate tail; pull-down above the box uses §21's conservative envelope; GATE-PHYS-01 checks an outage run past 288.15 K | P5A §31.7, §31.11 |
| R1-sub-28 | accept | E180 licence `CC-BY-4.0-Literature-Derived-Parameters`; E163 `permitted` rule. `LicenceRef` in CardPin and SurfaceHeader; F.1 rows | P5A §31.8; P5B App F.1 |
| R1-sub-29 | accept | `MissingShutdown` carries no number; interpolation is a separate ModelledUncalibrated Claim | P5B §32.3, §32.4 |
| R1-sub-30 | accept | Re-run at ADJ-6's 2 retorts: 5,801.25 h / 8,000 h = 72.5%, 87.0% at peak; 580.1 vs 566.7 h/month → 13.4 h ≈ 5.3 cases/month ≈ 11/yr ≈ $2.2k net at $350 − $145 (≈ $3.7k gross) vs $267k–$1.5M capex. B4's $420 dropped. Preheat ±3.33 pp holds for any retort count. E283 conflict (cold 25 vs 12 + 8 = 20) carried as two curves, 12 + 8/n and 12 + 13/n, both inputs to GATE-PHYS-01 | P5A §31.4, §31.11 |
| R1-sub-31 | accept | `git show 09fa00f3ff:fs-blake3/src/lib.rs` fails; full `crates/` paths and line counts (806; 1,702; 171; 1,399) verified. HEADs timestamped: FrankenSim is now `d8ed294ae0` (2026-11-28T19:28 −0500; the review's `3d50103dcd` has itself moved), the committed lock still holds 0.6.2 by path; FA pin `a9b50b3e` was HEAD at 13:24 (E070), HEAD `1a8b673b` at 18:40 | P5A §29.1, §30.7, §31.11, §33.1 |
| R1-sub-32 | modify | 17,106K added as `conflicted` (R4:831); "≤ 4.2%" dropped (E376: 8.3% is an overlap-laden upper-bound tally of operators); power re-derived Φ(0.5√n − 1.96): 0.40–0.58 at month 12, 0.69–0.78 at n_eff 24–30. Footing is exact, as R4's KAT-DC-19 states ("all must foot exactly") and P3C uses, not a ±$1K rule | P5B §32.1, §32.3, §32.5, §32.9, registers |
| R1-sub-33 | defer | Spine label (C044) is the lead's | FOR OTHER PARTS |
| R1-sub-34 | accept | P5B side: Canada reads `Indeterminate` (n_eff 0) while StatCan is silent, never "no lift"; GATE-PUB-01 is the numbered parity gate P3C cites. KILL-LAW-3's budget is P3C's | P5B §32.5, §32.9 |
| R1-sub-35 | defer | Targets P3C §24 KATs only | FOR OTHER PARTS |
| R1-sub-36 | accept | WONDER TSV scope adds the wedge's calibration counties (X4 A-9) with a quarter × county fallback | P5B §32.3 ADR-DATA-02, §32.5 |
| R1-sub-37 | accept | M2 Oracle item (no crate, no M1 mechanism): weekly `xtask fa-head-rehearsal` in a discarded scratch book, drift report per verb/exit/refusal id, never re-pins | P5A §33.8, §33.10 |

## LEAD_RULINGS rows applied

| Ruling | Applied as | Where |
|---|---|---|
| L1 #1 | GATE-FA-TOPO-01 absorbs GATE-ACCT-PACK-01 (ALIAS); packing witness per book | P5A §33.4, §33.10, registers |
| L1 #2 | OPEN-TRUST-8 closes on GATE-FA-TOPO-01; ADJ-4 regional split as default | P5A §33.4, §33.10 |
| L1 #3 | Until OPEN-TRUST-1 (M0 week 2): one care instrument per cemetery | P5A ADR-FA-04 |
| L1 #6 | DECIDE-DEMAND-01 is §14.8's one record; §32.9 cites it (NOTE row) | P5B §32.9, registers |
| L1 #7 | KILL-DATA-3 → KILL-DEMAND-1 (ALIAS), §14.8's trigger | P5B §32.9, registers |
| L1 #8 | GATE-TAPE-01 is §10.8's one record; §32 supplies (a)'s week-1 manifest and (f)'s 12/12 probes | P5B §32.9, registers |
| L1 #9 | GATE-TWIN-01 = run 1 (M2, registry graph gating routing in ingest), GATE-ATLAS-01 = run 2 (M3); same ≥ 57/60; BET-4 reads at M2 | P5B §32.9 |
| L1 #16 | KILL-B2-NUMBERS → KILL-ATLAS-1 throughout (alias row is P3A's) | P5B §32.1, §32.3, §32.6, §32.7, §32.11 |
| L1 #21 | OPEN-FA-2 absorbs OPEN-ACCT-5 (ALIAS) | P5A §33.12, registers |
| L1 #25 | THC 4.14 is T1 internal use; quarantine withdrawn; OPEN-DATA-3 absorbs OPEN-ATLAS-6 | P5B §32.3, §32.7, §32.10, App E, F.2 |
| L1 #27 | Recording consent and bot disclosure leave OPEN-SUB-2 for §17's OPEN-PRICE-2 | P5A §29.10 |
| L1 #29, #30 | OPEN-DATA-8, -5, -4 absorb OPEN-ATLAS-5, -9, -3 (noted in register rows; aliases are P3A's) | P5B registers |
| L1 #31 | DECIDE-FSIM-02 absorbs GATE-FSIM-GRAD (ALIAS) | P5A §31.11, registers |
| L1 #34 | "month 12 (M2)", "month 24 (M4)" replace M12/M24 labels | P5B §32.5 |
| L1 #35 | BET-DATA-2 is read at M3 by DECIDE-ATLAS-01 | P5B §32.9, registers |
| L1 #36 | FD-OCR-00/FD-ASR-00 admitted M2; GATE-OCR-01/ASR-01 at M2, thresholds OPEN under OPEN-SUB-2; no OCR/ASR lane in the M1 Sim wedge; GATE-AIRLOCK-01 (M1) on a pinned fixture worker | P5A §29.5, §29.7, §29.9, §29.10, registers |
| L1 #41 | §32.3's non-splice KAT renumbered KAT-DC-33; KAT-DC-20 keeps R4's mirror-policy meaning (NOTE row) | P5B §32.1–§32.9, registers |
| L2 | `fdcare forecast tape` → `fdcare tape show` (§10.8); `fdcared` not allowlisted through M1, region tree in-process in `fdcare` via `fdcare-runtime`, enters at M2 with `fdcare-authd` as a second `fdcare-cli` bin; planted negative "an `fdcared` bin at M1" | P5A §29.6, §30.6, §30.9; P5B §32.8 |
| L3 | One exit per declared sub-family (§11.4; App. I.4 groups) stated in §29.8, §30.8, §31.10, §33.8, §32.7; 501–509 defined once in §33.8 with §25.6's fix hints for 503–505 and 507; 263/264 removed (ALIAS → 234, 221) | P5A §29.8, §30.8, §31.10, §33.8; P5B §32.7, registers |
| L4 | `PostingApproved` (§27 name) may cover one manifest of N summaries; remains a HumanAct | P5A §33.3, §33.5, §33.6 |
| L5 | R1-sub-01/02/03/04/06/08/10/16/17 as in the table; new-feature rule applied to R1-sub-26 and -37 | as above |

Items addressed to P5A/P5B by other integrators and applied: §29 pins each BitwisePortable kernel's det/math
closure in `registries/kernels.toml` and owns OPEN-DET-1/-2 (P2); OPEN-GYM-7 closes on OPEN-LIC-1a (P4);
§33 states ADJ-4's staff-controlled Shadow FA posting from M3 and manifest-level `PostingApproved` (P4); §32's
frozen release views with complementary suppression across requests and vintages (P2 ADR-SUP-02, INV-SUP-2) in
INV-DATA-3; §32.9 cites §10.8's GATE-TAPE-01, §14.8's DECIDE-DEMAND-01 and KILL-DEMAND-1; GATE-TWIN-01 is run 1;
DECIDE-ATLAS-01 settles BET-DATA-2 at M3; THC quarantine withdrawn; 263 is retired to 234 (so P3A's 721 is not
263); `CountCell` stays §32.4's and FMT-VINTAGE-1 is the manifest P3A's FMT-DEMAND-2 alias points to (P3A/P3B).

## FOR OTHER PARTS

- **P3C §25 (R1-sub-02/03/22):** §25.7 slot order Planned → Prepared → Reviewed → Imported → PlannedAtFa →
  Committed, with Refused, Held (KeyReused / PlanChanged / Unmapped), OutcomeUnknown, Superseded and Drift in
  place of Replan; §25.6 cites §33.8 for 501–509 (L3; its 503–505 and 507 hints now live there) and drops "record
  stale plans and idempotency mismatches as conflicts" (FA-REF-034 is an internal re-dry-run; 032/033 are 507
  KeyReused, held); `finance reconcile --occurrence` → `fdcare fa reconcile --key` (§33.8), `finance prepare` →
  `finance compile`.
- **P3C §25 (R1-sub-07):** KILL-ACCT-1's window from evidence-complete E; DECIDE-ACCT-01 (authority-minutes per
  book-month); `PostingApproved` holder: P3C says "controller or trustee", P4 §27.7 registers the controller only.
- **P3C (R1-sub-11, -14, -21, -26, -34, -35):** VerificationState with two distinct humans; §21 card route
  (EquipmentCard over FMT-SURF-1 and CardPin, 181 retired to 533, G-ASSET-DOMAIN delegates to G-CARD-BOX,
  DECIDE-ASSET-01 cites DECIDE-FSIM-02); GATE-ACCT-INVAR-01 on every book basis with
  `registries/policy_objects.toml` applicability; ADR-LAW-02 statute-watch (snapshot sources, automatic edition
  review, 114); KILL-LAW-3 budget in curator-hours; §25.8 parity cites the new GATE-PUB-01 rule (9M-2026 at M0,
  DECIDE-PUB-01 for Q4-2026); TX KATs TX-02/TX-03; GATE-ACCT-FOOT-01 cites GATE-FA-TOPO-01's packing witness.
- **P2 §10:** G-TAPE's "§32's snapshot code, exit 6" → 234; GATE-TAPE-01 (f)'s planted faults refuse with 250,
  251, 252, 221, 234 (stale read exits 4) and 226.
- **P3A §13–§14:** §14.8 power is 0.40–0.58 at month 12 and 0.69–0.78 at n_eff 24–30 (Φ(0.5√n − 1.96); P3A
  prints 0.41–0.60 and 0.70–0.78); §13.8 GATE-ATLAS-01 should print the joint probabilities 0.991/0.715/0.271/0.003.
- **P6:** §34.5 (l.165, 203, 215), GATE-PUB-01 row (l.326, 335) and RISK l.745, OPEN l.863: KAT-DC-33 for the
  non-splice check, exact footing, 9M-2026 at M0, DECIDE-PUB-01, OPEN-LIC-1a/1b.
- **P7:** R26 and BD-107 place OCR/ASR admission at M1, against L1 #36 (M2); §39.1, l.189 and BD-035 use the blind
  Q4-2026 extraction as the M0 gate (now DECIDE-PUB-01); l.26, 100, 140, 227 cite OPEN-LIC-1 and the false
  "kernel and scorer std-only" default; beads for `xtask check-features`, `lab-run`, `check-fa-verbs`, `fakey
  max-len`, `fa-head-rehearsal`, bridge cases (14)–(17) and `fdcared` at M2.
- **Appendices:** ABCDG l.374-375 GATE-PUB-01 text; HIJ l.250, 716, 812 cite OPEN-LIC-1; App I drops 263–264 and
  I.4's group "6: 263–264", updates 260's trigger, 507's and 508's typed reasons, 512's and 521's causes; HIJ
  l.939/949 row 22 is `PostingApproved`, manifest-level.
- **Spine / lead:** R1-sub-33 C044 label (§S7.1 l.81); §S7 l.96 KILL-B2-NUMBERS → KILL-ATLAS-1. Observation, not
  applied: P5B's 262 UnobservedAttributeImputed and P3A's 700 UnknownAttributeNoNumber refuse the same act.

## Agreement

- **Wholeheartedly agree:** R1-sub-01, -02, -03, -05, -07, -08, -10, -11, -12, -14, -17, -19, -21, -22, -24,
  -26, -27, -28, -29, -30, -31, -33, -34, -35, -36, -37. Each is anchored, re-verified, and fixes a defect or adds
  a check without a crate.
- **Somewhat agree:** R1-sub-04 (right on build-time use, Derivative Work and an undetectable G-RIDER; a third
  OPEN-LIC-1c is unnecessary, and a declared operator class is a weak control); R1-sub-06 (right that main cannot
  read Parquet; the lead's JSONL/CSV is simpler than FMT-COLS-1 but will be bulky for M2's 857.6 M OD pairs);
  R1-sub-09 (right on the purpose clause; wrong to re-tier 1.07 in the catalog); R1-sub-13 (facts right; a new
  projection closure on an untagged fsqlite line is not); R1-sub-16 (right that M0 must not wait on SCI's
  calendar; the lead's published-figures rule beats a sealed holdout); R1-sub-18 (right to fail closed; L1 #25
  settles it); R1-sub-20 (the witness is right; the 4-book default stays); R1-sub-23 (right, though v0.7.0's lab
  does model host crashes at the network level); R1-sub-25 (right, but "unofficial scraper" is not anchored
  locally, so it is [U]); R1-sub-32 (all but the ±$1K rule).
- **Disagree:** R1-sub-15's threshold change to ≥ 56/60 (it would pass a 95% resolver 55% of the time, and L1 #9
  fixes one protocol); R1-sub-04's OPEN-LIC-1c; R1-sub-06's FMT-COLS-1; R1-sub-16's sealed holdout and
  GATE-PUB-02; R1-sub-13's separate projection closure; R1-sub-32's ±$1K rounding rule; R1-sub-09's T2 re-tier.
