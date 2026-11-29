# WP-38 · M2 end-to-end test script: Decisive demonstrations and the walking skeleton

One scripted end-to-end run that exercises every bead of WP-38 delivered in M2 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (10)

- BD-259: Near-perfect ranks, wrong top choice — done when GATE-DEMO-08: refused; full rung
- BD-260: High interaction between mechanisms — done when GATE-DEMO-12: KA-DC-43; 650
- BD-263: A priced unknown, end to end — done when GATE-DEMO-11: regret 21.5 → 4.4; 700
- BD-272: Regional mutual aid under surge, outage — done when GATE-DEMO-09: 154, 772, 755, 199
- BD-276: A damaged sold section, end to end — done when GATE-DEMO-02: 93 + 2 + 5 = 100; 132
- BD-277: TX elected draw, end to end — done when GATE-DEMO-03: $80,000; 146
- BD-279: Preneed maturity with residual — done when GATE-DEMO-04: $700 `Held`; ON day-29 variant
- BD-282: An accounting correction, end to end — done when GATE-DEMO-05: −20 posted once
- BD-286: Restore before acknowledged effects — done when GATE-DEMO-10: no second post; 233
- BD-289: Same values, changed axis, end to end — done when GATE-DEMO-06: stale certificate; 542

## Work package charter

**WP-38 Decisive demonstrations and the walking skeleton (M0–M2).** Owner: lead operator integrates; the engineer of
each demonstration's owning section builds it (§35.6). Sections: §35.6, §39.1. Modules: none of its own; `e2e:`
scripts drive the `fdcare` binary against sealed Sim worlds. Inputs: the kernels each trace crosses. Outputs: the
walking-skeleton traces v0 (M0, stubs) and v1 (M1, real kernels), labelled demonstrations until their gates pass; the
twelve demonstration records. Gates: GATE-DEMO-01 and GATE-DEMO-07 (M1); GATE-DEMO-02…GATE-DEMO-06 and
GATE-DEMO-08…GATE-DEMO-12 (M2).
Depends on: WP-07, WP-11, WP-13, WP-14, WP-18, WP-19, WP-20, WP-22, WP-27, WP-31, WP-33, WP-34, WP-35, WP-36
Beads: BD-226, BD-231, BD-233, BD-251, BD-259, BD-260, BD-263, BD-272, BD-276, BD-277, BD-279, BD-282, BD-286, BD-289

## Script requirements

- Name `e2e:wp-38-m2`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-38-m2` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
