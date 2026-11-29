# WP-27 · M2 end-to-end test script: FA bridge and Shadow books

One scripted end-to-end run that exercises every bead of WP-27 delivered in M2 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (9)

- BD-161: FA lab airlock at `a9b50b3e` — done when GATE-FA-LAB-01: cases (1)–(9)
- BD-162: FA slot verbs; `fa reconcile --key` — done when `e2e:fa-slot-reconcile`: the one reconcile verb
- BD-163: `xtask check-fa-verbs` over `fa_verbs.toml` — done when GATE-FA-LAB-01 case (16): crafted argv fails
- BD-164: `xtask fakey max-len` over FMT-FAKEY-1 — done when `unit:xtask::fakey`: longest key 61 B ≤ 64 B
- BD-165: Bridge cases (14)–(20) — done when GATE-FA-LAB-01: cases (14)–(20)
- BD-166: `xtask fa-head-rehearsal`, weekly from M2 — done when `audit:fa-head-rehearsal`: drift report; pin kept
- BD-170: `fdcare1:` key draft; 10-year collision run — done when GATE-FA-KEY-01: 0 collisions; ≤ 64 B
- BD-171: Book plans FS-1, FS-2, FS-3, C2 — done when GATE-FA-TOPO-01: packing witness; negatives → 504
- BD-172: DECIDE-ACCT-01 registered: lateness, latency — done when `audit:decide-acct-01` frozen before data

## Work package charter

**WP-27 FA bridge and Shadow books (M2–M3).** Owner: bridge engineer. Sections: §25, §33. Module:
`fdcare-bridge::fa`. Inputs: FD-FA-00 (`fa` at `a9b50b3e`), FMT-FAKEY-1, FMT-FAOUTBOX-1, FMT-BOOKPLAN-1. Outputs:
signed outbox, slots and their verbs, exit translation, book plans, `xtask check-fa-verbs|fakey max-len|
fa-head-rehearsal`, DECIDE-ACCT-01, the admission record. Gates: GATE-FA-LAB-01, GATE-FA-KEY-01, GATE-FA-TOPO-01,
GATE-FA-DC-01.
Depends on: WP-02, WP-19, WP-20
Beads: BD-161…BD-166, BD-170…BD-172, BD-191…BD-194

## Script requirements

- Name `e2e:wp-27-m2`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-27-m2` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
