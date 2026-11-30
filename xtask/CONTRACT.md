# CONTRACT — `xtask`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Repository-level build, governance, registry, stack-lock, closure, lift, and e2e verification tool
  implementing workspace scope checks (`check-allowlist`), per-module layer-law and seal call-site checks
  (`check-layers`, `check-seals`), nine-heading crate and boundary-module contract verification with refusal-citation
  cross-checking (`check-contracts`), banned/rider dependency enforcement (`check-deps`), runtime-type isolation
  (`check-cx`), per-closure `cargo metadata` & lock verification (`check-closure`), `GATE-LIFT-01` origin-archive /
  P-9 receipt / provenance / golden verification (`check-lifts`), `FMT-STACK-1` lock parsing, drift
  detection, and `GATE-PIN-BUMP` dry runs (`stack drift|show|pin-bump-dry-run`), toolchain pin verification
  (`check-toolchain`), App. H.1 registry lints/generator (`registries`, `check-registry-owners`), the deterministic
  `LabRuntime` harness runner (`lab-run`), the shared deterministic e2e harness (`e2e`), close-reason linting
  (`close-reason-lint`), and `GATE-TOOLCHAIN-01` receipt recording (plan §17.4, §29.1, §29.4–§29.9, §30.4–§30.9,
  §34.3, §41.1).
- **Layer:** `T` (tooling; plan §30.5). May inspect or depend on any workspace crate; never a production dependency
  of any other crate. `#![forbid(unsafe_code)]`; depends only on S0 `fdcare-core` (zero external crates).
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 workspace checks, BD-007 registries, `fdc-program-upi.1.2` shared e2e harness and frozen
  v1 JSONL test-log schema, BD-019 `xtask::scope` / `check-allowlist|layers|seals|contracts` / `e2e:scope-checks` /
  `GATE-SCOPE-01` / `GATE-LAYER-01` / `GATE-CONTRACT-01`, BD-020 stack lock / `stack drift` / `check-cx|closure` /
  `GATE-SUB-01` / `GATE-PIN-BUMP`, BD-022 `check-lifts` / `e2e:lift-check` / `GATE-LIFT-01`, BD-013 `lab-run` /
  `e2e:lab-run`; expanded by BD-225).

## Owns and Does Not Own

- **Owns:** Workspace governance checks (`check-allowlist`, `check-layers`, `check-seals`, `check-contracts`,
  `check-deps`, `check-cx`, `check-closure`, `check-lifts`, `check-toolchain`, `check-workspace`, `close-reason-lint`,
  `toolchain-01`), `FMT-STACK-1` lock parsing/canonical serialization/drift checks/pin-bump dry runs
  (`stack drift|show|pin-bump-dry-run`), App. H.1 registry checks and deterministic generator (`registries`,
  `check-registry-owners`), `registries/seals.toml` (`FMT-SEALS-1`) call-site enforcement, the `lab-run` command
  invoking the never-shipped `fdcare-lab` binary (`e2e:lab-run`), the shared `xtask e2e` harness and frozen
  `FMT-E2E-LOG-1` (`schema_version = 1`) JSONL test-log schema, future crossing/airlock checks (BD-225), and gate
  records (`GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SUB-01`, `GATE-PIN-BUMP`, `GATE-LIFT-01`).
- **Does not own:** Runtime production services (`fdcare-runtime`), domain simulation/law kernels, sealed truth
  (`fdcare-sealer`), or user-facing CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Public Rust API (`xtask::workspace`, `xtask::scope`, `xtask::registries`, `xtask::stack`, `xtask::lifts`, `xtask::lab`, `xtask::e2e`, `xtask::toml_lite`):**
  - `scope` (`xtask/src/scope.rs`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, BD-019): `ClosureId`,
    `CrateName`, `BinName`, `MilestoneAllowlist`, `AtlasCrateRow`, `SplitModuleSpec`, `ParsedAllowlist`,
    `AllowlistCheckReport`, `Layer`, `ModuleId`, `ModuleEdge`, `ModuleGraph`, `GraphViolation`, `ViolationKind`,
    `SealRow`, `SealsCheckReport`, `LayerCheckReport`, `ContractCheckReport`, `ScopeGateReceipt`, `crate_layer`,
    `canonical_crate_name`, `module_direct_edge_allowed`, `module_reachable_pair_allowed`, `check_module_graph`,
    `brute_force_reachability_oracle`, `parse_allowlist_file`, `check_allowlist_full`, `parse_seals_file`,
    `check_seals`, `check_layers_full`, `check_contracts_full`, `execute_check_allowlist_subcommand`,
    `execute_check_layers_subcommand`, `execute_check_seals_subcommand`, `execute_check_contracts_subcommand`,
    `run_planted_allowlist`, `run_planted_layers`, `run_planted_seals`, `run_planted_contracts`.
  - `workspace`: `CheckFailure` (`code`, `name`, `exit_code`, `fix`, `detail`), `WorkspaceSummary`, `ToolchainReceipt`,
    `check_allowlist`, `check_contracts`, `check_layers`, `check_deps`, `check_cx`, `check_toolchain`,
    `check_workspace`, `close_reason_lint`.
  - `registries`: `RegistryLintFinding`, `RegistryCheckReport`, `OwnersReport`, `GenerateReport`, `CompiledRegistries`,
    `check_registries`, `check_registry_owners`, `generate_registries`, `digest_registries`,
    `compile_active_registries`, `run_e2e_registries`.
  - `stack` (`xtask/src/stack.rs`, `FMT-STACK-1`, BD-020): `Posture`, `RowStatus`, `StackMeta`, `StackRow`,
    `StackLock` (`parse`, `to_canonical_toml`, `canonical_digest`, `row`, `row_mut`), `StackFailure`,
    `StackTraceEvent`, `StackDriftReport`, `CxCheckReport`, `MetadataClosureReport`, `ClosureCheckReport`,
    `PinBumpDryRunPlan`, `PinBumpDryRunReport`, `validate_row_pin_policy`, `check_stack_drift`, `check_cx_strict`,
    `check_metadata_json`, `check_cargo_lock_closure`, `check_manifests_and_ci`, `check_ci_script_for_all_features`,
    `check_closure`, `compute_ingest_closure_digest`, `execute_pin_bump_dry_run`, `run_repo_pin_bump_dry_run`,
    `run_planted_stack_drift`, `run_planted_stray_cx`, `run_stack_cli`, `execute_stack_subcommand`,
    `execute_check_closure_subcommand`, `execute_check_cx_subcommand`.
  - `lifts` (`xtask/src/lifts.rs`, `GATE-LIFT-01`, BD-022): `LiftFailure`, `LiftOriginReceipt`, `ReceiptFileEntry`,
    `ReceiptGoldenEntry`, `LiftCheckReport`, `LiftCheckOptions`, `git_blob_sha1_hex`, `sha1_hex`,
    `parse_origin_receipt`, `split_e028_provenance_header`, `check_lifts`, `run_planted_lift_check`,
    `execute_check_lifts_subcommand`.
  - `lab` (`xtask/src/lab.rs`, BD-013): `LAB_BIN_NAME`, `FED_ORACLE_NAMES`, `VALID_SUITES`, `lab_run_usage`,
    `resolve_or_build_fdcare_lab_bin`, `execute_lab_run_subcommand` (invokes never-shipped `fdcare-lab` from
    `fdcare-runtime` without linking `fdcare-runtime` into `xtask`, preserving `INV-CX-1`).
  - `e2e` (`xtask/src/e2e/{log,script,run,mod}.rs`, `fdcare-cli`-independent): `Step`, `Expect`, `Script`, `PathPat`,
    `RefusalCode`, `Bytes`, `JsonPtr`, `JsonValue`, `StepResult`, `AssertionResult`, `FailedAssertionRef`,
    `StepRecord`, `SummaryRecord`, `IndexRecord`, `LogRecord`, `RunOptions`, `RunOutcome`, `AllRunOutcome`,
    `ReplayOutcome`, `HarnessError`, `UnknownScriptError`, `ScriptViolation`, `registered_scripts`, `find_script`,
    `run_script`, `run_named`, `run_all`, `replay_named`, `run_e2e_cli`, `zero_timing_fields`, `compute_log_digest`,
    `schema_v1_digest`, `store_cas_object`, `verify_cas_object`.
- **Frozen e2e JSONL test-log schema (`FMT-E2E-LOG-1`, `schema_version = 1`; never edited in place — bump version to evolve):**
  - Pinned canonical schema descriptor: `xtask/tests/goldens/e2e_log_schema_v1.json`; pinned BLAKE3 digest:
    `7b28cdabdeae3d703dae1865541cd3799d83fd7905f64122911c1a8969f67044` (`xtask/tests/goldens/e2e_log_schema_v1.digest`).
  - `step` record (`record: "step"`): `schema_version` (`1`), `ts` (RFC 3339 UTC; zeroed to `"1970-01-01T00:00:00Z"`),
    `step_index` (monotonic 0-based `usize`), `test` (`"e2e:<name>"`), `step`, `command` (`Vec<String>` argv only, never
    a shell string), `world_id` (explicit synthetic Sim id), `seed` (`u64`), `envelope_digest` (64-char BLAKE3 hex),
    `exit_code` (`i32`), optional `refusal_code` and `refusal_fix` (when present; missing `refusal_fix` on a refusal
    fails the step), `duration_ms` (`u64`; zeroed to `0`), `evidence_paths` (relative paths & `cas:blake3:<hex64>`
    digests; any payload `> 4096` bytes is spilled to `target/test-logs/cas/blake3/<aa>/<hex64>`), `assertions`
    (`[{expect, observed, ok}]`), `result` (`"pass" | "fail"`).
  - `summary` record (`record: "summary"`): `schema_version` (`1`), `test`, `world_id`, `seed`, `steps`, `passed`,
    `failed`, `failed_assertions` (`[{step_index, step, expect, observed}]`), `log_digest` (BLAKE3 over timing-zeroed
    step JSONL lines), `replay_command` (argv-only `["xtask", "e2e", "<name>", "--world", "<world_id>", "--seed", "<seed>"]`).
  - `index` record (`record: "index"`, written to `target/test-logs/INDEX.jsonl` by `xtask e2e --all`):
    `schema_version` (`1`), `name`, `test`, `world_id`, `seed`, `steps`, `passed`, `failed`, `log_path`, `log_digest`.
- **Formats read/emitted:** `franken-stack.lock` (`FMT-STACK-1`), App. H.1–H.17 `registries/*.toml` (`FMT-ALLOW-1`,
  `FMT-VERBS-1`, `FMT-RESACT-1`, `FMT-LIFT-1`, `FMT-ASK-1`), `FMT-E2E-LOG-1` (`target/test-logs/<name>.jsonl`,
  `target/test-logs/INDEX.jsonl`), `gate_records/GATE-{SUB-01,PIN-BUMP}.toml`, `.github/CODEOWNERS`,
  `rust-toolchain.toml`, `Cargo.toml`, `Cargo.lock`, `deny.toml`, `CONTRACT.md`.
- **Determinism class:** Deterministic static verification, canonical BLAKE3 registry generation, and timing-zeroed
  byte-identical e2e logs (`ts` and `duration_ms` are the sole non-deterministic fields; re-runs with the same
  `(world_id, seed)` yield byte-identical logs after `zero_timing_fields` and identical `summary.log_digest`).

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
- **E2E harness isolation & determinism (§41.1, INV-P3, INV-P10):** argv-only execution (shell executables and
  shell-string commands rejected before spawn); network denied at spawn time (OS sandbox + proxy scrub + pre-spawn
  guard; socket attempts fail the run with `FDCARE-REF-522`); synthetic Sim worlds only (Real refused with
  `FDCARE-REF-325`, PII refused with `FDCARE-REF-212`); sealed truth never read by tests (asks sealer for scores only;
  direct read or canary leak fails with `FDCARE-REF-601`); payloads `> 4 KiB` stored in CAS and logged by digest only;
  fail-closed step evaluation collects all remaining steps, prints the log path, and exits nonzero.

## Refusals with Exit and Fix

- `FDCARE-REF-212` (`PiiInSharedFixture`, exit 7): personal data detected in registry row, world id, argv, stdin, or
  step output; fix: `replace the value with a synthetic id; personal data never enter a fixture`.
- `FDCARE-REF-325` (`RealClosed`, exit 7): e2e script targets a Real/production world; fix: `use a synthetic Sim world id`.
- `FDCARE-REF-346` (`UnknownScript`, exit 2): `xtask e2e <name>` names an unregistered script; fix lists every
  registered script name.
- `FDCARE-REF-510` (`RuntimeIdNotUnique`, exit 8): main closure resolves `!= 1` `asupersync` package id or a
  version/checksum mismatch against `FD-AS-00`, or ingest closure resolves `> 1` `asupersync` id; fix:
  `drop or airlock it`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): non-runtime crate names `asupersync::{Cx,Scope,Budget,Outcome}`, or
  any crate names `franken_kernel::Cx|Budget`, `fs_exec::Cx`, or `fsqlite::Cx`; fix: `take KernelCtl`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): banned or unadmitted rider crate in any `Cargo.toml` (including
  `[dev-dependencies]`), forbidden `asupersync` feature (`sqlite`, `kafka`, `benchmark-adapters`, `proc-macros`,
  `test-internals`), `--all-features` in a CI script, `#![feature(...)]` (P-5), or any dep in S0 `fdcare-core`; fix:
  `its airlock row`.
- `FDCARE-REF-513` (`StackLockDrift`, exit 6): `franken-stack.lock` parse/P-1/P-9 violation (e.g. short git commit id),
  checksum, toolchain channel, lift blob id, data digest, or airlock/oracle binary digest drift, or `GATE-PIN-BUMP`
  budget/coupling failure; fix: `xtask stack drift`.
- `FDCARE-REF-522` (`LaneCapabilityDenied`, exit 7): e2e step attempts network access or invokes a network client/URL;
  fix: `remove network access; e2e harness runs offline with network denied`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): member, crate dir, or bin outside active allowlist or > 12 main crates;
  fix: `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): Cargo dependency or `use` edge violates §30.5 layer law; fix:
  `move the type down`.
- `FDCARE-REF-526` (`ContractIncomplete`, exit 8): `CONTRACT.md` missing/incomplete, H.1 registry lint violation,
  shell-string argv, or e2e log schema/golden violation; fix: names the offending heading, rule, or argv constraint.
- `FDCARE-REF-527` (`LiftDrift`, exit 8): lifted file edited in place (differs from archived origin blob or BLAKE3),
  missing/corrupted origin archive or P-9 source-availability receipt, stale golden vector, or excluded `fs_obs` /
  `fs_surrogate` reference in L-04; fix: `a new lift row or analogue`.
- `FDCARE-REF-601` (`TruthAccessDenied`, exit 7): e2e step attempts direct sealed-truth access or leaks sealed truth
  canary; fix: `ask the sealer for scores; e2e tests never read sealed truth directly`.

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
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-SUB-01`,
  `GATE-PIN-BUMP`, `GATE-LIFT-01`.

## Split or Retirement Condition

- **Permanent repository tooling crate:** Never retired and never shipped as a runtime binary. Internal submodules
  expand per WP-02 / WP-05 / e2e harness beads without adding new tooling crates.
