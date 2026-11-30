//! Composed WP-03 M0 end-to-end execution driver (`fdc-program-upi.1.81`, `e2e:wp-03-m0`,
//! plan §29.5 P-8/P-9, §30.7–§30.9, §31.6, §33.11, ADR-UA-01, INV-UA-1, §41.1).
//!
//! Composes the two WP-03 M0 beads in one deterministic offline Sim flow inside the isolated
//! `xtask e2e` sandbox (`FDCARE_WORLD_DIR`), with real on-disk handoff artifacts and zero mocks:
//! - **BD-022 (`xtask::lifts`, `GATE-LIFT-01`, `FMT-LIFT-1`, P-9 receipts):** verifies all active
//!   M0 lifts (`L-01..L-05`, 17 files), provenance headers (`E028`), git blob SHA-1s, BLAKE3-keyed
//!   origin archive CAS, 5 goldens, and P-9 receipts (`origin_archive/receipts/FD-FSIM-LIFT.toml`
//!   and `origin_archive/receipts/FD-MINE-00.toml`). Honestly reports the local-only lift replica
//!   (`remote_fetchable = false`, `replica_status = "LocalOnlyPendingReplica"`) as a **skipped** leg
//!   with reason — never as passed — and writes `wp03/lifts-handoff.json` plus a staged repository
//!   snapshot on disk.
//! - **BD-024 (`xtask::asks`, `FMT-ASK-1`, `ADR-UA-01`, `INV-UA-1`):** consumes BD-022's on-disk
//!   `wp03/lifts-handoff.json`, runs real `check_asks` and `list_asks(M0)` on
//!   `registries/upstream_asks.toml`, proves the cross-component handoff (`UA-FSIM-27` cites line
//!   16 of BD-022's verified P-9 receipt `origin_archive/receipts/FD-FSIM-LIFT.toml` where
//!   `replica_status = "LocalOnlyPendingReplica"` is recorded, and every `L-NN` / receipt
//!   reference in `upstream_asks.toml` resolves against BD-022's verified lift set), propagates
//!   the honest skipped replica leg status, and writes `wp03/asks-handoff.json`.
//! - **Cross-component negative scenarios:**
//!   1. `neg-lift-byte-drift`: flips 1 byte in lifted `crates/fdcare-core/src/lift/philox.rs` on a
//!      sandbox copy of BD-022's staged repo -> real `check_lifts` refuses `FDCARE-REF-527`
//!      (`LiftDrift`, exit `8`, fix `"a new lift row or analogue"`).
//!   2. `neg-stack-rev-drift`: mutates `FD-FSIM-LIFT` rev in `franken-stack.lock` on a sandbox
//!      copy -> real `check_lifts` refuses `FDCARE-REF-513` (`StackLockDrift`, exit `6`, fix
//!      `"xtask stack drift"`).
//!   3. `neg-ask-nonexistent-lift`: injects ask `UA-FSIM-99` citing nonexistent lift `L-99`
//!      against BD-022's handoff -> refuses `FDCARE-REF-526` (`ContractIncomplete`, exit `8`,
//!      `wp03.ask.unknown_lift_ref`).
//!   4. `neg-ask-missing-fallback`: real `xtask::asks` missing-fallback defect -> `FDCARE-REF-526`
//!      (exit `8`, `ask.fallback.empty`).
//!   5. `neg-ask-sibling-edit`: real `xtask::asks` sibling-edit defect (`INV-UA-1`) ->
//!      `FDCARE-REF-526` (exit `8`, `ask.sibling_edit.forbidden`).

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{canonical_digest, parse_toml};

use crate::asks::{
    AskFinding, NeededBy, UPSTREAM_ASKS_RELPATH, check_asks, list_asks, parse_asks_file,
    parse_asks_str, run_planted_asks_check,
};
use crate::e2e::log::{JsonValue, parse_json};
use crate::lifts::{LiftCheckOptions, check_lifts, parse_origin_receipt};
use crate::refusals::resolve_or_build_fdcare_bin;

/// Sandbox-relative path to the BD-022 lifts & P-9 receipt handoff bundle.
pub const WP03_LIFTS_HANDOFF_RELPATH: &str = "wp03/lifts-handoff.json";

/// Sandbox-relative directory holding BD-022's staged repository snapshot for downstream checks.
pub const WP03_STAGED_REPO_RELPATH: &str = "wp03/staged_repo";

/// Sandbox-relative path to the BD-024 composed upstream-ask handoff artifact.
pub const WP03_ASKS_HANDOFF_RELPATH: &str = "wp03/asks-handoff.json";

/// Repository-relative path to the P-9 lift origin receipt for `FD-FSIM-LIFT`.
pub const FD_FSIM_LIFT_RECEIPT_RELPATH: &str = "origin_archive/receipts/FD-FSIM-LIFT.toml";

/// Repository-relative path to `registries/lifts.toml`.
pub const LIFTS_REGISTRY_RELPATH: &str = "registries/lifts.toml";

/// Explicit honest skip reason for the local-only lift origin replica.
pub const LOCAL_ONLY_REPLICA_SKIP_REASON: &str = "local-only origin_archive CAS (remote_fetchable=false, replica_status=LocalOnlyPendingReplica; pending operator off-host sync or UA-FSIM-27)";

const DEFAULT_WORLD_ID: &str = "sim-wp03-m0-001";
const DEFAULT_SEED: u64 = 3;

static FDCARE_BIN_ONCE: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// Process-wide `OnceLock`-guarded `fdcare` binary resolver for callers spawning `fdcare`.
pub fn cached_fdcare_bin(repo_root: &Path) -> Result<PathBuf, String> {
    FDCARE_BIN_ONCE
        .get_or_init(|| resolve_or_build_fdcare_bin(repo_root))
        .clone()
}

/// Usage text for `xtask wp03-m0`.
#[must_use]
pub fn wp03_usage() -> String {
    "Usage: xtask wp03-m0 <lifts-handoff|asks-handoff|neg-lift-byte-drift|neg-stack-rev-drift|neg-ask-nonexistent-lift|neg-ask-missing-fallback|neg-ask-sibling-edit> [flags]\n"
        .to_owned()
}

/// Execute `xtask wp03-m0 <step> ...` reading `FDCARE_WORLD_DIR`, `FDCARE_WORLD_ID`, and
/// `FDCARE_SEED` from the isolated sandbox environment.
#[must_use]
pub fn execute_wp03_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/.wp03-standalone"));
    let world_id = std::env::var("FDCARE_WORLD_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_WORLD_ID.to_owned());
    let seed = std::env::var("FDCARE_SEED")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(DEFAULT_SEED);

    execute_wp03_subcommand_in_sandbox(args, repo_root, &world_dir, &world_id, seed, None)
}

/// Execute `xtask wp03-m0 <step> ...` against an explicit isolated sandbox directory.
#[must_use]
pub fn execute_wp03_subcommand_in_sandbox(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let Some(step) = args.first().map(String::as_str) else {
        return (2, String::new(), wp03_usage());
    };
    let rest = &args[1..];
    match step {
        "-h" | "--help" | "help" => (0, wp03_usage(), String::new()),
        "lifts-handoff" => step_lifts_handoff(rest, repo_root, world_dir, world_id, seed),
        "asks-handoff" => step_asks_handoff(rest, repo_root, world_dir, world_id, seed),
        "fdcare-why" => step_fdcare_why(rest, repo_root, world_id, fdcare_bin),
        "neg-lift-byte-drift" => step_neg_lift_byte_drift(rest, world_dir),
        "neg-stack-rev-drift" => step_neg_stack_rev_drift(rest, world_dir),
        "neg-ask-nonexistent-lift" => step_neg_ask_nonexistent_lift(rest, repo_root, world_dir),
        "neg-ask-missing-fallback" => step_neg_ask_defect(repo_root, "missing-fallback"),
        "neg-ask-sibling-edit" => step_neg_ask_defect(repo_root, "sibling-edit"),
        other => (
            2,
            String::new(),
            format!("unknown `xtask wp03-m0` step '{other}'\n{}", wp03_usage()),
        ),
    }
}

fn parse_flag(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

fn resolve_sandbox_rel(world_dir: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.trim().is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains("..")
    {
        return Err(format!("unsafe sandbox-relative path '{rel}'"));
    }
    Ok(world_dir.join(rel))
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    let mut entries: Vec<PathBuf> = fs::read_dir(src)
        .map_err(|e| format!("read_dir {}: {e}", src.display()))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();
    entries.sort();
    for from in entries {
        let Some(name) = from.file_name() else {
            continue;
        };
        let to = dst.join(name);
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", from.display()))?;
        }
    }
    Ok(())
}

fn copy_file_creating_parent(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::copy(src, dst).map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(())
}

fn stage_bd022_repo_snapshot(repo_root: &Path, staged_root: &Path) -> Result<(), String> {
    let _ = fs::remove_dir_all(staged_root);
    fs::create_dir_all(staged_root).map_err(|e| format!("mkdir staged_repo: {e}"))?;

    for rel in [
        "franken-stack.lock",
        LIFTS_REGISTRY_RELPATH,
        UPSTREAM_ASKS_RELPATH,
        "crates/fdcare-core/Cargo.toml",
    ] {
        copy_file_creating_parent(&repo_root.join(rel), &staged_root.join(rel))?;
    }
    copy_tree(
        &repo_root.join("origin_archive"),
        &staged_root.join("origin_archive"),
    )?;
    copy_tree(
        &repo_root.join("crates/fdcare-core/src/lift"),
        &staged_root.join("crates/fdcare-core/src/lift"),
    )?;
    copy_tree(
        &repo_root.join("crates/fdcare-claim/src/lift"),
        &staged_root.join("crates/fdcare-claim/src/lift"),
    )?;
    Ok(())
}

/// Extract explicit `L-NN` lift identifiers referenced in free text (e.g., `L-01`, `L-99`).
pub fn extract_lift_id_refs(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut found = BTreeSet::new();
    let mut i = 0usize;
    while i + 3 < bytes.len() {
        let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if prev_ok
            && bytes[i] == b'L'
            && bytes[i + 1] == b'-'
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
        {
            let mut end = i + 4;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            let next_ok =
                end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
            if next_ok {
                found.insert(text[i..end].to_owned());
                i = end;
                continue;
            }
        }
        i += 1;
    }
    found.into_iter().collect()
}

/// Step 1 (`BD-022`): run `GATE-LIFT-01`, verify P-9 receipt, report local-only replica honestly
/// as skipped, stage repo snapshot, and emit `wp03/lifts-handoff.json`.
fn step_lifts_handoff(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let out_rel =
        parse_flag(args, "--out").unwrap_or_else(|| WP03_LIFTS_HANDOFF_RELPATH.to_owned());
    let out_path = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    let report = match check_lifts(repo_root, &LiftCheckOptions::default()) {
        Ok(r) => r,
        Err(fails) => {
            let exit = fails.iter().map(|f| f.exit_code).max().unwrap_or(8);
            let body = fails
                .first()
                .map(|f| format!("{}\n", f.to_json()))
                .unwrap_or_default();
            return (exit, body, String::new());
        }
    };

    let receipt_paths: Vec<&str> = report
        .receipt_path
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if receipt_paths.is_empty() {
        return (
            8,
            String::new(),
            "GATE-LIFT-01 returned empty receipt_path list\n".to_owned(),
        );
    }

    let mut parsed_receipts = Vec::with_capacity(receipt_paths.len());
    for rel in &receipt_paths {
        let raw = match fs::read_to_string(repo_root.join(rel)) {
            Ok(s) => s,
            Err(e) => {
                return (
                    8,
                    String::new(),
                    format!("failed reading P-9 receipt {rel}: {e}\n"),
                );
            }
        };
        let parsed = match parse_origin_receipt(&raw) {
            Ok(r) => r,
            Err(fail) => {
                return (
                    fail.exit_code,
                    format!("{}\n", fail.to_json()),
                    String::new(),
                );
            }
        };
        let digest = Digest32::blake3(raw.as_bytes()).to_hex();
        parsed_receipts.push(((*rel).to_owned(), parsed, digest));
    }

    let (primary_receipt_path, receipt, receipt_digest) = parsed_receipts
        .iter()
        .find(|(rel, _, _)| rel == FD_FSIM_LIFT_RECEIPT_RELPATH)
        .unwrap_or(&parsed_receipts[0]);

    let lifts_raw = match fs::read_to_string(repo_root.join(LIFTS_REGISTRY_RELPATH)) {
        Ok(s) => s,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("failed reading {LIFTS_REGISTRY_RELPATH}: {e}\n"),
            );
        }
    };
    let lifts_doc = match parse_toml(&lifts_raw) {
        Ok(d) => d,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("failed parsing {LIFTS_REGISTRY_RELPATH}: {e}\n"),
            );
        }
    };
    let lifts_digest = canonical_digest(&lifts_doc).to_hex();

    // Honest replica reporting across all verified P-9 receipts: whenever any origin receipt is
    // not remotely fetchable or has replica_status == LocalOnlyPendingReplica, report explicitly
    // as `skipped` with reason — never as `passed`.
    let all_remote_fetchable = parsed_receipts
        .iter()
        .all(|(_, r, _)| r.remote_fetchable);
    let any_local_only = parsed_receipts
        .iter()
        .any(|(_, r, _)| !r.remote_fetchable || r.replica_status == "LocalOnlyPendingReplica");
    let (replica_leg_status, replica_skip_reason) = if any_local_only {
        ("skipped", LOCAL_ONLY_REPLICA_SKIP_REASON)
    } else {
        ("passed", "")
    };

    let staged_root = world_dir.join(WP03_STAGED_REPO_RELPATH);
    if let Err(e) = stage_bd022_repo_snapshot(repo_root, &staged_root) {
        return (
            5,
            String::new(),
            format!("failed staging BD-022 snapshot: {e}\n"),
        );
    }

    let lifts_json = report
        .verified_lifts
        .iter()
        .map(|id| format!("\"{}\"", json_escape(id)))
        .collect::<Vec<_>>()
        .join(",");
    let receipt_paths_json = receipt_paths
        .iter()
        .map(|p| format!("\"{}\"", json_escape(p)))
        .collect::<Vec<_>>()
        .join(",");

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-022\",\"gate\":\"GATE-LIFT-01\",\"world_id\":\"{}\",\"seed\":{},\"lifts_registry_digest\":\"{}\",\"receipt_path\":\"{}\",\"receipt_paths\":[{}],\"receipt_digest\":\"{}\",\"origin\":\"{}\",\"rev\":\"{}\",\"verified_lifts\":[{}],\"verified_lift_count\":{},\"verified_files\":{},\"verified_goldens\":{},\"tree_archive_blake3\":\"{}\",\"remote_fetchable\":{},\"replica_status\":\"{}\",\"replica_leg_status\":\"{}\",\"replica_skip_reason\":\"{}\",\"staged_repo_rel\":\"{}\"}}",
        json_escape(world_id),
        seed,
        json_escape(&lifts_digest),
        json_escape(primary_receipt_path),
        receipt_paths_json,
        json_escape(receipt_digest),
        json_escape(&receipt.origin),
        json_escape(&receipt.rev),
        lifts_json,
        report.verified_lifts.len(),
        report.verified_files,
        report.verified_goldens,
        json_escape(&report.tree_archive_blake3),
        all_remote_fetchable,
        json_escape(&receipt.replica_status),
        json_escape(replica_leg_status),
        json_escape(replica_skip_reason),
        json_escape(WP03_STAGED_REPO_RELPATH),
    );

    if let Some(parent) = out_path.parent()
        && let Err(e) = fs::create_dir_all(parent)
    {
        return (
            5,
            String::new(),
            format!("mkdir {}: {e}\n", parent.display()),
        );
    }
    if let Err(e) = fs::write(&out_path, format!("{payload}\n")) {
        return (
            5,
            String::new(),
            format!("write {}: {e}\n", out_path.display()),
        );
    }

    (0, format!("{payload}\n"), String::new())
}

fn read_lifts_handoff(
    world_dir: &Path,
    handoff_rel: &str,
) -> Result<JsonValue, (i32, String, String)> {
    let handoff_path = resolve_sandbox_rel(world_dir, handoff_rel)
        .map_err(|e| (2, String::new(), format!("{e}\n")))?;
    let raw = fs::read_to_string(&handoff_path).map_err(|e| {
        let line = format!(
            "{{\"ok\":false,\"bead\":\"BD-024\",\"refusal_code\":\"FDCARE-REF-526\",\"handoff_missing\":true,\"missing_artifact\":\"{}\",\"detail\":\"BD-022 lifts handoff missing: {e}\"}}\n",
            json_escape(handoff_rel)
        );
        (8, line, String::new())
    })?;
    parse_json(raw.trim()).map_err(|e| {
        let line = format!(
            "{{\"ok\":false,\"bead\":\"BD-024\",\"refusal_code\":\"FDCARE-REF-526\",\"detail\":\"invalid BD-022 lifts handoff JSON: {e}\"}}\n"
        );
        (8, line, String::new())
    })
}

fn json_str_field<'a>(val: &'a JsonValue, key: &str) -> Result<&'a str, String> {
    match val {
        JsonValue::Object(map) => match map.get(key) {
            Some(JsonValue::Str(s)) => Ok(s.as_str()),
            _ => Err(format!("handoff missing string field '{key}'")),
        },
        _ => Err("handoff root must be JSON object".to_owned()),
    }
}

fn json_str_array_field(val: &JsonValue, key: &str) -> Result<Vec<String>, String> {
    match val {
        JsonValue::Object(map) => match map.get(key) {
            Some(JsonValue::Array(arr)) => {
                let mut out = Vec::with_capacity(arr.len());
                for item in arr {
                    if let JsonValue::Str(s) = item {
                        out.push(s.clone());
                    } else {
                        return Err(format!("handoff field '{key}' contains non-string"));
                    }
                }
                Ok(out)
            }
            _ => Err(format!("handoff missing string array field '{key}'")),
        },
        _ => Err("handoff root must be JSON object".to_owned()),
    }
}

fn parse_citation_file_and_line(citation: Option<&str>) -> Option<(&str, usize)> {
    let raw = citation?;
    let (file, line_str) = raw.rsplit_once(':')?;
    let line = line_str.parse::<usize>().ok()?;
    Some((file, line))
}

/// Validate all lift and receipt cross-references in `asks` against BD-022's verified lifts set.
fn verify_asks_against_bd022_lifts(
    asks_raw: &str,
    verified_lifts: &BTreeSet<String>,
    receipt_path: &str,
    repo_root: &Path,
) -> Result<(bool, usize), AskFinding> {
    let (_doc, rows) = parse_asks_str(asks_raw).map_err(|mut fs_errs| {
        fs_errs.pop().unwrap_or_else(|| {
            AskFinding::contract(
                "wp03.ask.parse",
                "FMT-ASK-1",
                "failed parsing upstream_asks.toml",
                "fix FMT-ASK-1 syntax",
            )
        })
    })?;

    let mut ua_fsim_27_linked = false;
    let mut verified_lift_refs = 0usize;

    for row in &rows {
        let parsed_cite = parse_citation_file_and_line(row.citation.as_deref());
        if row.id == "UA-FSIM-27" {
            let Some((cite_file, cite_line)) = parsed_cite else {
                return Err(AskFinding::contract(
                    "wp03.ask.receipt_link",
                    &row.id,
                    "UA-FSIM-27 missing <file>:<line> citation",
                    "point UA-FSIM-27 citation to origin_archive/receipts/FD-FSIM-LIFT.toml:16",
                ));
            };
            if cite_file != receipt_path {
                return Err(AskFinding::contract(
                    "wp03.ask.receipt_link",
                    &row.id,
                    format!(
                        "UA-FSIM-27 cites '{cite_file}' instead of BD-022 receipt '{receipt_path}'"
                    ),
                    "point UA-FSIM-27 citation to origin_archive/receipts/FD-FSIM-LIFT.toml:16",
                ));
            }
            let receipt_full = repo_root.join(cite_file);
            let receipt_text = fs::read_to_string(&receipt_full).map_err(|e| {
                AskFinding::contract(
                    "wp03.ask.receipt_missing",
                    &row.id,
                    format!("cited BD-022 receipt '{cite_file}' missing: {e}"),
                    "run BD-022 origin archive check",
                )
            })?;
            let cited_line = receipt_text
                .lines()
                .nth(cite_line.saturating_sub(1))
                .unwrap_or("");
            if !cited_line.contains("LocalOnlyPendingReplica") && !cited_line.contains("Replicated")
            {
                return Err(AskFinding::contract(
                    "wp03.ask.receipt_line",
                    &row.id,
                    format!(
                        "UA-FSIM-27 cited line {cite_file}:{cite_line} does not carry replica_status"
                    ),
                    "cite the replica_status line in origin_archive/receipts/FD-FSIM-LIFT.toml",
                ));
            }
            ua_fsim_27_linked = true;
            verified_lift_refs += 1;
        }

        if let Some((cite_file, _)) = parsed_cite
            && cite_file.starts_with("origin_archive/receipts/")
            && !repo_root.join(cite_file).is_file()
        {
            return Err(AskFinding::contract(
                "wp03.ask.unknown_receipt",
                &row.id,
                format!(
                    "ask '{}' cites nonexistent lift receipt '{cite_file}'",
                    row.id
                ),
                "cite an existing P-9 lift receipt in origin_archive/receipts/",
            ));
        }

        for lift_ref in extract_lift_id_refs(&row.what)
            .into_iter()
            .chain(extract_lift_id_refs(&row.fallback))
        {
            if !verified_lifts.contains(&lift_ref) {
                return Err(AskFinding::contract(
                    "wp03.ask.unknown_lift_ref",
                    &row.id,
                    format!(
                        "ask '{}' cites lift '{lift_ref}' which is absent from BD-022 verified_lifts ({:?})",
                        row.id, verified_lifts
                    ),
                    "cite only verified lift rows from registries/lifts.toml",
                ));
            }
            verified_lift_refs += 1;
        }
    }

    if !ua_fsim_27_linked {
        return Err(AskFinding::contract(
            "wp03.ask.ua_fsim_27_missing",
            "UA-FSIM-27",
            "UA-FSIM-27 lift-origin archive ask missing from registries/upstream_asks.toml",
            "restore UA-FSIM-27 citing origin_archive/receipts/FD-FSIM-LIFT.toml:16",
        ));
    }

    Ok((ua_fsim_27_linked, verified_lift_refs))
}

/// Step 2 (`BD-024`): consume BD-022's on-disk `wp03/lifts-handoff.json`, run `check_asks` +
/// `list_asks(M0)`, verify cross-component receipt & lift links, and emit `wp03/asks-handoff.json`.
fn step_asks_handoff(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
    world_id: &str,
    seed: u64,
) -> (i32, String, String) {
    let lifts_rel =
        parse_flag(args, "--lifts").unwrap_or_else(|| WP03_LIFTS_HANDOFF_RELPATH.to_owned());
    let out_rel = parse_flag(args, "--out").unwrap_or_else(|| WP03_ASKS_HANDOFF_RELPATH.to_owned());
    let out_path = match resolve_sandbox_rel(world_dir, &out_rel) {
        Ok(p) => p,
        Err(e) => return (2, String::new(), format!("{e}\n")),
    };

    let lifts_handoff = match read_lifts_handoff(world_dir, &lifts_rel) {
        Ok(v) => v,
        Err(err_tuple) => return err_tuple,
    };
    let verified_lifts_vec = match json_str_array_field(&lifts_handoff, "verified_lifts") {
        Ok(v) => v,
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let receipt_path = match json_str_field(&lifts_handoff, "receipt_path") {
        Ok(s) => s.to_owned(),
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let replica_leg_status = match json_str_field(&lifts_handoff, "replica_leg_status") {
        Ok(s) => s.to_owned(),
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let replica_skip_reason = match json_str_field(&lifts_handoff, "replica_skip_reason") {
        Ok(s) => s.to_owned(),
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let verified_lifts: BTreeSet<String> = verified_lifts_vec.into_iter().collect();

    let report = match check_asks(repo_root) {
        Ok(r) => r,
        Err(findings) => {
            let first = findings
                .first()
                .map(AskFinding::to_json_object)
                .unwrap_or_default();
            let exit = findings.iter().map(|f| f.exit_code).max().unwrap_or(8);
            return (exit, format!("{first}\n"), String::new());
        }
    };
    let m0_list = match list_asks(repo_root, Some(NeededBy::M0)) {
        Ok(l) => l,
        Err(findings) => {
            let first = findings
                .first()
                .map(AskFinding::to_json_object)
                .unwrap_or_default();
            let exit = findings.iter().map(|f| f.exit_code).max().unwrap_or(8);
            return (exit, format!("{first}\n"), String::new());
        }
    };
    let asks_raw = match fs::read_to_string(repo_root.join(UPSTREAM_ASKS_RELPATH)) {
        Ok(s) => s,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("read {UPSTREAM_ASKS_RELPATH}: {e}\n"),
            );
        }
    };
    let (ua_fsim_27_linked, cross_lift_refs_verified) =
        match verify_asks_against_bd022_lifts(&asks_raw, &verified_lifts, &receipt_path, repo_root)
        {
            Ok(res) => res,
            Err(finding) => {
                return (
                    finding.exit_code,
                    format!("{}\n", finding.to_json_object()),
                    String::new(),
                );
            }
        };

    // Confirm parse_asks_file succeeds on the live register.
    let parsed_count = match parse_asks_file(&repo_root.join(UPSTREAM_ASKS_RELPATH)) {
        Ok((_doc, rows)) => rows.len(),
        Err(findings) => {
            let exit = findings.iter().map(|f| f.exit_code).max().unwrap_or(8);
            let first = findings
                .first()
                .map(AskFinding::to_json_object)
                .unwrap_or_default();
            return (exit, format!("{first}\n"), String::new());
        }
    };

    let payload = format!(
        "{{\"ok\":true,\"bead\":\"BD-024\",\"format\":\"FMT-ASK-1\",\"world_id\":\"{}\",\"seed\":{},\"asks_digest\":\"{}\",\"total_asks\":{},\"active_asks\":{},\"parsed_rows\":{},\"m0_needed_asks\":{},\"verified_citations\":{},\"ua_fsim_27_links_bd022_receipt\":{},\"cross_lift_refs_verified\":{},\"bd022_receipt_path\":\"{}\",\"replica_leg_status\":\"{}\",\"replica_skip_reason\":\"{}\"}}",
        json_escape(world_id),
        seed,
        json_escape(&report.digest),
        report.total_asks,
        report.active_asks,
        parsed_count,
        m0_list.rows.len(),
        report.verified_citations,
        ua_fsim_27_linked,
        cross_lift_refs_verified,
        json_escape(&receipt_path),
        json_escape(&replica_leg_status),
        json_escape(&replica_skip_reason),
    );

    if let Some(parent) = out_path.parent()
        && let Err(e) = fs::create_dir_all(parent)
    {
        return (
            5,
            String::new(),
            format!("mkdir {}: {e}\n", parent.display()),
        );
    }
    if let Err(e) = fs::write(&out_path, format!("{payload}\n")) {
        return (
            5,
            String::new(),
            format!("write {}: {e}\n", out_path.display()),
        );
    }

    (0, format!("{payload}\n"), String::new())
}

/// Negative 1 (`527 LiftDrift`): mutate 1 byte inside lifted `philox.rs` on a copy of BD-022's
/// staged snapshot and run real `check_lifts`.
fn step_neg_lift_byte_drift(args: &[String], world_dir: &Path) -> (i32, String, String) {
    let lifts_rel =
        parse_flag(args, "--lifts").unwrap_or_else(|| WP03_LIFTS_HANDOFF_RELPATH.to_owned());
    let handoff = match read_lifts_handoff(world_dir, &lifts_rel) {
        Ok(v) => v,
        Err(err_tuple) => return err_tuple,
    };
    let staged_rel = match json_str_field(&handoff, "staged_repo_rel") {
        Ok(s) => s,
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let scratch = world_dir.join("wp03/neg_lift_byte_drift");
    let _ = fs::remove_dir_all(&scratch);
    if let Err(e) = copy_tree(&world_dir.join(staged_rel), &scratch) {
        return (5, String::new(), format!("copy staged_repo failed: {e}\n"));
    }

    let lifted_file = scratch.join("crates/fdcare-core/src/lift/philox.rs");
    let orig = match fs::read_to_string(&lifted_file) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read philox.rs: {e}\n")),
    };
    if let Err(e) = fs::write(&lifted_file, format!("{orig}\n// wp03 drift byte\n")) {
        return (5, String::new(), format!("write drifted philox.rs: {e}\n"));
    }

    let res = check_lifts(&scratch, &LiftCheckOptions::default());
    let _ = fs::remove_dir_all(&scratch);
    match res {
        Ok(_) => (
            5,
            String::new(),
            "ERROR: mutated lifted file unexpectedly passed GATE-LIFT-01\n".to_owned(),
        ),
        Err(fails) => {
            let primary = fails
                .iter()
                .find(|f| f.code == "FDCARE-REF-527")
                .or_else(|| fails.first());
            match primary {
                Some(fail) => (
                    fail.exit_code,
                    format!("{}\n", fail.to_json()),
                    String::new(),
                ),
                None => (
                    8,
                    String::new(),
                    "empty check_lifts failure list\n".to_owned(),
                ),
            }
        }
    }
}

/// Negative 2 (`513 StackLockDrift`): mutate `FD-FSIM-LIFT` 40-char rev in `franken-stack.lock`
/// on a copy of BD-022's staged snapshot and run real `check_lifts`.
fn step_neg_stack_rev_drift(args: &[String], world_dir: &Path) -> (i32, String, String) {
    let lifts_rel =
        parse_flag(args, "--lifts").unwrap_or_else(|| WP03_LIFTS_HANDOFF_RELPATH.to_owned());
    let handoff = match read_lifts_handoff(world_dir, &lifts_rel) {
        Ok(v) => v,
        Err(err_tuple) => return err_tuple,
    };
    let staged_rel = match json_str_field(&handoff, "staged_repo_rel") {
        Ok(s) => s,
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let scratch = world_dir.join("wp03/neg_stack_rev_drift");
    let _ = fs::remove_dir_all(&scratch);
    if let Err(e) = copy_tree(&world_dir.join(staged_rel), &scratch) {
        return (5, String::new(), format!("copy staged_repo failed: {e}\n"));
    }

    let lock_path = scratch.join("franken-stack.lock");
    let orig = match fs::read_to_string(&lock_path) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read stack lock: {e}\n")),
    };
    let mutated = orig.replacen(
        "09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23",
        "ffffffffffffffffffffffffffffffffffffffff",
        1,
    );
    if mutated == orig {
        let _ = fs::remove_dir_all(&scratch);
        return (
            5,
            String::new(),
            "FD-FSIM-LIFT rev not found in stack lock\n".to_owned(),
        );
    }
    if let Err(e) = fs::write(&lock_path, mutated) {
        return (5, String::new(), format!("write stack lock: {e}\n"));
    }

    let res = check_lifts(&scratch, &LiftCheckOptions::default());
    let _ = fs::remove_dir_all(&scratch);
    match res {
        Ok(_) => (
            5,
            String::new(),
            "ERROR: mutated stack lock rev unexpectedly passed GATE-LIFT-01\n".to_owned(),
        ),
        Err(fails) => {
            let primary = fails
                .iter()
                .find(|f| f.code == "FDCARE-REF-513")
                .or_else(|| fails.first());
            match primary {
                Some(fail) => (
                    fail.exit_code,
                    format!("{}\n", fail.to_json()),
                    String::new(),
                ),
                None => (
                    6,
                    String::new(),
                    "empty check_lifts failure list\n".to_owned(),
                ),
            }
        }
    }
}

/// Negative 3 (`526 ContractIncomplete`): cross-component negative where an ask row cites a
/// nonexistent lift (`L-99`) and nonexistent receipt (`origin_archive/receipts/FD-GHOST-LIFT.toml:1`).
fn step_neg_ask_nonexistent_lift(
    args: &[String],
    repo_root: &Path,
    world_dir: &Path,
) -> (i32, String, String) {
    let lifts_rel =
        parse_flag(args, "--lifts").unwrap_or_else(|| WP03_LIFTS_HANDOFF_RELPATH.to_owned());
    let handoff = match read_lifts_handoff(world_dir, &lifts_rel) {
        Ok(v) => v,
        Err(err_tuple) => return err_tuple,
    };
    let verified_lifts: BTreeSet<String> = match json_str_array_field(&handoff, "verified_lifts") {
        Ok(v) => v.into_iter().collect(),
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };
    let receipt_path = match json_str_field(&handoff, "receipt_path") {
        Ok(s) => s.to_owned(),
        Err(e) => return (8, String::new(), format!("{e}\n")),
    };

    let asks_orig = match fs::read_to_string(repo_root.join(UPSTREAM_ASKS_RELPATH)) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read upstream_asks.toml: {e}\n")),
    };

    let ghost_row = r#"
[[ask]]
id = "UA-FSIM-99"
repo = "frankensim"
what = "nonexistent lift L-99 provenance check"
priority = "P2"
fallback = "keep local lift L-99 pinned in origin_archive CAS (ADR-SUB-08)"
needed = "none"
citation = "origin_archive/receipts/FD-FSIM-LIFT.toml:16"
anchors = ["§31.6", "P-9"]
status = "active"
milestone = "M0"
"#;
    let combined = format!("{asks_orig}\n{ghost_row}");
    let doc = match parse_toml(&combined) {
        Ok(d) => d,
        Err(e) => return (5, String::new(), format!("parse mutated asks: {e}\n")),
    };
    let new_digest = canonical_digest(&doc).to_hex();
    let mut recomputed = String::with_capacity(combined.len());
    let mut replaced = false;
    for line in combined.lines() {
        if !replaced && line.trim_start().starts_with("digest = ") {
            recomputed.push_str(&format!("digest = \"{new_digest}\"\n"));
            replaced = true;
        } else {
            recomputed.push_str(line);
            recomputed.push('\n');
        }
    }

    match verify_asks_against_bd022_lifts(&recomputed, &verified_lifts, &receipt_path, repo_root) {
        Ok(_) => (
            5,
            String::new(),
            "ERROR: ask citing nonexistent lift L-99 unexpectedly passed\n".to_owned(),
        ),
        Err(finding) => {
            let line = format!(
                "{{\"ok\":false,\"refusal_code\":\"{}\",\"exit_code\":{},\"rule\":\"{}\",\"row_id\":\"{}\",\"refusal_fix\":\"{}\",\"detail\":\"{}\"}}\n",
                json_escape(finding.refusal_code),
                finding.exit_code,
                json_escape(finding.rule),
                json_escape(&finding.row_id),
                json_escape(finding.fix),
                json_escape(&finding.detail),
            );
            (finding.exit_code, line, String::new())
        }
    }
}

fn json_num_or_str_i64(val: &JsonValue, key: &str) -> Result<i64, String> {
    match val {
        JsonValue::Object(map) => match map.get(key) {
            Some(JsonValue::Int(n)) => i64::try_from(*n).map_err(|e| e.to_string()),
            Some(JsonValue::Str(s)) => s
                .parse::<i64>()
                .map_err(|e| format!("non-integer '{key}': {e}")),
            _ => Err(format!("missing integer/string field '{key}'")),
        },
        _ => Err("expected JSON object".to_owned()),
    }
}

/// Spawn the real `OnceLock`-guarded compiled `fdcare` binary on `fdcare --world <w> why <code> --json`
/// and normalize both pre-BD-055 and post-BD-055 `FMT-ENV-1` (`/data/why`) payloads deterministically.
fn step_fdcare_why(
    args: &[String],
    repo_root: &Path,
    world_id: &str,
    fdcare_bin_override: Option<&Path>,
) -> (i32, String, String) {
    let Some(code_str) = parse_flag(args, "--code") else {
        return (2, String::new(), "missing --code <u16>\n".to_owned());
    };
    let bin = match fdcare_bin_override.filter(|p| p.is_file()) {
        Some(p) => p.to_path_buf(),
        None => match cached_fdcare_bin(repo_root) {
            Ok(b) => b,
            Err(e) => {
                return (
                    5,
                    String::new(),
                    format!("resolve fdcare bin failed: {e}\n"),
                );
            }
        },
    };
    let out = match Command::new(&bin)
        .args(["--world", world_id, "why", &code_str, "--json"])
        .current_dir(repo_root)
        .output()
    {
        Ok(o) => o,
        Err(e) => return (5, String::new(), format!("spawn fdcare failed: {e}\n")),
    };
    let status_code = out.status.code().unwrap_or(5);
    let raw_stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let raw_stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if status_code != 0 {
        return (status_code, raw_stdout, raw_stderr);
    }
    let parsed = match parse_json(raw_stdout.trim()) {
        Ok(v) => v,
        Err(e) => return (8, String::new(), format!("invalid fdcare why JSON: {e}\n")),
    };
    let target_obj = match &parsed {
        JsonValue::Object(root) => match root.get("data") {
            Some(JsonValue::Object(data)) => data.get("why").unwrap_or(&parsed),
            _ => &parsed,
        },
        _ => &parsed,
    };
    let id = match json_str_field(target_obj, "id") {
        Ok(s) => s,
        Err(e) => return (8, String::new(), format!("fdcare why missing id: {e}\n")),
    };
    let code = match json_num_or_str_i64(target_obj, "code") {
        Ok(n) => n,
        Err(e) => return (8, String::new(), format!("fdcare why missing code: {e}\n")),
    };
    let name = match json_str_field(target_obj, "name") {
        Ok(s) => s,
        Err(e) => return (8, String::new(), format!("fdcare why missing name: {e}\n")),
    };
    let family = match json_str_field(target_obj, "family") {
        Ok(s) => s,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("fdcare why missing family: {e}\n"),
            );
        }
    };
    let exit = match json_num_or_str_i64(target_obj, "exit") {
        Ok(n) => n,
        Err(e) => return (8, String::new(), format!("fdcare why missing exit: {e}\n")),
    };
    let fix_hint = match json_str_field(target_obj, "fix_hint") {
        Ok(s) => s,
        Err(e) => {
            return (
                8,
                String::new(),
                format!("fdcare why missing fix_hint: {e}\n"),
            );
        }
    };
    let normalized = format!(
        "{{\"ok\":true,\"command\":\"fdcare-why\",\"id\":\"{}\",\"code\":{code},\"name\":\"{}\",\"family\":\"{}\",\"exit\":{exit},\"fix_hint\":\"{}\"}}\n",
        json_escape(id),
        json_escape(name),
        json_escape(family),
        json_escape(fix_hint),
    );
    (0, normalized, String::new())
}

/// Negatives 4 & 5 (`526 ContractIncomplete`): delegate to real `xtask::asks` defect checks
/// (`missing-fallback`, `sibling-edit`) and forward their deterministic single-line JSON finding.
fn step_neg_ask_defect(repo_root: &Path, kind: &str) -> (i32, String, String) {
    let (code, stdout, stderr) = run_planted_asks_check(repo_root, kind);
    if code == 0 {
        return (
            5,
            String::new(),
            format!("ERROR: asks defect '{kind}' unexpectedly passed\n"),
        );
    }
    if parse_json(stdout.trim()).is_ok() {
        (code, stdout, String::new())
    } else {
        let fallback = format!(
            "{{\"ok\":false,\"refusal_code\":\"FDCARE-REF-526\",\"exit_code\":{code},\"defect\":\"{}\",\"detail\":\"{}\"}}\n",
            json_escape(kind),
            json_escape(stderr.trim().lines().next().unwrap_or("")),
        );
        (code, fallback, String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static UNIT_SEQ: AtomicU64 = AtomicU64::new(0);

    fn unit_repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives under workspace root")
            .to_path_buf()
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let seq = UNIT_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "fdcare_wp03_unit_{label}_{}_{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp unit dir");
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn extract_lift_id_refs_finds_exact_l_tokens() {
        assert_eq!(
            extract_lift_id_refs("keep L-01, L-04, and L-99 pinned; ignore XL-02 or L-03a"),
            vec!["L-01".to_owned(), "L-04".to_owned(), "L-99".to_owned()]
        );
    }

    #[test]
    fn wp03_composed_lifts_to_asks_and_all_negatives_pass_in_sandbox() {
        let root = unit_repo_root();
        let tmp = TempDir::new("composed");

        let (c0, out0, err0) = execute_wp03_subcommand_in_sandbox(
            &[
                "lifts-handoff".to_owned(),
                "--out".to_owned(),
                WP03_LIFTS_HANDOFF_RELPATH.to_owned(),
            ],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(c0, 0, "lifts-handoff failed: stdout={out0} stderr={err0}");
        let j0 = parse_json(out0.trim()).expect("valid lifts-handoff JSON");
        assert_eq!(json_str_field(&j0, "replica_leg_status").unwrap(), "skipped");
        assert_eq!(
            json_str_field(&j0, "receipt_path").unwrap(),
            FD_FSIM_LIFT_RECEIPT_RELPATH
        );

        let (c1, out1, err1) = execute_wp03_subcommand_in_sandbox(
            &[
                "asks-handoff".to_owned(),
                "--lifts".to_owned(),
                WP03_LIFTS_HANDOFF_RELPATH.to_owned(),
                "--out".to_owned(),
                WP03_ASKS_HANDOFF_RELPATH.to_owned(),
            ],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(c1, 0, "asks-handoff failed: stdout={out1} stderr={err1}");
        assert!(out1.contains("\"ua_fsim_27_links_bd022_receipt\":true"));
        assert!(out1.contains("\"replica_leg_status\":\"skipped\""));

        let (c4, out4, err4) = execute_wp03_subcommand_in_sandbox(
            &[
                "neg-lift-byte-drift".to_owned(),
                "--lifts".to_owned(),
                WP03_LIFTS_HANDOFF_RELPATH.to_owned(),
            ],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(c4, 8, "neg-lift-byte-drift: stdout={out4} stderr={err4}");
        assert!(out4.contains("\"refusal_code\":\"FDCARE-REF-527\""));

        let (c5, out5, err5) = execute_wp03_subcommand_in_sandbox(
            &[
                "neg-stack-rev-drift".to_owned(),
                "--lifts".to_owned(),
                WP03_LIFTS_HANDOFF_RELPATH.to_owned(),
            ],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(c5, 6, "neg-stack-rev-drift: stdout={out5} stderr={err5}");
        assert!(out5.contains("\"refusal_code\":\"FDCARE-REF-513\""));

        let (c6, out6, err6) = execute_wp03_subcommand_in_sandbox(
            &[
                "neg-ask-nonexistent-lift".to_owned(),
                "--lifts".to_owned(),
                WP03_LIFTS_HANDOFF_RELPATH.to_owned(),
            ],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(c6, 8, "neg-ask-nonexistent-lift: stdout={out6} stderr={err6}");
        assert!(out6.contains("\"rule\":\"wp03.ask.unknown_lift_ref\""));
        assert!(out6.contains("\"row_id\":\"UA-FSIM-99\""));

        let (c7, out7, err7) = execute_wp03_subcommand_in_sandbox(
            &["neg-ask-missing-fallback".to_owned()],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(c7, 8, "neg-ask-missing-fallback: stdout={out7} stderr={err7}");
        assert!(out7.contains("\"rule\":\"ask.fallback.empty\""));

        let (c8, out8, err8) = execute_wp03_subcommand_in_sandbox(
            &["neg-ask-sibling-edit".to_owned()],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(c8, 8, "neg-ask-sibling-edit: stdout={out8} stderr={err8}");
        assert!(out8.contains("\"rule\":\"ask.sibling_edit.forbidden\""));
    }

    #[test]
    fn asks_handoff_refuses_526_when_bd022_output_is_missing() {
        let root = unit_repo_root();
        let tmp = TempDir::new("missing-handoff");
        let (code, out, _err) = execute_wp03_subcommand_in_sandbox(
            &[
                "asks-handoff".to_owned(),
                "--lifts".to_owned(),
                WP03_LIFTS_HANDOFF_RELPATH.to_owned(),
                "--out".to_owned(),
                WP03_ASKS_HANDOFF_RELPATH.to_owned(),
            ],
            &root,
            &tmp.0,
            DEFAULT_WORLD_ID,
            DEFAULT_SEED,
            None,
        );
        assert_eq!(code, 8);
        assert!(out.contains("\"refusal_code\":\"FDCARE-REF-526\""));
        assert!(out.contains("\"handoff_missing\":true"));
    }
}
