//! `xtask lab-run` wrapper for the never-shipped `fdcare-lab` deterministic `LabRuntime`
//! harness (`BD-013`, plan §29.1, §29.5, §41).
//!
//! `xtask` lives in layer T and depends only on S0 `fdcare-core` (never `fdcare-runtime`,
//! preserving `INV-CX-1` and `GATE-SUB-01`). `xtask lab-run` therefore resolves (or builds
//! offline with `-j 1`) the never-shipped `fdcare-lab` binary from `crates/fdcare-runtime/lab/main.rs`
//! and forwards CLI flags verbatim.

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Binary target name declared in `crates/fdcare-runtime/Cargo.toml` (`never_shipped_bins`).
pub const LAB_BIN_NAME: &str = "fdcare-lab";

/// Exact 12 fed oracle names required by `BD-013` and `asupersync =0.7.0` (`E110`).
pub const FED_ORACLE_NAMES: [&str; 12] = [
    "task_leak",
    "obligation_leak",
    "quiescence",
    "loser_drain",
    "finalizer",
    "region_tree",
    "deadline_monotone",
    "cancellation_protocol",
    "cancel_correctness",
    "down_order",
    "supervision",
    "reply_linearity",
];

/// Valid `--suite` names accepted by `xtask lab-run` / `fdcare-lab`.
pub const VALID_SUITES: [&str; 5] = ["a1", "a2", "b", "sec", "all"];

/// Usage text for `xtask lab-run --help`.
#[must_use]
pub fn lab_run_usage() -> String {
    "Usage: xtask lab-run [--suite a1|a2|b|sec|all] [--seeds 0..9 | --seed N | --nightly] [--planted-leak] [--log-file <path>] [--json]\n\
     \n\
     Runs the never-shipped deterministic LabRuntime harness (`fdcare-lab`) with one fresh\n\
     `LabRuntime::new(LabConfig::new(seed))` per seed and all 12 fed oracles (`E110`).\n\
     Never uses `#[lab_test]` and never ships in release bundles.\n"
        .to_owned()
}

/// Execute `xtask lab-run <args...>` and return `(exit_code, stdout, stderr)`.
#[must_use]
pub fn execute_lab_run_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    execute_lab_run_subcommand_with_net_denied(args, repo_root, false)
}

/// Execute `xtask lab-run <args...>` with an explicit offline-sandbox posture (`force_net_denied`).
///
/// Used by `xtask e2e`'s in-process fallback so both in-process and OS-sandboxed `e2e:lab-run`
/// steps consistently propagate `FDCARE_E2E_NET_DENIED=1` and explicitly record
/// `sec_variant = "offline_net_denied"` + `skipped = ["sec_e_loopback_positive_control"]`.
#[must_use]
pub fn execute_lab_run_subcommand_with_net_denied(
    args: &[String],
    repo_root: &Path,
    force_net_denied: bool,
) -> (i32, String, String) {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return (0, lab_run_usage(), String::new());
    }

    let bin = match resolve_or_build_fdcare_lab_bin(repo_root) {
        Ok(path) => path,
        Err(err) => {
            return (
                5,
                String::new(),
                format!("xtask lab-run failed to locate or build `{LAB_BIN_NAME}`: {err}\n"),
            );
        }
    };

    let mut cmd = Command::new(&bin);
    cmd.args(args).current_dir(repo_root);
    if force_net_denied {
        cmd.env("FDCARE_E2E_NET_DENIED", "1");
    }

    let output = match cmd.output() {
        Ok(out) => out,
        Err(err) => {
            return (
                5,
                String::new(),
                format!(
                    "xtask lab-run failed to spawn `{}`: {err}\n",
                    bin.display()
                ),
            );
        }
    };

    let code = output.status.code().unwrap_or(5);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (code, stdout, stderr)
}

/// Locate the compiled never-shipped `fdcare-lab` binary, building it via `cargo` if missing
/// or stale relative to `crates/fdcare-runtime` lab sources.
pub fn resolve_or_build_fdcare_lab_bin(repo_root: &Path) -> Result<PathBuf, String> {
    // 1. Explicit env overrides are trusted as-is (e.g. test harnesses passing a prebuilt bin).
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

    // 2. Discover compiled candidate paths (current target profile, CARGO_TARGET_DIR, repo target).
    let candidates = candidate_lab_bin_paths(repo_root);
    let existing = find_existing_candidate(&candidates);

    if let Some(ref found) = existing
        && binary_is_fresh(found, repo_root)
    {
        return Ok(found.clone());
    }

    // 3. Build `fdcare-lab` via `cargo` (always honoring the rch shim; never absolute cargo path).
    let net_denied = std::env::var("FDCARE_E2E_NET_DENIED").as_deref() == Ok("1");
    let build_res = build_fdcare_lab_bin(repo_root, true).or_else(|offline_err| {
        if net_denied {
            Err(offline_err)
        } else {
            build_fdcare_lab_bin(repo_root, false)
                .map_err(|online_err| format!("{offline_err}; online retry failed: {online_err}"))
        }
    });

    match build_res {
        Ok(()) => {
            let refreshed = candidate_lab_bin_paths(repo_root);
            find_existing_candidate(&refreshed).ok_or_else(|| {
                format!(
                    "cargo build succeeded for `{LAB_BIN_NAME}`, but binary was not found in {:?}",
                    refreshed
                )
            })
        }
        Err(build_err) => {
            // If an existing binary is already on disk under a network-denied sandbox (where the
            // macOS `rch` shim cannot reach remote builders), use that prebuilt binary.
            if let Some(found) = existing
                && net_denied
            {
                return Ok(found);
            }
            Err(build_err)
        }
    }
}

fn inferred_target_dir_from_current_exe() -> Option<PathBuf> {
    if std::env::var_os("CARGO_TARGET_DIR").is_some() {
        return None;
    }
    let cur = std::env::current_exe().ok()?;
    for ancestor in cur.ancestors().skip(1) {
        if let Some(name) = ancestor.file_name().and_then(|s| s.to_str())
            && (name == "debug" || name == "release")
            && let Some(target_dir) = ancestor.parent()
            && (target_dir.join("CACHEDIR.TAG").is_file()
                || target_dir.join(".rustc_info.json").is_file())
        {
            return Some(target_dir.to_path_buf());
        }
    }
    None
}

/// Dedicated sub-build target directory used when compiling `fdcare-lab` from inside a
/// running `cargo test` process so the nested `cargo build` never deadlocks on the outer
/// `cargo test`'s `.cargo-lock` in `CARGO_TARGET_DIR`.
#[must_use]
pub fn lab_subbuild_target_dir(repo_root: &Path) -> PathBuf {
    let env_td = std::env::var_os("CARGO_TARGET_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let inferred = inferred_target_dir_from_current_exe();
    resolve_lab_subbuild_target_dir(repo_root, env_td.as_deref(), inferred.as_deref())
}

fn resolve_lab_subbuild_target_dir(
    repo_root: &Path,
    env_target_dir: Option<&Path>,
    inferred_outer_target_dir: Option<&Path>,
) -> PathBuf {
    let repo_target = repo_root.join("target");
    if let Some(outer) = env_target_dir.or(inferred_outer_target_dir) {
        if outer == repo_target {
            return repo_target.join("fdcare-lab-subbuild");
        }
        if let Some(name) = outer.file_name().and_then(|s| s.to_str())
            && !name.is_empty()
        {
            return outer.with_file_name(format!("{name}-lab-subbuild"));
        }
        return outer.join("fdcare-lab-subbuild");
    }
    repo_target.join("fdcare-lab-subbuild")
}

fn build_fdcare_lab_bin(repo_root: &Path, offline: bool) -> Result<(), String> {
    let subbuild_dir = lab_subbuild_target_dir(repo_root);
    let mut cmd = Command::new("cargo");
    cmd.env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_BUILD_TARGET_DIR")
        .arg("build");
    if offline {
        cmd.arg("--offline");
    }
    cmd.arg("--target-dir").arg(&subbuild_dir);
    cmd.args([
        "--locked",
        "-j",
        "1",
        "-p",
        "fdcare-runtime",
        "--bin",
        LAB_BIN_NAME,
    ])
    .current_dir(repo_root);

    let out = cmd
        .output()
        .map_err(|e| format!("failed to invoke `cargo build` for `{LAB_BIN_NAME}`: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let tail: String = stderr
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        Err(format!(
            "`cargo build` (offline={offline}) exited with {}: {tail}",
            out.status
        ))
    }
}

fn candidate_lab_bin_paths(repo_root: &Path) -> Vec<PathBuf> {
    let exe_name = bin_filename(LAB_BIN_NAME);
    let mut out = Vec::new();

    let subbuild_dir = lab_subbuild_target_dir(repo_root);
    out.push(subbuild_dir.join("debug").join(&exe_name));
    out.push(subbuild_dir.join("release").join(&exe_name));

    if let Ok(cur) = std::env::current_exe() {
        for ancestor in cur.ancestors().skip(1) {
            if let Some(name) = ancestor.file_name().and_then(|s| s.to_str())
                && (name == "debug" || name == "release")
            {
                out.push(ancestor.join(&exe_name));
                break;
            }
        }
        if let Some(dir) = cur.parent() {
            out.push(dir.join(&exe_name));
            // When running inside `target/<profile>/deps/<test-bin>`, check `target/<profile>/`.
            if let Some(profile_dir) = dir.parent() {
                out.push(profile_dir.join(&exe_name));
            }
        }
    }

    if let Some(target_dir) = std::env::var_os("CARGO_TARGET_DIR") {
        let td = PathBuf::from(target_dir);
        out.push(td.join("debug").join(&exe_name));
        out.push(td.join("release").join(&exe_name));
    }

    out.push(repo_root.join("target").join("debug").join(&exe_name));
    out.push(repo_root.join("target").join("release").join(&exe_name));

    let mut deduped = Vec::with_capacity(out.len());
    for p in out {
        if !deduped.contains(&p) {
            deduped.push(p);
        }
    }
    deduped
}

fn find_existing_candidate(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

fn binary_is_fresh(bin_path: &Path, repo_root: &Path) -> bool {
    let Ok(bin_mtime) = fs::metadata(bin_path).and_then(|m| m.modified()) else {
        return false;
    };
    let sources = [
        repo_root.join("crates/fdcare-runtime/Cargo.toml"),
        repo_root.join("crates/fdcare-runtime/lab/main.rs"),
        repo_root.join("crates/fdcare-runtime/src/lab.rs"),
        repo_root.join("crates/fdcare-runtime/src/sec.rs"),
        repo_root.join("crates/fdcare-runtime/src/lib.rs"),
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

fn bin_filename(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives under repo root")
            .to_path_buf()
    }

    #[test]
    fn lab_run_help_returns_zero_and_documents_flags() {
        let root = repo_root();
        let (code, stdout, stderr) = execute_lab_run_subcommand(&["--help".to_owned()], &root);
        assert_eq!(code, 0);
        assert!(stderr.is_empty());
        for tok in [
            "xtask lab-run",
            "--suite",
            "--seeds",
            "--seed",
            "--nightly",
            "--planted-leak",
            "--log-file",
            "--json",
            "LabRuntime",
        ] {
            assert!(stdout.contains(tok), "usage missing '{tok}': {stdout}");
        }
    }

    #[test]
    fn fed_oracle_names_match_exact_12_roster() {
        assert_eq!(FED_ORACLE_NAMES.len(), 12);
        assert_eq!(FED_ORACLE_NAMES[0], "task_leak");
        assert_eq!(FED_ORACLE_NAMES[2], "quiescence");
        assert_eq!(FED_ORACLE_NAMES[11], "reply_linearity");
    }

    #[test]
    fn candidate_paths_include_repo_target_debug_and_release() {
        let root = repo_root();
        let candidates = candidate_lab_bin_paths(&root);
        assert!(
            candidates.contains(&root.join("target/debug").join(bin_filename(LAB_BIN_NAME))),
            "missing target/debug/fdcare-lab in {candidates:?}"
        );
        assert!(
            candidates.contains(&root.join("target/release").join(bin_filename(LAB_BIN_NAME))),
            "missing target/release/fdcare-lab in {candidates:?}"
        );
    }

    #[test]
    fn find_existing_candidate_selects_first_present_file() {
        let root = repo_root();
        let missing = root.join("target/__nonexistent_fdcare_lab_bin__");
        let existing = root.join("Cargo.toml");
        let chosen = find_existing_candidate(&[missing, existing.clone()]);
        assert_eq!(chosen, Some(existing));
    }

    #[test]
    fn nested_lab_build_target_dir_is_disjoint_from_outer_target_dir() {
        let root = repo_root();

        // Explicit CARGO_TARGET_DIR case (e.g. rch worker pool target dir or $BUILD_SSD).
        let outer_env = PathBuf::from("/data/projects/franken_deathcare/.rch-target-worker-1");
        let sub_env = resolve_lab_subbuild_target_dir(&root, Some(&outer_env), None);
        assert_ne!(
            sub_env, outer_env,
            "nested lab build target dir must never equal outer CARGO_TARGET_DIR"
        );
        assert_eq!(
            sub_env,
            PathBuf::from("/data/projects/franken_deathcare/.rch-target-worker-1-lab-subbuild")
        );

        // Inferred outer target dir case (non-repo-local).
        let inferred = PathBuf::from("/tmp/cargo-outer-target");
        let sub_inf = resolve_lab_subbuild_target_dir(&root, None, Some(&inferred));
        assert_ne!(
            sub_inf, inferred,
            "nested lab build target dir must never equal inferred outer target dir"
        );

        // Repo-local target dir case (`<repo_root>/target`) stays gitignored and disjoint.
        let repo_target = root.join("target");
        let sub_repo = resolve_lab_subbuild_target_dir(&root, Some(&repo_target), None);
        assert_ne!(sub_repo, repo_target);
        assert_eq!(sub_repo, repo_target.join("fdcare-lab-subbuild"));

        let sub_default = resolve_lab_subbuild_target_dir(&root, None, None);
        assert_ne!(sub_default, repo_target);
        assert_eq!(sub_default, repo_target.join("fdcare-lab-subbuild"));

        // Live environment: nested build target dir must differ from outer target dir and appear
        // in candidate_lab_bin_paths so freshly built binaries are resolved immediately.
        let live_sub = lab_subbuild_target_dir(&root);
        if let Some(env_td) = std::env::var_os("CARGO_TARGET_DIR").filter(|v| !v.is_empty()) {
            assert_ne!(
                live_sub,
                PathBuf::from(env_td),
                "live nested lab build target dir must differ from CARGO_TARGET_DIR"
            );
        }
        if let Some(inf_td) = inferred_target_dir_from_current_exe() {
            assert_ne!(
                live_sub, inf_td,
                "live nested lab build target dir must differ from inferred outer target dir"
            );
        }
        assert_ne!(live_sub, repo_target);
        let candidates = candidate_lab_bin_paths(&root);
        assert!(
            candidates.contains(&live_sub.join("debug").join(bin_filename(LAB_BIN_NAME))),
            "candidate_lab_bin_paths must check disjoint subbuild dir: {candidates:?}"
        );
    }
}
