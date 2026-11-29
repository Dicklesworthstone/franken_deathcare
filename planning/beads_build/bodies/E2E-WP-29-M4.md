# WP-29 · M4 end-to-end test script: The FS-3 company tier

One scripted end-to-end run that exercises every bead of WP-29 delivered in M4 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (6)

- BD-207: FS-3: 4 US books + 1 CAD, 658–695 entities — done when `e2e:spawn-fs3`; GATE-FA-TOPO-01 re-run
- BD-208: FS-3 reduced rung; measured request cost — done when `e2e:fs3-cost` vs 352–1,759 core-h
- BD-209: Regional books in FA at the current pin — done when GATE-FA-DC-01 re-pin; `e2e:fa-fs3-month`
- BD-210: Pack consolidation citing book certificates — done when `e2e:fs3-consolidation`: flags stay false
- BD-214: M4 reads: demand skill, forecast, law — done when `e2e:decide-m4`; DECIDE-DEMAND-01
- BD-215: Pooled dispatch or retort class at L3 in Sim — done when `e2e:bet-auth-1`: d ≥ 0.2 or falsified

## Work package charter

**WP-29 The FS-3 company tier (M4).** Owner: enterprise and bridge engineers. Sections: §5, §23, §25, §26.14, §33.
Inputs: regional book plan (ADJ-4), UA-FA-02 status. Outputs: the FS-3 world, regional books, pack consolidation,
the M4 reads. Gates: re-runs of GATE-FA-TOPO-01 and GATE-FA-DC-01.
Depends on: WP-02, WP-22, WP-24, WP-27, WP-28
Beads: BD-207…BD-210, BD-214, BD-215

## Script requirements

- Name `e2e:wp-29-m4`; deterministic seeds; synthetic persons only; no network.
- For each covered bead: drive its happy path end to end, and at least one refusal path per refusal code the bead introduces, asserting exit code, refusal code and fix text.
- Log every step (command argv, world id, seed, envelope digest, exit code, refusal, duration, evidence paths, expect/observed) and a summary record; a failure must be diagnosable from the log.
- Re-run gives byte-identical logs except timing; the replay command is printed in the summary.
- Registered in `xtask e2e --all` and run by the M4 exit bead.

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
- [ ] `e2e:wp-29-m4` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
