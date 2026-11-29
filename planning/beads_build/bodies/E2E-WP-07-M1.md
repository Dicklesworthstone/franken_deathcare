# WP-07 · M1 end-to-end test script: Ledger, determinism, forecast registry and tape

One scripted end-to-end run that exercises every bead of WP-07 delivered in M1 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (3)

- BD-076: Determinism classes and `xtask check-det` — done when GATE-DET-01 per listed ISA; one: DeterministicPerIsa
- BD-077: Monitors on 2,000 null control worlds — done when GATE-CAL-02: ≤ 83 alarms
- BD-310: `monitor show`, `investigate open\|show` — done when `e2e:monitor-investigate`: agents open only

## Work package charter

**WP-07 Ledger, determinism, forecast registry and tape (M0–M2).** Owner: ledger engineer. Sections: §10, §12.
Modules: `fdcare-ledger::{cas, ledger, witness, replay, forecast, tape}`; lift L-01. Inputs: FMT-LEDGER-1,
FMT-CAS-1, FMT-ANCHOR-1, FMT-WITNESS-1, FMT-FCST-1, FMT-TAPE-1. Outputs: register storage, anchors, registered
forecasts, monitors and their investigation cases, frozen formats, the registered scoring domain,
exceptional-scalar goldens; high-water witnesses (BD-314 in WP-36). Gates:
GATE-LEDGER-01, GATE-ANCHOR-01, GATE-TAPE-01, GATE-SCORE-01, GATE-SCALAR-01, GATE-DET-01, GATE-CAL-02,
GATE-CAL-01.
Depends on: WP-01, WP-02, WP-03, WP-06, WP-23, WP-24
Beads: BD-012, BD-031…BD-034, BD-042, BD-061, BD-076, BD-077, BD-173, BD-219, BD-220, BD-291, BD-310

## Script requirements

- Name `e2e:wp-07-m1`; deterministic seeds; synthetic persons only; no network.
- For each covered bead: drive its happy path end to end, and at least one refusal path per refusal code the bead introduces, asserting exit code, refusal code and fix text.
- Log every step (command argv, world id, seed, envelope digest, exit code, refusal, duration, evidence paths, expect/observed) and a summary record; a failure must be diagnosable from the log.
- Re-run gives byte-identical logs except timing; the replay command is printed in the summary.
- Registered in `xtask e2e --all` and run by the M1 exit bead.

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
- [ ] `e2e:wp-07-m1` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
