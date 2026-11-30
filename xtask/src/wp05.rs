//! Composed WP-05 M0 end-to-end execution driver (`fdc-program-upi.1.83`, `e2e:wp-05-m0`,
//! plan §11.4–§11.5, §S10, §S12, App. H.1–H.3, App. I, §41.1).
//!
//! Composes the three WP-05 M0 beads in one deterministic offline Sim flow inside the isolated
//! `xtask e2e` sandbox (`FDCARE_WORLD_DIR`), with real on-disk handoff artifacts, real compiled
//! `fdcare` binary invocations, and zero mocks or synthetic stand-ins:
//! - **BD-007 (`xtask::registries` + `fdcare-core::registry`):** validates all `registries/*.toml`
//!   files (`check_registries`), human `.github/CODEOWNERS` coverage (`check_registry_owners`),
//!   canonical BLAKE3 digests (`digest_registries`), and active M0 compilation
//!   (`compile_active_registries`), then stages the verified registry set on disk under
//!   `wp05/staged_repo/` and emits `wp05/registries-bundle.json`.
//! - **BD-028 (`fdcare-core::refusal` + compiled `fdcare` binary + `GATE-REG-01`):** reads
//!   `wp05/registries-bundle.json` from disk, verifies `GATE-REG-01` (`check_gate_reg_01`) with
//!   zero mismatches, spawns the compiled `fdcare` binary with `FDCARE_REGISTRIES_DIR` pointed at
//!   BD-007's staged registries (`robot-docs refusals`, `robot-docs exit-codes`, `why 490`,
//!   `refusal explain 237`, and `why 999` capturing the live `FMT-ENV-1` refusal envelope to
//!   `wp05/live-fdcare-envelope.json`), proves exact digest parity with BD-007, and emits
//!   `wp05/refusals-handoff.json`.
//! - **BD-029 (`fdcare-claim::noclaim`):** reads both `wp05/registries-bundle.json` and
//!   `wp05/refusals-handoff.json` plus `wp05/live-fdcare-envelope.json`, loads `NoClaimLexicon`
//!   from BD-007's staged `no_claim_words.toml`, verifies `golden:flags-false`
//!   (`crates/fdcare-claim/tests/goldens/flags_false.json`), verifies all 12 hard-`false` §S12
//!   flags on BD-028's live `fdcare` refusal envelope (`verify_envelope_flags_json`), cross-checks
//!   BD-029 refusal metadata (`490` / `237`) against BD-028's live `fdcare why` output, scans
//!   clean permitted text with `CANONICAL_DISCLAIMER`, and emits `wp05/noclaim-handoff.json`.
//! - **Cross-component negative scenarios:**
//!   1. `neg-registry-missing-refusal`: mutates a staged copy of `registries/verbs.toml` to cite
//!      an unknown refusal code (`999`) with recomputed `[meta].digest`, verifying real
//!      `check_registries` rejects with `FDCARE-REF-526` (`h1.xref.resolve`, exit `8`).
//!   2. `neg-registry-pii`: injects a forbidden `decedent_name` field into a staged copy of
//!      `registries/verbs.toml` with recomputed `[meta].digest`, verifying real
//!      `check_registries` rejects with `FDCARE-REF-212` (`h1.pii.forbidden`, exit `7`).
//!   3. `neg-noclaim-consumer`: runs BD-029 `NoClaimLexicon` (loaded from BD-007's staged
//!      `no_claim_words.toml`) over consumer-facing bytes containing banned claim wording and
//!      cross-checks `RefusalCatalog::get_active(490)` -> `FDCARE-REF-490` (`NoClaimWording`,
//!      exit `7`, fix `"fdcare robot-docs lexicon"`).
//!   4. `neg-tampered-flag`: flips `"regulatory_compliance_claim":false` to `true` on BD-028's
//!      live `fdcare` refusal envelope from disk and runs `verify_envelope_flags_json` ->
//!      `FDCARE-REF-237` (`EnvelopeFlagViolation`, exit `8`, fix `"output quarantined (G-ENV-1)"`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_claim::noclaim::{
    CANONICAL_DISCLAIMER, FlagViolationReason, NO_CLAIM_FLAG_COUNT, NoClaimError, NoClaimFlags,
    NoClaimLexicon, REFUSAL_CODE_ENVELOPE_FLAG_VIOLATION, REFUSAL_CODE_NO_CLAIM_WORDING,
    REFUSAL_EXIT_ENVELOPE_FLAG_VIOLATION, REFUSAL_EXIT_NO_CLAIM_WORDING,
    REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION, REFUSAL_FIX_NO_CLAIM_WORDING, verify_envelope_flags_json,
    verify_flags_false_golden,
};
use fdcare_core::ids::Digest32;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::registry::{Milestone, canonical_digest, parse_toml};

use crate::e2e::log::{JsonValue, parse_json};
use crate::refusals::{check_gate_reg_01, resolve_or_build_fdcare_bin};
use crate::registries::{
    check_registries, check_registry_owners, compile_active_registries, digest_registries,
};

/// Repository-relative path to the checked-in `golden:flags-false` artifact (BD-029).
pub const FLAGS_FALSE_GOLDEN_RELPATH: &str = "crates/fdcare-claim/tests/goldens/flags_false.json";

/// Sandbox-relative path to the BD-007 composed registries handoff bundle.
pub const WP05_REGISTRIES_BUNDLE_RELPATH: &str = "wp05/registries-bundle.json";

/// Sandbox-relative directory holding BD-007's staged repository (`registries/` + `.github/CODEOWNERS`).
pub const WP05_STAGED_REPO_RELPATH: &str = "wp05/staged_repo";

/// Sandbox-relative directory holding BD-007's staged `registries/*.toml` files.
pub const WP05_STAGED_REGISTRIES_RELPATH: &str = "wp05/staged_repo/registries";

/// Sandbox-relative path to the BD-028 refusals and live `fdcare` handoff artifact.
pub const WP05_REFUSALS_HANDOFF_RELPATH: &str = "wp05/refusals-handoff.json";

/// Sandbox-relative path to the live `FMT-ENV-1` refusal envelope emitted by the real `fdcare` binary.
pub const WP05_LIVE_ENVELOPE_RELPATH: &str = "wp05/live-fdcare-envelope.json";

/// Sandbox-relative path to the BD-029 lexicon and `golden:flags-false` handoff artifact.
pub const WP05_NOCLAIM_HANDOFF_RELPATH: &str = "wp05/noclaim-handoff.json";

const DEFAULT_WORLD_ID: &str = "sim-wp05-m0-001";
const DEFAULT_SEED: u64 = 5;

/// Usage text for `xtask wp05-m0`.
#[must_use]
pub fn wp05_usage() -> String {
    "Usage: xtask wp05-m0 <registries-bundle|refusals-handoff|lexicon-flags-handoff|neg-registry-missing-refusal|neg-registry-pii|neg-noclaim-consumer|neg-tampered-flag> [flags]\n"
        .to_owned()
}

/// Execute `xtask wp05-m0 <step> ...` reading world directory, world id, seed, and `fdcare`
/// binary location from the isolated sandbox environment.
#[must_use]
pub fn execute_wp05_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp05-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_WORLD_ID.to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(DEFAULT_SEED);

    execute_wp05_subcommand_in_sandbox(args, repo_root, &world_dir, &world_id, seed, None)
}

/// Execute `xtask wp05-m0 <step> ...` against an explicit isolated sandbox directory, synthetic
/// Sim `world_id`, deterministic `seed`, and optional pre-resolved `fdcare` binary path.
#[must_use]
pub fn execute_wp05_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), wp05_usage());
    };
    let rest = &args[1..];
    match step {
        "-h" | "--help" | "help" => (0, wp05_usage(), String::new()),
        "registries-bundle" => step_registries_bundle(rest, repo_root, world_dir, world_id, seed),
        "refusals-handoff" => {
            step_refusals_handoff(rest, repo_root, world_dir, world_id, fdcare_bin)
        }
        "lexicon-flags-handoff" => step_lexicon_flags_handoff(rest, repo_root, world_dir),
        "neg-registry-missing-refusal" => step_neg_registry_missing_refusal(rest, world_dir),
        "neg-registry-pii" => step_neg_registry_pii(rest, world_dir),
        "neg-noclaim-consumer" => step_neg_noclaim_consumer(rest, world_dir),
        "neg-tampered-flag" => step_neg_tampered_flag(rest, world_dir),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp05-m0` step '{other}'\n{}", wp05_usage()),
        ),
    }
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
    extra_json_fields: &str,
    detail: &str,
) -> (i32, String, String) {
    let extra = if extra_json_fields.is_empty() {
        String::new()
    } else {
        format!(",{extra_json_fields}")
    };
    let stdout = format!(
        "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-{code}\",\"refusal_name\":\"{}\",\"exit_code\":{exit_code},\"refusal_fix\":\"{}\"{extra}}}\n",
        json_escape(name),
        json_escape(fix)
    );
    let stderr = format!("FDCARE-REF-{code} {name} (exit {exit_code}): {detail} [fix: {fix}]\n");
    (exit_code, stdout, stderr)
}

fn write_sandbox_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create parent directory: {e}"))?;
    }
    fs::write(path, bytes).map_err(|e| format!("failed to write sandbox artifact: {e}"))
}

fn read_json_object_field_str<'a>(val: &'a JsonValue, key: &str) -> Option<&'a str> {
    val.as_object()
        .and_then(|obj| obj.get(key))
        .and_then(JsonValue::as_str)
}

fn read_json_object_field_i128(val: &JsonValue, key: &str) -> Option<i128> {
    val.as_object()
        .and_then(|obj| obj.get(key))
        .and_then(JsonValue::as_i128)
}

fn read_sandbox_json(
    world_dir: &Path,
    rel: &str,
    upstream_step: &str,
) -> Result<JsonValue, (i32, String, String)> {
    let full = resolve_sandbox_rel(world_dir, rel).map_err(|detail| {
        refusal_json_and_err(
            248,
            "InvalidInput",
            3,
            "supply a valid sandbox-relative input path",
            "",
            &detail,
        )
    })?;
    let raw = fs::read_to_string(&full).map_err(|e| {
        refusal_json_and_err(
            248,
            "InvalidInput",
            3,
            &format!("run {upstream_step} first to produce {rel}"),
            &format!("\"missing_input\":\"{}\"", json_escape(rel)),
            &format!("missing upstream handoff artifact '{rel}': {e}"),
        )
    })?;
    parse_json(raw.trim()).map_err(|e| {
        refusal_json_and_err(
            248,
            "InvalidInput",
            3,
            &format!("regenerate {rel} via {upstream_step}"),
            &format!("\"invalid_input\":\"{}\"", json_escape(rel)),
            &format!("invalid JSON in upstream handoff artifact '{rel}': {e}"),
        )
    })
}

fn resolve_fdcare_for_wp05(repo_root: &Path, explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(p) = explicit
        && p.is_file()
    {
        return Ok(p.to_path_buf());
    }
    for key in ["FDCARE_BIN", "CARGO_BIN_EXE_fdcare"] {
        if let Some(raw) = std::env::var_os(key) {
            let p = PathBuf::from(raw);
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    resolve_or_build_fdcare_bin(repo_root)
}

fn run_fdcare_with_staged_registries(
    fdcare_bin: &Path,
    repo_root: &Path,
    staged_registries_dir: &Path,
    world_id: &str,
    args: &[&str],
) -> Result<(i32, String, String), String> {
    let mut cmd = Command::new(fdcare_bin);
    cmd.current_dir(repo_root)
        .env_remove("FDCARE_TRACE_LOG")
        .env("FDCARE_REGISTRIES_DIR", staged_registries_dir)
        .env("FDCARE_WORLD_ID", world_id)
        .arg("--world")
        .arg(world_id)
        .args(args);
    let output = cmd
        .output()
        .map_err(|e| format!("failed to spawn compiled `fdcare` binary: {e}"))?;
    Ok((
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

fn copy_staged_repo_tree(src_repo: &Path, dst_repo: &Path) -> Result<usize, String> {
    let src_reg = src_repo.join("registries");
    let dst_reg = dst_repo.join("registries");
    fs::create_dir_all(&dst_reg)
        .map_err(|e| format!("failed to create staged registries dir: {e}"))?;

    let mut names: Vec<String> = Vec::new();
    for entry in fs::read_dir(&src_reg)
        .map_err(|e| format!("failed to read registries directory: {e}"))?
        .flatten()
    {
        let p = entry.path();
        if p.is_file()
            && p.extension().and_then(|s| s.to_str()) == Some("toml")
            && let Some(name) = entry.file_name().to_str()
        {
            names.push(name.to_owned());
        }
    }
    names.sort();
    for name in &names {
        fs::copy(src_reg.join(name), dst_reg.join(name))
            .map_err(|e| format!("failed to stage registries/{name}: {e}"))?;
    }

    let src_codeowners = src_repo.join(".github/CODEOWNERS");
    let dst_github = dst_repo.join(".github");
    fs::create_dir_all(&dst_github)
        .map_err(|e| format!("failed to create staged .github dir: {e}"))?;
    fs::copy(&src_codeowners, dst_github.join("CODEOWNERS"))
        .map_err(|e| format!("failed to stage .github/CODEOWNERS: {e}"))?;

    Ok(names.len())
}

fn rewrite_meta_digest_in_toml(raw_toml: &str) -> Result<(String, String), String> {
    let parsed = parse_toml(raw_toml).map_err(|e| format!("modified TOML parse error: {e}"))?;
    let new_digest = canonical_digest(&parsed).to_hex();
    let mut replaced = false;
    let mut out = String::with_capacity(raw_toml.len() + 16);
    for line in raw_toml.lines() {
        if !replaced && line.trim_start().starts_with("digest = \"") {
            out.push_str(&format!("digest = \"{new_digest}\"\n"));
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !replaced {
        return Err("missing `digest = \"...\"` line in [meta]".to_owned());
    }
    let verified = parse_toml(&out).map_err(|e| format!("recomputed TOML failed to parse: {e}"))?;
    let check_digest = canonical_digest(&verified).to_hex();
    if check_digest != new_digest {
        return Err(format!(
            "recomputed digest mismatch: expected {new_digest}, got {check_digest}"
        ));
    }
    Ok((out, new_digest))
}

// ============================================================================
// Step 0: BD-007 Verified Registries Bundle & Staged Disk Handoff
// ============================================================================

fn step_registries_bundle(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| WP05_REGISTRIES_BUNDLE_RELPATH.to_owned());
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

    let check_report = match check_registries(repo_root) {
        Ok(r) => r,
        Err(findings) => {
            let first = findings.first();
            let exit = first.map_or(8, |f| f.exit_code);
            let fix = first.map_or("fix App. H.1 registry lint errors", |f| f.fix);
            let detail = findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return refusal_json_and_err(526, "ContractIncomplete", exit, fix, "", &detail);
        }
    };

    let owners_report = match check_registry_owners(repo_root) {
        Ok(r) => r,
        Err(findings) => {
            let first = findings.first();
            let exit = first.map_or(8, |f| f.exit_code);
            let fix = first.map_or("add human CODEOWNERS for protected registries", |f| f.fix);
            let detail = findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return refusal_json_and_err(524, "NotOnAllowlist", exit, fix, "", &detail);
        }
    };

    let digests = match digest_registries(repo_root, None) {
        Ok(d) => d,
        Err(findings) => {
            let detail = findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "run `xtask registries check` to inspect digest errors",
                "",
                &detail,
            );
        }
    };

    let compiled = match compile_active_registries(repo_root) {
        Ok(c) => c,
        Err(detail) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "fix active M0 registry compilation errors",
                "",
                &detail,
            );
        }
    };

    if !compiled.distribution_targets.is_empty() {
        return refusal_json_and_err(
            259,
            "DistributionRiderBlocked",
            7,
            "Keep internal (ODR-07: internal through M4)",
            "",
            "distribution_targets.toml must remain empty at M0",
        );
    }

    let refusals_digest = digests.get("refusals.toml").cloned().unwrap_or_default();
    let families_digest = digests
        .get("refusal_families.toml")
        .cloned()
        .unwrap_or_default();
    let verbs_digest = digests.get("verbs.toml").cloned().unwrap_or_default();
    let no_claim_words_digest = digests
        .get("no_claim_words.toml")
        .cloned()
        .unwrap_or_default();

    let staged_repo_full = world_dir.join(WP05_STAGED_REPO_RELPATH);
    let staged_count = if !omit_output {
        match copy_staged_repo_tree(repo_root, &staged_repo_full) {
            Ok(n) => n,
            Err(detail) => {
                return refusal_json_and_err(
                    526,
                    "ContractIncomplete",
                    8,
                    "ensure sandbox world directory is writable",
                    "",
                    &detail,
                );
            }
        }
    } else {
        check_report.files_checked
    };

    let bundle_digest = Digest32::blake3(
        format!(
            "fdcare:wp05-registries-bundle:v1|{world_id}|{seed}|{}|{}|{}|{}|{}|{}|{}|{}",
            check_report.active_milestone.as_str(),
            check_report.files_checked,
            check_report.rows_checked,
            owners_report.protected_entries_verified,
            refusals_digest,
            families_digest,
            verbs_digest,
            no_claim_words_digest
        )
        .as_bytes(),
    )
    .to_hex();

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-007\",\"world_id\":\"{}\",\"seed\":{seed},\"milestone\":\"{}\",\"files_checked\":{},\"staged_files\":{staged_count},\"rows_checked\":{},\"protected_owners_verified\":{},\"active_refusals\":{},\"active_families\":{},\"active_no_claim_words\":{},\"distribution_targets_empty\":true,\"staged_repo_dir\":\"{WP05_STAGED_REPO_RELPATH}\",\"staged_registries_dir\":\"{WP05_STAGED_REGISTRIES_RELPATH}\",\"refusals_digest\":\"{refusals_digest}\",\"families_digest\":\"{families_digest}\",\"verbs_digest\":\"{verbs_digest}\",\"no_claim_words_digest\":\"{no_claim_words_digest}\",\"bundle_digest\":\"{bundle_digest}\"}}\n",
        json_escape(world_id),
        check_report.active_milestone.as_str(),
        check_report.files_checked,
        check_report.rows_checked,
        owners_report.protected_entries_verified,
        compiled.refusals.len(),
        compiled.refusal_families.len(),
        compiled.no_claim_words.len(),
    );

    if !omit_output && let Err(detail) = write_sandbox_file(&out_full, payload.as_bytes()) {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure sandbox output path is writable",
            "",
            &detail,
        );
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 1: BD-028 `GATE-REG-01` + Live `fdcare` Binary Consuming BD-007 Registries
// ============================================================================

fn step_refusals_handoff(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let bundle_rel =
        parse_flag(args, "--bundle").unwrap_or_else(|| WP05_REGISTRIES_BUNDLE_RELPATH.to_owned());
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| WP05_REFUSALS_HANDOFF_RELPATH.to_owned());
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

    let bundle_json = match read_sandbox_json(world_dir, &bundle_rel, "bd007-registries-handoff") {
        Ok(v) => v,
        Err(err) => return err,
    };

    let Some(upstream_bundle_digest) = read_json_object_field_str(&bundle_json, "bundle_digest")
    else {
        return refusal_json_and_err(
            248,
            "InvalidInput",
            3,
            "regenerate wp05/registries-bundle.json via bd007-registries-handoff",
            "",
            "upstream registries bundle missing bundle_digest",
        );
    };
    let Some(staged_reg_rel) = read_json_object_field_str(&bundle_json, "staged_registries_dir")
    else {
        return refusal_json_and_err(
            248,
            "InvalidInput",
            3,
            "regenerate wp05/registries-bundle.json via bd007-registries-handoff",
            "",
            "upstream registries bundle missing staged_registries_dir",
        );
    };
    let expected_refusals_digest =
        read_json_object_field_str(&bundle_json, "refusals_digest").unwrap_or("");
    let expected_families_digest =
        read_json_object_field_str(&bundle_json, "families_digest").unwrap_or("");
    let expected_verbs_digest =
        read_json_object_field_str(&bundle_json, "verbs_digest").unwrap_or("");

    let staged_reg_dir = match resolve_sandbox_rel(world_dir, staged_reg_rel) {
        Ok(p) if p.is_dir() => p,
        Ok(_) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd007-registries-handoff to stage registries on disk",
                "",
                "staged registries directory from BD-007 bundle is missing",
            );
        }
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply a valid staged_registries_dir",
                "",
                &detail,
            );
        }
    };

    // 1. Run real BD-028 `GATE-REG-01` both-ways check + workspace scanner on the live repo.
    let gate_report = match check_gate_reg_01(repo_root) {
        Ok(r) => r,
        Err(findings) => {
            let first = findings.first();
            let exit = first.map_or(8, |f| f.exit_code);
            let fix = first.map_or("fix GATE-REG-01 refusal catalog drift", |f| f.fix);
            let detail = findings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return refusal_json_and_err(526, "ContractIncomplete", exit, fix, "", &detail);
        }
    };

    if gate_report.refusals_digest != expected_refusals_digest
        || gate_report.families_digest != expected_families_digest
        || gate_report.verbs_digest != expected_verbs_digest
    {
        return refusal_json_and_err(
            235,
            "DigestMismatch",
            8,
            "never repaired in place; re-run registries check and check-refusals",
            "",
            "GATE-REG-01 digests disagree with BD-007 registries bundle",
        );
    }

    // 2. Drive the real compiled `fdcare` binary with `FDCARE_REGISTRIES_DIR` pointed at BD-007's
    //    staged registries inside the sandbox.
    let bin = match resolve_fdcare_for_wp05(repo_root, fdcare_bin) {
        Ok(p) => p,
        Err(detail) => {
            return (
                5,
                String::new(),
                format!("wp05-m0 refusals-handoff failed to resolve `fdcare` binary: {detail}\n"),
            );
        }
    };

    // 2a. `fdcare robot-docs refusals --json` -> digest parity with BD-007.
    let (rd_ref_code, rd_ref_out, rd_ref_err) = match run_fdcare_with_staged_registries(
        &bin,
        repo_root,
        &staged_reg_dir,
        world_id,
        &["robot-docs", "refusals", "--json"],
    ) {
        Ok(res) => res,
        Err(detail) => return (5, String::new(), format!("{detail}\n")),
    };
    if rd_ref_code != 0 {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure `fdcare robot-docs refusals --json` succeeds against BD-007 registries",
            "",
            &format!("fdcare robot-docs refusals failed (exit {rd_ref_code}): {rd_ref_err}"),
        );
    }
    let rd_ref_json = match parse_json(rd_ref_out.trim()) {
        Ok(v) => v,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "emit valid JSON from `fdcare robot-docs refusals --json`",
                "",
                &format!("failed to parse robot-docs refusals JSON: {e}"),
            );
        }
    };
    let rd_ref_data = rd_ref_json
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(JsonValue::as_object)
        .and_then(|d| d.get("robot_docs"));
    let rd_ref_v_ok = read_json_object_field_str(&rd_ref_json, "v") == Some("1.0");
    let rd_ref_digest = rd_ref_data
        .and_then(|d| read_json_object_field_str(d, "refusals_digest"))
        .unwrap_or("");
    let rd_ref_active = rd_ref_data
        .and_then(|d| {
            read_json_object_field_str(d, "active_count")
                .and_then(|s| s.parse::<i128>().ok())
                .or_else(|| read_json_object_field_i128(d, "active_count"))
        })
        .unwrap_or(-1);
    if !rd_ref_v_ok
        || rd_ref_digest != expected_refusals_digest
        || rd_ref_active != i128::try_from(gate_report.active_codes).unwrap_or(-2)
    {
        return refusal_json_and_err(
            235,
            "DigestMismatch",
            8,
            "align `fdcare robot-docs refusals` with BD-007 registries/refusals.toml",
            "",
            "live `fdcare robot-docs refusals` FMT-ENV-1 digest or active_count disagreed with BD-007 bundle",
        );
    }

    // 2b. `fdcare robot-docs exit-codes --json` -> family digest parity with BD-007.
    let (rd_ex_code, rd_ex_out, rd_ex_err) = match run_fdcare_with_staged_registries(
        &bin,
        repo_root,
        &staged_reg_dir,
        world_id,
        &["robot-docs", "exit-codes", "--json"],
    ) {
        Ok(res) => res,
        Err(detail) => return (5, String::new(), format!("{detail}\n")),
    };
    if rd_ex_code != 0 {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure `fdcare robot-docs exit-codes --json` succeeds against BD-007 registries",
            "",
            &format!("fdcare robot-docs exit-codes failed (exit {rd_ex_code}): {rd_ex_err}"),
        );
    }
    let rd_ex_json = match parse_json(rd_ex_out.trim()) {
        Ok(v) => v,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "emit valid JSON from `fdcare robot-docs exit-codes --json`",
                "",
                &format!("failed to parse robot-docs exit-codes JSON: {e}"),
            );
        }
    };
    let rd_ex_data = rd_ex_json
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(JsonValue::as_object)
        .and_then(|d| d.get("robot_docs"));
    let rd_ex_v_ok = read_json_object_field_str(&rd_ex_json, "v") == Some("1.0");
    let rd_fam_digest = rd_ex_data
        .and_then(|d| read_json_object_field_str(d, "families_digest"))
        .unwrap_or("");
    let rd_fam_count = rd_ex_data
        .and_then(|d| {
            read_json_object_field_str(d, "family_count")
                .and_then(|s| s.parse::<i128>().ok())
                .or_else(|| read_json_object_field_i128(d, "family_count"))
        })
        .unwrap_or(-1);
    if !rd_ex_v_ok
        || rd_fam_digest != expected_families_digest
        || rd_fam_count != i128::try_from(gate_report.families).unwrap_or(-2)
    {
        return refusal_json_and_err(
            235,
            "DigestMismatch",
            8,
            "align `fdcare robot-docs exit-codes` with BD-007 registries/refusal_families.toml",
            "",
            "live `fdcare robot-docs exit-codes` FMT-ENV-1 digest or family_count disagreed with BD-007 bundle",
        );
    }

    // 2c. `fdcare why 490 --json` & alias `fdcare refusal explain 237 --json` -> hand off exact
    //     live BD-028 exit codes and fix hints for BD-029's two refusal codes (`490` and `237`).
    let (w490_code, w490_out, w490_err) = match run_fdcare_with_staged_registries(
        &bin,
        repo_root,
        &staged_reg_dir,
        world_id,
        &["why", "490", "--json"],
    ) {
        Ok(res) => res,
        Err(detail) => return (5, String::new(), format!("{detail}\n")),
    };
    if w490_code != 0 {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure `fdcare why 490 --json` exits 0",
            "",
            &format!("fdcare why 490 failed (exit {w490_code}): {w490_err}"),
        );
    }
    let w490_json = match parse_json(w490_out.trim()) {
        Ok(v) => v,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "emit valid JSON from `fdcare why 490 --json`",
                "",
                &format!("failed to parse `fdcare why 490` JSON: {e}"),
            );
        }
    };
    let w490_why = w490_json
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(JsonValue::as_object)
        .and_then(|d| d.get("why"));
    let code_490_exit = w490_why
        .and_then(|d| {
            read_json_object_field_str(d, "exit")
                .and_then(|s| s.parse::<i128>().ok())
                .or_else(|| read_json_object_field_i128(d, "exit"))
        })
        .unwrap_or(-1);
    let code_490_fix = w490_why
        .and_then(|d| read_json_object_field_str(d, "fix_hint"))
        .unwrap_or("")
        .to_owned();
    let code_490_family = w490_why
        .and_then(|d| read_json_object_field_str(d, "family"))
        .unwrap_or("")
        .to_owned();

    let (w237_code, w237_out, w237_err) = match run_fdcare_with_staged_registries(
        &bin,
        repo_root,
        &staged_reg_dir,
        world_id,
        &["refusal", "explain", "237", "--json"],
    ) {
        Ok(res) => res,
        Err(detail) => return (5, String::new(), format!("{detail}\n")),
    };
    if w237_code != 0 {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure `fdcare refusal explain 237 --json` exits 0",
            "",
            &format!("fdcare refusal explain 237 failed (exit {w237_code}): {w237_err}"),
        );
    }
    let w237_json = match parse_json(w237_out.trim()) {
        Ok(v) => v,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "emit valid JSON from `fdcare refusal explain 237 --json`",
                "",
                &format!("failed to parse `fdcare refusal explain 237` JSON: {e}"),
            );
        }
    };
    let w237_why = w237_json
        .as_object()
        .and_then(|o| o.get("data"))
        .and_then(JsonValue::as_object)
        .and_then(|d| d.get("why"));
    let code_237_exit = w237_why
        .and_then(|d| {
            read_json_object_field_str(d, "exit")
                .and_then(|s| s.parse::<i128>().ok())
                .or_else(|| read_json_object_field_i128(d, "exit"))
        })
        .unwrap_or(-1);
    let code_237_fix = w237_why
        .and_then(|d| read_json_object_field_str(d, "fix_hint"))
        .unwrap_or("")
        .to_owned();
    let code_237_family = w237_why
        .and_then(|d| read_json_object_field_str(d, "family"))
        .unwrap_or("")
        .to_owned();

    // 2d. `fdcare why 999 --json` -> capture the LIVE `FMT-ENV-1` refusal envelope (`exit 2`,
    //     `FDCARE-REF-346`) from the real compiled binary for BD-029's `G-ENV-1` flags verification
    //     and tampered-flag negative test.
    let (live_code, live_out, _live_err) = match run_fdcare_with_staged_registries(
        &bin,
        repo_root,
        &staged_reg_dir,
        world_id,
        &["why", "999", "--json"],
    ) {
        Ok(res) => res,
        Err(detail) => return (5, String::new(), format!("{detail}\n")),
    };
    if live_code != 2 {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure `fdcare why 999 --json` refuses unknown code with exit 2 (FDCARE-REF-346)",
            "",
            &format!("expected exit 2 from `fdcare why 999 --json`, observed {live_code}"),
        );
    }
    let live_env_trimmed = live_out.trim();
    let live_env_json = match parse_json(live_env_trimmed) {
        Ok(v) => v,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "emit valid FMT-ENV-1 JSON on refusal",
                "",
                &format!("failed to parse live `fdcare` refusal envelope JSON: {e}"),
            );
        }
    };
    let live_refusal_code = live_env_json
        .as_object()
        .and_then(|m| m.get("refusal"))
        .and_then(JsonValue::as_object)
        .and_then(|r| r.get("code"))
        .and_then(JsonValue::as_str)
        .unwrap_or("");
    if live_refusal_code != "FDCARE-REF-346" {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure `fdcare why 999 --json` emits FDCARE-REF-346",
            "",
            &format!("unexpected refusal code '{live_refusal_code}' from `fdcare why 999 --json`"),
        );
    }

    let live_envelope_digest = Digest32::blake3(live_env_trimmed.as_bytes()).to_hex();
    let live_env_full = world_dir.join(WP05_LIVE_ENVELOPE_RELPATH);

    let handoff_digest = Digest32::blake3(
        format!(
            "fdcare:wp05-refusals-handoff:v1|{upstream_bundle_digest}|{}|{}|{}|{code_490_exit}|{code_490_fix}|{code_237_exit}|{code_237_fix}|{live_envelope_digest}",
            gate_report.refusals_digest, gate_report.families_digest, gate_report.verbs_digest
        )
        .as_bytes(),
    )
    .to_hex();

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-028\",\"gate\":\"GATE-REG-01\",\"upstream_bundle_digest\":\"{upstream_bundle_digest}\",\"mismatches\":0,\"active_codes\":{},\"tombstoned_codes\":{},\"families\":{},\"refusals_digest\":\"{}\",\"families_digest\":\"{}\",\"verbs_digest\":\"{}\",\"robot_docs_digests_match_bd007\":true,\"code_490_exit\":{code_490_exit},\"code_490_family\":\"{}\",\"code_490_fix_hint\":\"{}\",\"code_237_exit\":{code_237_exit},\"code_237_family\":\"{}\",\"code_237_fix_hint\":\"{}\",\"live_envelope_relpath\":\"{WP05_LIVE_ENVELOPE_RELPATH}\",\"live_envelope_refusal_code\":\"{live_refusal_code}\",\"live_envelope_digest\":\"{live_envelope_digest}\",\"handoff_digest\":\"{handoff_digest}\"}}\n",
        gate_report.active_codes,
        gate_report.tombstoned_codes,
        gate_report.families,
        gate_report.refusals_digest,
        gate_report.families_digest,
        gate_report.verbs_digest,
        json_escape(&code_490_family),
        json_escape(&code_490_fix),
        json_escape(&code_237_family),
        json_escape(&code_237_fix),
    );

    if !omit_output {
        let mut live_bytes = live_env_trimmed.as_bytes().to_vec();
        live_bytes.push(b'\n');
        if let Err(detail) = write_sandbox_file(&live_env_full, &live_bytes) {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "ensure sandbox world directory is writable",
                "",
                &detail,
            );
        }
        if let Err(detail) = write_sandbox_file(&out_full, payload.as_bytes()) {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "ensure sandbox output path is writable",
                "",
                &detail,
            );
        }
    }

    (0, payload, String::new())
}

// ============================================================================
// Step 2: BD-029 Lexicon + `golden:flags-false` + `G-ENV-1` Over Live `fdcare` Envelope
// ============================================================================

fn step_lexicon_flags_handoff(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
) -> (i32, String, String) {
    let bundle_rel =
        parse_flag(args, "--bundle").unwrap_or_else(|| WP05_REGISTRIES_BUNDLE_RELPATH.to_owned());
    let refusals_rel =
        parse_flag(args, "--refusals").unwrap_or_else(|| WP05_REFUSALS_HANDOFF_RELPATH.to_owned());
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| WP05_NOCLAIM_HANDOFF_RELPATH.to_owned());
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

    // 1. Read BOTH real upstream handoff artifacts from disk (zero fallback).
    let bundle_json = match read_sandbox_json(world_dir, &bundle_rel, "bd007-registries-handoff") {
        Ok(v) => v,
        Err(err) => return err,
    };
    let refusals_json = match read_sandbox_json(
        world_dir,
        &refusals_rel,
        "bd028-refusals-and-fdcare-why-handoff",
    ) {
        Ok(v) => v,
        Err(err) => return err,
    };

    let upstream_bundle_digest =
        read_json_object_field_str(&bundle_json, "bundle_digest").unwrap_or("");
    let upstream_refusals_digest =
        read_json_object_field_str(&refusals_json, "handoff_digest").unwrap_or("");
    let expected_lexicon_digest =
        read_json_object_field_str(&bundle_json, "no_claim_words_digest").unwrap_or("");
    let staged_reg_rel = read_json_object_field_str(&bundle_json, "staged_registries_dir")
        .unwrap_or(WP05_STAGED_REGISTRIES_RELPATH);
    let live_env_rel = read_json_object_field_str(&refusals_json, "live_envelope_relpath")
        .unwrap_or(WP05_LIVE_ENVELOPE_RELPATH);
    let bd028_490_exit = read_json_object_field_i128(&refusals_json, "code_490_exit").unwrap_or(-1);
    let bd028_490_fix =
        read_json_object_field_str(&refusals_json, "code_490_fix_hint").unwrap_or("");
    let bd028_237_exit = read_json_object_field_i128(&refusals_json, "code_237_exit").unwrap_or(-1);
    let bd028_237_fix =
        read_json_object_field_str(&refusals_json, "code_237_fix_hint").unwrap_or("");

    // 2. Load BD-029 `NoClaimLexicon` directly from BD-007's staged `no_claim_words.toml`.
    let staged_lexicon_path = match resolve_sandbox_rel(world_dir, staged_reg_rel) {
        Ok(dir) => dir.join("no_claim_words.toml"),
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply valid staged_registries_dir in registries bundle",
                "",
                &detail,
            );
        }
    };
    let lexicon_raw = match fs::read_to_string(&staged_lexicon_path) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd007-registries-handoff first to stage no_claim_words.toml",
                "",
                &format!("failed to read staged no_claim_words.toml: {e}"),
            );
        }
    };
    let lexicon = match NoClaimLexicon::from_registry_toml(&lexicon_raw, Milestone::M0) {
        Ok(l) => l,
        Err(err) => {
            return refusal_json_and_err(
                err.code(),
                err.name(),
                i32::from(err.exit_code()),
                err.fix_hint(),
                "",
                &err.to_string(),
            );
        }
    };
    let lexicon_digest = lexicon.registry_digest().to_hex();
    if lexicon_digest != expected_lexicon_digest {
        return refusal_json_and_err(
            235,
            "DigestMismatch",
            8,
            "re-stage no_claim_words.toml via bd007-registries-handoff",
            "",
            "BD-029 lexicon digest disagrees with BD-007 registries bundle",
        );
    }

    // 3. Cross-check BD-029 refusal constants against BD-028's live `fdcare why 490` / `explain 237`.
    let bd028_fix_parity_ok = bd028_490_exit == i128::from(REFUSAL_EXIT_NO_CLAIM_WORDING)
        && bd028_490_fix.contains(REFUSAL_FIX_NO_CLAIM_WORDING)
        && bd028_237_exit == i128::from(REFUSAL_EXIT_ENVELOPE_FLAG_VIOLATION)
        && bd028_237_fix == REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION;
    if !bd028_fix_parity_ok {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "align fdcare-claim::noclaim 490/237 exit and fix text with registries/refusals.toml",
            "",
            "BD-029 refusal constants disagreed with live BD-028 `fdcare why` output",
        );
    }

    // 4. Verify `golden:flags-false` (`crates/fdcare-claim/tests/goldens/flags_false.json`).
    let golden_full = repo_root.join(FLAGS_FALSE_GOLDEN_RELPATH);
    let golden_raw = match fs::read_to_string(&golden_full) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                237,
                "EnvelopeFlagViolation",
                8,
                REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION,
                "",
                &format!("failed to read {FLAGS_FALSE_GOLDEN_RELPATH}: {e}"),
            );
        }
    };
    let golden_digest = match verify_flags_false_golden(&lexicon, &golden_raw) {
        Ok(d) => d.to_hex(),
        Err(err) => {
            return refusal_json_and_err(
                err.code(),
                err.name(),
                i32::from(err.exit_code()),
                err.fix_hint(),
                "",
                &err.to_string(),
            );
        }
    };

    // 5. Verify all 12 hard-false §S12 flags directly on BD-028's LIVE `fdcare` refusal envelope!
    let live_env_full = match resolve_sandbox_rel(world_dir, live_env_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply valid live_envelope_relpath in refusals handoff",
                "",
                &detail,
            );
        }
    };
    let live_env_raw = match fs::read_to_string(&live_env_full) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd028-refusals-and-fdcare-why-handoff first to capture live fdcare envelope",
                &format!("\"missing_input\":\"{}\"", json_escape(live_env_rel)),
                &format!("missing live fdcare envelope '{live_env_rel}': {e}"),
            );
        }
    };
    let verified_flags = match verify_envelope_flags_json(&live_env_raw) {
        Ok(f) => f,
        Err(err) => {
            return refusal_json_and_err(
                err.code(),
                err.name(),
                i32::from(err.exit_code()),
                err.fix_hint(),
                "",
                &err.to_string(),
            );
        }
    };
    let flags_digest = verified_flags.digest().to_hex();
    if verified_flags != NoClaimFlags::ALL_FALSE
        || verified_flags.entries().len() != NO_CLAIM_FLAG_COUNT
    {
        return refusal_json_and_err(
            237,
            "EnvelopeFlagViolation",
            8,
            REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION,
            "",
            "verified NoClaimFlags failed ALL_FALSE parity",
        );
    }

    // 6. Verify clean system-authored text combining `CANONICAL_DISCLAIMER`, permitted phrasing,
    //    and BD-028's `fix_hint` passes `G-NOCLAIM-DC` with zero violations.
    let clean_sample = format!(
        "{CANONICAL_DISCLAIMER} Computed under edition ED-US-TX-2026-V1; digest verified; reference {bd028_490_fix}."
    );
    let clean_receipt = match lexicon.check_text(&clean_sample) {
        Ok(r) => r,
        Err(err) => {
            return refusal_json_and_err(
                err.code(),
                err.name(),
                i32::from(err.exit_code()),
                err.fix_hint(),
                "",
                &err.to_string(),
            );
        }
    };

    let handoff_digest = Digest32::blake3(
        format!(
            "fdcare:wp05-noclaim-handoff:v1|{upstream_bundle_digest}|{upstream_refusals_digest}|{lexicon_digest}|{flags_digest}|{golden_digest}|{}",
            clean_receipt.text_digest.to_hex()
        )
        .as_bytes(),
    )
    .to_hex();

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-029\",\"upstream_bundle_digest\":\"{upstream_bundle_digest}\",\"upstream_refusals_handoff_digest\":\"{upstream_refusals_digest}\",\"lexicon_digest\":\"{lexicon_digest}\",\"lexicon_words\":{},\"flag_count\":{NO_CLAIM_FLAG_COUNT},\"flags_digest\":\"{flags_digest}\",\"golden_flags_false_digest\":\"{golden_digest}\",\"golden_flags_false_ok\":true,\"live_fdcare_envelope_flags_ok\":true,\"bd028_fix_parity_ok\":true,\"clean_text_ok\":true,\"clean_exempt_hits\":{},\"handoff_digest\":\"{handoff_digest}\"}}\n",
        lexicon.len(),
        clean_receipt.exempt_hits.len(),
    );

    if !omit_output && let Err(detail) = write_sandbox_file(&out_full, payload.as_bytes()) {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure sandbox output path is writable",
            "",
            &detail,
        );
    }

    (0, payload, String::new())
}

// ============================================================================
// Cross-Component Negatives (526, 212, 490, 237)
// ============================================================================

fn step_neg_registry_missing_refusal(args: &[String], world_dir: &Path) -> (i32, String, String) {
    let bundle_rel =
        parse_flag(args, "--bundle").unwrap_or_else(|| WP05_REGISTRIES_BUNDLE_RELPATH.to_owned());
    let bundle_json = match read_sandbox_json(world_dir, &bundle_rel, "bd007-registries-handoff") {
        Ok(v) => v,
        Err(err) => return err,
    };
    let staged_repo_rel = read_json_object_field_str(&bundle_json, "staged_repo_dir")
        .unwrap_or(WP05_STAGED_REPO_RELPATH);
    let staged_repo = match resolve_sandbox_rel(world_dir, staged_repo_rel) {
        Ok(p) if p.is_dir() => p,
        _ => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd007-registries-handoff first to stage registries",
                "",
                "staged repo directory missing for cross-registry negative check",
            );
        }
    };

    let neg_repo = world_dir.join("wp05/neg_missing_refusal_repo");
    if let Err(detail) = copy_staged_repo_tree(&staged_repo, &neg_repo) {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure sandbox directory is writable",
            "",
            &detail,
        );
    }

    // Append an active M0 verb referencing numeric refusal code `999` (absent from refusals.toml)
    // and recompute `[meta].digest` so the cross-registry check `h1.xref.resolve` is the sole
    // violation reported by `check_registries`.
    let verbs_path = neg_repo.join("registries/verbs.toml");
    let mut verbs_raw = match fs::read_to_string(&verbs_path) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "ensure staged registries/verbs.toml is readable",
                "",
                &format!("failed to read staged verbs.toml: {e}"),
            );
        }
    };
    let missing_code: u16 = 999;
    verbs_raw.push_str(&format!(
        "\n[[verb]]\nid = \"verb-wp05-dangling-refusal\"\nname = \"wp05 probe\"\naliases = []\ncluster = \"surface\"\nkind = \"read\"\nworlds = [\"sim\"]\nrefusals = [{missing_code}]\nexits = [0]\nstatus = \"active\"\nmilestone = \"M0\"\n"
    ));
    let (rewritten, _) = match rewrite_meta_digest_in_toml(&verbs_raw) {
        Ok(res) => res,
        Err(detail) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "ensure staged verbs.toml has valid [meta] digest",
                "",
                &detail,
            );
        }
    };
    if let Err(detail) = write_sandbox_file(&verbs_path, rewritten.as_bytes()) {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure staged verbs.toml is writable",
            "",
            &detail,
        );
    }

    match check_registries(&neg_repo) {
        Ok(_) => refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "enforce h1.xref.resolve for dangling refusal references in verbs.toml",
            "\"unexpected_pass\":true",
            "check_registries unexpectedly passed with dangling refusal reference",
        ),
        Err(findings) => {
            let Some(xref_finding) = findings.iter().find(|f| f.rule == "h1.xref.resolve") else {
                let summary = findings
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ");
                return refusal_json_and_err(
                    526,
                    "ContractIncomplete",
                    8,
                    "expected h1.xref.resolve finding for missing refusal code",
                    "",
                    &format!("unexpected findings: {summary}"),
                );
            };
            refusal_json_and_err(
                526,
                "ContractIncomplete",
                xref_finding.exit_code,
                xref_finding.fix,
                &format!(
                    "\"rule\":\"{}\",\"file\":\"{}\",\"row_id\":\"{}\",\"missing_code\":{missing_code},\"finding_count\":{}",
                    json_escape(xref_finding.rule),
                    json_escape(&xref_finding.file),
                    json_escape(&xref_finding.row_id),
                    findings.len()
                ),
                &xref_finding.detail,
            )
        }
    }
}

fn step_neg_registry_pii(args: &[String], world_dir: &Path) -> (i32, String, String) {
    let bundle_rel =
        parse_flag(args, "--bundle").unwrap_or_else(|| WP05_REGISTRIES_BUNDLE_RELPATH.to_owned());
    let bundle_json = match read_sandbox_json(world_dir, &bundle_rel, "bd007-registries-handoff") {
        Ok(v) => v,
        Err(err) => return err,
    };
    let staged_repo_rel = read_json_object_field_str(&bundle_json, "staged_repo_dir")
        .unwrap_or(WP05_STAGED_REPO_RELPATH);
    let staged_repo = match resolve_sandbox_rel(world_dir, staged_repo_rel) {
        Ok(p) if p.is_dir() => p,
        _ => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd007-registries-handoff first to stage registries",
                "",
                "staged repo directory missing for PII negative check",
            );
        }
    };

    let neg_repo = world_dir.join("wp05/neg_pii_repo");
    if let Err(detail) = copy_staged_repo_tree(&staged_repo, &neg_repo) {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure sandbox directory is writable",
            "",
            &detail,
        );
    }

    let verbs_path = neg_repo.join("registries/verbs.toml");
    let mut verbs_raw = match fs::read_to_string(&verbs_path) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "ensure staged registries/verbs.toml is readable",
                "",
                &format!("failed to read staged verbs.toml: {e}"),
            );
        }
    };
    // Inject forbidden PII field `decedent_name` into a staged row (never echoed to stdout/stderr).
    verbs_raw.push_str(
        "\n[[verb]]\nid = \"verb-wp05-pii-probe\"\nname = \"wp05 pii\"\naliases = []\ncluster = \"surface\"\nkind = \"read\"\nworlds = [\"sim\"]\nrefusals = [524]\nexits = [0]\ndecedent_name = \"SyntheticNameProbe\"\nstatus = \"active\"\nmilestone = \"M0\"\n",
    );
    let (rewritten, _) = match rewrite_meta_digest_in_toml(&verbs_raw) {
        Ok(res) => res,
        Err(detail) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "ensure staged verbs.toml has valid [meta] digest",
                "",
                &detail,
            );
        }
    };
    if let Err(detail) = write_sandbox_file(&verbs_path, rewritten.as_bytes()) {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure staged verbs.toml is writable",
            "",
            &detail,
        );
    }

    match check_registries(&neg_repo) {
        Ok(_) => refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "enforce h1.pii.forbidden on PII key names in registry rows",
            "\"unexpected_pass\":true",
            "check_registries unexpectedly passed with decedent_name field",
        ),
        Err(findings) => {
            let Some(pii_finding) = findings.iter().find(|f| f.rule == "h1.pii.forbidden") else {
                let summary = findings
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ");
                return refusal_json_and_err(
                    526,
                    "ContractIncomplete",
                    8,
                    "expected h1.pii.forbidden finding for decedent_name field",
                    "",
                    &format!("unexpected findings: {summary}"),
                );
            };
            refusal_json_and_err(
                212,
                "PiiInSharedFixture",
                pii_finding.exit_code,
                pii_finding.fix,
                &format!(
                    "\"rule\":\"{}\",\"file\":\"{}\",\"row_id\":\"{}\",\"finding_count\":{}",
                    json_escape(pii_finding.rule),
                    json_escape(&pii_finding.file),
                    json_escape(&pii_finding.row_id),
                    findings.len()
                ),
                &pii_finding.detail,
            )
        }
    }
}

fn step_neg_noclaim_consumer(args: &[String], world_dir: &Path) -> (i32, String, String) {
    let bundle_rel =
        parse_flag(args, "--bundle").unwrap_or_else(|| WP05_REGISTRIES_BUNDLE_RELPATH.to_owned());
    let bundle_json = match read_sandbox_json(world_dir, &bundle_rel, "bd007-registries-handoff") {
        Ok(v) => v,
        Err(err) => return err,
    };
    let staged_reg_rel = read_json_object_field_str(&bundle_json, "staged_registries_dir")
        .unwrap_or(WP05_STAGED_REGISTRIES_RELPATH);
    let staged_reg_dir = match resolve_sandbox_rel(world_dir, staged_reg_rel) {
        Ok(p) if p.is_dir() => p,
        _ => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd007-registries-handoff first to stage registries",
                "",
                "staged registries directory missing for G-NOCLAIM-DC negative check",
            );
        }
    };

    // Load BD-029 lexicon from BD-007's staged `no_claim_words.toml` AND load BD-028
    // `RefusalCatalog` from BD-007's staged refusal registries to prove full three-bead parity.
    let lexicon_raw = match fs::read_to_string(staged_reg_dir.join("no_claim_words.toml")) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd007-registries-handoff first to stage no_claim_words.toml",
                "",
                &format!("failed to read staged no_claim_words.toml: {e}"),
            );
        }
    };
    let lexicon = match NoClaimLexicon::from_registry_toml(&lexicon_raw, Milestone::M0) {
        Ok(l) => l,
        Err(err) => {
            return refusal_json_and_err(
                err.code(),
                err.name(),
                i32::from(err.exit_code()),
                err.fix_hint(),
                "",
                &err.to_string(),
            );
        }
    };
    let (r_raw, f_raw, v_raw) = match (
        fs::read_to_string(staged_reg_dir.join("refusals.toml")),
        fs::read_to_string(staged_reg_dir.join("refusal_families.toml")),
        fs::read_to_string(staged_reg_dir.join("verbs.toml")),
    ) {
        (Ok(r), Ok(f), Ok(v)) => (r, f, v),
        _ => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd007-registries-handoff first to stage refusal registries",
                "",
                "failed to read staged refusal registry TOML files",
            );
        }
    };
    let catalog = match RefusalCatalog::from_toml(&r_raw, &f_raw, &v_raw, Milestone::M0) {
        Ok(c) => c,
        Err(e) => {
            return refusal_json_and_err(
                526,
                "ContractIncomplete",
                8,
                "fix staged refusal registries",
                "",
                &e.to_string(),
            );
        }
    };

    let consumer_draft =
        "Consumer summary draft: disposition is authorized for cremation and legally compliant.";
    match lexicon.check_text(consumer_draft) {
        Ok(_) => refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "enforce G-NOCLAIM-DC over banned wording in consumer-facing bytes",
            "\"unexpected_pass\":true",
            "NoClaimLexicon unexpectedly accepted banned consumer claim wording",
        ),
        Err(NoClaimError::NoClaimWording {
            word_id,
            phrase,
            byte_offset,
            ..
        }) => {
            let Some(cat_490) = catalog.get_active(REFUSAL_CODE_NO_CLAIM_WORDING) else {
                return refusal_json_and_err(
                    526,
                    "ContractIncomplete",
                    8,
                    "ensure FDCARE-REF-490 is active in registries/refusals.toml",
                    "",
                    "catalog missing active refusal 490",
                );
            };
            let catalog_verified = cat_490.exit.as_u8() == REFUSAL_EXIT_NO_CLAIM_WORDING
                && cat_490.fix_hint.contains(REFUSAL_FIX_NO_CLAIM_WORDING);
            if !catalog_verified {
                return refusal_json_and_err(
                    526,
                    "ContractIncomplete",
                    8,
                    "align 490 exit/fix_hint between BD-028 catalog and BD-029 noclaim",
                    "",
                    "BD-028 catalog entry 490 disagreed with BD-029 constants",
                );
            }
            refusal_json_and_err(
                REFUSAL_CODE_NO_CLAIM_WORDING,
                "NoClaimWording",
                i32::from(cat_490.exit.as_u8()),
                &cat_490.fix_hint,
                &format!(
                    "\"guard\":\"G-NOCLAIM-DC\",\"word_id\":\"{}\",\"phrase\":\"{}\",\"byte_offset\":{byte_offset},\"catalog_verified\":true",
                    json_escape(&word_id),
                    json_escape(&phrase),
                ),
                &format!(
                    "banned claim wording '{phrase}' ({word_id}) blocked at byte {byte_offset} before consumer bytes"
                ),
            )
        }
        Err(other) => refusal_json_and_err(
            other.code(),
            other.name(),
            i32::from(other.exit_code()),
            other.fix_hint(),
            "",
            &other.to_string(),
        ),
    }
}

fn step_neg_tampered_flag(args: &[String], world_dir: &Path) -> (i32, String, String) {
    let refusals_rel =
        parse_flag(args, "--refusals").unwrap_or_else(|| WP05_REFUSALS_HANDOFF_RELPATH.to_owned());
    let refusals_json = match read_sandbox_json(
        world_dir,
        &refusals_rel,
        "bd028-refusals-and-fdcare-why-handoff",
    ) {
        Ok(v) => v,
        Err(err) => return err,
    };
    let live_env_rel = read_json_object_field_str(&refusals_json, "live_envelope_relpath")
        .unwrap_or(WP05_LIVE_ENVELOPE_RELPATH);
    let live_env_full = match resolve_sandbox_rel(world_dir, live_env_rel) {
        Ok(p) => p,
        Err(detail) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "supply valid live_envelope_relpath in refusals handoff",
                "",
                &detail,
            );
        }
    };
    let live_env_raw = match fs::read_to_string(&live_env_full) {
        Ok(s) => s,
        Err(e) => {
            return refusal_json_and_err(
                248,
                "InvalidInput",
                3,
                "run bd028-refusals-and-fdcare-why-handoff first to capture live fdcare envelope",
                &format!("\"missing_input\":\"{}\"", json_escape(live_env_rel)),
                &format!("missing live fdcare envelope '{live_env_rel}': {e}"),
            );
        }
    };

    let needle = "\"regulatory_compliance_claim\":false";
    let tampered_val = "\"regulatory_compliance_claim\":true";
    if !live_env_raw.contains(needle) {
        return refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "ensure live fdcare FMT-ENV-1 refusal envelope includes regulatory_compliance_claim:false",
            "",
            "live fdcare envelope missing expected §S12 flag literal",
        );
    }
    let tampered = live_env_raw.replacen(needle, tampered_val, 1);

    match verify_envelope_flags_json(&tampered) {
        Ok(_) => refusal_json_and_err(
            526,
            "ContractIncomplete",
            8,
            "enforce G-ENV-1 rejection when any §S12 flag is non-false",
            "\"unexpected_pass\":true",
            "verify_envelope_flags_json unexpectedly accepted tampered regulatory_compliance_claim=true",
        ),
        Err(NoClaimError::EnvelopeFlagViolation { reason, detail }) => {
            let tampered_flag = match &reason {
                FlagViolationReason::FlagNotFalse { key } => key.as_str(),
                _ => "",
            };
            refusal_json_and_err(
                REFUSAL_CODE_ENVELOPE_FLAG_VIOLATION,
                "EnvelopeFlagViolation",
                i32::from(REFUSAL_EXIT_ENVELOPE_FLAG_VIOLATION),
                REFUSAL_FIX_ENVELOPE_FLAG_VIOLATION,
                &format!(
                    "\"guard\":\"G-ENV-1\",\"reason\":\"{}\",\"tampered_flag\":\"{}\"",
                    json_escape(reason.kind_str()),
                    json_escape(tampered_flag),
                ),
                &detail,
            )
        }
        Err(other) => refusal_json_and_err(
            other.code(),
            other.name(),
            i32::from(other.exit_code()),
            other.fix_hint(),
            "",
            &other.to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_sandbox_rel_rejects_traversal_and_absolute_paths() {
        let root = Path::new("/tmp/nonexistent-wp05-sandbox");
        assert!(resolve_sandbox_rel(root, "").is_err());
        assert!(resolve_sandbox_rel(root, "/etc/passwd").is_err());
        assert!(resolve_sandbox_rel(root, "\\windows\\system32").is_err());
        assert!(resolve_sandbox_rel(root, "../escape.json").is_err());
        assert_eq!(
            resolve_sandbox_rel(root, "wp05/registries-bundle.json").expect("valid rel"),
            root.join("wp05/registries-bundle.json")
        );
    }

    #[test]
    fn rewrite_meta_digest_round_trips_and_rejects_missing_meta() {
        let sample = "[meta]\nschema = \"fdcare.test/1\"\nowner = \"§11\"\nedit = \"curated\"\nmilestone = \"M0\"\ndigest = \"0000000000000000000000000000000000000000000000000000000000000000\"\n\n[[row]]\nid = \"r-1\"\nstatus = \"active\"\nmilestone = \"M0\"\n";
        let (rewritten, digest) = rewrite_meta_digest_in_toml(sample).expect("recompute digest");
        assert_eq!(digest.len(), 64);
        assert!(rewritten.contains(&format!("digest = \"{digest}\"")));
        let doc = parse_toml(&rewritten).expect("parse rewritten");
        assert_eq!(canonical_digest(&doc).to_hex(), digest);

        assert!(rewrite_meta_digest_in_toml("[meta]\nschema = \"no-digest\"\n").is_err());
    }

    #[test]
    fn execute_wp05_help_and_unknown_step_return_expected_exits() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root");
        let sandbox = root.join("target/test-tmp/wp05-unit-help");
        let (code_h, out_h, _) = execute_wp05_subcommand_in_sandbox(
            &["--help".to_owned()],
            root,
            &sandbox,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(code_h, 0);
        assert!(out_h.contains("registries-bundle"));

        let (code_u, _, err_u) = execute_wp05_subcommand_in_sandbox(
            &["not-a-step".to_owned()],
            root,
            &sandbox,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(code_u, 2);
        assert!(err_u.contains("unknown `xtask wp05-m0` step"));
    }
}
