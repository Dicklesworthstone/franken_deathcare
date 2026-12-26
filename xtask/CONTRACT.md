# CONTRACT — `xtask`

## Purpose, Layer, Closure and Unlock

- **Purpose:** Repository-level build, governance, registry, stack-lock, closure, lift, and e2e verification tool
  implementing workspace scope checks (`check-allowlist`), per-module layer-law and seal call-site checks
  (`check-layers`, `check-seals`), nine-heading crate and boundary-module contract verification with refusal-citation
  cross-checking (`check-contracts`), banned/rider dependency enforcement (`check-deps`), runtime-type isolation
  (`check-cx`), per-closure `cargo metadata` & lock verification (`check-closure`), `GATE-LIFT-01` origin-archive /
  P-9 receipt / provenance / golden verification (`check-lifts`), `FMT-STACK-1` lock parsing, drift
  detection, and `GATE-PIN-BUMP` dry runs (`stack drift|show|pin-bump-dry-run`), toolchain pin verification
  (`check-toolchain`), App. H.1 registry lints/generator (`registries`, `check-registry-owners`, which also refuses anything in `.github/workflows`), the deterministic
  `LabRuntime` harness runner (`lab-run`), the shared deterministic e2e harness (`e2e`), close-reason linting
  (`close-reason-lint`), and `GATE-TOOLCHAIN-01` receipt recording (plan §17.4, §29.1, §29.4–§29.9, §30.4–§30.9,
  §34.3, §41.1).
- **Layer:** `T` (tooling; plan §30.5). May inspect or depend on any workspace crate; never a production dependency
  of any other crate. `#![forbid(unsafe_code)]`; links only std-only workspace crates (`fdcare-core`, `fdcare-claim`,
  `fdcare-world`, `fdcare-ledger`; zero external crates, zero `asupersync`, never `fdcare-sealer` which runs
  out-of-process per `INV-P1`).
- **Closure:** `main`.
- **Unlock:** `M0` (BD-002 workspace checks, BD-007 registries, `fdc-program-upi.1.2` shared e2e harness and frozen
  v1 JSONL test-log schema, BD-019 `xtask::scope` / `check-allowlist|layers|seals|contracts` / `e2e:scope-checks` /
  `GATE-SCOPE-01` / `GATE-LAYER-01` / `GATE-CONTRACT-01`, BD-020 stack lock / `stack drift` / `check-cx|closure` /
  `GATE-SUB-01` / `GATE-PIN-BUMP`, BD-021 `xtask::features` / `check-features` / `e2e:check-features` /
  `GATE-AS-RUN-01` feature-parity clause, BD-022 `check-lifts` / `e2e:lift-check` / `GATE-LIFT-01`, BD-024
  `xtask::asks` / `asks` / `e2e:asks` (`FMT-ASK-1`, `ADR-UA-01`, `INV-UA-1`), BD-013 `lab-run` / `e2e:lab-run`,
  `fdc-program-upi.1.80` `xtask::wp02` / `wp02-m0` / `e2e:wp-02-m0`,
  `fdc-program-upi.1.82` `xtask::wp04` / `wp04-m0` / `e2e:wp-04-m0`,
  `fdc-program-upi.1.83` `xtask::wp05` / `wp05-m0` / `e2e:wp-05-m0`, `fdc-program-upi.1.84` `xtask::wp06` /
  `wp06-m0` / `e2e:wp-06-m0`, `fdc-program-upi.1.91` `xtask::wp13` /
  `wp13-m0` / `e2e:wp-13-m0`, `fdc-program-upi.1.92` `xtask::wp14` / `wp14-m0` /
  `e2e:wp-14-m0`, `fdc-program-upi.1.94` `xtask::wp37` / `wp37-m0` / `e2e:wp-37-m0`, BD-009 `e2e:snapshot-day1` & `FMT-VINTAGE-1`/`FMT-CROSS-1` freeze, BD-036 `xtask::firewall` /
  `verify-firewall` / `e2e:firewall-arm-a`, BD-223 `verify-firewall --matrix arm-b|arm-c|arm-d` /
  `e2e:firewall-arms-bcd`, BD-037 `xtask::tape_faults` / `tape-faults` / `e2e:tape-faults`;
  expanded by BD-225).

## Owns and Does Not Own

- **Owns:** Workspace governance checks (`check-allowlist`, `check-layers`, `check-seals`, `check-contracts`,
  `check-deps`, `check-cx`, `check-closure`, `check-features`, `check-lifts`, `check-toolchain`, `check-workspace`,
  `close-reason-lint`, `toolchain-01`), `FMT-STACK-1` lock parsing/canonical serialization/drift checks/pin-bump dry
  runs (`stack drift|show|pin-bump-dry-run`), App. H.1 registry checks and deterministic generator (`registries`,
  `check-registry-owners`), `FMT-ASK-1` upstream-ask register checks, `--needed-by` filtering, and planted defect
  harnesses (`asks`, `e2e:asks`), `registries/seals.toml` (`FMT-SEALS-1`) call-site enforcement, the `lab-run` command
  invoking the never-shipped `fdcare-lab` binary (`e2e:lab-run`), the composed WP-04 M0 driver (`wp04-m0`,
  `e2e:wp-04-m0`), the composed WP-05 M0 driver (`wp05-m0`,
  `e2e:wp-05-m0`), the composed WP-02 M0 driver (`wp02-m0`, `e2e:wp-02-m0`), the composed WP-06 M0 driver (`wp06-m0`, `e2e:wp-06-m0`), the composed WP-11 M0 driver (`wp11-m0`, `e2e:wp-11-m0`), the composed WP-13 M0 driver (`wp13-m0`, `e2e:wp-13-m0`), the composed WP-14 M0 driver (`wp14-m0`, `e2e:wp-14-m0`), the composed WP-37 M0 driver (`wp37-m0`, `e2e:wp-37-m0`), the composed WP-38 M0 driver (`wp38-m0`, `e2e:wp-38-m0`), `m0-reads-law-fixture` (`e2e:m0-reads-law`, BD-308), `skeleton-m0-fixture` (`e2e:skeleton-m0`, BD-226), `wonder-lane-fixture` (`e2e:wonder-lane`, BD-038), agent-prepared fail-closed `[H]` validators/harnesses (`check-day1-manifest` for BD-003, `check-pool-read` for BD-017, `sealer-redteam-prep` for BD-053), `e2e:scope-status` (BD-060: drives the `fdcare scope status`, `crate contract` and `stack show` read verbs), `sealer-lanes-fixture` (`e2e:sealer-episode-lanes`, fdc-program-upi.1.179: the sealer's Real-lane classifier refuses each Real form `325` through `fdcare-sealer decedent-gen` while Sim selectors generate, and a real `fdcare-sealer serve` refuses a same-account `fdcare-sealer episode` probe `618` at the peer check before any lane is classified; single-account evidence only; every step records the role, the sealer command without its temporary paths, the sealer binary's BLAKE3 and an inputs digest, and keeps the sealer's reply as its evidence file), `world-binding-fixture` (`e2e:world-binding`, BD-057: drives `fdcare world list|open|show` through `345`, `308`, `325`, `524`, catalog drift, and the `329` Replay/Shadow execute guard), `forecast-register-fixture` (`e2e:forecast-register`, BD-061: seeds a Sim forecast/tape partition via `fdcare-lab --forecast-register-seed` and drives `fdcare forecast register|score|ledger`, `tape show|status`, and `key show` through idempotent registration, `221`, `222`, `228`, `226`, stale exit `4`/`234`, and sealed key `246`), `statcan-stale-fixture` (`e2e:statcan-stale`, BD-039: drives StatCan `13-10-0768` across day-45 `Live`, day-46 `Stale` exit `4`, `234` scoring refusal, stale registration rendering, and new-release recovery to `Live`), `check-owner-m0` (`audit:owner-m0`, BD-018: verifies `planning/audits/owner-m0-2026-11-29.md` OPEN rulings, authority/date, `ODR-07` empty distribution targets, closed Real/reserved scope, and three planted negatives), the BD-307 custody read fixture (`m0-reads-custody-fixture`, `e2e:m0-reads-custody`: seeds the §15.2 `S0` registers through `fdcare-lab --m0-reads-custody-seed`, runs the real `GATE-CUSTODY-00` checker over `S0`/`S1`/`S2`, drives `fdcare case show`, `ops snapshot` and `ops capacity show`, cross-checks the snapshot against an in-memory fold, and screens every offered verb against `verbs.toml` and `reserved_acts.toml`), the GATE-DATA-01 arm A runner (`verify-firewall`, `e2e:firewall-arm-a`, BD-036) and arms B, C, D runners (`verify-firewall --matrix arm-b|arm-c|arm-d`, `e2e:firewall-arms-bcd`, BD-223), the shared `xtask e2e` harness and frozen `FMT-E2E-LOG-1` (`schema_version = 1`) JSONL test-log
  schema, the airlock row audit (`check-airlock`, `audit:ingest-airlock`, `registries/airlocks.toml`, BD-225: `airlock` module and `ResourceBudget` supervisor; future crossing checks), and gate records (`GATE-SCOPE-01`, `GATE-LAYER-01`,
  `GATE-CONTRACT-01`, `GATE-SUB-01`, `GATE-PIN-BUMP`, `GATE-LIFT-01`, `GATE-AS-RUN-01` feature-parity clause).
- **Does not own:** Runtime production services (`fdcare-runtime`), domain simulation/law kernels, sealed truth
  (`fdcare-sealer`), or user-facing CLI verbs (`fdcare-cli`).

## Public Types and Formats with Versions and Determinism Class

- **Public Rust API (`xtask::workspace`, `xtask::evidence`, `xtask::scope`, `xtask::registries`, `xtask::stack`, `xtask::features`, `xtask::formats`, `xtask::lifts`, `xtask::asks`, `xtask::lab`, `xtask::world_binding`, `xtask::owner_m0`, `xtask::wp02`, `xtask::wp03`, `xtask::wp04`, `xtask::wp05`, `xtask::wp06`, `xtask::wp13`, `xtask::wp14`, `xtask::wp37`, `xtask::e2e`, `xtask::toml_lite`):**
  - `scope` (`xtask/src/scope.rs`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, BD-019): `ClosureId`,
    `CrateName`, `BinName`, `MilestoneAllowlist`, `AtlasCrateRow`, `SplitModuleSpec`, `ParsedAllowlist`,
    `AllowlistCheckReport`, `Layer`, `ModuleId`, `ModuleEdge`, `ModuleGraph`, `GraphViolation`, `ViolationKind`,
    `SealRow`, `SealsCheckReport`, `LayerCheckReport`, `ContractCheckReport`, `ScopeGateReceipt`, `crate_layer`,
    `canonical_crate_name`, `module_direct_edge_allowed`, `module_reachable_pair_allowed`, `check_module_graph`,
    `brute_force_reachability_oracle`, `parse_allowlist_file`, `check_allowlist_full`, `parse_seals_file`,
    `check_seals`, `check_layers_full`, `check_contracts_full`, `execute_check_allowlist_subcommand`,
    `execute_check_layers_subcommand`, `execute_check_seals_subcommand`, `execute_check_contracts_subcommand`,
    `run_planted_allowlist`, `run_planted_layers`, `run_planted_seals`, `run_planted_contracts`.
  - `scope::admission` (`xtask/src/scope/admission.rs`, `GATE-SCOPE-01`, BD-064, `prepare-exit`): `check-allowlist`
    accepts a milestone after M0 only with an exit record of every earlier one. The record is
    `/etc/fdcare/exits/<milestone>.toml` (`/private/etc` on macOS), which root alone may write, as may every directory
    above it, and which this process cannot open for writing. Its one `[exit]` table names the ended milestone and its
    immediate successor, the decision `ratified`, owner, lead and date, both allowlist rows and
    `evidence/<milestone>.toml` by BLAKE3, and an empty list of open Sev-0 stops. Anything missing or changed refuses
    `524`, exit 8. `check_allowlist_full` is the structural half and admits nothing. `prepare-exit` prints a record
    marked `prepared`, which admits nothing either, and only while the bundle verifies with no criterion open.
    No-claim: on a machine where an agent can act as root, the record proves nothing.
  - `scope::transition` (`xtask/src/scope/transition.rs`, `admission-fixture`, `e2e:m0-admission-transition`): both
    registries, two M1 crates and the bundle rewritten together in a sandbox, refused by the real runner; then the
    same tree with a sandbox record, which only this fixture reads, and one refusal per altered part.
  - `evidence` (`xtask/src/evidence.rs`, `FMT-EVIDBUNDLE-1` v1 frozen with N-1 reader, `audit:evidence-bundle-m0`,
    BD-227; BitwisePortable text): `Bundle`, `BundleFile`, `ScriptRun`, `ClaimEntry`, `Req`, `CLAIM_RULES`,
    `Violation`, `Report`, `CriterionSummary`, `parse_m0_plan`, `build`, `render`, `verify`, `validate_payload`,
    `golden_vectors`, `golden_toml`, `execute_evidence_subcommand`; files `evidence/M0.toml` (the filed bundle) and
    `goldens/formats/FMT-EVIDBUNDLE-1.golden.toml`.
  - `workspace`: `CheckFailure` (`code`, `name`, `exit_code`, `fix`, `detail`), `WorkspaceSummary`, `ToolchainReceipt`,
    `select_stable_s0_channel`, `resolve_stable_s0_channel`, `run_toolchain_01`, `run_toolchain_01_with_jobs`,
    `execute_toolchain_01_subcommand`, `check_allowlist`, `check_contracts`, `check_layers`, `check_deps`, `check_cx`,
    `check_toolchain`, `check_workspace`, `close_reason_lint`.
  - `registries`: `RegistryLintFinding`, `RegistryCheckReport`, `OwnersReport`, `GenerateReport`, `CompiledRegistries`,
    `LaneSinkGoldenSnapshot`, `check_registries`, `check_registry_owners`, `generate_registries`, `digest_registries`,
    `compile_active_registries`, `lint_lane_sink_matrix_docs`, `render_lane_sink_matrix_golden_toml`,
    `verify_lane_sink_matrix_golden`, `run_e2e_registries`.
  - `stack` (`xtask/src/stack.rs`, `FMT-STACK-1`, `FMT-CLOSURE-1`, BD-020, BD-225): `Posture`, `RowStatus`, `StackMeta`, `StackRow`,
    `StackLock` (`parse`, `to_canonical_toml`, `canonical_digest`, `row`, `row_mut`), `ClosureWireVersion`,
    `SiblingTreeDigest`, `RetrievalReceipt`, `RebuildAttestation`, `ClosureReceiptError`, `ClosureReceipt`
    (`validate`, `verify_rebuild_output`, `to_canonical_toml`, `canonical_digest`, `decode_canonical`,
    `decode_with_compat`), `ClosureReceiptVerification`, `verify_closure_receipt_file`, `FMT_CLOSURE_1_SCHEMA`,
    `FMT_CLOSURE_1_FORMAT`, `FMT_CLOSURE_0_SCHEMA`, `FMT_CLOSURE_0_FORMAT`, `FMT_CLOSURE_1_DOMAIN`,
    `FMT_CLOSURE_1_SCHEMA_SIGNATURE`, `StackFailure`,
    `StackTraceEvent`, `StackDriftReport`, `CxCheckReport`, `MetadataClosureReport`, `ClosureCheckReport`,
    `PinBumpDryRunPlan`, `PinBumpDryRunReport`, `validate_row_pin_policy`, `check_stack_drift`, `check_cx_strict`,
    `check_metadata_json`, `check_cargo_lock_closure`, `check_manifests_and_ci`, `check_ci_script_for_all_features`,
    `check_closure`, `compute_ingest_closure_digest`, `execute_pin_bump_dry_run`, `run_repo_pin_bump_dry_run`,
    `run_planted_stack_drift`, `run_planted_stray_cx`, `run_stack_cli`, `execute_stack_subcommand`,
    `execute_check_closure_subcommand`, `execute_check_cx_subcommand`.
  - `features` (`xtask/src/features.rs`, `GATE-AS-RUN-01` feature-parity clause, `e2e:check-features`, BD-021):
    `FEATURE_PARITY_RECEIPT_SCHEMA`, `PLANTED_FEATURE_CASES`, `BuildProfile`, `DepKind`, `MetadataDep`,
    `MetadataTarget`, `MetadataPackage`, `MetadataFeatureGraph`, `ProfileFeatureSet`, `ProfileFeatureDiff`,
    `FeatureParityFailure`, `FeatureTraceEvent`, `FeatureParityReceipt`, `FeatureCheckContext`,
    `compute_feature_set_digest`, `expected_adr_sub_02_features`, `parse_cargo_metadata_json`,
    `resolve_asupersync_features_for_profile`, `evaluate_feature_parity`, `check_features`,
    `run_planted_feature_check`, `execute_check_features_subcommand`,
    `execute_check_features_subcommand_in_sandbox` (resolves the real `cargo metadata` feature graph across
    production `fdcare`, lab harness `fdcare-lab`, and `cargo test` for all workspace members; asserts all three
    resolved `asupersync` feature sets equal exactly `slim-runtime-profile + process` with `default-features = false`,
    zero forbidden features, isolated `closures/ingest`, and zero `--all-features` in scripts/CI; emits a
    deterministic BLAKE3 receipt or `FDCARE-REF-512` exit `8` with per-profile diffs).
  - `envelopes` (`xtask/src/envelopes.rs`, `GATE-ENV-DC-01`, `e2e:check-envelopes`, BD-054):
    `ENVELOPE_GOLDENS_RELDIR`, `FMT_ENV_1_FREEZE_FILES`, `NEGATIVE_ENVELOPE_CASES`, `EnvelopesCheckReport`,
    `expected_negative_code_and_exit`, `check_envelopes`, `run_negative_envelope_case`,
    `execute_check_envelopes_subcommand`, `execute_check_envelopes_subcommand_in_sandbox` (validates 100% of `active`
    M0 verb rows in `registries/verbs.toml` against `FMT-ENV-1` / `INV-ENV-1..4`, verifies BD-034 freeze vectors and
    N−1 `"0.9"` reader digests against `registries/formats.toml`, exercises `R3-M22` streams / 81-pair exit precedence
    / >32 KiB `ProtectedContinuation` paging and bounded `fuzz:fmt-env-1`). Both `check-envelopes` and
    `freeze-formats` check the same 60 reviewed active names, seven freeze files and three additional scenarios.
    The required digest covers 67 files. The full registry digest for the envelope manifest covers 70.
    Both hash sorted filename and lowercase BLAKE3 pairs with the original v1 domain and LF framing.
    Both derive the S0 `ops snapshot` anchor from the ordered register and journal heads and check the
    journal version. A stale nested reference fails with 235 even after resealing and updating all pins.
    Missing, duplicate, unclassified or symlinked inputs fail with 526, digest drift with 235 (exit 8).
    The harness retains the nine original negative checks and exercises inventory defects on isolated copies.
    Refusal examples demonstrate wire coverage only. The ledger anchor proposal remains unavailable to agents.
  - `parity` (`xtask/src/parity.rs`, `GATE-PARITY-DC-01`, `e2e:cli-parity`, BD-055):
    `PARITY_GOLDENS_RELDIR`, `DEFAULT_PARITY_LOG_RELPATH`, `ROBOT_DOCS_TOPICS`, `NEG_PARITY_CASES`,
    `ParityFinding`, `GateParityReport`, `check_gate_parity_dc_01`, `emit_parity_goldens`,
    `execute_check_parity_subcommand`, `execute_check_parity_subcommand_with_bin` (enforces zero drift across
    `registries/verbs.toml`, `fdcare-cli/src/main.rs` CLI leaves (an id in a live `dispatch_active_verb` arm pattern;
    a commented-out arm, an arm answering `None` or an id passed to a call is not a leaf), live `fdcare` completions/help/12 `robot-docs`
    topics, and `mcp_projection.json` with zero `fdcare-mcp` crate at M0, plus 7 isolated negative checks; also
    extends `refusals` with `fix_cmd`-vs-`verbs.toml` validation and `fix-cmd-not-in-verbs`).
    The JSON check verifies each topic's FMT-ENV-1 certificate and active actions, compares the
    schema index with every active verb, and follows the emitted refusal continuations. It checks
    ordered rows, recovery metadata, tombstones and digests against the loaded catalog. The report
    includes `refusal_pages_checked` and `active_refusals_checked`.
  - `lifts` (`xtask/src/lifts.rs`, `GATE-LIFT-01`, BD-022): `LiftFailure`, `LiftOriginReceipt`, `ReceiptFileEntry`,
    `ReceiptGoldenEntry`, `LiftCheckReport`, `LiftCheckOptions`, `git_blob_sha1_hex`, `sha1_hex`,
    `parse_origin_receipt`, `split_e028_provenance_header`, `check_lifts`, `run_planted_lift_check`,
    `execute_check_lifts_subcommand`.
  - `asks` (`xtask/src/asks.rs`, `FMT-ASK-1`, `ADR-UA-01`, `INV-UA-1`, BD-024): `UPSTREAM_ASKS_RELPATH`,
    `KNOWN_TARGET_REPOS`, `VALID_PRIORITIES`, `REQUIRED_SEED_IDS`, `PLANTED_DEFECT_KINDS`, `NeededBy`,
    `AskCitation`, `AskRow`, `AskFinding`, `AskTraceEvent`, `AsksCheckReport`, `AsksListReport`,
    `is_unexpanded_multi_id`, `is_valid_ask_id`, `is_concrete_fallback`, `is_valid_bead_ref`,
    `proposes_sibling_edit`, `extract_ask_id_refs`, `filter_asks_needed_by`, `parse_asks_file`, `parse_asks_str`,
    `check_asks`, `list_asks`, `run_planted_asks_check`, `execute_asks_subcommand`, `asks_usage`.
  - `lab` (`xtask/src/lab.rs`, BD-013): `LAB_BIN_NAME`, `FED_ORACLE_NAMES`, `VALID_SUITES`, `lab_run_usage`,
    `lab_subbuild_target_dir`, `resolve_or_build_fdcare_lab_bin`, `execute_lab_run_subcommand` (invokes never-shipped
    `fdcare-lab` from `fdcare-runtime` without linking `fdcare-runtime` into `xtask`, preserving `INV-CX-1`, using a
    disjoint sub-build target dir so nested builds never deadlock on the outer `CARGO_TARGET_DIR` `.cargo-lock`).
    For automatic lab and sealer selection, Cargo checks the dependency graph before the first dependent
    step. Only the requested binary's single reported executable in that sub-build directory qualifies.
    An offline build failure in a network-denied run stops the read with exit 5. Older files in the
    target directory cannot satisfy it. The harness passes the selected path into the sealed child as
    `FDCARE_LAB_BIN` or `FDCARE_SEALER_BIN`. Explicit prebuilt selections remain supported.
    For M0 read fixtures, the parent checks for phases that seed or advance the store, render
    with the lab, or exercise recovery. It resolves the lab once per dependent script, offline
    only, and rejects symlinks and incorrectly named selections before logging any step.
    A standalone read of an existing partition requires no lab. A restart run resolves the lab
    afresh, so a previous run's path or lookup failure cannot carry over.
    For `e2e:m0-verb-behavior`, the parent also prepares the writers used by nested scenarios.
    It applies the same offline lab checks as the read fixtures and resolves `fdcare-ingest`
    for `public-reproduce` before starting the driver. The sealed scenarios receive both
    selected paths alongside the CLI. Missing tools fail before the first scenario runs.
  - `wp03` (`xtask/src/wp03.rs`, `fdc-program-upi.1.81`, `e2e:wp-03-m0`): `WP03_LIFTS_HANDOFF_RELPATH`,
    `WP03_STAGED_REPO_RELPATH`, `WP03_ASKS_HANDOFF_RELPATH`, `FD_FSIM_LIFT_RECEIPT_RELPATH`,
    `LIFTS_REGISTRY_RELPATH`, `LOCAL_ONLY_REPLICA_SKIP_REASON`, `cached_fdcare_bin`, `wp03_usage`,
    `execute_wp03_subcommand`, `execute_wp03_subcommand_in_sandbox`, `extract_lift_id_refs` (composes BD-022
    `GATE-LIFT-01` & P-9 receipt with honest skipped local-only replica leg -> BD-024 `FMT-ASK-1` cross-references ->
    compiled `fdcare why 527/513` + `527`/`513`/`526`/`524`/`325` refusals).
  - `wp02` (`xtask/src/wp02.rs`, `fdc-program-upi.1.80`, `e2e:wp-02-m0`): `WP02_DEFAULT_WORLD_ID`,
    `WP02_DEFAULT_SEED`, `wp02_usage`, `execute_wp02_subcommand`, `execute_wp02_subcommand_in_sandbox` (composes
    BD-002 workspace members, `FD-RUST-00` toolchain files & `rustc`, `check-deps` -> BD-019 `GATE-SCOPE-01`/
    `GATE-LAYER-01`/`GATE-CONTRACT-01` -> BD-020 `stack drift`, `GATE-SUB-01` (ingest binary not built),
    `GATE-PIN-BUMP` dry run -> BD-060 compiled `fdcare scope status`/`stack show`/`crate contract` against the tree's
    digests -> BD-225 ingest airlock row shape & recomputed closure digest (host-bound binary digest not compared) +
    `510`-`515`/`524`-`526` checks on sandbox copies whose pristine state passes first & `524`/`325` probes).
  - `wp04` (`xtask/src/wp04.rs`, `fdc-program-upi.1.82`, `e2e:wp-04-m0`): `resolve_or_build_fdcare_lab_bin_for_wp04`,
    `execute_wp04_subcommand`, `execute_wp04_subcommand_in_sandbox` (composes BD-011 single-`Cx`/`KernelCtl` -> BD-021
    `check-features` -> BD-023 `GATE-AS-SEC-01` -> BD-013 `fdcare-lab` 12 fed oracles -> BD-014 `a1` -> BD-015 `a2` ->
    BD-016 unified single-`Cx` composed flow + cross-component & per-refusal negatives `510`/`511`/`512`/`513`/`518`/
    `519`/`235`/`340`/`325`).
  - `wp05` (`xtask/src/wp05.rs`, `fdc-program-upi.1.83`, `e2e:wp-05-m0`): `FLAGS_FALSE_GOLDEN_RELPATH`,
    `WP05_REGISTRIES_BUNDLE_RELPATH`, `WP05_STAGED_REPO_RELPATH`, `WP05_STAGED_REGISTRIES_RELPATH`,
    `WP05_REFUSALS_HANDOFF_RELPATH`, `WP05_LIVE_ENVELOPE_RELPATH`, `WP05_NOCLAIM_HANDOFF_RELPATH`,
    `wp05_usage`, `execute_wp05_subcommand`, `execute_wp05_subcommand_in_sandbox` (composes BD-007 registries
    checks/digests/compilation -> BD-028 `GATE-REG-01` & compiled `fdcare` `why`/`robot-docs` -> BD-029
    `NoClaimLexicon` & `golden:flags-false` + `G-ENV-1` flag verification over live `fdcare` envelopes).
  - `wp06` (`xtask/src/wp06.rs`, `fdc-program-upi.1.84`, `e2e:wp-06-m0`): `WP06_DEFAULT_WORLD_ID`,
    `WP06_DEFAULT_SEED`, `cached_fdcare_bin`, `wp06_usage`, `execute_wp06_subcommand`,
    `execute_wp06_subcommand_in_sandbox` (composes BD-305 `ids`/`count` -> BD-025 `Qty`/`i128` money &
    `GATE-UNIT-01` -> BD-030 constants/MMWR -> BD-026 `DcInstant`/clocks/`GATE-TIME-01` -> BD-027 claim algebra &
    L-05 goldens/`GATE-CLAIM-01` + live `fdcare why 101/498` + all 36 refusal codes & `524`/`325` hard-rule probes).
    The `255` probe records the `xtask` role and compares the checkout's `fdcare-core/src/count.rs`
    with the source compiled into the harness. Its v1 JSONL assertions bind both inputs by BLAKE3
    (the two little-endian u64 bounds and the complete publisher-support wire cell), both refusals and
    the General round-trip. A missing or changed count source fails the step. Child processes use
    the selected checkout with the parent's `CARGO_MANIFEST_DIR` removed. This check covers the count
    module alone and grants no ingest admission.
    The `491` probe passes one Sim claim through G-UU with the isolated GB-32
    registry, removes only the registry and checks 491/7 and its fix. It also
    checks a missing term. The log binds source and registry digests and records
    the claim ID and both outcomes in `wp06/uu-491.json`.
  - `e2e:forecast-register` also checks gym triage after live Sim registration. The
    historical clock must give an unavailable forecast source with `248`. At the
    cutoff from the registration receipt, triage must offer both unresolved scores.
    Following its `forecast due` link one second later must reproduce the original
    clock, ledger heads and two IDs, excluding the resolved historical forecast.
    One second past the cutoff, `forecast lanes` must report three registrations and
    two due. The scenario follows both lane links a second later. Their certified
    answers must match the original time, world, heads and complete ledger and due
    selections. Fresh reads with the same rows at the later time fail that comparison.
    Within each store the full lane reply must repeat byte for byte. Across stores
    the shared log compares the full lane data, observation time and linked counts.
    The CLI traces must show separately timed live registrations.
  - `e2e:register-operation-retry` runs the Sim-only filesystem probe through the separate
    `fdcare-lab` process. Seed 190 fixes two operation identities. The harness checks a single
    decision and trust event for the retry, 5,000 before and after it, 10,000 after the second
    occurrence, 5,000 at the original cut, and conflict 231 with exit 6 on changed terms.
    `register-retry/result.json` records the verified heads, fix, role and source digests.
    `target/test-logs/register-operation-retry.jsonl` uses the shared timing-only replay comparison.
  - `e2e:register-restart-m0` (seed 185) predicts the case, custody, space, contract and trust
    results before opening either store. Its independent calculation counts payments through
    the credit instant. It checks each distribution against total signed income left and
    the income available when that distribution takes effect. A backdated draw must leave
    each later draw funded at its own instant. The comparison includes the effective times,
    kinds and amounts of all trust postings, preserving arrival order at equal instants.
    The script records its observations at hours 4, 8 and 25.
    The WP-13 filesystem and a separate `fdcare-lab`
    process commit identical inputs under the same Sim partition identity. Six single-event
    defects must refuse without changing a file or the control case. The test compares
    every authenticated head and the complete projections. An omitted interment and a stale
    trustee summary must fail comparison. Recovery and a lost reply must converge to the same
    bytes and historical receipt. Compiled operator reads verify deadlines, the continuing
    hold on `C-1-3`, zero reserved actions, live ledger verification and exact replay.
    `wp13/restart/<phase>.json` binds the role, candidate source digest, public seed and input
    identities. `target/test-logs/register-restart-m0.jsonl` must replay with only timing normalized.
    The fixture has no authority to perform an act or establish the M1 proof.
  - `wp13` (`xtask/src/wp13.rs`, `fdc-program-upi.1.91`, `e2e:wp-13-m0`): `WP13_DEFAULT_WORLD_ID`,
    `WP13_DEFAULT_SEED`, `cached_fdcare_bin`, `wp13_usage`, `execute_wp13_subcommand`,
    `execute_wp13_subcommand_in_sandbox` (composes BD-049 five-cell register persistence & bounded
    `proptest:registers-append-only` -> BD-050 two-leg custody transitions, `GATE-CUSTODY-00`, `KA-DC-8`,
    `CUSTODY_HARM_MARGIN == 0`, BD-026 `LegalClock`, and BD-008 `AuthzEngine` + cross-component negatives
    `342`/`114`/`109`/`108`/`332` and all BD-049/BD-050 refusals).
    The BD-050 Sim step submits a Receive one microsecond before Give to both the signed
    ledger and the on-disk register batch. Both must refuse with `126` (exit 3). The anchor
    must remain unchanged. A valid retry with the same operation ID must replay the receiving
    holder, location and exactly one matching case receipt. This exercise performs no human act.
    BD-050 also reuses both intake identities and the transfer in a separate on-disk
    Sim history. It reopens every prefix, interleaves earlier evidence on the second
    unit, rejects a backdated move (120) and Give (126) despite a later record time,
    then retries the same operation ID at the receipt instant. Fresh replay must match
    the complete projection and independently expected holder, location, identity,
    occupancy and time. The tamper step checks the version 3 digest alongside v1 and v2.
    The `performed-contract-maturity` step challenges a paid-up shortcut and two providers
    with the same local case number. It checks the unchanged anchor after every refusal,
    retries the payment and match together, and checks four cuts through settlement.
    Reopening cannot authorize a disputed act, match or fulfilment. A cold retry at the
    exact end of the dispute settles once, retaining the original receipts on resubmission.
    It distinguishes the performed, effective and registered times in `wp13/maturity.json`.
    The `effective-space-rights` step rejects an early sale, a sale during impairment,
    a premature interment and an early trust credit without disturbing a valid sibling.
    A single corrected operation pairs both units, occupies the two slots and credits
    principal. It compares the reopened cuts with a direct canonical fold and records
    effective and registered times in `wp13/space-calendar.json`.
    The same step opens a care account with 41,200,000 minor units. A sale
    at tick 21 cannot fund a credit at 20 even with another active right.
    The operation retries with that sale at 19 and posts 1,250. Another
    750 follows under the effective right. The step compares both folds,
    prior and final cuts, cold receipts, refusal 140, conflict 231 and all
    persisted files with an independent clean store. The evidence binds
    the funding source revision, both sale inputs, credit and final anchor.
    Before running the command the harness reconstructs the two sales,
    the credit and the alternate trustee from the public scenario and
    effective seed. It checks each payload digest and the catalog's
    recovery hint for 140 against the report. The log names both register
    and funding sources alongside `wp13/space-calendar.json`.
    The `neg-refusal-142` step reopens the persisted care account and requires
    exactly the committed 100,000 of principal and 2,500 of income. A
    distribution far past the income refuses 142, as does each of the three
    debit kinds one unit past it. A distribution of exactly the income is then
    accepted in memory, after which no kind may draw one more unit. The step
    writes nothing; the balance stays 100,000.
    The `aggregate-contract-cohort` step rejects an unapproved cohort in a mixed
    space and contract operation (175, exit 7). It checks the original heads,
    event counts, right and stored bytes, then retries the same operation ID.
    Cold projections and every file must match a clean control. The public
    results in `wp13/cohort.json` identify both accepted aggregate series.
    The `holding-recovery-cli` step runs `fdcare-lab` out of process against two fresh Sim
    partitions, then verifies the compiled `case show` and `ops snapshot` envelopes.
    It checks the exact recovery times, custody digest, occupancy, the independent
    full-cooler hold and the missed deadline. Only the late case appears on the custody
    board and in the live breach source. Both `triage` and `next` must link to the case.
    The partition bytes must match before and after all reads.
    The public summary in `wp13/holding.json` identifies the two scenarios as
    `sim-input`. Its `revision` is the BLAKE3 of the world register implementation.
    The step also checks the custody rules and the lab seed source. It compares
    all three files on disk with the compiled expectations and records their
    relative paths alongside the summary. The partitions stay private.
    Both signed and on-disk paths refuse a Give with a zero-length window (126,
    exit 3) before any Receive. The corrected handoff reuses the operation ID.
    The signed ledger must have no receipt while the Give is pending or after an
    early Receive is rejected. On settlement it must return the signed Receive digest.
    The transfer trial requires distinct Give and Receive IDs after reopening the
    register. A single ID on both legs or reuse of the first receipt in the next
    handoff must refuse 126 without changing the journal, occupancy or case link.
    Correcting the ID permits the same operation to commit. A retransmission on
    a new store handle must return its original receipt without advancing a head.
    The same Sim store then records two distinct stage-2 checks at the same instant
    followed by a conflicting reader observation. The reopened ledger must refuse
    release with 121 and exit 3 before any discrepancy is named. Reusing the second
    confirmation at a later time to clear the conflict must also refuse with 121 and
    exit 3. Every file stays unchanged after both refusals. A fresh check and release
    under the refused operation ID must succeed together. Cold replay at the two
    recorded anchors must recover two occupied bays before release and one afterwards.
    The 120 trial compares one signed unit with the two refrigerated units in the
    reopened register. The 121 trial attempts to receive the second unit with the
    first unit's tag. Correcting the physical receipt keeps the identity hold (129).
    The 108, 109, 114, 120, 121, 122, 126, 127, 342, 750 and 754 trials check the original intake time against
    both reopened units. The 108 trial uses the verified custody head in the replay
    anchor. The simulated observation must refuse before availability and pass at
    the availability instant. The 122 trial starts ambient exposure one hour after intake.
    A signed handoff from the reopened intake enters the same ambient bay at the same
    instant as the register move. Signed release and lineage consumption must refuse
    before receipt and report the same terminal time on retry at the deadline.
    Release at 30 hours of exposure and one microsecond past 24 hours must refuse
    without mutation. A retry at exactly 24 hours must reach the bound recipient.
    The 124 step reopens the second unit and checks release without a stage-2 scan.
    After recording the scan in the replay projection, it checks that release and
    interment one microsecond earlier both refuse without mutation. A release to
    the bound recipient at the exact scan instant must then succeed.
    In a separate replay with room for both children, division must refuse
    without a scan and one microsecond before it. At the scan instant the
    parent is consumed and two unverified children retain their own tags and
    destinations. In each of the twelve append-only trials a split alone
    and a split followed by its scan must both leave the ledger unchanged.
    The same operation with the scan first must commit both records.
    The 128 step rejects an objection resolution one microsecond before opening and a
    release one microsecond before effective resolution. It checks that the same unit
    can be released at the resolution instant after the resolution is recorded.
    The 129 step forks the reopened projection to test an identity mismatch on the target
    and on a sibling. Both must leave the projection unchanged on refusal, reject a release
    dated within the closed hold and release the original unit after the corresponding
    simulated closure. Neither trial writes the ledger.
    The 752 step reopens two distinct decedents' units. Reunion and direct lineage links
    in both directions must refuse without mutation. A returned part of the second decedent
    must link to that decedent alone on retry with the same lineage event ID.
    Replaying that edge with a different ID must preserve all units and edges
    and change both the custody and combined projection digests.
    The 753 step checks both a direct release to the wrong recipient and a transformation
    that would replace that recipient. It retries the same process with an omitted destination,
    requires the original constraint and a fresh scan, then checks wrong and correct release
    on the new unit. Refusals must preserve the entire reopened projection.
    The 754 step rejects a self-loop, an identity scan (124) and a transformation
    (754) one microsecond before intake. It retries at intake with the same lineage
    event ID and requires a fresh, timely scan on the output.
    BD-050 checks the verified replay anchor, both versions of the projection digest,
    the two distinct units, their cases, initial custody and common intake time before
    transfer. Missing unit or contract identifiers refuse with 248. An inconsistent
    time, case binding or digest refuses with 235. The 342 trial compares the reopened
    state to both post-transfer digests when the terminal handoff is present and
    requires identical full projections and cell heads before and after the trial.
    The original Give and Receive evidence must decode from the signed handoff,
    verify as a pair and match the case receipt before any 342 trial. After all
    22 refusals the unchanged Receive leg must reproduce the recorded holder and bay.
  - `e2e:web-demo-scope` builds a fresh owner-local site offline with Bun. The
    packaged Sim company and CLI must agree on bay counts, refusals and the
    original 72-record replay after a reset. The harness hashes the company
    and CLI modules before execution and checks both identities in the log.
    Two original company binaries and three later builds with a separate
    care opening retain their respective historical replay digests. New
    builds must bind the opening amount and time to the actual establishment
    and every journal entry to the store partition. The on-site county data and engine
    must preserve zero and fractional expected calls in Kalawao and McPherson
    and size Bristol and pooled Rankin at the continuous peak between weekly
    samples. This estimates stationary blocking at that load in a private
    scenario. The packaged wait calculator must reproduce the 47, 48 and
    49 hour wall readings and the 47 hour 30 minute reading when the
    deadline lands in a skipped hour. A skipped or repeated Central start
    without an offset must yield calendar refusal 109. The January 22 tract calculation
    must reproduce the independent control and equal its network cut. The
    separate block-group totals come from the published study. Source revision,
    input digests and observed results go to `web-demo-scope.json` in the Sim
    sandbox and `target/test-logs/web-demo-scope.jsonl` in the shared harness.
    A local Chrome check of the controls runs with `bun src/verify-scope-browser.ts`
    from `web` using the build's `OUT_DIR` and the owner's `CHROME` executable.
    Both checks leave distribution closed.
  - `e2e:web-vintage-replay` runs the local browser engine on the retained
    national revision table. The Sim step checks the two input digests,
    source revision, issue and event weeks, three matched percentage errors,
    exclusions and all slider positions against independent sums and issue
    cutoffs. Bun runs offline. The test writes `web-vintage-replay.json` and
    the shared harness emits `target/test-logs/web-vintage-replay.jsonl`.
    The retrospective comparison grants no demand gate or licence credit.
  - `e2e:owner-distribution` checks the original M0 rulings, empty distribution registry and
    reviewed site entry points. The native and web checks reject target rows misplaced in
    the H.1 metadata header. The offline refusal step checks three such variants in memory
    and verifies the original registry is unchanged. Each step names every input
    to the distribution revision. The release path requires 259 without loading
    any binary. The private build step compares all four modules served by the
    offline preview handler with their hashes taken before execution. Its CLI
    must count the same 72 records as the practice company and reproduce the
    writer-specific replay output required by `web-demo-scope`. The verifier
    regenerates all six data downloads from the checkout, compares every byte, checks the
    tract network digest, and rejects a changed copy of each JSON file under a fresh name.
    The standalone
    `bun run verify:owner` verifies the loopback listener. Neither checks a live service.
  - `e2e:owner-verification` invokes `check-airlock --measure --alt-target --verify-control`
    on the Linux build worker. Two fresh targets must produce identical ingest binaries.
    The first writes the control crossing under the active budget. The second verifies the
    manifest and all four stored blobs offline, then must refuse a different producer with
    `514` (exit 8). The source fingerprint must remain unchanged. This measures a candidate
    without granting admission, changing pins, executing an operator test or publishing.
  - `wp14` (`xtask/src/wp14.rs`, `fdc-program-upi.1.92`, `e2e:wp-14-m0`): `SEALER_BIN_NAME`,
    `DecodedSyntheticDecedent`, `decode_syndec_batch`, `resolve_or_build_fdcare_sealer_bin`,
    `execute_wp14_subcommand`, `execute_wp14_subcommand_in_sandbox` (composes out-of-process `fdcare-sealer`
    `decedent-gen`, `fdcare-world::ops`, `fdcare-world::authz`, and real on-disk `fdcare-ledger` cold replay).
    The ops receipt checks the simultaneous KA-DC-28 control and two delayed large-job proposals.
    The second job clears at minute 300 or 301. The respective starts of 60 and 91 preserve
    the last warm minute and use 45 therms instead of 66. The second schedule finishes at 481
    instead of 540. `wp14/ops-gate-01.json` records both timings, fuel, hold and preheat inputs,
    the proposal role and scheduler source digest through the shared replay harness.
  - `wp37` (`xtask/src/wp37.rs`, `fdc-program-upi.1.94`, `e2e:wp-37-m0`): `WP37_DEFAULT_WORLD_ID`,
    `WP37_DEFAULT_SEED`, `wp37_usage`, `execute_wp37_subcommand`, `execute_wp37_subcommand_in_sandbox` (composes
    BD-221 `GATE-DOCSCHEMA-01` generated plan regions vs their sources -> BD-227 M0 `FMT-EVIDBUNDLE-1` bundle
    rebuilt, claim map checked, laid out & verified offline in the sandbox -> compiled `fdcare verify` + docschema
    hand-edit/source-edit negatives & `235`/`232`/`490` bundle negatives on sandbox copies whose pristine state
    passes first, restamped claim map, `524`/`325` probes).
  - `wp11` (`xtask/src/wp11.rs`, `fdc-program-upi.1.89`, `e2e:wp-11-m0`), `wp38` (`xtask/src/wp38.rs`,
    `fdc-program-upi.1.95`, `e2e:wp-38-m0`), `m0_reads_law` (`xtask/src/m0_reads_law.rs`, BD-308,
    `e2e:m0-reads-law`), `skeleton_m0` (`xtask/src/skeleton_m0.rs`, BD-226, `e2e:skeleton-m0`), and `wonder_lane`
    (`xtask/src/wonder_lane.rs`, BD-038, `e2e:wonder-lane`): composed and offline sandbox fixtures driving compiled
    `fdcare`, `fdcare-lab`, and `fdcare-ingest` binaries.
    WONDER, CDC editions, crossings, tape faults, SCI and public reproduction prepare
    `fdcare-ingest` before the sealed steps run. Its build uses `closures/ingest/Cargo.toml`
    and a separate target directory. Each automatic selection uses the executable reported
    by the current build. An explicit `FDCARE_INGEST_BIN` can supply a prebuilt tool.
    Selecting an executable grants no airlock admission.
    Both skeleton and WP-38 consumers check the full comparison mode,
    lab source revision, two independently encoded trust inputs, rejected
    cell and replay evidence before accepting the handoff. WP-13 compares
    its reopened state against an alternate care trustee under the same
    historical read digest. The five demonstration stand-ins stay explicit.
  - `atlas` (`xtask/src/atlas.rs`, BD-043/BD-044, `GATE-ATLAS-00`, `atlas-fixture`): `e2e:atlas-skeleton` imports a
    1,000-site synthetic core artifact through `fdcare-lab`, checks 10,000 factual renders and 40 planted scenario
    values against a truth table written before import, and runs the INV-ATLAS-4 negatives through the `fdcare`
    binary; `e2e:atlas-gaps` compares the CLI census, page by page, with a census counted here from that truth table.
    The renders step prints a verdict for each of the 10,000 (render, site, attribute, state, form; `pass` or the faults
    found), which the log keeps by digest; coverage also requires renders of the planted attributes, and the two
    negative controls must name the one render they altered.
  - `demand` (`xtask/src/demand.rs`, BD-045, `GATE-DEMAND-00`, `demand-fixture`, `e2e:demand-importer`): vintage
    import and replay, chain-ladder and revision known answers, reliability class boundaries, 10,000 rendered rows,
    withheld ones among them, audited for exact counts of 1 to 9 (direct and by complement), and `Stale` CLI reads.
  - `cdc_editions` (`xtask/src/cdc_editions.rs`, BD-222, `GATE-DATA-02`, `cdc-editions-fixture`, `e2e:cdc-editions`):
    synthetic exports in the provisional database's own layout, captured by the `fdcare-ingest` binary and read back
    from its store under the edition in force at each vintage; the gate's seven cases, one step each, against a table
    of deaths and one of exact Poisson limits. The day the later rule took effect is not published and is made up here.
  - `crossings` (`xtask/src/crossings.rs`, `crossings/bench.rs`, `INV-SUB-1`, `check-crossings`, `crossings-fixture`,
    `e2e:m0-crossings`): opens what `fdcare-ingest` wrote with `fdcare-core`'s readers. The producer comes from the
    airlock row, a source's lane and admission from `registries/sources.toml`; every digest is taken again, down to
    the stored snapshots an atlas names. Any file of another kind refuses `517`. The scenario writes its crossings
    with the compiled binary, except the OpenStreetMap snapshot, which no command captures yet, then changes one
    thing in each of 30 copies. It passes only while the airlock row admits the build of this tree. The stricter
    rights a published atlas needs are checked by `fdcare atlas`, not here.
  - `cli_reads` (`xtask/src/cli_reads.rs`, BD-059/BD-060, `cli-reads-fixture`): `e2e:m0-ask-list` pages `ask list`
    against identities scanned from the registry text, through a later and a forged registry; `e2e:m0-firewall-cli`
    compares `data verify-firewall` with the builder's own arm runs, then with a planted false allow and false denial.
    The steps that compare (`ask-frankensim`, `ask-accounting`, `firewall-full`, `firewall-arms`) print
    `inputs_digest`, a BLAKE3 over the `fdcare` that answered, the registry digests its envelope's anchor names and
    the three registries the expected side was read from, and log it with the compiled `xtask`'s digest
    (`compiled_xtask_and_inputs`).
  - `linked_reads` (`xtask/src/linked_reads.rs`, WP-23, `linked-reads-fixture`, `e2e:m0-linked-reads`): files synthetic
    WONDER releases of two bases and four forecasts from literal tables, then follows the printed commands from source
    status to histories, the last revision and rights, from Tape status to captures, and from forecast lanes to the due
    queue and the ledger, whose scored row names the forecast that `forecast score` is asked about. Rows are compared
    in order with the tables, and the followed lists at three page sizes. The same reads meet a clock one
    microsecond short, the second at which a release stops being current, a shifted cursor, another tenant, world or ledger, a cursor carried into another `--source`, a `--limit` of 1001 beside the largest page of 1000, changed terms, a later suppression, a stale
    or missing source and a configured archive. The scored forecast is settled by the seed, through the library call
    behind the operator's command; `forecast resolve` itself is only seen to refuse `318`, because its permitted path
    needs an operator's own host.
  - `reads_atlas` (`xtask/src/reads_atlas.rs`, bead 1.75, `reads-atlas-fixture`, `e2e:m0-reads-atlas`): 10,000 values
    that the compiled atlas and demand reads print or withhold, drawn by a fixed seed over 56 synthetic sites and two
    synthetic archives. A render is one value and not one process. The audit opens the recorded envelopes alone and
    fails on an empty sample or a missing class. It says nothing about a national atlas or a real release.
  - `reads_access` (`xtask/src/reads_access.rs`, bead 1.77, `reads-access-fixture`, `e2e:m0-reads-access`): the atlas,
    demand and law fixtures in one sandbox. Its own phases follow the command a census prints to the rights of the
    core it counted, and compare the sources, observation time and lineage node named there with the files on disk;
    read the share-alike layer beside that core, which refuses release `267`; and read copies whose node is missing or
    another artifact's (`266`), changed (`235`), or whose manifest claims the other lane (`265`). The rows are the
    synthetic skeleton and the coordinates are made up. No release bundle exists at M0, so none is accepted here.
    `e2e:data-verbs` (BD-059) puts the firewall, atlas and demand fixtures in one sandbox. Its phase `matrix-cells`
    holds the 32 label checks `data rights show` prints for a core and for the layer beside it to the labels written
    in `registries/lane_sink_matrix.toml`; `neg-unconfirmed-terms` refuses `260`.
  - `wp07` (`xtask/src/wp07.rs`, bead 1.85, `wp07-fixture`, `e2e:wp-07-m0`): the forecast ledger as one, over the
    store `forecast-register-fixture` seeds. Its files are followed frame by frame without the ledger's reader. A
    copy in memory takes everything that would change them: the next registration torn at every byte and
    interrupted at every durable step of its two writes, a write through the operation journal, and at one closed
    cut a retry, a witness at the very cutoff, a swapped lane and an anchor without its tape. The witness is the
    local stand-in's receipt for the registration in those files, and the loss `fdcare` prints is worked out again
    from the stored distribution. Twenty-two refusals come from the libraries, each with the number of records left
    behind it, and nine through `fdcare`. After the last registration the files still begin with their first bytes.
    The questions, outcomes and operator are made up, and the stand-in is no independent witness: `/at_a_gate`
    stays `239`.
  - `wp09` (`xtask/src/wp09.rs`, bead 1.87, `wp09-fixture`, `e2e:wp-09-m0`): the atlas skeleton, its census and the
    demand importer in one sandbox, seven synthetic sites whose places meet the synthetic releases in every way they
    can. The steps of BD-043, BD-044 and BD-045 file what the next one reads; the phases of this module then ask for
    deaths at the places of the filed census, put an unmeasured inventory beside a measured zero, and rebuild whole
    listings from filtered pages of one row. Four altered copies of the crossing, one attribute each, show what the
    importer refuses. Seven sites are no evidence about a national atlas, and no source is read.
  - `verb_behavior` (`xtask/src/verb_behavior.rs`, BD-055, `m0-verb-behavior`, `e2e:m0-verb-behavior`): runs the
    command scenarios with one `fdcare` and counts, from the `cli_dispatch` and `cli_result` lines it traces, the
    active verbs that answered. Help, refusals, failed or unchecked steps and an answer that ignores its input give
    no credit. A step is checked only when one of its comparisons reaches past the envelope fields every answer
    carries (`ok`, `status`, `provenance`, `next_actions`, `refusal`, `page` and the rest of FMT-ENV-1's frame), and two different inputs have to meet in one scenario, since another scenario reads other files. How much of an answer a scenario compares is not measured. `forecast resolve` reads files that only
    root can provision, so here it has to refuse `318` and is reported as `operator_open` until the operator runs
    `fdcare-cli`'s ignored test `forecast_resolve_operator`. Each traced answer also says which verbs it offers
    as next commands and as its refusal's fix; one that no active row has is listed under `dangling` and fails the
    run, since it could only be refused again (`a2664e5` found 119). A refusal whose code the verb's registry row
    does not declare (robot-docs gives an agent that list), and an exit that is neither one of the row's answers
    nor a refusal, are listed under `strays` and fail the run. The report names the `fdcare` it ran
    (`fdcare_blake3`) and prints `inputs_digest`, a BLAKE3 over the verb registry's digest, the digest of the
    documents below, that program's and the scenarios in their order; `e2e:m0-verb-behavior` records it in its log with the digest of the `xtask`
    that printed it (`compiled_xtask_and_inputs`). Each traced process also digests `fdcare`'s data before and
    after it ran (`state_before`, `state_after`, see `fdcare-cli`'s contract). A run of a `read` row that changed
    them is listed under `reads_that_wrote`, and one whose data could not be digested under `reads_unmeasured`;
    either fails the run, and `read_runs` counts the reads compared. A `prepare` answer to the input of an earlier
    answer in the same scenario, over the data that one left, is a retry (`prepare_retries`); one that answers or
    exits otherwise or changes the data is listed under `retries_that_differed` and fails the run. Every
    `fdcare` command that `README.md` and `crates/fdcare-cli/CONTRACT.md` quote, in a code span or a fenced
    block, must start with a verb name in `registries/verbs.toml` (any status) or be the start of one (a family
    such as `fdcare atlas`). Arguments begin at the first word that is not lowercase letters, digits and
    hyphens. `doc_commands` counts the commands; any other is listed under `doc_commands_unregistered` and fails
    the run. A failed scenario's reason, with each failed
    step's last words, goes to standard error. Each traced process also says what page it was asked and answered
    (`page`, see `fdcare-cli`'s contract), and `paging` counts, with their verbs, the four paging controls: a page of
    the largest size (1000) answered, a continuation answered, a `--limit` over 1000 refused with `346` and no
    page, and a cursor carried where it does not belong (moved, another partition or a changed filter) refused the
    same way. A control no dispatch was is listed under `paging_missing` and fails the run. `--timing` adds a line
    with the machine (`uname -n` and its thread count), the slowest first and repeated run of each verb and its
    largest answer, the same for each paging control, and exits 8 when a run exceeds the row's
    `default_timeout_s`. That is a few runs of an unoptimized build on one machine, not a throughput figure.
  - `sci` (`xtask/src/sci.rs`, BD-006, `KAT-DC-19`, `sci-fixture`, `e2e:sci-rollforward`): SCI's published FY2025
    amounts in a synthetic carrier document, retained, rolled forward and replayed by the `fdcare-ingest` binary. Its
    manifests say `Fixture`, and so does every mirror made from them. The
    10-K is not filed here, so the scenario is not an SEC reproduction and does not pass `GATE-PUB-01`.
    `sci::gate` (BD-040, `e2e:gate-pub-01`, phases `pub-*`) runs that gate's clauses over three such documents with
    79 published figures: extraction coverage, the issuer mirror, the eight identities, nine months of 2026 and
    comparable services on their own base years. The nine-month release (`sci::release`) is laid out like a filed
    exhibit and read by `edgar-locate` from labels. It reads the mirror with the codec in `fdcare-core` and writes each
    figure, expected and extracted, to `target/test-logs/gate-pub-01-figures.jsonl`. The gate needs the real filings.
    `sci::public` (BD-059, `public-fixture`, `e2e:public-reproduce`) reads such a mirror with the compiled `fdcare public
    reproduce` and compares its rows, page by page, with the tables the documents were made from. `fdcare` admits only
    the ingest closure pinned in `registries/airlocks.toml`, so the scenario seals its mirror again under that pin; the
    refusal of any other producer (`514`) is one of its steps.
    `sci::blind` (BD-041, `decide-pub-01 freeze|check|score`, `e2e:decide-pub-01`, phases `blind-*`) is the blind test of
    that reader on SCI's fourth quarter of 2026. `freeze` prints a registration of the question, the cells, the
    digests of the reader's source and the four-fifths rule. `check` derives it again and refuses what changed
    (`235`) and a registration witnessed no earlier than the filing or a capture that may hold it (`221`). `score`
    counts exact matches over every cell asked for. The command takes the witness's time and the filing's as given
    and verifies no receipt. No registration is filed: the template has to be proven on a
    real release first, and the witness must be one this repository does not control. The scenario's stand-in is
    refused where a gate asks for a witness (`239`; without any receipt, `225`).
    `sci::kpi` (BD-042, `GATE-TAPE-01` clause (c), `kpi-register freeze|outcome`, `e2e:kpi-register`, phases `kpi-*`)
    forecasts an operator's next quarter with `fdcare-ledger::forecast::kpi`. `freeze` reads an issuer mirror and a
    plan (`fdcare.kpi-plan/1`: seven quantiles for each figure, and the references it stands next to) and writes the
    slot templates, resolver bindings and predictions, the arguments of `fdcare forecast register` line by line, and
    the digest a witness accepts first. `outcome` prints the observations of the first filing that states the
    quarter. The scenario reads six synthetic releases, registers twelve forecasts under the local stand-in, settles
    them at scores worked out beforehand and takes a batch through the compiled `fdcare forecast register`. Its
    numbers are made up and its witness is no evidence to anyone else, so clause (c) stays open. A plan for a Shadow
    world refuses these releases (`308`), because they say that they are a test's. `fdcare forecast
    register` takes Sim worlds only, so a Shadow batch can be frozen and witnessed but not yet registered with it.
  - `day1_manifest` (`xtask/src/day1_manifest.rs`, `[H] BD-003`, `check-day1-manifest`), `pool_read`
    (`xtask/src/pool_read.rs`, `[H] BD-017`, `check-pool-read`), and `sealer_redteam`
    (`xtask/src/sealer_redteam.rs`, `[H] BD-053`, `sealer-redteam-prep`): agent-prepared fail-closed validators and
    red-team prep harness enforcing explicit `human_signoff_required` / `performed_by` boundaries without ever
    performing human sign-off.
  - `tape` (`xtask/src/tape.rs`, `BD-033`, `GATE-TAPE-01 (a), (d), (e)`, `e2e:tape-register`):
    `execute_tape_register_subcommand` (exercises `fdcare-ledger::{forecast, tape, ledger, replay}` across all 7
    §10.4 lanes, paused StatCan `Stale` read exit `4`, synthetic release resolution from first capture, bit-identical
    `CELL-FCST` + `CELL-TAPE` replay, and negative defect checks raising `221`, `226`, `228`, `230`, `234`, `238`,
    `247`).
  - `tape_faults` (`xtask/src/tape_faults.rs`, `BD-037`, `GATE-TAPE-01 (f)`, `e2e:tape-faults`): `TAPE_FAULTS` (the
    twelve planted faults, two per kind: `missing` and `corrupt` and `unvintaged` and `stale-unflagged` driven
    through the `fdcare-ingest check-fault tape` binary, `backdated` and `cross-domain-pooled` through
    `fdcare-ledger::tape_faults`), `GUARD_ORDER` (`250 -> 251 -> 252 -> 221 -> 234 -> 226`), `COMBOS`,
    `find_fault`, `first_guard_code`, `Ctx`, `run_composition` (ingest stage; a refusal at `250`/`251`/`252` ends
    the run, otherwise the ledger registration phase runs on the committed gate rows, then an ingest `234`, then
    ledger scoring), `run_suite`, `SuiteReport`, `Observation`, `FinalRefusal`, `execute_tape_faults_subcommand`,
    `execute_tape_faults_subcommand_in_sandbox`. Each refusal is checked against `RefusalCatalog::embedded_m0`
    (code, name, exit, fix) and against disk: the ingest refusal must leave `gate/` absent and the ledger refusal
    must append no operation, segment byte or head move. Modes: suite (default, one `ok:` line or `--json`, exit
    `0`, `8` when any expectation fails), `--control`, `--fault <id>`, `--combo <id,id...>` (exit = the refusal's
    exit), `--scratch <dir>`; an unknown flag or fault id refuses `346` (exit `2`), a harness failure exits `5`.
  - `trust_base` (`xtask/src/trust_base.rs`, `trust_base/{observe,second_runtime}.rs`, ADR-SUB-12, `FMT-TRUSTBASE-1`,
    `e2e:trust-base-profile`): `TRUST_BASE_REGISTRY`, `CLOSURES`, `ClosureTrust`, `Profile`, `encode`, `decode`,
    `execute_subcommand`, `script`. `check-trust-base` compares `registries/trust_base.toml` with the packages, lock
    files and sources that would be compiled for the main and ingest closures on `x86_64-unknown-linux-gnu`: `unsafe`
    and native capsules, build scripts, platform calls, clocks, entropy, threads and lifetime boundaries. A boundary
    nobody recorded refuses `512`, any other difference `513`, a registry in any but its one spelling `526`, and an
    observation that cannot be made refuses `513` (exit 6) in every mode of both commands, `--write` then writing
    nothing. `fuzz:fmt-trustbase-1` reads seeded inventories back whole, refuses or reads back unchanged ones with
    text that tries to escape its quotes, and reads a seeded structural mutant, raw or with its digest made right
    again, only when it is the one spelling of what it decodes to. `--write` records what was found, `--print` shows it, `--planted`
    drops, changes or swaps each part. `check-profile` compares Cargo's build plan of the lab and the shipped programs
    (features, panic strategy, optimization, target, allocator; `512`). `--planted` changes each in turn, and puts the
    ingest closure's older `asupersync` into main's graph and lock file, beside the pinned one and instead of it
    (KILL-SUB-1, `510`). Both commands, passing, print `inputs_digest`: BLAKE3 over the bytes of the registry they
    compared against and a canonical text of what they observed (the inventory `--write` would record; each build
    dimension `check-profile` compares). Each check step of `e2e:trust-base-profile` records it with the revision and
    the compiled xtask's BLAKE3 (`Step::with_provenance`, the assertion `check-envelopes` already made), and fails
    without them. No claim: a recorded boundary is not a sound one, and only this target is read.
  - `formats` (`xtask/src/formats.rs`, `BD-034`, `ADR-LEDGER-03`, `golden:formats-m0`, `e2e:formats-freeze`):
    `DEFAULT_FORMATS_LOG_RELPATH`, `FORMATS_REGISTRY_RELPATH`, `FORMATS_GOLDENS_RELDIR`,
    `FORMATS_MANIFEST_RELPATH`, `FROZEN_M0_TEXT_FORMATS`, `BINARY_FORMAT_CRATES`, `PERSISTED_FORMAT_CRATES`,
    `APPENDIX_K_FORMAT_IDS`, `NEGATIVE_FORMAT_DEFECT_CASES`, `FormatFreezeViolation`, `FormatRegistryRow`,
    `FormatMigrationRow`, `FormatFreezeLogRecord`, `FreezeFormatsOptions`, `FreezeFormatsReport`,
    `validate_text_format_payload`, `check_serde_absent_from_binary_crates`, `check_no_sibling_persisted_types`,
    `check_frozen_formats`, `render_formats_table`, `execute_freeze_formats_subcommand`,
    `execute_formats_subcommand` (verifies all 63 Appendix K `FMT-*` entries in `registries/formats.toml`, 14
    frozen binary + 17 frozen text/registry goldens, `N+1` migration rules, exact binary-decoder <-> `fuzz:<format>`
    list equality, bounded fuzzing, `FMT-SCALAR-1` fixtures, zero `serde` in binary crates, zero sibling persisted
    types, `--strict-no-pending` for BD-064 M0 exit, and structured JSONL to `target/test-logs/formats-freeze.jsonl`).
    fdc-97uu adds `FMT_TERMS_1_GOLDEN_RELPATH`, `TextGoldenVector`, `fmt_terms_1_golden_documents`,
    `fmt_terms_1_golden_vectors`, `fmt_terms_1_golden_toml` (`FMT-TERMS-1`, decoded by `fdcare_core::rights::terms`)
    and `render_format_golden`; `FMT-CLOSURE-1` adds `FMT_CLOSURE_1_GOLDEN_RELPATH`,
    `fmt_closure_1_golden_receipts`, `fmt_closure_1_golden_vectors`, and `fmt_closure_1_golden_toml` (decoded by
    `xtask::stack::ClosureReceipt`); `formats::assetbase` adds the goldens of `FMT-ASSETBASE-CORE-1` and
    `FMT-ASSETBASE-ODBL-1` (BD-043, read by `AssetbaseCore::open` and `AssetbaseOdbl::open`), and
    `formats::trust_base` the golden of `FMT-TRUSTBASE-1` (read by `trust_base::decode`), and
    `formats::issuer_mirror` that of `FMT-ISSUER-MIRROR-1` (BD-040, read by `IssuerMirror::open`). Among text formats
    only these four may have the registry say `n_minus_1_version = "none-initial-freeze"` and hold no `n_minus_1`
    vector; the golden must say the same and must hold a `malformed_version_0` vector that the reader refuses and
    would read with version 1. `freeze-formats --emit-golden <FMT-ID>`
    writes a missing `goldens/formats/<FMT-ID>.golden.toml` from its live generator (a frozen binary bundle,
    `FMT-TERMS-1`, `FMT-CLOSURE-1`, `FMT-TRUSTBASE-1`, `FMT-ISSUER-MIRROR-1`, or an assetbase format) or, with `--print`, writes it to stdout only, reports an equal filed golden unchanged, and refuses (exit `8`, `formats.golden.emit_refused`)
    to rewrite one that differs.
  - `scalar` (`xtask/src/scalar.rs`, `BD-220`, `GATE-SCALAR-01`, `FMT-SCALAR-1`, `OPEN-DET-2`,
    `e2e:scalar-goldens`): `execute_check_scalar_subcommand` (executes the `fdcare-ledger::scalar` cross-decoder
    golden corpus on the live host, cross-checks real `aarch64-darwin` and `x86_64-linux` golden snapshots, verifies
    `OPEN-DET-2` 1-ISA `DeterministicPerIsa` and 2-ISA `BitwisePortable` selection, runs `nan_bound_never_reaches_met`
    and bounded-allocation Philox fuzzing, and exercises 9 negative `248 NonCanonicalScalar` refusal paths).
  - `anchor` (`xtask/src/anchor.rs`, `BD-032`, `GATE-ANCHOR-01`, `e2e:anchor`): `SIM_STANDIN_REMOTE_URI`,
    `ANCHOR_GIT_REF`, `LocalAnchorPushResult`, `sim_shim_verifier_key`, `build_real_ledger_for_batch`,
    `reject_network_remote_url`, `init_local_bare_repo`, `push_anchor_to_local_bare_standin`,
    `execute_anchor_subcommand`, `execute_anchor_subcommand_in_sandbox`, `anchor_usage` (refuses network remotes in
    M0 tests, pushes real BD-031 `snapshot_anchor` payloads to isolated local bare repositories with a `SimWitness`
    shim, drives all `GATE-ANCHOR-01` fixtures, planted negatives, and `fdcare doctor --component anchor`).
  - `firewall` (`xtask/src/firewall.rs`, `BD-036`, `GATE-DATA-01` arm A, `e2e:firewall-arm-a`): `ARM_A_LOG_RELPATH`,
    `ARM_A_LOG_FILENAME`, `execute_verify_firewall_subcommand` (reads `FDCARE_WORLD_DIR`),
    `execute_verify_firewall_in_world`. `verify-firewall --matrix arm-a [--log <path>]` loads
    `registries/lane_sink_matrix.toml` and `registries/distribution_targets.toml`, runs
    `fdcare_core::rights::firewall::evaluate_arm_a`, writes one JSONL record per cell (cell id, class, sink, encoding,
    path, expected, observed, expected and observed code, guard, plan gap, positive control and its result, outcome)
    plus a summary record, and prints the summary as one JSON object. `verify-firewall --cell <class> <sink>
    <encoding> <path>` prints one cell's observed verdict; a refusal carries `refusal_code`, `refusal_name`,
    `refusal_fix` and `exit` from the embedded refusal registry.
  - `firewall` arms B, C, D (`BD-223`, `e2e:firewall-arms-bcd`): `ARM_{B,C,D}_LOG_RELPATH`,
    `ARM_{B,C,D}_LOG_FILENAME`. `verify-firewall --matrix arm-b` runs
    `fdcare_core::rights::label_classes::evaluate_arm_b` over the same two registries and writes one JSONL record
    per class (components, rule, allowed count, cited source, table and derived lane) and per cell (class, sink,
    encoding, path, expected, forbidding components with codes, observed, code, guard, detail, exit, outcome) plus a
    summary. `--matrix arm-c` runs `evaluate_arm_c` and writes one record per identity control and per mutant
    (class, dropped component, catalog value, dropped-to value, expected code, observed code, fired guards, guard,
    exit, outcome) plus a summary with counts by code. `--matrix arm-d` runs
    `fdcare_core::rights::lineage::evaluate_arm_d` and writes one record per fixture (expected, observed, code,
    guard, detail, exit, outcome) plus a summary. Each prints the summary as one JSON object on stdout and, when
    the arm passes, an `ok: verify-firewall arm-{b,c,d} (…)` line with its counts on stderr. Single items:
    `--class-cell <R-nn> <sink> <encoding> <path>`, `--mutant <R-nn> <component>`, `--fixture <id>` print one
    record with the same refusal fields as `--cell`.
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
  - A run selects one script, `--all` or `--replay <name>`. Conflicting or repeated selections,
    missing option values and repeated `--world`, `--seed` or `--log-dir` arguments exit 2 before
    any script runs or opens a log. Use `./` for a relative log path beginning with a dash.
  - `xtask e2e --replay <name>` resolves one registered script (also `e2e:<name>`) before opening its log.
    An unknown name returns 346 and the registered names. Optional `--world` and `--seed` must match the recorded
    run. Before creating a sandbox, replay checks the digest, canonical replay command, test, world, seed,
    ordered step names and argv, step results, totals and failed assertions. Each distinct `cas:blake3:`
    reference must resolve to a regular file under the log directory with the recorded digest. Replay verifies
    these objects before any step can regenerate them. An ordinary run also verifies existing objects before
    reuse. Inconsistent logs and missing or damaged CAS evidence return 526 (exit 8). Sandbox-relative
    evidence paths are checked in the fresh Sim world. The usual argv and golden checks still apply.
  - When the new run has a different timing-zeroed digest, replay reports both digests and writes the new
    result to `<name>.replay-<new-digest>.jsonl`. A retry still compares against the original `<name>.jsonl`.
  - A failed run also prints, for each failed step, its name, the first assertion it missed and the end of its
    stderr. The log keeps digests only. Output with personal or sealed text is not repeated.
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
- **Lane × sink matrix governance (`BD-035`, App. H.9, `GATE-DATA-01` Arm A):** `registries/lane_sink_matrix.toml`
  enumerates all `7 × 8 × 2 × 2 = 224` cells explicitly with zero missing/duplicate keys and zero unknown labels;
  every forbidden cell names an active exit-7 refusal; every allowed cell names an existing positive-control fixture;
  zero allowed cells exist for `L-BAN`, `RiderBound`, `PII`, `L-SUP` raw, `L-INT` raw, M0 external distribution sinks
  (`ODR-07`), or `plan_gap = true` cells; canonical BLAKE3 digest and `golden:lane-sink-matrix` are pinned; protected
  by `.github/CODEOWNERS` and unchanged by any verb or generator.
- **Firewall arm A (`BD-036`, `verify-firewall`, `e2e:firewall-arm-a`):** every cell's verdict comes from the
  `fdcare-core` guards; the matrix's `verdict`/`refusal` fields are read only to compare afterwards (and, in
  `e2e:firewall-arm-a`, to write each step's expectation). Pass means `224` cells, `0` escapes, `0` false refusals,
  `0` code mismatches and every allowed cell's positive control passing. Exit `0` pass, `7` any escape, `8` other
  failures, `5` runner error, `2` usage. Log: `target/test-logs/firewall-arm-a.jsonl`, or
  `$FDCARE_WORLD_DIR/firewall-arm-a.jsonl` inside the e2e sandbox, where the harness log owns the
  `target/test-logs/firewall-arm-a.jsonl` path.
- **Firewall arms B, C, D (`BD-223`, `verify-firewall --matrix arm-b|arm-c|arm-d`, `e2e:firewall-arms-bcd`):** arm
  B's expected verdicts are the meet of `fdcare_core` component rules (cited data and matrix lane rows), never a
  guard; its observed verdicts are the real guards. Arm C's mutant list is derived from the class labels and must
  total 47; each mutant must refuse with its INV-DATA-9 code (`214` sensitivity/tenants, `265` rights). Arm D's
  nine fixtures run the real lineage classifier, `266`/`267` guards and Overture routing. Exit `0` pass; `7` an
  arm-B or arm-D escape or an arm-C mutant that passes; `8` any other failure (false refusal, unattributed or wrong
  code, count other than 47, failed identity control, lane mismatch, missing cell, mismatch); `5` runner error;
  `2` usage. Logs: `target/test-logs/firewall-arm-{b,c,d}.jsonl`, or `$FDCARE_WORLD_DIR/firewall-arm-{b,c,d}.jsonl`
  inside the e2e sandbox (the harness log is `target/test-logs/firewall-arms-bcd.jsonl`). In
  `e2e:firewall-arms-bcd`, an arm-B step's verdict and `/outcome = agree` come from the meet and the run; the
  exact refusal code a forbidden step must carry is the library's guard observation (the meet names a set of
  codes), so that part checks only that the binary entry agrees with the library.
- **Upstream-ask register governance (`BD-024`, `FMT-ASK-1`, `ADR-UA-01`, `INV-UA-1`):** `registries/upstream_asks.toml`
  holds only canonical plan-seeded asks (`UA-FSIM-01..27` including `25a`/`25b`, `UA-FA-01..23`, and §33.11 suite asks;
  multi-id shorthands expanded one row per id) with unique non-reused ids, concrete non-empty `fallback`, valid `needed`
  (`M0..M4 | real | none`), `consumed_by_bead` on `M0`/`M1` rows, verified in-repo `<file>:<line>` `citation`, plan
  `anchors`, zero sibling-edit proposals (`INV-UA-1`; nothing is sent anywhere, sibling repos stay read-only), zero
  dangling `UA-*` references, and canonical BLAKE3 digest stability.
- **E2E harness isolation & determinism (§41.1, INV-P3, INV-P10):** argv-only execution (shell executables and
  shell-string commands rejected before spawn); network denied at spawn time (OS sandbox + proxy scrub + pre-spawn
  guard; socket attempts fail the run with `FDCARE-REF-522`); synthetic Sim worlds only (Real refused with
  `FDCARE-REF-325`, PII refused with `FDCARE-REF-212`); sealed truth never read by tests (asks sealer for scores only;
  direct read or canary leak fails with `FDCARE-REF-601`); payloads `> 4 KiB` stored in CAS and logged by digest only;
  fail-closed step evaluation collects all remaining steps, prints the log path, and exits nonzero.
  Sealed subprocesses and the shared `fdcare` driver command drop inherited operator world, session,
  tenant, store, socket, catalog, data, anchor and trace settings before binding explicit fixtures.
  The caller's working directory gives meaning to a relative `--log-dir` or prebuilt tool path.
  The harness checks the exact replay command before creating the workspace for a run.
  A Sim label that would fail the sealed-truth argv guard gets the same refusal (601, exit 7)
  before a named run or batch writes a log or replaces earlier evidence.
  Inside the selected log directory, `.sandbox` must be a directory and cannot be a symlink.
  Each run claims a new workspace and temporary log file exclusively. Reusing a process ID
  leaves earlier workspaces and unfinished writes untouched.
  Before starting a child in the checkout, the harness makes the sandbox paths and selected tool
  paths absolute. A nested driver receives the parent's selection without the original Cargo hints.
  For an xtask step, an explicit `RunOptions.xtask_bin` takes priority. A missing file or
  directory in its place fails before creating a workspace, including on replay. The harness
  selects one runner path per script for both execution and provenance. With no explicit
  selection it retains the Cargo, environment, current executable and sibling lookup order.
  Direct `fdcare` steps use the sandbox trace and fixed date even when `FDCARE_BIN` names a renamed binary.
  Automatic CLI selection uses the executable Cargo reports for the current `fdcare-cli` build, including
  target-specific paths. Direct and nested steps use the same selection. An explicit `RunOptions.fdcare_bin`
  takes priority over inherited hints. A missing selection fails before logging. The WP03, WP06 and WP13
  resolver names remain available and no longer share a previous checkout's CLI path or lookup error.
  For an anchor script that runs either doctor fixture, the parent selects the CLI before the first
  local witness operation. Receipt fixtures and the gate audit alone do not require the CLI.
- **Generated plan regions (GATE-DOCSCHEMA-01, `docschema`):** every `<!-- DOCSCHEMA:BEGIN/END <id> -->` region in
  `planning/plan_parts/*.md` and in the assembled plan equals its regeneration from the source `docschema::REGIONS`
  names (struct items verbatim, `[[array]]` registry rows as a table, an item's doctest with hidden lines dropped);
  unknown, duplicate, misplaced or unterminated markers and any `pub struct` copy of a generated item outside its
  region fail with `path:line`. `--write` rewrites region bodies only (idempotent, never inserts markers, never
  touches the plan of record, which `assemble.py` regenerates). Log: `target/test-logs/docschema.jsonl`.
- **M0 evidence bundle (`audit:evidence-bundle-m0`, `evidence-m0`):** `evidence/M0.toml` lists every M0 record in
  `gate_records/` except `AUDIT-EVIDENCE-BUNDLE-M0` (which cites the bundle), the §39.2 plan part, the registries
  the claim map reads plus every `docschema::REGIONS` source, every `data/snapshots/week1` file and the environment
  files, each with its BLAKE3; one `[[script]]` per record command. Each of §39.2's six exit criteria is a
  `[[claim]]` (status = minimum over its evidence: a passing record is `ContractTested`, a registry check is
  `SourceInspected`) only when every requirement in `CLAIM_RULES` holds; otherwise an `[[open]]` entry names each
  missing record or fact. Only the law verifier may select a route. Owner rulings and edition files are
  verified separately. The §10.8 tape decision references its component record digests in path order.
  It must establish three distinct witnessed monthly batches, an unpublished SCI KPI registration and
  the four descriptive fixtures. A witness at its cutoff is late. The offline check
  fails on a malformed bundle, a `[meta].digest` mismatch, a missing or changed listed file, an unlisted M0 record or
  snapshot file, a claim without evidence or citing an unlisted digest, criterion wording the no-claim lexicon
  refuses (`FDCARE-REF-490`), and any difference from the bundle the tree rebuilds. Output is byte-deterministic
  and independent of the checkout path. `evidence-m0 --inspect` rebuilds in memory, verifies the render
  against a second build, and returns the open claims and surface input digest without writing a bundle.
  `--local-logs` additionally checks per-record log correspondence where possible. A path shared with
  another producer carries no credit by itself. The verifier writes `target/test-logs/evidence-bundle-m0.jsonl`.
- For EXIT-M0-3 a current producer must bind code, golden, policy and environment inputs, the canonical
  verbs digest, its gate payload, active count, normalized log digest, counts and ordered superseded record
  digests in its gate record's `[qualification]` table. The arithmetic field reports
  `<unit>=<passed>/<total>, failures=0`. Historical records remain listed. Rebuilding the bundle cannot
  supply a missing producer receipt. The FMT-EVIDBUNDLE-1 wire and reader stay unchanged.
- `evidence-m0 --due` holds every OPEN row that §38 makes due by M0 against `planning/audits/due-m0-2026-12-22.toml`
  and against the shipped code. A row is met by its owner's ruling in a record pinned by BLAKE3, or by the plan's
  default applied as written; a row that waits for a person is reported open. Counsel's and the law curator's or
  verifier's rows take a ruling from no one else. The check then runs what each default governs (a refusal, a
  lane's rule, an edition's label, a source scan) and reports code that does otherwise. It exits 0 with
  `"met":false` while a row is open or was decided against its default, and EXIT-M0-4 names each such row. A row for
  another stage or milestone, a missing or altered record, a role that may not rule and answers filed against
  another schedule refuse 526, 232 or 235; code that departs from a default exits 1. `--due <case>` judges one
  altered submission in memory, and `--due code-drift` alters the code's answer to each row in turn. Neither writes.
  No care fund, sealed binary or block-group count exists at M0, so OPEN-TRUST-1, OPEN-GYM-14 and OPEN-ATLAS-4 are
  checked only for what is recorded or absent.
- `evidence-m0 --bounds` reports conditional one-sided 95% comparisons with certified brackets in parts
  per billion. The decision compares the unrounded rational threshold. For M0 only a separately registered
  IID firewall family can submit a zero-escape rate claim through `[sample]` and `[[draw]]`. Each sample
  binds its earlier audit record's `[sampling_plan]` by digest. A fixed battery retains its exact result.
  A missing design, pooled observations, an adaptive review or an unresolved comparison earns no sampled
  credit. `e2e:gate-bound-precision` runs isolated control records through the reader, builder and verifier.
- **Verifier route (GATE-LAW-VERIFIER-00, `check-verifier-route`):** `gate_records/GATE-LAW-VERIFIER-00.toml` names a
  route; `SyntheticAssumed` requires every pack Synthetic/Assumed and listed in `registries/editions`, every lane Sim
  and a re-record bead; `Verified` requires a named non-author verifier. Log: `target/test-logs/verifier-route.jsonl`.

## Refusals with Exit and Fix

- `FDCARE-REF-212` (`PiiInSharedFixture`, exit 7): personal data detected in registry row, world id, argv, stdin, or
  step output; fix: `replace the value with a synthetic id; personal data never enter a fixture`.
- `FDCARE-REF-213` (`PiiToFa`, exit 7): personal data targeting `fa_outbox`; fix:
  `the manifest carries institutions and digests only; personal data stay in the vault`.
- `FDCARE-REF-225` (`UnwitnessedForGate`, exit 3): non-Sim batch lacks a pre-cutoff witness or overlaps cutoff; fix:
  `kept descriptive; witness or cutoff bound missing or overlapping`.
- `FDCARE-REF-233` (`StaleAnchor`, exit 6): anchored head sits behind live ledger head or `HighWaterWitness`; fix:
  `` `fdcare ledger head` ``.
- `FDCARE-REF-235` (`DigestMismatch`, exit 8): anchored head digest disagrees with live BD-031 ledger record or tampered sealed `FMT-ENV-1` envelope; fix:
  `never repaired in place; fdcare ledger verify --cell <cell>`.
- `FDCARE-REF-237` (`EnvelopeFlagViolation`, exit 8): non-false or malformed §S12 flag in `FMT-ENV-1` envelope (`G-ENV-1`); fix:
  `output quarantined (G-ENV-1)`.
- `FDCARE-REF-238` (`ForgedComputedField`, exit 8): `FMT-ENV-1` `epistemic` summary disagrees with real `data` claims or protected-omitted state; fix:
  `colour, state, calibration or eligibility arrived caller-set`.
- `FDCARE-REF-239` (`WitnessInvalid`, exit 8): network remote rejected in M0 stand-in push, tampered witness token or
  receipt, host-date-only witness, or agent-writable anchor remote detected by doctor; fix:
  `re-anchor; the batch stays gate-ineligible`.
- `FDCARE-REF-248` (`NonCanonicalScalar`, exit 3): non-canonical `FMT-SCALAR-1` scalar (`NaN` payload, `±infinity`,
  policy-rejected `-0.0`, unordered quantiles, improper probabilities, `i128` overflow, support violation, allocation
  bomb, or cross-ISA divergence); fix: names the field and `FMT-SCALAR-1` rule.
- `FDCARE-REF-253` (`OdblCrossLayerTaint`, exit 7): ODbL cross-layer taint into `L-CORE`, fixtures, or untagged sinks;
  fix: `` `fdcare data snapshot --lane odbl --source <id>` ``.
- `FDCARE-REF-254` (`OdblJoinKeyViolation`, exit 7): raw `osm_id`/ODbL key crossing out of `AssetbaseOdbl`; fix:
  `` Remap via opaque `SiteId`/`OriginId` ``.
- `FDCARE-REF-255` (`WonderSuppressionViolation`, exit 7): `L-SUP` raw or back-solved WONDER `<= 9` allowed or leaked;
  fix: `` Emit `Suppressed { lo: 0, hi: 9 }` ``.
- `FDCARE-REF-256` (`InternalT2ExportBlocked`, exit 7): raw or unapproved `L-INT` export allowed; fix:
  `Export approved aggregate moments only`.
- `FDCARE-REF-257` (`ExcludedT3SourceBlocked`, exit 7): `L-BAN` excluded T3 source allowed on any sink; fix:
  `` Drop T3 source; inspect `fdcare data gaps` ``.
- `FDCARE-REF-258` (`PiiDetectedAtIngest`, exit 7): `PII` allowed on any sink; fix:
  `` Run `G-PII-INGEST` pre-persistence strip ``.
- `FDCARE-REF-259` (`DistributionRiderBlocked`, exit 7): `RiderBound` allowed, non-empty `distribution_targets.toml`,
  or external `public_release`/`upstream_patch` allowed under ODR-07; fix: `Keep internal (ODR-07: internal through M4)`.
- `FDCARE-REF-260` (`UnlicensedSourceQuarantined`, exit 7): unverified ingest path or unconfirmed terms, or (arm D)
  an Overture theme x release with no admitted FMT-TERMS-1 row; fix: `Confirm or re-read terms`.
- `FDCARE-REF-214` (`ConfidentialityJoinViolated`, exit 7): arm-C sensitivity or tenant-set mutant below the join
  of its catalog label; fix: ``the label is derived as the join (NL-7), never set; `claim why <id>` ``.
- `FDCARE-REF-265` (`RightsLabelWeakened`, exit 7): `plan_gap = true` cell defaulted to allowed or label lacks
  required purpose/export form; arm-C obligation, purpose, export, retention or terms mutant; fix:
  `` `fdcare data rights show --artifact <digest>` ``.
- `FDCARE-REF-266` (`OdblLineageMissing`, exit 7): arm-D untagged or core-placed ODbL derivative; fix:
  ``Record the FMT-LINEAGE-1 node; `data rights show` ``.
- `FDCARE-REF-267` (`OdblReleaseBundleMissing`, exit 7): arm-D public use of a Derivative Database or its Produced
  Work without its ODbL bundle; fix: `` `fdcare data release plan --odbl-bundle` ``.
- `FDCARE-REF-325` (`RealClosed`, exit 7): e2e script targets a Real/production world; fix: `use a synthetic Sim world id`.
- `FDCARE-REF-332` (`ActiveInterlock`, exit 7): D5 open right-to-control objection (`G-OBJECTION`) blocks disposition
  release; fix: `` `fdcare act status <case>` ``.
- `FDCARE-REF-340` (`ReservedActByAgent`, exit 7): agent attempts a reserved act (`INV-P8`); fix: `fdcare act packet <subject> <ActId>`.
- `FDCARE-REF-342` (`PacketChangedAfterHumanAct`, exit 6): tampered custody leg digest disagrees with signed packet
  digest; fix: `` `fdcare act packet <subject> <ActId>` ``.
- `FDCARE-REF-346` (`UnknownScript`, exit 2): `xtask e2e <name>` names an unregistered script; fix lists every
  registered script name.
- `FDCARE-REF-490` (`NoClaimWording`, exit 7): banned claim wording detected by `G-NOCLAIM-DC` before consumer-facing
  bytes; fix: `` `fdcare robot-docs lexicon` lists permitted forms; the claim is the flag holder's ``.
- `FDCARE-REF-494` (`NakedNumber`, exit 7): bare domain number detected in `FMT-ENV-1` `data` (`G-NAKED`); fix:
  `emit a Claim with unit, support, as-of and class; fdcare claim show <id>`.
- `FDCARE-REF-510` (`RuntimeIdNotUnique`, exit 8): main closure resolves `!= 1` `asupersync` package id or a
  version/checksum mismatch against `FD-AS-00`, or ingest closure resolves `> 1` `asupersync` id; fix:
  `drop or airlock it`.
- `FDCARE-REF-511` (`CxOutsideRuntime`, exit 8): non-runtime crate names `asupersync::{Cx,Scope,Budget,Outcome}`, or
  any crate names `franken_kernel::Cx|Budget`, `fs_exec::Cx`, or `fsqlite::Cx`; fix: `take KernelCtl`.
- `FDCARE-REF-512` (`BannedDependency`, exit 8): banned or unadmitted rider crate in any `Cargo.toml` (including
  `[dev-dependencies]`), forbidden `asupersync` feature (`sqlite`, `kafka`, `benchmark-adapters`, `proc-macros`,
  `test-internals`), test/lab != production `asupersync` feature parity drift or `default-features = true` or missing
  ADR-SUB-02 feature (`xtask check-features`, `GATE-AS-RUN-01`), `--all-features` in a CI script, `#![feature(...)]`
  (P-5), or any dep in S0 `fdcare-core`; fix: `its airlock row`.
- `FDCARE-REF-513` (`StackLockDrift`, exit 6): `franken-stack.lock` parse/P-1/P-9 violation (e.g. short git commit id),
  checksum, toolchain channel, lift blob id, data digest, or airlock/oracle binary digest drift, or `GATE-PIN-BUMP`
  budget/coupling failure; fix: `xtask stack drift`.
- `FDCARE-REF-518` (`CloseWithoutQuiescence`, exit 6): region or episode close attempted before quiescence (`INV-CX-6`);
  fix: `retry after quiescence`.
- `FDCARE-REF-514` (`AirlockDigestMismatch`, exit 8): `xtask check-airlock` finds the `fdcare-ingest` binary, the
  closure digest (`!= data.producer`, a stale source-closure fingerprint or `crates/fdcare-core` tree digest), or the
  `contract.producer` of the gate crossing the admitted binary wrote in its control call is not the one the
  `registries/airlocks.toml` row admits; the binary digest is compared only in the row's named `build_env`; fix:
  `rebuild at the pin`.
- `FDCARE-REF-515` (`AirlockUnavailable`, exit 5): the `fdcare-ingest` binary cannot be built or started under the
  supervisor; fix: `the lane default`.
- `FDCARE-REF-519` (`LegacyCaveatRefused`, exit 7): legacy XOR third-party macaroon caveat rejected (`INV-CX-7`); fix:
  `protected delegation`.
- `FDCARE-REF-522` (`LaneCapabilityDenied`, exit 7): e2e step attempts network access or invokes a network client/URL;
  fix: `remove network access; e2e harness runs offline with network denied`.
- `FDCARE-REF-524` (`NotOnAllowlist`, exit 8): member, crate dir, or bin outside active allowlist or > 12 main crates;
  a `closures/ingest` bin with no `registries/airlocks.toml` row, or an airlocked `fdcare-ingest` call above its row's
  `ResourceBudget` (stdout bytes, line bytes, line count, stdout schema, CPU, resident memory, deadline; the call is
  killed and its output withheld, never truncated); fix: `wait, or draft an amendment`.
- `FDCARE-REF-525` (`LayerBackEdge`, exit 8): Cargo dependency or `use` edge violates §30.5 layer law; fix:
  `move the type down`.
- `FDCARE-REF-526` (`ContractIncomplete`, exit 8): `CONTRACT.md` missing/incomplete, H.1 registry lint violation,
  shell-string argv, or e2e log schema/golden violation; fix: names the offending heading, rule, or argv constraint.
- `FDCARE-REF-527` (`LiftDrift`, exit 8): lifted file edited in place (differs from archived origin blob or BLAKE3),
  missing/corrupted origin archive or P-9 source-availability receipt, stale golden vector, or excluded `fs_obs` /
  `fs_surrogate` reference in L-04; fix: `a new lift row or analogue`.
- `FDCARE-REF-529` (`ClosureNotReproducible`, exit 8): `FMT-CLOSURE-1` (`ClosureReceipt`) clean-directory rebuild
  attestation failed (`clean_dir = false` or `rebuilt_on.output_blake3 != receipt.output`, ADR-SUB-08); fix:
  `archive the gap`.
- `FDCARE-REF-601` (`TruthAccessDenied`, exit 7): e2e step attempts direct sealed-truth access or leaks sealed truth
  canary; fix: `ask the sealer for scores; e2e tests never read sealed truth directly`.

## Selected ingest artifact verification (fdc-2ukj)

`xtask verify-ingest-artifact --binary ABS_PATH --manifest PATH --store PATH [--sources PATH] [--closure-receipt PATH [--allow-n-minus-1]] [--json]`
loads the one active ingest airlock row from the repository's independent registry (`verify_ingest_artifact`,
`verify_ingest_artifact_with_receipt`). It verifies the
selected executable's BLAKE3 against `row.binary` on every host, requires the row's producer and
source fingerprint to agree, and checks the submitted crossing against that expected producer.
Neither the input crossing nor the current hostname chooses the expected pins. This command does
not rebuild or replace the selected executable, and it does not require mutable local source files
to match a historical artifact. When `--closure-receipt` is supplied, the `FMT-CLOSURE-1` receipt
is decoded and cross-verified against the active airlock row (`529`/`513`/`514`/`524`/`526`).

The verifier creates bounded private checked copies of the hash-matched executable, canonical
crossing, source catalog and referenced CAS objects. The actual selected ingest executable runs
`verify --expected-producer` against those copies under the admitted airlock resource budget.
Success must identify the exact submitted crossing digest and agree with its row and blob counts.
The original executable and executed copy are rehashed after execution. Symlink paths, input
replacement, incorrect producer/binary pins, corrupt CAS bytes, malformed verifier output and
resource-limit violations refuse. Ordinary private readonly files are not a kernel sandbox against
another hostile process running as the same user.

`ArtifactReport` reports the actual binary, producer, crossing, source-catalog and verifier-output
digests and verified counts (`closure_receipt_verified` flips to `true` with `closure_receipt_digest`
only when `--closure-receipt` is supplied and verified). Its scope is `pinned-artifact`; artifact
admission and independent multi-builder receipt verification remain false. The older `check-airlock`
report continues to measure source/build state (`build_closure_receipt_from_measurement`,
`measure_facts_with_receipt`, `--measure --alt-target --emit-closure-receipt <FILE>`) and explicitly
reports `build-measurement` scope, whether its comparable-host binary pin was checked, and those same
unclaimed admission properties. The airlock registry's trusted pins and independent-receipt
requirements are not changed.

Validation is defined in `xtask/tests/ingest_artifact_admission.rs`: genuine fixture capture and
genuine ingest verification on an intentionally unmatched host; deterministic repeated reports and
unchanged submitted store; binary and producer substitution; binary symlinks; correctly resealed
crossings with invalid source-content SHA-256; corrupt CAS; bounded stdout; and explicit non-admission
measurement reports. These tests select/build the real ingest binary through the existing harness.

## No-Claims

- Static workspace checks prove structural conformity to the allowlist, layer table, toolchain pin, and contract
  headings; they never claim runtime correctness, legal compliance, or security isolation (those require their
  dedicated behavioral and red-team gates).
- `tape-faults` (`BD-037`) proves that the twelve enumerated planted faults, on the fixed Day-1 fixture and Sim
  ledger timeline, are refused by the guards named in `TAPE_FAULTS` with nothing persisted; it does not claim that
  other defects in live operator data are refused.
- `docschema` proves that generated plan regions equal their sources; it never claims the plan's hand-written prose
  is current, and it covers only the regions `docschema::REGIONS` lists.
- `evidence-m0` proves the bundle lists the tree's M0 evidence with matching digests and maps each exit criterion to
  filed records; it never claims a gate's statistic is met beyond what its record states, never re-runs a record's
  command, and an `[[open]]` criterion is not met. `exit_ready = true` is necessary for the M0 exit, not the exit
  record (BD-064). Script logs are not archived at M0 (BD-250 archives outputs from M1).
  `fdcare verify <bundle>` verifies the listed evidence offline. `xtask::evidence` also rebuilds the claim map.
- `check-airlock` (`BD-225`) proves the `fdcare-ingest` row's digests recompute from the tree, a real control call
  runs inside the row's `ResourceBudget`, the gate crossing that call wrote carries the row's producer (the build-embedded
  source-closure fingerprint, so the admitted binary is bound to the admitted closure), and each planted negative is
  refused. Stdout, line, schema and deadline limits
  are enforced exactly; CPU and resident memory are sampled every 2 ms (a process that overruns and exits inside one
  interval is not caught; CPU has the kernel's 10 ms tick). The binary digest is bound to a named build environment and
  to the hosts in the row's `build_hosts`, where a rebuild into a second target directory reproduced it (earlier
  measurements saw a worker with the same tool versions build different bytes, cause undetermined); it is not claimed
  reproducible beyond them. Only the closure and sibling-tree
  digests are host-independent. The row records no independent verification receipt: none
  exists, and the audit reports it OPEN. `tape-faults` and the e2e scripts still spawn the ingest bin directly rather
  than through the supervisor.
- `verify-firewall` runs GATE-DATA-01 arms A–D over synthetic labels and fixtures; it writes no gate record, so
  passing runs are evidence for GATE-DATA-01, not its record. Arm B's meet is only as strong as its cited component
  rules and the matrix lane rows; arm C's codes follow INV-DATA-9 and the owner ruling, not §32.9's "each refuses
  265"; arm D claims no ODbL ruling, terms reading or release.
- `check-day1-manifest`, `check-pool-read`, and `sealer-redteam-prep` prepare and validate inputs for human `[H]`
  beads (`BD-003`, `BD-017`, `BD-053`); they never perform WONDER exports, legal readings, or independent human
  red-team sign-off, and strict closing modes refuse agent self-signoff (`FDCARE-REF-526`, exit `8`).
  In the first two commands, `--negative <case>` runs a single control and accepts only
  `--json` alongside it. Use `--run-negatives` to run the whole suite with a record check.
  Mixed modes, repeated options and missing values refuse with `FDCARE-REF-346` (exit `2`).
  Each audit creates a new log. The first default log keeps its usual name and later runs
  use distinct siblings. Read `log_path` in JSON or the path in the text result. An explicit
  `--log` must name a fresh file outside the inputs. An occupied name refuses with
  `FDCARE-REF-526` (exit `8`) and leaves the earlier bytes intact.

## Stack Rows and Lifts

- **Toolchain:** `FD-RUST-00` (`nightly-2026-08-31`).
- **Consume rows:** None at BD-002 (std-only).
- **Lifts:** None.

## Verbs and Gates

The `m0-reads-core` fixture runs `refclass list` in Sim and retains the original envelope.
The following step compares its bytes with the frozen answer, binds the CLI and L-05
sources and the verb and lift registries to the build, and checks for an absent class
registry. A new edition requires its own review and positive reads. WP-06 exercises
refusal 524 with the above-milestone `gym status` command.

After its main partition's head and byte checks, `m0-reads-core` seeds a second Sim
partition (`fdcare-lab --m0-reads-seed <dir> --units-probe`) under `units/` and runs
`units map` on its two cooler-probe claims through CONST-DEG-F-TO-C: the 40.0 degF
reading forward to [4.305555, 4.583334] degC and the 4.4 degC reading inverse to
[39.829998, 40.010002] degF. A card that would chain through degC refuses 104 and a
call without `--dry-run` refuses 346. The step `units-unchanged` compares that
partition's bytes with the digest recorded at seeding.

The `m0-reads-custody` fixture reads the four S0 cases and cooler in two pages
with `--limit 3`. It passes the first response's cursor to the second invocation,
checks the boundary case IDs, full-site hold and complete counts on both pages,
and screens their commands before comparing the ledger and partition bytes.

`e2e:demand-source-selection` covers archive selection and follows both
`data status` vintage actions in a separate documented Sim partition.
The harness checks the sealed CLI responses, visible releases, unchanged
anchor and partition bytes. It also compares the configured archive's replay
digest with the Tape input set, follows its next page to the second release
and expects 346 when only the row position changes. It records steps in
`target/test-logs/demand-source-selection.jsonl`.

- **Verbs:** Builder commands only (`cargo run -p xtask -- <subcommand>`), not user-facing `fdcare` verbs.
- **Gates:** `GATE-TOOLCHAIN-01`, `GATE-SCOPE-01`, `GATE-LAYER-01`, `GATE-CONTRACT-01`, `GATE-REG-01`
  (`check-refusals`, `e2e:why`, `target/test-logs/why.jsonl`), `GATE-ANCHOR-01` (`anchor`, `e2e:anchor`,
  `target/test-logs/anchor.jsonl`), `GATE-TAPE-01` (`tape-register`, `e2e:tape-register`,
  `target/test-logs/tape-register.jsonl`; clause (f) `tape-faults`, `e2e:tape-faults`,
  `target/test-logs/tape-faults.jsonl`), `golden:formats-m0` (`freeze-formats --check`, `formats`,
  `e2e:formats-freeze`, `goldens/formats/manifest.toml`, `target/test-logs/formats-freeze.jsonl`),
  `GATE-SCALAR-01` (`check-scalar`, `e2e:scalar-goldens`,
  `target/test-logs/scalar-goldens.jsonl`), `GATE-AS-RUN-01` (`check-features`, `e2e:check-features`,
  `target/test-logs/check-features.jsonl`, `gate_records/GATE-AS-RUN-01-features.toml`), `GATE-ENV-DC-01`
  (`check-envelopes`, `e2e:check-envelopes`, `target/test-logs/check-envelopes.jsonl`,
  `gate_records/GATE-ENV-DC-01.toml`), `GATE-PARITY-DC-01` (`check-parity`, `e2e:cli-parity`,
  `target/test-logs/cli-parity.jsonl`, `gate_records/GATE-PARITY-DC-01.toml`), `e2e:wp-02-m0` (`wp02-m0`, `target/test-logs/wp-02-m0.jsonl`), `e2e:wp-03-m0` (`wp03-m0`, `target/test-logs/wp-03-m0.jsonl`), `e2e:wp-04-m0` (`wp04-m0`, `target/test-logs/wp-04-m0.jsonl`), `e2e:wp-05-m0` (`wp05-m0`, `target/test-logs/wp-05-m0.jsonl`), `e2e:wp-06-m0` (`wp06-m0`, `target/test-logs/wp-06-m0.jsonl`), `e2e:wp-11-m0` (`wp11-m0`, `target/test-logs/wp-11-m0.jsonl`), `e2e:wp-13-m0` (`wp13-m0`, `target/test-logs/wp-13-m0.jsonl`), `e2e:wp-14-m0`
  (`wp14-m0`, `target/test-logs/wp-14-m0.jsonl`), `e2e:wp-37-m0` (`wp37-m0`, `target/test-logs/wp-37-m0.jsonl`), `e2e:wp-38-m0` (`wp38-m0`, `target/test-logs/wp-38-m0.jsonl`), `e2e:m0-reads-law` (`m0-reads-law-fixture`, `target/test-logs/m0-reads-law.jsonl`, `gate_records/GATE-ENV-DC-01-law.toml`), `e2e:skeleton-m0` (`skeleton-m0-fixture`, `target/test-logs/skeleton-m0.jsonl`, `gate_records/E2E-SKELETON-M0.toml`), `e2e:wonder-lane` (`wonder-lane-fixture`, `target/test-logs/wonder-lane.jsonl`), `e2e:statcan-stale` (`statcan-stale-fixture`, `target/test-logs/statcan-stale.jsonl`), `GATE-ATLAS-00` (`e2e:atlas-skeleton`, `e2e:atlas-gaps`, `target/test-logs/atlas-{skeleton,gaps}.jsonl`), `GATE-DEMAND-00` (`e2e:demand-importer`, `target/test-logs/demand-importer.jsonl`), `e2e:sci-rollforward` (`target/test-logs/sci-rollforward.jsonl`), `e2e:decide-pub-01` (`target/test-logs/decide-pub-01.jsonl`), `e2e:kpi-register` (`target/test-logs/kpi-register.jsonl`), `GATE-PUB-01` (`e2e:gate-pub-01`, `target/test-logs/gate-pub-01.jsonl`), `GATE-SUB-01`,
  `GATE-PIN-BUMP`, `GATE-LIFT-01`, `GATE-DATA-01` Arm A (`golden:lane-sink-matrix`; `verify-firewall --matrix
  arm-a`, `e2e:firewall-arm-a`, `target/test-logs/firewall-arm-a.jsonl`; no gate record is written), `GATE-DATA-01`
  Arms B, C, D (`verify-firewall --matrix arm-b|arm-c|arm-d`, `e2e:firewall-arms-bcd`,
  `target/test-logs/firewall-arm-{b,c,d}.jsonl`, `target/test-logs/firewall-arms-bcd.jsonl`; no gate record is
  written), `GATE-DOCSCHEMA-01`
  (`docschema`, `target/test-logs/docschema.jsonl`, `gate_records/GATE-DOCSCHEMA-01.toml`), `GATE-LAW-VERIFIER-00`
  (`check-verifier-route`, `target/test-logs/verifier-route.jsonl`, `gate_records/GATE-LAW-VERIFIER-00.toml`),
  `audit:evidence-bundle-m0` (`evidence-m0`, `evidence/M0.toml`, `target/test-logs/evidence-bundle-m0.jsonl`,
  `gate_records/AUDIT-EVIDENCE-BUNDLE-M0.toml`), `audit:ingest-airlock` (`check-airlock`, `e2e:ingest-airlock`,
  `registries/airlocks.toml`, `target/test-logs/ingest-airlock.jsonl`).

## Ingest producer binding

`check-airlock --inputs-only` checks the active M0 row, discovered bins, current ingest and S0
source closure, producer and sibling trees without launching a child. Adding `--verify-receipt FILE`
binds a canonical FMT-CLOSURE-1 receipt to those pins, the ingest Cargo.lock digest, command
environment, target and eligible rebuild host. Rebuild disagreement retains 529. Input drift
refuses 514. `evidence-m0 --inspect` exposes this source check and whether the recorded audit
pins still agree. These checks leave binary comparison, artifact reopening and independent
verification separate. The seven steps of `e2e:ingest-readmission` require an eligible host
and a matched binary and crossing. The measurement path remains available for stale inputs.

`stack::compute_ingest_closure_digest` independently reads the complete ingest/S0 source closure
and uses the same pure S0 fingerprint codec as the ingest build script. Unreadable or missing
inputs and symlinks fail with `513`; `verify_ingest_crossing_producer` checks a supplied independent
expected fingerprint against a crossing header and refuses `514` (exit 8) on mismatch. This check
does not replace the crossing reader's seal/CAS validation or provide airlock admission by itself;
`check-airlock` applies it to the crossing the admitted binary writes (`airlock::verify_control_producer`). Archived
week-1 replay names its historical producer explicitly and never rewrites the frozen capture.

## Split or Retirement Condition

`doctor_law` drives the registered `e2e:doctor-law` script inside the shared public Sim sandbox.
Its inputs are three explicitly synthetic source captures and an Assumed holding edition; its
outputs are actual `fdcare doctor --component law_pack` envelopes and the shared
`target/test-logs/doctor-law.jsonl` log. The script verifies no changes, exactly one changed source,
restoration, preservation of original CAS bytes and edition contents, and refusal `251` (exit 8)
when a retained capture is corrupted. Every source carries `CaptureStatus::Fixture`; the driver
performs no network fetch, independent legal verification, edition review or packet invalidation.

- **Permanent repository tooling crate:** Never retired and never shipped as a runtime binary. Internal submodules
  expand per WP-02 / WP-05 / e2e harness beads without adding new tooling crates.
