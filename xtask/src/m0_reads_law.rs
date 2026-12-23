//! Offline `e2e:m0-reads-law` driver for the BD-308 M0 law & rules reads (plan §24, §27, §28.5).
//!
//! Reuses `fdcare-lab --m0-reads-seed` (zero new lab binary modes) to provision `sim:W-reads` with
//! `law08` (`KAT-DC-08` `$9,300`) and `law09` (`KAT-DC-09` `$1,800`) immutable CAS inputs, then
//! drives the real `fdcare` CLI and `fdcare-law` guards across every BD-308 acceptance criterion:
//! 1. `rules show --jur US-TX --topic preneed-deposit --date 2026-12-01` (Synthetic edition,
//!    citations in untrusted payload, kernel & KAT refs, `flags.execution_authorized == false`).
//! 2. `rules evaluate` exact reproduction of `KAT-DC-08` (`930000` USD cents) and `KAT-DC-09`
//!    (`180000` USD cents + `first_year_floor == 180000`) in Sim.
//! 3. `Synthetic` outside Sim resolves `Indeterminate` (`evaluate_tx_preneed` & `CoverageMap` in
//!    Shadow) and CLI `--world replay:W-r1` refuses `524` (M0 world ceiling).
//! 4. `rules show` outside effective interval (`--date 2027-01-01`) refuses `114 EditionStale`
//!    (exit `6`).
//! 5. `rules coverage --jur US-TX --as-of 2026-12-01` returns non-zero topics (`0` verified), AND
//!    deleting one coverage row (`US-TX / preneed / preneed_retention_deposit_cancellation`) from
//!    an ordinary-file sandbox copy of `registries/` flips **ONLY** that single row to
//!    `Indeterminate` (`RowMissing`, `coverage_row_present: false`).
//! 6. Reserved-act listing via both `robot-docs reserved-acts` and `rules coverage`: all 41 unique
//!    reserved acts (50 registry rows) with basis kind, persona class, and `0` executing verbs.
//! 7. `doctor --component law_pack` returns live M0 Synthetic/Assumed verifier status & KAT checks
//!    with `0` verified editions and `0` failed KAT editions.
//! 8. Unknown topic (`--topic preneeed`) refuses `346` (exit `2`), and mistyped flag
//!    (`--jurs US-TX`) refuses `346` (exit `2`) with an executable `fix_cmd` (`--jur US-TX`) that
//!    runs cleanly with exit `0`.
//! 9. Strictly read-only (`ledger head` + ledger partition bytes unchanged) and `xtask check-envelopes`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::{Digest32, WorldInstance, WorldKind, WorldRef};
use fdcare_core::kernelctl::{KernelCtl, KernelRegistry, NeverCancelProbe, PhiloxKey, WorkBudget};
use fdcare_core::registry::Milestone;
use fdcare_core::time::{CivilDate, DcInstant};
use fdcare_law::{
    CoverageGap, CoverageKey, CoverageMap, Jurisdiction, LawRefusal, LawTopic, NullLawTraceSink,
    RuleAspect, TxPreneedEvaluation, build_tx_synthetic_preneed_edition_from_registry,
    evaluate_tx_preneed, kat_dc_08_query,
};

use crate::e2e::{Expect, JsonValue, PathPat, RefusalCode, Script, Step, parse_json};

/// Catalog world provisioned by `fdcare-lab --m0-reads-seed`.
pub const WORLD: &str = "sim:W-reads";
const TENANT: &str = "operator-reads";
const DIR: &str = "m0-reads-law";
/// Deterministic `2026-12-01T12:00:00Z` clock (within the 2026 US-TX Synthetic edition window).
const EPOCH: &str = "1796126400";
/// Relative path of the CLI decision trace inside the e2e sandbox.
pub const TRACE_LOG: &str = "m0-reads-law/fdcare-trace.jsonl";
/// Exact aspect deleted in the planted missing-row coverage step.
const DELETED_ASPECT: &str = "preneed_retention_deposit_cancellation";

const USAGE: &str = "Usage: xtask m0-reads-law-fixture <seed|head-baseline|rules-show|rules-evaluate-08|rules-evaluate-09|rules-outside-sim-indeterminate|rules-replay-ceiling-524|rules-stale-114|rules-coverage|rules-coverage-delete-row|reserved-acts-docs|reserved-acts-verify|doctor-law-pack|unknown-topic-346|unknown-topic-and-fix|later-topic-524|unknown-flag-346-and-fix|head-after|audit>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter()
        .try_fold(value, |v, key| v.as_object().and_then(|o| o.get(*key)))
}

struct LawIds {
    law08: String,
    law09: String,
}

fn read_law_ids(root: &Path) -> Result<LawIds, String> {
    let text = fs::read_to_string(root.join(DIR).join("law-ids.txt")).map_err(err)?;
    let map: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('=')).collect();
    let get = |k: &str| {
        map.get(k)
            .filter(|v| Digest32::from_hex(v).is_ok())
            .map(|v| (*v).to_owned())
            .ok_or_else(|| format!("seed did not record a '{k}' digest"))
    };
    Ok(LawIds {
        law08: get("law08")?,
        law09: get("law09")?,
    })
}

fn seed(root: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    let lab = crate::m0_reads::lab_binary(repo_root)?;
    let out = Command::new(lab)
        .env_clear()
        .arg("--m0-reads-seed")
        .arg(root.join(DIR))
        .arg(repo_root.join("registries"))
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

fn json_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn validate_fdcare_bin(binary: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(binary).map_err(|_| "fdcare binary path is unreadable")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("refusing to invoke symlink or non-file fdcare binary path".into());
    }
    let canon = binary.canonicalize().map_err(err)?;
    if canon.file_stem().and_then(|s| s.to_str()) != Some("fdcare") {
        return Err("refusing to invoke non-fdcare binary path".into());
    }
    Ok(canon)
}

fn invoke_fdcare(
    root: &Path,
    binary: &Path,
    argv: &[String],
    world_override: Option<&str>,
    registries_dir_override: Option<&Path>,
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = validate_fdcare_bin(binary)?;
    let dir = root.join(DIR);
    let mut cmd = Command::new(&resolved_fdcare);
    cmd.env_clear()
        .current_dir(root)
        .args(argv)
        .arg("--json")
        .env("FDCARE_WORLD", world_override.unwrap_or(WORLD))
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", root.join(TRACE_LOG))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", EPOCH);
    if let Some(regs) = registries_dir_override {
        cmd.env("FDCARE_REGISTRIES_DIR", regs);
    }
    let output = cmd.output().map_err(err)?;
    Ok((
        output.status.code().unwrap_or(5),
        String::from_utf8(output.stdout).map_err(err)?,
        String::from_utf8(output.stderr).map_err(err)?,
    ))
}

/// BLAKE3 over every ledger partition file's relative path and bytes, in sorted path order.
fn partition_digest(root: &Path) -> Result<String, String> {
    let base = root.join(DIR).join("ledger");
    let mut files = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).map_err(err)? {
            let path = entry.map_err(err)?.path();
            let meta = fs::symlink_metadata(&path).map_err(err)?;
            if meta.file_type().is_symlink() {
                return Err(format!("unexpected symlink in ledger partition: {}", path.display()));
            }
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut preimage = Vec::new();
    for path in files {
        let rel = path.strip_prefix(&base).map_err(err)?;
        let bytes = fs::read(&path).map_err(err)?;
        preimage.extend_from_slice(rel.to_string_lossy().as_bytes());
        preimage.push(0);
        preimage.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        preimage.extend_from_slice(&bytes);
    }
    Ok(Digest32::blake3(&preimage).to_hex())
}

/// Recursively copy ordinary files and directories (no symlinks, as required by
/// `fdcare-cli`'s strict `FDCARE_REGISTRIES_DIR` path guard).
fn copy_dir_ordinary(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(err)?;
    let mut entries: Vec<_> = fs::read_dir(src)
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(err)?;
        if meta.file_type().is_symlink() {
            return Err(format!("unexpected symlink in registries: {}", path.display()));
        }
        let target = dst.join(entry.file_name());
        if meta.is_dir() {
            copy_dir_ordinary(&path, &target)?;
        } else if meta.is_file() {
            fs::copy(&path, &target).map_err(err)?;
        }
    }
    Ok(())
}

/// Verify Synthetic edition resolves `Indeterminate` outside Sim (`Shadow` world) in both
/// `evaluate_tx_preneed` and `CoverageMap::resolve_aspect`.
fn rules_outside_sim_indeterminate(repo_root: &Path) -> Result<String, String> {
    let regs = repo_root.join("registries");
    let registry = KernelRegistry::from_toml(
        &fs::read_to_string(regs.join("kernels.toml")).map_err(err)?,
        &fs::read_to_string(regs.join("lifts.toml")).map_err(err)?,
        Milestone::M0,
    )
    .map_err(err)?;
    let tx_edition = build_tx_synthetic_preneed_edition_from_registry(&registry).map_err(err)?;
    let tx_kernel = registry
        .lookup(fdcare_law::TX_PRENEED_KERNEL_ID)
        .map_err(err)?;
    let shadow = WorldRef::new(
        WorldKind::Shadow,
        WorldInstance::mint("W-shadow-law-check").map_err(err)?,
    );
    let probe = NeverCancelProbe;
    let mut ctl = KernelCtl::new(
        tx_kernel.clone(),
        PhiloxKey::from_sealer_bytes([0x38; 32]),
        DcInstant::from_secs(1_796_126_400).map_err(err)?,
        WorkBudget::new(1_000),
        &probe,
    );
    let eval = evaluate_tx_preneed(
        &tx_edition,
        &shadow,
        &kat_dc_08_query(CivilDate::new(2026, 12, 1).map_err(err)?),
        &mut ctl,
        &mut NullLawTraceSink,
    )
    .map_err(err)?;
    let eval_indeterminate = matches!(
        eval,
        TxPreneedEvaluation::Indeterminate {
            verification_label: "Synthetic",
            reason: CoverageGap::WorldNotAdmitted { .. },
            ..
        }
    );

    let cov = CoverageMap::from_toml(
        &fs::read_to_string(regs.join("coverage.toml")).map_err(err)?,
    )
    .map_err(err)?;
    let res = cov
        .resolve_aspect(
            &Jurisdiction::parse("US-TX").map_err(err)?,
            &LawTopic::parse("preneed").map_err(err)?,
            DELETED_ASPECT,
            CivilDate::new(2026, 12, 1).map_err(err)?,
            &shadow,
            &mut NullLawTraceSink,
        )
        .map_err(err)?;
    let cov_indeterminate = matches!(
        res.aspect,
        RuleAspect::Indeterminate {
            reason: CoverageGap::WorldNotAdmitted { .. }
        }
    );
    if !(eval_indeterminate && cov_indeterminate) {
        return Err(format!(
            "Synthetic outside Sim failed to resolve Indeterminate: eval={eval_indeterminate} cov={cov_indeterminate}"
        ));
    }
    // Also prove `evaluate_tx_preneed` refuses `114 EditionStale` (exit 6) outside effective interval.
    let sim_world = WorldRef::new(
        WorldKind::Sim,
        WorldInstance::mint("W-reads").map_err(err)?,
    );
    let mut stale_ctl = KernelCtl::new(
        tx_kernel,
        PhiloxKey::from_sealer_bytes([0x39; 32]),
        DcInstant::from_secs(1_796_126_400).map_err(err)?,
        WorkBudget::new(1_000),
        &probe,
    );
    let stale_eval = evaluate_tx_preneed(
        &tx_edition,
        &sim_world,
        &kat_dc_08_query(CivilDate::new(2027, 1, 1).map_err(err)?),
        &mut stale_ctl,
        &mut NullLawTraceSink,
    );
    let stale_eval_refused_114 = matches!(
        stale_eval,
        Err(ref e @ LawRefusal::EditionStale { .. }) if e.code() == 114 && e.exit_code() == 6
    );
    if !stale_eval_refused_114 {
        return Err(format!(
            "expected evaluate_tx_preneed on 2027-01-01 to refuse 114 EditionStale (exit 6), got {stale_eval:?}"
        ));
    }
    Ok(
        "{\"ok\":true,\"phase\":\"rules-outside-sim-indeterminate\",\"provenance\":\"Sim\",\"shadow_eval_indeterminate\":true,\"shadow_coverage_indeterminate\":true,\"stale_eval_refused_114\":true,\"reason\":\"WorldNotAdmitted\"}\n"
            .to_owned(),
    )
}

/// Copy `registries/` into a sandbox directory, remove ONE TX coverage row (`DELETED_ASPECT`)
/// via `CoverageMap::without_row`, re-run `fdcare rules coverage --jur US-TX --as-of 2026-12-01`,
/// and prove that ONLY that single row flips from `Computable` to `Indeterminate` (`RowMissing`).
fn rules_coverage_delete_row(
    root: &Path,
    repo_root: &Path,
    binary: &Path,
) -> Result<String, String> {
    let baseline_raw =
        fs::read_to_string(root.join(DIR).join("rules-coverage.json")).map_err(err)?;
    let baseline = parse_json(baseline_raw.trim()).map_err(err)?;

    let sandbox_regs = root.join(DIR).join("registries-minus-one");
    copy_dir_ordinary(&repo_root.join("registries"), &sandbox_regs)?;

    let original_toml = fs::read_to_string(sandbox_regs.join("coverage.toml")).map_err(err)?;
    let cov = CoverageMap::from_toml(&original_toml).map_err(err)?;
    let key = CoverageKey::new(
        Jurisdiction::parse("US-TX").map_err(err)?,
        LawTopic::parse("preneed").map_err(err)?,
        DELETED_ASPECT,
    )
    .map_err(err)?;
    if cov.get_exact(&key).is_none() {
        return Err(format!("baseline coverage.toml missing expected key {key:?}"));
    }
    let pruned = cov.without_row(&key);
    fs::write(sandbox_regs.join("coverage.toml"), pruned.to_canonical_toml()).map_err(err)?;

    let argv: Vec<String> = vec![
        "rules".into(),
        "coverage".into(),
        "--jur".into(),
        "US-TX".into(),
        "--as-of".into(),
        "2026-12-01".into(),
    ];
    let (exit, stdout, stderr) = invoke_fdcare(root, binary, &argv, None, Some(&sandbox_regs))?;
    if exit != 4 {
        return Err(format!(
            "deleted-row rules coverage expected exit 4 (degraded), got {exit}: {stderr}"
        ));
    }
    let after = parse_json(stdout.trim()).map_err(err)?;

    type RowSummary = (String, bool, Option<String>);
    let collect_rows = |doc: &JsonValue| -> Result<BTreeMap<String, RowSummary>, String> {
        let arr = at(doc, &["data", "rules", "rows"])
            .and_then(JsonValue::as_array)
            .ok_or("rules coverage missing /data/rules/rows")?;
        let mut out = BTreeMap::new();
        for row in arr {
            let id = at(row, &["id"])
                .and_then(JsonValue::as_str)
                .ok_or("coverage row missing id")?
                .to_owned();
            let class = at(row, &["rule", "classification"])
                .and_then(JsonValue::as_str)
                .ok_or("coverage row missing rule.classification")?
                .to_owned();
            let present = at(row, &["coverage_row_present"])
                .and_then(JsonValue::as_bool)
                .ok_or("coverage row missing coverage_row_present")?;
            let reason = at(row, &["rule", "reason"])
                .and_then(JsonValue::as_str)
                .map(str::to_owned);
            out.insert(id, (class, present, reason));
        }
        Ok(out)
    };

    let before_map = collect_rows(&baseline)?;
    let after_map = collect_rows(&after)?;
    if before_map.len() != after_map.len() {
        return Err(format!(
            "row count changed across deletion: {} -> {}",
            before_map.len(),
            after_map.len()
        ));
    }
    let target_id = key.canonical_row_id();
    let mut flipped = Vec::new();
    for (id, before_val) in &before_map {
        let after_val = after_map
            .get(id)
            .ok_or_else(|| format!("row '{id}' disappeared after deletion"))?;
        if before_val != after_val {
            flipped.push(id.clone());
        }
    }
    if flipped != vec![target_id.clone()] {
        return Err(format!(
            "expected ONLY '{target_id}' to flip, but flipped={flipped:?}"
        ));
    }
    let before_target = &before_map[&target_id];
    let after_target = &after_map[&target_id];
    if before_target.0 != "Computable"
        || !before_target.1
        || after_target.0 != "Indeterminate"
        || after_target.1
        || after_target.2.as_deref() != Some("RowMissing")
    {
        return Err(format!(
            "unexpected transition for '{target_id}': before={before_target:?} after={after_target:?}"
        ));
    }

    Ok(format!(
        "{{\"ok\":true,\"phase\":\"rules-coverage-delete-row\",\"provenance\":\"Sim\",\"rows_compared\":{},\"flipped_count\":1,\"flipped_row\":\"{target_id}\",\"before_class\":\"Computable\",\"after_class\":\"Indeterminate\",\"after_reason\":\"RowMissing\",\"coverage_row_present_after\":false}}\n",
        before_map.len()
    ))
}

/// Verify that `rules coverage` and `robot-docs reserved-acts` report all 41 unique reserved acts
/// (50 rows), each with non-empty basis kind, non-empty persona class, and 0 executing verbs, and
/// that `rules coverage` reports non-zero topics with `0` verified editions.
fn verify_reserved_acts_and_topics(root: &Path) -> Result<String, String> {
    let cov_raw =
        fs::read_to_string(root.join(DIR).join("rules-coverage.json")).map_err(err)?;
    let cov = parse_json(cov_raw.trim()).map_err(err)?;
    let docs_raw =
        fs::read_to_string(root.join(DIR).join("reserved-acts-docs.json")).map_err(err)?;
    let docs = parse_json(docs_raw.trim()).map_err(err)?;

    let topics = at(&cov, &["data", "rules", "topics"])
        .and_then(JsonValue::as_array)
        .ok_or("rules coverage missing topics")?;
    if topics.is_empty() {
        return Err("rules coverage returned 0 topics for US-TX".into());
    }
    let all_zero_verified = topics.iter().all(|t| {
        at(t, &["verified_editions"]).and_then(JsonValue::as_str) == Some("0")
    });
    if !all_zero_verified {
        return Err("expected 0 verified_editions across every M0 US-TX topic".into());
    }

    let cov_acts = at(&cov, &["data", "rules", "reserved_acts"])
        .and_then(JsonValue::as_array)
        .ok_or("rules coverage missing reserved_acts")?;
    let mut unique_acts = BTreeSet::new();
    let mut total_executing_verbs = 0usize;
    for row in cov_acts {
        let act = at(row, &["act"])
            .and_then(JsonValue::as_str)
            .ok_or("reserved_act missing act")?;
        let basis = at(row, &["basis"])
            .and_then(JsonValue::as_str)
            .ok_or("reserved_act missing basis")?;
        let persona = at(row, &["persona"])
            .and_then(JsonValue::as_str)
            .ok_or("reserved_act missing persona")?;
        let exec = at(row, &["executing_verbs"])
            .and_then(JsonValue::as_array)
            .ok_or("reserved_act missing executing_verbs")?;
        if basis.is_empty() || persona.is_empty() {
            return Err(format!("reserved act '{act}' has empty basis or persona"));
        }
        total_executing_verbs += exec.len();
        unique_acts.insert(act.to_owned());
    }
    let docs_unique = at(&docs, &["data", "robot_docs", "unique_act_count"])
        .and_then(JsonValue::as_str);
    if unique_acts.len() != 41 || cov_acts.len() != 50 || total_executing_verbs != 0 || docs_unique != Some("41") {
        return Err(format!(
            "reserved act inventory mismatch: unique={} rows={} exec={} docs_unique={docs_unique:?}",
            unique_acts.len(),
            cov_acts.len(),
            total_executing_verbs
        ));
    }

    Ok(format!(
        "{{\"ok\":true,\"phase\":\"reserved-acts-verify\",\"provenance\":\"Sim\",\"tx_topics\":{},\"all_topics_zero_verified\":true,\"unique_reserved_acts\":41,\"reserved_act_rows\":50,\"executing_verbs\":0}}\n",
        topics.len()
    ))
}

/// A misspelt topic refuses `346`, and the refusal's own command, run as printed, finds the edition.
fn unknown_topic_and_fix(root: &Path, binary: &Path) -> Result<String, String> {
    let misspelt = "rules show --jur US-TX --topic preneeed --date 2026-12-01";
    let argv: Vec<String> = misspelt.split(' ').map(str::to_owned).collect();
    let (exit, stdout, _) = invoke_fdcare(root, binary, &argv, None, None)?;
    let refused = parse_json(stdout.trim()).map_err(err)?;
    let field = |path: &[&str]| at(&refused, path).and_then(JsonValue::as_str);
    if exit != 2 || field(&["refusal", "code"]) != Some("FDCARE-REF-346") {
        return Err(format!("a misspelt topic answered {exit}: {stdout}"));
    }
    let fix = ["refusal", "fix_cmd"];
    let verb = field(&[fix[0], fix[1], "verb"]).ok_or("the refusal names no command")?;
    let mut followed: Vec<String> = verb.split(' ').map(str::to_owned).collect();
    for word in at(&refused, &[fix[0], fix[1], "argv"])
        .and_then(JsonValue::as_array)
        .ok_or("the command has no arguments")?
    {
        followed.push(word.as_str().ok_or("an argument is not text")?.to_owned());
    }
    let (exit, stdout, stderr) = invoke_fdcare(root, binary, &followed, None, None)?;
    let shown = parse_json(stdout.trim()).map_err(err)?;
    let edition = at(&shown, &["data", "rules", "edition"]).and_then(JsonValue::as_str);
    let (0, Some(edition)) = (exit, edition) else {
        return Err(format!("{followed:?} answered {exit}: {stdout}{stderr}"));
    };
    Ok(format!(
        "{{\"ok\":true,\"refused_with\":346,\"followed\":\"{}\",\"edition\":\"{edition}\"}}\n",
        json_escape(&followed.join(" ")),
    ))
}

/// Mistyped flag (`--jurs US-TX`) refuses `FDCARE-REF-346` (exit `2`) with a runnable `fix_cmd`
/// that executes with exit `0` (`fdc-n7lk` + `BD-308`).
fn unknown_flag_and_runnable_fix(root: &Path, binary: &Path) -> Result<(i32, String, String), String> {
    let bad_argv: Vec<String> = vec![
        "rules".into(),
        "show".into(),
        "--jurs".into(),
        "US-TX".into(),
        "--topic".into(),
        "preneed-deposit".into(),
        "--date".into(),
        "2026-12-01".into(),
    ];
    let (exit, stdout, stderr) = invoke_fdcare(root, binary, &bad_argv, None, None)?;
    if exit != 2 {
        return Err(format!(
            "unknown flag --jurs expected exit 2, got {exit}: {stderr}"
        ));
    }
    let env_json = parse_json(stdout.trim()).map_err(err)?;
    let code = at(&env_json, &["refusal", "code"]).and_then(JsonValue::as_str);
    let verb = at(&env_json, &["refusal", "fix_cmd", "verb"]).and_then(JsonValue::as_str);
    let fix_argv: Vec<String> = at(&env_json, &["refusal", "fix_cmd", "argv"])
        .and_then(JsonValue::as_array)
        .ok_or("346 refusal missing fix_cmd.argv")?
        .iter()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    if code != Some("FDCARE-REF-346") || verb != Some("rules show") {
        return Err(format!("unexpected 346 refusal: code={code:?} verb={verb:?}"));
    }
    if !fix_argv.iter().any(|a| a == "--jur") || fix_argv.iter().any(|a| a == "--jurs") {
        return Err(format!(
            "346 fix_cmd did not rewrite --jurs to --jur: fix_argv={fix_argv:?}"
        ));
    }
    let mut replay_argv: Vec<String> = verb
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    replay_argv.extend(fix_argv);
    let (fix_exit, fix_stdout, fix_stderr) =
        invoke_fdcare(root, binary, &replay_argv, None, None)?;
    if fix_exit != 0 {
        return Err(format!(
            "346 fix_cmd failed with exit {fix_exit}: argv={replay_argv:?} stderr={fix_stderr}"
        ));
    }
    let fix_json = parse_json(fix_stdout.trim()).map_err(err)?;
    let edition = at(&fix_json, &["data", "rules", "edition"]).and_then(JsonValue::as_str);
    if edition != Some("US-TX-PRENEED-2026-SYNTH") {
        return Err(format!("fix_cmd did not return expected edition: {edition:?}"));
    }
    let fix_display = format!("fdcare {}", replay_argv.join(" "));
    let fix_display_escaped = json_escape(&fix_display);
    Ok((
        2,
        format!(
            "{{\"ok\":false,\"phase\":\"unknown-flag-346-and-fix\",\"provenance\":\"Sim\",\"refusal_code\":\"FDCARE-REF-346\",\"refusal_fix\":\"{fix_display_escaped}\",\"fix_cmd_exit\":0,\"fix_cmd_edition\":\"US-TX-PRENEED-2026-SYNTH\"}}\n"
        ),
        String::new(),
    ))
}

fn audit(root: &Path) -> Result<String, String> {
    let before = fs::read_to_string(root.join(DIR).join("partition-baseline.txt")).map_err(err)?;
    let partition_unchanged = before == partition_digest(root)?;
    if !partition_unchanged {
        return Err("law reads modified ledger partition bytes".into());
    }
    let trace = fs::read_to_string(root.join(TRACE_LOG)).map_err(err)?;
    let tenant_absent = !trace.contains(TENANT);
    if !tenant_absent {
        return Err("tenant leaked into CLI decision trace".into());
    }
    Ok(
        "{\"ok\":true,\"phase\":\"audit\",\"provenance\":\"Sim\",\"partition_unchanged\":true,\"tenant_absent\":true}\n"
            .to_owned(),
    )
}

/// Execute a fixture phase against an explicit e2e sandbox without mutating process globals.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    let root = match world_dir.canonicalize() {
        Ok(root) => root,
        Err(e) => {
            return (
                5,
                String::new(),
                format!("m0-reads-law fixture: sandbox: {e}\n"),
            );
        }
    };
    let ok = |out: String| (0, out, String::new());
    let result = match phase.as_str() {
        "seed" => seed(&root, repo_root),
        "rules-outside-sim-indeterminate" => rules_outside_sim_indeterminate(repo_root).map(ok),
        "rules-coverage-delete-row" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| rules_coverage_delete_row(&root, repo_root, bin))
            .map(ok),
        "reserved-acts-verify" => verify_reserved_acts_and_topics(&root).map(ok),
        "unknown-flag-346-and-fix" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| unknown_flag_and_runnable_fix(&root, bin)),
        "unknown-topic-and-fix" => fdcare_bin
            .ok_or_else(|| "the real fdcare binary is required (FDCARE_BIN)".to_owned())
            .and_then(|bin| unknown_topic_and_fix(&root, bin))
            .map(ok),
        "audit" => audit(&root).map(ok),
        _ => run_cli_phase(&root, phase, fdcare_bin),
    };
    result.unwrap_or_else(|e| (5, String::new(), format!("m0-reads-law fixture failed: {e}\n")))
}

fn run_cli_phase(
    root: &Path,
    phase: &str,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    let binary = fdcare_bin.ok_or("the real fdcare binary is required (FDCARE_BIN)")?;
    let ids = read_law_ids(root)?;
    let (argv, world_override): (Vec<String>, Option<&str>) = match phase {
        "head-baseline" | "head-after" => (vec!["ledger".into(), "head".into()], None),
        "rules-show" => (
            vec![
                "rules".into(),
                "show".into(),
                "--jur".into(),
                "US-TX".into(),
                "--topic".into(),
                "preneed-deposit".into(),
                "--date".into(),
                "2026-12-01".into(),
            ],
            None,
        ),
        "rules-evaluate-08" => (
            vec![
                "rules".into(),
                "evaluate".into(),
                "--edition".into(),
                "US-TX-PRENEED-2026-SYNTH".into(),
                "--inputs".into(),
                ids.law08,
            ],
            None,
        ),
        "rules-evaluate-09" => (
            vec![
                "rules".into(),
                "evaluate".into(),
                "--edition".into(),
                "US-TX-PRENEED-2026-SYNTH".into(),
                "--inputs".into(),
                ids.law09,
            ],
            None,
        ),
        "rules-replay-ceiling-524" => (
            vec![
                "rules".into(),
                "evaluate".into(),
                "--edition".into(),
                "US-TX-PRENEED-2026-SYNTH".into(),
                "--inputs".into(),
                ids.law08,
                "--world".into(),
                "replay:W-r1".into(),
            ],
            Some("replay:W-r1"),
        ),
        "rules-stale-114" => (
            vec![
                "rules".into(),
                "show".into(),
                "--jur".into(),
                "US-TX".into(),
                "--topic".into(),
                "preneed".into(),
                "--date".into(),
                "2027-01-01".into(),
            ],
            None,
        ),
        "rules-coverage" => (
            vec![
                "rules".into(),
                "coverage".into(),
                "--jur".into(),
                "US-TX".into(),
                "--as-of".into(),
                "2026-12-01".into(),
            ],
            None,
        ),
        "reserved-acts-docs" => (
            vec!["robot-docs".into(), "reserved-acts".into()],
            None,
        ),
        "doctor-law-pack" => (
            vec!["doctor".into(), "--component".into(), "law_pack".into()],
            None,
        ),
        "later-topic-524" => (
            "rules show --jur US-TX --topic ftc-civil-penalty"
                .split(' ')
                .map(str::to_owned)
                .collect(),
            None,
        ),
        "unknown-topic-346" => (
            vec![
                "rules".into(),
                "show".into(),
                "--jur".into(),
                "US-TX".into(),
                "--topic".into(),
                "preneeed".into(),
                "--date".into(),
                "2026-12-01".into(),
            ],
            None,
        ),
        _ => return Err(format!("unknown phase '{phase}'\n{USAGE}")),
    };

    let (exit, stdout, stderr) = invoke_fdcare(root, binary, &argv, world_override, None)?;
    if matches!(phase, "rules-show" | "rules-evaluate-08" | "rules-evaluate-09") && exit == 0 {
        let doc = parse_json(stdout.trim()).map_err(err)?;
        let flags = at(&doc, &["flags"])
            .and_then(JsonValue::as_object)
            .ok_or_else(|| format!("{phase}: envelope missing /flags object"))?;
        if flags.len() != 12 || flags.values().any(|v| v != &JsonValue::Bool(false)) {
            return Err(format!(
                "{phase}: expected all 12 no-claim flags false, got count={}",
                flags.len()
            ));
        }
        if phase == "rules-show" {
            let citations = at(&doc, &["x-fdcare-untrusted", "citations"])
                .and_then(JsonValue::as_array)
                .ok_or("rules-show: missing fenced /x-fdcare-untrusted/citations array")?;
            if citations.is_empty()
                || citations
                    .iter()
                    .any(|c| c.as_str().map(str::trim).unwrap_or("").is_empty())
            {
                return Err("rules-show: /x-fdcare-untrusted/citations must be non-empty strings".into());
            }
        }
    }
    let dir = root.join(DIR);
    match phase {
        "head-baseline" => {
            fs::write(dir.join("head-baseline.json"), &stdout).map_err(err)?;
            fs::write(dir.join("partition-baseline.txt"), partition_digest(root)?).map_err(err)?;
        }
        "rules-coverage" => {
            fs::write(dir.join("rules-coverage.json"), &stdout).map_err(err)?;
        }
        "reserved-acts-docs" => {
            fs::write(dir.join("reserved-acts-docs.json"), &stdout).map_err(err)?;
        }
        "head-after" => {
            let before = fs::read_to_string(dir.join("head-baseline.json")).map_err(err)?;
            if before != stdout {
                return Err("ledger head changed across law reads".into());
            }
        }
        _ => {}
    }
    Ok((exit, stdout, stderr))
}

/// CLI entrypoint for `xtask m0-reads-law-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/m0-reads-law-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (
            5,
            String::new(),
            format!("m0-reads-law fixture: sandbox: {e}\n"),
        );
    }
    let fdcare = std::env::var_os("FDCARE_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

/// Registered `e2e:m0-reads-law` script (`BD-308`, plan §24, §27, §28.5).
#[must_use]
pub fn e2e_script() -> Script {
    let step = |name: &str, phase: &str, expect: Expect| {
        Step::new(
            name,
            vec!["xtask".into(), "m0-reads-law-fixture".into(), phase.into()],
            expect,
        )
    };
    let expect = |exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        paths
            .iter()
            .try_fold(Expect::ok().with_exit(exit), |e, (ptr, v)| {
                e.with_json_path(ptr, v.clone())
            })
            .expect("m0-reads-law expectation")
    };
    let refuse = |code: u16, exit: i32, paths: &[(&str, JsonValue)]| -> Expect {
        let mut all = vec![
            ("/exit", JsonValue::Int(exit.into())),
            (
                "/refusal/code",
                JsonValue::str(format!("FDCARE-REF-{code:03}")),
            ),
        ];
        all.extend(paths.iter().cloned());
        expect(exit, &all).with_refusal(RefusalCode::from_u16(code))
    };
    let s = JsonValue::str;
    let t = JsonValue::Bool(true);
    let f = JsonValue::Bool(false);

    Script {
        name: "m0-reads-law".to_owned(),
        description: "BD-308 M0 law and rules reads: rules show (TX Synthetic + citations/kernel/KATs), rules evaluate (KAT-DC-08 $9,300 & KAT-DC-09 $1,800 exact in Sim; Indeterminate outside Sim; 524 Replay ceiling), 114 EditionStale outside effective interval, rules coverage (non-zero TX topics, 0 verified) + deleted coverage row flips ONLY that row to Indeterminate, 41 reserved acts with basis/persona and 0 executing verbs, doctor --component law_pack live status, 346 unknown topic/flag + runnable fix_cmd, read-only ledger head invariance, check-envelopes".to_owned(),
        world_id: "sim-m0-reads-law-001".to_owned(),
        seed: 308,
        steps: vec![
            step(
                "seed-partition",
                "seed",
                expect(
                    0,
                    &[
                        ("/ok", t.clone()),
                        ("/provenance", s("Sim")),
                        ("/world", s(WORLD)),
                    ],
                ),
            ),
            step(
                "head-baseline",
                "head-baseline",
                expect(0, &[("/verb", s("ledger head"))]),
            ),
            step(
                "rules-show-tx-preneed",
                "rules-show",
                expect(
                    0,
                    &[
                        ("/verb", s("rules show")),
                        ("/data/rules/edition", s("US-TX-PRENEED-2026-SYNTH")),
                        ("/data/rules/jurisdiction", s("US-TX")),
                        ("/data/rules/verification", s("Synthetic")),
                        ("/data/rules/kernel", s(fdcare_law::TX_PRENEED_KERNEL_ID)),
                        ("/data/rules/kats/0", s("KAT-DC-08")),
                        ("/data/rules/kats/1", s("KAT-DC-09")),
                        ("/data/rules/world_admission", s("Admitted")),
                        ("/flags/execution_authorized", f.clone()),
                    ],
                ),
            ),
            step(
                "rules-evaluate-kat-08",
                "rules-evaluate-08",
                expect(
                    0,
                    &[
                        ("/verb", s("rules evaluate")),
                        ("/data/rules/status", s("Computed")),
                        ("/data/rules/verification", s("Synthetic")),
                        ("/data/rules/totals/refund/minor", s("930000")),
                        ("/data/rules/totals/refund/unit", s("USD-cent")),
                        ("/flags/trust_funding_claim", f.clone()),
                        ("/flags/execution_authorized", f.clone()),
                    ],
                ),
            ),
            step(
                "rules-evaluate-kat-09",
                "rules-evaluate-09",
                expect(
                    0,
                    &[
                        ("/verb", s("rules evaluate")),
                        ("/data/rules/status", s("Computed")),
                        ("/data/rules/totals/refund/minor", s("180000")),
                        ("/data/rules/totals/first_year_floor/minor", s("180000")),
                        ("/flags/execution_authorized", f.clone()),
                    ],
                ),
            ),
            step(
                "rules-outside-sim-indeterminate",
                "rules-outside-sim-indeterminate",
                expect(
                    0,
                    &[
                        ("/ok", t.clone()),
                        ("/shadow_eval_indeterminate", t.clone()),
                        ("/shadow_coverage_indeterminate", t.clone()),
                        ("/stale_eval_refused_114", t.clone()),
                        ("/reason", s("WorldNotAdmitted")),
                    ],
                ),
            ),
            step(
                "rules-replay-ceiling-524",
                "rules-replay-ceiling-524",
                refuse(524, 8, &[]),
            ),
            step(
                "rules-stale-114",
                "rules-stale-114",
                refuse(114, 6, &[]),
            ),
            step(
                "rules-coverage-tx",
                "rules-coverage",
                expect(
                    4,
                    &[
                        ("/verb", s("rules coverage")),
                        ("/data/rules/jurisdiction", s("US-TX")),
                        ("/data/rules/reserved_act_count", s("50")),
                        ("/flags/regulatory_compliance_claim", f.clone()),
                    ],
                ),
            ),
            step(
                "rules-coverage-delete-one-row",
                "rules-coverage-delete-row",
                expect(
                    0,
                    &[
                        ("/ok", t.clone()),
                        ("/flipped_count", JsonValue::Int(1)),
                        ("/before_class", s("Computable")),
                        ("/after_class", s("Indeterminate")),
                        ("/after_reason", s("RowMissing")),
                        ("/coverage_row_present_after", f.clone()),
                    ],
                ),
            ),
            step(
                "reserved-acts-docs",
                "reserved-acts-docs",
                expect(
                    0,
                    &[
                        ("/verb", s("robot-docs")),
                        ("/data/robot_docs/topic", s("reserved-acts")),
                        ("/data/robot_docs/unique_act_count", s("41")),
                        ("/data/robot_docs/registry_row_count", s("50")),
                    ],
                ),
            ),
            step(
                "reserved-acts-and-topics-verify",
                "reserved-acts-verify",
                expect(
                    0,
                    &[
                        ("/ok", t.clone()),
                        ("/all_topics_zero_verified", t.clone()),
                        ("/unique_reserved_acts", JsonValue::Int(41)),
                        ("/reserved_act_rows", JsonValue::Int(50)),
                        ("/executing_verbs", JsonValue::Int(0)),
                    ],
                ),
            ),
            step(
                "doctor-law-pack",
                "doctor-law-pack",
                expect(
                    4,
                    &[
                        ("/verb", s("doctor")),
                        ("/data/doctor/component", s("law_pack")),
                        ("/data/doctor/verification/state", s("unverified_editions")),
                        ("/data/doctor/verification/facts/verified_editions", s("0")),
                        ("/data/doctor/verification/facts/kat_failed_editions", s("0")),
                        (
                            "/data/doctor/verification/facts/independent_verification_supplied",
                            f.clone(),
                        ),
                    ],
                ),
            ),
            step(
                "unknown-topic-346",
                "unknown-topic-346",
                refuse(346, 2, &[]),
            ),
            step(
                "unknown-flag-346-and-runnable-fix",
                "unknown-flag-346-and-fix",
                expect(
                    2,
                    &[
                        ("/ok", f),
                        ("/refusal_code", s("FDCARE-REF-346")),
                        ("/fix_cmd_exit", JsonValue::Int(0)),
                        ("/fix_cmd_edition", s("US-TX-PRENEED-2026-SYNTH")),
                    ],
                )
                .with_refusal(RefusalCode::from_u16(346)),
            ),
            step(
                "head-unchanged",
                "head-after",
                expect(0, &[("/verb", s("ledger head"))]),
            ),
            step(
                "audit-readonly",
                "audit",
                expect(
                    0,
                    &[
                        ("/partition_unchanged", t.clone()),
                        ("/tenant_absent", t),
                    ],
                )
                .with_evidence(PathPat::Exact(TRACE_LOG.to_owned())),
            ),
            Step::new(
                "check-envelopes",
                vec!["xtask".to_owned(), "check-envelopes".to_owned()],
                Expect::ok(),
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
    fn m0_reads_law_script_and_shadow_indeterminate_check_pass() {
        let script = e2e_script();
        assert_eq!(script.name, "m0-reads-law");
        validate_world_id(&script.world_id).unwrap();
        for step in &script.steps {
            validate_argv(&step.argv).unwrap();
        }
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let out = rules_outside_sim_indeterminate(&repo).unwrap();
        assert!(out.contains("\"shadow_eval_indeterminate\":true"), "{out}");
        assert!(out.contains("\"shadow_coverage_indeterminate\":true"), "{out}");
    }
}
