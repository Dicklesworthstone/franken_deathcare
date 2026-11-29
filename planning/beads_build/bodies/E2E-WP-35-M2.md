# WP-35 · M2 end-to-end test script: T-F: benefits, funding and settlement workbench

One scripted end-to-end run that exercises every bead of WP-35 delivered in M2 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (2)

- BD-278: Settlement of matured preneed — done when KAT-DC-42 surplus routes; 179
- BD-280: Settlement outputs to FA — done when GATE-ACCT-SETTLE-01: $1,500, four leaves

## Work package charter

**WP-35 T-F: benefits, funding and settlement workbench (M2–M4).** Owner: obligations engineer with the accounting
engineer. Sections: §19 (ADR-PN-16), §25 (ADR-ACCT-06). Module: `fdcare-world::settle` (FMT-SETTLE-1; settlement M2,
workbench M3). Inputs: matured contracts; payer rules (OPEN-SETTLE-1); surplus routes (OPEN-PN-11). Outputs: maturity
settlement with surplus as a liability to the entitled recipient; `preneed policy show|match propose|settle show`
(M2); `benefits show|claim prepare` (M3); settlement outputs to FA. Gates: GATE-ACCT-SETTLE-01, GATE-SETTLE-01;
GATE-DEMO-04 (WP-38); KILL-SETTLE-1 keeps a packet and conservation checker.
Depends on: WP-02, WP-18, WP-19, WP-28
Beads: BD-278, BD-280, BD-298, BD-304

## Script requirements

- Name `e2e:wp-35-m2`; deterministic seeds; synthetic persons only; no network.
- For each covered bead: drive its happy path end to end, and at least one refusal path per refusal code the bead introduces, asserting exit code, refusal code and fix text.
- Log every step (command argv, world id, seed, envelope digest, exit code, refusal, duration, evidence paths, expect/observed) and a summary record; a failure must be diagnosable from the log.
- Re-run gives byte-identical logs except timing; the replay command is printed in the summary.
- Registered in `xtask e2e --all` and run by the M2 exit bead.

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
- [ ] `e2e:wp-35-m2` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
