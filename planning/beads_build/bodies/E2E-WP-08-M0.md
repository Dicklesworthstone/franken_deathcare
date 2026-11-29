# WP-08 · M0 end-to-end test script: Public-data lane, Day-1 snapshots and the issuer mirror

One scripted end-to-end run that exercises every bead of WP-08 delivered in M0 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (14)

- BD-003: [H] Day-1 vintage capture of every §10.4 lane — done when `audit:day1-manifest` (FMT-VINTAGE-1, witnessed)
- BD-006: SCI FY2025 roll-forward from pinned cells — done when KAT-DC-19 foots: 7,563,664 = 1,779,266 + 5,784,398
- BD-009: Day-1 snapshotter `fdcare-ingest::snapshot` — done when GATE-TAPE-01 (a) manifest
- BD-035: Lane × sink matrix registry, 224 labelled cells — done when `golden:lane-sink-matrix`: 7 × 8 × 2 × 2 cells
- BD-036: Licence lanes, the firewall — done when GATE-DATA-01 arm A: 224 cells, 0 escapes, 0 false refusals
- BD-037: Twelve planted snapshot faults — done when GATE-TAPE-01 clause (f): 12/12 refuse
- BD-038: WONDER county × month TSV lane — done when GATE-TAPE-01 (b): ≥ 3 batches witnessed
- BD-039: StatCan 13-10-0768 monthly lane with `Stale` — done when GATE-TAPE-01 (d); `e2e:statcan-stale`
- BD-040: EDGAR issuer mirror, 9M-2026 cells — done when GATE-PUB-01: 8/8; KAT-DC-33; ≥ 95% of 9M cells
- BD-041: DECIDE-PUB-01 registered (blind Q4-2026) — done when `audit:decide-pub-01` frozen; no bead waits on it
- BD-059: Data verbs and `public reproduce` — done when GATE-DATA-01 and GATE-PUB-01 via the CLI
- BD-062: Data OPENs due in M0 — done when `audit:data-open-m0`: OPEN-DATA-1…3, -6, -7, -9
- BD-222: CDC adapter editions; flag and floor rules — done when GATE-DATA-02: 7/7 cases; 255, 271
- BD-223: Terms arm, drop-one mutants, lineage fixtures — done when GATE-DATA-01 arms B–D: 384 cells, 47 mutants

## Work package charter

**WP-08 Public-data lane, Day-1 snapshots and the issuer mirror (M0).** Owner: data engineer; the operator exports
WONDER. Sections: §32, App E, App F. Modules: `fdcare-ingest::{mirror, sources, lanes, snapshot, quarantine,
edgar, lineage}`, `registries/lane_sink_matrix.toml`. Inputs: the R6 catalog; operator WONDER TSVs; StatCan WDS; EDGAR
EX-99.1, 10-Q and 10-K cells (E273, E207). Outputs: FMT-VINTAGE-1 manifests, FMT-ISSUER-MIRROR-1, KAT-DC-19,
KAT-DC-33, GATE-DATA-01's four arms (224 lane cells, 384 terms cells, 47 drop-one mutants, 9 lineage
fixtures), the CDC adapter editions, DECIDE-PUB-01's registration, data verbs. Gates: GATE-DATA-01,
GATE-DATA-02, GATE-TAPE-01, GATE-PUB-01.
Depends on: WP-01, WP-02, WP-05, WP-06, WP-07, WP-23
Beads: BD-003, BD-006, BD-009, BD-035…BD-041, BD-059, BD-062, BD-222, BD-223

## Script requirements

- Name `e2e:wp-08-m0`; deterministic seeds; synthetic persons only; no network.
- For each covered bead: drive its happy path end to end, and at least one refusal path per refusal code the bead introduces, asserting exit code, refusal code and fix text.
- Log every step (command argv, world id, seed, envelope digest, exit code, refusal, duration, evidence paths, expect/observed) and a summary record; a failure must be diagnosable from the log.
- Re-run gives byte-identical logs except timing; the replay command is printed in the summary.
- Registered in `xtask e2e --all` and run by the M0 exit bead.

## Design notes

Script lives beside the harness (xtask e2e registry); it calls only registered verbs admitted at this milestone.

## Hard rules (program-wide; see the program epic)

- Reserved acts (custody acceptance, identity verification, authorizing-agent consent, release to retort or grave, release of cremated remains, trust money movement, price-list publication, legally required consumer disclosures) are unrepresentable as agent actions; HumanActs are minted only by fdcare-authd (Shadow/Real) or the sealer's HumanActModel (Sim). Never add an agent path that performs one (ADR-PROG-01, INV-P8).
- Consumer-facing bytes come only from the template/price kernel; LLM text goes to staff only (ADR-PROG-05, ADJ-10). No per-family price discrimination, no grief targeting, no voice cloning.
- Real deployment is closed in this plan (INV-P3, ODR-02): Sim and Shadow only. Sim/Replay/Shadow receipts never satisfy a Real release guard.
- Custody-harm margin is 0 (ODR-03): a promotion may not raise any custody-harm channel's hazard.
- Rider-licensed suite code (asupersync, franken_accounting, FrankenSim, fsqlite, fastmcp, frankenscipy, franken_mining) is not built, run or tested by agents until the licensor's permission record exists (OPEN-LIC-1a, BD-001; refusal 521). Agents may draft.
- ≤ 12 main crates through M1; a crate, verb, bin or capability is usable only when its allowlist row, gate record and owner-ratified exit record admit it (GATE-SCOPE-01; readiness is not admission).
- Never delete files or run destructive git/filesystem commands; cargo builds go through the rch offload; big scratch on $BUILD_SSD, never /tmp.

## Provenance

Added at bead conversion: work-package composition test (plan §41.1 e2e convention; §0.4 Implemented).

---
## Design
Script lives beside the harness (xtask e2e registry); it calls only registered verbs admitted at this milestone.

## Acceptance
- [ ] `e2e:wp-08-m0` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
