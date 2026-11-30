# CONTRACT — `xtask`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Repository-level build, governance, and verification tool implementing workspace scope checks
  (`check-allowlist`), layer-law checks (`check-layers`), nine-heading contract verification (`check-contracts`),
  banned/rider dependency enforcement (`check-deps`), runtime-type isolation (`check-cx`), toolchain pin verification
  (`check-toolchain`), close-reason linting (`close-reason-lint`), and `GATE-TOOLCHAIN-01` receipt recording
  (plan §29.8, §30.4, §30.6, §34.3).
- **Layer:** `T` (tooling; plan §30.5). May inspect or depend on any workspace crate; never a production dependency
  of any other crate. `#![forbid(unsafe_code)]`, std-only at BD-002.
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 workspace checks and unit tests; expanded by BD-007, BD-019, BD-020, BD-225, and the
  shared e2e harness bead `fdc-program-upi.1.2`).

## Owns and Does Not Own

- **Owns:** Workspace governance checks (`check-allowlist`, `check-layers`, `check-contracts`, `check-deps`,
  `check-cx`, `check-toolchain`, `check-workspace`, `close-reason-lint`, `toolchain-01`), future registry generation
  (BD-007), lift/stack/closure checks (BD-019/BD-020/BD-225), gate records, and the e2e test runner.
- **Does not own:** Runtime production services (`fdcare-runtime`), domain simulation/law kernels, sealed truth
  (`fdcare-sealer`), or user-facing CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Public Rust API (`xtask::workspace`, `xtask::registries`, `xtask::toml_lite`):** `CheckFailure` (`code`, `name`,
  `exit_code`, `fix`, `detail`), `WorkspaceSummary`, `ToolchainReceipt`, `check_allowlist`, `check_contracts`,
  `check_layers`, `check_deps`, `check_cx`, `check_toolchain`, `check_workspace`, `close_reason_lint`;
  `RegistryLintFinding`, `RegistryCheckReport`, `OwnersReport`, `GenerateReport`, `CompiledRegistries`,
  `check_registries`, `check_registry_owners`, `generate_registries`, `digest_registries`,
  `compile_active_registries`, `run_e2e_registries`.
- **Formats read/emitted:** App. H.1–H.17 `registries/*.toml` (`FMT-ALLOW-1`, `FMT-VERBS-1`, `FMT-RESACT-1`,
  `FMT-LIFT-1`, `FMT-ASK-1`), `.github/CODEOWNERS`, `rust-toolchain.toml`, `Cargo.toml`, `deny.toml`, `CONTRACT.md`,
  and JSONL step logs (`target/test-logs/toolchain-01.jsonl`, `target/test-logs/registries.jsonl`).
- **Determinism class:** Deterministic static verification and canonical BLAKE3 registry generation over repository
  bytes (identical inputs produce identical ordered findings and byte-identical generated registries; timing fields
  are isolated to execution logs).

## Invariants and Guards

- **INV-SCOPE-1:** Zero workspace members, `crates/*` directories, binary targets, or verbs outside the active
  `registries/allowlist.toml` row; main workspace crate count `<= 12` through M1.
- **INV-P7 / INV-CX-1 / INV-CX-4:** Rejects banned crates, unauthorized rider crates, and stray `Cx` imports outside
  `fdcare-runtime`.
- **Layer law (§30.5):** Enforces S0 zero-dependency rule, K DAG order (`claim -> law -> world -> gym/acct`), S1 on
  S0/K, E on lower layers, U on lower layers without B/T, B with zero reverse edges, T never a production dependency,
  and `ingest` linking only S0 `fdcare-core`.
- **Nine-heading rule (§30.6):** Every crate's `CONTRACT.md` must contain all nine required headings with non-empty
  bodies.

## Refusals with Exit and Fix

- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): non-runtime crate names a runtime `Cx` type; fix: `take KernelCtl`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): banned or unadmitted rider crate in any `Cargo.toml`, or any dep in
  S0 `fdcare-core`; fix: `its airlock row`.
- `FDCARE-REF-513` (`StackLockDrift`, exit 6): `rust-toolchain.toml` channel differs from `FD-RUST-00`; fix:
  `xtask stack drift`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): member, crate dir, or bin outside active allowlist or > 12 main crates;
  fix: `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): Cargo dependency or `use` edge violates §30.5 layer law; fix:
  `move the type down`.
- `FDCARE-REF-526` (`ContractIncomplete`, exit 8): `CONTRACT.md` missing or lacking any of the nine §30.6 headings;
  fix: `the named heading`.

## No-Claims

- Static workspace checks prove structural conformity to the allowlist, layer table, toolchain pin, and contract
  headings; they never claim runtime correctness, legal compliance, or security isolation (those require their
  dedicated behavioral and red-team gates).

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002 (std-only).
- **Lifts:** None.

## Verbs and Gates

- **Verbs:** Builder commands only (`cargo run -p xtask -- <subcommand>`), not user-facing `fdcare` verbs.
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SUB-01`.

## Split or Retirement Condition

- **Permanent repository tooling crate:** Never retired and never shipped as a runtime binary. Internal submodules
  expand per WP-02 / WP-05 / e2e harness beads without adding new tooling crates.
