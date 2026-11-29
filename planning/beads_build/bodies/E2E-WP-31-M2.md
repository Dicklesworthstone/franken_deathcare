# WP-31 · M2 end-to-end test script: T-B: active evidence acquisition and model discrimination

One scripted end-to-end run that exercises every bead of WP-31 delivered in M2 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (3)

- BD-261: Model-discrimination engine — done when GATE-GYM-DISCRIM-01: KA-DC-44
- BD-262: Acquisition opportunities; `atlas acquire` — done when `unit:fdcare-world::atlas`: EVPI 21.5
- BD-264: Review-then-import; `data import review` — done when GATE-DATA-04: 5/5 fixture sets

## Work package charter

**WP-31 T-B: active evidence acquisition and model discrimination (M2–M3).** Owner: gym engineer (engine) and data
engineer (catalog, import); a named human reviews every import. Sections: §13 (ADR-ATLAS-08), §26.18 (ADR-GYM-20), §32
(ADR-DATA-11). Modules: `fdcare-world::atlas` (acquisition catalog, scenario overlays), `fdcare-gym` (discriminator),
`fdcare-ingest::snapshot` (FMT-IMPORT-1). Inputs: the ignorance map; KA-DC-44; the admitted model set of
GATE-GYM-COURT-01. Outputs: `AcquisitionOpportunity` rows priced by EVSI, `atlas acquire list|propose`, `atlas
scenario show`, `gym discriminate`, `data import review`; DECIDE-DATA-01's registration (BD-294). Gates:
GATE-GYM-DISCRIM-01, GATE-DATA-04; GATE-DEMO-11 (WP-38) closes the track at M2.
Depends on: WP-09, WP-22, WP-24
Beads: BD-261, BD-262, BD-264

## Script requirements

- Name `e2e:wp-31-m2`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-31-m2` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
