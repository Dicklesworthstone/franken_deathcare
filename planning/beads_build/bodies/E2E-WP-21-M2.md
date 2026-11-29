# WP-21 · M2 end-to-end test script: Capital, decision cards and diligence

One scripted end-to-end run that exercises every bead of WP-21 delivered in M2 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (3)

- BD-157: Envelope-flip proof (G06) — done when GATE-CAP-02: two-state fixture
- BD-158: Diligence game: lemon and sound targets — done when GATE-DIL-01: N-POS on every receipt
- BD-187: Capital records — done when `e2e:decide-m2-cap`; DECIDE-CAP-01, DECIDE-GYM-VALUE-01

## Work package charter

**WP-21 Capital, decision cards and diligence (M1–M4).** Owner: enterprise engineer. Sections: §23. Modules:
`fdcare-world::{decide, cards}` (→ `fdcare-decide`, `fdcare-cards` at M2). Inputs: `b4_fs1_probe.py`; TX then FL
deposit KATs. Outputs: versioned decision cards, the independent checker, the diligence game, DECIDE-CAP-01 and
DECIDE-GYM-VALUE-01's capital row. Gates: GATE-CAP-01, GATE-CAP-02, GATE-DIL-01.
Depends on: WP-02, WP-10, WP-14, WP-18, WP-29
Beads: BD-120, BD-121, BD-157, BD-158, BD-187, BD-212

## Script requirements

- Name `e2e:wp-21-m2`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-21-m2` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
