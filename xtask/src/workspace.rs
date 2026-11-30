//! Workspace scope, layer, contract, dependency, Cx, toolchain, and `GATE-TOOLCHAIN-01` checks
//! (plan §29.4–§29.9, §30.4–§30.9, §34.3; BD-002).
//!
//! All checks operate on an explicit `repo_root: &Path`, allowing both CLI invocation against the
//! real repository and deterministic planted-negative unit tests against isolated temporary copies.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::toml_lite::{self, Document, Value};

/// FD-RUST-00 pinned toolchain channel (plan §29.5).
pub const PINNED_TOOLCHAIN_CHANNEL: &str = "nightly-2026-08-31";

/// Stable toolchain channel used for the S0 `fdcare-core` check (`GATE-TOOLCHAIN-01`).
pub const STABLE_S0_TOOLCHAIN: &str = "1.100";

/// Exact M0 main-closure crates (plan §30.4, §39.2; 10 of <= 12).
pub const M0_MAIN_CRATES: &[&str] = &[
    "xtask",
    "fdcare-core",
    "fdcare-claim",
    "fdcare-ledger",
    "fdcare-runtime",
    "fdcare-law",
    "fdcare-world",
    "fdcare-gym",
    "fdcare-sealer",
    "fdcare-cli",
];

/// Exact M0 ingest-closure crates (plan §29.4, §30.6).
pub const M0_INGEST_CRATES: &[&str] = &["fdcare-ingest"];

/// The nine `CONTRACT.md` headings required by §30.6 (`GATE-CONTRACT-01`).
/// Each tuple is `(normalized_match_key, canonical_display_heading)`.
pub const REQUIRED_CONTRACT_HEADINGS: &[(&str, &str)] = &[
    (
        "purpose layer closure and unlock",
        "Purpose, Layer, Closure and Unlock",
    ),
    ("owns and does not own", "Owns and Does Not Own"),
    (
        "public types and formats with versions and determinism class",
        "Public Types and Formats with Versions and Determinism Class",
    ),
    ("invariants and guards", "Invariants and Guards"),
    ("refusals with exit and fix", "Refusals with Exit and Fix"),
    ("no claims", "No-Claims"),
    ("stack rows and lifts", "Stack Rows and Lifts"),
    ("verbs and gates", "Verbs and Gates"),
    (
        "split or retirement condition",
        "Split or Retirement Condition",
    ),
];

/// Required banned crate names that must be declared in `deny.toml` for main (§29.4).
pub const REQUIRED_DENY_BANS: &[&str] = &[
    "tokio",
    "rusqlite",
    "ort",
    "arrow",
    "parquet",
    "pyo3",
    "openssl-sys",
    "aws-lc-sys",
    "fsqlite",
    "fastmcp",
    "frankensearch",
    "frankensim",
    "franken-accounting",
];

/// Exact crate names unconditionally banned in the main closure (§29.4).
const ALWAYS_BANNED_MAIN_EXACT: &[&str] = &[
    "tokio",
    "rusqlite",
    "libsqlite3-sys",
    "ort",
    "ort-sys",
    "arrow",
    "parquet",
    "pyo3",
    "openssl",
    "openssl-sys",
    "aws-lc-sys",
    "aws-lc-rs",
    "fsqlite",
    "fastmcp",
    "frankensearch",
    "frankensim",
    "franken-accounting",
    "franken_accounting",
    "fa",
    "franken-kernel",
    "franken_kernel",
    "franken-evidence",
    "franken_evidence",
    "franken-mining",
    "franken_mining",
    "franken-markdown",
    "franken_markdown",
];

/// Prefixes unconditionally banned in the main closure (§29.4).
const ALWAYS_BANNED_MAIN_PREFIXES: &[&str] = &[
    "arrow-",
    "pyo3-",
    "fsqlite-",
    "fastmcp-",
    "frankensearch-",
    "fs-",
    "fa-",
];

/// Rider-licensed crate families that may only enter when explicitly admitted by
/// `franken-stack.lock` and confined to their permitted crate/closure (§29.5, BD-002).
const RIDER_CRATE_EXACT: &[&str] = &[
    "asupersync",
    "fsqlite",
    "fastmcp",
    "fastmcp-rust",
    "frankenscipy",
    "frankensim",
    "franken-accounting",
    "franken_accounting",
    "franken-mining",
    "franken_mining",
];

const RIDER_CRATE_PREFIXES: &[&str] = &["asupersync-", "fsqlite-", "fastmcp-", "fsci-", "fs-"];

/// Typed refusal failure matching the plan refusal catalogue (§29.8, §30.8, App. I).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckFailure {
    pub code: &'static str,
    pub name: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub detail: String,
}

impl CheckFailure {
    pub fn cx_outside_runtime(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-511",
            name: "CxOutsideRuntime",
            exit_code: 8,
            fix: "take KernelCtl",
            detail: detail.into(),
        }
    }

    pub fn banned_dependency(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-512",
            name: "BannedDependency",
            exit_code: 8,
            fix: "its airlock row",
            detail: detail.into(),
        }
    }

    pub fn stack_lock_drift(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-513",
            name: "StackLockDrift",
            exit_code: 6,
            fix: "xtask stack drift",
            detail: detail.into(),
        }
    }

    pub fn not_on_allowlist(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-524",
            name: "NotOnAllowlist",
            exit_code: 8,
            fix: "wait, or draft an amendment",
            detail: detail.into(),
        }
    }

    pub fn layer_back_edge(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-525",
            name: "LayerBackEdge",
            exit_code: 8,
            fix: "move the type down",
            detail: detail.into(),
        }
    }

    pub fn contract_incomplete(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-526",
            name: "ContractIncomplete",
            exit_code: 8,
            fix: "the named heading",
            detail: detail.into(),
        }
    }
}

impl fmt::Display for CheckFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} ({}, exit {}): {} [fix: {}]",
            self.code, self.name, self.exit_code, self.detail, self.fix
        )
    }
}

/// Summary of `check_allowlist`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowlistReport {
    pub active_milestone: String,
    pub max_main_crates: usize,
    pub main_crates: Vec<String>,
    pub ingest_crates: Vec<String>,
    pub bins: Vec<(String, String)>,
}

/// Summary of `check_contracts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractReport {
    pub checked_crates: Vec<String>,
}

/// Summary of `check_layers`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerReport {
    pub checked_crates: usize,
    pub core_dependency_count: usize,
    pub checked_edges: usize,
}

/// Summary of `check_deps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepsReport {
    pub checked_manifests: usize,
    pub deny_bans_verified: usize,
}

/// Summary of `check_cx`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CxReport {
    pub checked_files: usize,
}

/// Summary of `check_toolchain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainReport {
    pub root_channel: String,
    pub ingest_channel: String,
}

/// Aggregate workspace report across all BD-002 checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSummary {
    pub allowlist: AllowlistReport,
    pub contracts: ContractReport,
    pub layers: LayerReport,
    pub deps: DepsReport,
    pub cx: CxReport,
    pub toolchain: ToolchainReport,
}

/// Layer classification per plan §30.5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    S0,
    K(u8),
    S1,
    E,
    U,
    BSealer,
    BAuthd,
    T,
    Ingest,
}

fn crate_layer(crate_name: &str) -> Option<Layer> {
    match crate_name {
        "fdcare-core" => Some(Layer::S0),
        "fdcare-claim" => Some(Layer::K(0)),
        "fdcare-law" => Some(Layer::K(1)),
        "fdcare-world" => Some(Layer::K(2)),
        "fdcare-gym" | "fdcare-acct" => Some(Layer::K(3)),
        "fdcare-ledger" => Some(Layer::S1),
        "fdcare-runtime" | "fdcare-bridge" => Some(Layer::E),
        "fdcare-cli" => Some(Layer::U),
        "fdcare-sealer" => Some(Layer::BSealer),
        "fdcare-authd" => Some(Layer::BAuthd),
        "xtask" => Some(Layer::T),
        "fdcare-ingest" => Some(Layer::Ingest),
        _ => None,
    }
}

fn layer_edge_allowed(from_crate: &str, to_crate: &str) -> bool {
    if from_crate == to_crate {
        return true;
    }
    let (Some(from), Some(to)) = (crate_layer(from_crate), crate_layer(to_crate)) else {
        return false;
    };
    // Nothing in production depends on layer B or layer T.
    if matches!(to, Layer::BSealer | Layer::BAuthd | Layer::T) && !matches!(from, Layer::T) {
        return false;
    }
    match from {
        Layer::S0 => false,
        Layer::K(rank) => match to {
            Layer::S0 => true,
            Layer::K(to_rank) => to_rank < rank,
            _ => false,
        },
        Layer::S1 => matches!(to, Layer::S0 | Layer::K(_)),
        Layer::E => match to {
            Layer::S0 | Layer::K(_) | Layer::S1 => true,
            Layer::E => from_crate == "fdcare-runtime" && to_crate == "fdcare-bridge",
            _ => false,
        },
        Layer::U => matches!(to, Layer::S0 | Layer::K(_) | Layer::S1 | Layer::E),
        Layer::BSealer => matches!(to, Layer::S0 | Layer::K(_)),
        Layer::BAuthd => matches!(to, Layer::S0 | Layer::K(_) | Layer::E),
        Layer::T => true,
        Layer::Ingest => matches!(to, Layer::S0),
    }
}

#[derive(Debug, Clone)]
struct DiscoveredCrate {
    name: String,
    closure: &'static str,
    dir: PathBuf,
    doc: Document,
}

fn read_toml(path: &Path, on_error: fn(String) -> CheckFailure) -> Result<Document, CheckFailure> {
    let raw = fs::read_to_string(path)
        .map_err(|e| on_error(format!("failed to read {}: {e}", path.display())))?;
    toml_lite::parse(&raw).map_err(|e| on_error(format!("failed to parse {}: {e}", path.display())))
}

fn string_list(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn discover_crates(
    repo_root: &Path,
) -> Result<(Document, Vec<DiscoveredCrate>), Vec<CheckFailure>> {
    let mut failures = Vec::new();
    let root_manifest_path = repo_root.join("Cargo.toml");
    let root_doc = match read_toml(&root_manifest_path, CheckFailure::not_on_allowlist) {
        Ok(doc) => doc,
        Err(f) => return Err(vec![f]),
    };

    let members = string_list(root_doc.get_path(&["workspace", "members"]));
    if members.is_empty() {
        failures.push(CheckFailure::not_on_allowlist(
            "root Cargo.toml has empty or missing [workspace] members",
        ));
    }

    let mut crates = Vec::new();
    for member in members {
        let member_rel = Path::new(&member);
        if member_rel.is_absolute()
            || member_rel
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "workspace member path '{member}' must stay within repository root"
            )));
            continue;
        }
        let dir = repo_root.join(member_rel);
        let manifest_path = dir.join("Cargo.toml");
        match read_toml(&manifest_path, CheckFailure::not_on_allowlist) {
            Ok(doc) => {
                let name = doc
                    .get_path(&["package", "name"])
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                if name.is_empty() {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "{} missing [package] name",
                        manifest_path.display()
                    )));
                    continue;
                }
                crates.push(DiscoveredCrate {
                    name,
                    closure: "main",
                    dir,
                    doc,
                });
            }
            Err(f) => failures.push(f),
        }
    }

    let ingest_dir = repo_root.join("closures").join("ingest");
    let ingest_manifest = ingest_dir.join("Cargo.toml");
    match read_toml(&ingest_manifest, CheckFailure::not_on_allowlist) {
        Ok(doc) => {
            if doc.get("workspace").is_none() {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "{} must declare its own [workspace] table (separate ingest closure)",
                    ingest_manifest.display()
                )));
            }
            let name = doc
                .get_path(&["package", "name"])
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            if name.is_empty() {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "{} missing [package] name",
                    ingest_manifest.display()
                )));
            } else {
                crates.push(DiscoveredCrate {
                    name,
                    closure: "ingest",
                    dir: ingest_dir,
                    doc,
                });
            }
        }
        Err(f) => failures.push(f),
    }

    if failures.is_empty() {
        Ok((root_doc, crates))
    } else {
        Err(failures)
    }
}

fn discover_bins_for_crate(krate: &DiscoveredCrate) -> Vec<(String, String)> {
    let mut bins = Vec::new();
    if let Some(arr) = krate.doc.get("bin").and_then(Value::as_array) {
        for item in arr {
            if let Some(bin_name) = item.get("name").and_then(Value::as_str) {
                bins.push((krate.name.clone(), bin_name.to_owned()));
            }
        }
    }
    let autobins = krate
        .doc
        .get_path(&["package", "autobins"])
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if autobins {
        if bins.is_empty() && krate.dir.join("src").join("main.rs").is_file() {
            bins.push((krate.name.clone(), krate.name.clone()));
        }
        let bin_dir = krate.dir.join("src").join("bin");
        if let Ok(entries) = fs::read_dir(&bin_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("rs")
                    && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                {
                    let pair = (krate.name.clone(), stem.to_owned());
                    if !bins.contains(&pair) {
                        bins.push(pair);
                    }
                }
            }
        }
    }
    bins
}

/// GATE-SCOPE-01 (`xtask check-allowlist`): verify workspace members, `crates/*` directories,
/// excluded ingest closure, binary targets, and `<= 12` main-crate ceiling against
/// `registries/allowlist.toml`.
pub fn check_allowlist(repo_root: &Path) -> Result<AllowlistReport, Vec<CheckFailure>> {
    let allowlist_path = repo_root.join("registries").join("allowlist.toml");
    let allow_doc =
        read_toml(&allowlist_path, CheckFailure::not_on_allowlist).map_err(|f| vec![f])?;

    let mut failures = Vec::new();
    let active_milestone = allow_doc
        .get_path(&["meta", "active_milestone"])
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if active_milestone.is_empty() {
        return Err(vec![CheckFailure::not_on_allowlist(
            "registries/allowlist.toml missing [meta] active_milestone",
        )]);
    }

    let milestones = allow_doc
        .get("milestone")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            vec![CheckFailure::not_on_allowlist(
                "registries/allowlist.toml missing [[milestone]] rows",
            )]
        })?;

    let active_row = milestones
        .iter()
        .find(|row| row.get("milestone").and_then(Value::as_str) == Some(active_milestone.as_str()))
        .ok_or_else(|| {
            vec![CheckFailure::not_on_allowlist(format!(
                "registries/allowlist.toml has no [[milestone]] row for active_milestone '{active_milestone}'"
            ))]
        })?;

    let row_status = active_row
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("");
    if row_status != "active" {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "active milestone '{active_milestone}' row must have status = \"active\", found '{row_status}'"
        )));
    }

    let max_main_crates = active_row
        .get("max_main_crates")
        .and_then(Value::as_int)
        .unwrap_or(12);
    if max_main_crates <= 0
        || ((active_milestone == "M0" || active_milestone == "M1") && max_main_crates > 12)
    {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "active milestone '{active_milestone}' max_main_crates must be in 1..=12, found {max_main_crates}"
        )));
    }
    let max_main = usize::try_from(max_main_crates).unwrap_or(12);

    let allowed_main: BTreeSet<String> = string_list(active_row.get_path(&["crates", "main"]))
        .into_iter()
        .collect();
    let allowed_ingest: BTreeSet<String> = string_list(active_row.get_path(&["crates", "ingest"]))
        .into_iter()
        .collect();

    let mut allowed_bins: BTreeSet<(String, String)> = BTreeSet::new();
    if let Some(bin_rows) = active_row.get("bins").and_then(Value::as_array) {
        for pair in bin_rows {
            if let Some(elems) = pair.as_array()
                && elems.len() == 2
                && let (Some(c), Some(b)) = (elems[0].as_str(), elems[1].as_str())
            {
                allowed_bins.insert((c.to_owned(), b.to_owned()));
            }
        }
    }

    let (root_doc, crates) = discover_crates(repo_root)?;

    // Verify `closures/ingest` is listed in root `[workspace] exclude`.
    let excludes: BTreeSet<String> = string_list(root_doc.get_path(&["workspace", "exclude"]))
        .into_iter()
        .collect();
    if !excludes.contains("closures/ingest") {
        failures.push(CheckFailure::not_on_allowlist(
            "root Cargo.toml [workspace] exclude must list \"closures/ingest\"",
        ));
    }

    let mut actual_main = Vec::new();
    let mut actual_ingest = Vec::new();
    let mut actual_bins = Vec::new();

    for krate in &crates {
        match krate.closure {
            "main" => {
                actual_main.push(krate.name.clone());
                if !allowed_main.contains(&krate.name) {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "main workspace member '{}' is not on active {} allowlist",
                        krate.name, active_milestone
                    )));
                }
            }
            "ingest" => {
                actual_ingest.push(krate.name.clone());
                if !allowed_ingest.contains(&krate.name) {
                    failures.push(CheckFailure::not_on_allowlist(format!(
                        "ingest closure crate '{}' is not on active {} allowlist",
                        krate.name, active_milestone
                    )));
                }
            }
            other => {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "unknown closure '{other}' for crate '{}'",
                    krate.name
                )));
            }
        }
        for bin_pair in discover_bins_for_crate(krate) {
            if !allowed_bins.contains(&bin_pair) {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "binary target '{}' in crate '{}' is not on active {} allowlist",
                    bin_pair.1, bin_pair.0, active_milestone
                )));
            }
            actual_bins.push(bin_pair);
        }
    }

    if actual_main.len() > max_main {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "main workspace has {} crates, exceeding max_main_crates ({max_main})",
            actual_main.len()
        )));
    }

    let actual_main_set: BTreeSet<String> = actual_main.iter().cloned().collect();
    for expected in &allowed_main {
        if !actual_main_set.contains(expected) {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "allowlisted {} main crate '{expected}' is missing from workspace members",
                active_milestone
            )));
        }
    }
    let actual_ingest_set: BTreeSet<String> = actual_ingest.iter().cloned().collect();
    for expected in &allowed_ingest {
        if !actual_ingest_set.contains(expected) {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "allowlisted {} ingest crate '{expected}' is missing from closures/ingest",
                active_milestone
            )));
        }
    }

    // Check `crates/*` directory entries so no off-list crate directory exists on disk.
    let crates_dir = repo_root.join("crates");
    if let Ok(entries) = fs::read_dir(&crates_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir()
                && let Some(dir_name) = path.file_name().and_then(|s| s.to_str())
                && !allowed_main.contains(dir_name)
            {
                failures.push(CheckFailure::not_on_allowlist(format!(
                    "directory crates/{dir_name} is outside active {} allowlist",
                    active_milestone
                )));
            }
        }
    } else {
        failures.push(CheckFailure::not_on_allowlist(format!(
            "crates/ directory missing at {}",
            crates_dir.display()
        )));
    }

    // Verify every active crate has a `[[crate]]` atlas row in allowlist.toml.
    let mut atlas_names = BTreeSet::new();
    if let Some(crate_rows) = allow_doc.get("crate").and_then(Value::as_array) {
        for row in crate_rows {
            if let Some(name) = row.get("name").and_then(Value::as_str) {
                atlas_names.insert(name.to_owned());
            }
        }
    }
    for name in allowed_main.iter().chain(allowed_ingest.iter()) {
        if !atlas_names.contains(name) {
            failures.push(CheckFailure::not_on_allowlist(format!(
                "active crate '{name}' missing [[crate]] atlas row in registries/allowlist.toml"
            )));
        }
    }

    if failures.is_empty() {
        Ok(AllowlistReport {
            active_milestone,
            max_main_crates: max_main,
            main_crates: actual_main,
            ingest_crates: actual_ingest,
            bins: actual_bins,
        })
    } else {
        Err(failures)
    }
}

/// Normalize a Markdown `## ` heading for deterministic matching against §30.6.
pub fn normalize_heading(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_space = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_space = false;
        } else if !prev_space {
            out.push(' ');
            prev_space = true;
        }
    }
    out.trim().to_owned()
}

/// GATE-CONTRACT-01 (`xtask check-contracts`): verify every crate in main + ingest has a
/// `CONTRACT.md` containing all nine §30.6 headings with non-empty bodies.
pub fn check_contracts(repo_root: &Path) -> Result<ContractReport, Vec<CheckFailure>> {
    let (_, crates) = discover_crates(repo_root)?;
    let mut failures = Vec::new();
    let mut checked = Vec::new();

    for krate in &crates {
        let contract_path = krate.dir.join("CONTRACT.md");
        let Ok(content) = fs::read_to_string(&contract_path) else {
            failures.push(CheckFailure::contract_incomplete(format!(
                "crate '{}' missing CONTRACT.md at {}",
                krate.name,
                contract_path.display()
            )));
            continue;
        };

        let mut in_fence = false;
        let mut sections: BTreeMap<String, usize> = BTreeMap::new();
        let mut current_heading: Option<String> = None;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("## ") {
                let norm = normalize_heading(rest);
                if sections.contains_key(&norm) {
                    failures.push(CheckFailure::contract_incomplete(format!(
                        "crate '{}' CONTRACT.md has duplicate heading '## {}'",
                        krate.name, rest
                    )));
                } else {
                    sections.insert(norm.clone(), 0);
                }
                current_heading = Some(norm);
            } else if !trimmed.is_empty()
                && let Some(ref heading) = current_heading
                && let Some(count) = sections.get_mut(heading)
            {
                *count += 1;
            }
        }

        for &(norm_key, display_name) in REQUIRED_CONTRACT_HEADINGS {
            match sections.get(norm_key) {
                None => failures.push(CheckFailure::contract_incomplete(format!(
                    "crate '{}' CONTRACT.md missing required §30.6 heading '{}'",
                    krate.name, display_name
                ))),
                Some(&0) => failures.push(CheckFailure::contract_incomplete(format!(
                    "crate '{}' CONTRACT.md heading '{}' has empty body",
                    krate.name, display_name
                ))),
                Some(_) => {}
            }
        }
        checked.push(krate.name.clone());
    }

    if failures.is_empty() {
        Ok(ContractReport {
            checked_crates: checked,
        })
    } else {
        Err(failures)
    }
}

#[derive(Debug, Clone)]
struct DepEntry {
    alias: String,
    package: String,
    section: String,
}

fn collect_manifest_deps(doc: &Document) -> Vec<DepEntry> {
    let mut deps = Vec::new();
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(table) = doc.get(section).and_then(Value::as_table) {
            extract_deps_from_table(section, table, &mut deps);
        }
    }
    if let Some(table) = doc
        .get_path(&["workspace", "dependencies"])
        .and_then(Value::as_table)
    {
        extract_deps_from_table("workspace.dependencies", table, &mut deps);
    }
    if let Some(targets) = doc.get("target").and_then(Value::as_table) {
        for (cfg, cfg_val) in targets {
            for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                if let Some(table) = cfg_val.get(section).and_then(Value::as_table) {
                    let label = format!("target.{cfg}.{section}");
                    extract_deps_from_table(&label, table, &mut deps);
                }
            }
        }
    }
    deps
}

fn extract_deps_from_table(
    section: &str,
    table: &BTreeMap<String, Value>,
    out: &mut Vec<DepEntry>,
) {
    for (alias, spec) in table {
        let package = spec
            .get("package")
            .and_then(Value::as_str)
            .unwrap_or(alias.as_str())
            .to_owned();
        out.push(DepEntry {
            alias: alias.clone(),
            package,
            section: section.to_owned(),
        });
    }
}

fn is_always_banned_in_main(pkg: &str) -> bool {
    ALWAYS_BANNED_MAIN_EXACT.contains(&pkg)
        || ALWAYS_BANNED_MAIN_PREFIXES
            .iter()
            .any(|prefix| pkg.starts_with(prefix))
}

fn is_always_banned_in_ingest(pkg: &str) -> bool {
    matches!(
        pkg,
        "tokio"
            | "rusqlite"
            | "libsqlite3-sys"
            | "ort"
            | "ort-sys"
            | "pyo3"
            | "openssl"
            | "openssl-sys"
            | "aws-lc-sys"
            | "aws-lc-rs"
            | "fastmcp"
            | "frankensearch"
            | "frankensim"
            | "franken-accounting"
            | "franken_accounting"
            | "fa"
            | "franken-kernel"
            | "franken_kernel"
            | "asupersync"
    ) || pkg.starts_with("pyo3-")
        || pkg.starts_with("fastmcp-")
        || pkg.starts_with("frankensearch-")
        || pkg.starts_with("fs-")
        || pkg.starts_with("fa-")
        || pkg.starts_with("asupersync-")
}

fn is_rider_crate(pkg: &str) -> bool {
    RIDER_CRATE_EXACT.contains(&pkg)
        || RIDER_CRATE_PREFIXES
            .iter()
            .any(|prefix| pkg.starts_with(prefix))
}

/// Parse admitted Consume rows from `franken-stack.lock` if present.
/// At BD-002 `franken-stack.lock` does not exist yet, so zero rider crates are admitted.
fn load_admitted_rider_confinements(repo_root: &Path) -> BTreeMap<String, BTreeSet<String>> {
    let mut admitted: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let lock_path = repo_root.join("franken-stack.lock");
    let Ok(raw) = fs::read_to_string(&lock_path) else {
        return admitted;
    };
    let Ok(doc) = toml_lite::parse(&raw) else {
        return admitted;
    };
    if let Some(rows) = doc.get("row").and_then(Value::as_array) {
        for row in rows {
            let status = row.get("status").and_then(Value::as_str).unwrap_or("");
            if status != "admitted" {
                continue;
            }
            let Some(crate_name) = row.get("crate").and_then(Value::as_str) else {
                continue;
            };
            let Some(confined) = row.get("confined_to").and_then(Value::as_str) else {
                continue;
            };
            admitted
                .entry(crate_name.to_owned())
                .or_default()
                .insert(confined.to_owned());
        }
    }
    admitted
}

/// GATE-SUB-01 / BD-002 (`xtask check-deps`): verify `deny.toml` bans required crates,
/// no `Cargo.toml` names a banned or unadmitted rider crate, and `fdcare-core` has zero deps.
pub fn check_deps(repo_root: &Path) -> Result<DepsReport, Vec<CheckFailure>> {
    let mut failures = Vec::new();
    let deny_path = repo_root.join("deny.toml");
    let mut deny_bans_verified = 0usize;

    match read_toml(&deny_path, CheckFailure::banned_dependency) {
        Ok(deny_doc) => {
            let mut declared_bans = BTreeSet::new();
            if let Some(ban_arr) = deny_doc
                .get_path(&["bans", "deny"])
                .and_then(Value::as_array)
            {
                for entry in ban_arr {
                    if let Some(name) = entry.as_str() {
                        declared_bans.insert(name.to_owned());
                    } else if let Some(name) = entry.get("name").and_then(Value::as_str) {
                        declared_bans.insert(name.to_owned());
                    } else if let Some(crate_spec) = entry.get("crate").and_then(Value::as_str) {
                        let base = crate_spec.split('@').next().unwrap_or(crate_spec);
                        declared_bans.insert(base.to_owned());
                    }
                }
            }
            for &required in REQUIRED_DENY_BANS {
                if declared_bans.contains(required) {
                    deny_bans_verified += 1;
                } else {
                    failures.push(CheckFailure::banned_dependency(format!(
                        "deny.toml [bans] deny missing required §29.4 crate '{required}'"
                    )));
                }
            }
        }
        Err(f) => failures.push(f),
    }

    let (root_doc, crates) = discover_crates(repo_root)?;
    let admitted_riders = load_admitted_rider_confinements(repo_root);
    let mut checked_manifests = 1usize;

    // Check root `[workspace.dependencies]`
    for dep in collect_manifest_deps(&root_doc) {
        if is_always_banned_in_main(&dep.package) {
            failures.push(CheckFailure::banned_dependency(format!(
                "root Cargo.toml [{}] names banned crate '{}' (alias '{}')",
                dep.section, dep.package, dep.alias
            )));
        } else if is_rider_crate(&dep.package) && !admitted_riders.contains_key(&dep.package) {
            failures.push(CheckFailure::banned_dependency(format!(
                "root Cargo.toml [{}] names unadmitted rider crate '{}'",
                dep.section, dep.package
            )));
        }
    }

    for krate in &crates {
        checked_manifests += 1;
        let deps = collect_manifest_deps(&krate.doc);

        if krate.name == "fdcare-core" && !deps.is_empty() {
            for dep in &deps {
                if is_always_banned_in_main(&dep.package) || is_rider_crate(&dep.package) {
                    failures.push(CheckFailure::banned_dependency(format!(
                        "S0 crate 'fdcare-core' [{}] names banned/rider crate '{}'",
                        dep.section, dep.package
                    )));
                } else {
                    failures.push(CheckFailure::banned_dependency(format!(
                        "S0 crate 'fdcare-core' must have zero dependencies, found '{}' in [{}]",
                        dep.package, dep.section
                    )));
                }
            }
            continue;
        }

        for dep in deps {
            match krate.closure {
                "main" => {
                    if is_always_banned_in_main(&dep.package) {
                        failures.push(CheckFailure::banned_dependency(format!(
                            "crate '{}' [{}] names banned crate '{}'",
                            krate.name, dep.section, dep.package
                        )));
                    } else if is_rider_crate(&dep.package) {
                        let allowed_here = admitted_riders
                            .get(&dep.package)
                            .is_some_and(|targets| targets.contains(&krate.name));
                        if !allowed_here {
                            failures.push(CheckFailure::banned_dependency(format!(
                                "crate '{}' [{}] names unadmitted/unconfined rider crate '{}'",
                                krate.name, dep.section, dep.package
                            )));
                        }
                    }
                }
                "ingest" => {
                    if is_always_banned_in_ingest(&dep.package) {
                        failures.push(CheckFailure::banned_dependency(format!(
                            "ingest crate '{}' [{}] names banned crate '{}'",
                            krate.name, dep.section, dep.package
                        )));
                    } else if is_rider_crate(&dep.package) {
                        let allowed_here = admitted_riders
                            .get(&dep.package)
                            .is_some_and(|targets| targets.contains(&krate.name));
                        if !allowed_here {
                            failures.push(CheckFailure::banned_dependency(format!(
                                "ingest crate '{}' [{}] names unadmitted rider crate '{}'",
                                krate.name, dep.section, dep.package
                            )));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if failures.is_empty() {
        Ok(DepsReport {
            checked_manifests,
            deny_bans_verified,
        })
    } else {
        Err(failures)
    }
}

/// GATE-LAYER-01 (`xtask check-layers`): verify Cargo dependencies and Rust `use` paths obey
/// the §30.5 layer table and `fdcare-core` has zero dependencies.
pub fn check_layers(repo_root: &Path) -> Result<LayerReport, Vec<CheckFailure>> {
    let (_, crates) = discover_crates(repo_root)?;
    let mut failures = Vec::new();
    let mut core_dependency_count = 0usize;
    let mut checked_edges = 0usize;

    let known_workspace_crates: BTreeSet<String> = crates.iter().map(|c| c.name.clone()).collect();

    for krate in &crates {
        if crate_layer(&krate.name).is_none() {
            failures.push(CheckFailure::layer_back_edge(format!(
                "crate '{}' has no layer assignment in §30.5 layer table",
                krate.name
            )));
            continue;
        }

        let deps = collect_manifest_deps(&krate.doc);
        if krate.name == "fdcare-core" {
            core_dependency_count = deps.len();
            if !deps.is_empty() {
                for dep in &deps {
                    failures.push(CheckFailure::layer_back_edge(format!(
                        "S0 crate 'fdcare-core' must have zero dependencies, found '{}' in [{}]",
                        dep.package, dep.section
                    )));
                }
            }
        }

        for dep in &deps {
            checked_edges += 1;
            if (known_workspace_crates.contains(&dep.package)
                || dep.package.starts_with("fdcare-")
                || dep.package == "xtask")
                && !layer_edge_allowed(&krate.name, &dep.package)
            {
                failures.push(CheckFailure::layer_back_edge(format!(
                    "crate '{}' [{}] violates §30.5 layer law by depending on '{}'",
                    krate.name, dep.section, dep.package
                )));
            }
        }

        // Scan Rust source files under `src/` for `use fdcare_*` / `extern crate fdcare_*`.
        let src_dir = krate.dir.join("src");
        let mut rs_files = Vec::new();
        collect_rs_files(&src_dir, &mut rs_files);
        for rs_file in rs_files {
            if let Ok(raw) = fs::read_to_string(&rs_file) {
                let code = strip_rust_comments_and_strings(&raw);
                for target_crate in extract_fdcare_crate_refs(&code) {
                    if target_crate != krate.name && !layer_edge_allowed(&krate.name, &target_crate)
                    {
                        failures.push(CheckFailure::layer_back_edge(format!(
                            "{} in crate '{}' references higher/forbidden crate '{}'",
                            rs_file.display(),
                            krate.name,
                            target_crate
                        )));
                    }
                    if krate.name == "fdcare-gym"
                        && target_crate == "fdcare-acct"
                        && code.contains("simfold")
                    {
                        failures.push(CheckFailure::layer_back_edge(format!(
                            "{} violates ADJ-5: fdcare-gym::score may never reference fdcare-acct::simfold",
                            rs_file.display()
                        )));
                    }
                }
            }
        }
    }

    if failures.is_empty() {
        Ok(LayerReport {
            checked_crates: crates.len(),
            core_dependency_count,
            checked_edges,
        })
    } else {
        Err(failures)
    }
}

/// GATE-SUB-01 (`xtask check-cx`): ensure `asupersync` is never named outside `fdcare-runtime`,
/// forbidden foreign `Cx` types are never named anywhere, and no `#![feature(...)]` exists (P-5).
pub fn check_cx(repo_root: &Path) -> Result<CxReport, Vec<CheckFailure>> {
    let (_, crates) = discover_crates(repo_root)?;
    let mut failures = Vec::new();
    let mut checked_files = 0usize;

    for krate in &crates {
        if krate.name == "xtask" {
            continue;
        }
        let mut rs_files = Vec::new();
        collect_rs_files(&krate.dir.join("src"), &mut rs_files);
        for rs_file in rs_files {
            checked_files += 1;
            let Ok(raw) = fs::read_to_string(&rs_file) else {
                continue;
            };
            let code = strip_rust_comments_and_strings(&raw);

            if code.contains("#![feature(") {
                failures.push(CheckFailure::banned_dependency(format!(
                    "{} uses #![feature(...)] forbidden by pin policy P-5",
                    rs_file.display()
                )));
            }
            for forbidden in [
                "franken_kernel::Cx",
                "franken_kernel::Budget",
                "fs_exec::Cx",
                "fsqlite::Cx",
            ] {
                if code.contains(forbidden) {
                    failures.push(CheckFailure::cx_outside_runtime(format!(
                        "{} names forbidden foreign runtime type '{forbidden}' (INV-CX-4)",
                        rs_file.display()
                    )));
                }
            }
            if krate.name != "fdcare-runtime" && contains_ident(&code, "asupersync") {
                failures.push(CheckFailure::cx_outside_runtime(format!(
                    "{} in crate '{}' names 'asupersync' outside fdcare-runtime (INV-CX-1)",
                    rs_file.display(),
                    krate.name
                )));
            }
        }
    }

    if failures.is_empty() {
        Ok(CxReport { checked_files })
    } else {
        Err(failures)
    }
}

/// Verify root and ingest `rust-toolchain.toml` files parse to `FD-RUST-00` (`nightly-2026-08-31`).
pub fn check_toolchain(repo_root: &Path) -> Result<ToolchainReport, Vec<CheckFailure>> {
    let mut failures = Vec::new();

    let root_tc = parse_toolchain_channel(&repo_root.join("rust-toolchain.toml"));
    let ingest_tc = parse_toolchain_channel(
        &repo_root
            .join("closures")
            .join("ingest")
            .join("rust-toolchain.toml"),
    );

    let root_channel = match root_tc {
        Ok(ch) => {
            if ch != PINNED_TOOLCHAIN_CHANNEL {
                failures.push(CheckFailure::stack_lock_drift(format!(
                    "root rust-toolchain.toml channel is '{ch}', expected '{PINNED_TOOLCHAIN_CHANNEL}' (FD-RUST-00)"
                )));
            }
            ch
        }
        Err(f) => {
            failures.push(f);
            String::new()
        }
    };

    let ingest_channel = match ingest_tc {
        Ok(ch) => {
            if ch != PINNED_TOOLCHAIN_CHANNEL {
                failures.push(CheckFailure::stack_lock_drift(format!(
                    "closures/ingest/rust-toolchain.toml channel is '{ch}', expected '{PINNED_TOOLCHAIN_CHANNEL}' (FD-RUST-00)"
                )));
            }
            ch
        }
        Err(f) => {
            failures.push(f);
            String::new()
        }
    };

    if failures.is_empty() {
        Ok(ToolchainReport {
            root_channel,
            ingest_channel,
        })
    } else {
        Err(failures)
    }
}

fn parse_toolchain_channel(path: &Path) -> Result<String, CheckFailure> {
    let doc = read_toml(path, CheckFailure::stack_lock_drift)?;
    doc.get_path(&["toolchain", "channel"])
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            CheckFailure::stack_lock_drift(format!(
                "{} missing [toolchain] channel",
                path.display()
            ))
        })
}

/// Run all BD-002 static workspace checks in sequence, collecting all failures.
pub fn check_workspace(repo_root: &Path) -> Result<WorkspaceSummary, Vec<CheckFailure>> {
    let mut all_failures = Vec::new();

    let allowlist = match check_allowlist(repo_root) {
        Ok(r) => Some(r),
        Err(mut fs) => {
            all_failures.append(&mut fs);
            None
        }
    };
    let contracts = match check_contracts(repo_root) {
        Ok(r) => Some(r),
        Err(mut fs) => {
            all_failures.append(&mut fs);
            None
        }
    };
    let layers = match check_layers(repo_root) {
        Ok(r) => Some(r),
        Err(mut fs) => {
            all_failures.append(&mut fs);
            None
        }
    };
    let deps = match check_deps(repo_root) {
        Ok(r) => Some(r),
        Err(mut fs) => {
            all_failures.append(&mut fs);
            None
        }
    };
    let cx = match check_cx(repo_root) {
        Ok(r) => Some(r),
        Err(mut fs) => {
            all_failures.append(&mut fs);
            None
        }
    };
    let toolchain = match check_toolchain(repo_root) {
        Ok(r) => Some(r),
        Err(mut fs) => {
            all_failures.append(&mut fs);
            None
        }
    };

    if !all_failures.is_empty() {
        return Err(all_failures);
    }

    match (allowlist, contracts, layers, deps, cx, toolchain) {
        (Some(a), Some(c), Some(l), Some(d), Some(x), Some(t)) => Ok(WorkspaceSummary {
            allowlist: a,
            contracts: c,
            layers: l,
            deps: d,
            cx: x,
            toolchain: t,
        }),
        _ => Err(vec![CheckFailure::not_on_allowlist(
            "internal error aggregating workspace summary",
        )]),
    }
}

/// Lint a bead close reason to verify it cites a gate record or test-log path (spine §S9).
pub fn close_reason_lint(reason: &str) -> Result<(), CheckFailure> {
    let trimmed = reason.trim();
    if trimmed.is_empty() {
        return Err(CheckFailure::contract_incomplete(
            "close reason is empty; must cite a gate record or test-log path",
        ));
    }
    let has_path = trimmed.contains("target/test-logs/")
        || trimmed.contains("gate_records/")
        || trimmed.contains("registries/gates");
    if !has_path {
        return Err(CheckFailure::contract_incomplete(format!(
            "close reason '{trimmed}' must cite a gate record or target/test-logs/<name>.jsonl path"
        )));
    }
    Ok(())
}

/// Single step record for `target/test-logs/toolchain-01.jsonl` (`GATE-TOOLCHAIN-01`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainStepLog {
    pub step_index: usize,
    pub step: String,
    pub command: Vec<String>,
    pub exit_code: i32,
    pub duration_ms: u128,
    pub output_digest: String,
    pub result: &'static str,
}

/// Structured gate receipt for `GATE-TOOLCHAIN-01` (plan §29.9, §34.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainReceipt {
    pub gate_id: &'static str,
    pub version: u32,
    pub effect_class: &'static str,
    pub verification_claim: &'static str,
    pub arithmetic: String,
    pub outcome: &'static str,
    pub steps: Vec<ToolchainStepLog>,
    pub log_path: String,
    pub log_digest: String,
}

impl ToolchainReceipt {
    /// Format the per-step and summary records as deterministic JSONL lines.
    pub fn to_jsonl(&self) -> String {
        let mut lines = Vec::with_capacity(self.steps.len() + 1);
        let ts = current_unix_secs();
        for s in &self.steps {
            let cmd_json = s
                .command
                .iter()
                .map(|arg| format!("\"{}\"", json_escape(arg)))
                .collect::<Vec<_>>()
                .join(",");
            lines.push(format!(
                "{{\"schema_version\":1,\"ts_unix\":{},\"test\":\"e2e:toolchain-01\",\"step_index\":{},\"step\":\"{}\",\"command\":[{}],\"exit_code\":{},\"duration_ms\":{},\"output_digest\":\"{}\",\"result\":\"{}\"}}",
                ts,
                s.step_index,
                json_escape(&s.step),
                cmd_json,
                s.exit_code,
                s.duration_ms,
                json_escape(&s.output_digest),
                s.result
            ));
        }
        let passed = self.steps.iter().filter(|s| s.result == "pass").count();
        let failed = self.steps.len().saturating_sub(passed);
        lines.push(format!(
            "{{\"schema_version\":1,\"record\":\"summary\",\"gate_id\":\"{}\",\"version\":{},\"effect_class\":\"{}\",\"verification_claim\":\"{}\",\"arithmetic\":\"{}\",\"outcome\":\"{}\",\"steps\":{},\"passed\":{},\"failed\":{},\"log_digest\":\"{}\"}}",
            self.gate_id,
            self.version,
            self.effect_class,
            self.verification_claim,
            json_escape(&self.arithmetic),
            self.outcome,
            self.steps.len(),
            passed,
            failed,
            json_escape(&self.log_digest),
        ));
        lines.join("\n") + "\n"
    }
}

/// Execute `GATE-TOOLCHAIN-01` checks via `cargo` (through the `rch` shim on `PATH`),
/// writing `target/test-logs/toolchain-01.jsonl` and returning the structured receipt.
pub fn run_toolchain_01(repo_root: &Path) -> Result<ToolchainReceipt, String> {
    let commands: Vec<(&str, Vec<String>)> = vec![
        (
            "nightly-workspace-check",
            vec![
                "cargo".to_owned(),
                "check".to_owned(),
                "--workspace".to_owned(),
                "--all-targets".to_owned(),
            ],
        ),
        (
            "stable-1.100-s0-check",
            vec![
                "cargo".to_owned(),
                format!("+{STABLE_S0_TOOLCHAIN}"),
                "check".to_owned(),
                "-p".to_owned(),
                "fdcare-core".to_owned(),
            ],
        ),
        (
            "ingest-closure-check",
            vec![
                "cargo".to_owned(),
                "check".to_owned(),
                "--manifest-path".to_owned(),
                "closures/ingest/Cargo.toml".to_owned(),
                "--all-targets".to_owned(),
            ],
        ),
    ];

    let mut steps = Vec::with_capacity(commands.len());
    let mut canonical_for_digest = String::new();

    for (idx, (name, argv)) in commands.into_iter().enumerate() {
        let started = Instant::now();
        let output = Command::new(&argv[0])
            .args(&argv[1..])
            .current_dir(repo_root)
            .output()
            .map_err(|e| format!("failed to spawn {}: {e}", argv.join(" ")))?;
        let duration_ms = started.elapsed().as_millis();
        let exit_code = output.status.code().unwrap_or(-1);
        let mut combined = output.stdout;
        combined.extend_from_slice(&output.stderr);
        let output_digest = sha256_hex(&combined);
        let result = if exit_code == 0 { "pass" } else { "fail" };
        canonical_for_digest.push_str(&format!(
            "{idx}|{name}|{}|{exit_code}|{result}\n",
            argv.join(" ")
        ));
        steps.push(ToolchainStepLog {
            step_index: idx,
            step: name.to_owned(),
            command: argv,
            exit_code,
            duration_ms,
            output_digest,
            result,
        });
    }

    let passed = steps.iter().filter(|s| s.result == "pass").count();
    let total = steps.len();
    let outcome = if passed == total {
        "Passed"
    } else {
        "FailedMachinery"
    };
    let log_digest = sha256_hex(canonical_for_digest.as_bytes());
    let log_rel = "target/test-logs/toolchain-01.jsonl".to_owned();

    let receipt = ToolchainReceipt {
        gate_id: "GATE-TOOLCHAIN-01",
        version: 1,
        effect_class: "Blocks",
        verification_claim: "ExactFixtures",
        arithmetic: format!(
            "{passed}/{total} checks exited 0 (FD-RUST-00 workspace, stable {STABLE_S0_TOOLCHAIN} S0, ingest closure)"
        ),
        outcome,
        steps,
        log_path: log_rel.clone(),
        log_digest,
    };

    let full_log_path = repo_root.join(&log_rel);
    if let Some(parent) = full_log_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }
    fs::write(&full_log_path, receipt.to_jsonl())
        .map_err(|e| format!("failed to write {}: {e}", full_log_path.display()))?;

    Ok(receipt)
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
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

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Strip `//` line comments, nested `/* ... */` block comments, char/byte literals, and
/// string literals so prose and char escapes never trigger false positives in static scans.
fn strip_rust_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut out = String::with_capacity(len);

    while i < len {
        // Line comment
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            continue;
        }
        // Raw string or raw byte string: r#"..."# or br#"..."#
        let raw_start = if bytes[i] == b'b' && i + 1 < len && bytes[i + 1] == b'r' {
            Some(i + 2)
        } else if bytes[i] == b'r' {
            Some(i + 1)
        } else {
            None
        };
        if let Some(mut j) = raw_start {
            while j < len && bytes[j] == b'#' {
                j += 1;
            }
            if j < len && bytes[j] == b'"' {
                let hashes = j - raw_start.unwrap_or(j);
                i = j + 1;
                while i < len {
                    if bytes[i] == b'"' {
                        let mut k = i + 1;
                        let mut matched = 0usize;
                        while k < len && matched < hashes && bytes[k] == b'#' {
                            k += 1;
                            matched += 1;
                        }
                        if matched == hashes {
                            i = k;
                            break;
                        }
                    }
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
                out.push(' ');
                continue;
            }
        }
        // Byte literal b'...' or char literal '...' (including multi-byte UTF-8 like `'§'`;
        // distinguishes char literals from lifetimes like `'a`).
        if bytes[i] == b'\'' {
            if i + 2 < len && bytes[i + 1] == b'\\' {
                let mut k = i + 3;
                while k < len && bytes[k] != b'\'' && bytes[k] != b'\n' {
                    k += 1;
                }
                if k < len && bytes[k] == b'\'' {
                    i = k + 1;
                    out.push(' ');
                    continue;
                }
            } else if i + 1 < len
                && let Some(ch) = src[i + 1..].chars().next()
                && ch != '\n'
                && ch != '\''
                && ch != '\\'
                && bytes.get(i + 1 + ch.len_utf8()) == Some(&b'\'')
            {
                i += 2 + ch.len_utf8();
                out.push(' ');
                continue;
            }
        }
        // Normal double-quoted string literal (or byte string b"...")
        if bytes[i] == b'"' {
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    i += 1;
                    if let Some(ch) = src[i..].chars().next() {
                        i += ch.len_utf8();
                    }
                    continue;
                }
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            out.push(' ');
            continue;
        }
        if let Some(ch) = src[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

fn contains_ident(code: &str, needle: &str) -> bool {
    let bytes = code.as_bytes();
    let nbytes = needle.as_bytes();
    if nbytes.is_empty() || bytes.len() < nbytes.len() {
        return false;
    }
    let mut start = 0usize;
    while let Some(rel) = code[start..].find(needle) {
        let idx = start + rel;
        let before_ok = idx == 0 || !is_ident_byte(bytes[idx - 1]);
        let after_idx = idx + nbytes.len();
        let after_ok = after_idx == bytes.len() || !is_ident_byte(bytes[after_idx]);
        if before_ok && after_ok {
            return true;
        }
        let step = code[idx..].chars().next().map_or(1, char::len_utf8);
        start = idx + step;
    }
    false
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn extract_fdcare_crate_refs(code: &str) -> BTreeSet<String> {
    let mut refs = BTreeSet::new();
    let bytes = code.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        // Compare on raw bytes so `i` never slices `&str` inside a multi-byte UTF-8 sequence.
        // Because `b"fdcare_"` and `is_ident_byte` are pure ASCII, both `i` and `j` are
        // guaranteed UTF-8 char boundaries whenever this branch enters.
        if bytes[i..].starts_with(b"fdcare_") && (i == 0 || !is_ident_byte(bytes[i - 1])) {
            let mut j = i;
            while j < len && is_ident_byte(bytes[j]) {
                j += 1;
            }
            let ident = &code[i..j];
            // Check whether followed by `::`, `;`, or whitespace + `as` + whitespace (import/path reference).
            let after = &code[j..];
            let rest = after.trim_start();
            let is_as_import = after.len() > rest.len()
                && rest
                    .strip_prefix("as")
                    .is_some_and(|tail| tail.starts_with(char::is_whitespace));
            if rest.starts_with("::") || rest.starts_with(';') || is_as_import {
                refs.insert(ident.replace('_', "-"));
            }
            i = j;
        } else {
            i += 1;
        }
    }
    refs
}

/// Pure-Rust FIPS 180-4 SHA-256 hex digest (zero dependencies).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let (blocks, _) = msg.as_chunks::<64>();
    for block in blocks {
        let mut w = [0u32; 64];
        let (words, _) = block.as_chunks::<4>();
        for (slot, bytes) in w.iter_mut().zip(words) {
            *slot = u32::from_be_bytes(*bytes);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut hex = String::with_capacity(64);
    for word in h {
        hex.push_str(&format!("{word:08x}"));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    fn real_repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask lives directly under repo root")
            .to_path_buf()
    }

    /// Lightweight isolated copy of workspace manifests, contracts, and source files for
    /// deterministic planted-negative tests. Never copies `target/`, `.git/`, or `planning/`.
    struct TempRepo {
        root: PathBuf,
    }

    impl TempRepo {
        fn clone_workspace_skeleton(label: &str) -> Self {
            let src_root = real_repo_root();
            let base = std::env::var_os("BIG_SCRATCH")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let root = base.join(format!("fdcare-xtask-test-{pid}-{seq}-{label}"));
            fs::create_dir_all(&root).expect("create temp test workspace");

            for rel in [
                "Cargo.toml",
                "rust-toolchain.toml",
                "deny.toml",
                "registries/allowlist.toml",
                "xtask/Cargo.toml",
                "xtask/CONTRACT.md",
                "closures/ingest/Cargo.toml",
                "closures/ingest/rust-toolchain.toml",
                "closures/ingest/CONTRACT.md",
            ] {
                copy_file_rel(&src_root, &root, Path::new(rel));
            }
            if src_root.join("franken-stack.lock").is_file() {
                copy_file_rel(&src_root, &root, Path::new("franken-stack.lock"));
            }
            copy_dir_tree(
                &src_root.join("xtask").join("src"),
                &root.join("xtask").join("src"),
            );
            copy_dir_tree(
                &src_root.join("closures").join("ingest").join("src"),
                &root.join("closures").join("ingest").join("src"),
            );
            copy_dir_tree(&src_root.join("crates"), &root.join("crates"));

            Self { root }
        }

        fn path(&self) -> &Path {
            &self.root
        }
    }

    impl Drop for TempRepo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn copy_file_rel(src_root: &Path, dst_root: &Path, rel: &Path) {
        let src = src_root.join(rel);
        let dst = dst_root.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).expect("create parent dir");
        }
        fs::copy(&src, &dst).unwrap_or_else(|e| {
            panic!("failed to copy {} -> {}: {e}", src.display(), dst.display())
        });
    }

    fn copy_dir_tree(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).expect("create dir");
        for entry in fs::read_dir(src).expect("read dir").flatten() {
            let p = entry.path();
            let name = entry.file_name();
            if name == "target" {
                continue;
            }
            let target = dst.join(name);
            if p.is_dir() {
                copy_dir_tree(&p, &target);
            } else {
                fs::copy(&p, &target).expect("copy file");
            }
        }
    }

    /// BD-002 unit test (1): workspace member list equals the 10 main + ingest, exactly,
    /// and planted off-list crates/bins fail with FDCARE-REF-524.
    #[test]
    fn workspace_member_list_equals_10_main_plus_ingest_exactly() {
        let repo = real_repo_root();
        let report = check_allowlist(&repo).expect("real repo must pass check_allowlist");

        assert_eq!(report.active_milestone, "M0");
        assert_eq!(report.max_main_crates, 12);
        assert_eq!(report.main_crates.len(), 10);

        let actual_main: BTreeSet<&str> = report.main_crates.iter().map(String::as_str).collect();
        let expected_main: BTreeSet<&str> = M0_MAIN_CRATES.iter().copied().collect();
        assert_eq!(actual_main, expected_main);

        let actual_ingest: BTreeSet<&str> =
            report.ingest_crates.iter().map(String::as_str).collect();
        let expected_ingest: BTreeSet<&str> = M0_INGEST_CRATES.iter().copied().collect();
        assert_eq!(actual_ingest, expected_ingest);

        // M1/M2 crates must be absent at M0.
        for absent in [
            "fdcare-acct",
            "fdcare-bridge",
            "fdcare-mcp",
            "fdcare-authd",
            "fdcare-authz",
            "fdcare-effects",
            "fdcare-demand",
            "fdcare-decide",
            "fdcare-cards",
        ] {
            assert!(
                !actual_main.contains(absent),
                "{absent} must not exist at M0"
            );
            assert!(
                !repo.join("crates").join(absent).exists(),
                "crates/{absent} must not exist at M0"
            );
        }

        // Planted negative A: off-list M2 directory `crates/fdcare-demand`.
        let temp_dir_neg = TempRepo::clone_workspace_skeleton("offlist-dir");
        fs::create_dir_all(temp_dir_neg.path().join("crates/fdcare-demand/src"))
            .expect("create planted dir");
        let errs = check_allowlist(temp_dir_neg.path()).expect_err("off-list dir must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-524" && e.exit_code == 8),
            "expected FDCARE-REF-524, got {errs:?}"
        );

        // Planted negative B: off-list binary `fdcared` added to `fdcare-cli`.
        let temp_bin_neg = TempRepo::clone_workspace_skeleton("offlist-bin");
        let cli_toml = temp_bin_neg.path().join("crates/fdcare-cli/Cargo.toml");
        let mut content = fs::read_to_string(&cli_toml).expect("read cli Cargo.toml");
        content.push_str("\n[[bin]]\nname = \"fdcared\"\npath = \"src/main.rs\"\n");
        fs::write(&cli_toml, content).expect("write mutated cli Cargo.toml");
        let errs = check_allowlist(temp_bin_neg.path()).expect_err("off-list bin must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-524" && e.detail.contains("fdcared")),
            "expected FDCARE-REF-524 for fdcared, got {errs:?}"
        );
    }

    /// BD-002 unit test (2): every crate has a CONTRACT.md with the nine §30.6 headings;
    /// planted negative removing each heading fails `check-contracts` with FDCARE-REF-526.
    #[test]
    fn every_crate_has_nine_heading_contract_md_and_planted_negative_fails() {
        let repo = real_repo_root();
        let report = check_contracts(&repo).expect("real repo must pass check_contracts");
        assert_eq!(report.checked_crates.len(), 11);

        for (idx, &(_norm_key, display_name)) in REQUIRED_CONTRACT_HEADINGS.iter().enumerate() {
            let temp = TempRepo::clone_workspace_skeleton(&format!("missing-heading-{idx}"));
            let contract_path = temp.path().join("crates/fdcare-core/CONTRACT.md");
            let orig = fs::read_to_string(&contract_path).expect("read CONTRACT.md");
            let target_line = format!("## {display_name}");
            assert!(
                orig.contains(&target_line),
                "expected heading '{target_line}' in fdcare-core/CONTRACT.md"
            );
            let mutated = orig.replacen(&target_line, "## Removed Heading", 1);
            fs::write(&contract_path, mutated).expect("write mutated CONTRACT.md");

            let errs = check_contracts(temp.path())
                .expect_err("missing CONTRACT.md heading must fail check_contracts");
            assert!(
                errs.iter().any(|e| {
                    e.code == "FDCARE-REF-526"
                        && e.exit_code == 8
                        && e.detail.contains(display_name)
                }),
                "expected FDCARE-REF-526 naming '{display_name}', got {errs:?}"
            );
        }
    }

    /// BD-002 unit test (3): no Cargo.toml names a banned or rider crate;
    /// planted negative adding `asupersync` to `fdcare-core` (and banned/rider crates elsewhere)
    /// fails with FDCARE-REF-512.
    #[test]
    fn no_cargo_toml_names_banned_or_rider_crate_and_planted_negative_fails() {
        let repo = real_repo_root();
        let report = check_deps(&repo).expect("real repo must pass check_deps");
        assert_eq!(report.checked_manifests, 12); // root + 10 main + 1 ingest
        assert_eq!(report.deny_bans_verified, REQUIRED_DENY_BANS.len());

        // Planted negative A (verbatim from BD-002): add `asupersync` to `fdcare-core`.
        let temp_as = TempRepo::clone_workspace_skeleton("asupersync-in-core");
        let core_toml = temp_as.path().join("crates/fdcare-core/Cargo.toml");
        let mut content = fs::read_to_string(&core_toml).expect("read core Cargo.toml");
        content.push_str("\nasupersync = \"=0.7.0\"\n");
        fs::write(&core_toml, content).expect("write mutated core Cargo.toml");
        let errs = check_deps(temp_as.path()).expect_err("asupersync in fdcare-core must fail");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-512" && e.exit_code == 8 && e.detail.contains("asupersync")
            }),
            "expected FDCARE-REF-512 for asupersync, got {errs:?}"
        );

        // Planted negative B: renamed package alias cannot bypass rider check.
        let temp_alias = TempRepo::clone_workspace_skeleton("renamed-rider");
        let world_toml = temp_alias.path().join("crates/fdcare-world/Cargo.toml");
        let mut content = fs::read_to_string(&world_toml).expect("read world Cargo.toml");
        content.push_str("\nrt = { package = \"asupersync\", version = \"=0.7.0\" }\n");
        fs::write(&world_toml, content).expect("write mutated world Cargo.toml");
        let errs = check_deps(temp_alias.path()).expect_err("renamed asupersync must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-512" && e.detail.contains("asupersync")),
            "expected FDCARE-REF-512 for renamed rider crate, got {errs:?}"
        );

        // Planted negative C: banned crate `tokio` in `fdcare-world`.
        let temp_tokio = TempRepo::clone_workspace_skeleton("banned-tokio");
        let world_toml = temp_tokio.path().join("crates/fdcare-world/Cargo.toml");
        let mut content = fs::read_to_string(&world_toml).expect("read world Cargo.toml");
        content.push_str("\ntokio = \"=1.40.0\"\n");
        fs::write(&world_toml, content).expect("write mutated world Cargo.toml");
        let errs = check_deps(temp_tokio.path()).expect_err("tokio in main must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-512" && e.detail.contains("tokio")),
            "expected FDCARE-REF-512 for tokio, got {errs:?}"
        );

        // Planted negative D: `fsqlite` in `closures/ingest/Cargo.toml` before stack admission.
        let temp_fsql = TempRepo::clone_workspace_skeleton("rider-fsqlite-ingest");
        let ingest_toml = temp_fsql.path().join("closures/ingest/Cargo.toml");
        let mut content = fs::read_to_string(&ingest_toml).expect("read ingest Cargo.toml");
        content.push_str("\nfsqlite = \"=0.5.1\"\n");
        fs::write(&ingest_toml, content).expect("write mutated ingest Cargo.toml");
        let errs = check_deps(temp_fsql.path()).expect_err("unadmitted fsqlite must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-512" && e.detail.contains("fsqlite")),
            "expected FDCARE-REF-512 for fsqlite, got {errs:?}"
        );
    }

    /// BD-002 unit test (4): `fdcare-core` has zero dependencies and the §30.5 layer law holds;
    /// planted back-edges and stray `Cx` references fail with 525 / 511.
    #[test]
    fn fdcare_core_has_zero_dependencies_and_layer_law_holds() {
        let repo = real_repo_root();
        let report = check_layers(&repo).expect("real repo must pass check_layers");
        assert_eq!(report.checked_crates, 11);
        assert_eq!(report.core_dependency_count, 0);

        // Verify all 11 S0 modules stubbed in `fdcare-core` per BD-002 / §30.5.
        for module in [
            "ids",
            "units",
            "money",
            "time",
            "count",
            "rights",
            "acts",
            "refusal",
            "registry",
            "kernelctl",
            "lift",
        ] {
            assert!(
                repo.join("crates/fdcare-core/src")
                    .join(format!("{module}.rs"))
                    .is_file(),
                "missing S0 stub module crates/fdcare-core/src/{module}.rs"
            );
        }

        let cx_report = check_cx(&repo).expect("real repo must pass check_cx");
        assert!(cx_report.checked_files >= 10);

        // Planted negative A: add an internal dep to `fdcare-core`.
        let temp_core = TempRepo::clone_workspace_skeleton("core-dep");
        let core_toml = temp_core.path().join("crates/fdcare-core/Cargo.toml");
        let mut content = fs::read_to_string(&core_toml).expect("read core Cargo.toml");
        content.push_str("\nfdcare-claim = { path = \"../fdcare-claim\" }\n");
        fs::write(&core_toml, content).expect("write mutated core Cargo.toml");
        let errs = check_layers(temp_core.path()).expect_err("dep in fdcare-core must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-525" && e.exit_code == 8),
            "expected FDCARE-REF-525, got {errs:?}"
        );

        // Planted negative B: K crate `fdcare-world` depending on E crate `fdcare-runtime`.
        let temp_back = TempRepo::clone_workspace_skeleton("layer-back-edge");
        let world_toml = temp_back.path().join("crates/fdcare-world/Cargo.toml");
        let mut content = fs::read_to_string(&world_toml).expect("read world Cargo.toml");
        content.push_str("\nfdcare-runtime.workspace = true\n");
        fs::write(&world_toml, content).expect("write mutated world Cargo.toml");
        let errs = check_layers(temp_back.path()).expect_err("world -> runtime must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-525" && e.detail.contains("fdcare-runtime")),
            "expected FDCARE-REF-525, got {errs:?}"
        );

        // Planted negative C: `fdcare-cli` depending on B-layer `fdcare-sealer`.
        let temp_sealer = TempRepo::clone_workspace_skeleton("cli-sealer-edge");
        let cli_toml = temp_sealer.path().join("crates/fdcare-cli/Cargo.toml");
        let mut content = fs::read_to_string(&cli_toml).expect("read cli Cargo.toml");
        content.push_str("\nfdcare-sealer = { path = \"../fdcare-sealer\" }\n");
        fs::write(&cli_toml, content).expect("write mutated cli Cargo.toml");
        let errs = check_layers(temp_sealer.path()).expect_err("cli -> sealer must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-525" && e.detail.contains("fdcare-sealer")),
            "expected FDCARE-REF-525, got {errs:?}"
        );

        // Planted negative D: `use asupersync::Cx;` in `fdcare-world/src/lib.rs`.
        let temp_cx = TempRepo::clone_workspace_skeleton("stray-cx");
        let world_lib = temp_cx.path().join("crates/fdcare-world/src/lib.rs");
        let mut content = fs::read_to_string(&world_lib).expect("read world lib.rs");
        content.push_str("\nuse asupersync::Cx;\n");
        fs::write(&world_lib, content).expect("write mutated world lib.rs");
        let errs = check_cx(temp_cx.path()).expect_err("stray asupersync in world must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-511" && e.exit_code == 8),
            "expected FDCARE-REF-511, got {errs:?}"
        );
    }

    /// BD-002 unit test (5): toolchain files parse to FD-RUST-00 (`nightly-2026-08-31`);
    /// drifted channel fails with FDCARE-REF-513.
    #[test]
    fn toolchain_file_parses_to_pinned_channel_and_drift_fails() {
        let repo = real_repo_root();
        let report = check_toolchain(&repo).expect("real repo must pass check_toolchain");
        assert_eq!(report.root_channel, PINNED_TOOLCHAIN_CHANNEL);
        assert_eq!(report.ingest_channel, PINNED_TOOLCHAIN_CHANNEL);

        let temp = TempRepo::clone_workspace_skeleton("toolchain-drift");
        fs::write(
            temp.path().join("rust-toolchain.toml"),
            "[toolchain]\nchannel = \"nightly-2026-07-06\"\n",
        )
        .expect("write drifted toolchain");
        let errs = check_toolchain(temp.path()).expect_err("drifted toolchain must fail");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-513" && e.exit_code == 6),
            "expected FDCARE-REF-513, got {errs:?}"
        );
    }

    /// Aggregate check passes on the live repository.
    #[test]
    fn full_check_workspace_passes_on_repo() {
        let repo = real_repo_root();
        let summary = check_workspace(&repo).expect("full workspace check must pass");
        assert_eq!(summary.allowlist.main_crates.len(), 10);
        assert_eq!(summary.allowlist.ingest_crates.len(), 1);
        assert_eq!(summary.contracts.checked_crates.len(), 11);
        assert_eq!(summary.layers.core_dependency_count, 0);
        assert_eq!(summary.toolchain.root_channel, PINNED_TOOLCHAIN_CHANNEL);
    }

    /// SHA-256 known-answer tests and close-reason lint tests.
    #[test]
    fn sha256_kat_and_close_reason_lint() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(
            close_reason_lint(
                "GATE-TOOLCHAIN-01 passed; log at target/test-logs/toolchain-01.jsonl"
            )
            .is_ok()
        );
        assert!(close_reason_lint("looks good to me").is_err());
    }

    /// Verify GATE-TOOLCHAIN-01 JSONL formatting includes step and summary records.
    #[test]
    fn toolchain_receipt_jsonl_contains_steps_and_summary() {
        let receipt = ToolchainReceipt {
            gate_id: "GATE-TOOLCHAIN-01",
            version: 1,
            effect_class: "Blocks",
            verification_claim: "ExactFixtures",
            arithmetic: "2/2 checks exited 0".to_owned(),
            outcome: "Passed",
            steps: vec![
                ToolchainStepLog {
                    step_index: 0,
                    step: "nightly-workspace-check".to_owned(),
                    command: vec![
                        "cargo".to_owned(),
                        "check".to_owned(),
                        "--workspace".to_owned(),
                        "--all-targets".to_owned(),
                    ],
                    exit_code: 0,
                    duration_ms: 42,
                    output_digest: sha256_hex(b"ok"),
                    result: "pass",
                },
                ToolchainStepLog {
                    step_index: 1,
                    step: "stable-1.100-s0-check".to_owned(),
                    command: vec![
                        "cargo".to_owned(),
                        "+1.100".to_owned(),
                        "check".to_owned(),
                        "-p".to_owned(),
                        "fdcare-core".to_owned(),
                    ],
                    exit_code: 0,
                    duration_ms: 17,
                    output_digest: sha256_hex(b"ok"),
                    result: "pass",
                },
            ],
            log_path: "target/test-logs/toolchain-01.jsonl".to_owned(),
            log_digest: sha256_hex(b"summary"),
        };
        let jsonl = receipt.to_jsonl();
        let lines: Vec<&str> = jsonl.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].contains("\"nightly-workspace-check\""));
        assert!(lines[1].contains("\"stable-1.100-s0-check\""));
        assert!(lines[2].contains("\"gate_id\":\"GATE-TOOLCHAIN-01\""));
        assert!(lines[2].contains("\"outcome\":\"Passed\""));
    }

    /// Regression test (fdc-program-upi.1.8 rework): scanning Rust source with multi-byte UTF-8
    /// characters (`§`, `—`, `′`, `α`, `'§'`, `日本語`) before/around `fdcare_` references must
    /// never panic on char boundaries and must still extract every crate reference and identifier.
    #[test]
    fn non_ascii_source_scanning_does_not_panic_and_extracts_fdcare_refs() {
        let src = concat!(
            "// Plan §30.5 — non-ASCII doc prose: A′ vs α (日本語)\n",
            "const SEC: char = '§';\n",
            "const NOTE: &str = \"§30.5 — fdcare_sealer::fake\";\n",
            "/* nested § comment /* §30.5 */ still comment */\n",
            "const RAW_UTF8: &str = r#\"§ — fdcare_gym::ignored\"#;\n",
            "fn §_like_prefix() {\n",
            "    let _ = '§';\n",
            "    use fdcare_core::ids;\n",
            "    use fdcare_ledger as ledger;\n",
            "    let _x = fdcare_claim::Value;\n",
            "    let _cx = asupersync::Cx;\n",
            "}\n",
        );

        let stripped = strip_rust_comments_and_strings(src);
        let refs = extract_fdcare_crate_refs(&stripped);
        assert!(refs.contains("fdcare-core"), "refs={refs:?}");
        assert!(refs.contains("fdcare-ledger"), "refs={refs:?}");
        assert!(refs.contains("fdcare-claim"), "refs={refs:?}");
        assert!(
            !refs.contains("fdcare-sealer"),
            "string literal leaked: {refs:?}"
        );
        assert!(!refs.contains("fdcare-gym"), "raw string leaked: {refs:?}");

        // Direct non-ASCII text immediately before `fdcare_` without stripping must also not panic.
        let direct =
            extract_fdcare_crate_refs("§—′α日本語 fdcare_core::ids::Digest32; §fdcare_law::Rule;");
        assert!(direct.contains("fdcare-core"), "direct={direct:?}");
        assert!(direct.contains("fdcare-law"), "direct={direct:?}");

        assert!(contains_ident(&stripped, "asupersync"));
        assert!(!contains_ident("§foo§", "§bar§"));
        assert!(contains_ident("§ α_test", "α_test"));
    }
}
