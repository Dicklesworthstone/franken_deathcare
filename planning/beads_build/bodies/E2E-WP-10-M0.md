# WP-10 · M0 end-to-end test script: Law editions, coverage, verification and statute watch

One scripted end-to-end run that exercises every bead of WP-10 delivered in M0 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (7)

- BD-004: [H] Verifier route at M0 (ODR-06) — done when GATE-LAW-VERIFIER-00 record; OPEN-OWNER-LAW-1 to M1
- BD-005: TX statute fetch: clocks, waiting, signers, ch. 154 — done when `audit:tx-fetch` (OPEN-LAW-1, OPEN-PN-8)
- BD-017: [H] Curator's pooled-care reads: ON §53(2), FL 497, TX 712 — done when `audit:pool-read`: Assumed rows
- BD-046: Edition kernel, FMT-EDITION-1, TX Synthetic — done when KAT-DC-08 $9,300, KAT-DC-09 $1,800 exact
- BD-047: Edition sources as snapshotter rows — done when `e2e:doctor-law`: a changed digest is listed
- BD-048: L3 coverage map; no row ⇒ Indeterminate — done when GATE-RESERVED-01; `unit:fdcare-law::coverage`
- BD-063: TX rows enter the edition, labelled — done when `audit:tx-rows`; KAT-DC-08 re-run

## Work package charter

**WP-10 Law editions, coverage, verification and statute watch (M0–M2).** Owner: law curator (encodes), law
verifier (verifies). Sections: §24. Modules: `fdcare-law::{edition, kernel, conserve, guard, reserved, coverage}`.
Inputs: TX statute texts (OPEN-LAW-1, OPEN-PN-8), FL ch. 497 and ch. 2026-50, R4/B6 KAT families. Outputs:
FMT-EDITION-1 editions labelled Verified, Synthetic or Assumed; the L3 coverage map; KAT-DC-34; edition sources as
snapshotter rows with `doctor --component law_pack` (M0) and, from M2, an automatic edition review that marks
dependent Shadow packets stale (114; ADR-LAW-02); `rules` verbs; the M1 verifier engagement that re-records
GATE-LAW-VERIFIER-00 (BD-309; ODR-06). Gates: GATE-LAW-VERIFIER-00, GATE-LAW-KAT-01,
GATE-LAW-EDITION-01, GATE-LAW-GUARD-01, GATE-LAW-PII-01, GATE-LAW-CONTAIN-01, GATE-LAW-APPLY-01.
Depends on: WP-02, WP-06, WP-08, WP-11, WP-12, WP-24
Beads: BD-004, BD-005, BD-017, BD-046…BD-048, BD-063, BD-079…BD-084, BD-149, BD-150, BD-240, BD-295, BD-309

## Script requirements

- Name `e2e:wp-10-m0`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-10-m0` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
