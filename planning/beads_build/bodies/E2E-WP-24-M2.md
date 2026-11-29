# WP-24 · M2 end-to-end test script: FS-1 world family, workbench and decide records

One scripted end-to-end run that exercises every bead of WP-24 delivered in M2 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (14)

- BD-148: Full FS-1: homes ∈ [8, 15]; FL in the DES — done when `e2e:spawn-fs1-full`; GATE-LAW-KAT-01 FL
- BD-180: Workbench: BL-5 + ActPacket (D9) — done when `e2e:workbench-fs1`: authority-minutes
- BD-181: Promotion and value-split decisions — done when `e2e:decide-m2-gym`; DECIDE-GYM-01
- BD-182: Operations value records — done when `e2e:decide-m2-ops`; DECIDE-OPS-01; DECIDE-GYM-VALUE-01
- BD-183: DECIDE-PRICE-01 record: template-only arm — done when `e2e:dm2-price`; DECIDE-PRICE-01
- BD-184: DECIDE-FCST-01 record: per-lane power — done when `e2e:dm2-fcst`; DECIDE-FCST-01
- BD-185: Physics and asset records — done when `e2e:decide-m2-assets`; DECIDE-FSIM-01, DECIDE-ASSET-01
- BD-186: Workforce relief record — done when `e2e:decide-m2-work`; DECIDE-WORK-01
- BD-293: DECIDE-DEMAND-03 read in Sim — done when `e2e:demand-03`: ΔS net of cost
- BD-294: DECIDE-SVC-01, DECIDE-DATA-01 registered — done when `e2e:decide-svc-data-reg`
- BD-321: DECIDE-PN-01 record: rank correlation with the Book — done when `e2e:dm2-pn`; DECIDE-PN-01
- BD-322: DECIDE-GYM-VALUE-01 pricing row — done when `e2e:dm2-value-price`; DECIDE-GYM-VALUE-01
- BD-323: DECIDE-DEMAND-01 diagnostic read — done when `e2e:dm2-demand-01`; DECIDE-DEMAND-01
- BD-324: DECIDE-DEMAND-02 registered: SCI channel mix — done when `e2e:dm2-demand-02`; DECIDE-DEMAND-02

## Work package charter

**WP-24 FS-1 world family, workbench and decide records (M1–M2).** Owner: gym engineer with the world engineer.
Sections: §5, §26.6, D2, D8, D9, D11. Modules: `fdcare-gym::world_spec`, `fdcare-world`. Inputs: every M1 kernel.
Outputs: the FS-1 family, the workbench, the M1 and M2 decide records (DECIDE-DEMAND-03 registered at M1). Gates:
through its records; GATE-LAW-KAT-01 for FL in the DES.
Depends on: WP-02, WP-07, WP-09, WP-10, WP-14, WP-15, WP-16, WP-18, WP-20, WP-22, WP-25, WP-31, WP-32
Beads: BD-086, BD-131, BD-132, BD-148, BD-180…BD-186, BD-237, BD-293, BD-294, BD-321…BD-324

## Script requirements

- Name `e2e:wp-24-m2`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-24-m2` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
