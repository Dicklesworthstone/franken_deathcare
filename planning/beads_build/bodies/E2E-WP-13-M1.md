# WP-13 · M1 end-to-end test script: Case, custody, clocks and interlocks

One scripted end-to-end run that exercises every bead of WP-13 delivered in M1 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (9)

- BD-088: Bilateral legs, dual TagDigest, CustodyUnknown — done when `unit:fdcare-world::custody`
- BD-089: Legal clocks from edition rows; deadlines — done when `proptest:clocks-fail-closed`
- BD-090: Interlocks incl. G-OBJECTION; `why <interlock>` — done when `e2e:objection-interlock`: no clock expiry
- BD-091: Discrepancy stock; EX-1…EX-4 meters — done when GATE-CUSTODY-02: EX-2, EX-3 separate
- BD-092: EDRS-outage and authd-outage modes — done when `e2e:edrs-outage`: exit 4, both times kept
- BD-093: Custody mechanism enumeration, Sev-0 halt — done when GATE-CUSTODY-01: every plant caught
- BD-094: TTL soft hold vs advisory on near-collisions — done when `e2e:ttl-hold`; DECIDE-CUST-01 read
- BD-232: Remains units, division and lineage — done when `unit:fdcare-world::custody`: 750–755
- BD-311: Custody, eligibility, deadline, discrepancy, exposure view — done when `e2e:custody-reads`

## Work package charter

**WP-13 Case, custody, clocks and interlocks (M0–M2).** Owner: world engineer. Sections: §15. Modules:
`fdcare-world::{registers, custody}`. Inputs: edition rows (WP-10), reserved acts (WP-11), personas (WP-12).
Outputs: FMT-CUSTODY-1/2, legal clocks, interlocks incl. G-OBJECTION, the Discrepancy stock, EX-1…EX-4, degraded
modes, remains units with division and lineage, `custody`/`deadline`/`discrepancy`/`exposure` verbs,
`custody units|lineage|axes` and `eligibility show` (M1), `custody trace --late` (M2). Gates: GATE-CUSTODY-00,
GATE-CUSTODY-01, GATE-CUSTODY-02; GATE-DEMO-01 (WP-38).
Depends on: WP-02, WP-06, WP-07, WP-10, WP-11, WP-15
Beads: BD-049, BD-050, BD-088…BD-094, BD-159, BD-232, BD-311

## Script requirements

- Name `e2e:wp-13-m1`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-13-m1` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
