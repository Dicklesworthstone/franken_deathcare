//! Offline `e2e:m0-reads-core` fixture for the BD-058 ledger reads (plan §12.6).
//!
//! `xtask` never links `fdcare-runtime` (`INV-CX-1`, `GATE-SUB-01`), so `seed` provisions the Sim
//! partition through the never-shipped `fdcare-lab --m0-reads-seed` mode, inside the shared e2e
//! public sandbox: the real §10.4 week-1 tape in `CELL-TAPE`, an empty `CELL-CASE`, and two replay
//! certificates stored as CAS objects (one minted from a real replay of that tape, one with a
//! single certified-output bit flipped). Every other phase runs the real `fdcare` binary with an
//! explicit environment and forwards its envelope unchanged; `head-after` and `audit` fail if any
//! read changed the head envelope or a single partition byte.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;

use crate::lab::{LAB_BIN_NAME, lab_subbuild_target_dir};

/// Catalog world `fdcare-lab --m0-reads-seed` provisions and every `fdcare` call binds.
pub const WORLD: &str = "sim:W-reads";
const TENANT: &str = "operator-reads";
const DIR: &str = "m0-reads";
const EPOCH: &str = "8640000";
/// Every `fdcare` call appends its decision trace here (evidence for the e2e log).
pub const TRACE_LOG: &str = "m0-reads/fdcare-trace.jsonl";

const USAGE: &str = "Usage: xtask m0-reads-fixture <seed|head-baseline|verify|verify-cell|verify-unknown-cell|head-cell|unknown-flag|cas-get|cas-verify|cas-get-certificate|cas-verify-certificate|cas-unknown|cert-show|cert-show-altered|cert-not-certificate|replay-good|replay-whole|replay-tampered|anchor|rules-show|rules-show-waiting|rules-coverage|rules-coverage-elsewhere|rules-evaluate-08|rules-evaluate-09|rules-stale|rules-unknown-topic|rules-invalid-input|claim-show|claim-show-card|claim-show-as-of|claim-show-not-available|claim-show-outside-validity|claim-why|claim-why-absence|claim-trace|claim-trace-leaf|claim-absence|claim-absence-decayed|claim-absence-none|claim-forged|claim-unknown|units-show|units-show-count|time-show|time-show-leaf|head-after|audit|units-seed|units-map|units-map-inverse|units-map-chained|units-map-preview-only|units-unchanged> (reference-read phases: xtask::m0_reads_ref)\n";
/// Sub-root of the `units map` partition: its own `CELL-SITE` and `CELL-CLAIM` holding the
/// cooler-probe readings (`fdcare-lab --m0-reads-seed <dir> --units-probe`).
const UNITS: &str = "units";

/// Digests the `seed` phase stored, read back by later phases.
struct Ids {
    body: String,
    good: String,
    tampered: String,
    whole: String,
    law08: String,
    law09: String,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn read_ids(root: &Path) -> Result<Ids, String> {
    let mut text = fs::read_to_string(root.join(DIR).join("ids.txt")).map_err(err)?;
    text.push_str(&fs::read_to_string(root.join(DIR).join("law-ids.txt")).map_err(err)?);
    let map: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('=')).collect();
    let get = |k: &str| {
        map.get(k)
            .filter(|v| Digest32::from_hex(v).is_ok())
            .map(|v| (*v).to_owned())
            .ok_or_else(|| format!("seed did not record a '{k}' digest"))
    };
    Ok(Ids {
        body: get("body")?,
        good: get("good")?,
        tampered: get("tampered")?,
        whole: get("whole")?,
        law08: get("law08")?,
        law09: get("law09")?,
    })
}

fn validate_lab_bin(bin: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(bin)
        .map_err(|e| format!("stat {LAB_BIN_NAME} binary {}: {e}", bin.display()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!(
            "refusing to invoke symlink or non-file {LAB_BIN_NAME} binary: {}",
            bin.display()
        ));
    }
    let resolved = bin.canonicalize().map_err(err)?;
    if resolved.file_stem().and_then(|s| s.to_str()) != Some(LAB_BIN_NAME) {
        return Err(format!(
            "refusing to invoke non-{LAB_BIN_NAME} binary: {}",
            bin.display()
        ));
    }
    Ok(resolved)
}

/// `FDCARE_LAB_BIN` when given; otherwise build `fdcare-lab` into the shared lab sub-build target
/// directory, letting cargo decide freshness (offline, locked, one job).
pub(crate) fn lab_binary(repo_root: &Path) -> Result<PathBuf, String> {
    if let Some(raw) = std::env::var_os("FDCARE_LAB_BIN").filter(|v| !v.is_empty()) {
        return validate_lab_bin(&PathBuf::from(raw));
    }
    let bin = crate::e2e::run::build_from_manifest(
        repo_root,
        Path::new("Cargo.toml"),
        "fdcare-runtime",
        LAB_BIN_NAME,
        &lab_subbuild_target_dir(repo_root),
        true,
    )?;
    validate_lab_bin(&bin)
}

fn seed(root: &Path, repo_root: &Path, input: &Path) -> Result<(i32, String, String), String> {
    let lab = lab_binary(repo_root)?;
    let out = Command::new(lab)
        .env_clear()
        .arg("--m0-reads-seed")
        .arg(root.join(DIR))
        .arg(input)
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

/// `argv` for the `fdcare` call a phase makes (without `--json`), or `None` for fixture phases.
fn fdcare_argv(phase: &str, ids: &Ids) -> Option<Vec<String>> {
    let near = {
        let mut bytes = ids.body.clone().into_bytes();
        bytes[10] = if bytes[10] == b'0' { b'1' } else { b'0' };
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let argv: Vec<&str> = match phase {
        "head-baseline" | "head-after" => vec!["ledger", "head"],
        "verify" => vec!["ledger", "verify"],
        "head-cell" => vec!["ledger", "head", "--cell", "CELL-TAPE"],
        "verify-cell" => vec!["ledger", "verify", "--cell", "CELL-TAPE"],
        "verify-unknown-cell" => vec!["ledger", "verify", "--cell", "CELL-TAPX"],
        "unknown-flag" => vec!["cas", "verify", &ids.body, "--wrld"],
        "cas-get" => vec!["cas", "get", &ids.body],
        "cas-verify" => vec!["cas", "verify", &ids.body],
        "cas-get-certificate" => vec!["cas", "get", &ids.good],
        "cas-verify-certificate" => vec!["cas", "verify", &ids.good],
        "cas-unknown" => vec!["cas", "get", &near],
        "cert-show" => vec!["cert", "show", &ids.good],
        "cert-show-altered" => vec!["cert", "show", &ids.tampered],
        "cert-not-certificate" => vec!["cert", "show", &ids.body],
        "replay-good" => vec!["replay", &ids.good],
        "replay-whole" => vec!["replay", &ids.whole],
        "replay-tampered" => vec!["replay", &ids.tampered],
        "anchor" => vec!["ledger", "anchor"],
        "rules-show" => vec!["rules", "show", "--jur", "US-TX", "--topic", "preneed-deposit", "--date", "2026-12-01"],
        "rules-coverage" => vec!["rules", "coverage", "--jur", "US-TX", "--as-of", "2026-12-01"],
        "rules-show-waiting" => vec!["rules", "show", "--jur", "US-TX", "--topic", "waiting", "--date", "2026-12-01"],
        "rules-coverage-elsewhere" => vec!["rules", "coverage", "--jur", "US-OK", "--as-of", "2026-12-01"],
        "rules-evaluate-08" => vec!["rules", "evaluate", "--edition", "US-TX-PRENEED-2026-SYNTH", "--inputs", &ids.law08],
        "rules-evaluate-09" => vec!["rules", "evaluate", "--edition", "US-TX-PRENEED-2026-SYNTH", "--inputs", &ids.law09],
        "rules-stale" => vec!["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--date", "2027-01-01"],
        "rules-unknown-topic" => vec!["rules", "show", "--jur", "US-TX", "--topic", "preneeed", "--date", "2026-12-01"],
        "rules-invalid-input" => vec!["rules", "evaluate", "--edition", "US-TX-PRENEED-2026-SYNTH", "--inputs", &ids.body],
        _ => return None,
    };
    Some(argv.into_iter().map(str::to_owned).collect())
}

pub(crate) fn validate_fdcare_bin(binary: &Path) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(binary).map_err(|_| "fdcare binary path is unreadable")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("refusing to invoke symlink or non-file fdcare binary path".into());
    }
    let resolved = binary.canonicalize().map_err(err)?;
    if resolved.file_stem().and_then(|s| s.to_str()) != Some("fdcare") {
        return Err("refusing to invoke non-fdcare binary path".into());
    }
    Ok(resolved)
}

/// Run `fdcare <argv> --json` in the sandbox: bound to [`WORLD`], with the sandbox root as the
/// working directory so path arguments stay sandbox-relative.
pub(crate) fn invoke(
    root: &Path,
    binary: &Path,
    argv: &[String],
) -> Result<(i32, String, String), String> {
    invoke_with_selector(root, binary, argv, None)
}

fn invoke_with_selector(
    root: &Path,
    binary: &Path,
    argv: &[String],
    selector: Option<&str>,
) -> Result<(i32, String, String), String> {
    let resolved_fdcare = validate_fdcare_bin(binary)?;
    let dir = root.join(DIR);
    let mut command = Command::new(&resolved_fdcare);
    command
        .env_clear()
        .current_dir(root)
        .args(argv)
        .env("FDCARE_WORLD", WORLD)
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", TENANT)
        .env("FDCARE_TRACE_LOG", root.join(TRACE_LOG))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", EPOCH);
    if !argv.iter().any(|arg| arg == "--json") {
        command.arg("--json");
    }
    if let Some(value) = selector {
        command.env("FDCARE_DEMAND_CONFIG", value);
    }
    let output = command.output().map_err(err)?;
    Ok((
        output.status.code().unwrap_or(5),
        String::from_utf8(output.stdout).map_err(err)?,
        String::from_utf8(output.stderr).map_err(err)?,
    ))
}

/// BLAKE3 over every partition file's relative path and bytes, in path order.
fn partition_digest(root: &Path) -> Result<String, String> {
    tree_digest(root.join(DIR).join("ledger"))
}

fn tree_digest(base: PathBuf) -> Result<String, String> {
    let mut files = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).map_err(err)? {
            let path = entry.map_err(err)?.path();
            if path.is_dir() {
                stack.push(path);
            } else {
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

fn audit(root: &Path) -> Result<String, String> {
    let before = fs::read_to_string(root.join(DIR).join("partition-baseline.txt")).map_err(err)?;
    let partition_unchanged = before == partition_digest(root)?;
    let trace = fs::read_to_string(root.join(TRACE_LOG)).map_err(err)?;
    let matched = trace.contains("\"event\":\"certified_replay_match\"");
    let diverged = trace.contains("\"decision\":\"refused\",\"code\":\"FDCARE-REF-236\"");
    let anchor_refused = trace.contains("\"verb\":\"ledger anchor\",\"exit\":8");
    if !partition_unchanged {
        return Err("a read changed partition bytes".into());
    }
    if !(matched && diverged && anchor_refused) {
        return Err("decision trace is missing the replay match, the 236 or the anchor refusal".into());
    }
    Ok(format!(
        "{{\"ok\":true,\"phase\":\"audit\",\"provenance\":\"Sim\",\"partition_unchanged\":{partition_unchanged},\"replay_match_traced\":{matched},\"replay_divergence_traced\":{diverged},\"anchor_refusal_traced\":{anchor_refused}}}\n"
    ))
}

/// Seed the cooler-probe partition under `units` and record its byte digest for `units-unchanged`.
fn units_seed(units: &Path, repo_root: &Path) -> Result<(i32, String, String), String> {
    let out = seed(units, repo_root, Path::new("--units-probe"))?;
    if out.0 == 0 {
        fs::write(units.join("seeded.digest"), partition_digest(units)?).map_err(err)?;
    }
    Ok(out)
}

/// Run a `units map` phase against the cooler-probe partition.
fn units_phase(
    units: &Path,
    phase: &str,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    let binary = fdcare_bin.ok_or("units map phases require FDCARE_BIN")?;
    let argv = crate::m0_reads_claims::units_argv(phase, &units.join(DIR))?;
    invoke(units, binary, &argv)
}

/// The cooler-probe partition holds exactly the bytes it was seeded with.
fn units_unchanged(units: &Path) -> Result<(i32, String, String), String> {
    let seeded = fs::read_to_string(units.join("seeded.digest")).map_err(err)?;
    let unchanged = seeded == partition_digest(units)?;
    Ok((
        if unchanged { 0 } else { 1 },
        format!(
            "{{\"ok\":{unchanged},\"phase\":\"units-unchanged\",\"partition_unchanged\":{unchanged}}}\n"
        ),
        String::new(),
    ))
}

/// Execute a fixture phase against an explicit e2e sandbox, without modifying process globals.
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
        Err(e) => return (5, String::new(), format!("m0-reads fixture: sandbox: {e}\n")),
    };
    let result = match phase.as_str() {
        "seed" => seed(&root, repo_root, &repo_root.join("registries")),
        "demand-navigation" => demand_navigation(&root.join("documented"), repo_root, fdcare_bin),
        "source-missing" => source_missing(&root.join("documented"), fdcare_bin),
        "source-rights" => source_rights(&root.join("documented"), fdcare_bin),
        "archive-resume" | "archive-skip" => {
            archive_page(&root.join("documented"), fdcare_bin, phase == "archive-skip")
        }
        "audit" => audit(&root).map(|out| (0, out, String::new())),
        "units-seed" => units_seed(&root.join(UNITS), repo_root),
        "units-unchanged" => units_unchanged(&root.join(UNITS)),
        _ if crate::m0_reads_claims::is_units_phase(phase) => {
            units_phase(&root.join(UNITS), phase, fdcare_bin)
        }
        _ if crate::m0_reads_ref::handles(phase) => {
            crate::m0_reads_ref::run(&root, repo_root, phase, fdcare_bin)
        }
        _ => run_phase(&root, phase, fdcare_bin),
    };
    result.unwrap_or_else(|e| (5, String::new(), format!("m0-reads fixture failed: {e}\n")))
}

// Run the exact argument vector returned by the CLI. Only this read verb
// and this provisioned world are in scope for the discovery step.
fn demand_navigation(
    root: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    use fdcare_claim::envelope::{Envelope, VerifyOptions};

    let binary = fdcare_bin.ok_or("demand navigation requires FDCARE_BIN")?;
    let (exit, _, error) = seed(root, repo_root, Path::new("--documented-demand"))?;
    if exit != 0 {
        return Err(format!("documented demand seed failed ({exit}): {error}"));
    }
    let verify = |raw: &str| Envelope::decode_and_verify(raw.trim(), &VerifyOptions {
        require_certificate: true, ..VerifyOptions::default()
    }).map_err(err);
    let before = partition_digest(root)?;
    let (exit, raw, _) = invoke(root, binary,
        &["data".into(), "status".into(), "--source".into(), "cdc-wonder-1.02".into()])?;
    let status = verify(&raw)?;
    if exit != 0 || status.exit() != 0 || status.verb() != "data status" || status.anchor().heads.is_empty() {
        return Err("expected an authenticated two-basis source status".into());
    }
    let mut actions = status.next_actions().iter().map(|action| &action.command)
        .filter(|cmd| cmd.verb == "demand vintage list");
    let mut residence = None;
    for (lane, expected) in [
        ("wonder-provisional-residence", &["res-1", "res-2"][..]),
        ("wonder-provisional-occurrence", &["occ-1"][..]),
    ] {
        let cmd = actions.next().ok_or("missing displayed WONDER basis")?;
        if cmd.program != "fdcare" || !cmd.argv.windows(2).any(|pair| pair == ["--source", lane])
            || !cmd.argv.windows(2).any(|pair| pair == ["--world", WORLD])
            || !cmd.argv.iter().any(|arg| arg == "--cursor")
            || !cmd.argv.iter().any(|arg| arg == "--json")
        {
            return Err("unexpected demand discovery command".into());
        }
        let argv: Vec<_> = cmd.verb.split_whitespace().map(str::to_owned)
            .chain(cmd.argv.iter().cloned()).collect();
        let result = invoke(root, binary, &argv)?;
        let page = verify(&result.1)?;
        if result.0 != 0 || page.exit() != 0 || page.verb() != cmd.verb
            || page.world() != status.world() || page.anchor() != status.anchor()
            || partition_digest(root)? != before
        {
            return Err("vintage action changed scope, snapshot or partition bytes".into());
        }
        let rows = page.data().get("demand").and_then(|value| value.as_object())
            .and_then(|demand| demand.get("rows")).and_then(|rows| rows.as_array())
            .ok_or("missing vintage rows")?;
        if rows.len() != expected.len() { return Err("incomplete vintage history".into()); }
        for (row, vintage) in rows.iter().zip(expected) {
            let capture = row.as_object().and_then(|row| row.get("capture"))
                .and_then(|value| value.as_object()).ok_or("missing vintage metadata")?;
            if capture.get("lane").and_then(|v| v.as_str()) != Some(lane)
                || capture.get("vintage").and_then(|v| v.as_str()) != Some(*vintage)
            {
                return Err("vintage action mixed bases or releases".into());
            }
        }
        if lane == "wonder-provisional-residence" { residence = Some(result); }
    }
    if actions.next().is_some() { return Err("extra vintage action".into()); }
    residence.ok_or_else(|| "missing residence result".into())
}

/// The documented partition holds no Statistics Canada capture, and the status read must say so.
fn source_missing(root: &Path, fdcare_bin: Option<&Path>) -> Result<(i32, String, String), String> {
    let binary = fdcare_bin.ok_or("source status requires FDCARE_BIN")?;
    invoke(root, binary, &["data", "status", "--source", "statcan-13-10-0768"].map(str::to_owned))
}

/// Ask for the rights of the latest capture of each retained lane. Each answer must describe that
/// capture: its identifier, its lane and the vintage the documents were filed under.
fn source_rights(root: &Path, fdcare_bin: Option<&Path>) -> Result<(i32, String, String), String> {
    use crate::e2e::{JsonValue, parse_json};

    let binary = fdcare_bin.ok_or("source rights require FDCARE_BIN")?;
    let read = |args: &[&str]| -> Result<JsonValue, String> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        let (exit, out, stderr) = invoke(root, binary, &args)?;
        if exit != 0 {
            return Err(format!("{args:?} left with {exit}: {out}{stderr}"));
        }
        parse_json(out.trim()).map_err(err)
    };
    let field = |value: &JsonValue, key: &str| {
        value.as_object().and_then(|value| value.get(key)).and_then(JsonValue::as_str).map(str::to_owned)
    };
    let sources = |reply: &JsonValue| {
        reply.as_object()?.get("data")?.as_object()?.get("sources").cloned()
    };
    let rows = |sources: &JsonValue, key: &str| -> Vec<JsonValue> {
        sources.as_object().and_then(|sources| sources.get(key))
            .and_then(JsonValue::as_array).map(<[JsonValue]>::to_vec).unwrap_or_default()
    };
    let status = sources(&read(&["data", "status", "--source", "cdc-wonder-1.02"])?)
        .ok_or("the status names no sources")?;
    let mut described = Vec::new();
    for lane in rows(&status, "lanes") {
        let (name, artifact) = field(&lane, "lane").zip(field(&lane, "latest_artifact"))
            .ok_or("a retained lane names no artifact")?;
        let shown = sources(&read(&["data", "rights", "show", "--artifact", &artifact])?)
            .ok_or("the rights name no source")?;
        let manifests = rows(&shown, "source_manifests");
        let [manifest] = manifests.as_slice() else {
            return Err("one artifact must have one source manifest".into());
        };
        if field(&shown, "artifact").as_deref() != Some(artifact.as_str())
            || field(manifest, "entry_id").as_deref() != Some(artifact.as_str())
            || field(manifest, "resolver_lane").as_deref() != Some(name.as_str())
        {
            return Err(format!("the rights of {artifact} describe another capture"));
        }
        described.push(format!("\"{name}\":\"{}\"",
            field(manifest, "data_vintage").ok_or("a manifest has no vintage")?));
    }
    Ok((0, format!("{{\"ok\":true,\"latest\":{{{}}}}}\n", described.join(",")), String::new()))
}

// Follow the archive's own continuation. An edited position would skip the
// second residence release while keeping every other argument unchanged.
fn archive_page(root: &Path, fdcare_bin: Option<&Path>, skip: bool) -> Result<(i32, String, String), String> {
    use fdcare_claim::envelope::{Envelope, VerifyOptions};
    let binary = fdcare_bin.ok_or("archive paging requires FDCARE_BIN")?;
    let config = root.join(DIR).join("archive/demand.toml");
    let selector = Some(config.to_str().ok_or("invalid Sim archive path")?);
    // The sibling trace log intentionally grows on every invocation.
    let inputs = || -> Result<_, String> {
        Ok((partition_digest(root)?, tree_digest(root.join(DIR).join("archive"))?))
    };
    let before = inputs()?;
    let args = ["demand", "vintage", "list", "--source", "wonder-provisional-residence", "--limit", "1"]
        .map(str::to_owned);
    let verify = |raw: &str| Envelope::decode_and_verify(raw.trim(), &VerifyOptions {
        require_certificate: true, ..VerifyOptions::default()
    }).map_err(err);
    let (_, tape_raw, _) = invoke(root, binary, &args)?;
    let tape = verify(&tape_raw)?;
    let (exit, raw, _) = invoke_with_selector(root, binary, &args, selector)?;
    let first = verify(&raw)?;
    let demand_field = |page: &Envelope, field: &str| {
        page.data().get("demand")?.as_object()?.get(field)?.as_str().map(str::to_owned)
    };
    let digest = demand_field(&tape, "archive_digest").ok_or("missing Tape replay digest")?;
    if exit != 0 || first.exit() != 0 || tape.anchor().heads.is_empty() || !first.anchor().heads.is_empty()
        || demand_field(&first, "source_mode").as_deref() != Some("pinned_archive")
        || demand_field(&first, "archive_digest") != Some(digest)
    {
        return Err("configured archive did not reproduce the committed input set".into());
    }
    let cmd = &first.next_actions().first().ok_or("missing archive continuation")?.command;
    if cmd.program != "fdcare" || cmd.verb != "demand vintage list" {
        return Err("unexpected archive continuation".into());
    }
    let mut argv: Vec<_> = cmd.verb.split_whitespace().map(str::to_owned)
        .chain(cmd.argv.iter().cloned()).collect();
    let index = argv.iter().position(|arg| arg == "--cursor").ok_or("missing archive cursor")?;
    let token = argv.get_mut(index + 1).ok_or("missing archive position")?;
    let prefix = token.strip_suffix(":1").ok_or("wrong archive position")?;
    if skip { *token = format!("{prefix}:2"); }
    let result = invoke_with_selector(root, binary, &argv, selector)?;
    let response = verify(&result.1)?;
    if !skip && (response.anchor() != first.anchor() || response.world() != first.world()) {
        return Err("archive continuation changed observation or partition".into());
    }
    if inputs()? != before {
        return Err("archive paging changed retained inputs".into());
    }
    Ok(result)
}

fn run_phase(
    root: &Path,
    phase: &str,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    if let Some(case) = phase.strip_prefix("demand-") {
        let binary = fdcare_bin.ok_or("demand inspection requires FDCARE_BIN")?;
        let (selector, command) = case.split_once('-').ok_or("missing inspection command")?;
        let value = match selector {
            "unset" => None,
            "empty" => Some(""),
            "blank" => Some(" \t"),
            "relative" => Some("relative.toml"),
            _ => return Err("unknown demand selector".into()),
        };
        let args = match command {
            "lanes" => vec!["demand", "lanes"],
            "vintages" => vec!["demand", "vintage", "list", "--source", "wonder-provisional-residence"],
            "show" => vec!["demand", "show", "--geo", "US-TX", "--basis", "Residence"],
            _ => return Err("unknown demand inspection".into()),
        };
        let argv = args.into_iter().map(str::to_owned).collect::<Vec<_>>();
        let result = invoke_with_selector(root, binary, &argv, value)?;
        let before = fs::read_to_string(root.join(DIR).join("partition-baseline.txt")).map_err(err)?;
        if before != partition_digest(root)? {
            return Err("demand inspection changed partition bytes".into());
        }
        if case == "unset-lanes" {
            let build = Digest32::blake3(&fs::read(validate_fdcare_bin(binary)?).map_err(err)?);
            // The harness retains relative evidence paths across sandbox teardown.
            fs::write(root.join(DIR).join(format!("demand-{build}-{before}.txt")),
                format!("fdcare={build}\npartition={before}\n")).map_err(err)?;
        }
        return Ok(result);
    }
    let ids = read_ids(root)?;
    let argv = match fdcare_argv(phase, &ids) {
        Some(argv) => argv,
        None => crate::m0_reads_claims::claim_argv(phase, &root.join(DIR))?
            .ok_or_else(|| format!("unknown phase\n{USAGE}"))?,
    };
    let binary = fdcare_bin.ok_or("the real fdcare binary is required (FDCARE_BIN)")?;
    let (exit, stdout, stderr) = invoke(root, binary, &argv)?;
    let dir = root.join(DIR);
    match phase {
        "head-baseline" => {
            fs::write(dir.join("head-baseline.json"), &stdout).map_err(err)?;
            fs::write(dir.join("partition-baseline.txt"), partition_digest(root)?).map_err(err)?;
        }
        "head-after" => {
            let before = fs::read_to_string(dir.join("head-baseline.json")).map_err(err)?;
            if before != stdout {
                return Err("ledger head changed across the reads".into());
            }
        }
        _ => {}
    }
    Ok((exit, stdout, stderr))
}

/// Driver entry point used by the real xtask executable inside the shared harness.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/m0-reads-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("m0-reads fixture: sandbox: {e}\n"));
    }
    let fdcare = std::env::var_os("FDCARE_BIN").map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argv_covers_every_fdcare_phase_and_mutates_one_digit_for_the_near_miss() {
        let ids = Ids {
            body: "0".repeat(64),
            good: "a".repeat(64),
            tampered: "b".repeat(64),
            whole: "e".repeat(64),
            law08: "c".repeat(64),
            law09: "d".repeat(64),
        };
        let near = fdcare_argv("cas-unknown", &ids).unwrap();
        assert_eq!(near[2].len(), 64);
        assert_eq!(
            near[2].bytes().zip(ids.body.bytes()).filter(|(a, b)| a != b).count(),
            1
        );
        assert_eq!(
            fdcare_argv("replay-tampered", &ids).unwrap(),
            vec!["replay".to_owned(), "b".repeat(64)]
        );
        assert!(fdcare_argv("seed", &ids).is_none());
        assert!(fdcare_argv("audit", &ids).is_none());
    }

    #[test]
    fn phases_refuse_without_a_seed_or_binary() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/test-tmp")
            .join(format!("m0-reads-unit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (code, _, stderr) = execute_in_sandbox(&["verify".to_owned()], &dir, &dir, None);
        assert_eq!(code, 5);
        assert!(stderr.contains("seed did not record") || stderr.contains("No such file"));
        let (code, _, usage) = execute_in_sandbox(&[], &dir, &dir, None);
        assert_eq!(code, 2);
        assert!(usage.contains("m0-reads-fixture"));
        let (code, _, stderr) = execute_in_sandbox(&["demand-navigation".into()], &dir, &dir, None);
        assert_eq!(code, 5);
        assert!(stderr.contains("requires FDCARE_BIN"));
        for phase in ["archive-resume", "archive-skip"] {
            let (code, _, stderr) = execute_in_sandbox(&[phase.into()], &dir, &dir, None);
            assert_eq!(code, 5);
            assert!(stderr.contains("archive paging requires FDCARE_BIN"));
        }
        for phase in ["source-missing", "source-rights"] {
            let (code, _, stderr) = execute_in_sandbox(&[phase.into()], &dir, &dir, None);
            assert_eq!(code, 5);
            assert!(stderr.contains("FDCARE_BIN"), "{stderr}");
        }
    }

    #[test]
    fn validate_lab_bin_rejects_symlinks_and_non_lab_binaries() {
        struct CleanDir(PathBuf);
        impl Drop for CleanDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let guard = CleanDir(
            std::env::temp_dir().join(format!("fdcare-lab-bin-unit-{}", std::process::id())),
        );
        let dir = &guard.0;
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir).expect("mkdir");
        let good = dir.join("fdcare-lab");
        let wrong = dir.join("sh");
        fs::write(&good, b"#!/bin/sh\n").expect("write good");
        fs::write(&wrong, b"#!/bin/sh\n").expect("write wrong");
        assert!(validate_lab_bin(&good).is_ok());
        assert!(validate_lab_bin(&wrong).is_err());
        #[cfg(unix)]
        {
            let link = dir.join("fdcare-lab-sym");
            std::os::unix::fs::symlink(&good, &link).expect("symlink");
            let err = validate_lab_bin(&link).expect_err("symlink must fail");
            assert!(err.contains("symlink"), "{err}");
        }
    }
}
