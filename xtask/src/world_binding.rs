//! Offline `e2e:world-binding` fixture for `BD-057` (`world list|open|show`; `345`, `308`, `325`,
//! `329`, `524`; plan §27.17, §28.5, §39.2).
//!
//! Drives the real compiled `fdcare` binary inside the shared `xtask e2e` public sandbox through
//! unbound discovery (`345`), paginated listing, session open/resume, flag/env world mismatch
//! (`308`), implicit and explicit Real refusal (`308`/`325`), unadmitted M0 Replay refusal
//! (`524`), catalog revision drift (`308`), and the `fdcare_world::binding` read-only execution
//! guard (`329`) for Replay and Shadow worlds.

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::Milestone;
use fdcare_world::binding::{
    WorldCatalog, WorldDescriptor, WorldOperation, WorldSelector,
};

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step};

const DIR: &str = "world-binding";
const EPOCH: &str = "1795996800";
const USAGE: &str = "Usage: xtask world-binding-fixture <seed|unbound-show|list-page-1|list-page-2|open-sim-b|open-sim-a|show-session|mismatch-flag-308|implicit-real-308|explicit-real-325|unadmitted-replay-524|readonly-guard-329|mutate-catalog|stale-session-308>\n";

fn write_catalog(dir: &Path, revision: &str) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    let ids = ["sim:W-b", "replay:anchor", "sim:W-a", "shadow:tenant"];
    let entries = ids
        .iter()
        .map(|id| {
            let sel = WorldSelector::parse(id).map_err(|e| e.to_string())?;
            WorldDescriptor::new(sel, Digest32::blake3(format!("{revision}:{id}").as_bytes()))
                .map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let catalog = WorldCatalog::new(entries).map_err(|e| e.to_string())?;
    let toml = catalog.to_toml();
    let digest = Digest32::blake3(toml.as_bytes()).to_hex();
    fs::write(dir.join("worlds.toml"), toml)
        .map_err(|e| format!("write worlds.toml: {e}"))?;
    Ok(digest)
}

fn invoke_fdcare(
    root: &Path,
    fdcare_bin: &Path,
    argv: &[&str],
    world_env: Option<&str>,
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = crate::m0_reads::validate_fdcare_bin(fdcare_bin)?;
    let dir = root.join(DIR);
    let mut cmd = Command::new(&resolved_fdcare);
    cmd.env_clear()
        .current_dir(root)
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .env("FDCARE_WORLD_CATALOG", dir.join("worlds.toml"))
        .env("FDCARE_SESSION", dir.join("session.toml"))
        .env("FDCARE_TRACE_LOG", dir.join("fdcare-trace.jsonl"))
        .envs([crate::e2e::run::TRACE_KEY])
        .args(argv)
        .arg("--json");
    if let Some(world) = world_env {
        cmd.env("FDCARE_WORLD", world);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("spawn {}: {e}", fdcare_bin.display()))?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(|e| e.to_string())?,
        String::from_utf8(out.stderr).map_err(|e| e.to_string())?,
    ))
}

fn check_readonly_guard_329(dir: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(dir.join("worlds.toml"))
        .map_err(|e| format!("read worlds.toml: {e}"))?;
    let catalog = WorldCatalog::from_toml(&raw).map_err(|e| e.to_string())?;

    let mut replay_329 = false;
    let mut shadow_329 = false;
    let mut replay_read_ok = false;
    let mut shadow_prepare_ok = false;

    if let Some(replay) = catalog
        .resolve(Some("replay:anchor"), None, None, Milestone::M1)
        .map_err(|e| e.to_string())?
    {
        replay_read_ok = replay.guard(WorldOperation::Read, None).is_ok();
        if let Err(err) = replay.guard(WorldOperation::Execute, None) {
            replay_329 = err.code() == 329 && err.exit_code() == 7;
        }
    }
    if let Some(shadow) = catalog
        .resolve(Some("shadow:tenant"), None, None, Milestone::M2)
        .map_err(|e| e.to_string())?
    {
        shadow_prepare_ok = shadow.guard(WorldOperation::Prepare, None).is_ok();
        if let Err(err) = shadow.guard(WorldOperation::Execute, None) {
            shadow_329 = err.code() == 329 && err.exit_code() == 7;
        }
    }

    if !(replay_329 && shadow_329 && replay_read_ok && shadow_prepare_ok) {
        return Err(format!(
            "329 guard check failed: replay_329={replay_329} shadow_329={shadow_329} replay_read_ok={replay_read_ok} shadow_prepare_ok={shadow_prepare_ok}"
        ));
    }
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"readonly-guard-329\",\"replay_execute_code\":329,\"shadow_execute_code\":329,\"replay_read_ok\":{replay_read_ok},\"shadow_prepare_ok\":{shadow_prepare_ok}}}\n"
    ))
}

/// CLI entrypoint for `xtask world-binding-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-tmp/world-binding"));
    let fdcare_bin = std::env::var_os("FDCARE_BIN")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare_bin.as_deref())
}

/// Sandbox entrypoint invoked by `xtask e2e` (`e2e:world-binding`).
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    sandbox_root: &Path,
    _repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(phase) = args.first().map(String::as_str) else {
        return (2, String::new(), USAGE.to_owned());
    };
    if args.len() > 1 {
        return (2, String::new(), USAGE.to_owned());
    }
    let dir = sandbox_root.join(DIR);
    let require_bin = || -> Result<&Path, (i32, String, String)> {
        fdcare_bin.ok_or_else(|| {
            (
                5,
                String::new(),
                "FDCARE_BIN is required for world-binding-fixture CLI phases\n".to_owned(),
            )
        })
    };

    match phase {
        "seed" => match write_catalog(&dir, "rev-1") {
            Ok(digest) => (
                0,
                format!(
                    "{{\"ok\":true,\"phase\":\"seed\",\"revision\":\"rev-1\",\"catalog_digest\":\"{digest}\"}}\n"
                ),
                String::new(),
            ),
            Err(e) => (5, String::new(), format!("{e}\n")),
        },
        "mutate-catalog" => match write_catalog(&dir, "rev-2") {
            Ok(digest) => (
                0,
                format!(
                    "{{\"ok\":true,\"phase\":\"mutate-catalog\",\"revision\":\"rev-2\",\"catalog_digest\":\"{digest}\"}}\n"
                ),
                String::new(),
            ),
            Err(e) => (5, String::new(), format!("{e}\n")),
        },
        "readonly-guard-329" => match check_readonly_guard_329(&dir) {
            Ok(out) => (0, out, String::new()),
            Err(e) => (8, String::new(), format!("{e}\n")),
        },
        "unbound-show" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "show"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "list-page-1" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "list", "--limit", "1"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "list-page-2" => match require_bin() {
            Ok(bin) => invoke_fdcare(
                sandbox_root,
                bin,
                &["world", "list", "--limit", "1", "--cursor", "1"],
                None,
            )
            .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "open-sim-b" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "open", "sim:W-b"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "open-sim-a" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "open", "sim:W-a"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "show-session" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "show"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "mismatch-flag-308" => match require_bin() {
            Ok(bin) => invoke_fdcare(
                sandbox_root,
                bin,
                &["world", "open", "sim:W-a", "--world", "sim:W-b"],
                None,
            )
            .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "implicit-real-308" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "show"], Some("real:tenant"))
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "explicit-real-325" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "open", "real:tenant"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "unadmitted-replay-524" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "open", "replay:anchor"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        "stale-session-308" => match require_bin() {
            Ok(bin) => invoke_fdcare(sandbox_root, bin, &["world", "show"], None)
                .unwrap_or_else(|e| (5, String::new(), format!("{e}\n"))),
            Err(r) => r,
        },
        other => (
            2,
            String::new(),
            format!("FDCARE-REF-346: unknown phase '{other}'\n{USAGE}"),
        ),
    }
}

fn expect_paths(base: Expect, checks: &[(&str, JsonValue)]) -> Expect {
    checks.iter().fold(base, |acc, (ptr, val)| {
        acc.with_json_path(ptr, val.clone())
            .expect("valid json pointer")
    })
}

/// Build the registered `e2e:world-binding` script (`BD-057`, `345`, `308`, `325`, `329`, `524`).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec![
                "xtask".to_owned(),
                "world-binding-fixture".to_owned(),
                phase.to_owned(),
            ],
            expect,
        )
    };
    let s = |v: &str| JsonValue::str(v);

    Script {
        name: "world-binding".to_owned(),
        description: "BD-057 world list|open|show end-to-end: unbound 345, sorted paginated list, session open/resume, flag/env mismatch 308, explicit Real 325, unadmitted M0 Replay 524, Replay/Shadow execute guard 329, and catalog revision drift 308".to_owned(),
        world_id: "sim-world-binding-001".to_owned(),
        seed: 57,
        steps: vec![
            step(
                "world-binding-seed-catalog",
                "seed",
                expect_paths(Expect::ok(), &[("/ok", JsonValue::Bool(true)), ("/revision", s("rev-1"))]),
            ),
            step(
                "world-binding-unbound-show-345",
                "unbound-show",
                expect_paths(
                    Expect::ok().with_exit(2).with_refusal(RefusalCode::from_u16(345)),
                    &[("/refusal/code", s("FDCARE-REF-345")), ("/refusal/fix_cmd/verb", s("world list"))],
                ),
            ),
            step(
                "world-binding-list-page-1",
                "list-page-1",
                expect_paths(
                    Expect::ok(),
                    &[("/verb", s("world list")), ("/data/worlds/0/id", s("sim:W-a"))],
                ),
            ),
            step(
                "world-binding-list-page-2",
                "list-page-2",
                expect_paths(
                    Expect::ok(),
                    &[("/verb", s("world list")), ("/data/worlds/0/id", s("sim:W-b"))],
                ),
            ),
            // The next one replaces this session, as `world show` then tells.
            step(
                "world-binding-open-sim-b",
                "open-sim-b",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/verb", s("world open")),
                        ("/world/kind", s("sim")),
                        ("/world/instance", s("W-b")),
                        ("/data/world_context/id", s("sim:W-b")),
                    ],
                ),
            ),
            step(
                "world-binding-open-sim-a",
                "open-sim-a",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/verb", s("world open")),
                        ("/world/kind", s("sim")),
                        ("/world/instance", s("W-a")),
                        ("/data/world_context/id", s("sim:W-a")),
                    ],
                ),
            ),
            step(
                "world-binding-show-session",
                "show-session",
                expect_paths(
                    Expect::ok(),
                    &[("/verb", s("world show")), ("/data/world_context/source", s("session")), ("/world/instance", s("W-a"))],
                ),
            ),
            step(
                "world-binding-mismatch-flag-308",
                "mismatch-flag-308",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(308)),
                    &[("/refusal/code", s("FDCARE-REF-308"))],
                ),
            ),
            step(
                "world-binding-implicit-real-308",
                "implicit-real-308",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(308)),
                    &[("/refusal/code", s("FDCARE-REF-308"))],
                ),
            ),
            step(
                "world-binding-explicit-real-325",
                "explicit-real-325",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(325)),
                    &[("/refusal/code", s("FDCARE-REF-325"))],
                ),
            ),
            step(
                "world-binding-unadmitted-replay-524",
                "unadmitted-replay-524",
                expect_paths(
                    Expect::ok().with_exit(8).with_refusal(RefusalCode::from_u16(524)),
                    &[("/refusal/code", s("FDCARE-REF-524"))],
                ),
            ),
            step(
                "world-binding-readonly-guard-329",
                "readonly-guard-329",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/ok", JsonValue::Bool(true)),
                        ("/replay_execute_code", JsonValue::Int(329)),
                        ("/shadow_execute_code", JsonValue::Int(329)),
                        ("/replay_read_ok", JsonValue::Bool(true)),
                        ("/shadow_prepare_ok", JsonValue::Bool(true)),
                    ],
                ),
            ),
            step(
                "world-binding-mutate-catalog",
                "mutate-catalog",
                expect_paths(Expect::ok(), &[("/ok", JsonValue::Bool(true)), ("/revision", s("rev-2"))]),
            ),
            step(
                "world-binding-stale-session-308",
                "stale-session-308",
                expect_paths(
                    Expect::ok().with_exit(7).with_refusal(RefusalCode::from_u16(308)),
                    &[("/refusal/code", s("FDCARE-REF-308"))],
                ),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}
