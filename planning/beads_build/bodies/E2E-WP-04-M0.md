# WP-04 · M0 end-to-end test script: Runtime, the lab harness and the one `Cx`

One scripted end-to-end run that exercises every bead of WP-04 delivered in M0 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (7)

- BD-011: asupersync `=0.7.0`: regions, KernelCtl — done when GATE-SUB-01; `unit:fdcare-core::kernelctl`
- BD-013: Lab harness bin; `xtask lab-run` — done when `e2e:lab-run`: LabRuntime per seed; 12 fed oracles
- BD-014: GATE-AS-RUN-01 (a1): cancel, panic per await — done when GATE-AS-RUN-01 (a1), seeds 0…999
- BD-015: GATE-AS-RUN-01 (a2): seeded kills — done when GATE-AS-RUN-01 (a2): prefix-closed chain
- BD-016: GATE-AS-RUN-01 (b): EpisodeRegion lifecycle — done when GATE-AS-RUN-01 (b): close after quiescence
- BD-021: Feature parity: `xtask check-features` — done when GATE-AS-RUN-01: one feature set; drift → 512
- BD-023: Capability, macaroon and IO-denial assertions — done when GATE-AS-SEC-01 (a)–(f) at 0.7.0

## Work package charter

**WP-04 Runtime, the lab harness and the one `Cx` (M0–M2).** Owner: builder. Sections: §29.5, §29.6. Crates:
`fdcare-runtime` (with `storage`, M2), `fdcare-core::kernelctl`. Inputs: asupersync `=0.7.0` (FD-AS-00). Outputs: the
§29.6 region tree inside `fdcare` (`fdcared` joins at M2, WP-25); the lab harness bin in `fdcare-runtime/lab/` run by
`xtask lab-run` (never shipped); `xtask check-features`; INV-CX-1…8 checks; real-size store layouts (M2). Gates:
GATE-AS-RUN-01, GATE-AS-SEC-01, GATE-SUB-01, GATE-STORE-01.
Depends on: WP-01, WP-02, WP-07, WP-12
Beads: BD-011, BD-013…BD-016, BD-021, BD-023, BD-287

## Script requirements

- Name `e2e:wp-04-m0`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-04-m0` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
