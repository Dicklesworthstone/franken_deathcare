# WP-23 · M0 end-to-end test script: Agent surface and the fresh-agent gate

One scripted end-to-end run that exercises every bead of WP-23 delivered in M0 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (8)

- BD-054: Envelope FMT-ENV-1 with epistemic summary — done when GATE-ENV-DC-01 on envelope goldens
- BD-055: CLI, completions, robot-docs from `verbs.toml` — done when GATE-PARITY-DC-01: 0 drift; GATE-REG-01
- BD-056: Orientation: triage, next, capabilities, doctor — done when GATE-ENV-DC-01; `e2e:orientation-m0`
- BD-058: M0 reads, §7–§12: claims, ledger — done when GATE-ENV-DC-01; `e2e:m0-reads-core`
- BD-228: Access gaps, revisions, data rights, rule topics — done when `e2e:m0-reads-access`
- BD-306: M0 reads, §13–§14: atlas, demand — done when GATE-ENV-DC-01; `e2e:m0-reads-atlas`
- BD-307: M0 reads, §15–§16: case, custody, ops — done when GATE-ENV-DC-01; `e2e:m0-reads-custody`
- BD-308: M0 reads, §24: law and rules — done when GATE-ENV-DC-01; `e2e:m0-reads-law`

## Work package charter

**WP-23 Agent surface and the fresh-agent gate (M0–M4).** Owner: surface engineer. Sections: §28. Crate:
`fdcare-cli::{verbs, envelope, robot_docs, triage}`. Inputs: FMT-VERBS-1, FMT-ENV-1. Outputs: the generated CLI,
completions, robot-docs, orientation, case board, briefs; the M2 surface freeze. Gates: GATE-ENV-DC-01,
GATE-PARITY-DC-01, GATE-AGENT-01-DC.
Depends on: WP-02, WP-05, WP-06, WP-07, WP-08, WP-09, WP-10, WP-11, WP-13, WP-14, WP-22, WP-26
Beads: BD-054…BD-056, BD-058, BD-133, BD-134, BD-146, BD-213, BD-228, BD-306…BD-308

## Script requirements

- Name `e2e:wp-23-m0`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-23-m0` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
