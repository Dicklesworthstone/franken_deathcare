# AGENTS.md — franken_deathcare

Read this file, `README.md`, and the machine-wide rules in `/Users/jemanuel/projects/AGENTS.md` before doing
anything. Those machine-wide rules (no deletion, no destructive git, signal only your own processes, never touch
Agent Mail's server, cass or `/private/tmp/claude-501`, big scratch on `$BUILD_SSD`) apply here in full.

## What this repository is

FrankenDeathcare: a bottom-up simulation, national digital twin and agent gym for US and Canadian deathcare, in
Rust, on asupersync and the franken suite. The plan is final; **implementation starts at milestone M0.**

- **Source of truth for work: the beads** (`br`, prefix `fdc`). Every plan bead (`BD-nnn: …`) is self-contained:
  deliverable, done-when, verbatim gate/refusal/invariant definitions, crate home, tests, what NOT to do. Read the
  bead with `br show <id> --json`; open the plan only for a section the bead cites and you need more of.
- The plan of record `COMPREHENSIVE_PLAN_FOR_FRANKEN_DEATHCARE.md` is **generated** from `planning/plan_parts/`.
  Never edit it by hand.
- Code goes in the Cargo workspace at the repository root (created by BD-002): ten M0 main crates plus the ingest
  closure and `xtask`, toolchain `nightly-2026-08-31` (`rust-toolchain.toml`), `fdcare-core` also on stable 1.100.
  The crate layer law (§30.5) and the ≤ 12-main-crate rule are hard.

## Hard program rules (never weaken)

- Reserved acts (custody acceptance, identity verification, authorizing-agent consent, release to retort or grave,
  release of cremated remains, trust money movement, price-list publication, legally required consumer disclosures)
  are unrepresentable as agent actions.
- Consumer-facing bytes come only from the template/price kernel. No per-family price discrimination, no grief
  targeting, no voice cloning.
- Real deployment is closed: Sim and Shadow only (refusal 325).
- Custody-harm margin is 0.
- A crate, verb, bin or capability is usable only when its allowlist row admits it (readiness is not admission).

## Git & branch discipline (NO WORKTREES EVER)

- **Never create or use git worktrees (`git worktree add`) in this repository for any reason.** All agents work
  directly in `/Users/jemanuel/projects/franken_deathcare` on the single canonical `main` branch.
- **Always commit and push on `main`, never on feature branches or detached HEADs.** Keep `master` mirrored to
  `main` (`git branch -f master main` and `git push origin main master`) so local and remote `main` and `master`
  always point to the exact same canonical commit.
- Never run destructive git commands (`git reset --hard`, `git checkout --`, `git clean -fd`, `git push --force`)
  or mix `git reset origin/main` over a dirty working tree. Coordinate file edits cleanly via narrow Agent Mail
  file reservations and explicit `git add <your files>`.

## CI, builds & releases (NO GITHUB ACTIONS EVER — ONLY `/dsr`)

- **We NEVER use GitHub Actions (`.github/workflows/`, `gh actions`, or hosted GitHub runners) for CI, testing,
  verification, automation, releases, or ANYTHING ELSE in this repository.** Never add, enable, depend on, or
  recommend GitHub Actions workflows.
- **We ONLY ever use `/dsr` (Doodlestein Self-Releaser)** for release/self-hosted pipeline infrastructure,
  alongside local `xtask` verification and `rch` build offloading to owner-controlled workers. (Note: under ODR-07
  no external release occurs through M4, and all verification stays on owner-controlled workers via `rch` / `xtask` / `dsr`.)

## How to work (code-first)

1. **Register with Agent Mail** (project key `/Users/jemanuel/projects/franken_deathcare`) and read your inbox.
   Coordinate in the thread named by the bead id (`fdc-…`). If Agent Mail fails, retry once, then continue without
   it; never restart or repair the server.
2. **Claim** one ready bead: `br ready --json`, then
   `br update <id> --status in_progress --assignee <YourAgentMailName>`. Never take a bead someone else holds.
   Do not claim `[H]` beads: a human performs those; you may only prepare their inputs.
3. **Reserve** the files you will edit (Agent Mail `file_reservation_paths`), narrowly.
4. **Write real code and real tests in the same bead.** Unit tests for every public function, invariant and refusal
   path the bead names; e2e steps through the shared harness logging JSONL to `target/test-logs/<name>.jsonl`.
5. **Builds go through rch only** (the cargo shim does this automatically; never call cargo by absolute path, never
   bypass the shim). The build host is heavily loaded: while writing a bead, do **not** run `cargo build`,
   `cargo test` or workspace-wide checks. When the bead is written, run **once** for each crate you touched:
   `cargo clippy -p <crate> --all-targets -- -D warnings` and `cargo test -p <crate>`, and fix what they
   report. (Most early hand-offs failed tests that clippy cannot catch.) Batch verification re-runs both centrally.
6. **Hand off for verification:** add the label `batch-pending`
   (`br update <id> --add-label batch-pending`), and add a comment (`br comments add <id> "..."`) listing the files
   changed, the tests written (names) and the result of your `cargo check`. Then take the next bead.
7. **Commit your own files only**: `git add <your files>` (never `git add -A`/`.`), run `ubs <your files>` and fix
   findings, then `git commit -m "<bead id>: <what changed>"`. Do not push; the orchestrator pushes.
8. **Never close a bead yourself.** The orchestrator closes only after batch verification passes, citing the run.
   If verification fails, the bead comes back to you with the failure; fix it in the same bead.

## Honest credit (the orchestrator checks every tick)

- No placeholders in place of an implementation: no `todo!()`, `unimplemented!()`, stub returns, fake data, mocks
  standing in for the real path, or "for now" shortcuts. If you cannot finish, say exactly what is missing in the
  bead comment and leave the label off.
- Never weaken, skip, or delete a test, assertion, gate or checker to get green. Never make a fixture stand in for a
  live result.
- A refusal or guard path alone does not deliver a positive capability.
- No process artifacts: no status reports, progress ledgers, dashboards, certificates or meta-documents. The
  deliverable is code and tests; the bead comment is the report.
- Report honestly. Claimed work that is not in the diff is the worst failure.

Use these skills on your own code (read `~/.claude/skills/<name>/SKILL.md`): `mock-code-finder`,
`deadlock-finder-and-fixer`, `multi-pass-bug-hunting`, `ubs-workflow`.

## Quick reference

```bash
br ready --json                         # unblocked work
br show <id> --json                     # the full bead
br update <id> --status in_progress --assignee <Name>
br update <id> --add-label batch-pending
br comments add <id> "files: …; tests: …; cargo check -p <crate>: ok"
bv --robot-next                         # graph-aware pick (never run bare `bv`)
cargo check -p <crate> --all-targets    # the one per-bead gate (offloaded by rch)
ubs <files>                             # before every commit
```
