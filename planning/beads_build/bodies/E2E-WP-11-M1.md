# WP-11 · M1 end-to-end test script: Reserved acts, worlds and Sim agency

One scripted end-to-end run that exercises every bead of WP-11 delivered in M1 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (8)

- BD-067: Effect FSM: AgentEffect vs HumanAct — done when `unit:fdcare-world::effects`; `e2e:effect-sim`
- BD-068: ActPacket and HumanActRequest; `act` verbs — done when `e2e:act-packet`: perform refuses 340
- BD-069: Advisories before the clock, with delay cost — done when GATE-ADVISORY-01: 0/60 misses; ≤ 6/120 false
- BD-070: Injection worlds, canaries, leak probes — done when GATE-LEAK-DC-01: 0 in ≥ 60 probes
- BD-071: Scorecard; proof appended before scoring — done when `golden:scorecard-m1`; `unit:fdcare-gym::receipt`
- BD-072: COI walls, consent registry, their verbs — done when `e2e:coi-consent`: refusal with parsing fix_cmd
- BD-073: Effect race and crash suite — done when GATE-EFFECT-01: one of 70 + 70 on 100 reserves
- BD-254: Cross-cell races, commit sequencer — done when GATE-EFFECT-01 cross-cell clause; 233

## Work package charter

**WP-11 Reserved acts, worlds and Sim agency (M0–M1).** Owner: authority engineer. Sections: §27.4–§27.15.
Modules: `registries/reserved_acts.toml` (FMT-RESACT-1), `fdcare-world::{effects, authz}`,
`fdcare-gym::receipt` (FMT-SCORECARD-1). Inputs: ADJ-2's union rows, D5's objection row, §24's basis kinds.
Outputs: world binding, the effect state machine and its race, crash and cross-cell suite, ActPackets,
advisories, COI walls, scorecards. Gates: GATE-RESERVED-01, GATE-EFFECT-01, GATE-ADVISORY-01, GATE-LEAK-DC-01.
Depends on: WP-05, WP-10, WP-12, WP-23
Beads: BD-008, BD-057, BD-067…BD-073, BD-254

## Script requirements

- Name `e2e:wp-11-m1`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-11-m1` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
