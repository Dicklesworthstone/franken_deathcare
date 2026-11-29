# WP-02 · M0 end-to-end test script: Workspace, toolchain, stack and scope control

One scripted end-to-end run that exercises every bead of WP-02 delivered in M0 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (5)

- BD-002: Workspace: 10 M0 shells incl. xtask; ingest shell; toolchain — done when GATE-TOOLCHAIN-01; no rider crate
- BD-019: Scope, layer and contract checks — done when GATE-SCOPE-01, GATE-LAYER-01, GATE-CONTRACT-01
- BD-020: Stack lock, `stack drift`, `check-cx\|closure` — done when GATE-SUB-01; GATE-PIN-BUMP dry run; drift → 513
- BD-060: Scope, stack and rider verbs — done when `e2e:scope-status`: 524 and 521
- BD-225: Airlock row for the `fdcare-ingest` bin — done when `audit:ingest-airlock`: digest recorded

## Work package charter

**WP-02 Workspace, toolchain, stack and scope control (M0–M4).** Owner: builder. Sections: §29.4–§29.5, §30. Crates:
`xtask` (`check-allowlist|layers|contracts|cx|closure|crossings`, `stack drift`), `franken-stack.lock`
(FMT-STACK-1), `registries/allowlist.toml` (FMT-ALLOW-1), `deny.toml`. Inputs: spine §S9, §30.4, §29.5 rows.
Outputs: crate shells with nine-heading CONTRACT.md; allowlist rows M0–M4; the airlock row of the
`fdcare-ingest` bin (§29.7); the M2 mechanical splits. Gates:
GATE-TOOLCHAIN-01, GATE-SUB-01, GATE-SCOPE-01, GATE-LAYER-01, GATE-CONTRACT-01, GATE-PIN-BUMP.
Depends on: WP-01, WP-03, WP-04, WP-05, WP-08, WP-20, WP-23
Beads: BD-002, BD-019, BD-020, BD-060, BD-065, BD-137, BD-138, BD-190, BD-206, BD-225

## Script requirements

- Name `e2e:wp-02-m0`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-02-m0` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
