//! Composed WP-11 M0 end-to-end execution driver (`fdc-program-upi.1.89`, `e2e:wp-11-m0`,
//! plan §27.4–§27.17, §28.5, §41.1).
//!
//! Proves real on-disk composition across both M0 beads of WP-11 inside the isolated `xtask e2e`
//! Sim sandbox (`FDCARE_WORLD_DIR`), driving the compiled `fdcare` binary and real K-layer guards:
//! - **BD-008 (`fdcare-core::acts` + `fdcare-world::authz`):** validates all 41 Appendix J
//!   reserved acts (50 registry rows) and D5 objection interlock (`G-OBJECTION`, no expiry, not
//!   overridable), prepares a non-minting `ActPacketDraft` for `DispositionReleased` (`retort`),
//!   and writes `wp11/bd008-handoff.json`.
//! - **BD-057 (`fdcare-world::binding` + `fdcare world list|open|show`):** consumes
//!   `wp11/bd008-handoff.json`, enforces its `Sim` world ceiling against a fresh world catalog,
//!   drives the real compiled `fdcare` binary through `world list`, `world open sim:W-wp11`,
//!   `world show` (session resume), and `robot-docs reserved-acts` (cross-checked against BD-008's
//!   digest and count), and writes `wp11/bd057-handoff.json`.
//! - **Refusal & hard-rule steps:** exercises every refusal code introduced by BD-008 and BD-057
//!   (`340`, `332`, `317`, `118`, `345`, `308`, `329`, `524`, `325`).

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::acts::{AgentActionClass, AgentEffect, ReservedActRegistry};
use fdcare_core::ids::{
    CaseId, Digest32, RemainsUnitId, SubjectId, WorldInstance, WorldKind, WorldRef,
};
use fdcare_core::registry::{Milestone, canonical_digest, parse_toml};
use fdcare_world::authz::{ActPacketRequest, AuthzEngine, ObjectionCheckInput, VecAuthzTraceSink};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldOperation, WorldSelector};

use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step, parse_json};

const DIR: &str = "wp11";
const EPOCH: &str = "1796126400";
const BD008_HANDOFF: &str = "wp11/bd008-handoff.json";
const BD057_HANDOFF: &str = "wp11/bd057-handoff.json";
const USAGE: &str = "Usage: xtask wp11-m0 <bd008-reserved-act-seed|bd057-world-binding|neg-340-reserved-act|neg-332-objection|neg-317-hard-item|neg-118-unrecognized-authority|neg-345-unbound|neg-308-mismatch|neg-329-readonly|neg-524-replay-ceiling> [--omit-output]\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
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

fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter()
        .try_fold(value, |v, key| v.as_object().and_then(|o| o.get(*key)))
}

fn validate_fdcare_bin(fdcare_bin: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(fdcare_bin).map_err(|_| "fdcare binary path is unreadable")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("refusing to invoke symlink or non-file fdcare binary path".into());
    }
    let resolved = fdcare_bin
        .canonicalize()
        .map_err(|e| format!("canonicalize fdcare binary: {e}"))?;
    if !resolved.is_file() || resolved.file_stem().and_then(|s| s.to_str()) != Some("fdcare") {
        return Err("refusing to invoke non-fdcare binary path".into());
    }
    Ok(resolved)
}

fn invoke_fdcare(
    root: &Path,
    fdcare_bin: &Path,
    argv: &[&str],
    world_env: Option<&str>,
    session_file: &Path,
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = validate_fdcare_bin(fdcare_bin)?;
    let dir = root.join(DIR);
    let mut cmd = Command::new(&resolved_fdcare);
    cmd.env_clear()
        .current_dir(root)
        .args(argv)
        .arg("--json")
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .env("FDCARE_WORLD_CATALOG", dir.join("worlds.toml"))
        .env("FDCARE_SESSION", session_file)
        .env("FDCARE_TRACE_LOG", dir.join("fdcare-trace.jsonl"))
        .envs([crate::e2e::run::TRACE_KEY]);
    if let Some(world) = world_env {
        cmd.env("FDCARE_WORLD", world);
    }
    let out = cmd.output().map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

fn load_authz_engine(repo_root: &Path) -> Result<(AuthzEngine, Digest32, Digest32), String> {
    let acts_raw =
        fs::read_to_string(repo_root.join("registries/reserved_acts.toml")).map_err(err)?;
    let interlocks_raw =
        fs::read_to_string(repo_root.join("registries/interlocks.toml")).map_err(err)?;
    let acts_doc = parse_toml(&acts_raw).map_err(err)?;
    let canonical_acts_digest = canonical_digest(&acts_doc);
    let reg = ReservedActRegistry::from_toml(&acts_raw, &interlocks_raw).map_err(err)?;
    let engine = AuthzEngine::new(reg)
        .map_err(|errs| format!("GATE-RESERVED-01 validation failed ({} errors)", errs.len()))?;
    let file_digest = Digest32::blake3(acts_raw.as_bytes());
    Ok((engine, file_digest, canonical_acts_digest))
}

fn step_bd008(root: &Path, repo_root: &Path, omit_output: bool) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR);
    fs::create_dir_all(&dir).map_err(err)?;
    let (engine, acts_digest, acts_canonical_digest) = load_authz_engine(repo_root)?;
    let unique_acts: BTreeSet<&str> = engine
        .registry()
        .rows()
        .iter()
        .map(|r| r.id.as_str())
        .collect();
    let objection = engine
        .registry()
        .objection_interlock()
        .ok_or("D5 objection interlock missing")?;
    if unique_acts.len() != 41 || objection.overridable || objection.expires.is_some() {
        return Err("GATE-RESERVED-01 invariant violation on live registries".into());
    }
    let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-wp11").map_err(err)?);
    let mut sink = VecAuthzTraceSink::new();
    let draft = engine
        .prepare_act_packet(
            &ActPacketRequest {
                world,
                act_id: "DispositionReleased".to_owned(),
                jurisdiction: "US-TX".to_owned(),
                stage: Some("retort".to_owned()),
                subject: SubjectId::Unit(RemainsUnitId::mint(1101)),
                evidence_digests: vec![Digest32::blake3(b"wp11-stage2-identity-evidence")],
            },
            &mut sink,
        )
        .map_err(err)?;
    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-008\",\"unique_acts\":{},\"rows\":{},\"world_ceiling\":\"Sim\",\"objection_guard\":\"{}\",\"objection_overridable\":{},\"packet_act\":\"{}\",\"packet_digest\":\"{}\",\"acts_file_digest\":\"{}\",\"acts_canonical_digest\":\"{}\"}}\n",
        unique_acts.len(),
        engine.registry().rows().len(),
        json_escape(&objection.guard),
        objection.overridable,
        json_escape(&draft.act_id),
        draft.packet_digest.to_hex(),
        acts_digest.to_hex(),
        acts_canonical_digest.to_hex(),
    );
    if !omit_output {
        fs::write(root.join(BD008_HANDOFF), &payload).map_err(err)?;
    }
    Ok((0, payload, String::new()))
}

fn step_bd057(
    root: &Path,
    fdcare_bin: &Path,
    omit_output: bool,
) -> Result<(i32, String, String), String> {
    let handoff_path = root.join(BD008_HANDOFF);
    if !handoff_path.is_file() {
        return Ok((
            3,
            "{\"ok\":false,\"bead\":\"BD-057\",\"refusal_code\":\"FDCARE-REF-232\",\"refusal_fix\":\"run bd008-reserved-act-seed to produce wp11/bd008-handoff.json\"}\n"
                .to_owned(),
            "missing upstream BD-008 handoff\n".to_owned(),
        ));
    }
    let upstream_raw = fs::read_to_string(&handoff_path).map_err(err)?;
    let upstream = parse_json(upstream_raw.trim()).map_err(err)?;
    let upstream_canonical_digest = at(&upstream, &["acts_canonical_digest"])
        .and_then(JsonValue::as_str)
        .ok_or("upstream BD-008 handoff missing acts_canonical_digest")?
        .to_owned();
    let upstream_rows = at(&upstream, &["rows"])
        .and_then(JsonValue::as_i128)
        .ok_or("upstream BD-008 handoff missing rows")?;
    if at(&upstream, &["world_ceiling"]).and_then(JsonValue::as_str) != Some("Sim")
        || at(&upstream, &["unique_acts"]).and_then(JsonValue::as_i128) != Some(41)
        || upstream_rows != 50
    {
        return Err("upstream BD-008 handoff failed invariant check".into());
    }

    let dir = root.join(DIR);
    let entries = ["sim:W-wp11", "sim:W-other", "replay:anchor", "shadow:tenant"]
        .iter()
        .map(|id| {
            let sel = WorldSelector::parse(id).map_err(err)?;
            WorldDescriptor::new(sel, Digest32::blake3(format!("wp11-cat:{id}").as_bytes()))
                .map_err(err)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let catalog = WorldCatalog::new(entries).map_err(err)?;
    fs::write(dir.join("worlds.toml"), catalog.to_toml()).map_err(err)?;

    let session_path = dir.join("session.toml");
    let (c_list, out_list, err_list) =
        invoke_fdcare(root, fdcare_bin, &["world", "list"], None, &session_path)?;
    if c_list != 0 {
        return Err(format!("world list failed ({c_list}): {err_list}"));
    }
    let list_json = parse_json(out_list.trim()).map_err(err)?;
    let first_world = at(&list_json, &["data", "worlds"])
        .and_then(JsonValue::as_array)
        .and_then(|a| a.first())
        .and_then(|w| at(w, &["id"]))
        .and_then(JsonValue::as_str)
        .ok_or("world list returned no worlds")?
        .to_owned();
    if first_world != "sim:W-other" {
        return Err(format!(
            "world list was not sorted deterministically: expected first sim:W-other, got {first_world}"
        ));
    }

    let (c_open, out_open, err_open) = invoke_fdcare(
        root,
        fdcare_bin,
        &["world", "open", "sim:W-wp11"],
        None,
        &session_path,
    )?;
    if c_open != 0 {
        return Err(format!("world open failed ({c_open}): {err_open}"));
    }
    let open_json = parse_json(out_open.trim()).map_err(err)?;
    if at(&open_json, &["world", "instance"]).and_then(JsonValue::as_str) != Some("W-wp11") {
        return Err("world open did not bind W-wp11".into());
    }

    let (c_show, out_show, err_show) =
        invoke_fdcare(root, fdcare_bin, &["world", "show"], None, &session_path)?;
    if c_show != 0 {
        return Err(format!("world show failed ({c_show}): {err_show}"));
    }
    let show_json = parse_json(out_show.trim()).map_err(err)?;
    let source = at(&show_json, &["data", "world_context", "source"])
        .and_then(JsonValue::as_str)
        .ok_or("world show missing world_context.source")?;
    if source != "session" {
        return Err(format!("expected session source, got {source}"));
    }

    let (c_docs, out_docs, err_docs) = invoke_fdcare(
        root,
        fdcare_bin,
        &["robot-docs", "reserved-acts"],
        None,
        &session_path,
    )?;
    if c_docs != 0 {
        return Err(format!("robot-docs reserved-acts failed ({c_docs}): {err_docs}"));
    }
    let docs_json = parse_json(out_docs.trim()).map_err(err)?;
    let cli_unique = at(&docs_json, &["data", "robot_docs", "unique_act_count"])
        .and_then(JsonValue::as_str);
    let cli_rows = at(&docs_json, &["data", "robot_docs", "registry_row_count"])
        .and_then(JsonValue::as_str);
    let cli_digest = at(&docs_json, &["data", "robot_docs", "reserved_acts_digest"])
        .and_then(JsonValue::as_str);
    if cli_unique != Some("41")
        || cli_rows != Some("50")
        || cli_digest != Some(upstream_canonical_digest.as_str())
    {
        return Err(format!(
            "robot-docs reserved-acts disagreed with BD-008 handoff: unique={cli_unique:?} rows={cli_rows:?} digest={cli_digest:?} expected={upstream_canonical_digest}"
        ));
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-057\",\"upstream_bd008_ok\":true,\"first_listed_world\":\"{}\",\"opened_world\":\"sim:W-wp11\",\"session_source\":\"{}\",\"cli_unique_reserved_acts\":\"41\",\"cli_registry_rows\":\"50\",\"reserved_acts_digest_match\":true}}\n",
        json_escape(&first_world),
        json_escape(source),
    );
    if !omit_output {
        fs::write(root.join(BD057_HANDOFF), &payload).map_err(err)?;
    }
    Ok((0, payload, String::new()))
}

fn step_neg_340(repo_root: &Path) -> Result<(i32, String, String), String> {
    let (engine, _, _) = load_authz_engine(repo_root)?;
    let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-wp11").map_err(err)?);
    let eff = AgentEffect {
        effect_id: Digest32::blake3(b"wp11-neg-340"),
        world,
        action_class: AgentActionClass::R0,
        intent: "attempt_reserved_act".to_owned(),
        subject: SubjectId::Unit(RemainsUnitId::mint(1101)),
        packet_digest: Digest32::blake3(b"wp11-pkt"),
    };
    let mut sink = VecAuthzTraceSink::new();
    let Err(refusal) = engine.refuse_agent_reserved_act(
        &eff,
        "DispositionReleased",
        "US-TX",
        Some("retort"),
        &mut sink,
    ) else {
        return Err("expected 340 ReservedActByAgent refusal".into());
    };
    Ok((
        i32::from(refusal.exit_code()),
        format!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{:03}\",\"refusal_fix\":\"{}\"}}\n",
            refusal.code(),
            json_escape(&refusal.fix())
        ),
        String::new(),
    ))
}

fn step_neg_objection(
    repo_root: &Path,
    act_id: &str,
    stage: Option<&str>,
    objection_open: bool,
    resolution_verified: bool,
    resolver_recognized: bool,
) -> Result<(i32, String, String), String> {
    let (engine, _, _) = load_authz_engine(repo_root)?;
    let world = WorldRef::new(WorldKind::Sim, WorldInstance::mint("W-wp11").map_err(err)?);
    let mut sink = VecAuthzTraceSink::new();
    let Err(refusal) = engine.check_objection_interlock(
        &ObjectionCheckInput {
            world: &world,
            act_id,
            jurisdiction: "US-TX",
            stage,
            subject: SubjectId::Case(CaseId::mint(1101)),
            objection_open,
            resolution_verified_performed: resolution_verified,
            resolver_recognized,
        },
        &mut sink,
    ) else {
        return Err(format!("expected objection interlock refusal for {act_id}"));
    };
    Ok((
        i32::from(refusal.exit_code()),
        format!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{:03}\",\"refusal_fix\":\"{}\"}}\n",
            refusal.code(),
            json_escape(&refusal.fix())
        ),
        String::new(),
    ))
}

fn step_neg_329(root: &Path) -> Result<(i32, String, String), String> {
    let raw = fs::read_to_string(root.join(DIR).join("worlds.toml")).map_err(err)?;
    let catalog = WorldCatalog::from_toml(&raw).map_err(err)?;
    let replay = catalog
        .resolve(Some("replay:anchor"), None, None, Milestone::M1)
        .map_err(err)?
        .ok_or("replay:anchor not resolved")?;
    let Err(refusal) = replay.guard(WorldOperation::Execute, None) else {
        return Err("expected 329 ReadOnlyWorld refusal on Replay Execute".into());
    };
    Ok((
        i32::from(refusal.exit_code()),
        format!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{:03}\",\"refusal_fix\":\"bind a Sim world for execution; Replay and Shadow worlds are read-only\"}}\n",
            refusal.code(),
        ),
        String::new(),
    ))
}

/// Sandbox entrypoint invoked by `xtask e2e` (`e2e:wp-11-m0`).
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
        Err(e) => return (5, String::new(), format!("wp11-m0 sandbox: {e}\n")),
    };
    let empty_session = root.join(DIR).join("unbound-session.toml");
    let active_session = root.join(DIR).join("session.toml");
    let res = match phase {
        "bd008-reserved-act-seed" => step_bd008(&root, repo_root, omit_output),
        "bd057-world-binding" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| step_bd057(&root, bin, omit_output)),
        "neg-340-reserved-act" => step_neg_340(repo_root),
        "neg-332-objection" => {
            step_neg_objection(repo_root, "DispositionReleased", Some("retort"), true, false, true)
        }
        "neg-317-hard-item" => {
            step_neg_objection(repo_root, "ObjectionResolved", None, true, false, true)
        }
        "neg-118-unrecognized-authority" => {
            step_neg_objection(repo_root, "ObjectionResolved", None, true, true, false)
        }
        "neg-345-unbound" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| invoke_fdcare(&root, bin, &["world", "show"], None, &empty_session)),
        "neg-308-mismatch" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| {
                invoke_fdcare(
                    &root,
                    bin,
                    &["world", "open", "sim:W-wp11", "--world", "sim:W-other"],
                    None,
                    &active_session,
                )
            }),
        "neg-329-readonly" => step_neg_329(&root),
        "neg-524-replay-ceiling" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| {
                invoke_fdcare(
                    &root,
                    bin,
                    &["world", "open", "replay:anchor"],
                    None,
                    &active_session,
                )
            }),
        _ => return (2, String::new(), USAGE.to_owned()),
    };
    res.unwrap_or_else(|e| (5, String::new(), format!("wp11-m0 failed: {e}\n")))
}

/// CLI entrypoint for `xtask wp11-m0 <phase>`.
#[must_use]
pub fn execute_wp11_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/wp11-m0-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("wp11-m0 sandbox: {e}\n"));
    }
    let fdcare = std::env::var_os("FDCARE_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

/// Registered `e2e:wp-11-m0` script (`fdc-program-upi.1.89`).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec!["xtask".into(), "wp11-m0".into(), phase.into()],
            expect,
        )
    };
    let with = |base: Expect, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(base, |e, (ptr, v)| e.with_json_path(ptr, v.clone()))
            .expect("wp-11-m0 expectation")
    };
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    let f = JsonValue::Bool(false);

    Script {
        name: "wp-11-m0".to_owned(),
        description: "WP-11 M0 end-to-end composition: BD-008 reserved-act seed (41 acts / 50 rows, D5 objection, non-minting ActPacketDraft) -> BD-057 world list|open|show + robot-docs reserved-acts, refusal probes (340, 332, 317, 118, 345, 308, 329, 524), and hard-rule probes (524, 325)".to_owned(),
        world_id: "sim-wp11-m0-001".to_owned(),
        seed: 11,
        steps: vec![
            step(
                "bd008-reserved-act-seed",
                "bd008-reserved-act-seed",
                with(
                    Expect::ok().with_evidence(PathPat::Exact(BD008_HANDOFF.to_owned())),
                    &[
                        ("/ok", t.clone()),
                        ("/bead", s("BD-008")),
                        ("/unique_acts", JsonValue::Int(41)),
                        ("/rows", JsonValue::Int(50)),
                        ("/world_ceiling", s("Sim")),
                        ("/objection_guard", s("G-OBJECTION")),
                        ("/objection_overridable", f.clone()),
                    ],
                ),
            ),
            step(
                "bd057-world-binding",
                "bd057-world-binding",
                with(
                    Expect::ok().with_evidence(PathPat::Exact(BD057_HANDOFF.to_owned())),
                    &[
                        ("/ok", t.clone()),
                        ("/bead", s("BD-057")),
                        ("/upstream_bd008_ok", t.clone()),
                        ("/first_listed_world", s("sim:W-other")),
                        ("/opened_world", s("sim:W-wp11")),
                        ("/session_source", s("session")),
                        ("/cli_unique_reserved_acts", s("41")),
                        ("/cli_registry_rows", s("50")),
                        ("/reserved_acts_digest_match", t),
                    ],
                ),
            ),
            step(
                "neg-340-reserved-act",
                "neg-340-reserved-act",
                with(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(340)),
                    &[("/ok", f.clone()), ("/refusal_code", s("FDCARE-REF-340"))],
                ),
            ),
            step(
                "neg-332-objection",
                "neg-332-objection",
                with(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(332)),
                    &[("/ok", f.clone()), ("/refusal_code", s("FDCARE-REF-332"))],
                ),
            ),
            step(
                "neg-317-hard-item",
                "neg-317-hard-item",
                with(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(317)),
                    &[("/ok", f.clone()), ("/refusal_code", s("FDCARE-REF-317"))],
                ),
            ),
            step(
                "neg-118-unrecognized-authority",
                "neg-118-unrecognized-authority",
                with(
                    Expect::ok().with_exit(3).with_refusal(RefusalCode::from_u16(118)),
                    &[("/ok", f.clone()), ("/refusal_code", s("FDCARE-REF-118"))],
                ),
            ),
            step(
                "neg-345-unbound",
                "neg-345-unbound",
                with(
                    Expect::ok().with_exit(2).with_refusal(RefusalCode::from_u16(345)),
                    &[
                        ("/refusal/code", s("FDCARE-REF-345")),
                        ("/refusal/fix_cmd/verb", s("world list")),
                    ],
                ),
            ),
            step(
                "neg-308-mismatch",
                "neg-308-mismatch",
                with(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(308)),
                    &[("/refusal/code", s("FDCARE-REF-308"))],
                ),
            ),
            step(
                "neg-329-readonly",
                "neg-329-readonly",
                with(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(329)),
                    &[("/ok", f), ("/refusal_code", s("FDCARE-REF-329"))],
                ),
            ),
            step(
                "neg-524-replay-ceiling",
                "neg-524-replay-ceiling",
                with(
                    Expect::ok().with_exit(8).with_refusal(RefusalCode::from_u16(524)),
                    &[("/refusal/code", s("FDCARE-REF-524"))],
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
