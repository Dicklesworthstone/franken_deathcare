# WP-22 · M1 end-to-end test script: Gym machinery

One scripted end-to-end run that exercises every bead of WP-22 delivered in M1 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (11)

- BD-122: Slate BL-0…BL-7, N-POS; lawful BL-2 — done when GATE-GYM-BASE-01; GATE-LAW-LAWFUL-BL2
- BD-123: Score S and harness marks, rival path — done when GATE-GYM-MARK-01; KA-DC-16, KA-DC-25
- BD-124: KA-DC-1…20 BitwisePortable — done when GATE-GYM-KA-01 on every listed ISA
- BD-125: Detectors and planted exploits — done when GATE-GYM-PX-01: 20/20; PX-DC-5, PX-DC-13 planted
- BD-126: Gate-process detector; predicates first — done when GATE-GYM-GATEPROC-01: ≥ 19/20; 0 waivers
- BD-127: Disclosure court: AdmissionRecords, bands — done when GATE-GYM-COURT-01 (E229, E218, E362)
- BD-128: ConfirmationRequest: CRN, α_i, IUT, receipts — done when GATE-GYM-MACHINERY-01
- BD-129: FS-1 request cost end to end — done when GATE-GYM-COST-01: ≤ 22.4 core-h at 16.3 µs
- BD-130: `gym` verbs; campaign open/close human-only — done when `e2e:gym-qualify`: one α index; 622
- BD-230: `InferenceContract` in every task contract — done when GATE-GYM-INFER-01; KA-DC-40, -41, -45, KA-DC-47
- BD-252: Mark tolerance; least-favourable nulls — done when GATE-GYM-MARK-01; GATE-GYM-MACHINERY-01

## Work package charter

**WP-22 Gym machinery (M1–M4).** Owner: gym engineer. Sections: §26. Crate: `fdcare-gym::{world_spec, policy,
slate, score, mark, detect, ka, px, lane, receipt}`. Inputs: KA-DC-1…20, PX-DC-1…30, §26.6 families. Outputs:
slate, S and marks, detectors, ConfirmationRequests, receipts, `gym` verbs. Gates: GATE-GYM-MACHINERY-01,
GATE-GYM-KA-01, GATE-GYM-BASE-01, GATE-GYM-MARK-01, GATE-GYM-GATEPROC-01, GATE-GYM-COST-01, GATE-GYM-PX-01,
GATE-GYM-COURT-01, GATE-GYM-LIVE-01, GATE-GYM-INTERACT-01, GATE-LAW-LAWFUL-BL2, GATE-GYM-INFER-01,
GATE-GYM-FIDELITY-01; GATE-DEMO-07, GATE-DEMO-08 and GATE-DEMO-12 (WP-38).
Depends on: WP-07, WP-08, WP-12, WP-14, WP-16, WP-18, WP-24, WP-29
Beads: BD-122…BD-130, BD-174, BD-175, BD-211, BD-230, BD-252, BD-258

## Script requirements

- Name `e2e:wp-22-m1`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-22-m1` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
