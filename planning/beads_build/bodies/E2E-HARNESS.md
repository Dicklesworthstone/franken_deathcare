# Shared e2e harness and JSONL test-log schema

Every `e2e:<name>` acceptance test in this program is a scripted run of the `fdcare` binary against a sealed Sim world that writes a JSONL log to `target/test-logs/<name>.jsonl` (plan §41.1). This bead builds the one harness all of them use, so logs are uniform, diffable and sufficient to diagnose a failure without re-running.

## Log record (one JSON object per step)

- `ts` (RFC 3339, monotonic step index), `test`, `step`, `command` (argv, never a shell string), `world_id`, `seed`, `envelope_digest` (the robot envelope of the command), `exit_code`, `refusal_code` and `refusal_fix` when present, `duration_ms`, `evidence_paths` (gate records, CAS digests), `expect` and `observed` for each assertion, `result` (pass/fail).
- A final `summary` record: counts, failed assertions, the replay command.

## Behaviour

- Deterministic: seeds and world ids are explicit; a re-run with the same inputs gives byte-identical logs except timing fields.
- No network; no real persons (synthetic only); sealed truth is never read by the test (it asks the sealer for scores only).
- Fails closed: an unexpected exit code or a missing evidence path fails the step and prints the log path.
- `xtask e2e <name>` runs one script; `xtask e2e --all` runs every registered script and writes an index.

## Tests

- `unit:xtask::e2e` for the log schema (serde round trip, schema digest pinned).
- `e2e:harness-selftest`: a passing, a failing and a refusing scripted command, with the expected log.

## Design notes

Home: xtask (e2e subcommand) and a small test-support module; log schema is a frozen format from M0 (versioned, never edited in place).

## Hard rules (program-wide; see the program epic)

- Reserved acts (custody acceptance, identity verification, authorizing-agent consent, release to retort or grave, release of cremated remains, trust money movement, price-list publication, legally required consumer disclosures) are unrepresentable as agent actions; HumanActs are minted only by fdcare-authd (Shadow/Real) or the sealer's HumanActModel (Sim). Never add an agent path that performs one (ADR-PROG-01, INV-P8).
- Consumer-facing bytes come only from the template/price kernel; LLM text goes to staff only (ADR-PROG-05, ADJ-10). No per-family price discrimination, no grief targeting, no voice cloning.
- Real deployment is closed in this plan (INV-P3, ODR-02): Sim and Shadow only. Sim/Replay/Shadow receipts never satisfy a Real release guard.
- Custody-harm margin is 0 (ODR-03): a promotion may not raise any custody-harm channel's hazard.
- Rider-licensed suite code (asupersync, franken_accounting, FrankenSim, fsqlite, fastmcp, frankenscipy, franken_mining) is not built, run or tested by agents until the licensor's permission record exists (OPEN-LIC-1a, BD-001; refusal 521). Agents may draft.
- ≤ 12 main crates through M1; a crate, verb, bin or capability is usable only when its allowlist row, gate record and owner-ratified exit record admit it (GATE-SCOPE-01; readiness is not admission).
- Never delete files or run destructive git/filesystem commands; cargo builds go through the rch offload; big scratch on $BUILD_SSD, never /tmp.

---
## Design
Home: xtask (e2e subcommand) and a small test-support module; log schema is a frozen format from M0 (versioned, never edited in place).

## Acceptance
- [ ] `unit:xtask::e2e` passes
- [ ] `e2e:harness-selftest` passes and its log matches the pinned golden
- [ ] CONTRACT.md documents the schema
