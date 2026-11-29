# WP-20 · M1 end-to-end test script: Airlocks, matdb cards and downstream physics

One scripted end-to-end run that exercises every bead of WP-20 delivered in M1 together, through the `fdcare` binary against sealed Sim worlds, using the shared e2e harness (JSONL logs under `target/test-logs/`). Unit tests live in each bead; this script proves the pieces compose: the outputs of one bead are the inputs of the next exactly as the work package charter says, refusals fire where they must, and the evidence paths each gate record needs are produced by the run.

## Beads covered (6)

- BD-116: Airlock envelope, fixture worker — done when GATE-AIRLOCK-01: 0 blind re-sends in 1,000 kills
- BD-117: matdb Data posture: CardPin, card cache — done when GATE-CARD-01: 4 °C passes, 900 °C refuses
- BD-118: Body cooling, cooler warm-up, fuel per case — done when GATE-PHYS-01: ≤ 10⁻⁹ relative
- BD-119: P0 asks as uncompiled patches — done when `audit:ua-fsim-p0` (UA-FSIM-01, UA-FSIM-09)
- BD-218: First quarterly GATE-FSIM-RECONV read — done when GATE-FSIM-RECONV record: (i)–(iii) met or unmet
- BD-253: Airlock effect classes — done when GATE-AIRLOCK-01: 0 blind re-sends

## Work package charter

**WP-20 Airlocks, matdb cards and downstream physics (M1–M2).** Owner: physics engineer. Sections: §29.7, §31.
Modules: `fdcare-bridge::{airlock, focr, fw, frankensim}`, `fdcare-world::cards::physics`. Inputs: FD-FSIM-DATA
(M1); FD-OCR-00, FD-ASR-00 and FD-FSIM-BIN (M2). Outputs: FMT-CARDPIN-1, FMT-SURF-1, the OCR and ASR lane
admissions (M2), the P0 asks UA-FSIM-01, UA-FSIM-06, UA-FSIM-09 as uncompiled patches (ADR-FSIM-01), the
quarterly reconvergence reads from FrankenSim's committed lock (P-8). Gates: GATE-AIRLOCK-01, GATE-CARD-01,
GATE-PHYS-01, GATE-OCR-01, GATE-ASR-01, GATE-SURF-01, GATE-WORKER-01, GATE-FSIM-RECONV, GATE-CONFORMAL-01;
GATE-DEMO-06 (WP-38).
Depends on: WP-02, WP-37
Beads: BD-116…BD-119, BD-160, BD-176, BD-177, BD-218, BD-253, BD-290

## Script requirements

- Name `e2e:wp-20-m1`; deterministic seeds; synthetic persons only; no network.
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
- [ ] `e2e:wp-20-m1` passes on the pinned seeds
- [ ] Every covered bead's acceptance path and refusal codes are exercised
- [ ] Log is complete per the harness schema and the summary prints the replay command
