//! Two M0 command scenarios through the compiled `fdcare` binary (plan §39.2):
//!
//! - `e2e:m0-ask-list`: `ask list` for both sibling repositories, page by page through the
//!   continuation command it prints, against identities scanned from the registry text; then a later
//!   registry revision, a forged one and the refusals (BD-060, §31.10, §33.11).
//! - `e2e:m0-firewall-cli`: `data verify-firewall --matrix full` against the builder's own four arm
//!   runs and against the four single-arm calls; then a planted false allow, a planted false denial
//!   and unusable output paths (BD-059, §32, `GATE-DATA-01`).
//!
//! Changed registries are copies inside the sandbox. The repository's own files are only read, and
//! the last step of each scenario compares their digest with the first step's.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{
    TomlDocument, TomlValue, canonical_digest, canonicalize_toml, parse_toml,
};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step, parse_json};

type Output = (i32, String, String);

const DIR: &str = "cli-reads";
const WORLD: &str = "sim:W-cli-reads";
const ASKS: &str = "upstream_asks.toml";
const MATRIX: &str = "lane_sink_matrix.toml";
const TARGETS: &str = "distribution_targets.toml";
const ARMS: [(&str, &str); 4] = [
    ("arm-a", "A"),
    ("arm-b", "B"),
    ("arm-c", "C"),
    ("arm-d", "D"),
];
const USAGE: &str = "Usage: xtask cli-reads-fixture <seed|ask-frankensim|ask-accounting|ask-others|ask-later|neg-ask-stale|neg-ask-forged|neg-ask-repo|neg-ask-real|firewall-full|firewall-arms|firewall-diagnostic|neg-false-allow|neg-false-denial|neg-out-parent|neg-out-exists|unchanged>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(err)?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter().try_fold(value, |value, key| {
        value.as_object().and_then(|object| object.get(*key))
    })
}

fn text(value: &JsonValue, path: &[&str]) -> Result<String, String> {
    at(value, path)
        .and_then(JsonValue::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("the envelope has no text at {}", path.join("/")))
}

/// BLAKE3 of the three registries this module reads.
fn registries_digest(repo_root: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    for name in [ASKS, MATRIX, TARGETS] {
        let file = fs::read(repo_root.join("registries").join(name)).map_err(err)?;
        bytes.extend_from_slice(Digest32::blake3(&file).as_bytes());
    }
    Ok(Digest32::blake3(&bytes).to_hex())
}

/// What a step compared, for its log (`Step::with_provenance`): the `fdcare` that answered, the
/// registries its envelope's anchor names, and the registries the expected side was read from.
fn inputs_digest(binary: Option<&Path>, stdout: &str, repo_root: &Path) -> Result<String, String> {
    let program = binary.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?;
    let program = Digest32::blake3(&fs::read(program).map_err(err)?).to_hex();
    let envelope = parse_json(stdout.trim()).map_err(err)?;
    let anchored = at(&envelope, &["anchor", "heads"])
        .and_then(JsonValue::as_array)
        .filter(|heads| !heads.is_empty())
        .ok_or("the envelope names no anchor")?
        .iter()
        .map(|head| text(head, &["digest"]))
        .collect::<Result<Vec<_>, _>>()?
        .join(",");
    let expected = registries_digest(repo_root)?;
    let preimage = format!("fdcare:cli-reads-inputs:v1:{program}:{anchored}:{expected}");
    Ok(Digest32::blake3(preimage.as_bytes()).to_hex())
}

/// `doc` in canonical form with its own digest.
fn stamped(doc: &TomlDocument) -> String {
    canonicalize_toml(doc).replacen(
        "[meta]\n",
        &format!("[meta]\ndigest = \"{}\"\n", canonical_digest(doc).to_hex()),
        1,
    )
}

fn registry(repo_root: &Path, name: &str) -> Result<String, String> {
    fs::read_to_string(repo_root.join("registries").join(name)).map_err(err)
}

/// `key = "value"` of one `[[ask]]` block, read without the TOML loader.
fn field<'a>(block: &'a str, key: &str) -> Result<&'a str, String> {
    block
        .lines()
        .find_map(|line| {
            line.strip_prefix(key)?
                .strip_prefix(" = \"")?
                .strip_suffix('"')
        })
        .ok_or_else(|| format!("an ask has no {key}"))
}

/// Registered identity to repository, from the text of the registry.
fn scan(raw: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for block in raw.split("[[ask]]").skip(1) {
        let id = field(block, "id")?.to_owned();
        let repo = field(block, "repo")?.to_owned();
        if out.insert(id.clone(), repo).is_some() {
            return Err(format!("{id} is registered twice"));
        }
    }
    Ok(out)
}

fn of_repo(asks: &BTreeMap<String, String>, repo: &str) -> Vec<String> {
    asks.iter()
        .filter(|(_, found)| *found == repo)
        .map(|(id, _)| id.clone())
        .collect()
}

fn seed(dir: &Path, repo_root: &Path) -> Result<String, String> {
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(
            WorldSelector::parse(WORLD).map_err(err)?,
            Digest32::blake3(b"synthetic world for the M0 command scenarios"),
        )
        .map_err(err)?,
    ])
    .map_err(err)?;
    write(&dir.join("worlds.toml"), &catalog.to_toml())?;

    // A later revision of the ask register: one new request for each repository.
    let asks = registry(repo_root, ASKS)?;
    let mut later = asks.clone();
    for (id, repo) in [
        ("UA-FSIM-00", "frankensim"),
        ("UA-FACC-ZZ", "franken_accounting"),
    ] {
        later.push_str(&format!(
            "\n[[ask]]\nid = \"{id}\"\nrepo = \"{repo}\"\nwhat = \"a later request\"\n\
             priority = \"P2\"\nfallback = \"local code\"\nneeded = \"M1\"\nstatus = \"active\"\n\
             milestone = \"M0\"\n"
        ));
    }
    // The digest line is replaced in place so the scan of this file still reads line by line.
    let digest = canonical_digest(&parse_toml(&later).map_err(err)?).to_hex();
    let line = asks
        .lines()
        .find(|line| line.starts_with("digest = "))
        .ok_or("the ask register has no digest line")?;
    write(
        &dir.join("later").join(ASKS),
        &later.replacen(line, &format!("digest = \"{digest}\""), 1),
    )?;
    let forged = asks.replacen("priority = \"P0\"", "priority = \"P3\"", 1);
    if forged == asks {
        return Err("no P0 request to forge".into());
    }
    write(&dir.join("forged").join(ASKS), &forged)?;

    // A distribution target that nobody ratified lets public releases through.
    let matrix = registry(repo_root, MATRIX)?;
    let targets = registry(repo_root, TARGETS)?;
    let open = parse_toml(&format!(
        "{targets}\n[[target]]\nid = \"planted\"\nname = \"planted\"\nstatus = \"active\"\n\
         milestone = \"M0\"\n"
    ))
    .map_err(err)?;
    write(&dir.join("false-allow").join(MATRIX), &matrix)?;
    write(&dir.join("false-allow").join(TARGETS), &stamped(&open))?;

    // A permitted control whose count is lowered below the disclosure floor is refused.
    let mut denied = parse_toml(&matrix).map_err(err)?;
    let Some(TomlValue::Array(controls)) = denied.root.get_mut("positive_control") else {
        return Err("the lane matrix has no positive controls".into());
    };
    let control = controls
        .iter_mut()
        .find_map(|value| match value {
            TomlValue::Table(table)
                if table.get("id").and_then(TomlValue::as_str)
                    == Some("pc-L-SUP-mcp_payload-derived-read") =>
            {
                Some(table)
            }
            _ => None,
        })
        .ok_or("the suppressed-lane control is missing")?;
    let original = control
        .get("synthetic_payload")
        .and_then(TomlValue::as_str)
        .ok_or("the control has no payload")?;
    let lowered = original.replace("\"coarse_total\":24", "\"coarse_total\":4");
    if lowered == original {
        return Err("the control's count was not lowered".into());
    }
    control.insert("synthetic_payload".into(), TomlValue::Str(lowered));
    write(&dir.join("false-denial").join(MATRIX), &stamped(&denied))?;
    write(&dir.join("false-denial").join(TARGETS), &targets)?;

    let digest = registries_digest(repo_root)?;
    write(&dir.join("registries-digest.txt"), &digest)?;
    Ok(format!(
        "{{\"ok\":true,\"provenance\":\"Sim\",\"world\":\"{WORLD}\",\"registries_digest\":\"{digest}\"}}\n"
    ))
}

/// The compiled binary in the sandbox world, with one registry folder in place of its built-in copy
/// when `registries` names one.
fn fdcare(
    root: &Path,
    binary: Option<&Path>,
    registries: Option<&str>,
    argv: &[&str],
) -> Result<Output, String> {
    let binary = binary
        .ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?
        .canonicalize()
        .map_err(err)?;
    if binary.file_stem().and_then(|stem| stem.to_str()) != Some("fdcare") {
        return Err("refusing to invoke a binary other than fdcare".into());
    }
    let dir = root.join(DIR);
    let mut command = Command::new(binary);
    command
        .env_clear()
        .current_dir(root)
        .args(argv)
        .env("FDCARE_WORLD", WORLD)
        .env("FDCARE_WORLD_CATALOG", dir.join("worlds.toml"))
        .env("FDCARE_TRACE_LOG", dir.join("fdcare-trace.jsonl"))
        .envs([crate::e2e::run::TRACE_KEY])
        .env("SOURCE_DATE_EPOCH", "1796601600");
    if !argv.contains(&"--json") {
        command.arg("--json");
    }
    if let Some(name) = registries {
        command.env("FDCARE_REGISTRIES_DIR", dir.join(name));
    }
    let out = command.output().map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

struct Walk {
    ids: Vec<String>,
    pages: usize,
    first_cursor: Option<String>,
    /// The first page as printed.
    first_page: String,
}

/// Follow the continuation command the binary prints until it offers none.
fn walk(
    root: &Path,
    binary: Option<&Path>,
    registries: Option<&str>,
    repo: &str,
) -> Result<Walk, String> {
    let mut argv = ["--repo", repo, "--limit", "9"].map(str::to_owned).to_vec();
    let mut out = Walk {
        ids: Vec::new(),
        pages: 0,
        first_cursor: None,
        first_page: String::new(),
    };
    while out.pages < 100 {
        let mut call = vec!["ask", "list"];
        call.extend(argv.iter().map(String::as_str));
        let (exit, stdout, _) = fdcare(root, binary, registries, &call)?;
        out.pages += 1;
        if exit != 0 {
            return Err(format!(
                "page {} left with exit {exit}: {stdout}",
                out.pages
            ));
        }
        if out.pages == 1 {
            out.first_page.clone_from(&stdout);
        }
        let envelope = parse_json(stdout.trim()).map_err(err)?;
        for row in at(&envelope, &["data", "ask", "asks"])
            .and_then(JsonValue::as_array)
            .ok_or("the envelope has no ask rows")?
        {
            out.ids.push(text(row, &["id"])?);
        }
        let Some(cursor) = at(&envelope, &["page", "next_cursor"]).and_then(JsonValue::as_str)
        else {
            return Ok(out);
        };
        out.first_cursor.get_or_insert_with(|| cursor.to_owned());
        argv = at(&envelope, &["next_actions"])
            .and_then(JsonValue::as_array)
            .into_iter()
            .flatten()
            .filter_map(|action| at(action, &["command", "argv"]).and_then(JsonValue::as_array))
            .map(|argv| {
                argv.iter()
                    .filter_map(JsonValue::as_str)
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .find(|argv| argv.iter().any(|arg| arg == cursor))
            .ok_or("a truncated page prints no continuation command")?;
    }
    Err("the ask list never ended".into())
}

fn ask_repo(
    root: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
    repo: &str,
) -> Result<Output, String> {
    let want = of_repo(&scan(&registry(repo_root, ASKS)?)?, repo);
    let got = walk(root, binary, None, repo)?;
    let same = got.ids == want;
    let ok = same && got.pages > 1;
    Ok((
        i32::from(!ok) * 8,
        format!(
            "{{\"ok\":{ok},\"repo\":\"{repo}\",\"registered\":{},\"listed\":{},\"pages\":{},\"same_ids_in_order\":{same},\"inputs_digest\":\"{}\"}}\n",
            want.len(),
            got.ids.len(),
            got.pages,
            inputs_digest(binary, &got.first_page, repo_root)?
        ),
        String::new(),
    ))
}

/// The registered asks of other upstreams appear in neither list, and nothing is lost between them.
fn ask_others(root: &Path, repo_root: &Path, binary: Option<&Path>) -> Result<Output, String> {
    let asks = scan(&registry(repo_root, ASKS)?)?;
    let one = walk(root, binary, None, "frankensim")?.ids;
    let two = walk(root, binary, None, "franken_accounting")?.ids;
    let listed: BTreeSet<&String> = one.iter().chain(&two).collect();
    let others: Vec<&String> = asks
        .iter()
        .filter(|(_, repo)| !["frankensim", "franken_accounting"].contains(&repo.as_str()))
        .map(|(id, _)| id)
        .collect();
    let disjoint = listed.len() == one.len() + two.len();
    let absent = !others.is_empty() && others.iter().all(|id| !listed.contains(id));
    let complete = listed.len() + others.len() == asks.len();
    let ok = disjoint && absent && complete;
    Ok((
        i32::from(!ok) * 8,
        format!(
            "{{\"ok\":{ok},\"disjoint\":{disjoint},\"other_upstreams\":{},\"other_upstreams_absent\":{absent},\"every_ask_accounted_for\":{complete}}}\n",
            others.len()
        ),
        String::new(),
    ))
}

fn ask_later(root: &Path, repo_root: &Path, binary: Option<&Path>) -> Result<Output, String> {
    let now = scan(&registry(repo_root, ASKS)?)?;
    let later = root.join(DIR).join("later").join(ASKS);
    let later = scan(&fs::read_to_string(later).map_err(err)?)?;
    let mut added = Vec::new();
    for repo in ["frankensim", "franken_accounting"] {
        let got = walk(root, binary, Some("later"), repo)?.ids;
        if got != of_repo(&later, repo) {
            return Err(format!("the later {repo} list differs from its registry"));
        }
        added.extend(got.into_iter().filter(|id| !now.contains_key(id)));
    }
    Ok((
        0,
        format!("{{\"ok\":true,\"added\":[\"{}\"]}}\n", added.join("\",\"")),
        String::new(),
    ))
}

/// The form both routes share: counters as decimal strings, nested tables kept, and each route's
/// own labels left out.
fn counters(value: &JsonValue) -> JsonValue {
    match value {
        JsonValue::Int(number) => JsonValue::str(number.to_string()),
        JsonValue::Object(map) => JsonValue::Object(
            map.iter()
                .filter(|(key, _)| {
                    !["command", "record", "gate", "log", "arm"].contains(&key.as_str())
                })
                .map(|(key, value)| (key.clone(), counters(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn cli_arms(stdout: &str) -> Result<Vec<JsonValue>, String> {
    let envelope = parse_json(stdout.trim()).map_err(err)?;
    Ok(at(&envelope, &["data", "firewall", "arms"])
        .and_then(JsonValue::as_array)
        .ok_or("the envelope has no arms")?
        .to_vec())
}

/// The full CLI run beside the builder's own run of each arm.
fn firewall_full(root: &Path, repo_root: &Path, binary: Option<&Path>) -> Result<Output, String> {
    let out = fdcare(
        root,
        binary,
        None,
        &[
            "data",
            "verify-firewall",
            "--matrix",
            "full",
            "--out",
            "cli-reads/full.jsonl",
        ],
    )?;
    if out.0 != 0 {
        return Ok(out);
    }
    let shown = cli_arms(&out.1)?;
    let mut same = shown.len() == ARMS.len();
    let mut denominators = Vec::new();
    for ((selection, _), cli) in ARMS.iter().zip(&shown) {
        let (exit, stdout, stderr) = crate::firewall::execute_verify_firewall_in_world(
            &["--matrix".to_owned(), (*selection).to_owned()],
            repo_root,
            Some(root),
        );
        if exit != 0 {
            return Err(format!(
                "the builder's {selection} left with exit {exit}: {stderr}"
            ));
        }
        let builder = counters(&parse_json(stdout.trim()).map_err(err)?);
        let cli = counters(cli);
        same &= builder == cli;
        let key = match *selection {
            "arm-a" | "arm-b" => "cells",
            "arm-c" => "mutants",
            _ => "fixtures",
        };
        denominators.push(format!("\"{selection}\":\"{}\"", text(&cli, &[key])?));
    }
    Ok((
        i32::from(!same) * 8,
        format!(
            "{{\"ok\":{same},\"same_as_builder\":{same},{},\"inputs_digest\":\"{}\"}}\n",
            denominators.join(","),
            inputs_digest(binary, &out.1, repo_root)?
        ),
        String::new(),
    ))
}

/// Four single-arm calls add up to the full run and none of them claims full coverage.
fn firewall_arms(root: &Path, repo_root: &Path, binary: Option<&Path>) -> Result<Output, String> {
    let call = |selection: &str| {
        fdcare(
            root,
            binary,
            None,
            &["data", "verify-firewall", "--matrix", selection],
        )
    };
    let full = call("full")?.1;
    let whole = parse_json(full.trim()).map_err(err)?;
    let total = text(&whole, &["data", "firewall", "checks"])?;
    let mut arms = Vec::new();
    let mut sum = 0_u64;
    let mut partial_claims_full = false;
    for (selection, _) in ARMS {
        let (exit, stdout, _) = call(selection)?;
        if exit != 0 {
            return Err(format!("{selection} left with exit {exit}"));
        }
        let envelope = parse_json(stdout.trim()).map_err(err)?;
        arms.extend(cli_arms(&stdout)?);
        sum += text(&envelope, &["data", "firewall", "checks"])?
            .parse::<u64>()
            .map_err(err)?;
        partial_claims_full |= at(&envelope, &["data", "firewall", "full_matrix_passed"])
            != Some(&JsonValue::Bool(false));
    }
    let ok = arms == cli_arms(&full)? && sum.to_string() == total && !partial_claims_full;
    Ok((
        i32::from(!ok) * 8,
        format!(
            "{{\"ok\":{ok},\"checks\":\"{total}\",\"sum_of_arms\":\"{sum}\",\"partial_claims_full\":{partial_claims_full},\"inputs_digest\":\"{}\"}}\n",
            inputs_digest(binary, &full, repo_root)?
        ),
        String::new(),
    ))
}

/// Check rows per arm in the detailed file, and every payload of the policy searched for in it.
fn firewall_diagnostic(root: &Path, repo_root: &Path) -> Result<Output, String> {
    let raw = fs::read_to_string(root.join(DIR).join("full.jsonl")).map_err(err)?;
    let mut per_arm = BTreeMap::new();
    let mut distinct = BTreeSet::new();
    for line in raw.lines() {
        let row = parse_json(line).map_err(err)?;
        if at(&row, &["record"]).and_then(JsonValue::as_str) != Some("check") {
            continue;
        }
        let arm = text(&row, &["arm"])?;
        text(&row, &["outcome"])?;
        *per_arm.entry(arm.clone()).or_insert(0_usize) += 1;
        distinct.insert((arm, text(&row, &["id"])?));
    }
    let matrix = parse_toml(&registry(repo_root, MATRIX)?).map_err(err)?;
    let payloads: Vec<&str> = matrix
        .get("positive_control")
        .and_then(TomlValue::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| match value {
            TomlValue::Table(table) => table.get("synthetic_payload").and_then(TomlValue::as_str),
            _ => None,
        })
        .collect();
    // A payload is JSON itself, so a row that repeats one has its quotes escaped.
    let found = payloads
        .iter()
        .filter(|payload| {
            let quoted = JsonValue::str(**payload).to_canonical_json();
            raw.contains(**payload) || raw.contains(quoted.trim_matches('"'))
        })
        .count();
    let rows: usize = per_arm.values().sum();
    let ok = !payloads.is_empty() && found == 0 && distinct.len() == rows;
    let count = |arm: &str| per_arm.get(arm).copied().unwrap_or(0);
    Ok((
        i32::from(!ok) * 8,
        format!(
            "{{\"ok\":{ok},\"arm_a\":{},\"arm_b\":{},\"arm_c\":{},\"arm_d\":{},\"distinct\":{},\"payloads_searched\":{},\"payloads_found\":{found}}}\n",
            count("A"),
            count("B"),
            count("C"),
            count("D"),
            distinct.len(),
            payloads.len()
        ),
        String::new(),
    ))
}

/// A planted policy must fail the full run and leave a complete diagnostic behind.
fn broken_policy(root: &Path, binary: Option<&Path>, folder: &str) -> Result<Output, String> {
    let file = format!("{DIR}/{folder}.jsonl");
    let out = fdcare(
        root,
        binary,
        Some(folder),
        &[
            "data",
            "verify-firewall",
            "--matrix",
            "full",
            "--out",
            &file,
        ],
    )?;
    let raw = fs::read_to_string(root.join(&file)).map_err(err)?;
    let checks = raw
        .lines()
        .filter(|line| line.contains("\"record\":\"check\""))
        .count();
    if checks != 664 {
        return Err(format!("the failed run recorded {checks} of 664 checks"));
    }
    Ok(out)
}

fn run(
    phase: &str,
    root: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
) -> Result<Output, String> {
    let dir = root.join(DIR);
    let ask = |registries: Option<&str>, argv: &[&str]| {
        fdcare(
            root,
            binary,
            registries,
            &[&["ask", "list"][..], argv].concat(),
        )
    };
    let full_to = |file: &str| {
        let argv = ["data", "verify-firewall", "--matrix", "full", "--out", file];
        fdcare(root, binary, None, &argv)
    };
    match phase {
        "seed" => seed(&dir, repo_root).map(|out| (0, out, String::new())),
        "ask-frankensim" => ask_repo(root, repo_root, binary, "frankensim"),
        "ask-accounting" => ask_repo(root, repo_root, binary, "franken_accounting"),
        "ask-others" => ask_others(root, repo_root, binary),
        "ask-later" => ask_later(root, repo_root, binary),
        "neg-ask-stale" => {
            let cursor = walk(root, binary, None, "frankensim")?
                .first_cursor
                .ok_or("the first page is not truncated")?;
            let argv = ["--repo", "frankensim", "--limit", "9", "--cursor", &cursor];
            ask(Some("later"), &argv)
        }
        "neg-ask-forged" => ask(Some("forged"), &["--repo", "frankensim"]),
        "neg-ask-repo" => ask(None, &["--repo", "frankensimm"]),
        "neg-ask-real" => ask(None, &["--repo", "frankensim", "--world", "real:closed"]),
        "firewall-full" => firewall_full(root, repo_root, binary),
        "firewall-arms" => firewall_arms(root, repo_root, binary),
        "firewall-diagnostic" => firewall_diagnostic(root, repo_root),
        "neg-false-allow" => broken_policy(root, binary, "false-allow"),
        "neg-false-denial" => broken_policy(root, binary, "false-denial"),
        "neg-out-parent" => {
            let out = full_to("cli-reads/absent/x.jsonl")?;
            if dir.join("absent").exists() {
                return Err("a refused run created its output folder".into());
            }
            Ok(out)
        }
        "neg-out-exists" => {
            let before = fs::read(dir.join("full.jsonl")).map_err(err)?;
            let out = full_to("cli-reads/full.jsonl")?;
            if fs::read(dir.join("full.jsonl")).map_err(err)? != before {
                return Err("a refused run replaced an existing file".into());
            }
            Ok(out)
        }
        "unchanged" => {
            let same = fs::read_to_string(dir.join("registries-digest.txt")).map_err(err)?
                == registries_digest(repo_root)?;
            Ok((
                i32::from(!same) * 8,
                format!("{{\"ok\":{same},\"registries_unchanged\":{same}}}\n"),
                String::new(),
            ))
        }
        _ => Ok((2, String::new(), USAGE.to_owned())),
    }
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Output {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root, fdcare_bin))
        .unwrap_or_else(|e| (5, String::new(), format!("command fixture failed: {e}\n")))
}

/// CLI entry point for `xtask cli-reads-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let var = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let world_dir = var("FDCARE_WORLD_DIR")
        .unwrap_or_else(|| repo_root.join("target/test-logs/cli-reads-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("command fixture sandbox: {e}\n"));
    }
    execute_in_sandbox(args, &world_dir, repo_root, var("FDCARE_BIN").as_deref())
}

fn step(phase: &str, expect: Expect, paths: &[(&str, JsonValue)]) -> Step {
    let expect = paths
        .iter()
        .try_fold(expect, |expect, (path, value)| {
            expect.with_json_path(path, value.clone())
        })
        .expect("command scenario expectation");
    Step::new(
        phase,
        vec!["xtask".into(), "cli-reads-fixture".into(), phase.into()],
        expect,
    )
}

fn refuse(phase: &str, exit: i32, code: u16, paths: &[(&str, JsonValue)]) -> Step {
    let mut all = vec![("/status", JsonValue::str("refused"))];
    all.extend(paths.iter().cloned());
    step(
        phase,
        Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code)),
        &all,
    )
}

/// `e2e:m0-ask-list`.
#[must_use]
pub fn ask_script() -> Script {
    let yes = || JsonValue::Bool(true);
    let s = |value: &str| JsonValue::str(value);
    let retry = [
        ("/refusal/fix_cmd/verb", s("ask list")),
        ("/refusal/fix_cmd/argv/1", s("frankensim")),
    ];
    let listed = [("/ok", yes()), ("/same_ids_in_order", yes())];
    Script {
        name: "m0-ask-list".to_owned(),
        description: "BD-060: `ask list` pages return exactly the registered requests of each sibling repository, in order, and none of another upstream; a later registry adds its rows and refuses the older cursor; a forged registry, an unknown repository and a Real world refuse".to_owned(),
        world_id: "sim-m0-ask-list-001".to_owned(),
        seed: 1101,
        steps: vec![
            step("seed", Expect::ok(), &[("/ok", yes()), ("/provenance", s("Sim"))]),
            step("ask-frankensim", Expect::ok(), &listed).with_provenance(),
            step("ask-accounting", Expect::ok(), &listed).with_provenance(),
            step(
                "ask-others",
                Expect::ok(),
                &[
                    ("/disjoint", yes()),
                    ("/other_upstreams_absent", yes()),
                    ("/every_ask_accounted_for", yes()),
                ],
            ),
            step(
                "ask-later",
                Expect::ok(),
                &[("/added/0", s("UA-FSIM-00")), ("/added/1", s("UA-FACC-ZZ"))],
            ),
            refuse("neg-ask-stale", 2, 346, &retry),
            refuse("neg-ask-repo", 2, 346, &retry),
            refuse("neg-ask-forged", 8, 235, &[("/refusal/fix_cmd/verb", s("why"))]),
            refuse("neg-ask-real", 7, 325, &[]),
            step("unchanged", Expect::ok(), &[("/registries_unchanged", yes())]),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// `e2e:m0-firewall-cli`.
#[must_use]
pub fn firewall_script() -> Script {
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    let int = |value: i128| JsonValue::Int(value);
    let s = |value: &str| JsonValue::str(value);
    let failed = [
        ("/data/firewall/selected_checks_passed", no()),
        ("/data/firewall/full_matrix_passed", no()),
        ("/data/firewall/checks", s("664")),
        ("/data/firewall/diagnostic_written", yes()),
    ];
    Script {
        name: "m0-firewall-cli".to_owned(),
        description: "GATE-DATA-01 through `fdcare data verify-firewall`: the full run equals the builder's four arms (224 lane cells, 384 terms cases, 47 drop-one mutants, 9 lineage cases) and the sum of its single-arm calls; a planted false allow and a planted false denial both fail; no policy payload reaches the diagnostic".to_owned(),
        world_id: "sim-m0-firewall-cli-001".to_owned(),
        seed: 1102,
        steps: vec![
            step("seed", Expect::ok(), &[("/ok", yes()), ("/provenance", s("Sim"))]),
            step(
                "firewall-full",
                Expect::ok(),
                &[
                    ("/same_as_builder", yes()),
                    ("/arm-a", s("224")),
                    ("/arm-b", s("384")),
                    ("/arm-c", s("47")),
                    ("/arm-d", s("9")),
                ],
            )
            .with_provenance(),
            step(
                "firewall-arms",
                Expect::ok(),
                &[
                    ("/checks", s("664")),
                    ("/sum_of_arms", s("664")),
                    ("/partial_claims_full", no()),
                ],
            )
            .with_provenance(),
            step(
                "firewall-diagnostic",
                Expect::ok(),
                &[
                    ("/arm_a", int(224)),
                    ("/arm_b", int(384)),
                    ("/arm_c", int(47)),
                    ("/arm_d", int(9)),
                    ("/payloads_found", int(0)),
                ],
            ),
            refuse("neg-false-allow", 7, 259, &failed),
            refuse("neg-false-denial", 8, 236, &failed),
            refuse("neg-out-parent", 8, 526, &[]),
            refuse("neg-out-exists", 2, 346, &[]),
            step("unchanged", Expect::ok(), &[("/registries_unchanged", yes())]),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    #[test]
    fn the_scan_reads_every_registered_ask_once() {
        let raw = registry(&repo(), ASKS).unwrap();
        let asks = scan(&raw).unwrap();
        assert_eq!(asks.len(), raw.matches("[[ask]]").count());
        assert!(!of_repo(&asks, "frankensim").is_empty());
        let first = raw.split("[[ask]]").nth(1).unwrap();
        assert!(scan(&format!("{raw}\n[[ask]]{first}")).is_err());
    }

    #[test]
    fn counters_ignore_labels_and_keep_every_number() {
        let read = |raw: &str| counters(&parse_json(raw).unwrap());
        let builder = read(
            "{\"command\":\"x\",\"arm\":\"A\",\"cells\":3,\"by_code\":{\"259\":2},\"passed\":true,\"log\":\"p\"}",
        );
        assert_eq!(
            builder,
            read("{\"arm\":\"A\",\"cells\":\"3\",\"by_code\":{\"259\":\"2\"},\"passed\":true}")
        );
        assert_ne!(
            builder,
            read("{\"arm\":\"A\",\"cells\":\"3\",\"by_code\":{\"259\":\"1\"},\"passed\":true}")
        );
    }

    /// The CLI shows the core report's own summary line, the builder prints the same counts.
    #[test]
    fn both_routes_of_a_real_summary_agree() {
        let summary = fdcare_core::rights::label_classes::ArmBSummary {
            cells: 3,
            allowed_by_class: vec![("obituary", 2)],
            by_code: BTreeMap::from([(259, 1)]),
            ..Default::default()
        };
        let mut builder = String::from(
            "{\"command\":\"verify-firewall\",\"gate\":\"GATE-DATA-01\",\"arm\":\"B\"",
        );
        summary.push_fields(&mut builder);
        builder.push_str(",\"log\":\"firewall-arm-b.jsonl\"}");
        let read = |raw: &str| counters(&parse_json(raw).unwrap());
        assert_eq!(read(&summary.to_json_line()), read(&builder));
    }

    #[test]
    fn a_seeded_sandbox_differs_from_the_repository_only_where_planted() {
        let dir = repo()
            .join("target/test-tmp/cli-reads")
            .join(std::process::id().to_string());
        seed(&dir, &repo()).unwrap();
        for (folder, name, same) in [
            ("false-allow", MATRIX, true),
            ("false-allow", TARGETS, false),
            ("false-denial", MATRIX, false),
            ("false-denial", TARGETS, true),
        ] {
            let planted = fs::read_to_string(dir.join(folder).join(name)).unwrap();
            let live = registry(&repo(), name).unwrap();
            let digest = |raw: &str| canonical_digest(&parse_toml(raw).unwrap());
            assert_eq!(digest(&planted) == digest(&live), same, "{folder}/{name}");
        }
    }

    /// The digest a step logs names the program that answered and the registries on both sides.
    #[test]
    fn the_inputs_digest_follows_the_program_and_the_anchored_registry() {
        let dir = repo()
            .join("target/test-tmp/cli-reads-inputs")
            .join(std::process::id().to_string());
        fs::create_dir_all(&dir).unwrap();
        let program = dir.join("fdcare");
        fs::write(&program, b"one build").unwrap();
        let page = |digest: &str| {
            format!(
                "{{\"anchor\":{{\"heads\":[{{\"cell\":\"CELL-REG\",\"seq\":1,\"digest\":\"{digest}\"}}]}}}}\n"
            )
        };
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let digest = |stdout: &str| inputs_digest(Some(program.as_path()), stdout, &repo());
        let first = digest(&page(&a)).unwrap();
        assert!(crate::e2e::log::is_hex64(&first));
        assert_eq!(digest(&page(&a)).unwrap(), first);
        assert_ne!(digest(&page(&b)).unwrap(), first);
        fs::write(&program, b"another build").unwrap();
        assert_ne!(digest(&page(&a)).unwrap(), first);
        assert!(digest("{\"anchor\":{\"heads\":[]}}").is_err());
        assert!(digest("{\"data\":{}}").is_err());
        assert!(inputs_digest(None, &page(&a), &repo()).is_err());
    }

    /// The steps that compare `fdcare` with the registries record that build and those inputs.
    #[test]
    fn the_comparing_steps_record_their_build_and_inputs() {
        let recorded = |script: Script| {
            script
                .steps
                .iter()
                .filter(|step| step.provenance)
                .map(|step| step.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(recorded(ask_script()), ["ask-frankensim", "ask-accounting"]);
        assert_eq!(
            recorded(firewall_script()),
            ["firewall-full", "firewall-arms"]
        );
    }
}
