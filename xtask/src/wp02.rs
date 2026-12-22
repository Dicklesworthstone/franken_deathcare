//! Composed WP-02 M0 end-to-end execution driver (`fdc-program-upi.1.80`, `e2e:wp-02-m0`,
//! plan §29.4–§29.9, §29.12, §30.4–§30.6, §34.3).
//!
//! Composes the five WP-02 M0 beads in dependency order inside the isolated `xtask e2e` Sim
//! sandbox (`FDCARE_WORLD_DIR`). Each step runs the bead's own checks (the library functions behind
//! its `xtask` subcommands) against the live tree, read-only, and writes a handoff under `wp02/`
//! that the downstream beads parse and cross-check:
//!
//! - **`bd002-workspace-toolchain` (BD-002):** `check-toolchain` (both closures on the
//!   `FD-RUST-00` channel), the root `[workspace]` members equal the M0 main crates, the ingest
//!   closure is a separate excluded workspace with its own lock and toolchain file, `check-deps`
//!   (no banned or unadmitted rider crate, every required `deny.toml` ban, zero-dependency
//!   `fdcare-core`), and the installed `rustc -vV` resolves the pinned channel to the stable-S0
//!   release line. It does not run `cargo check` (see `GATE-TOOLCHAIN-01`'s `toolchain-01`).
//! - **`bd019-scope-layer-contract` (BD-019):** `check-allowlist` (`GATE-SCOPE-01`),
//!   `check-layers` and `check-seals` (`GATE-LAYER-01`), `check-contracts` (`GATE-CONTRACT-01`);
//!   the allowlist row's crates equal BD-002's members, and every admitted crate has a contract.
//! - **`bd020-stack-lock-drift` (BD-020):** `stack drift`, `check-closure` without building the
//!   ingest binary (`GATE-SUB-01`: one `asupersync` id, no banned crate, no stray `Cx`) and the
//!   `GATE-PIN-BUMP` dry run; the `FD-RUST-00` pin equals BD-002's channel and the live lock is
//!   byte-identical afterwards.
//! - **`bd060-scope-stack-verbs` (BD-060):** the compiled `fdcare` reads `scope status`,
//!   `stack show` and `crate contract <crate>` for every admitted crate from the copies pinned
//!   into the binary; each digest must equal the tree's bytes that BD-019 and BD-020 recorded,
//!   and the reads leave the lock unchanged.
//! - **`bd225-ingest-airlock-row` (BD-225):** the portable half of `audit:ingest-airlock`: the
//!   `fdcare-ingest` row's presence and shape, every ingest bin has a row, the closure digest
//!   recomputed from the source tree equals the row's `closure`, `producer` and BD-020's digest,
//!   the sibling trees match, the row's `build_env` names the `rustc` BD-002 observed, and the
//!   row's audit digest. The admitted binary digest is bound to `build_hosts`; this step neither
//!   builds the binary nor compares its digest.
//!
//! Negative steps reproduce each refusal the covered beads introduce (`510`–`515`, `524`–`526`)
//! by running the same checker on a copy of the needed files inside the sandbox
//! (`wp02/neg/<case>/`): the pristine copy must pass first, then one mutation must make the checker
//! refuse with the expected code. The live tree is never written.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::refusal::{RefusalCatalog, RefusalCode};
use fdcare_core::rights::closure::{INGEST_ROOT_INPUTS, INGEST_TREE_INPUTS};

use crate::airlock::{self, AirlockFailure, AirlockRow, CallSpec, INGEST_BIN};
use crate::e2e::log::{JsonValue, parse_json};
use crate::scope;
use crate::stack::{self, StackFailure, StackLock};
use crate::toml_lite::{self, Value};
use crate::workspace::{self, CheckFailure};

/// Default pinned Sim world id for `e2e:wp-02-m0`.
pub const WP02_DEFAULT_WORLD_ID: &str = "sim-wp02-m0-001";

/// Default pinned Sim seed for `e2e:wp-02-m0`.
pub const WP02_DEFAULT_SEED: u64 = 2;

const BD002_OUT: &str = "wp02/bd002-workspace-toolchain.json";
const BD019_OUT: &str = "wp02/bd019-scope-layer-contract.json";
const BD020_OUT: &str = "wp02/bd020-stack-lock-drift.json";
const BD060_OUT: &str = "wp02/bd060-scope-stack-verbs.json";
const BD225_OUT: &str = "wp02/bd225-ingest-airlock-row.json";

/// `SOURCE_DATE_EPOCH` the e2e harness gives direct `fdcare` steps.
const EPOCH: &str = "1795996800";

/// Files and trees the scope checks read (the set `xtask check-* --planted` clones).
const SCOPE_COPY: &[&str] = &[
    "Cargo.toml",
    "rust-toolchain.toml",
    "deny.toml",
    "registries/allowlist.toml",
    "registries/verbs.toml",
    "registries/seals.toml",
    "registries/refusals.toml",
    "xtask/Cargo.toml",
    "xtask/CONTRACT.md",
    "xtask/src",
    "closures/ingest/Cargo.toml",
    "closures/ingest/rust-toolchain.toml",
    "closures/ingest/CONTRACT.md",
    "closures/ingest/src",
    ".github/CODEOWNERS",
    "crates",
];

/// Files and trees `stack drift` reads (the set `xtask stack drift --planted` clones).
const STACK_COPY: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "franken-stack.lock",
    "rust-toolchain.toml",
    "deny.toml",
    "registries/lifts.toml",
    "registries/allowlist.toml",
    "closures/ingest/Cargo.toml",
    "closures/ingest/Cargo.lock",
    "closures/ingest/rust-toolchain.toml",
    "closures/ingest/src",
    "data",
    "crates",
];

/// Usage string for `xtask wp02-m0`.
#[must_use]
pub fn wp02_usage() -> &'static str {
    "Usage: xtask wp02-m0 <step> [flags]\n\
     Steps:\n\
       bd002-workspace-toolchain [--out <rel>] [--omit-output]\n\
       bd019-scope-layer-contract --workspace <rel> [--out <rel>] [--omit-output]\n\
       bd020-stack-lock-drift --workspace <rel> [--out <rel>] [--omit-output]\n\
       bd060-scope-stack-verbs --scope <rel> --stack <rel> [--out <rel>] [--omit-output]\n\
       bd225-ingest-airlock-row --workspace <rel> --stack <rel> [--out <rel>] [--omit-output]\n\
       neg-512-rider-crate | neg-513-toolchain-drift | neg-524-extra-crate | neg-525-back-edge |\n\
       neg-526-missing-heading | neg-510-second-runtime-id | neg-511-stray-cx |\n\
       neg-514-closure-changed | neg-514-core-changed | neg-514-sibling | neg-524-second-bin | neg-515-binary-absent"
}

// ============================================================================
// CLI entry points (`xtask wp02-m0 <step> ...`)
// ============================================================================

/// Execute `xtask wp02-m0 <step> ...` reading the sandbox env vars (`FDCARE_WORLD_DIR`,
/// `FDCARE_WORLD_ID`, `FDCARE_SEED`, `FDCARE_BIN`).
#[must_use]
pub fn execute_wp02_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp02-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| WP02_DEFAULT_WORLD_ID.to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(WP02_DEFAULT_SEED);
    execute_wp02_subcommand_in_sandbox(args, repo_root, &world_dir, &world_id, seed, None)
}

/// Execute `xtask wp02-m0 <step> ...` against an explicit sandbox directory, world id and seed.
#[must_use]
pub fn execute_wp02_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    _seed: u64,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), format!("{}\n", wp02_usage()));
    };
    if matches!(step, "-h" | "--help" | "help") {
        return (0, format!("{}\n", wp02_usage()), String::new());
    }
    let rest = &args[1..];
    let world = parse_flag(rest, "--world").unwrap_or_else(|| world_id.to_owned());
    if is_real_world_id(&world) {
        return real_world_refusal(&world);
    }

    let neg = |f: fn(&Path, &Path) -> NegOutcome| f(repo_root, world_dir).render();
    match step {
        "bd002-workspace-toolchain" => step_bd002(rest, repo_root, world_dir),
        "bd019-scope-layer-contract" => step_bd019(rest, repo_root, world_dir),
        "bd020-stack-lock-drift" => step_bd020(rest, repo_root, world_dir),
        "bd060-scope-stack-verbs" => step_bd060(rest, repo_root, world_dir, fdcare_bin),
        "bd225-ingest-airlock-row" => step_bd225(rest, repo_root, world_dir),
        "neg-512-rider-crate" => neg(neg_512_rider_crate),
        "neg-513-toolchain-drift" => neg(neg_513_toolchain_drift),
        "neg-524-extra-crate" => neg(neg_524_extra_crate),
        "neg-525-back-edge" => neg(neg_525_back_edge),
        "neg-526-missing-heading" => neg(neg_526_missing_heading),
        "neg-510-second-runtime-id" => neg(neg_510_second_runtime_id),
        "neg-511-stray-cx" => neg(neg_511_stray_cx),
        "neg-514-closure-changed" => neg(neg_514_closure_changed),
        "neg-514-core-changed" => neg(neg_514_core_changed),
        "neg-514-sibling" => neg(neg_514_sibling),
        "neg-524-second-bin" => neg(neg_524_second_bin),
        "neg-515-binary-absent" => neg(neg_515_binary_absent),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp02-m0` step '{other}'\n{}\n", wp02_usage()),
        ),
    }
}

// ============================================================================
// BD-002: workspace, toolchain, dependencies
// ============================================================================

/// A root `[workspace]` member: its package name and its repo-relative directory.
struct Member {
    name: String,
    path: String,
}

fn read_toml_doc(repo_root: &Path, rel: &str) -> Result<toml_lite::Document, String> {
    let raw =
        fs::read_to_string(repo_root.join(rel)).map_err(|e| format!("cannot read {rel}: {e}"))?;
    toml_lite::parse(&raw).map_err(|e| format!("{rel}: {e}"))
}

fn str_list(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .unwrap_or(&[])
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn read_main_members(repo_root: &Path) -> Result<(Vec<Member>, Vec<String>), String> {
    let doc = read_toml_doc(repo_root, "Cargo.toml")?;
    let mut members = Vec::new();
    for path in str_list(doc.get_path(&["workspace", "members"])) {
        let manifest = format!("{path}/Cargo.toml");
        let name = read_toml_doc(repo_root, &manifest)?
            .get_path(&["package", "name"])
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{manifest} has no [package] name"))?
            .to_owned();
        members.push(Member { name, path });
    }
    Ok((members, str_list(doc.get_path(&["workspace", "exclude"]))))
}

/// `(release, commit-hash, commit-date)` of the `rustc` the pinned toolchain file resolves to.
fn rustc_version(repo_root: &Path) -> Result<(String, String, String), String> {
    let out = Command::new("rustc")
        .arg("-vV")
        .current_dir(repo_root)
        .output()
        .map_err(|e| format!("cannot run rustc -vV: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "rustc -vV exited {:?}: {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let field = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key))
            .map(|v| v.trim().to_owned())
            .ok_or_else(|| format!("rustc -vV printed no `{key}` line"))
    };
    Ok((
        field("release:")?,
        field("commit-hash:")?,
        field("commit-date:")?,
    ))
}

fn step_bd002(args: &[String], repo_root: &Path, world_dir: &Path) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, BD002_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    // FD-RUST-00 pins: both closures name the pinned channel (`check-toolchain`).
    let toolchain = match workspace::check_toolchain(repo_root) {
        Ok(t) => t,
        Err(f) => return check_failures("BD-002 check-toolchain", &f),
    };

    // The main closure is exactly the M0 main crates; the ingest closure is excluded and separate.
    let (members, excludes) = match read_main_members(repo_root) {
        Ok(m) => m,
        Err(e) => return (1, String::new(), format!("BD-002: {e}\n")),
    };
    let mut names: Vec<&str> = members.iter().map(|m| m.name.as_str()).collect();
    names.sort_unstable();
    let mut expected: Vec<&str> = workspace::M0_MAIN_CRATES.to_vec();
    expected.sort_unstable();
    let members_match = names == expected;
    let ingest = match read_toml_doc(repo_root, "closures/ingest/Cargo.toml") {
        Ok(d) => d,
        Err(e) => return (1, String::new(), format!("BD-002: {e}\n")),
    };
    let ingest_name = ingest
        .get_path(&["package", "name"])
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let ingest_separate = ingest.get("workspace").is_some()
        && repo_root.join("closures/ingest/Cargo.lock").is_file()
        && repo_root
            .join("closures/ingest/rust-toolchain.toml")
            .is_file();
    let ingest_excluded = excludes.iter().any(|e| e == "closures/ingest");
    let ingest_matches = [ingest_name.as_str()] == workspace::M0_INGEST_CRATES;

    // `check-deps`: no banned or unadmitted rider crate; `fdcare-core` has no dependency at all.
    let deps = match workspace::check_deps(repo_root) {
        Ok(d) => d,
        Err(f) => return check_failures("BD-002 check-deps", &f),
    };
    let core = match read_toml_doc(repo_root, "crates/fdcare-core/Cargo.toml") {
        Ok(d) => d,
        Err(e) => return (1, String::new(), format!("BD-002: {e}\n")),
    };
    let core_deps: usize = ["dependencies", "dev-dependencies", "build-dependencies"]
        .iter()
        .filter_map(|s| core.get(s).and_then(Value::as_table))
        .map(BTreeMap::len)
        .sum();

    // The pinned channel resolves to an installed rustc on the stable-S0 release line.
    let (release, commit, commit_date) = match rustc_version(repo_root) {
        Ok(v) => v,
        Err(e) => return (5, String::new(), format!("BD-002: {e}\n")),
    };
    let channel_date = toolchain
        .root_channel
        .strip_prefix("nightly-")
        .unwrap_or("");
    let rustc_ok = release.starts_with(&format!("{}.", workspace::STABLE_S0_TOOLCHAIN))
        && release.ends_with("-nightly")
        && commit.len() == 40
        && commit.bytes().all(|b| b.is_ascii_hexdigit())
        && !channel_date.is_empty()
        && commit_date.as_str() <= channel_date;

    let ok = members_match
        && ingest_separate
        && ingest_excluded
        && ingest_matches
        && members.len() <= 12
        && core_deps == 0
        && deps.deny_bans_verified == workspace::REQUIRED_DENY_BANS.len()
        && rustc_ok;
    if !ok {
        return (
            1,
            String::new(),
            format!(
                "BD-002 failed: members_match={members_match} ({names:?}), ingest_separate={ingest_separate}, ingest_excluded={ingest_excluded}, ingest_name={ingest_name}, core_deps={core_deps}, deny_bans={}/{}, rustc release={release} commit={commit} date={commit_date} vs channel {}\n",
                deps.deny_bans_verified,
                workspace::REQUIRED_DENY_BANS.len(),
                toolchain.root_channel
            ),
        );
    }

    let member_paths: Vec<(String, String)> = members
        .iter()
        .map(|m| (m.name.clone(), m.path.clone()))
        .collect();
    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-002\",\"gate\":\"GATE-TOOLCHAIN-01\",\"toolchain_channel\":{},\"ingest_toolchain_channel\":{},\"stable_s0\":{},\"rustc_release\":{},\"rustc_commit\":{},\"rustc_commit_date\":{},\"main_members\":{},\"member_paths\":{},\"main_member_count\":{},\"main_members_match_m0\":true,\"ingest_crates\":{},\"ingest_separate_workspace\":true,\"ingest_excluded\":true,\"checked_manifests\":{},\"deny_bans_verified\":{},\"core_dependency_count\":0,\"cargo_check_run\":false,\"handoff_path\":{}}}\n",
        q(&toolchain.root_channel),
        q(&toolchain.ingest_channel),
        q(workspace::STABLE_S0_TOOLCHAIN),
        q(&release),
        q(&commit),
        q(&commit_date),
        q_arr(members.iter().map(|m| m.name.as_str())),
        q_obj(&member_paths),
        members.len(),
        q_arr([ingest_name.as_str()]),
        deps.checked_manifests,
        deps.deny_bans_verified,
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// BD-019: scope, layer and contract checks
// ============================================================================

fn step_bd019(args: &[String], repo_root: &Path, world_dir: &Path) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, BD019_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    let ws = match read_handoff(args, "--workspace", world_dir, "BD-019", "BD-002") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let (Some(ws_members), Some(ws_paths), Some(ws_ingest)) = (
        jstrs(&ws, &["main_members"]),
        jobj_strs(&ws, &["member_paths"]),
        jstrs(&ws, &["ingest_crates"]),
    ) else {
        return (
            3,
            String::new(),
            "BD-019: BD-002 handoff lacks members\n".to_owned(),
        );
    };

    let allow = match scope::check_allowlist(repo_root) {
        Ok((report, _)) => report,
        Err(f) => return check_failures("BD-019 check-allowlist", &f),
    };
    let layers = match scope::check_layers_full(repo_root) {
        Ok(r) => r,
        Err(f) => return check_failures("BD-019 check-layers", &f),
    };
    let seals = match scope::check_seals(repo_root) {
        Ok(r) => r,
        Err(f) => return check_failures("BD-019 check-seals", &f),
    };
    let contracts = match scope::check_contracts_full(repo_root) {
        Ok(r) => r,
        Err(f) => return check_failures("BD-019 check-contracts", &f),
    };

    let main_agree = sorted(allow.main_crates.clone()) == sorted(ws_members.clone());
    let ingest_agree = sorted(allow.ingest_crates.clone()) == sorted(ws_ingest.clone());
    let admitted: Vec<String> = sorted(ws_members.iter().chain(&ws_ingest).cloned().collect());
    let contracts_agree = sorted(contracts.checked_crates.clone()) == admitted;
    let within_ceiling = allow.main_crates.len() <= allow.max_main_crates;
    let mut contract_paths = Vec::new();
    for name in &admitted {
        let dir = if ws_ingest.contains(name) {
            "closures/ingest".to_owned()
        } else if let Some((_, p)) = ws_paths.iter().find(|(n, _)| n == name) {
            p.clone()
        } else {
            return (
                3,
                String::new(),
                format!("BD-019: BD-002 handoff has no path for {name}\n"),
            );
        };
        contract_paths.push((name.clone(), format!("{dir}/CONTRACT.md")));
    }
    if !(main_agree
        && ingest_agree
        && contracts_agree
        && within_ceiling
        && layers.core_dependency_count == 0)
    {
        return (
            1,
            String::new(),
            format!(
                "BD-019 disagrees with BD-002: main={main_agree} ingest={ingest_agree} contracts={contracts_agree} ceiling={within_ceiling} core_deps={}\n",
                layers.core_dependency_count
            ),
        );
    }
    let allowlist_blake3 = match file_blake3(repo_root, "registries/allowlist.toml") {
        Ok(d) => d,
        Err(e) => return (5, String::new(), format!("BD-019: {e}\n")),
    };
    let bins: Vec<String> = allow.bins.iter().map(|(c, b)| format!("{c}:{b}")).collect();

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-019\",\"gates\":[\"GATE-SCOPE-01\",\"GATE-LAYER-01\",\"GATE-CONTRACT-01\"],\"active_milestone\":{},\"allowlist_row\":{},\"max_main_crates\":{},\"main_crate_count\":{},\"main_crates\":{},\"ingest_crates\":{},\"bins\":{},\"active_verbs\":{},\"layer_checked_crates\":{},\"layer_checked_modules\":{},\"layer_checked_edges\":{},\"core_dependency_count\":0,\"active_seals\":{},\"seal_call_sites\":{},\"contract_checked_crates\":{},\"boundary_modules\":{},\"refusal_citations_verified\":{},\"upstream_members_agree\":true,\"allowlist_blake3\":{},\"scope_repo_digest\":{},\"contracts\":{},\"handoff_path\":{}}}\n",
        q(allow.active_milestone.as_str()),
        q(&allow.active_row.id),
        allow.max_main_crates,
        allow.main_crates.len(),
        q_arr(allow.main_crates.iter().map(String::as_str)),
        q_arr(allow.ingest_crates.iter().map(String::as_str)),
        q_arr(bins.iter().map(String::as_str)),
        allow.active_verbs,
        layers.checked_crates,
        layers.checked_modules,
        layers.checked_edges,
        seals.active_seals,
        seals.authorized_call_sites,
        contracts.checked_crates.len(),
        contracts.checked_boundary_modules.len(),
        contracts.refusal_citations_verified,
        q(&allowlist_blake3),
        q(&allow.repo_digest),
        q_obj(&contract_paths),
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// BD-020: stack lock, drift, closure, pin-bump dry run
// ============================================================================

fn step_bd020(args: &[String], repo_root: &Path, world_dir: &Path) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, BD020_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    let ws = match read_handoff(args, "--workspace", world_dir, "BD-020", "BD-002") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let (Some(ws_channel), Some(ws_stable)) =
        (jstr(&ws, &["toolchain_channel"]), jstr(&ws, &["stable_s0"]))
    else {
        return (
            3,
            String::new(),
            "BD-020: BD-002 handoff lacks the toolchain\n".to_owned(),
        );
    };

    let lock_before = match file_blake3(repo_root, "franken-stack.lock") {
        Ok(d) => d,
        Err(e) => return (5, String::new(), format!("BD-020: {e}\n")),
    };
    let drift = match stack::check_stack_drift(repo_root) {
        Ok(r) => r,
        Err(f) => return stack_failures("BD-020 stack drift", &f),
    };
    let closure = match stack::check_closure(repo_root, false) {
        Ok(r) => r,
        Err(f) => return stack_failures("BD-020 check-closure", &f),
    };
    let bump = match stack::run_repo_pin_bump_dry_run(repo_root) {
        Ok(r) => r,
        Err(f) => return stack_failures("BD-020 pin-bump dry run", &f),
    };
    let lock_after = match file_blake3(repo_root, "franken-stack.lock") {
        Ok(d) => d,
        Err(e) => return (5, String::new(), format!("BD-020: {e}\n")),
    };
    let lock = match fs::read_to_string(repo_root.join("franken-stack.lock"))
        .map_err(|e| e.to_string())
        .and_then(|raw| StackLock::parse(&raw).map_err(|f| f.detail))
    {
        Ok(l) => l,
        Err(e) => return (6, String::new(), format!("BD-020: {e}\n")),
    };
    let rust_row = lock.row("FD-RUST-00");
    let rust_pin = rust_row.map_or("", |r| r.pin.as_str());
    let toolchain_agrees =
        rust_pin == ws_channel && rust_row.and_then(|r| r.stable_s0.as_deref()) == Some(ws_stable);
    let bump_ok = bump.touched_crates <= bump.max_crates
        && bump.estimated_agent_days_tenths <= bump.max_agent_days_tenths
        && bump.coupled_rows_consistent
        && bump.original_lock_digest == drift.lock_digest
        && bump.bumped_lock_digest != bump.original_lock_digest;
    let closure_ok = closure.main_asupersync_ids == 1
        && closure.banned_crates == 0
        && closure.stray_cx == 0
        && closure.lock_digest == drift.lock_digest;
    let untouched = lock_before == lock_after;
    if !(toolchain_agrees && bump_ok && closure_ok && untouched) {
        return (
            1,
            String::new(),
            format!(
                "BD-020 failed: toolchain_agrees={toolchain_agrees} (FD-RUST-00 pin {rust_pin} vs BD-002 {ws_channel}), pin_bump={bump_ok}, closure={closure_ok}, lock_untouched={untouched}\n"
            ),
        );
    }
    let row_ids: Vec<&str> = lock.rows.iter().map(|r| r.id.as_str()).collect();

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-020\",\"gates\":[\"GATE-SUB-01\",\"GATE-PIN-BUMP\"],\"lock_canonical_digest\":{},\"lock_blake3\":{},\"total_rows\":{},\"admitted_rows\":{},\"candidate_rows\":{},\"row_ids\":{},\"drift_findings\":0,\"fd_rust_00_pin\":{},\"toolchain_agrees_with_bd002\":true,\"main_asupersync_ids\":{},\"asupersync_version\":{},\"banned_crates\":0,\"stray_cx\":0,\"cx_checked_files\":{},\"checked_manifests\":{},\"ingest_closure_digest\":{},\"pin_bump_row\":{},\"pin_bump_from\":{},\"pin_bump_to\":{},\"pin_bump_touched_crates\":{},\"pin_bump_max_crates\":{},\"pin_bump_within_budget\":true,\"live_lock_untouched\":true,\"handoff_path\":{}}}\n",
        q(&drift.lock_digest),
        q(&lock_after),
        drift.total_rows,
        drift.admitted_rows,
        drift.candidate_rows,
        q_arr(row_ids),
        q(rust_pin),
        closure.main_asupersync_ids,
        q(&closure.main_asupersync_version),
        closure.checked_cx_files,
        closure.checked_manifests,
        q(&closure.ingest_closure_digest),
        q(&bump.row_id),
        q(&bump.from_version),
        q(&bump.to_version),
        bump.touched_crates,
        bump.max_crates,
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// BD-060: `fdcare scope status`, `stack show`, `crate contract`
// ============================================================================

/// Run `fdcare <argv> --json` read-only from the copies pinned into the binary.
fn fdcare_json(bin: &Path, repo_root: &Path, argv: &[&str]) -> Result<(i32, JsonValue), String> {
    let out = crate::refusals::fdcare_command(bin)
        .args(argv)
        .arg("--json")
        .current_dir(repo_root)
        .env_remove("FDCARE_REGISTRIES_DIR")
        .env("SOURCE_DATE_EPOCH", EPOCH)
        .output()
        .map_err(|e| format!("cannot spawn fdcare: {e}"))?;
    let code = out.status.code().unwrap_or(5);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let v = parse_json(stdout.trim()).map_err(|e| {
        format!(
            "`fdcare {}` printed no JSON envelope (exit {code}): {e}",
            argv.join(" ")
        )
    })?;
    Ok((code, v))
}

fn step_bd060(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, BD060_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    let sc = match read_handoff(args, "--scope", world_dir, "BD-060", "BD-019") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let st = match read_handoff(args, "--stack", world_dir, "BD-060", "BD-020") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let (
        Some(milestone),
        Some(row),
        Some(max),
        Some(main),
        Some(ingest),
        Some(allow_digest),
        Some(contracts),
    ) = (
        jstr(&sc, &["active_milestone"]),
        jstr(&sc, &["allowlist_row"]),
        jint(&sc, &["max_main_crates"]),
        jstrs(&sc, &["main_crates"]),
        jstrs(&sc, &["ingest_crates"]),
        jstr(&sc, &["allowlist_blake3"]),
        jobj_strs(&sc, &["contracts"]),
    )
    else {
        return (
            3,
            String::new(),
            "BD-060: BD-019 handoff is incomplete\n".to_owned(),
        );
    };
    let (Some(lock_blake3), Some(lock_canonical), Some(total_rows), Some(row_ids), Some(rust_pin)) = (
        jstr(&st, &["lock_blake3"]),
        jstr(&st, &["lock_canonical_digest"]),
        jint(&st, &["total_rows"]),
        jstrs(&st, &["row_ids"]),
        jstr(&st, &["fd_rust_00_pin"]),
    ) else {
        return (
            3,
            String::new(),
            "BD-060: BD-020 handoff is incomplete\n".to_owned(),
        );
    };
    let bin = match fdcare_bin.filter(|p| p.is_file()) {
        Some(p) => p.to_path_buf(),
        None => match crate::refusals::resolve_or_build_fdcare_bin(repo_root) {
            Ok(b) => b,
            Err(e) => return (5, String::new(), format!("BD-060: resolve fdcare: {e}\n")),
        },
    };
    let allow_before = file_blake3(repo_root, "registries/allowlist.toml");

    // `scope status`: the allowlist pinned into the binary is the tree's (BD-019's digest).
    let scope = match fdcare_json(&bin, repo_root, &["scope", "status"]) {
        Ok((0, v)) => v,
        Ok((code, _)) => {
            return (
                code,
                String::new(),
                "BD-060: fdcare scope status refused\n".to_owned(),
            );
        }
        Err(e) => return (5, String::new(), format!("BD-060: {e}\n")),
    };
    let s = |k: &str| jstr(&scope, &["data", "scope", k]).unwrap_or("").to_owned();
    let scope_main = jstrs(&scope, &["data", "scope", "main_crates"]).unwrap_or_default();
    let scope_ingest = jstrs(&scope, &["data", "scope", "ingest_crates"]).unwrap_or_default();
    let allowlist_agrees = s("allowlist_digest") == allow_digest;
    let main_agree = sorted(scope_main) == sorted(main.clone());
    let scope_ok = s("active_milestone") == milestone
        && s("row") == row
        && s("max_main_crates") == max.to_string()
        && sorted(scope_ingest) == sorted(ingest)
        && jbool(&scope, &["data", "scope", "within_ceiling"]) == Some(true);

    // `stack show`: the lock pinned into the binary is the tree's (BD-020's digest and rows).
    let stack_v = match fdcare_json(&bin, repo_root, &["stack", "show"]) {
        Ok((0, v)) => v,
        Ok((code, _)) => {
            return (
                code,
                String::new(),
                "BD-060: fdcare stack show refused\n".to_owned(),
            );
        }
        Err(e) => return (5, String::new(), format!("BD-060: {e}\n")),
    };
    let shown_ids: Vec<String> = match jget(&stack_v, &["data", "stack", "rows"]) {
        Some(JsonValue::Array(rows)) => rows
            .iter()
            .filter_map(|r| jstr(r, &["id"]).map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    let shown_rust_pin = match jget(&stack_v, &["data", "stack", "rows"]) {
        Some(JsonValue::Array(rows)) => rows
            .iter()
            .find(|r| jstr(r, &["id"]) == Some("FD-RUST-00"))
            .and_then(|r| jstr(r, &["pin"]))
            .unwrap_or("")
            .to_owned(),
        _ => String::new(),
    };
    let lock_agrees = jstr(&stack_v, &["data", "stack", "lock_digest"]) == Some(lock_blake3);
    let rows_agree = shown_ids == row_ids
        && jstr(&stack_v, &["data", "stack", "rows_count"])
            == Some(total_rows.to_string().as_str())
        && shown_rust_pin == rust_pin;
    let read_only = jbool(&stack_v, &["data", "stack", "read_only"]) == Some(true);

    // `crate contract <crate>` for every admitted crate: nine headings, the tree's bytes.
    let want_headings = workspace::REQUIRED_CONTRACT_HEADINGS.len().to_string();
    let mut contract_digests_agree = 0usize;
    let mut contract_mismatch = Vec::new();
    for (name, rel) in &contracts {
        let v = match fdcare_json(&bin, repo_root, &["crate", "contract", name.as_str()]) {
            Ok((0, v)) => v,
            Ok((code, _)) => {
                return (
                    code,
                    String::new(),
                    format!("BD-060: fdcare crate contract {name} refused\n"),
                );
            }
            Err(e) => return (5, String::new(), format!("BD-060: {e}\n")),
        };
        let tree = file_blake3(repo_root, rel).unwrap_or_default();
        if jstr(&v, &["data", "contract", "contract_digest"]) == Some(tree.as_str())
            && jstr(&v, &["data", "contract", "headings"]) == Some(want_headings.as_str())
        {
            contract_digests_agree += 1;
        } else {
            contract_mismatch.push(name.clone());
        }
    }

    // The reads are read-only: the lock and allowlist bytes are unchanged and drift stays clean.
    let lock_unchanged = file_blake3(repo_root, "franken-stack.lock").as_deref() == Ok(lock_blake3)
        && file_blake3(repo_root, "registries/allowlist.toml") == allow_before;
    let drift_after = match stack::check_stack_drift(repo_root) {
        Ok(r) if r.lock_digest == lock_canonical => 0usize,
        Ok(_) => 1,
        Err(f) => f.len(),
    };
    if !(allowlist_agrees
        && main_agree
        && scope_ok
        && lock_agrees
        && rows_agree
        && read_only
        && contract_mismatch.is_empty()
        && lock_unchanged
        && drift_after == 0)
    {
        return (
            1,
            String::new(),
            format!(
                "BD-060 disagrees with BD-019/BD-020: allowlist_digest={allowlist_agrees} main={main_agree} scope={scope_ok} lock_digest={lock_agrees} rows={rows_agree} read_only={read_only} contracts_mismatch={contract_mismatch:?} lock_unchanged={lock_unchanged} drift_after={drift_after}\n"
            ),
        );
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-060\",\"verbs\":[\"scope status\",\"stack show\",\"crate contract\"],\"active_milestone\":{},\"allowlist_digest_agrees\":true,\"main_crates_agree\":true,\"stack_rows\":{total_rows},\"lock_digest_agrees\":true,\"row_ids_agree\":true,\"read_only\":true,\"contracts_read\":{},\"contract_headings\":{want_headings},\"contract_digests_agree\":{contract_digests_agree},\"lock_unchanged\":true,\"drift_after\":0,\"handoff_path\":{}}}\n",
        q(milestone),
        contracts.len(),
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// BD-225: the airlock row of the `fdcare-ingest` bin (portable half of `audit:ingest-airlock`)
// ============================================================================

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn step_bd225(args: &[String], repo_root: &Path, world_dir: &Path) -> (i32, String, String) {
    let (out_rel, out_path, omit) = match output_target(args, world_dir, BD225_OUT) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };
    let ws = match read_handoff(args, "--workspace", world_dir, "BD-225", "BD-002") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let st = match read_handoff(args, "--stack", world_dir, "BD-225", "BD-020") {
        Ok(v) => v,
        Err(e) => return (3, String::new(), e),
    };
    let (Some(release), Some(commit), Some(bd020_closure)) = (
        jstr(&ws, &["rustc_release"]),
        jstr(&ws, &["rustc_commit"]),
        jstr(&st, &["ingest_closure_digest"]),
    ) else {
        return (
            3,
            String::new(),
            "BD-225: BD-002/BD-020 handoff is incomplete\n".to_owned(),
        );
    };

    let rows = match airlock::parse_airlock_rows(repo_root) {
        Ok(r) => r,
        Err(f) => return airlock_failure("BD-225 airlock rows", &f),
    };
    let bins = match airlock::check_bins_have_rows(repo_root, &rows) {
        Ok(b) => b,
        Err(f) => return airlock_failure("BD-225 bins", &f),
    };
    let Some(row) = rows.iter().find(|r| r.bin == INGEST_BIN) else {
        return (
            8,
            String::new(),
            "BD-225: no airlock row for fdcare-ingest\n".to_owned(),
        );
    };
    let closure = match airlock::verify_row_digests(repo_root, row) {
        Ok(d) => d,
        Err(f) => return airlock_failure("BD-225 row digests", &f),
    };
    let b = &row.budget;
    let shape_ok = is_hex64(&row.closure)
        && is_hex64(&row.producer)
        && is_hex64(&row.binary)
        && row.closure == row.producer
        && !row.build_hosts.is_empty()
        && !row.sibling_trees.is_empty()
        && row.sibling_trees.iter().all(|t| is_hex64(&t.digest))
        && [
            b.stdout_max_bytes,
            b.stderr_max_bytes,
            b.line_max_bytes,
            b.max_lines,
            b.cpu_ms,
            b.memory_bytes,
            b.deadline_ms,
        ]
        .iter()
        .all(|n| *n > 0);
    let commit9 = commit.get(..9).unwrap_or(commit);
    let build_env_names_rustc = row
        .build_env
        .contains(&format!("rustc-{release} {commit9}"));
    let agrees = closure == bd020_closure && closure == row.closure;
    let bins_ok = bins == [INGEST_BIN];
    if !(shape_ok && build_env_names_rustc && agrees && bins_ok) {
        return (
            1,
            String::new(),
            format!(
                "BD-225 failed: shape={shape_ok} build_env_names_rustc-{release}-{commit9}={build_env_names_rustc} closure_agrees_with_bd020={agrees} bins={bins:?}\n"
            ),
        );
    }

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-225\",\"gate\":\"audit:ingest-airlock\",\"row_id\":{},\"lane\":{},\"effect_class\":{},\"bins\":{},\"closure_digest\":{},\"closure_equals_producer\":true,\"closure_recomputed\":true,\"closure_agrees_with_bd020\":true,\"sibling_trees\":{},\"build_env_names_pinned_rustc\":true,\"build_hosts\":{},\"receipts\":{},\"binary_digest_recorded\":true,\"binary_digest_compared\":false,\"binary_compare\":\"not-run: the admitted binary digest is bound to build_hosts\",\"audit_digest\":{},\"handoff_path\":{}}}\n",
        q(&row.id),
        q(&row.lane),
        q(row.effect.as_str()),
        q_arr(bins.iter().map(String::as_str)),
        q(&closure),
        row.sibling_trees.len(),
        q_arr(row.build_hosts.iter().map(String::as_str)),
        row.receipts.len(),
        q(&airlock::row_digest(row)),
        q(&out_rel),
    );
    finish(payload, &out_path, omit)
}

// ============================================================================
// Negative steps: each checker on a sandbox copy (pristine passes, one mutation refuses)
// ============================================================================

/// One refusal as a checker reported it.
struct Refused {
    code: &'static str,
    name: &'static str,
    exit_code: i32,
    fix: &'static str,
    detail: String,
}

impl From<CheckFailure> for Refused {
    fn from(f: CheckFailure) -> Self {
        Self {
            code: f.code,
            name: f.name,
            exit_code: f.exit_code,
            fix: f.fix,
            detail: f.detail,
        }
    }
}

impl From<StackFailure> for Refused {
    fn from(f: StackFailure) -> Self {
        let c = f.into_check_failure();
        Self {
            code: c.code,
            name: c.name,
            exit_code: c.exit_code,
            fix: c.fix,
            detail: c.detail,
        }
    }
}

impl From<AirlockFailure> for Refused {
    fn from(f: AirlockFailure) -> Self {
        let detail = format!("[{}] {}", f.limit, f.detail);
        Self {
            code: f.code,
            name: f.name,
            exit_code: f.exit_code,
            fix: f.fix,
            detail,
        }
    }
}

fn refused<T, E: Into<Refused>>(r: Result<T, Vec<E>>) -> Result<T, Vec<Refused>> {
    r.map_err(|v| v.into_iter().map(Into::into).collect())
}

fn refused_one<T, E: Into<Refused>>(r: Result<T, E>) -> Result<T, Vec<Refused>> {
    r.map_err(|e| vec![e.into()])
}

/// What a negative step observed.
struct NegOutcome {
    bead: &'static str,
    case: &'static str,
    checker: &'static str,
    expected: u16,
    marker: &'static str,
    /// Paths to blank out of details (copy root, sandbox, repo), most specific first.
    scrub: Vec<(PathBuf, &'static str)>,
    /// `Err` when the step could not be set up or the pristine copy did not pass.
    setup: Result<(), String>,
    /// The checker's result on the mutated copy.
    result: Result<(), Vec<Refused>>,
}

impl NegOutcome {
    fn new(
        bead: &'static str,
        case: &'static str,
        checker: &'static str,
        expected: u16,
        marker: &'static str,
    ) -> Self {
        Self {
            bead,
            case,
            checker,
            expected,
            marker,
            scrub: Vec::new(),
            setup: Ok(()),
            result: Ok(()),
        }
    }

    fn scrub(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (p, label) in &self.scrub {
            let s = p.display().to_string();
            if !s.is_empty() {
                out = out.replace(&s, label);
            }
        }
        out
    }

    fn render(self) -> (i32, String, String) {
        if let Err(e) = &self.setup {
            return (
                1,
                String::new(),
                format!("{} {}: {}\n", self.bead, self.case, self.scrub(e)),
            );
        }
        let findings = match &self.result {
            Ok(()) => {
                return (
                    1,
                    String::new(),
                    format!(
                        "{} {}: the mutated copy passed {}\n",
                        self.bead, self.case, self.checker
                    ),
                );
            }
            Err(f) => f,
        };
        let want = format!("FDCARE-REF-{}", self.expected);
        let codes: Vec<&str> = findings.iter().map(|f| f.code).collect();
        if codes.is_empty() || codes.iter().any(|c| *c != want) {
            return (
                1,
                String::new(),
                format!(
                    "{} {}: {} refused {codes:?}, expected only {want}\n",
                    self.bead, self.case, self.checker
                ),
            );
        }
        // One mutation can surface as several findings (a new edge also closes transitive
        // paths); the step reports the finding that names the mutation.
        let Some((first, detail)) = findings
            .iter()
            .map(|f| (f, self.scrub(&f.detail)))
            .find(|(_, d)| d.contains(self.marker))
        else {
            return (
                1,
                String::new(),
                format!(
                    "{} {}: no refusal names the mutation ({:?}): {}\n",
                    self.bead,
                    self.case,
                    self.marker,
                    self.scrub(&findings[0].detail)
                ),
            );
        };
        let catalog = RefusalCatalog::embedded_m0();
        let Some(row) =
            RefusalCode::new(self.expected).and_then(|c| catalog.get_active(c.as_u16()))
        else {
            return (
                1,
                String::new(),
                format!("{want} is not an active catalogue row\n"),
            );
        };
        if row.name != first.name || i32::from(row.exit.as_u8()) != first.exit_code {
            return (
                1,
                String::new(),
                format!(
                    "{want}: {} reports {} exit {}, the catalogue {} exit {}\n",
                    self.checker,
                    first.name,
                    first.exit_code,
                    row.name,
                    row.exit.as_u8()
                ),
            );
        }
        let line = format!(
            "{{\"ok\":false,\"bead\":{},\"case\":{},\"checker\":{},\"control_passed\":true,\"refusal_code\":{},\"refusal_name\":{},\"refusal_family\":{},\"exit_code\":{},\"refusal_fix\":{},\"findings\":{},\"detail\":{}}}\n",
            q(self.bead),
            q(self.case),
            q(self.checker),
            q(first.code),
            q(first.name),
            q(&row.family),
            first.exit_code,
            q(first.fix),
            findings.len(),
            q(&detail),
        );
        (first.exit_code, line, String::new())
    }
}

/// A fresh copy root `wp02/neg/<case>[-n]` inside the sandbox.
fn neg_root(world_dir: &Path, case: &str) -> Result<PathBuf, String> {
    let mut n = 0u32;
    loop {
        let rel = if n == 0 {
            format!("wp02/neg/{case}")
        } else {
            format!("wp02/neg/{case}-{n}")
        };
        let p = resolve_sandbox_rel(world_dir, &rel)?;
        if !p.exists() {
            fs::create_dir_all(&p).map_err(|e| format!("create {rel}: {e}"))?;
            return Ok(p);
        }
        n += 1;
    }
}

fn copy_entry(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|e| format!("{}: {e}", src.display()))?;
    if meta.is_dir() {
        fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
        let mut entries: Vec<PathBuf> = fs::read_dir(src)
            .map_err(|e| format!("read {}: {e}", src.display()))?
            .flatten()
            .map(|e| e.path())
            .collect();
        entries.sort();
        for p in entries {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if name == "target" || name == ".git" || name.starts_with(".rch-target") {
                continue;
            }
            copy_entry(&p, &dst.join(name))?;
        }
        Ok(())
    } else if meta.is_file() {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        fs::copy(src, dst)
            .map(|_| ())
            .map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))
    } else {
        Err(format!(
            "{} is neither a file nor a directory",
            src.display()
        ))
    }
}

/// Copy `rels` (files or trees; absent ones skipped) from the live tree into `dst`, read-only.
fn mirror(repo_root: &Path, dst: &Path, rels: &[&str]) -> Result<(), String> {
    for rel in rels {
        let src = repo_root.join(rel);
        if src.exists() {
            copy_entry(&src, &dst.join(rel))?;
        }
    }
    Ok(())
}

fn edit_file(
    root: &Path,
    rel: &str,
    f: impl FnOnce(String) -> Result<String, String>,
) -> Result<(), String> {
    let p = root.join(rel);
    let text = fs::read_to_string(&p).map_err(|e| format!("read {rel}: {e}"))?;
    fs::write(&p, f(text)?).map_err(|e| format!("write {rel}: {e}"))
}

fn append(root: &Path, rel: &str, extra: &'static str) -> Result<(), String> {
    edit_file(root, rel, |t| Ok(t + extra))
}

/// Set up the copy, check the pristine copy passes, mutate it, and run the checker again.
fn run_neg(
    mut o: NegOutcome,
    repo_root: &Path,
    world_dir: &Path,
    rels: &[&str],
    check: impl Fn(&Path) -> Result<(), Vec<Refused>>,
    mutate: impl FnOnce(&Path) -> Result<(), String>,
) -> NegOutcome {
    let root = match neg_root(world_dir, o.case) {
        Ok(r) => r,
        Err(e) => {
            o.setup = Err(e);
            return o;
        }
    };
    o.scrub = vec![
        (root.clone(), "<copy>"),
        (world_dir.to_path_buf(), "<sandbox>"),
        (repo_root.to_path_buf(), "<repo>"),
    ];
    o.setup = mirror(repo_root, &root, rels)
        .and_then(|()| {
            check(&root).map_err(|f| {
                let lines: Vec<String> = f
                    .iter()
                    .map(|r| format!("{} {}", r.code, r.detail))
                    .collect();
                format!("the pristine copy did not pass: {}", lines.join("; "))
            })
        })
        .and_then(|()| mutate(&root));
    if o.setup.is_ok() {
        o.result = check(&root);
    }
    o
}

/// BD-002 (`check-deps`): `asupersync` named by `fdcare-world`, outside its admitted confinement.
fn neg_512_rider_crate(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-002",
        "rider-crate-in-main",
        "check-deps",
        512,
        "asupersync",
    );
    let mut rels: Vec<String> = [
        "Cargo.toml",
        "deny.toml",
        "franken-stack.lock",
        "closures/ingest/Cargo.toml",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    match read_main_members(repo_root) {
        Ok((members, _)) => rels.extend(members.iter().map(|m| format!("{}/Cargo.toml", m.path))),
        Err(e) => {
            return NegOutcome { setup: Err(e), ..o };
        }
    }
    let rels: Vec<&str> = rels.iter().map(String::as_str).collect();
    run_neg(
        o,
        repo_root,
        world_dir,
        &rels,
        |r| refused(workspace::check_deps(r)).map(|_| ()),
        |r| {
            edit_file(r, "crates/fdcare-world/Cargo.toml", |t| {
                if t.contains("[dependencies]\n") {
                    Ok(t.replacen(
                        "[dependencies]\n",
                        "[dependencies]\nasupersync = \"=0.7.0\"\n",
                        1,
                    ))
                } else {
                    Err("crates/fdcare-world/Cargo.toml has no [dependencies] table".to_owned())
                }
            })
        },
    )
}

/// BD-002/BD-020 (`check-toolchain` and `stack drift`): the root toolchain file leaves `FD-RUST-00`.
fn neg_513_toolchain_drift(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-020",
        "toolchain-drift",
        "stack drift + check-toolchain",
        513,
        "FD-RUST-00",
    );
    run_neg(
        o,
        repo_root,
        world_dir,
        STACK_COPY,
        |r| {
            // `stack drift` reports the row; `check-toolchain` is re-checked below.
            let toolchain = refused(workspace::check_toolchain(r));
            match (refused(stack::check_stack_drift(r)), toolchain) {
                (Err(drift), _) => Err(drift),
                (Ok(_), Err(tc)) => Err(tc),
                (Ok(_), Ok(_)) => Ok(()),
            }
        },
        |r| {
            fs::write(
                r.join("rust-toolchain.toml"),
                "[toolchain]\nchannel = \"nightly-2026-07-06\"\n",
            )
            .map_err(|e| format!("write rust-toolchain.toml: {e}"))
        },
    )
    .and_check(|r| {
        // `check-toolchain` must refuse the same mutation with the same code.
        match workspace::check_toolchain(r) {
            Err(f) if f.iter().all(|x| x.code == "FDCARE-REF-513") => Ok(()),
            Err(f) => Err(format!(
                "check-toolchain refused {:?}",
                f.iter().map(|x| x.code).collect::<Vec<_>>()
            )),
            Ok(_) => Err("check-toolchain passed the drifted toolchain file".to_owned()),
        }
    })
}

impl NegOutcome {
    /// A second checker that must also refuse the mutated copy; `result` keeps the first's findings.
    fn and_check(mut self, f: impl FnOnce(&Path) -> Result<(), String>) -> Self {
        if self.setup.is_ok()
            && let Some((root, _)) = self.scrub.first()
            && let Err(e) = f(&root.clone())
        {
            self.setup = Err(e);
        }
        self
    }
}

/// BD-019 (`check-allowlist`, `GATE-SCOPE-01`): a crate directory the M0 row does not admit.
fn neg_524_extra_crate(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-019",
        "extra-crate-dir",
        "check-allowlist",
        524,
        "fdcare-demand",
    );
    run_neg(
        o,
        repo_root,
        world_dir,
        SCOPE_COPY,
        |r| refused(scope::check_allowlist_full(r)).map(|_| ()),
        |r| fs::create_dir_all(r.join("crates/fdcare-demand/src")).map_err(|e| e.to_string()),
    )
}

/// BD-019 (`check-layers`, `GATE-LAYER-01`): `fdcare-world` (W) names `fdcare-runtime` (R).
fn neg_525_back_edge(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-019",
        "layer-back-edge",
        "check-layers",
        525,
        "fdcare-runtime",
    );
    run_neg(
        o,
        repo_root,
        world_dir,
        SCOPE_COPY,
        |r| refused(scope::check_layers_full(r)).map(|_| ()),
        |r| {
            append(
                r,
                "crates/fdcare-world/src/lib.rs",
                "\nuse fdcare_runtime::regions;\n",
            )
        },
    )
}

/// BD-019 (`check-contracts`, `GATE-CONTRACT-01`): `fdcare-core`'s contract loses `No-Claims`.
fn neg_526_missing_heading(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-019",
        "contract-heading-missing",
        "check-contracts",
        526,
        "fdcare-core",
    );
    run_neg(
        o,
        repo_root,
        world_dir,
        SCOPE_COPY,
        |r| refused(scope::check_contracts_full(r)).map(|_| ()),
        |r| {
            edit_file(r, "crates/fdcare-core/CONTRACT.md", |t| {
                if t.contains("## No-Claims") {
                    Ok(t.replacen("## No-Claims", "## Removed Heading", 1))
                } else {
                    Err("crates/fdcare-core/CONTRACT.md has no `## No-Claims` heading".to_owned())
                }
            })
        },
    )
}

/// Append a second `asupersync` package (`0.7.1`) to a `Cargo.lock` text.
fn duplicate_asupersync_package(lock: &str) -> Result<String, String> {
    let start = lock
        .find("[[package]]\nname = \"asupersync\"\n")
        .ok_or("Cargo.lock has no asupersync package")?;
    let len = lock[start..]
        .find("\n\n")
        .map_or(lock.len() - start, |i| i + 1);
    let block = &lock[start..start + len];
    let version = block
        .lines()
        .find(|l| l.starts_with("version = "))
        .ok_or("asupersync package has no version")?;
    let second = block.replacen(version, "version = \"0.7.1\"", 1);
    let mut out = lock.trim_end().to_owned();
    out.push_str("\n\n");
    out.push_str(second.trim_end());
    out.push('\n');
    Ok(out)
}

/// BD-020 (`check-closure`, `GATE-SUB-01`): the main closure's lock resolves two `asupersync` ids.
fn neg_510_second_runtime_id(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-020",
        "second-runtime-id",
        "check-closure (Cargo.lock)",
        510,
        "2 asupersync entries",
    );
    run_neg(
        o,
        repo_root,
        world_dir,
        &["franken-stack.lock", "Cargo.lock"],
        |r| {
            let raw = fs::read_to_string(r.join("franken-stack.lock")).map_err(|e| {
                vec![Refused::from(StackFailure::stack_lock_drift(
                    None,
                    e.to_string(),
                ))]
            })?;
            let lock = refused_one(StackLock::parse(&raw))?;
            refused(stack::check_cargo_lock_closure(
                "main",
                &r.join("Cargo.lock"),
                &lock,
                true,
            ))
            .map(|_| ())
        },
        |r| edit_file(r, "Cargo.lock", |t| duplicate_asupersync_package(&t)),
    )
}

/// BD-020 (`check-cx`, `GATE-SUB-01`): `fdcare-world` names the runtime's `Cx`.
fn neg_511_stray_cx(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new("BD-020", "stray-cx", "check-cx", 511, "fdcare-world");
    run_neg(
        o,
        repo_root,
        world_dir,
        &["crates", "closures/ingest"],
        |r| refused(stack::check_cx_strict(r)).map(|_| ()),
        |r| {
            append(
                r,
                "crates/fdcare-world/src/lib.rs",
                "\nuse asupersync::Cx;\n",
            )
        },
    )
}

fn ingest_row(repo_root: &Path) -> Result<AirlockRow, String> {
    let rows = airlock::parse_airlock_rows(repo_root).map_err(|f| f.to_string())?;
    rows.into_iter()
        .find(|r| r.bin == INGEST_BIN)
        .ok_or_else(|| "no airlock row for fdcare-ingest".to_owned())
}

/// BD-225 (`audit:ingest-airlock`): the ingest source changes after admission.
fn neg_514_closure_changed(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    changed_ingest_input(repo_root, world_dir, "closure-changed-after-admission", "closures/ingest/src/main.rs")
}

fn neg_514_core_changed(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    changed_ingest_input(repo_root, world_dir, "core-changed-after-admission", "crates/fdcare-core/src/lib.rs")
}

fn changed_ingest_input(repo_root: &Path, world_dir: &Path, case: &'static str, input: &'static str) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-225",
        case,
        "verify_row_digests",
        514,
        "source closure hashes to",
    );
    let row = match ingest_row(repo_root) {
        Ok(r) => r,
        Err(e) => return NegOutcome { setup: Err(e), ..o },
    };
    let rels: Vec<&str> = INGEST_ROOT_INPUTS
        .iter()
        .chain(INGEST_TREE_INPUTS)
        .copied()
        .collect();
    run_neg(
        o,
        repo_root,
        world_dir,
        &rels,
        |r| refused_one(airlock::verify_row_digests(r, &row)).map(|_| ()),
        |r| append(r, input, "// changed after admission\n"),
    )
}

/// Change just the recorded sibling. A changed core file would fail the
/// closure check first and would never exercise the sibling comparison.
fn neg_514_sibling(repo_root: &Path, _world_dir: &Path) -> NegOutcome {
    let mut outcome = NegOutcome::new("BD-225", "sibling-digest", "verify_row_digests", 514, "sibling tree");
    let mut row = match ingest_row(repo_root) {
        Ok(r) => r,
        Err(e) => return NegOutcome { setup: Err(e), ..outcome },
    };
    outcome.setup = airlock::verify_row_digests(repo_root, &row)
        .map_err(|e| e.to_string())
        .and_then(|_| {
            let sibling = row.sibling_trees.first_mut().ok_or("missing core sibling")?;
            sibling.digest = Digest32::blake3(b"planted:stale-core").to_hex();
            Ok(())
        });
    if outcome.setup.is_ok() {
        outcome.result = refused_one(airlock::verify_row_digests(repo_root, &row)).map(|_| ());
    }
    outcome
}

/// BD-225 (`audit:ingest-airlock`): a second ingest bin without an airlock row.
fn neg_524_second_bin(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let o = NegOutcome::new(
        "BD-225",
        "second-ingest-bin",
        "check_bins_have_rows",
        524,
        "fdcare-fetch",
    );
    let rows = match airlock::parse_airlock_rows(repo_root) {
        Ok(r) => r,
        Err(f) => {
            return NegOutcome {
                setup: Err(f.to_string()),
                ..o
            };
        }
    };
    run_neg(
        o,
        repo_root,
        world_dir,
        &["closures/ingest/Cargo.toml", "closures/ingest/src"],
        |r| refused_one(airlock::check_bins_have_rows(r, &rows)).map(|_| ()),
        |r| {
            let bin = r.join("closures/ingest/src/bin/fdcare-fetch.rs");
            write_artifact(&bin, b"fn main() {}\n")
        },
    )
}

/// BD-225 (`run_airlocked`): the admitted call finds no binary to start.
fn neg_515_binary_absent(repo_root: &Path, world_dir: &Path) -> NegOutcome {
    let mut o = NegOutcome::new(
        "BD-225",
        "admitted-binary-absent",
        "run_airlocked",
        515,
        "cannot read",
    );
    let row = match ingest_row(repo_root) {
        Ok(r) => r,
        Err(e) => return NegOutcome { setup: Err(e), ..o },
    };
    let root = match neg_root(world_dir, o.case) {
        Ok(r) => r,
        Err(e) => return NegOutcome { setup: Err(e), ..o },
    };
    o.scrub = vec![
        (root.clone(), "<copy>"),
        (world_dir.to_path_buf(), "<sandbox>"),
        (repo_root.to_path_buf(), "<repo>"),
    ];
    let bin = root.join("absent").join(INGEST_BIN);
    if bin.exists() {
        o.setup = Err("the absent-binary path exists".to_owned());
        return o;
    }
    let spec = CallSpec {
        expect_binary: Some(row.binary.clone()),
        ..CallSpec::default()
    };
    o.result = refused_one(airlock::run_airlocked(&bin, &spec, &row.budget)).map(|_| ());
    o
}

// ============================================================================
// Helpers
// ============================================================================

pub(crate) fn output_target(
    args: &[String],
    world_dir: &Path,
    default_rel: &str,
) -> Result<(String, PathBuf, bool), String> {
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| default_rel.to_owned());
    let out_path = resolve_sandbox_rel(world_dir, &out_rel)?;
    Ok((out_rel, out_path, has_flag(args, "--omit-output")))
}

pub(crate) fn finish(payload: String, out_path: &Path, omit: bool) -> (i32, String, String) {
    if !omit && let Err(e) = write_artifact(out_path, payload.as_bytes()) {
        return (5, String::new(), format!("{e}\n"));
    }
    (0, payload, String::new())
}

pub(crate) fn read_handoff(
    args: &[String],
    flag: &str,
    world_dir: &Path,
    bead: &str,
    upstream: &str,
) -> Result<JsonValue, String> {
    let rel = parse_flag(args, flag)
        .ok_or_else(|| format!("{bead}: missing {flag} <rel> ({upstream} handoff)\n"))?;
    let path = resolve_sandbox_rel(world_dir, &rel).map_err(|e| format!("{bead}: {e}\n"))?;
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("{bead}: missing {upstream} handoff '{rel}': {}\n", e.kind()))?;
    let v = parse_json(raw.trim())
        .map_err(|e| format!("{bead}: invalid {upstream} handoff '{rel}': {e}\n"))?;
    if jbool(&v, &["ok"]) == Some(true) {
        Ok(v)
    } else {
        Err(format!("{bead}: {upstream} handoff '{rel}' is not ok\n"))
    }
}

fn check_failures(label: &str, f: &[CheckFailure]) -> (i32, String, String) {
    let exit = f.iter().map(|x| x.exit_code).max().unwrap_or(1);
    let lines: Vec<String> = f.iter().map(ToString::to_string).collect();
    (
        exit,
        String::new(),
        format!("{label} failed:\n{}\n", lines.join("\n")),
    )
}

fn stack_failures(label: &str, f: &[StackFailure]) -> (i32, String, String) {
    let lines: Vec<String> = f
        .iter()
        .map(|x| format!("{} {}", x.code, x.detail))
        .collect();
    let exit = f.iter().map(|x| x.exit_code).max().unwrap_or(1);
    (
        exit,
        String::new(),
        format!("{label} failed:\n{}\n", lines.join("\n")),
    )
}

fn airlock_failure(label: &str, f: &AirlockFailure) -> (i32, String, String) {
    (f.exit_code, String::new(), format!("{label} failed: {f}\n"))
}

fn file_blake3(repo_root: &Path, rel: &str) -> Result<String, String> {
    fs::read(repo_root.join(rel))
        .map(|b| Digest32::blake3(&b).to_hex())
        .map_err(|e| format!("cannot read {rel}: {e}"))
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

pub(crate) fn real_world_refusal(world: &str) -> (i32, String, String) {
    let catalog = RefusalCatalog::embedded_m0();
    let Some(row) = RefusalCode::new(325).and_then(|c| catalog.get_active(c.as_u16())) else {
        return (
            8,
            String::new(),
            "refusal 325 is not an active catalogue row\n".to_owned(),
        );
    };
    let exit = i32::from(row.exit.as_u8());
    let line = format!(
        "{{\"ok\":false,\"refusal_code\":{},\"refusal_name\":{},\"refusal_family\":{},\"exit_code\":{exit},\"refusal_fix\":{},\"detail\":{}}}\n",
        q(&row.id),
        q(&row.name),
        q(&row.family),
        q(&row.fix_hint),
        q(&format!(
            "world '{world}' targets the Real lane, closed through M4"
        )),
    );
    (exit, line, String::new())
}

pub(crate) fn jget<'a>(v: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    let mut cur = v;
    for seg in path {
        cur = match cur {
            JsonValue::Object(m) => m.get(*seg)?,
            JsonValue::Array(a) => a.get(seg.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(cur)
}

pub(crate) fn jstr<'a>(v: &'a JsonValue, path: &[&str]) -> Option<&'a str> {
    match jget(v, path)? {
        JsonValue::Str(s) => Some(s.as_str()),
        _ => None,
    }
}

pub(crate) fn jint(v: &JsonValue, path: &[&str]) -> Option<i128> {
    match jget(v, path)? {
        JsonValue::Int(n) => Some(*n),
        _ => None,
    }
}

pub(crate) fn jbool(v: &JsonValue, path: &[&str]) -> Option<bool> {
    match jget(v, path)? {
        JsonValue::Bool(b) => Some(*b),
        _ => None,
    }
}

fn jstrs(v: &JsonValue, path: &[&str]) -> Option<Vec<String>> {
    match jget(v, path)? {
        JsonValue::Array(a) => a
            .iter()
            .map(|x| match x {
                JsonValue::Str(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// A JSON object of strings as `(key, value)` pairs in key order.
pub(crate) fn jobj_strs(v: &JsonValue, path: &[&str]) -> Option<Vec<(String, String)>> {
    match jget(v, path)? {
        JsonValue::Object(m) => m
            .iter()
            .map(|(k, x)| match x {
                JsonValue::Str(s) => Some((k.clone(), s.clone())),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

pub(crate) fn q(s: &str) -> String {
    format!("\"{}\"", json_escape(s))
}

pub(crate) fn q_arr<'a>(items: impl IntoIterator<Item = &'a str>) -> String {
    let parts: Vec<String> = items.into_iter().map(q).collect();
    format!("[{}]", parts.join(","))
}

pub(crate) fn q_obj(pairs: &[(String, String)]) -> String {
    let parts: Vec<String> = pairs
        .iter()
        .map(|(k, v)| format!("{}:{}", q(k), q(v)))
        .collect();
    format!("{{{}}}", parts.join(","))
}

pub(crate) fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

pub(crate) fn is_real_world_id(world_id: &str) -> bool {
    let lower = world_id.trim().to_ascii_lowercase();
    lower == "real"
        || lower.starts_with("real-")
        || lower.starts_with("real_")
        || lower == "prod"
        || lower.starts_with("prod-")
        || lower.starts_with("prod_")
}

pub(crate) fn resolve_sandbox_rel(world_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.trim().is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains("..")
    {
        return Err(format!("unsafe sandbox-relative path '{rel}'"));
    }
    Ok(world_dir.join(rel))
}

pub(crate) fn write_artifact(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create dir '{}': {e}", parent.display()))?;
    }
    fs::write(path, bytes).map_err(|e| format!("write '{}': {e}", path.display()))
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
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingest_and_s0_changes_refuse_before_launch_but_build_outputs_do_not_count() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let original = stack::compute_ingest_closure_digest(root).unwrap();
        let siblings = airlock::current_sibling_trees(root);
        let row = ingest_row(root).unwrap();
        assert_eq!(row.closure, row.producer);
        let rels: Vec<_> = INGEST_ROOT_INPUTS.iter().chain(INGEST_TREE_INPUTS)
            .copied().chain([airlock::AIRLOCKS_REGISTRY]).collect();
        let world = root.join("target/test-logs/.readmission");
        for (input, core) in [("closures/ingest/src/main.rs", false), ("crates/fdcare-core/src/lib.rs", true)] {
            let copy = neg_root(&world, if core { "s0" } else { "ingest" }).unwrap();
            mirror(root, &copy, &rels).unwrap();
            for tree in INGEST_TREE_INPUTS {
                for rel in ["target/debug/output", ".rch-target-a/cache", ".git/index"] {
                    let path = copy.join(tree).join(rel);
                    fs::create_dir_all(path.parent().unwrap()).unwrap();
                    fs::write(path, b"excluded").unwrap();
                }
            }
            assert_eq!(stack::compute_ingest_closure_digest(&copy).unwrap(), original);
            assert_eq!(airlock::current_sibling_trees(&copy), siblings);
            append(&copy, input, "// changed input\n").unwrap();
            let changed = stack::compute_ingest_closure_digest(&copy).unwrap();
            assert_ne!(changed, original);
            assert_ne!(changed.to_hex(), row.closure);
            assert_eq!(airlock::current_sibling_trees(&copy) != siblings, core);
            for args in [vec!["--inputs-only"], vec!["--json"], vec!["--planted", "binary-digest"], vec!["--planted", "producer-digest"]] {
                let argv: Vec<_> = args.into_iter().map(String::from).collect();
                let (code, text, _) = airlock::execute_check_airlock_subcommand(&argv, &copy);
                assert_eq!(code, 8, "{text}");
                let doc = parse_json(text.trim()).unwrap();
                assert_eq!(jstr(&doc, &["refusal_code"]), Some("FDCARE-REF-514"));
                assert_eq!(jstr(&doc, &["limit"]), Some("closure"));
                assert!(text.contains(&changed.to_hex()), "{text}");
                assert!(!airlock::admitted_binary_path(&copy).exists());
            }
        }
    }

    #[test]
    fn second_asupersync_package_is_appended_with_its_own_version() {
        let lock = "version = 4\n\n[[package]]\nname = \"asupersync\"\nversion = \"0.7.0\"\nsource = \"registry+x\"\nchecksum = \"ab\"\n\n[[package]]\nname = \"zz\"\nversion = \"1.0.0\"\n";
        let out = duplicate_asupersync_package(lock).expect("duplicate");
        assert_eq!(out.matches("name = \"asupersync\"").count(), 2);
        assert!(out.contains("version = \"0.7.0\""));
        assert!(out.ends_with("[[package]]\nname = \"asupersync\"\nversion = \"0.7.1\"\nsource = \"registry+x\"\nchecksum = \"ab\"\n"));
        assert!(duplicate_asupersync_package("version = 4\n").is_err());
    }

    #[test]
    fn negative_details_never_carry_sandbox_or_repo_paths() {
        let mut o = NegOutcome::new("BD-020", "x", "c", 513, "m");
        o.scrub = vec![
            (PathBuf::from("/r/target/sb/wp02/neg/x"), "<copy>"),
            (PathBuf::from("/r/target/sb"), "<sandbox>"),
            (PathBuf::from("/r"), "<repo>"),
        ];
        assert_eq!(
            o.scrub("read /r/target/sb/wp02/neg/x/a.toml and /r/target/sb/b and /r/c"),
            "read <copy>/a.toml and <sandbox>/b and <repo>/c"
        );
    }

    #[test]
    fn a_mutation_the_checker_passes_or_a_wrong_code_fails_the_step() {
        let mut o = NegOutcome::new("BD-019", "x", "c", 524, "m");
        assert_eq!(
            o.render().0,
            1,
            "a passing mutated copy is a failed negative"
        );
        o = NegOutcome::new("BD-019", "x", "c", 524, "m");
        o.result = Err(vec![Refused::from(CheckFailure::layer_back_edge("m"))]);
        assert_eq!(
            o.render().0,
            1,
            "525 where 524 is expected is a failed negative"
        );
        o = NegOutcome::new("BD-019", "x", "c", 524, "m");
        o.result = Err(vec![Refused::from(CheckFailure::not_on_allowlist(
            "names m",
        ))]);
        let (code, out, _) = o.render();
        assert_eq!(code, 8);
        assert!(out.contains("\"refusal_family\":\"SCOPE-VERIFY\""), "{out}");

        // The finding that names the mutation is reported, wherever it falls.
        let edge = |d: &str| Refused::from(CheckFailure::layer_back_edge(d));
        o = NegOutcome::new("BD-019", "x", "c", 525, "fdcare-runtime");
        o.result = Err(vec![
            edge("transitive path a -> b"),
            edge("direct edge w -> fdcare-runtime"),
        ]);
        let (code, out, _) = o.render();
        assert_eq!(code, 8);
        assert!(
            out.contains("\"findings\":2") && out.contains("direct edge w"),
            "{out}"
        );
        o = NegOutcome::new("BD-019", "x", "c", 525, "fdcare-runtime");
        o.result = Err(vec![edge("transitive path a -> b")]);
        assert_eq!(
            o.render().0,
            1,
            "a refusal that never names the mutation fails"
        );
    }

    #[test]
    fn handoff_paths_stay_inside_the_sandbox() {
        let dir = Path::new("/sb");
        assert!(resolve_sandbox_rel(dir, "../x").is_err());
        assert!(resolve_sandbox_rel(dir, "/etc/x").is_err());
        assert_eq!(
            resolve_sandbox_rel(dir, "wp02/a.json"),
            Ok(PathBuf::from("/sb/wp02/a.json"))
        );
    }
}
