# CONTRACT — `fdcare-cli`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Primary operator and agent command-line surface (`fdcare` binary), rendering deterministic robot
  envelopes (`FMT-ENV-1`), `robot-docs`, `capabilities`, `why <code>` (`refusal explain`), triage output, and refusal
  messages with actionable fix hints from the active milestone verb registry (plan §11.5, §28).
- **Layer:** `U` (plan §30.5). Depends on layers below (`fdcare-core`, `fdcare-runtime`); never depends on layer B
  (`fdcare-sealer`, `fdcare-authd`) or layer T (`xtask`); carries no direct authority path. `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 shell; BD-028 populates `why <code>` / `refusal explain <code>` and `robot-docs
  refusals|exit-codes`; BD-032 populates `doctor --component anchor`; BD-055 completes the remaining M0 CLI verbs and
  full envelope pipeline).

## Owns and Does Not Own

- **Owns:** `fdcare` binary, M0 refusal explanation (`why <code>`, alias `refusal explain <code>`), `robot-docs
  refusals|exit-codes` JSON output hooks, `doctor --component anchor` threat-T9 write-credential isolation check,
  `FMT-ENV-1` refusal envelope emission, and non-PII structured CLI dispatch tracing (`FDCARE_TRACE_LOG`).
- **Does not own:** Domain kernels (`fdcare-law`, `fdcare-world`, `fdcare-gym`), runtime internals (`fdcare-runtime`),
  sealed truth (`fdcare-sealer`), reserved human-act execution (`fdcare-authd`, M2), or MCP projection (`fdcare-mcp`,
  M2).

## Public Types and Formats with Versions and Determinism Class

- **Binary & M0 verbs (BD-028):**
  - `fdcare why <code> [--json]` / `fdcare refusal explain <code> [--json]`: queries `fdcare_core::refusal::RefusalCatalog`
    directly (no canned strings), emitting live registry metadata (`id`, `code`, `name`, `status`, `family`, `exit`,
    `owner`, `raising_guard`, `basis`, `recovery`, X6-gated `fix_cmd` + `planned_fix_cmd`, `fix_hint`, `stage_pair`,
    `superseded_by`, `example`, `docs`, `registry_digest`).
  - `fdcare robot-docs refusals [--json]` (`schema = "fdcare.robot_docs.refusals/1"`) and
    `fdcare robot-docs exit-codes [--json]` (`schema = "fdcare.robot_docs.exit_codes/1"`): deterministic JSON
    consumed by `GATE-REG-01` and BD-055.
  - `fdcare doctor --component anchor [--remote <url-or-path>] [--json]` (BD-032): verifies the threat-T9 precondition
    that the agent account has zero filesystem write permission and zero push credentials to the anchor remote;
    refuses with `FDCARE-REF-239` (exit `8`) on any write path or credential leak.
  - `FMT-ENV-1` (`v = "1.0"`) refusal envelope carrying all 21 §11.4 keys in order and all twelve constant-`false`
    §S12 no-claim flags (`Refusal::to_envelope_json`).
- **Determinism class:** `Exact` deterministic serialization for identical invocation outputs and envelope digests.

## Invariants and Guards

- **INV-P3 / ODR-02:** Real deployment lane (`--world real*` / `prod*`) is closed (`FDCARE-REF-325`, exit `7`); Sim,
  Replay, and Shadow only.
- **INV-P6 / §S12:** All twelve hard-false envelope flags (`execution_authorized`, `regulatory_compliance_claim`,
  `identity_verification_claim`, `custody_attestation_claim`, `disposition_authorization_claim`,
  `remains_release_claim`, `trust_funding_claim`, `care_fund_adequacy_claim`, `consumer_disclosure_claim`,
  `legal_requirement_statement`, `inventory_saleability_claim`, `financial_statement_claim`) remain constant `false`.
- **INV-P8:** Zero CLI verbs exist for reserved human acts; `prepare` verbs only assemble evidence packets.
- **INV-SCOPE-1:** Every CLI leaf (`why`, alias `refusal explain`, `robot-docs`, `doctor`) matches an active M0 row in
  `registries/verbs.toml`; unknown or post-M0 verbs refuse with `FDCARE-REF-524` (exit `8`).
- **Exit-code law (§S10):** Exits use `0`, `2`, `3`, `4`, `5`, `6`, `7`, `8`, or `9`; never exit `1`.

## Refusals with Exit and Fix

- `FDCARE-REF-239` (`WitnessInvalid`, exit 8): anchor doctor detected agent write permission or push credentials to
  the anchor remote (threat T9); fix: `re-anchor; the batch stays gate-ineligible`.
- `FDCARE-REF-346` (`Unknown verb, flag or id`, exit 2): unknown/malformed refusal code or invalid CLI arguments;
  fix: `edit-distance-1 non-mutating command` (prints up to 5 nearest valid codes from the registry).
- `FDCARE-REF-325` (`Real closed`, exit 7): command targets Real lane; fix: `fdcare world list`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempts reserved human act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): verb, topic, or bin above active milestone; fix:
  `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): upward/forbidden edge to layer B or T; fix: `move the type down`.

## No-Claims

- Emits all twelve §S12 hard-false flags as constant `false` in every envelope. Never presents model or software
  output as legal advice, compliance certification, identity verification, or custody attestation.
- Explaining a refusal code via `why <code>` never claims that the absence of a refusal makes a result decision-grade.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at M0 (uses std + workspace `fdcare-core` / `fdcare-runtime`).
- **Lifts:** None.

## Verbs and Gates

- **Verbs (M0 active in `registries/verbs.toml`):** `why` (alias `refusal explain`), `robot-docs` (`refusals`,
  `exit-codes`), `doctor` (`--component anchor`). Remaining M0 verbs unlock in BD-055 / BD-060.
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-REG-01` (`e2e:why`,
  `target/test-logs/why.jsonl`), `GATE-ANCHOR-01` (`e2e:anchor`, `target/test-logs/anchor.jsonl`), `GATE-PARITY-DC-01`,
  `GATE-ENV-DC-01`, `GATE-AGENT-01-DC`.

## Split or Retirement Condition

- **Permanent CLI crate:** Never retired. At M2 unlock, `fdcare-cli` adds the `fdcared` daemon binary (second bin on
  M2 allowlist) while `fdcare-mcp` launches as a separate satellite workspace (`closures/mcp`).
