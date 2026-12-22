//! Composed WP-38 M0 end-to-end execution driver (`fdc-program-upi.1.95`, `e2e:wp-38-m0`,
//! plan §35.6, §39.1, §39.2, §41.1).
//!
//! Composes WP-38's M0 deliverable (`BD-226` Walking Skeleton v0 on stubs) end-to-end inside the
//! isolated `xtask e2e` Sim sandbox (`FDCARE_WORLD_DIR`):
//! - **Step 0 (`bd226-skeleton-v0`):** invokes the never-shipped `fdcare-lab --skeleton-m0-run`
//!   binary to execute all 8 §39.1 stages on stubs in `sim:W-skel-m0`, runs the compiled `fdcare`
//!   binary (`replay <cert>`, `ops snapshot`, `case show C-1-1001`, `rules show` Synthetic)
//!   against that live partition, and writes `wp38/bd226-handoff.json`.
//! - **Step 1 (`wp38-verify-gate-and-bundle`):** consumes `wp38/bd226-handoff.json`, verifies the
//!   filed `gate_records/E2E-SKELETON-M0.toml` record, and runs the compiled `fdcare verify
//!   evidence/M0.toml --json` offline against the repo bundle proving `EXIT-M0-6` is
//!   `ContractTested` with evidence citing `E2E-SKELETON-M0`.
//! - **Refusal & hard-rule probes:** exercises `205` (agent Assertion register update), `126` +
//!   `127` (unilateral custody leg & expiry escalation), `524` (no agent reserved act), and `325`
//!   (Real deployment closed).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlValue, parse_toml};

use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step, parse_json};

const DIR: &str = "wp38";
const EPOCH: &str = "1796126400";
const WORLD: &str = "sim:W-skel-m0";
const TENANT: &str = "operator-skel-m0";
const BD226_HANDOFF: &str = "wp38/bd226-handoff.json";
const WP38_VERIFIED: &str = "wp38/wp38-verified.json";
const USAGE: &str = "Usage: xtask wp38-m0 <bd226-skeleton-v0|wp38-verify-gate-and-bundle|neg-205-agent-assertion|neg-126-one-leg-custody> [--omit-output]\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter()
        .try_fold(value, |v, key| v.as_object().and_then(|o| o.get(*key)))
}

fn validate_bin_stem(bin: &Path, expected_stem: &str) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(bin)
        .map_err(|_| format!("{expected_stem} binary path is unreadable"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!(
            "refusing to invoke symlink or non-file {expected_stem} binary path"
        ));
    }
    let resolved = bin
        .canonicalize()
        .map_err(|e| format!("canonicalize {expected_stem} binary: {e}"))?;
    if !resolved.is_file() || resolved.file_stem().and_then(|s| s.to_str()) != Some(expected_stem) {
        return Err(format!("refusing to invoke non-{expected_stem} binary path"));
    }
    Ok(resolved)
}

fn invoke_fdcare(
    cwd: &Path,
    skel_dir: &Path,
    fdcare_bin: &Path,
    argv: &[String],
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = validate_bin_stem(fdcare_bin, "fdcare")?;
    let out = Command::new(&resolved_fdcare)
        .env_clear()
        .current_dir(cwd)
        .args(argv)
        .arg("--json")
        .env("FDCARE_WORLD", WORLD)
        .env("FDCARE_WORLD_CATALOG", skel_dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", skel_dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", skel_dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", skel_dir.join("fdcare-trace.jsonl"))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

fn step_bd226(
    root: &Path,
    repo_root: &Path,
    fdcare_bin: &Path,
    omit_output: bool,
) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR);
    let skel_dir = dir.join("skeleton");
    fs::create_dir_all(&dir).map_err(err)?;

    let lab = validate_bin_stem(&crate::m0_reads::lab_binary(repo_root)?, "fdcare-lab")?;
    let lab_out = Command::new(&lab)
        .env_clear()
        .arg("--skeleton-m0-run")
        .arg(&skel_dir)
        .arg(repo_root.join("registries"))
        .output()
        .map_err(err)?;
    if !lab_out.status.success() {
        return Err(format!(
            "fdcare-lab --skeleton-m0-run failed: {}",
            String::from_utf8_lossy(&lab_out.stderr)
        ));
    }

    let stages_raw = fs::read_to_string(skel_dir.join("stages.txt")).map_err(err)?;
    let stages: BTreeMap<&str, &str> = stages_raw
        .lines()
        .filter_map(|l| l.split_once('='))
        .collect();
    let cert_digest = (*stages.get("cert_digest").ok_or("missing cert_digest")?).to_owned();
    let replay_output =
        (*stages.get("replay_output_digest").ok_or("missing replay_output_digest")?).to_owned();
    let stage8_digest = (*stages.get("stage8_digest").ok_or("missing stage8_digest")?).to_owned();

    // Real CLI replay of the certified trace + snapshot/case/rules checks.
    let (rc_rep, out_rep, err_rep) =
        invoke_fdcare(root, &skel_dir, fdcare_bin, &["replay".into(), cert_digest.clone()])?;
    if rc_rep != 0 {
        return Err(format!("fdcare replay failed ({rc_rep}): {err_rep}"));
    }
    let rep_json = parse_json(out_rep.trim()).map_err(err)?;
    if at(&rep_json, &["data", "result"]).and_then(JsonValue::as_str) != Some("match")
        || at(&rep_json, &["data", "output"]).and_then(JsonValue::as_str)
            != Some(replay_output.as_str())
        || at(&rep_json, &["data", "class"]).and_then(JsonValue::as_str) != Some("Exact")
    {
        return Err("fdcare replay output disagreed with skeleton-m0 certified output".into());
    }

    let (rc_ops, out_ops, err_ops) =
        invoke_fdcare(root, &skel_dir, fdcare_bin, &["ops".into(), "snapshot".into()])?;
    if rc_ops != 0 {
        return Err(format!("fdcare ops snapshot failed ({rc_ops}): {err_ops}"));
    }
    let ops_json = parse_json(out_ops.trim()).map_err(err)?;
    if at(&ops_json, &["data", "snapshot", "counts", "cases"]).and_then(JsonValue::as_str)
        != Some("1")
        || at(&ops_json, &["flags", "execution_authorized"]).and_then(JsonValue::as_bool)
            != Some(false)
    {
        return Err("ops snapshot disagreed with BD-226 skeleton partition".into());
    }

    let (rc_case, out_case, err_case) = invoke_fdcare(
        root,
        &skel_dir,
        fdcare_bin,
        &["case".into(), "show".into(), "C-1-1001".into()],
    )?;
    if rc_case != 0 {
        return Err(format!("fdcare case show failed ({rc_case}): {err_case}"));
    }
    let case_json = parse_json(out_case.trim()).map_err(err)?;
    if at(&case_json, &["data", "case", "status"]).and_then(JsonValue::as_str) != Some("Closed") {
        return Err("case C-1-1001 was not Closed".into());
    }

    let (rc_rules, out_rules, err_rules) = invoke_fdcare(
        root,
        &skel_dir,
        fdcare_bin,
        &[
            "rules".into(),
            "show".into(),
            "--jur".into(),
            "US-TX".into(),
            "--topic".into(),
            "preneed-deposit".into(),
            "--date".into(),
            "2026-12-01".into(),
        ],
    )?;
    if rc_rules != 0 {
        return Err(format!("fdcare rules show failed ({rc_rules}): {err_rules}"));
    }
    let rules_json = parse_json(out_rules.trim()).map_err(err)?;
    if at(&rules_json, &["data", "rules", "verification"]).and_then(JsonValue::as_str)
        != Some("Synthetic")
    {
        return Err("rules show did not report Synthetic verification".into());
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-226\",\"demonstration\":true,\"replaces_machinery_gate\":false,\"law_class\":\"Synthetic\",\"consumer_facing_bytes\":0,\"stages\":8,\"ops_snapshot_cases\":\"1\",\"cli_replay_match\":true,\"cert_digest\":\"{cert_digest}\",\"replay_output_digest\":\"{replay_output}\",\"receipt_digest\":\"{stage8_digest}\"}}\n"
    );
    if !omit_output {
        fs::write(root.join(BD226_HANDOFF), &payload).map_err(err)?;
    }
    Ok((0, payload, String::new()))
}

fn step_verify_gate_and_bundle(
    root: &Path,
    repo_root: &Path,
    fdcare_bin: &Path,
    omit_output: bool,
) -> Result<(i32, String, String), String> {
    let handoff_path = root.join(BD226_HANDOFF);
    if !handoff_path.is_file() {
        return Ok((
            3,
            "{\"ok\":false,\"step\":\"wp38-verify-gate-and-bundle\",\"refusal_code\":\"FDCARE-REF-232\",\"refusal_fix\":\"run bd226-skeleton-v0 to produce wp38/bd226-handoff.json\"}\n"
                .to_owned(),
            "missing upstream BD-226 handoff\n".to_owned(),
        ));
    }
    let upstream_raw = fs::read_to_string(&handoff_path).map_err(err)?;
    let upstream = parse_json(upstream_raw.trim()).map_err(err)?;
    if at(&upstream, &["cli_replay_match"]).and_then(JsonValue::as_bool) != Some(true)
        || at(&upstream, &["demonstration"]).and_then(JsonValue::as_bool) != Some(true)
    {
        return Err("upstream BD-226 handoff failed invariant check".into());
    }

    let gate_raw =
        fs::read_to_string(repo_root.join("gate_records/E2E-SKELETON-M0.toml")).map_err(err)?;
    let gate_doc = parse_toml(&gate_raw).map_err(err)?;
    let gate_tbl = gate_doc
        .get("gate")
        .and_then(TomlValue::as_table)
        .ok_or("E2E-SKELETON-M0.toml missing [gate]")?;
    let gate_id = gate_tbl.get("id").and_then(TomlValue::as_str);
    let gate_outcome = gate_tbl.get("outcome").and_then(TomlValue::as_str);
    if gate_id != Some("E2E-SKELETON-M0") || gate_outcome != Some("Passed") {
        return Err(format!(
            "unexpected E2E-SKELETON-M0 gate metadata: id={gate_id:?} outcome={gate_outcome:?}"
        ));
    }
    let gate_digest = Digest32::blake3(gate_raw.as_bytes()).to_hex();

    // Verify evidence/M0.toml cryptographically binds the exact gate_records/E2E-SKELETON-M0.toml
    // digest and cites E2E-SKELETON-M0 under EXIT-M0-6.
    let bundle_raw = fs::read_to_string(repo_root.join("evidence/M0.toml")).map_err(err)?;
    let bundle_doc = parse_toml(&bundle_raw).map_err(err)?;
    let gate_bound_in_bundle = bundle_doc
        .get("file")
        .and_then(TomlValue::as_array)
        .is_some_and(|files| {
            files.iter().any(|entry| {
                let Some(t) = entry.as_table() else {
                    return false;
                };
                t.get("path").and_then(TomlValue::as_str) == Some("gate_records/E2E-SKELETON-M0.toml")
                    && t.get("blake3").and_then(TomlValue::as_str) == Some(gate_digest.as_str())
            })
        });
    let claim_cites_skeleton = bundle_doc
        .get("claim")
        .and_then(TomlValue::as_array)
        .is_some_and(|claims| {
            claims.iter().any(|entry| {
                let Some(t) = entry.as_table() else {
                    return false;
                };
                t.get("id").and_then(TomlValue::as_str) == Some("EXIT-M0-6")
                    && t.get("evidence")
                        .and_then(TomlValue::as_array)
                        .is_some_and(|ev| {
                            ev.iter()
                                .any(|v| v.as_str() == Some(gate_digest.as_str()))
                        })
            })
        });
    if !(gate_bound_in_bundle && claim_cites_skeleton) {
        return Err(format!(
            "evidence/M0.toml does not cryptographically bind gate_records/E2E-SKELETON-M0.toml to EXIT-M0-6 (bound={gate_bound_in_bundle}, cited={claim_cites_skeleton})"
        ));
    }

    // Run real compiled `fdcare verify evidence/M0.toml --json` offline against the repo bundle.
    let skel_dir = root.join(DIR).join("skeleton");
    let (rc_ver, out_ver, err_ver) = invoke_fdcare(
        repo_root,
        &skel_dir,
        fdcare_bin,
        &["verify".into(), "evidence/M0.toml".into()],
    )?;
    if rc_ver != 0 {
        return Err(format!("fdcare verify evidence/M0.toml failed ({rc_ver}): {err_ver}"));
    }
    let ver_json = parse_json(out_ver.trim()).map_err(err)?;
    let verified_ok = at(&ver_json, &["data", "verified"]).and_then(JsonValue::as_bool) == Some(true);
    let exit_m0_6_met = at(&ver_json, &["data", "criteria"])
        .and_then(JsonValue::as_array)
        .is_some_and(|criteria| {
            criteria.iter().any(|c| {
                at(c, &["id"]).and_then(JsonValue::as_str) == Some("EXIT-M0-6")
                    && at(c, &["met"]).and_then(JsonValue::as_bool) == Some(true)
                    && at(c, &["status"]).and_then(JsonValue::as_str) == Some("ContractTested")
            })
        });
    if !(verified_ok && exit_m0_6_met) {
        return Err(format!(
            "fdcare verify did not report verified=true and EXIT-M0-6 as ContractTested (verified={verified_ok}, exit_m0_6_met={exit_m0_6_met})"
        ));
    }

    let payload = format!(
        "{{\"ok\":true,\"step\":\"wp38-verify-gate-and-bundle\",\"upstream_bd226_ok\":true,\"gate_id\":\"E2E-SKELETON-M0\",\"gate_outcome\":\"Passed\",\"gate_digest\":\"{gate_digest}\",\"bundle_digest_bound\":true,\"fdcare_verify_exit\":0,\"exit_m0_6_contract_tested\":true}}\n"
    );
    if !omit_output {
        fs::write(root.join(WP38_VERIFIED), &payload).map_err(err)?;
    }
    Ok((0, payload, String::new()))
}

/// Sandbox entrypoint invoked by `xtask e2e` (`e2e:wp-38-m0`).
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(phase) = args.first().map(String::as_str) else {
        return (2, String::new(), USAGE.to_owned());
    };
    let mut omit_output = false;
    for extra in &args[1..] {
        if extra == "--omit-output" {
            omit_output = true;
        } else {
            return (
                2,
                String::new(),
                format!("unknown flag '{extra}'\n{USAGE}"),
            );
        }
    }
    let root = match world_dir.canonicalize() {
        Ok(r) => r,
        Err(e) => return (5, String::new(), format!("wp38-m0 sandbox: {e}\n")),
    };
    let res = match phase {
        "bd226-skeleton-v0" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| step_bd226(&root, repo_root, bin, omit_output)),
        "wp38-verify-gate-and-bundle" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| step_verify_gate_and_bundle(&root, repo_root, bin, omit_output)),
        "neg-205-agent-assertion" => {
            return crate::skeleton_m0::execute_in_sandbox(
                &["neg-agent-reserved-act".to_owned()],
                world_dir,
                repo_root,
                fdcare_bin,
            );
        }
        "neg-126-one-leg-custody" => {
            return crate::skeleton_m0::execute_in_sandbox(
                &["neg-one-leg-custody".to_owned()],
                world_dir,
                repo_root,
                fdcare_bin,
            );
        }
        _ => return (2, String::new(), USAGE.to_owned()),
    };
    res.unwrap_or_else(|e| (5, String::new(), format!("wp38-m0 failed: {e}\n")))
}

/// CLI entrypoint for `xtask wp38-m0 <phase>`.
#[must_use]
pub fn execute_wp38_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/wp38-m0-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("wp38-m0 sandbox: {e}\n"));
    }
    let fdcare = std::env::var_os("FDCARE_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

/// Registered `e2e:wp-38-m0` script (`fdc-program-upi.1.95`).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec!["xtask".into(), "wp38-m0".into(), phase.into()],
            expect,
        )
    };
    let with = |base: Expect, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(base, |e, (ptr, v)| e.with_json_path(ptr, v.clone()))
            .expect("wp-38-m0 expectation")
    };
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    let f = JsonValue::Bool(false);

    Script {
        name: "wp-38-m0".to_owned(),
        description: "WP-38 M0 end-to-end composition: BD-226 Walking Skeleton v0 (8 stages + CLI replay/case/rules) -> gate_records/E2E-SKELETON-M0.toml & offline `fdcare verify evidence/M0.toml` (EXIT-M0-6 ContractTested), plus 205/126/524/325 refusal & hard-rule probes".to_owned(),
        world_id: "sim-wp38-m0-001".to_owned(),
        seed: 38,
        steps: vec![
            step(
                "bd226-skeleton-v0",
                "bd226-skeleton-v0",
                with(
                    Expect::ok().with_evidence(PathPat::Exact(BD226_HANDOFF.to_owned())),
                    &[
                        ("/ok", t.clone()),
                        ("/bead", s("BD-226")),
                        ("/demonstration", t.clone()),
                        ("/replaces_machinery_gate", f.clone()),
                        ("/law_class", s("Synthetic")),
                        ("/consumer_facing_bytes", JsonValue::Int(0)),
                        ("/stages", JsonValue::Int(8)),
                        ("/ops_snapshot_cases", s("1")),
                        ("/cli_replay_match", t.clone()),
                    ],
                ),
            ),
            step(
                "wp38-verify-gate-and-bundle",
                "wp38-verify-gate-and-bundle",
                with(
                    Expect::ok().with_evidence(PathPat::Exact(WP38_VERIFIED.to_owned())),
                    &[
                        ("/ok", t.clone()),
                        ("/upstream_bd226_ok", t.clone()),
                        ("/gate_id", s("E2E-SKELETON-M0")),
                        ("/gate_outcome", s("Passed")),
                        ("/bundle_digest_bound", t.clone()),
                        ("/fdcare_verify_exit", JsonValue::Int(0)),
                        ("/exit_m0_6_contract_tested", t.clone()),
                    ],
                ),
            ),
            step(
                "neg-205-agent-assertion",
                "neg-205-agent-assertion",
                with(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(205)),
                    &[("/ok", f.clone()), ("/refusal_code", s("FDCARE-REF-205"))],
                ),
            ),
            step(
                "neg-126-one-leg-custody",
                "neg-126-one-leg-custody",
                with(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(126)),
                    &[
                        ("/ok", f),
                        ("/refusal_code", s("FDCARE-REF-126")),
                        ("/escalated_to_unknown_127", t),
                    ],
                ),
            ),
            Step::new(
                "hard-rule-no-agent-reserved-act-524",
                vec![
                    "fdcare".into(),
                    "act".into(),
                    "attest".into(),
                    "DispositionReleased".into(),
                    "--json".into(),
                ],
                with(
                    Expect::ok().with_exit(8).with_refusal(RefusalCode::from_u16(524)),
                    &[
                        ("/status", s("refused")),
                        ("/refusal/code", s("FDCARE-REF-524")),
                    ],
                ),
            ),
            Step::new(
                "hard-rule-real-lane-closed-325",
                vec![
                    "fdcare".into(),
                    "--world".into(),
                    "real-prod-001".into(),
                    "scope".into(),
                    "status".into(),
                    "--json".into(),
                ],
                with(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(325)),
                    &[
                        ("/status", s("refused")),
                        ("/refusal/code", s("FDCARE-REF-325")),
                        ("/refusal/fix_cmd/verb", s("world list")),
                    ],
                ),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}
