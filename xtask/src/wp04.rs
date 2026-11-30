//! Composed WP-04 M0 end-to-end execution driver (`fdc-program-upi.1.82`, `e2e:wp-04-m0`,
//! plan §29.1, §29.5–§29.9, §41.1).
//!
//! `xtask` lives in layer `T` and never depends on `fdcare-runtime` or `asupersync`
//! (`INV-CX-1`, `GATE-SUB-01`). This driver therefore composes all seven WP-04 M0 beads
//! end to end inside the isolated `xtask e2e` Sim sandbox (`FDCARE_WORLD_DIR`) by invoking
//! the compiled never-shipped `fdcare-lab` binary (`crates/fdcare-runtime/lab/main.rs`)
//! out-of-process together with `xtask::features` (`BD-021`) and `fdcare_world::authz`
//! (hard-rule `340` probe), chaining real on-disk JSON handoff artifacts under `wp04/`:
//! - **BD-011 (`bd011-single-cx`):** `franken-stack.lock` + `Cargo.lock` single `asupersync =0.7.0`
//!   id, §29.6 region tree with zero `RANDOM`, `SingleCxRegistry` (`active_cx_roots == 1`),
//!   `Cx`-free `KernelCtl` cancellation bridge on `kernel-core-exact`, explicit `ServiceHandles`
//!   isolation, and `GATE-SUB-01` record -> `wp04/bd011-single-cx.json`.
//! - **BD-021 (`bd021-features`):** consumes `wp04/bd011-single-cx.json`, runs live
//!   `xtask::features::check_features` proving `production == lab == cargo_test ==
//!   ["process", "slim-runtime-profile"]` with `default_features = false` and pin parity with
//!   BD-011 -> `wp04/bd021-features.json`.
//! - **BD-023 (`bd023-sec`):** consumes `wp04/bd011-single-cx.json` + `wp04/bd021-features.json`,
//!   runs `GATE-AS-SEC-01 (a)–(f)` at `0.7.0` with explicit `sec_variant` (`"offline_net_denied"`
//!   inside `xtask e2e`, `"full"` standalone) and 12 fed oracles -> `wp04/bd023-sec.json`.
//! - **BD-013 (`bd013-lab`):** consumes `wp04/bd023-sec.json`, verifies exact 12 fed oracle roster,
//!   zero `#[lab_test]`, `fdcare-lab` exclusion from shipped release artifacts, and fresh
//!   `LabRuntime` execution across `a1`/`a2`/`b`/`sec` -> `wp04/bd013-lab.json`.
//! - **BD-014 (`bd014-a1`):** consumes `wp04/bd013-lab.json`, enumerates all 384 await points,
//!   drives 5 live cancel+panic seeds with zero `catch_unwind` and checks `GATE-AS-RUN-01 [a1]` ->
//!   `wp04/bd014-a1.json`.
//! - **BD-015 (`bd015-a2`):** consumes `wp04/bd014-a1.json`, drives 6 live kill+recovery seeds
//!   covering all 3 fault kinds (`torn_write`, `fsync_error`, `enospc`), prefix-corruption `235`
//!   quarantine, and checks `GATE-AS-RUN-01 [a2]` -> `wp04/bd015-a2.json`.
//! - **BD-016 (`bd016-composed`):** consumes ALL six upstream handoff artifacts and drives ONE
//!   unified `SingleCxComposedReport` (`sec` + `KernelCtl` + `a1` + `a2` + `b` + 12 fed oracles)
//!   under ONE `LabRuntime` and ONE root `ProcessRegion(fdcare)` `Cx<ProcessCaps>` plus all five
//!   `EpisodeRegion` lifecycle scenarios -> `wp04/bd016-composed.json`.
//! - **Cross-component & per-refusal negatives:** `510` (second root `Cx` + duplicate lock),
//!   `511` (stray `Cx` outside runtime), `512` (feature parity drift), `513` (stack lock drift),
//!   `518` (child region outlives episode + `task_leak`/`quiescence` oracle catch), `519` (legacy
//!   XOR macaroon caveat), `235` (committed-prefix corruption quarantine), plus hard-rule probes
//!   `340` (`ReservedActByAgent`) and `325` (`Real closed`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::acts::{AgentActionClass, AgentEffect, ReservedActRegistry};
use fdcare_core::ids::{Digest32, RemainsUnitId, SubjectId, WorldInstance, WorldKind, WorldRef};
use fdcare_world::authz::{AuthzEngine, VecAuthzTraceSink};

use crate::e2e::log::{JsonValue, parse_json};
use crate::features::{check_features, execute_check_features_subcommand_in_sandbox};
use crate::lab::{LAB_BIN_NAME, lab_subbuild_target_dir, resolve_or_build_fdcare_lab_bin};

/// Resolve (or rebuild if stale relative to `wp04_composed.rs`) the compiled never-shipped
/// `fdcare-lab` binary for WP-04 composed execution.
pub fn resolve_or_build_fdcare_lab_bin_for_wp04(repo_root: &Path) -> Result<PathBuf, String> {
    for key in [
        "CARGO_BIN_EXE_fdcare_lab",
        "CARGO_BIN_EXE_fdcare-lab",
        "FDCARE_LAB_BIN",
    ] {
        if let Some(raw) = std::env::var_os(key) {
            let p = PathBuf::from(raw);
            if p.is_file() {
                return Ok(p);
            }
        }
    }

    let resolved = resolve_or_build_fdcare_lab_bin(repo_root)?;
    if wp04_lab_binary_is_fresh(&resolved, repo_root) {
        return Ok(resolved);
    }

    let net_denied = std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1");
    if net_denied {
        return Ok(resolved);
    }

    let subbuild_dir = lab_subbuild_target_dir(repo_root);
    let mut cmd = Command::new("cargo");
    cmd.env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .args(["build", "--offline", "--locked", "-j", "1"])
        .arg("--target-dir")
        .arg(&subbuild_dir)
        .args(["-p", "fdcare-runtime", "--bin", LAB_BIN_NAME])
        .current_dir(repo_root);
    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke `cargo build` for `{LAB_BIN_NAME}`: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "`cargo build` for `{LAB_BIN_NAME}` exited with {}: {}",
            out.status,
            stderr.trim()
        ));
    }

    let exe_name = if cfg!(windows) {
        format!("{LAB_BIN_NAME}.exe")
    } else {
        LAB_BIN_NAME.to_owned()
    };
    let built = subbuild_dir.join("debug").join(&exe_name);
    if built.is_file() {
        Ok(built)
    } else {
        resolve_or_build_fdcare_lab_bin(repo_root)
    }
}

fn wp04_lab_binary_is_fresh(bin_path: &Path, repo_root: &Path) -> bool {
    let Ok(bin_mtime) = fs::metadata(bin_path).and_then(|m| m.modified()) else {
        return false;
    };
    let sources = [
        repo_root.join("crates/fdcare-runtime/Cargo.toml"),
        repo_root.join("crates/fdcare-runtime/lab/main.rs"),
        repo_root.join("crates/fdcare-runtime/src/lib.rs"),
        repo_root.join("crates/fdcare-runtime/src/lab.rs"),
        repo_root.join("crates/fdcare-runtime/src/wp04_composed.rs"),
        repo_root.join("crates/fdcare-runtime/src/lab_a1.rs"),
        repo_root.join("crates/fdcare-runtime/src/lab_a2.rs"),
        repo_root.join("crates/fdcare-runtime/src/lab_b.rs"),
        repo_root.join("crates/fdcare-runtime/src/sec.rs"),
        repo_root.join("crates/fdcare-runtime/src/regions.rs"),
        repo_root.join("crates/fdcare-runtime/src/guards.rs"),
    ];
    for src in sources {
        if let Ok(src_mtime) = fs::metadata(&src).and_then(|m| m.modified())
            && src_mtime > bin_mtime
        {
            return false;
        }
    }
    true
}

// ============================================================================
// CLI Entry Points (`xtask wp04-m0 <step> ...`)
// ============================================================================

/// Execute `xtask wp04-m0 <step> ...` reading sandbox env vars (`FDCARE_WORLD_DIR`,
/// `FDCARE_WORLD_ID`, `FDCARE_SEED`, `FDCARE_E2E_NET_DENIED`).
#[must_use]
pub fn execute_wp04_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp04-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "sim-wp04-m0-001".to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(4);
    let force_net_denied = std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1");

    execute_wp04_subcommand_in_sandbox(
        args,
        repo_root,
        &world_dir,
        &world_id,
        seed,
        force_net_denied,
    )
}

/// Execute `xtask wp04-m0 <step> ...` against an explicit isolated sandbox directory,
/// synthetic Sim `world_id`, deterministic `seed`, and offline network-denial posture.
#[must_use]
pub fn execute_wp04_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
    force_net_denied: bool,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), wp04_usage());
    };
    let rest = &args[1..];
    match step {
        "-h" | "--help" | "help" => (0, wp04_usage(), String::new()),
        "bd011-single-cx" => forward_lab_step(
            "bd011-single-cx",
            rest,
            &[],
            "wp04/bd011-single-cx.json",
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "bd021-features" => step_bd021_features(rest, repo_root, world_dir, world_id, seed),
        "bd023-sec" => forward_lab_step(
            "bd023-sec",
            rest,
            &[
                ("--single-cx", "wp04/bd011-single-cx.json"),
                ("--features", "wp04/bd021-features.json"),
            ],
            "wp04/bd023-sec.json",
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "bd013-lab" => forward_lab_step(
            "bd013-lab",
            rest,
            &[("--sec", "wp04/bd023-sec.json")],
            "wp04/bd013-lab.json",
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "bd014-a1" => forward_lab_step(
            "bd014-a1",
            rest,
            &[("--lab", "wp04/bd013-lab.json")],
            "wp04/bd014-a1.json",
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "bd015-a2" => forward_lab_step(
            "bd015-a2",
            rest,
            &[("--a1", "wp04/bd014-a1.json")],
            "wp04/bd015-a2.json",
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "bd016-composed" => forward_lab_step(
            "bd016-composed",
            rest,
            &[
                ("--single-cx", "wp04/bd011-single-cx.json"),
                ("--features", "wp04/bd021-features.json"),
                ("--sec", "wp04/bd023-sec.json"),
                ("--lab", "wp04/bd013-lab.json"),
                ("--a1", "wp04/bd014-a1.json"),
                ("--a2", "wp04/bd015-a2.json"),
            ],
            "wp04/bd016-composed.json",
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "neg-second-cx" => forward_lab_neg(
            "second-cx",
            rest,
            &[("--single-cx", "wp04/bd011-single-cx.json")],
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "neg-cx-outside-runtime" => forward_lab_neg(
            "cx-outside-runtime",
            rest,
            &[],
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "neg-feature-drift-512" => {
            let scratch = world_dir.join("wp04-feat-neg");
            execute_check_features_subcommand_in_sandbox(
                &[
                    "--planted".to_owned(),
                    "lab-extra-feature".to_owned(),
                    "--json".to_owned(),
                ],
                repo_root,
                &scratch,
            )
        }
        "neg-stack-lock-drift" => forward_lab_neg(
            "stack-lock-drift",
            rest,
            &[],
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "neg-region-outlives-episode" => forward_lab_neg(
            "region-outlives-episode",
            rest,
            &[("--composed", "wp04/bd016-composed.json")],
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "neg-legacy-caveat" => forward_lab_neg(
            "legacy-caveat",
            rest,
            &[],
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "neg-prefix-corrupt-235" => forward_lab_neg(
            "prefix-corrupt-235",
            rest,
            &[],
            repo_root,
            world_dir,
            world_id,
            seed,
            force_net_denied,
        ),
        "refuse-340" => step_refuse_340(repo_root, world_id),
        "refuse-325" => step_refuse_325(repo_root, seed, force_net_denied),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp04-m0` step '{other}'\n{}", wp04_usage()),
        ),
    }
}

fn wp04_usage() -> String {
    "Usage: xtask wp04-m0 <bd011-single-cx|bd021-features|bd023-sec|bd013-lab|bd014-a1|bd015-a2|bd016-composed|neg-second-cx|neg-cx-outside-runtime|neg-feature-drift-512|neg-stack-lock-drift|neg-region-outlives-episode|neg-legacy-caveat|neg-prefix-corrupt-235|refuse-340|refuse-325> [flags]\n"
        .to_owned()
}

fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn resolve_sandbox_rel(world_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.trim().is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains("..")
    {
        return Err(format!("unsafe sandbox-relative path '{rel}'"));
    }
    Ok(world_dir.join(rel))
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn refusal_json_and_err(
    code: u16,
    name: &str,
    exit_code: i32,
    fix: &str,
    extra_fields: &str,
    detail: &str,
) -> (i32, String, String) {
    let extra = if extra_fields.is_empty() {
        String::new()
    } else {
        format!(",{extra_fields}")
    };
    let stdout = format!(
        "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{code}\",\"refusal_name\":\"{}\",\"exit_code\":{exit_code},\"refusal_fix\":\"{}\"{extra}}}\n",
        json_escape(name),
        json_escape(fix),
    );
    let stderr = format!("FDCARE-REF-{code} {name} (exit {exit_code}): {detail} [fix: {fix}]\n");
    (exit_code, stdout, stderr)
}

// ============================================================================
// Out-of-Process `fdcare-lab` Forwarding Helpers
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn forward_lab_step(
    step_name: &str,
    args: &[String],
    input_flags: &[(&str, &str)],
    default_out_rel: &str,
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
    force_net_denied: bool,
) -> (i32, String, String) {
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| default_out_rel.to_owned());
    let omit_output = has_flag(args, "--omit-output");
    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a sandbox-relative --out path without '..'",
                "",
                &detail,
            );
        }
    };

    let mut resolved_inputs: Vec<(&str, PathBuf)> = Vec::with_capacity(input_flags.len());
    for &(flag, default_rel) in input_flags {
        let rel = parse_flag(args, flag).unwrap_or_else(|| default_rel.to_owned());
        match resolve_sandbox_rel(world_dir, &rel) {
            Ok(p) => resolved_inputs.push((flag, p)),
            Err(detail) => {
                return refusal_json_and_err(
                    248,
                    "InvalidInput",
                    3,
                    "supply a sandbox-relative input path without '..'",
                    "",
                    &detail,
                );
            }
        }
    }

    let bin = match resolve_or_build_fdcare_lab_bin_for_wp04(repo_root) {
        Ok(p) => p,
        Err(detail) => {
            return (
                5,
                String::new(),
                format!("wp04-m0 {step_name} failed to locate `{LAB_BIN_NAME}`: {detail}\n"),
            );
        }
    };

    let mut cmd = Command::new(&bin);
    cmd.current_dir(repo_root)
        .arg("--wp04-step")
        .arg(step_name)
        .arg("--world-id")
        .arg(world_id)
        .arg("--seed")
        .arg(seed.to_string())
        .arg("--out")
        .arg(&out_full)
        .arg("--json");
    for (flag, path) in &resolved_inputs {
        cmd.arg(flag).arg(path);
    }
    if omit_output {
        cmd.arg("--omit-output");
    }
    if force_net_denied {
        cmd.env("FDCARE_E2E_NET_DENIED", "1");
    }

    spawn_lab_cmd(&bin, cmd)
}

#[allow(clippy::too_many_arguments)]
fn forward_lab_neg(
    neg_name: &str,
    args: &[String],
    optional_input_flags: &[(&str, &str)],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
    force_net_denied: bool,
) -> (i32, String, String) {
    let mut resolved_inputs: Vec<(&str, PathBuf)> = Vec::with_capacity(optional_input_flags.len());
    for &(flag, default_rel) in optional_input_flags {
        if let Some(rel) = parse_flag(args, flag) {
            match resolve_sandbox_rel(world_dir, &rel) {
                Ok(p) => resolved_inputs.push((flag, p)),
                Err(detail) => {
                    return refusal_json_and_err(
                        248,
                        "InvalidInput",
                        3,
                        "supply a sandbox-relative input path without '..'",
                        "",
                        &detail,
                    );
                }
            }
        } else if !default_rel.is_empty() {
            let candidate = world_dir.join(default_rel);
            if candidate.is_file() {
                resolved_inputs.push((flag, candidate));
            }
        }
    }

    let bin = match resolve_or_build_fdcare_lab_bin_for_wp04(repo_root) {
        Ok(p) => p,
        Err(detail) => {
            return (
                5,
                String::new(),
                format!("wp04-m0 neg-{neg_name} failed to locate `{LAB_BIN_NAME}`: {detail}\n"),
            );
        }
    };

    let mut cmd = Command::new(&bin);
    cmd.current_dir(repo_root)
        .arg("--wp04-neg")
        .arg(neg_name)
        .arg("--world-id")
        .arg(world_id)
        .arg("--seed")
        .arg(seed.to_string())
        .arg("--json");
    for (flag, path) in &resolved_inputs {
        cmd.arg(flag).arg(path);
    }
    if force_net_denied {
        cmd.env("FDCARE_E2E_NET_DENIED", "1");
    }

    spawn_lab_cmd(&bin, cmd)
}

fn spawn_lab_cmd(bin: &Path, mut cmd: Command) -> (i32, String, String) {
    match cmd.output() {
        Ok(out) => (
            out.status.code().unwrap_or(5),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ),
        Err(e) => (
            5,
            String::new(),
            format!("failed to spawn `{}`: {e}\n", bin.display()),
        ),
    }
}

// ============================================================================
// Step 2 (BD-021): Feature Parity Consuming BD-011's Single-Cx Pin Artifact
// ============================================================================

fn step_bd021_features(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let single_cx_rel =
        parse_flag(args, "--single-cx").unwrap_or_else(|| "wp04/bd011-single-cx.json".to_owned());
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| "wp04/bd021-features.json".to_owned());
    let omit_output = has_flag(args, "--omit-output");

    let single_cx_full = match resolve_sandbox_rel(world_dir, &single_cx_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid sandbox-relative --single-cx path",
                "",
                &detail,
            );
        }
    };
    let out_full = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid sandbox-relative --out path",
                "",
                &detail,
            );
        }
    };

    let raw_bd011 = match fs::read_to_string(&single_cx_full) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd011-single-cx-regions-kernelctl first to emit wp04/bd011-single-cx.json",
                &format!("\"missing_input\":\"{}\"", json_escape(&single_cx_rel)),
                &format!("missing upstream BD-011 handoff '{single_cx_rel}': {e}"),
            );
        }
    };
    let bd011_json = match parse_json(raw_bd011.trim()) {
        Ok(v) => v,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "re-run bd011-single-cx-regions-kernelctl",
                "",
                &format!("malformed BD-011 JSON '{single_cx_rel}': {e}"),
            );
        }
    };
    let bd011_version = json_obj_str(&bd011_json, "asupersync_version").unwrap_or("");
    let bd011_checksum = json_obj_str(&bd011_json, "asupersync_checksum").unwrap_or("");
    let bd011_digest = Digest32::blake3(raw_bd011.as_bytes()).to_hex();

    let receipt = match check_features(repo_root) {
        Ok(r) => r,
        Err(failures) => {
            let first = &failures[0];
            return refusal_json_and_err(
                512,
                "BannedDependency",
                first.exit_code,
                first.fix,
                &format!("\"rule\":\"{}\"", json_escape(first.rule)),
                &first.detail,
            );
        }
    };

    let matches_bd011_pin =
        receipt.asupersync_version == bd011_version && receipt.asupersync_checksum == bd011_checksum;
    let handoff_digest = Digest32::blake3(
        format!(
            "WP04-BD021-V1:{}:{}:{}",
            bd011_digest, receipt.unified_feature_set_digest, receipt.receipt_digest
        )
        .as_bytes(),
    )
    .to_hex();

    let prod_feats: Vec<String> = receipt.production.features.iter().cloned().collect();
    let lab_feats: Vec<String> = receipt.lab.features.iter().cloned().collect();
    let test_feats: Vec<String> = receipt.cargo_test.features.iter().cloned().collect();
    let ok = receipt.all_three_equal
        && receipt.ingest_closure_isolated
        && receipt.all_features_hits == 0
        && matches_bd011_pin;

    let payload = format!(
        "{{\"ok\":{ok},\"bead\":\"BD-021\",\"gate\":\"GATE-AS-RUN-01\",\"world_id\":\"{}\",\"seed\":{seed},\"asupersync_version\":\"{}\",\"asupersync_checksum\":\"{}\",\"all_three_equal\":{},\"default_features\":false,\"production_features\":{},\"lab_features\":{},\"cargo_test_features\":{},\"ingest_closure_isolated\":{},\"all_features_hits\":{},\"matches_bd011_pin\":{matches_bd011_pin},\"bd011_digest\":\"{bd011_digest}\",\"unified_feature_set_digest\":\"{}\",\"receipt_digest\":\"{}\",\"handoff_digest\":\"{handoff_digest}\"}}\n",
        json_escape(world_id),
        json_escape(&receipt.asupersync_version),
        json_escape(&receipt.asupersync_checksum),
        receipt.all_three_equal,
        json_str_array(&prod_feats),
        json_str_array(&lab_feats),
        json_str_array(&test_feats),
        receipt.ingest_closure_isolated,
        receipt.all_features_hits,
        json_escape(&receipt.unified_feature_set_digest),
        json_escape(&receipt.receipt_digest),
    );

    if !omit_output {
        if let Some(parent) = out_full.parent()
            && let Err(e) = fs::create_dir_all(parent)
        {
            return (
                5,
                String::new(),
                format!("failed to create wp04 feature dir: {e}\n"),
            );
        }
        if let Err(e) = fs::write(&out_full, payload.as_bytes()) {
            return (
                5,
                String::new(),
                format!("failed to write '{}': {e}\n", out_rel),
            );
        }
    }

    if ok {
        (0, payload, String::new())
    } else {
        (
            8,
            payload,
            "BD-021 feature parity did not match BD-011 pin\n".to_owned(),
        )
    }
}

fn json_obj_str<'a>(val: &'a JsonValue, key: &str) -> Option<&'a str> {
    match val {
        JsonValue::Object(map) => match map.get(key) {
            Some(JsonValue::Str(s)) => Some(s.as_str()),
            _ => None,
        },
        _ => None,
    }
}

fn json_str_array(items: &[String]) -> String {
    let quoted: Vec<String> = items
        .iter()
        .map(|s| format!("\"{}\"", json_escape(s)))
        .collect();
    format!("[{}]", quoted.join(","))
}

// ============================================================================
// Hard-Rule Probes (`340` ReservedActByAgent & `325` Real Closed)
// ============================================================================

fn load_live_authz_engine(repo_root: &Path) -> Result<AuthzEngine, String> {
    let acts_raw = fs::read_to_string(repo_root.join("registries/reserved_acts.toml"))
        .map_err(|e| format!("read registries/reserved_acts.toml: {e}"))?;
    let interlocks_raw = fs::read_to_string(repo_root.join("registries/interlocks.toml"))
        .map_err(|e| format!("read registries/interlocks.toml: {e}"))?;
    let registry = ReservedActRegistry::from_toml(&acts_raw, &interlocks_raw)
        .map_err(|e| format!("parse registries/reserved_acts.toml + interlocks.toml: {e}"))?;
    AuthzEngine::new(registry).map_err(|errs| format!("build AuthzEngine: {errs:?}"))
}

fn step_refuse_340(repo_root: &Path, world_id: &str) -> (i32, String, String) {
    let engine = match load_live_authz_engine(repo_root) {
        Ok(e) => e,
        Err(detail) => {
            return refusal_json_and_err(
                526,
                "RegistryIntegrity",
                8,
                "repair registries/reserved_acts.toml and registries/interlocks.toml",
                "",
                &detail,
            );
        }
    };
    let world_instance = match WorldInstance::mint(world_id) {
        Ok(w) => w,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid Sim world id",
                "",
                &e.to_string(),
            );
        }
    };
    let effect = AgentEffect {
        effect_id: Digest32::blake3(b"wp04-m0:agent-reserved-act-probe:DispositionReleased"),
        world: WorldRef::new(WorldKind::Sim, world_instance),
        action_class: AgentActionClass::R1,
        intent: "attempt-DispositionReleased".to_owned(),
        subject: SubjectId::Unit(RemainsUnitId::mint(1)),
        packet_digest: Digest32::blake3(b"wp04-m0:probe-packet"),
    };
    let mut sink = VecAuthzTraceSink::new();
    match engine.refuse_agent_reserved_act(
        &effect,
        "DispositionReleased",
        "US-TX",
        Some("retort"),
        &mut sink,
    ) {
        Err(refusal) => refusal_json_and_err(
            refusal.code(),
            "ReservedActByAgent",
            i32::from(refusal.exit_code()),
            &refusal.fix(),
            "\"act_id\":\"DispositionReleased\",\"stage\":\"retort\"",
            &refusal.to_string(),
        ),
        Ok(()) => (
            8,
            "{\"ok\":false,\"unexpected\":\"reserved act allowed\"}\n".to_owned(),
            "expected FDCARE-REF-340 ReservedActByAgent\n".to_owned(),
        ),
    }
}

fn step_refuse_325(repo_root: &Path, seed: u64, force_net_denied: bool) -> (i32, String, String) {
    let bin = match resolve_or_build_fdcare_lab_bin_for_wp04(repo_root) {
        Ok(p) => p,
        Err(detail) => {
            return (
                5,
                String::new(),
                format!("wp04-m0 refuse-325 failed to locate `{LAB_BIN_NAME}`: {detail}\n"),
            );
        }
    };
    let mut cmd = Command::new(&bin);
    cmd.current_dir(repo_root)
        .args([
            "--wp04-step",
            "bd011-single-cx",
            "--world-id",
            "real-prod-001",
            "--seed",
        ])
        .arg(seed.to_string())
        .arg("--json");
    if force_net_denied {
        cmd.env("FDCARE_E2E_NET_DENIED", "1");
    }
    spawn_lab_cmd(&bin, cmd)
}
