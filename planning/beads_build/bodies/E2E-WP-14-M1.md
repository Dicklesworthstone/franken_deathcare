# WP-14 · M1 end-to-end test script: Operations, the reservation register and A′

One scripted end-to-end run that exercises every bead of WP-14 delivered in M1 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (6)

- BD-095: Reservation register and `check()` — done when GATE-OPS-02: 12 mutants; 10⁵-event fuzz
- BD-096: A′ heuristics, consolidated incremental cost — done when GATE-OPS-06; BL-6 reaches KA-DC-31
- BD-097: DES: coolers, retorts, trade, human dwell — done when KA-DC-14 event logs; KA-DC-30 exact
- BD-098: Ops verbs: plan, check, card, reserve, trade — done when `e2e:ops-plan-reserve`: own releases only
- BD-238: Leases and replans; `ops lease\|replan` — done when GATE-OPS-07: seven refusals; 10⁵-event fuzz
- BD-239: Contact workload; `intake workload` — done when GATE-OPS-09: KA-DC-52 over 10⁴ years

## Work package charter

**WP-14 Operations, the reservation register and A′ (M0–M2).** Owner: ops engineer. Sections: §16. Module:
`fdcare-world::ops`. Inputs: B4 fixtures (KA-DC-31; $350 trade base, ADJ P8), HumanActModel dwell. Outputs:
FMT-RESERVATION-1, `check()`, A′, the DES, leases and replans (FMT-OPS-SWAP-1), contact workload, exposure
scheduling, ops and `intake workload` verbs. Gates: GATE-OPS-01, GATE-OPS-02, GATE-OPS-06, GATE-OPS-07,
GATE-OPS-09, GATE-POOL-01, GATE-OPS-08.
Depends on: WP-02, WP-06, WP-12, WP-15, WP-24
Beads: BD-051, BD-095…BD-098, BD-155, BD-238, BD-239, BD-274

## Script requirements

- Name `e2e:wp-14-m1`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-14-m1` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
