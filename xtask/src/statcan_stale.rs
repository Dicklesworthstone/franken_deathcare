//! Offline `e2e:statcan-stale` fixture for `BD-039` (`StatCan 13-10-0768` monthly lane;
//! `GATE-TAPE-01 (d)`).
//!
//! Seeds a real Sim `FilesystemStore` partition (`CELL-FCST` + `CELL-TAPE`) via
//! `fdcare-lab --statcan-stale-seed` with a StatCan `13-10-0768` capture (`T0 = 8_600_000s`),
//! advances the synthetic clock (`SOURCE_DATE_EPOCH`) past the 45-day threshold, and proves through
//! the real compiled `fdcare` binary:
//! 1. Fresh read at day 45 (`T0 + 45d`) exits `0` with `state = "Live"`;
//! 2. Stale read at day 46 (`T0 + 46d`) exits `4` with `state = "Stale"`;
//! 3. Gate-eligible `forecast score` on the stale StatCan lane refuses `234` (`SourceStale`, exit `6`);
//! 4. StatCan registrations exist and `forecast lanes` renders `source_state = "Stale"` (exit `4`)
//!    while paused (`n_eff = 0`);
//! 5. Appending a new release (`fdcare-lab --statcan-stale-release` at `T1 = T0 + 47d`) returns
//!    `tape status` and `forecast lanes` cleanly to `Live` (exit `0`) while preserving prior vintages
//!    (`capture_count = "2"`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::registry::{TomlValue, parse_toml};

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step};

const DIR: &str = "statcan-stale";
const WORLD: &str = "sim:W-statcan-e2e";
const TENANT: &str = "operator-statcan";
/// `T0 + 45 days` (`8_600_000 + 45 * 86_400 = 12_488_000`): boundary — still `Live`.
const BOUNDARY_45D_EPOCH: &str = "12488000";
/// `T0 + 46 days` (`8_600_000 + 46 * 86_400 = 12_574_400`): past threshold — `Stale`!
const STALE_46D_EPOCH: &str = "12574400";
/// `T0 + 48 days` (`8_600_000 + 48 * 86_400 = 12_747_200`): after new release at day 47 — `Live`!
const AFTER_RELEASE_48D_EPOCH: &str = "12747200";

const USAGE: &str = "Usage: xtask statcan-stale-fixture <seed|status-day-45-live|status-day-46-stale|score-stale-234|lanes-stale-registrations|new-release|status-after-release-live|lanes-after-release-live|tape-show-preserves-vintages>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn resolved_forecast_id(dir: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(dir.join("fixtures.toml")).map_err(err)?;
    let doc = parse_toml(&raw).map_err(err)?;
    doc.get("resolved_forecast_id")
        .and_then(TomlValue::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "fixtures.toml missing resolved_forecast_id".to_owned())
}

fn validate_fdcare_bin(fdcare_bin: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(fdcare_bin).map_err(|_| "fdcare binary path is unreadable")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("refusing to invoke symlink or non-file fdcare binary path".into());
    }
    let resolved = fdcare_bin.canonicalize().map_err(err)?;
    if resolved.file_stem().and_then(|s| s.to_str()) != Some("fdcare") {
        return Err("refusing to invoke non-fdcare binary path".into());
    }
    Ok(resolved)
}

fn invoke_fdcare(
    root: &Path,
    fdcare_bin: &Path,
    argv: &[&str],
    epoch: &str,
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = validate_fdcare_bin(fdcare_bin)?;
    let dir = root.join(DIR);
    let out = Command::new(&resolved_fdcare)
        .env_clear()
        .current_dir(root)
        .args(argv)
        .arg("--json")
        .env("FDCARE_WORLD", WORLD)
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", dir.join("fdcare-trace.jsonl"))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", epoch)
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

fn run_lab(repo_root: &Path, flag: &str, dir: &Path) -> (i32, String, String) {
    let lab = match crate::m0_reads::lab_binary(repo_root) {
        Ok(b) => b,
        Err(e) => return (5, String::new(), format!("resolve fdcare-lab: {e}\n")),
    };
    let out = match Command::new(lab).env_clear().arg(flag).arg(dir).output() {
        Ok(o) => o,
        Err(e) => return (5, String::new(), format!("spawn fdcare-lab: {e}\n")),
    };
    (
        out.status.code().unwrap_or(5),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// CLI entrypoint for `xtask statcan-stale-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-tmp/statcan-stale"));
    let fdcare_bin = std::env::var_os("FDCARE_BIN")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare_bin.as_deref())
}

/// Sandbox entrypoint invoked by `xtask e2e` (`e2e:statcan-stale`).
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    sandbox_root: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(phase) = args.first().map(String::as_str) else {
        return (2, String::new(), USAGE.to_owned());
    };
    if args.len() > 1 {
        return (2, String::new(), USAGE.to_owned());
    }
    let dir = sandbox_root.join(DIR);
    if phase == "seed" {
        return run_lab(repo_root, "--statcan-stale-seed", &dir);
    }
    if phase == "new-release" {
        return run_lab(repo_root, "--statcan-stale-release", &dir);
    }
    let Some(bin) = fdcare_bin else {
        return (
            5,
            String::new(),
            "FDCARE_BIN is required for statcan-stale-fixture phases\n".to_owned(),
        );
    };

    let res = match phase {
        "status-day-45-live" => invoke_fdcare(
            sandbox_root,
            bin,
            &["tape", "status", "--source", "statcan-13-10-0768"],
            BOUNDARY_45D_EPOCH,
        ),
        "status-day-46-stale" => invoke_fdcare(
            sandbox_root,
            bin,
            &["tape", "status", "--source", "statcan-13-10-0768"],
            STALE_46D_EPOCH,
        ),
        "score-stale-234" => match resolved_forecast_id(&dir) {
            Ok(id) => invoke_fdcare(
                sandbox_root,
                bin,
                &["forecast", "score", id.as_str()],
                STALE_46D_EPOCH,
            ),
            Err(e) => Err(e),
        },
        "lanes-stale-registrations" => {
            invoke_fdcare(sandbox_root, bin, &["forecast", "lanes"], STALE_46D_EPOCH)
        }
        "status-after-release-live" => invoke_fdcare(
            sandbox_root,
            bin,
            &["tape", "status", "--source", "statcan-13-10-0768"],
            AFTER_RELEASE_48D_EPOCH,
        ),
        "lanes-after-release-live" => invoke_fdcare(
            sandbox_root,
            bin,
            &["forecast", "lanes"],
            AFTER_RELEASE_48D_EPOCH,
        ),
        "tape-show-preserves-vintages" => invoke_fdcare(
            sandbox_root,
            bin,
            &["tape", "show", "--source", "statcan-13-10-0768"],
            AFTER_RELEASE_48D_EPOCH,
        ),
        other => {
            return (
                2,
                String::new(),
                format!("FDCARE-REF-346: unknown phase '{other}'\n{USAGE}"),
            );
        }
    };
    match res {
        Ok(triple) => triple,
        Err(e) => (5, String::new(), format!("{e}\n")),
    }
}

fn expect_paths(base: Expect, checks: &[(&str, JsonValue)]) -> Expect {
    checks.iter().fold(base, |acc, (ptr, val)| {
        acc.with_json_path(ptr, val.clone())
            .expect("valid json pointer")
    })
}

/// Build the registered `e2e:statcan-stale` script (`BD-039`, `GATE-TAPE-01 (d)`).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec![
                "xtask".to_owned(),
                "statcan-stale-fixture".to_owned(),
                phase.to_owned(),
            ],
            expect,
        )
    };
    let s = |v: &str| JsonValue::str(v);

    Script {
        name: "statcan-stale".to_owned(),
        description: "BD-039 StatCan 13-10-0768 staleness lifecycle: day-45 boundary Live (0), day-46 Stale (exit 4), gate-eligible scoring refused 234 (exit 6), registrations exist and render Stale, and new release restores Live while preserving prior vintage".to_owned(),
        world_id: "sim-statcan-stale-001".to_owned(),
        seed: 39,
        steps: vec![
            step(
                "statcan-stale-seed",
                "seed",
                expect_paths(
                    Expect::ok(),
                    &[("/ok", JsonValue::Bool(true)), ("/initial_vintage", s("statcan-cube-2026-03-21"))],
                ),
            ),
            step(
                "statcan-stale-day-45-boundary-live",
                "status-day-45-live",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/verb", s("tape status")),
                        ("/data/lanes/0/lane", s("statcan-13-10-0768")),
                        ("/data/lanes/0/state", s("Live")),
                    ],
                ),
            ),
            step(
                "statcan-stale-day-46-read-exit-4",
                "status-day-46-stale",
                expect_paths(
                    Expect::ok().with_exit(4),
                    &[
                        ("/verb", s("tape status")),
                        ("/data/lanes/0/lane", s("statcan-13-10-0768")),
                        ("/data/lanes/0/state", s("Stale")),
                    ],
                ),
            ),
            step(
                "statcan-stale-scoring-refused-234",
                "score-stale-234",
                expect_paths(
                    Expect::ok().with_exit(6).with_refusal(RefusalCode::from_u16(234)),
                    &[("/refusal/code", s("FDCARE-REF-234"))],
                ),
            ),
            step(
                "statcan-stale-registrations-render-stale",
                "lanes-stale-registrations",
                expect_paths(
                    Expect::ok().with_exit(4),
                    &[
                        ("/verb", s("forecast lanes")),
                        ("/data/lanes/0/lane", s("statcan-13-10-0768")),
                        ("/data/lanes/0/registration_count", s("2")),
                        ("/data/lanes/0/source_state", s("Stale")),
                    ],
                ),
            ),
            step(
                "statcan-stale-new-release",
                "new-release",
                expect_paths(
                    Expect::ok(),
                    &[("/ok", JsonValue::Bool(true)), ("/vintage", s("statcan-cube-2026-05-02"))],
                ),
            ),
            step(
                "statcan-stale-restored-live-status",
                "status-after-release-live",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/verb", s("tape status")),
                        ("/data/lanes/0/state", s("Live")),
                        ("/data/lanes/0/capture_count", s("2")),
                    ],
                ),
            ),
            step(
                "statcan-stale-restored-live-lanes",
                "lanes-after-release-live",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/verb", s("forecast lanes")),
                        ("/data/lanes/0/source_state", s("Live")),
                        ("/data/lanes/0/capture_count", s("2")),
                    ],
                ),
            ),
            step(
                "statcan-stale-preserves-prior-vintage",
                "tape-show-preserves-vintages",
                expect_paths(
                    Expect::ok(),
                    &[
                        ("/verb", s("tape show")),
                        ("/data/captures/0/vintage", s("statcan-cube-2026-03-21")),
                        ("/data/captures/1/vintage", s("statcan-cube-2026-05-02")),
                    ],
                ),
            ),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::e2e::{validate_argv, validate_world_id};

    #[test]
    fn statcan_stale_script_and_usage_errors_are_well_formed() {
        let script = e2e_script();
        assert_eq!(script.name, "statcan-stale");
        assert_eq!(script.steps.len(), 9);
        validate_world_id(&script.world_id).unwrap();
        for step in &script.steps {
            validate_argv(&step.argv).unwrap();
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (code, _, stderr) = execute_in_sandbox(
            &["bogus-phase".to_owned()],
            &repo,
            &repo,
            Some(Path::new("/nonexistent/fdcare")),
        );
        assert_eq!(code, 2);
        assert!(stderr.contains("FDCARE-REF-346"), "{stderr}");
    }
}
