# WP-18 · M1 end-to-end test script: Preneed, obligations, trusts and care

One scripted end-to-end run that exercises every bead of WP-18 delivered in M1 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (10)

- BD-109: Contracts, Obligation Book, cash tags — done when GATE-OBL-01: KAT-DC-30, KAT-DC-31, KAT-DC-32
- BD-110: PX-DC-1, PX-DC-14, PX-DC-3 against the Book — done when GATE-OBL-01: 0 passes; KAT-DC-29 signs
- BD-111: Deposit and care kernels — done when GATE-TRUST-01: KAT-DC-01…14, KAT-DC-22; `TrustScope` fixtures
- BD-112: R1–R5, controls C1–C12, PX-DC-26 — done when GATE-TRUST-01: 12/12; KAT-DC-25 conflicted
- BD-113: Trust and care verbs — done when `e2e:preneed-trust`: withdrawal prepare only
- BD-242: TX trust regime; `trust draw plan` — done when KAT-DC-41: principal leg 142; GATE-LAW-EDITION-01 TX draw
- BD-243: Care liability at ρ; distress valuation — done when KA-DC-60, KA-DC-61; PX-DC-44 defeated; feeds BD-152
- BD-244: Obligation tree never re-adds a parent — done when GATE-OBL-01: PX-DC-43 loses
- BD-245: `cash quality --view` dimensions — done when `e2e:cash-quality-view`
- BD-316: Preneed, obligations and backlog verbs — done when `e2e:preneed-verbs`

## Work package charter

**WP-18 Preneed, obligations, trusts and care (M1–M3).** Owner: obligations engineer. Sections: §19, §20. Modules:
`fdcare-world::{contract, trust, trust::care}`, `fdcare-law::{kernel, conserve}`. Inputs: FMT-CONTRACT-1, FMT-TRUST-1;
KAT-DC-01…34; the R4 statutory fixture. Outputs: the Obligation Book, cash tags, cohort engine, deposit and care
kernels, R1–R5 identities, the TX regime (KAT-DC-41), care at ρ, `trust draw plan`, `cash quality --view`. Gates:
GATE-OBL-01, GATE-TRUST-01, GATE-PRENEED-01, GATE-CARE-01.
Depends on: WP-10, WP-13, WP-22, WP-24, WP-27, WP-31, WP-35
Beads: BD-109…BD-113, BD-151, BD-152, BD-195, BD-242, BD-243, BD-244, BD-245, BD-316, BD-318…BD-320

## Script requirements

- Name `e2e:wp-18-m1`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-18-m1` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
