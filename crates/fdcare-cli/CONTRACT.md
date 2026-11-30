# CONTRACT — `fdcare-cli`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Primary operator and agent command-line surface (`fdcare` binary), rendering deterministic robot
  envelopes (`FMT-ENV-1`), `robot-docs`, `capabilities`, triage output, and refusal messages with actionable fix
  hints from the active milestone verb registry (plan §28).
- **Layer:** `U` (plan §30.5). Depends on layers below (`fdcare-core`, `fdcare-runtime`); never depends on layer B
  (`fdcare-sealer`, `fdcare-authd`) or layer T (`xtask`); carries no direct authority path. `#![forbid(unsafe_code)]`.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 empty bin shell with zero verbs; BD-055 populates the M0 CLI surface and envelope).

## Owns and Does Not Own

- **Owns:** `fdcare` binary, `verbs` (generated from `registries/verbs.toml`), `envelope` (`FMT-ENV-1`), `robot_docs`,
  `triage` (spine §S9).
- **Does not own:** Domain kernels (`fdcare-law`, `fdcare-world`, `fdcare-gym`), runtime internals (`fdcare-runtime`),
  sealed truth (`fdcare-sealer`), reserved human-act execution (`fdcare-authd`, M2), or MCP projection (`fdcare-mcp`,
  M2).

## Public Types and Formats with Versions and Determinism Class

- **Shell state (BD-002):** Empty `fdcare` binary entry point only; zero verbs registered.
- **Planned formats:** `FMT-ENV-1` JSON envelope carrying the twelve constant-false §S12 flags, structured refusal
  code + fix command, `BatchStream` + `StreamSummary`, and fenced untrusted text.
- **Determinism class:** Deterministic serialization for identical invocation outputs and envelope digests.

## Invariants and Guards

- **INV-P3 / ODR-02:** Real deployment lane is closed (`FDCARE-REF-325`); Sim and Shadow only.
- **INV-P6 / §S12:** All twelve hard-false envelope flags (`execution_authorized`, `regulatory_compliance_claim`,
  `identity_verification_claim`, `custody_attestation_claim`, `disposition_authorization_claim`,
  `remains_release_claim`, `trust_funding_claim`, `care_fund_adequacy_claim`, `consumer_disclosure_claim`,
  `legal_requirement_statement`, `inventory_saleability_claim`, `financial_statement_claim`) remain constant `false`.
- **INV-P8:** Zero CLI verbs exist for reserved human acts; `prepare` verbs only assemble evidence packets.
- **INV-SCOPE-1:** Every CLI leaf matches a row in `registries/verbs.toml` at or below the active milestone ceiling.
- **Exit-code law (§S10):** Exits use 0, 2, 3, 4, 5, 6, 7, 8, or 9; never exit 1.

## Refusals with Exit and Fix

- `FDCARE-REF-325` (`Real closed`, exit 7): command targets Real lane; fix: `fdcare world list`.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempts reserved human act; fix:
  `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): verb or bin above active milestone; fix:
  `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): upward/forbidden edge to layer B or T; fix: `move the type down`.

## No-Claims

- Emits all twelve §S12 hard-false flags as constant `false` in every envelope. Never presents model or software
  output as legal advice, compliance certification, identity verification, or custody attestation.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002.
- **Lifts:** None.

## Verbs and Gates

- **Verbs:** None in BD-002 shell (`fdcare` bin is on the M0 allowlist; M0 verbs unlock in BD-055 / BD-060).
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-PARITY-DC-01`,
  `GATE-ENV-DC-01`, `GATE-AGENT-01-DC`.

## Split or Retirement Condition

- **Permanent CLI crate:** Never retired. At M2 unlock, `fdcare-cli` adds the `fdcared` daemon binary (second bin on
  M2 allowlist) while `fdcare-mcp` launches as a separate satellite workspace (`closures/mcp`).
