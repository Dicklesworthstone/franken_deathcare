# WP-06 · M0 end-to-end test script: Units, money, time, claims and supports

One scripted end-to-end run that exercises every bead of WP-06 delivered in M0 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (5)

- BD-025: `Qty`, bases, i128 money; refuse, never convert — done when GATE-UNIT-01: ≥ 50 planted ops refuse 100%
- BD-026: DcInstant, legal clocks, quad-temporal stamps — done when GATE-TIME-01: oracle 1900–2200; 0 leaks
- BD-027: Claim algebra NL-1…NL-20; L-05 lift — done when GATE-CLAIM-01: 10⁵ DAGs; 498/207/248
- BD-030: Constant sources and MMWR table — done when GATE-TIME-01 MMWR; `audit:constants` (OPEN-UNIT-1)
- BD-305: S0 `fdcare-core::{ids, count}` (§9.4) — done when `unit:fdcare-core::ids` (AnchorRef); `golden:count-cell`

## Work package charter

**WP-06 Units, money, time, claims and supports (M0–M1).** Owner: epistemic engineer. Sections: §7–§9. Modules:
`fdcare-core::{ids, units, money, time, count, acts}`, `fdcare-claim::{claim, measurand, absence, uu,
guards}`. Inputs:
FMT-CLAIM-1; mining's PO-TIME-1 oracle; the `fmine-claim` algebra files (ADR-CLAIM-01). Outputs: types, refusals
100–109 and the 200–249 sub-families, `units`, `claim`, `support` verbs. Gates: GATE-UNIT-01, GATE-TIME-01,
GATE-CLAIM-01, GATE-SUP-01, GATE-CLAIM-02.
Depends on: WP-02, WP-03
Beads: BD-025…BD-027, BD-030, BD-074, BD-075, BD-305

## Script requirements

- Name `e2e:wp-06-m0`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-06-m0` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
