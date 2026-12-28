//! `xtask check-airlock`: the airlock row of the `fdcare-ingest` bin (`BD-225`, plan §29.7, §29.12,
//! App. H.23; `audit:ingest-airlock`).
//!
//! The one ingest process that touches the network and parses untrusted bytes runs behind an
//! airlock. Its row in `registries/airlocks.toml` is a `BoundaryContract` (§29.12):
//!
//! - `closure` (equal to `producer`, the `data.producer` of the contract): the ingest source-closure
//!   fingerprint (`fdcare:ingest-closure:v2` over `closures/ingest`, `crates/fdcare-core` and the
//!   workspace root inputs), recomputed here by [`crate::stack::compute_ingest_closure_digest`], plus
//!   one digest per path-based sibling tree the bin reaches (`crates/fdcare-core`). The ingest build
//!   script embeds the same fingerprint in the binary, which stamps it as `contract.producer` on every
//!   crossing it writes; the audit reads the gate crossing the admitted binary wrote in its control
//!   call and requires that producer to be the row's ([`verify_control_producer`]);
//! - `binary`: BLAKE3 of the admitted `fdcare-ingest` binary, built by this module from the locked
//!   closure with path-remapping flags and bound to a named build environment (`build_env`): the
//!   bytes are compared only when the current build environment equals the row's, and the audit
//!   says which of the two happened;
//! - `effect_class`: `Pure` (the §29.7 Ingest lane);
//! - `budget`: a [`ResourceBudget`] (stdout bytes, line bytes, line count, stdout schema, CPU,
//!   resident memory, wall-clock deadline) enforced by [`run_airlocked`] on every call;
//! - `receipts`: independent verification receipts. None exists yet, so the list is empty and the
//!   audit reports it as OPEN rather than inventing one.
//!
//! Refusals: a binary, closure or crossing-producer digest that is not the admitted one refuses
//! `514` (`AirlockDigestMismatch`); a bin without a row, or any budget overrun (stdout, line, schema, CPU,
//! memory, deadline), refuses `524` (`NotOnAllowlist`: anything above the row). Both exit `8`. A
//! binary that cannot be built or started refuses `515` (`AirlockUnavailable`, exit `5`).
//!
//! Enforcement notes (what is kernel-enforced and what is sampled): the stdout, line, schema and
//! deadline limits are enforced exactly by the supervisor reading the pipe and killing the child.
//! CPU and resident memory are *sampled* every [`POLL_INTERVAL`] from `/proc/<pid>` (Linux) or
//! `ps` (macOS) and the child is killed on the first sample above the limit; a process that
//! exceeds a limit and exits inside one poll interval is not caught, and CPU time has the kernel's
//! tick granularity (10 ms on Linux).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fdcare_core::ids::Digest32;

use crate::e2e::log::parse_json;
use crate::stack::{
    ClosureReceipt, ClosureReceiptError, RebuildAttestation, RetrievalReceipt, SiblingTreeDigest,
};
use crate::toml_lite::{self, Value};

mod owner;

/// Registry holding the airlock rows (App. H.23).
pub const AIRLOCKS_REGISTRY: &str = "registries/airlocks.toml";
/// The one bin this row admits.
pub const INGEST_BIN: &str = "fdcare-ingest";
/// Poll interval of the supervisor loop.
pub const POLL_INTERVAL: Duration = Duration::from_millis(2);
/// Hostile stdin size of the planted CPU negative (the child reads and validates it).
pub const CPU_FILL_BYTES: u64 = 128 << 20;
/// Hostile stdin size of the planted memory negative.
pub const MEMORY_FILL_BYTES: u64 = 96 << 20;
/// The planted negatives, in the order `e2e:ingest-airlock` runs them.
pub const PLANTED_AIRLOCK_CASES: &[&str] = &[
    "second-bin",
    "binary-digest",
    "closure-digest",
    "producer-digest",
    "stdout",
    "schema",
    "cpu",
    "memory",
    "deadline",
];

/// The §29.7 effect classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectClass {
    Pure,
    IdempotentDurable,
    QueryableExternal,
    IrreversibleUnqueryable,
}

impl EffectClass {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "Pure" => Some(Self::Pure),
            "IdempotentDurable" => Some(Self::IdempotentDurable),
            "QueryableExternal" => Some(Self::QueryableExternal),
            "IrreversibleUnqueryable" => Some(Self::IrreversibleUnqueryable),
            _ => None,
        }
    }

    /// Canonical name.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pure => "Pure",
            Self::IdempotentDurable => "IdempotentDurable",
            Self::QueryableExternal => "QueryableExternal",
            Self::IrreversibleUnqueryable => "IrreversibleUnqueryable",
        }
    }
}

/// `ResourceBudget` of a `BoundaryContract` (§29.12): stdout, schema and size limits, CPU, memory,
/// deadline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceBudget {
    /// Total stdout bytes.
    pub stdout_max_bytes: u64,
    /// Total stderr bytes.
    pub stderr_max_bytes: u64,
    /// Longest stdout line, bytes.
    pub line_max_bytes: u64,
    /// Most stdout lines.
    pub max_lines: u64,
    /// Stdout schema id; the only one defined is `ndjson-object` (every line a JSON object).
    pub schema: String,
    /// Keys every stdout line must carry (empty: none required).
    pub required_keys: Vec<String>,
    /// CPU time, milliseconds.
    pub cpu_ms: u64,
    /// Resident memory, bytes.
    pub memory_bytes: u64,
    /// Wall-clock deadline, milliseconds.
    pub deadline_ms: u64,
}

/// The only stdout schema this module can check.
pub const SCHEMA_NDJSON_OBJECT: &str = "ndjson-object";

/// One independent verification receipt reference (`GateReceiptRef`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReceiptRef {
    pub id: String,
    pub digest: String,
}

/// One digest of a path-based sibling tree the closure reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiblingTree {
    pub path: String,
    pub digest: String,
}

/// One `[[airlock]]` row: a `BoundaryContract` for an airlock operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AirlockRow {
    pub id: String,
    pub lane: String,
    pub operation: String,
    pub component: String,
    pub bin: String,
    pub effect: EffectClass,
    /// Source-closure fingerprint (hex); equals `producer`. This is not a full `ClosureReceipt`.
    pub closure: String,
    /// `data.producer` of the row's `CrossingContract` (hex).
    pub producer: String,
    pub sibling_trees: Vec<SiblingTree>,
    /// Admitted binary digest (hex).
    pub binary: String,
    /// The named build environment the binary digest is bound to.
    pub build_env: String,
    /// Hosts on which a clean rebuild of `binary` in `build_env` was observed to reproduce it. The
    /// digest is compared only on these hosts (a different host with the same tool versions was
    /// observed to build different bytes).
    pub build_hosts: Vec<String>,
    pub budget: ResourceBudget,
    pub receipts: Vec<ReceiptRef>,
}

/// A typed airlock refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AirlockFailure {
    pub code: &'static str,
    pub name: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    /// Which limit or check fired (`stdout`, `line`, `schema`, `cpu`, `memory`, `deadline`,
    /// `second-bin`, `binary`, `closure`, ...).
    pub limit: &'static str,
    pub detail: String,
}

impl AirlockFailure {
    /// `FDCARE-REF-524`: anything above the row.
    pub fn not_on_allowlist(limit: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-524",
            name: "NotOnAllowlist",
            exit_code: 8,
            fix: "wait, or draft an amendment",
            limit,
            detail: detail.into(),
        }
    }

    /// `FDCARE-REF-514`: binary or closure is not the admitted one.
    pub fn digest_mismatch(limit: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-514",
            name: "AirlockDigestMismatch",
            exit_code: 8,
            fix: "rebuild at the pin",
            limit,
            detail: detail.into(),
        }
    }

    /// `FDCARE-REF-515`: the binary is absent or does not start.
    pub fn unavailable(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-515",
            name: "AirlockUnavailable",
            exit_code: 5,
            fix: "the lane default",
            limit: "start",
            detail: detail.into(),
        }
    }

    /// `FDCARE-REF-529` / `FMT-CLOSURE-1` failure mapped cleanly onto an `AirlockFailure`.
    pub fn from_closure_receipt(error: ClosureReceiptError) -> Self {
        let name = match error.code {
            "FDCARE-REF-529" => "ClosureNotReproducible",
            "FDCARE-REF-513" => "StackLockDrift",
            "FDCARE-REF-514" => "AirlockDigestMismatch",
            "FDCARE-REF-524" => "NotOnAllowlist",
            _ => "ContractIncomplete",
        };
        Self {
            code: error.code,
            name,
            exit_code: error.exit_code,
            fix: error.fix,
            limit: "closure-receipt",
            detail: error.detail,
        }
    }

    /// One-line JSON refusal receipt.
    #[must_use]
    pub fn to_json(&self, planted: Option<&str>) -> String {
        let mut out = String::from("{\"ok\":false,\"gate\":\"audit:ingest-airlock\"");
        if let Some(p) = planted {
            let _ = write!(out, ",\"planted\":\"{}\"", json_escape(p));
        }
        let _ = write!(
            out,
            ",\"refusal_code\":\"{}\",\"refusal_name\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\",\"limit\":\"{}\",\"detail\":\"{}\"}}",
            self.code,
            self.name,
            self.exit_code,
            json_escape(self.fix),
            self.limit,
            json_escape(&self.detail)
        );
        out
    }
}

impl fmt::Display for AirlockFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} (exit {}, limit={}): {} [fix: {}]",
            self.code, self.name, self.exit_code, self.limit, self.detail, self.fix
        )
    }
}

impl std::error::Error for AirlockFailure {}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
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

// ============================================================================
// Row parsing
// ============================================================================

fn row_failure(detail: impl Into<String>) -> AirlockFailure {
    AirlockFailure::not_on_allowlist("row", detail)
}

fn req_str(t: &BTreeMap<String, Value>, id: &str, key: &str) -> Result<String, AirlockFailure> {
    t.get(key)
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .ok_or_else(|| row_failure(format!("airlock row '{id}' lacks string field '{key}'")))
}

fn req_u64(t: &BTreeMap<String, Value>, id: &str, key: &str) -> Result<u64, AirlockFailure> {
    let n = t
        .get(key)
        .and_then(Value::as_int)
        .ok_or_else(|| row_failure(format!("airlock row '{id}' lacks integer field '{key}'")))?;
    u64::try_from(n)
        .map_err(|_| row_failure(format!("airlock row '{id}' field '{key}' is negative")))
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Parse and validate `registries/airlocks.toml` under `repo_root`.
pub fn parse_airlock_rows(repo_root: &Path) -> Result<Vec<AirlockRow>, AirlockFailure> {
    let path = repo_root.join(AIRLOCKS_REGISTRY);
    let raw = fs::read_to_string(&path)
        .map_err(|e| row_failure(format!("cannot read {}: {e}", path.display())))?;
    parse_airlock_rows_text(&raw)
}

/// Parse active airlock rows from a single, already bounded registry snapshot.
pub fn parse_airlock_rows_text(raw: &str) -> Result<Vec<AirlockRow>, AirlockFailure> {
    let doc = toml_lite::parse(raw)
        .map_err(|e| row_failure(format!("{AIRLOCKS_REGISTRY}: {e}")))?;
    let rows = doc
        .get("airlock")
        .and_then(Value::as_array)
        .ok_or_else(|| row_failure("registries/airlocks.toml has no [[airlock]] rows"))?;
    let mut out: Vec<AirlockRow> = Vec::new();
    for item in rows {
        let t = item
            .as_table()
            .ok_or_else(|| row_failure("[[airlock]] entry is not a table"))?;
        let id = req_str(t, "?", "id")?;
        if t.get("status").and_then(Value::as_str) != Some("active") {
            continue;
        }
        let effect_raw = req_str(t, &id, "effect_class")?;
        let effect = EffectClass::parse(&effect_raw).ok_or_else(|| {
            row_failure(format!(
                "airlock row '{id}' has unknown effect_class '{effect_raw}'"
            ))
        })?;
        let closure = req_str(t, &id, "closure")?;
        let producer = req_str(t, &id, "producer")?;
        let binary = req_str(t, &id, "binary")?;
        for (k, v) in [
            ("closure", &closure),
            ("producer", &producer),
            ("binary", &binary),
        ] {
            if !is_hex64(v) {
                return Err(row_failure(format!(
                    "airlock row '{id}' field '{k}' is not a 64-hex BLAKE3 digest"
                )));
            }
        }
        let mut sibling_trees = Vec::new();
        for s in t
            .get("sibling_trees")
            .and_then(Value::as_array)
            .unwrap_or(&[])
        {
            let st = s
                .as_table()
                .ok_or_else(|| row_failure(format!("airlock row '{id}' sibling_trees entry")))?;
            let digest = req_str(st, &id, "digest")?;
            if !is_hex64(&digest) {
                return Err(row_failure(format!(
                    "airlock row '{id}' sibling tree digest is not 64-hex"
                )));
            }
            sibling_trees.push(SiblingTree {
                path: req_str(st, &id, "path")?,
                digest,
            });
        }
        let mut receipts = Vec::new();
        for r in t.get("receipts").and_then(Value::as_array).unwrap_or(&[]) {
            let rt = r
                .as_table()
                .ok_or_else(|| row_failure(format!("airlock row '{id}' receipts entry")))?;
            receipts.push(ReceiptRef {
                id: req_str(rt, &id, "id")?,
                digest: req_str(rt, &id, "digest")?,
            });
        }
        let b = t
            .get("budget")
            .and_then(Value::as_table)
            .ok_or_else(|| row_failure(format!("airlock row '{id}' lacks a budget table")))?;
        let required_keys = b
            .get("required_keys")
            .and_then(Value::as_array)
            .unwrap_or(&[])
            .iter()
            .filter_map(|v| v.as_str().map(ToOwned::to_owned))
            .collect();
        let budget = ResourceBudget {
            stdout_max_bytes: req_u64(b, &id, "stdout_max_bytes")?,
            stderr_max_bytes: req_u64(b, &id, "stderr_max_bytes")?,
            line_max_bytes: req_u64(b, &id, "line_max_bytes")?,
            max_lines: req_u64(b, &id, "max_lines")?,
            schema: req_str(b, &id, "schema")?,
            required_keys,
            cpu_ms: req_u64(b, &id, "cpu_ms")?,
            memory_bytes: req_u64(b, &id, "memory_bytes")?,
            deadline_ms: req_u64(b, &id, "deadline_ms")?,
        };
        if budget.schema != SCHEMA_NDJSON_OBJECT {
            return Err(row_failure(format!(
                "airlock row '{id}' names unknown stdout schema '{}'",
                budget.schema
            )));
        }
        if budget.stdout_max_bytes == 0
            || budget.line_max_bytes == 0
            || budget.max_lines == 0
            || budget.deadline_ms == 0
            || budget.memory_bytes == 0
            || budget.cpu_ms == 0
        {
            return Err(row_failure(format!(
                "airlock row '{id}' budget has a zero limit (an unbounded limit is not a limit)"
            )));
        }
        out.push(AirlockRow {
            lane: req_str(t, &id, "lane")?,
            operation: req_str(t, &id, "operation")?,
            component: req_str(t, &id, "component")?,
            bin: req_str(t, &id, "bin")?,
            effect,
            closure,
            producer,
            sibling_trees,
            binary,
            build_env: req_str(t, &id, "build_env")?,
            build_hosts: t
                .get("build_hosts")
                .and_then(Value::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                .collect(),
            budget,
            receipts,
            id,
        });
    }
    if out.is_empty() {
        return Err(row_failure(
            "registries/airlocks.toml has no active [[airlock]] row",
        ));
    }
    Ok(out)
}

// ============================================================================
// Bins of the ingest closure (a bin without a row refuses 524)
// ============================================================================

/// Names of every bin target of `closures/ingest` (`[[bin]]`, `src/main.rs`, `src/bin/*`).
pub fn discover_ingest_bins(repo_root: &Path) -> Result<Vec<String>, AirlockFailure> {
    let dir = repo_root.join("closures/ingest");
    let manifest = fs::read_to_string(dir.join("Cargo.toml"))
        .map_err(|e| row_failure(format!("cannot read closures/ingest/Cargo.toml: {e}")))?;
    let doc = toml_lite::parse(&manifest)
        .map_err(|e| row_failure(format!("closures/ingest/Cargo.toml: {e}")))?;
    let package = doc
        .get_path(&["package", "name"])
        .and_then(Value::as_str)
        .unwrap_or(INGEST_BIN)
        .to_owned();
    let mut bins: Vec<String> = Vec::new();
    let mut push = |name: String| {
        if !bins.contains(&name) {
            bins.push(name);
        }
    };
    for item in doc.get("bin").and_then(Value::as_array).unwrap_or(&[]) {
        if let Some(name) = item.get("name").and_then(Value::as_str) {
            push(name.to_owned());
        }
    }
    let autobins = doc
        .get_path(&["package", "autobins"])
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if autobins {
        if dir.join("src/main.rs").is_file() {
            push(package);
        }
        if let Ok(entries) = fs::read_dir(dir.join("src/bin")) {
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                        push(stem.to_owned());
                    }
                } else if p.is_dir()
                    && p.join("main.rs").is_file()
                    && let Some(name) = p.file_name().and_then(|s| s.to_str())
                {
                    push(name.to_owned());
                }
            }
        }
    }
    bins.sort();
    Ok(bins)
}

/// Every bin of the ingest closure must have an active airlock row; one without refuses `524`.
pub fn check_bins_have_rows(
    repo_root: &Path,
    rows: &[AirlockRow],
) -> Result<Vec<String>, AirlockFailure> {
    let bins = discover_ingest_bins(repo_root)?;
    for bin in &bins {
        if !rows.iter().any(|r| &r.bin == bin) {
            return Err(AirlockFailure::not_on_allowlist(
                "second-bin",
                format!(
                    "bin '{bin}' of closures/ingest has no airlock row in {AIRLOCKS_REGISTRY}; \
                     only the admitted bin may touch the network or parse untrusted bytes"
                ),
            ));
        }
    }
    for row in rows {
        if !bins.contains(&row.bin) {
            return Err(AirlockFailure::not_on_allowlist(
                "row-without-bin",
                format!(
                    "airlock row '{}' names bin '{}' that closures/ingest does not build",
                    row.id, row.bin
                ),
            ));
        }
    }
    Ok(bins)
}

// ============================================================================
// Digests
// ============================================================================

/// Deterministic BLAKE3 digest of a source tree (sorted relative paths, lengths, bytes;
/// `target*/` directories and dotfile caches skipped).
#[must_use]
pub fn tree_digest(root: &Path, label: &str) -> Digest32 {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            // Match S0's closure exclusions, including Git metadata files.
            if matches!(name, "target" | ".git") || name.starts_with(".rch-target") {
                continue;
            }
            if p.is_dir() {
                walk(&p, out);
            } else if p.is_file() {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut buf = Vec::new();
    buf.extend_from_slice(format!("fdcare:airlock-tree:v1:{label}\0").as_bytes());
    for f in files {
        let rel = f
            .strip_prefix(root)
            .unwrap_or(&f)
            .to_string_lossy()
            .replace('\\', "/");
        if let Ok(bytes) = fs::read(&f) {
            buf.extend_from_slice(rel.as_bytes());
            buf.push(0);
            buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            buf.extend_from_slice(&bytes);
        }
    }
    Digest32::blake3(&buf)
}

/// Digest of the sibling trees the ingest closure reaches by path (`crates/fdcare-core`).
#[must_use]
pub fn current_sibling_trees(repo_root: &Path) -> Vec<SiblingTree> {
    vec![SiblingTree {
        path: "crates/fdcare-core".to_owned(),
        digest: tree_digest(&repo_root.join("crates/fdcare-core"), "crates/fdcare-core").to_hex(),
    }]
}

/// How a changed closure is re-admitted: the row's digests are re-measured, never edited by hand.
const READMIT: &str = "re-admit by running `cargo run -p xtask -- check-airlock --measure --alt-target` and recording its digests in registries/airlocks.toml";

/// Refuse `514` unless the row's `closure` equals its `producer` and both equal the digest
/// recomputed from the tree (and each sibling tree digest still matches).
pub fn verify_row_digests(repo_root: &Path, row: &AirlockRow) -> Result<String, AirlockFailure> {
    if row.closure != row.producer {
        return Err(AirlockFailure::digest_mismatch(
            "closure",
            format!(
                "row '{}': closure digest {} is not data.producer {}",
                row.id, row.closure, row.producer
            ),
        ));
    }
    let computed = crate::stack::compute_ingest_closure_digest(repo_root)
        .map_err(|f| {
            AirlockFailure::digest_mismatch(
                "closure",
                format!(
                    "row '{}': the source closure cannot be recomputed: {}",
                    row.id, f.detail
                ),
            )
        })?
        .to_hex();
    if computed != row.closure {
        return Err(AirlockFailure::digest_mismatch(
            "closure",
            format!(
                "row '{}': recorded closure digest {} but the source closure hashes to {computed}; {READMIT}",
                row.id, row.closure
            ),
        ));
    }
    let now = current_sibling_trees(repo_root);
    for want in &row.sibling_trees {
        match now.iter().find(|n| n.path == want.path) {
            Some(n) if n.digest == want.digest => {}
            Some(n) => {
                return Err(AirlockFailure::digest_mismatch(
                    "closure",
                    format!(
                        "row '{}': sibling tree {} recorded {} but hashes to {}; {READMIT}",
                        row.id, want.path, want.digest, n.digest
                    ),
                ));
            }
            None => {
                return Err(AirlockFailure::digest_mismatch(
                    "closure",
                    format!("row '{}': unknown sibling tree {}", row.id, want.path),
                ));
            }
        }
    }
    for have in &now {
        if !row.sibling_trees.iter().any(|w| w.path == have.path) {
            return Err(AirlockFailure::digest_mismatch(
                "closure",
                format!(
                    "row '{}' does not record sibling tree {}",
                    row.id, have.path
                ),
            ));
        }
    }
    Ok(computed)
}

/// BLAKE3 of a file's bytes, hex.
pub fn file_digest_hex(path: &Path) -> Result<String, AirlockFailure> {
    let bytes = fs::read(path)
        .map_err(|e| AirlockFailure::unavailable(format!("cannot read {}: {e}", path.display())))?;
    Ok(Digest32::blake3(&bytes).to_hex())
}

// ============================================================================
// Building the admitted binary
// ============================================================================

/// What the admitted binary was built in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildEnv {
    /// Toolchain and native tools (host triple, rustc release and commit, C compiler and linker
    /// versions, flags version); never a path.
    pub name: String,
    /// The machine that built it; informational, never compared. Two hosts with equal compiler and
    /// linker versions but different libc versions built different bytes (BD-225), so the libc
    /// version is part of `name`.
    pub hostname: String,
}

impl BuildEnv {
    /// Whether the binary digest of `row` is comparable with a binary built here: same named
    /// environment, on a host where the row's digest was observed to reproduce.
    #[must_use]
    pub fn comparable_with(&self, row: &AirlockRow) -> bool {
        self.key() == row.build_env && row.build_hosts.contains(&self.hostname)
    }

    /// The key the row's `build_env` must equal for the binary digest to be compared.
    #[must_use]
    pub fn key(&self) -> String {
        self.name.clone()
    }
}

fn command_stdout(cmd: &mut Command) -> Option<String> {
    let out = cmd.output().ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        None
    }
}

/// Name the build environment of the ingest closure (its own `rust-toolchain.toml` applies).
#[must_use]
pub fn current_build_env(repo_root: &Path) -> BuildEnv {
    let vv = command_stdout(
        Command::new("rustc")
            .arg("-vV")
            .current_dir(repo_root.join("closures/ingest")),
    )
    .unwrap_or_default();
    let field = |key: &str| {
        vv.lines()
            .find_map(|l| l.strip_prefix(key).map(|v| v.trim().to_owned()))
            .unwrap_or_else(|| "unknown".to_owned())
    };
    let commit = field("commit-hash:");
    let short: String = commit.chars().take(9).collect();
    let hostname =
        command_stdout(&mut Command::new("hostname")).unwrap_or_else(|| "unknown".to_owned());
    // The linker records the symbol versions of the libc it links against, so the libc version is
    // part of the environment (`ldd --version` prints it; musl's prints to stderr).
    let tool = |mut cmd: Command| {
        cmd.arg("--version")
            .output()
            .ok()
            .and_then(|o| {
                let text = if o.stdout.is_empty() {
                    o.stderr
                } else {
                    o.stdout
                };
                String::from_utf8_lossy(&text)
                    .lines()
                    .next()
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| "absent".to_owned())
    };
    BuildEnv {
        name: format!(
            "{} rustc-{} {short} cc[{}] ld[{}] libc[{}] debug locked remap-v2",
            field("host:"),
            field("release:"),
            tool(Command::new("cc")),
            tool(Command::new("ld")),
            tool(Command::new("ldd"))
        ),
        hostname,
    }
}

/// Where the admitted binary is built.
#[must_use]
pub fn admitted_binary_path(repo_root: &Path) -> PathBuf {
    repo_root
        .join("closures/ingest/target/debug")
        .join(INGEST_BIN)
}

fn remap_flags(repo_root: &Path) -> String {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".cargo"));
    let rustup_home = std::env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".rustup"));
    format!(
        "--remap-path-prefix={}=/fdcare-src --remap-path-prefix={}=/cargo-home --remap-path-prefix={}=/rustup-home",
        repo_root.display(),
        cargo_home.display(),
        rustup_home.display()
    )
}

/// The same path prefixes for C objects built by `cc` build scripts (rustc's remap does not reach them).
fn c_prefix_map_flags(repo_root: &Path) -> String {
    remap_flags(repo_root).replace("--remap-path-prefix=", "-ffile-prefix-map=")
}

/// Build `fdcare-ingest` from the locked closure into `closures/ingest/target` and return the path.
pub fn build_admitted_binary(repo_root: &Path) -> Result<PathBuf, AirlockFailure> {
    build_admitted_binary_into(repo_root, &repo_root.join("closures/ingest/target"))
}

/// As [`build_admitted_binary`], into an explicit target directory (a fresh one proves a clean
/// rebuild at another path; the reproducibility check of `--measure --alt-target`).
pub fn build_admitted_binary_into(
    repo_root: &Path,
    target: &Path,
) -> Result<PathBuf, AirlockFailure> {
    let manifest = repo_root.join("closures/ingest/Cargo.toml");
    let mut last_err = String::new();
    for offline in [true, false] {
        let mut cmd = Command::new("cargo");
        cmd.env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_TARGET_DIR")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env("RUSTFLAGS", remap_flags(repo_root))
            .env("CFLAGS", c_prefix_map_flags(repo_root))
            .arg("build");
        if offline {
            cmd.arg("--offline");
        }
        cmd.arg("--locked")
            .args(["-j", "1", "--bin", INGEST_BIN, "--manifest-path"])
            .arg(&manifest)
            .arg("--target-dir")
            .arg(target)
            .current_dir(repo_root.join("closures/ingest"));
        match cmd.output() {
            Ok(out) if out.status.success() => {
                let bin = target.join("debug").join(INGEST_BIN);
                return if bin.is_file() {
                    Ok(bin)
                } else {
                    Err(AirlockFailure::unavailable(format!(
                        "cargo build succeeded but {} is absent",
                        bin.display()
                    )))
                };
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                let tail: Vec<&str> = stderr.lines().rev().take(8).collect();
                last_err = format!(
                    "cargo build (offline={offline}) exited {}: {}",
                    out.status,
                    tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
                );
            }
            Err(e) => last_err = format!("cannot run cargo: {e}"),
        }
    }
    Err(AirlockFailure::unavailable(last_err))
}

// ============================================================================
// The supervisor: runs the bin under its ResourceBudget
// ============================================================================

const FLAG_NONE: u8 = 0;
const FLAG_STDOUT: u8 = 1;
const FLAG_LINE: u8 = 2;
const FLAG_STDERR: u8 = 3;

/// What one supervised call measured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOutcome {
    /// The child's exit code (`None` if it died to a signal without being killed by us).
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub lines: u64,
    pub elapsed_ms: u64,
    /// Highest sampled resident memory, bytes (0 if never sampled).
    pub peak_rss_bytes: u64,
    /// Highest sampled CPU time, milliseconds.
    pub peak_cpu_ms: u64,
    pub samples: u64,
}

fn spawn_drain<R: Read + Send + 'static>(
    mut reader: R,
    cap: u64,
    line_cap: Option<u64>,
    over: Arc<AtomicU8>,
    flag: u8,
) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8192];
        let mut line_len = 0u64;
        loop {
            let n = match reader.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            for &b in &chunk[..n] {
                if b == b'\n' {
                    line_len = 0;
                } else {
                    line_len += 1;
                    if let Some(lc) = line_cap
                        && line_len > lc
                    {
                        over.compare_exchange(
                            FLAG_NONE,
                            FLAG_LINE,
                            Ordering::SeqCst,
                            Ordering::SeqCst,
                        )
                        .ok();
                    }
                }
            }
            if (buf.len() as u64).saturating_add(n as u64) > cap {
                // Never truncate silently: flag it, keep what fits for the diagnostic, stop reading.
                let room = usize::try_from(cap.saturating_sub(buf.len() as u64)).unwrap_or(0);
                buf.extend_from_slice(&chunk[..room.min(n)]);
                over.compare_exchange(FLAG_NONE, flag, Ordering::SeqCst, Ordering::SeqCst)
                    .ok();
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if over.load(Ordering::SeqCst) != FLAG_NONE {
                break;
            }
        }
        buf
    })
}

/// Sample `(resident bytes, cpu ms)` of a live process.
fn sample_process(pid: u32) -> Option<(u64, u64)> {
    if let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) {
        let rest = stat.rsplit_once(')')?.1;
        let f: Vec<&str> = rest.split_whitespace().collect();
        if f.first() == Some(&"Z") {
            return None;
        }
        // After the comm field: state(0) ppid(1) ... utime(11) stime(12). USER_HZ is 100.
        let utime: u64 = f.get(11)?.parse().ok()?;
        let stime: u64 = f.get(12)?.parse().ok()?;
        let status = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let rss_kb: u64 = status
            .lines()
            .find_map(|l| l.strip_prefix("VmRSS:"))
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.parse().ok())?;
        return Some((rss_kb * 1024, (utime + stime) * 10));
    }
    let out = Command::new("ps")
        .args(["-o", "rss=,time=", "-p", &pid.to_string()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut it = text.split_whitespace();
    let rss_kb: u64 = it.next()?.parse().ok()?;
    let time = it.next()?;
    Some((rss_kb * 1024, parse_ps_time_ms(time)?))
}

/// `[[H:]M:]S[.cc]` as printed by `ps -o time=`.
fn parse_ps_time_ms(raw: &str) -> Option<u64> {
    let mut total_ms = 0u64;
    for part in raw.split(':') {
        let (whole, frac) = part.split_once('.').unwrap_or((part, ""));
        let whole: u64 = whole.parse().ok()?;
        total_ms = total_ms * 60 + whole;
        if !frac.is_empty() {
            // Only the last component carries a fraction.
            let digits: String = frac.chars().take(3).collect();
            let scale = 10u64.pow(3 - digits.len() as u32);
            total_ms = total_ms * 1000 + digits.parse::<u64>().ok()? * scale;
            return Some(total_ms);
        }
    }
    Some(total_ms * 1000)
}

/// Validate a complete stdout against the budget's schema.
pub fn check_stdout_schema(stdout: &[u8], budget: &ResourceBudget) -> Result<u64, AirlockFailure> {
    let text = std::str::from_utf8(stdout).map_err(|e| {
        AirlockFailure::not_on_allowlist("schema", format!("stdout is not UTF-8: {e}"))
    })?;
    let mut lines = 0u64;
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        lines += 1;
        if lines > budget.max_lines {
            return Err(AirlockFailure::not_on_allowlist(
                "lines",
                format!("stdout has more than {} lines", budget.max_lines),
            ));
        }
        let v = parse_json(line.trim()).map_err(|e| {
            AirlockFailure::not_on_allowlist(
                "schema",
                format!(
                    "stdout line {} is not JSON ({e:?}); schema {}",
                    i + 1,
                    budget.schema
                ),
            )
        })?;
        let Some(obj) = v.as_object() else {
            return Err(AirlockFailure::not_on_allowlist(
                "schema",
                format!(
                    "stdout line {} is not a JSON object; schema {}",
                    i + 1,
                    budget.schema
                ),
            ));
        };
        for key in &budget.required_keys {
            if !obj.contains_key(key) {
                return Err(AirlockFailure::not_on_allowlist(
                    "schema",
                    format!(
                        "stdout line {} lacks required key '{key}'; schema {}",
                        i + 1,
                        budget.schema
                    ),
                ));
            }
        }
    }
    Ok(lines)
}

/// Options of one supervised call.
#[derive(Clone, Debug, Default)]
pub struct CallSpec<'a> {
    pub args: Vec<String>,
    pub cwd: Option<&'a Path>,
    /// Keep the child's stdin open until it exits or is killed. With `stdin_fill_bytes`, the pipe
    /// stays open after the fill, so a child reading to EOF blocks with the bytes in memory and the
    /// CPU already spent: the sampled CPU and memory checks then see the overrun on every host
    /// instead of racing the child's exit.
    pub hold_stdin: bool,
    /// Write this many bytes (`x`) to the child's stdin from a helper thread, then close it unless
    /// `hold_stdin`: a hostile oversized input for the child to parse.
    pub stdin_fill_bytes: u64,
    /// The digest the binary must have; a call whose binary differs refuses `514` before it starts.
    pub expect_binary: Option<String>,
}

fn kill_and_reap(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Run `bin` under `budget`. Any overrun kills the child and refuses `524`; nothing is truncated
/// silently and no stdout is released from a refused call.
pub fn run_airlocked(
    bin: &Path,
    spec: &CallSpec<'_>,
    budget: &ResourceBudget,
) -> Result<RunOutcome, AirlockFailure> {
    if let Some(want) = &spec.expect_binary {
        let got = file_digest_hex(bin)?;
        if &got != want {
            return Err(AirlockFailure::digest_mismatch(
                "binary",
                format!("{} hashes to {got}, the row admits {want}", bin.display()),
            ));
        }
    }
    let mut cmd = Command::new(bin);
    cmd.args(&spec.args)
        .env_clear()
        .stdin(if spec.hold_stdin || spec.stdin_fill_bytes > 0 {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = std::env::var_os("PATH") {
        cmd.env("PATH", path);
    }
    if let Some(cwd) = spec.cwd {
        cmd.current_dir(cwd);
    }
    let started = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| AirlockFailure::unavailable(format!("cannot start {}: {e}", bin.display())))?;
    let mut held_stdin = child.stdin.take();
    // Dropped when this function returns (after any kill), which releases a held, filled stdin.
    let (_release_stdin, release_rx) = std::sync::mpsc::channel::<()>();
    if spec.stdin_fill_bytes > 0
        && let Some(mut stdin) = held_stdin.take()
    {
        let total = spec.stdin_fill_bytes;
        let hold = spec.hold_stdin;
        thread::spawn(move || {
            use std::io::Write as _;
            let block = [b'x'; 65536];
            let mut left = total;
            while left > 0 {
                let n = usize::try_from(left.min(block.len() as u64)).unwrap_or(block.len());
                if stdin.write_all(&block[..n]).is_err() {
                    return;
                }
                left -= n as u64;
            }
            if hold {
                // Returns once the supervisor is done with the child; `stdin` closes after it.
                let _ = release_rx.recv();
            }
        });
    }
    let pid = child.id();
    let over = Arc::new(AtomicU8::new(FLAG_NONE));
    let stdout_h = child.stdout.take().map(|s| {
        spawn_drain(
            s,
            budget.stdout_max_bytes,
            Some(budget.line_max_bytes),
            over.clone(),
            FLAG_STDOUT,
        )
    });
    let stderr_h = child
        .stderr
        .take()
        .map(|s| spawn_drain(s, budget.stderr_max_bytes, None, over.clone(), FLAG_STDERR));

    let deadline = Duration::from_millis(budget.deadline_ms);
    let mut peak_rss = 0u64;
    let mut peak_cpu = 0u64;
    let mut samples = 0u64;
    let mut refusal: Option<AirlockFailure> = None;
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(e) => {
                kill_and_reap(&mut child);
                return Err(AirlockFailure::unavailable(format!("wait on {pid}: {e}")));
            }
        }
        // Stream refusals carry the same text whether this poll or the post-exit check sees the
        // flag first, so the refusal envelope does not depend on scheduling.
        match over.load(Ordering::SeqCst) {
            FLAG_STDOUT => {
                refusal = Some(AirlockFailure::not_on_allowlist(
                    "stdout",
                    format!(
                        "stdout exceeded {} bytes; output withheld",
                        budget.stdout_max_bytes
                    ),
                ));
            }
            FLAG_LINE => {
                refusal = Some(AirlockFailure::not_on_allowlist(
                    "line",
                    format!(
                        "a stdout line exceeded {} bytes; output withheld",
                        budget.line_max_bytes
                    ),
                ));
            }
            FLAG_STDERR => {
                refusal = Some(AirlockFailure::not_on_allowlist(
                    "stderr",
                    format!("stderr exceeded {} bytes", budget.stderr_max_bytes),
                ));
            }
            _ => {}
        }
        if refusal.is_none() && started.elapsed() > deadline {
            refusal = Some(AirlockFailure::not_on_allowlist(
                "deadline",
                format!(
                    "child still running after {} ms; killed",
                    budget.deadline_ms
                ),
            ));
        }
        if refusal.is_none()
            && let Some((rss, cpu)) = sample_process(pid)
        {
            samples += 1;
            peak_rss = peak_rss.max(rss);
            peak_cpu = peak_cpu.max(cpu);
            if rss > budget.memory_bytes {
                refusal = Some(AirlockFailure::not_on_allowlist(
                    "memory",
                    format!(
                        "resident memory exceeded {} bytes; child killed",
                        budget.memory_bytes
                    ),
                ));
            } else if cpu > budget.cpu_ms {
                refusal = Some(AirlockFailure::not_on_allowlist(
                    "cpu",
                    format!("CPU time exceeded {} ms; child killed", budget.cpu_ms),
                ));
            }
        }
        if refusal.is_some() {
            break None;
        }
        thread::sleep(POLL_INTERVAL);
    };
    if exit_status.is_none() {
        // Refused: kill, reap and withhold. The drain threads end when the pipes close; they are
        // not joined, so a stray grandchild holding a pipe cannot stall the refusal.
        kill_and_reap(&mut child);
        return Err(refusal.unwrap_or_else(|| AirlockFailure::unavailable("child lost")));
    }
    let stdout = stdout_h
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();
    let stderr = stderr_h
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();
    // A flag raised between the last poll and exit still refuses.
    match over.load(Ordering::SeqCst) {
        FLAG_STDOUT => {
            return Err(AirlockFailure::not_on_allowlist(
                "stdout",
                format!(
                    "stdout exceeded {} bytes; output withheld",
                    budget.stdout_max_bytes
                ),
            ));
        }
        FLAG_LINE => {
            return Err(AirlockFailure::not_on_allowlist(
                "line",
                format!(
                    "a stdout line exceeded {} bytes; output withheld",
                    budget.line_max_bytes
                ),
            ));
        }
        FLAG_STDERR => {
            return Err(AirlockFailure::not_on_allowlist(
                "stderr",
                format!("stderr exceeded {} bytes", budget.stderr_max_bytes),
            ));
        }
        _ => {}
    }
    let lines = check_stdout_schema(&stdout, budget)?;
    Ok(RunOutcome {
        exit_code: exit_status.and_then(|s| s.code()),
        stdout,
        stderr,
        lines,
        elapsed_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        peak_rss_bytes: peak_rss,
        peak_cpu_ms: peak_cpu,
        samples,
    })
}

/// Scratch subdirectory the control call writes into (absent before the call, so the bin uses it
/// as is instead of picking a fresh sibling).
pub const CONTROL_SCRATCH: &str = "tape";
/// The gate crossing a passing control call writes, relative to the audit's scratch directory.
pub const CONTROL_GATE_CROSSING: &str = "tape/gate/tape_gate_manifest.jsonl";

/// The real control operation: `check-fault tape` with no injected fault (the BD-037 positive
/// control; offline, deterministic, one JSON object on stdout). On a pass it writes the sealed gate
/// crossing to [`CONTROL_GATE_CROSSING`] under `scratch`.
#[must_use]
pub fn control_call<'a>(repo_root: &'a Path, scratch: &Path) -> CallSpec<'a> {
    CallSpec {
        args: vec![
            "check-fault".to_owned(),
            "tape".to_owned(),
            "--sources".to_owned(),
            repo_root
                .join("registries/sources.toml")
                .display()
                .to_string(),
            "--scratch".to_owned(),
            scratch.join(CONTROL_SCRATCH).display().to_string(),
        ],
        cwd: Some(repo_root),
        hold_stdin: false,
        stdin_fill_bytes: 0,
        expect_binary: None,
    }
}

/// A real call that reads its manifest from stdin (`verify --manifest /dev/stdin`). Use the
/// existing scratch directory as the empty store. Read-only verification rejects an absent
/// store before it reads the manifest.
///
/// With `fill_bytes == 0` the open pipe blocks the child until the deadline. Otherwise the
/// supervisor streams `fill_bytes` of input to exercise the sampled CPU and memory limits.
#[must_use]
pub fn stdin_call<'a>(repo_root: &'a Path, scratch: &Path, fill_bytes: u64) -> CallSpec<'a> {
    CallSpec {
        args: vec![
            "verify".to_owned(),
            "--manifest".to_owned(),
            "/dev/stdin".to_owned(),
            "--store".to_owned(),
            scratch.display().to_string(),
            "--sources".to_owned(),
            repo_root
                .join("registries/sources.toml")
                .display()
                .to_string(),
        ],
        cwd: Some(repo_root),
        hold_stdin: true,
        stdin_fill_bytes: fill_bytes,
        expect_binary: None,
    }
}

/// Producer binding of the admitted binary. The gate crossing its control call wrote under
/// `scratch` must be the one its stdout reports (BLAKE3 equal to `gate_manifest_blake3`), and the
/// crossing's `contract.producer` (the fingerprint the ingest build script embedded) must equal
/// `expected`, the row's `producer`. Refuses `514` with `limit = "producer"` otherwise; returns the
/// crossing's producer.
pub fn verify_control_producer(
    scratch: &Path,
    control_stdout: &[u8],
    expected: &str,
) -> Result<String, AirlockFailure> {
    let fail = |detail: String| AirlockFailure::digest_mismatch("producer", detail);
    let bytes = fs::read(scratch.join(CONTROL_GATE_CROSSING)).map_err(|e| {
        fail(format!(
            "the control call left no gate crossing at {CONTROL_GATE_CROSSING}: {e}"
        ))
    })?;
    let stdout = String::from_utf8_lossy(control_stdout);
    let reported = parse_json(stdout.trim())
        .ok()
        .and_then(|v| {
            v.as_object()
                .and_then(|m| m.get("gate_manifest_blake3"))
                .and_then(|d| d.as_str())
                .map(ToOwned::to_owned)
        })
        .ok_or_else(|| fail("the control call reported no gate_manifest_blake3".to_owned()))?;
    let written = Digest32::blake3(&bytes).to_hex();
    if written != reported {
        return Err(fail(format!(
            "the gate crossing hashes to {written} but the control call reported {reported}"
        )));
    }
    let want = Digest32::from_hex(expected)
        .map_err(|_| fail(format!("row producer '{expected}' is not a BLAKE3 digest")))?;
    let text =
        String::from_utf8(bytes).map_err(|_| fail("the gate crossing is not UTF-8".to_owned()))?;
    crate::stack::verify_ingest_crossing_producer(&text, want).map_err(|f| {
        fail(format!(
            "{} (the admitted binary's crossing in {CONTROL_GATE_CROSSING}, row producer {expected})",
            f.detail
        ))
    })?;
    Ok(expected.to_owned())
}

// ============================================================================
// The audit
// ============================================================================

/// Result of `audit:ingest-airlock`.
#[derive(Clone, Debug)]
pub struct AirlockReport {
    pub row: AirlockRow,
    pub bins: Vec<String>,
    pub closure_digest: String,
    pub sibling_trees: Vec<SiblingTree>,
    pub binary_digest: String,
    pub build_env: BuildEnv,
    /// `matched` (same build environment, digest equal to the row's) or `host-bound-not-compared`.
    pub binary_compare: &'static str,
    pub control: RunOutcome,
    pub control_stdout_blake3: String,
    /// `contract.producer` of the gate crossing the control call wrote (equal to the row's).
    pub crossing_producer: String,
    /// Digest of the row's admitted facts (the row as recorded; stable across hosts).
    pub audit_digest: String,
}

/// Digest over the admitted facts of a row (the value `audit:ingest-airlock` records).
#[must_use]
pub fn row_digest(row: &AirlockRow) -> String {
    let mut s = String::from("fdcare:audit:ingest-airlock:v1\n");
    let b = &row.budget;
    let _ = write!(
        s,
        "id={}\nlane={}\noperation={}\ncomponent={}\nbin={}\neffect={}\nclosure={}\nproducer={}\nbinary={}\nbuild_env={}\nbuild_hosts={}\n",
        row.id,
        row.lane,
        row.operation,
        row.component,
        row.bin,
        row.effect.as_str(),
        row.closure,
        row.producer,
        row.binary,
        row.build_env,
        row.build_hosts.join(",")
    );
    for t in &row.sibling_trees {
        let _ = writeln!(s, "sibling={}={}", t.path, t.digest);
    }
    let _ = writeln!(
        s,
        "budget={} {} {} {} {} {} {} {} {} {}",
        b.stdout_max_bytes,
        b.stderr_max_bytes,
        b.line_max_bytes,
        b.max_lines,
        b.schema,
        b.required_keys.join(","),
        b.cpu_ms,
        b.memory_bytes,
        b.deadline_ms,
        row.receipts.len()
    );
    Digest32::blake3(s.as_bytes()).to_hex()
}

fn scratch_dir(label: &str) -> PathBuf {
    let base = std::env::var_os("BIG_SCRATCH")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let mut n = 0u32;
    loop {
        let p = base.join(format!("fdcare-airlock-{}-{label}-{n}", std::process::id()));
        if !p.exists() {
            let _ = fs::create_dir_all(&p);
            return p;
        }
        n += 1;
    }
}

/// Run `audit:ingest-airlock` on the live tree: bins have rows, digests recomputed, binary built
/// and digested, the control call run under the budget.
pub fn check_ingest_airlock(repo_root: &Path) -> Result<AirlockReport, AirlockFailure> {
    let rows = parse_airlock_rows(repo_root)?;
    let bins = check_bins_have_rows(repo_root, &rows)?;
    let row = rows
        .iter()
        .find(|r| r.bin == INGEST_BIN)
        .cloned()
        .ok_or_else(|| row_failure("no airlock row for fdcare-ingest"))?;
    let closure_digest = verify_row_digests(repo_root, &row)?;
    let bin = build_admitted_binary(repo_root)?;
    let build_env = current_build_env(repo_root);
    let binary_digest = file_digest_hex(&bin)?;
    let bound = build_env.comparable_with(&row);
    let binary_compare = if bound {
        if binary_digest != row.binary {
            return Err(AirlockFailure::digest_mismatch(
                "binary",
                format!(
                    "built {} in the admitted environment '{}' hashes to {binary_digest}, the row admits {}",
                    bin.display(),
                    row.build_env,
                    row.binary
                ),
            ));
        }
        "matched"
    } else {
        "host-bound-not-compared"
    };
    let scratch = scratch_dir("control");
    let mut spec = control_call(repo_root, &scratch);
    spec.expect_binary = Some(binary_digest.clone());
    let control = run_airlocked(&bin, &spec, &row.budget)?;
    if control.exit_code != Some(0) || control.lines == 0 {
        return Err(AirlockFailure::unavailable(format!(
            "control call exited {:?} with {} stdout lines; stderr: {}",
            control.exit_code,
            control.lines,
            String::from_utf8_lossy(&control.stderr).trim()
        )));
    }
    let control_stdout_blake3 = Digest32::blake3(&control.stdout).to_hex();
    let crossing_producer = verify_control_producer(&scratch, &control.stdout, &row.producer)?;
    let audit_digest = row_digest(&row);
    Ok(AirlockReport {
        sibling_trees: row.sibling_trees.clone(),
        row,
        bins,
        closure_digest,
        binary_digest,
        build_env,
        binary_compare,
        control,
        control_stdout_blake3,
        crossing_producer,
        audit_digest,
    })
}

impl AirlockReport {
    /// Whether this build measurement actually compared and matched the admitted binary pin.
    /// A host-uncompared measurement must never be promoted into artifact admission.
    #[must_use]
    pub fn binary_pin_verified(&self) -> bool {
        self.binary_compare == "matched" && self.binary_digest == self.row.binary
    }

    /// One-line JSON measurement report; this command does not verify a submitted artifact.
    #[must_use]
    ///
    /// `stable` omits the measurements (elapsed time, sampled CPU and memory, sample count) and the
    /// build host, so the receipt is byte-identical across runs (the e2e replay digest).
    pub fn to_json(&self, stable: bool) -> String {
        let r = &self.row;
        let b = &r.budget;
        let mut s =
            String::from("{\"ok\":true,\"gate\":\"audit:ingest-airlock\",\"bead\":\"BD-225\",\"verification_scope\":\"build-measurement\",\"artifact_admission\":false,\"producer_kind\":\"source-fingerprint\",\"closure_receipt_verified\":false,\"independent_receipts_verified\":false");
        let _ = write!(s, ",\"binary_pin_verified\":{}", self.binary_pin_verified());
        let _ = write!(
            s,
            ",\"row\":\"{}\",\"lane\":\"{}\",\"operation\":\"{}\",\"component\":\"{}\",\"bin\":\"{}\",\"bins\":[{}],\"effect_class\":\"{}\"",
            r.id,
            r.lane,
            r.operation,
            r.component,
            r.bin,
            self.bins
                .iter()
                .map(|b| format!("\"{b}\""))
                .collect::<Vec<_>>()
                .join(","),
            r.effect.as_str()
        );
        let _ = write!(
            s,
            ",\"closure_digest\":\"{}\",\"producer\":\"{}\",\"sibling_trees\":[{}]",
            self.closure_digest,
            r.producer,
            self.sibling_trees
                .iter()
                .map(|t| format!("{{\"path\":\"{}\",\"digest\":\"{}\"}}", t.path, t.digest))
                .collect::<Vec<_>>()
                .join(",")
        );
        let _ = write!(
            s,
            ",\"binary_digest\":\"{}\",\"binary_compare\":\"{}\",\"build_env\":\"{}\",\"build_host\":\"{}\",\"admitted_binary\":\"{}\",\"admitted_build_env\":\"{}\",\"admitted_build_hosts\":\"{}\"",
            self.binary_digest,
            self.binary_compare,
            json_escape(&self.build_env.key()),
            if stable { "" } else { &self.build_env.hostname },
            r.binary,
            json_escape(&r.build_env),
            json_escape(&r.build_hosts.join(","))
        );
        let _ = write!(
            s,
            ",\"budget\":{{\"stdout_max_bytes\":{},\"stderr_max_bytes\":{},\"line_max_bytes\":{},\"max_lines\":{},\"schema\":\"{}\",\"cpu_ms\":{},\"memory_bytes\":{},\"deadline_ms\":{}}}",
            b.stdout_max_bytes,
            b.stderr_max_bytes,
            b.line_max_bytes,
            b.max_lines,
            b.schema,
            b.cpu_ms,
            b.memory_bytes,
            b.deadline_ms
        );
        let _ = write!(
            s,
            ",\"control\":{{\"op\":\"check-fault tape\",\"exit\":{},\"stdout_bytes\":{},\"lines\":{},\"stdout_blake3\":\"{}\",\"crossing\":\"{CONTROL_GATE_CROSSING}\",\"crossing_producer\":\"{}\"",
            self.control.exit_code.unwrap_or(-1),
            self.control.stdout.len(),
            self.control.lines,
            self.control_stdout_blake3,
            self.crossing_producer
        );
        if !stable {
            let _ = write!(
                s,
                ",\"elapsed_ms\":{},\"peak_rss_bytes\":{},\"peak_cpu_ms\":{},\"samples\":{}",
                self.control.elapsed_ms,
                self.control.peak_rss_bytes,
                self.control.peak_cpu_ms,
                self.control.samples
            );
        }
        s.push('}');
        let _ = write!(
            s,
            ",\"receipts\":{{\"count\":{},\"status\":\"{}\"}},\"audit_digest\":\"{}\"}}",
            r.receipts.len(),
            if r.receipts.is_empty() {
                "OPEN"
            } else {
                "RECORDED"
            },
            self.audit_digest
        );
        s
    }

    /// Human summary line.
    #[must_use]
    pub fn summary_line(&self) -> String {
        format!(
            "ok: audit:ingest-airlock (scope=build-measurement, artifact_admission=false, row={}, effect={}, closure={}, crossing_producer={}, binary={} [{}], build_env={}, receipts={} ({}), digest={})",
            self.row.id,
            self.row.effect.as_str(),
            self.closure_digest,
            self.crossing_producer,
            self.binary_digest,
            self.binary_compare,
            self.build_env.key(),
            self.row.receipts.len(),
            if self.row.receipts.is_empty() {
                "OPEN"
            } else {
                "recorded"
            },
            self.audit_digest
        )
    }
}

// ============================================================================
// Planted negatives
// ============================================================================

fn copy_for_second_bin(repo_root: &Path, dst: &Path) -> Result<(), String> {
    for rel in [
        AIRLOCKS_REGISTRY,
        "closures/ingest/Cargo.toml",
        "closures/ingest/src/main.rs",
    ] {
        let to = dst.join(rel);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::copy(repo_root.join(rel), &to).map_err(|e| format!("copy {rel}: {e}"))?;
    }
    let extra = dst.join("closures/ingest/src/bin/fdcare-ingest-shadow.rs");
    fs::create_dir_all(extra.parent().ok_or("no parent")?).map_err(|e| e.to_string())?;
    fs::write(&extra, "fn main() {}\n").map_err(|e| e.to_string())
}

/// The call and the tightened budget of one planted budget negative. Each tightens exactly one
/// limit of the row's own budget and drives the real `fdcare-ingest` into it.
#[must_use]
pub fn budget_negative_case<'a>(
    repo_root: &'a Path,
    case: &str,
    row: &AirlockRow,
    scratch: &Path,
) -> (CallSpec<'a>, ResourceBudget) {
    let mut budget = row.budget.clone();
    let mut spec = control_call(repo_root, scratch);
    match case {
        "stdout" => budget.stdout_max_bytes = 16,
        "schema" => budget.required_keys = vec!["no_such_key".to_owned()],
        "cpu" => {
            // Below one 10 ms scheduler tick, so any accounted CPU time trips it.
            budget.cpu_ms = 5;
            spec = stdin_call(repo_root, scratch, CPU_FILL_BYTES);
        }
        "memory" => {
            budget.memory_bytes = 16 << 20;
            spec = stdin_call(repo_root, scratch, MEMORY_FILL_BYTES);
        }
        "deadline" => {
            budget.deadline_ms = 400;
            spec = stdin_call(repo_root, scratch, 0);
        }
        _ => {}
    }
    (spec, budget)
}

/// Run one planted negative; `Err` is the refusal it must produce, `Ok` means it was not refused
/// (a failure of the audit).
pub fn run_negative_case(repo_root: &Path, case: &str) -> Result<(), AirlockFailure> {
    let rows = parse_airlock_rows(repo_root)?;
    let row = rows
        .iter()
        .find(|r| r.bin == INGEST_BIN)
        .cloned()
        .ok_or_else(|| row_failure("no airlock row for fdcare-ingest"))?;
    // The binary and producer plants launch a real child, as do the budget
    // cases. Refuse a stale input tree before building or executing any of them.
    if PLANTED_AIRLOCK_CASES.contains(&case) && !matches!(case, "second-bin" | "closure-digest") {
        check_bins_have_rows(repo_root, &rows)?;
        verify_row_digests(repo_root, &row)?;
    }
    match case {
        "second-bin" => {
            let tmp = scratch_dir("second-bin");
            copy_for_second_bin(repo_root, &tmp)
                .map_err(|e| row_failure(format!("plant failed: {e}")))?;
            let planted_rows = parse_airlock_rows(&tmp)?;
            check_bins_have_rows(&tmp, &planted_rows).map(|_| ())
        }
        "closure-digest" => {
            let mut bad = row;
            bad.producer = Digest32::blake3(b"planted:not-the-closure").to_hex();
            verify_row_digests(repo_root, &bad).map(|_| ())
        }
        "producer-digest" => {
            // The real admitted binary runs its control call under the row's budget; its gate
            // crossing is then checked against a producer that is not the one it was built with.
            let bin = build_admitted_binary(repo_root)?;
            let scratch = scratch_dir(case);
            let mut spec = control_call(repo_root, &scratch);
            spec.expect_binary = Some(file_digest_hex(&bin)?);
            let control = run_airlocked(&bin, &spec, &row.budget)?;
            let other_build = Digest32::blake3(b"fdcare-ingest:another-build").to_hex();
            verify_control_producer(&scratch, &control.stdout, &other_build).map(|_| ())
        }
        "binary-digest" | "stdout" | "schema" | "cpu" | "memory" | "deadline" => {
            let bin = build_admitted_binary(repo_root)?;
            let scratch = scratch_dir(case);
            let (mut spec, budget) = budget_negative_case(repo_root, case, &row, &scratch);
            if case == "binary-digest" {
                let mut wrong = file_digest_hex(&bin)?;
                let first = if wrong.starts_with('0') { "1" } else { "0" };
                wrong.replace_range(0..1, first);
                spec.expect_binary = Some(wrong);
            }
            run_airlocked(&bin, &spec, &budget).map(|_| ())
        }
        other => Err(row_failure(format!(
            "unknown --planted airlock case '{other}' (expected {})",
            PLANTED_AIRLOCK_CASES.join("|")
        ))),
    }
}

// ============================================================================
// CLI
// ============================================================================

/// Format a Unix epoch second count as `YYYY-MM-DDTHH:MM:SSZ` (Howard Hinnant's civil-from-days).
fn utc_iso8601_from_unix_secs(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn current_utc_timestamp() -> String {
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
        });
    utc_iso8601_from_unix_secs(secs)
}

/// Inputs required to synthesize a validated `FMT-CLOSURE-1` [`ClosureReceipt`] from a clean-dir
/// `--measure --alt-target` measurement.
#[derive(Clone, Debug)]
pub struct ClosureReceiptBuildInput<'a> {
    pub row_id: &'a str,
    pub source_tree_hex: &'a str,
    pub dependency_closure: Digest32,
    pub command_env_key: &'a str,
    pub primary_binary_hex: &'a str,
    pub alt_binary_hex: &'a str,
    pub siblings: &'a [SiblingTree],
    pub origin: &'a str,
    pub commit: &'a str,
    pub retrieved_by: &'a str,
    pub timestamp_utc: &'a str,
    pub remote_fetchable: bool,
    pub host: &'a str,
    pub os_arch: &'a str,
}

/// Construct and strictly validate a `FMT-CLOSURE-1` [`ClosureReceipt`] from a primary + clean-dir
/// `--alt-target` measurement. Refuses `FDCARE-REF-529` (`ClosureNotReproducible`, fix
/// `"archive the gap"`) if the clean-directory rebuild differs from the primary binary.
pub fn build_closure_receipt_from_measurement(
    input: &ClosureReceiptBuildInput<'_>,
) -> Result<ClosureReceipt, AirlockFailure> {
    let source_tree = Digest32::from_hex(input.source_tree_hex)
        .map_err(|e| AirlockFailure::unavailable(format!("invalid source_tree digest: {e}")))?;
    let primary_binary = Digest32::from_hex(input.primary_binary_hex)
        .map_err(|e| AirlockFailure::unavailable(format!("invalid binary digest: {e}")))?;
    let alt_binary = Digest32::from_hex(input.alt_binary_hex)
        .map_err(|e| AirlockFailure::unavailable(format!("invalid alt-target binary digest: {e}")))?;
    let mut sibling_trees = Vec::with_capacity(input.siblings.len());
    for s in input.siblings {
        let blake3 = Digest32::from_hex(&s.digest)
            .map_err(|e| AirlockFailure::unavailable(format!("invalid sibling digest: {e}")))?;
        sibling_trees.push(SiblingTreeDigest {
            name: s.path.clone(),
            blake3,
        });
    }
    sibling_trees.sort();
    let receipt = ClosureReceipt {
        row: input.row_id.to_owned(),
        source_tree,
        dependency_closure: input.dependency_closure,
        command_env: Digest32::blake3(input.command_env_key.as_bytes()),
        output: primary_binary,
        sibling_trees,
        retrieval: RetrievalReceipt {
            origin: input.origin.to_owned(),
            commit: input.commit.to_owned(),
            retrieved_by: input.retrieved_by.to_owned(),
            retrieved_at: input.timestamp_utc.to_owned(),
            remote_fetchable: input.remote_fetchable,
            archive_blake3: source_tree,
        },
        rebuilt_on: RebuildAttestation {
            host: input.host.to_owned(),
            os_arch: input.os_arch.to_owned(),
            rebuilt_at: input.timestamp_utc.to_owned(),
            clean_dir: true,
            output_blake3: alt_binary,
        },
    };
    receipt
        .validate()
        .map_err(AirlockFailure::from_closure_receipt)?;
    Ok(receipt)
}

/// `xtask check-airlock --measure`: print the facts a row must record, computed from the live tree
/// (closure and sibling digests, the built binary's digest and build environment, and one control
/// call run under a deliberately generous budget so its measurements can size the row's budget).
pub fn measure_facts(repo_root: &Path, alt_target: bool) -> Result<String, AirlockFailure> {
    measure_facts_with_receipt(repo_root, alt_target, None)
}

/// Return true only when `origin` is a genuinely remote git URL (never a local path or `file://`).
fn is_remote_git_url(origin: &str) -> bool {
    let trimmed = origin.trim();
    trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("ssh://")
        || trimmed.starts_with("git://")
        || (!trimmed.starts_with('/')
            && !trimmed.starts_with('.')
            && !trimmed.starts_with("file://")
            && trimmed.split_once(':').is_some_and(|(lhs, rhs)| {
                lhs.contains('@')
                    && !lhs.contains('/')
                    && !lhs.contains('\\')
                    && !rhs.is_empty()
            }))
}

/// Refuse to emit a `FMT-CLOSURE-1` receipt pinned to `HEAD` when any ingest closure source file
/// has uncommitted changes in the working tree (P-9 / ADR-SUB-08 provenance integrity).
fn ensure_clean_closure_git_inputs(repo_root: &Path) -> Result<(), AirlockFailure> {
    let output = Command::new("git")
        .args([
            "status",
            "--porcelain",
            "--",
            "closures/ingest",
            "crates/fdcare-core",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
        ])
        .current_dir(repo_root)
        .output()
        .map_err(|e| AirlockFailure::unavailable(format!("git status check failed: {e}")))?;
    if !output.status.success() {
        return Err(AirlockFailure::unavailable(format!(
            "git status exited {:?} while checking closure cleanliness",
            output.status.code()
        )));
    }
    let dirty = String::from_utf8_lossy(&output.stdout);
    let dirty_lines: Vec<&str> = dirty.lines().filter(|l| !l.trim().is_empty()).collect();
    if !dirty_lines.is_empty() {
        return Err(AirlockFailure::from_closure_receipt(
            ClosureReceiptError {
                code: "FDCARE-REF-513",
                exit_code: 6,
                fix: "xtask stack drift",
                detail: format!(
                    "refusing to emit FMT-CLOSURE-1 pinned to HEAD while closure inputs are dirty: {}",
                    dirty_lines.join(", ")
                ),
            },
        ));
    }
    Ok(())
}

/// `xtask check-airlock --measure [--alt-target [--emit-closure-receipt PATH]]`: measure the live
/// ingest closure and optionally emit a clean-dir validated `FMT-CLOSURE-1` receipt TOML.
pub fn measure_facts_with_receipt(
    repo_root: &Path,
    alt_target: bool,
    emit_receipt: Option<&Path>,
) -> Result<String, AirlockFailure> {
    if let Some(receipt_path) = emit_receipt {
        if !alt_target {
            return Err(AirlockFailure::not_on_allowlist(
                "closure-receipt",
                "--emit-closure-receipt requires --alt-target for a clean-directory rebuild",
            ));
        }
        crate::stack::validate_writable_output_path(receipt_path)
            .map_err(|e| AirlockFailure::not_on_allowlist("closure-receipt", e))?;
        ensure_clean_closure_git_inputs(repo_root)?;
    }
    let closure = crate::stack::compute_ingest_closure_digest(repo_root)
        .map_err(|f| AirlockFailure::unavailable(format!("source closure: {}", f.detail)))?
        .to_hex();
    let siblings = current_sibling_trees(repo_root);
    let bin = build_admitted_binary(repo_root)?;
    let env = current_build_env(repo_root);
    let digest = file_digest_hex(&bin)?;
    let alt_digest = if alt_target {
        let dir = scratch_dir("alt-target");
        let alt_bin = build_admitted_binary_into(repo_root, &dir)?;
        Some(file_digest_hex(&alt_bin)?)
    } else {
        None
    };
    let alt = match alt_digest {
        Some(ref d) => format!(",\"binary_alt_target\":\"{d}\""),
        None => String::new(),
    };
    let wide = ResourceBudget {
        stdout_max_bytes: 64 << 20,
        stderr_max_bytes: 64 << 20,
        line_max_bytes: 64 << 20,
        max_lines: 1 << 20,
        schema: SCHEMA_NDJSON_OBJECT.to_owned(),
        required_keys: Vec::new(),
        cpu_ms: 3_600_000,
        memory_bytes: 64 << 30,
        deadline_ms: 3_600_000,
    };
    let scratch = scratch_dir("measure");
    let control = run_airlocked(&bin, &control_call(repo_root, &scratch), &wide)?;
    let receipt_json_extra = if let Some(receipt_path) = emit_receipt {
        if control.exit_code != Some(0) || control.lines == 0 {
            return Err(AirlockFailure::unavailable(format!(
                "refusing to emit FMT-CLOSURE-1: control call exited {:?} with {} stdout lines",
                control.exit_code, control.lines
            )));
        }
        let alt_hex = alt_digest.as_deref().ok_or_else(|| {
            AirlockFailure::unavailable("missing --alt-target digest for closure receipt")
        })?;
        let rows = parse_airlock_rows(repo_root)?;
        let row = rows
            .iter()
            .find(|r| r.bin == INGEST_BIN)
            .ok_or_else(|| row_failure("no active airlock row for fdcare-ingest"))?;
        let lock_bytes = fs::read(repo_root.join("closures/ingest/Cargo.lock")).map_err(|e| {
            AirlockFailure::unavailable(format!("cannot read closures/ingest/Cargo.lock: {e}"))
        })?;
        let dependency_closure = Digest32::blake3(&lock_bytes);
        let commit = command_stdout(
            Command::new("git")
                .args(["rev-parse", "HEAD"])
                .current_dir(repo_root),
        )
        .unwrap_or_default();
        let origin_raw = command_stdout(
            Command::new("git")
                .args(["remote", "get-url", "origin"])
                .current_dir(repo_root),
        );
        let (origin, remote_fetchable) = match origin_raw.filter(|s| !s.is_empty()) {
            Some(url) => {
                let remote = is_remote_git_url(&url);
                (url, remote)
            }
            None => (repo_root.display().to_string(), false),
        };
        let os_arch = env
            .name
            .split_whitespace()
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown");
        let ts = current_utc_timestamp();
        let receipt = build_closure_receipt_from_measurement(&ClosureReceiptBuildInput {
            row_id: &row.id,
            source_tree_hex: &closure,
            dependency_closure,
            command_env_key: &env.key(),
            primary_binary_hex: &digest,
            alt_binary_hex: alt_hex,
            siblings: &siblings,
            origin: &origin,
            commit: &commit,
            retrieved_by: "xtask-check-airlock-measure",
            timestamp_utc: &ts,
            remote_fetchable,
            host: &env.hostname,
            os_arch,
        })?;
        crate::stack::validate_writable_output_path(receipt_path)
            .map_err(|e| AirlockFailure::not_on_allowlist("closure-receipt", e))?;
        if let Some(parent) = receipt_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| {
                AirlockFailure::unavailable(format!("cannot create {}: {e}", parent.display()))
            })?;
        }
        fs::write(receipt_path, receipt.to_canonical_toml()).map_err(|e| {
            AirlockFailure::unavailable(format!("cannot write {}: {e}", receipt_path.display()))
        })?;
        format!(
            ",\"closure_receipt_path\":\"{}\",\"closure_receipt_digest\":\"{}\"",
            json_escape(&receipt_path.display().to_string()),
            receipt.canonical_digest().to_hex()
        )
    } else {
        String::new()
    };
    let mut s = String::new();
    let _ = write!(
        s,
        "{{\"verification_scope\":\"build-measurement\",\"artifact_admission\":false,\"binary_pin_verified\":false,\"producer_kind\":\"source-fingerprint\",\"closure_receipt_verified\":false,\"independent_receipts_verified\":false,\"closure\":\"{closure}\",\"siblings\":[{}],\"binary\":\"{digest}\"{alt}{receipt_json_extra},\"build_env\":\"{}\",\"build_host\":\"{}\",\"control\":{{\"exit\":{},\"stdout_bytes\":{},\"lines\":{},\"elapsed_ms\":{},\"peak_rss_bytes\":{},\"peak_cpu_ms\":{},\"samples\":{}}}}}",
        siblings
            .iter()
            .map(|t| format!("{{\"path\":\"{}\",\"digest\":\"{}\"}}", t.path, t.digest))
            .collect::<Vec<_>>()
            .join(","),
        json_escape(&env.key()),
        json_escape(&env.hostname),
        control.exit_code.unwrap_or(-1),
        control.stdout.len(),
        control.lines,
        control.elapsed_ms,
        control.peak_rss_bytes,
        control.peak_cpu_ms,
        control.samples
    );
    Ok(s)
}

/// Execute `xtask check-airlock [--json [--stable]] [--planted <case>] [--measure [--alt-target [--emit-closure-receipt <FILE>]]]`.
pub fn execute_check_airlock_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    if args.first().is_some_and(|s| s == "--inputs-only") {
        return crate::stack::readmission::execute(args, repo_root);
    }
    let mut json = false;
    let mut planted: Option<String> = None;
    let mut measure = false;
    let mut stable = false;
    let mut alt_target = false;
    let mut verify_control = false;
    let mut emit_receipt: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--verify-control" => {
                if verify_control {
                    return (2, String::new(), "duplicate --verify-control\n".to_owned());
                }
                verify_control = true;
                i += 1;
            }
            "--measure" => {
                if measure {
                    return (2, String::new(), "duplicate --measure\n".to_owned());
                }
                measure = true;
                i += 1;
            }
            "--alt-target" => {
                if alt_target {
                    return (2, String::new(), "duplicate --alt-target\n".to_owned());
                }
                alt_target = true;
                i += 1;
            }
            "--emit-closure-receipt" => {
                if emit_receipt.is_some() {
                    return (2, String::new(), "duplicate --emit-closure-receipt\n".to_owned());
                }
                let Some(path) = args
                    .get(i + 1)
                    .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                else {
                    return (
                        2,
                        String::new(),
                        "missing output file path after --emit-closure-receipt\n".to_owned(),
                    );
                };
                emit_receipt = Some(PathBuf::from(path));
                i += 2;
            }
            "--stable" => {
                if stable {
                    return (2, String::new(), "duplicate --stable\n".to_owned());
                }
                stable = true;
                i += 1;
            }
            "--json" => {
                if json {
                    return (2, String::new(), "duplicate --json\n".to_owned());
                }
                json = true;
                i += 1;
            }
            "--planted" => {
                if planted.is_some() {
                    return (2, String::new(), "duplicate --planted\n".to_owned());
                }
                let Some(case) = args
                    .get(i + 1)
                    .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                else {
                    return (
                        2,
                        String::new(),
                        format!(
                            "missing planted case (expected {})\n",
                            PLANTED_AIRLOCK_CASES.join("|")
                        ),
                    );
                };
                planted = Some(case.clone());
                i += 2;
            }
            "-h" | "--help" | "help" => {
                return (
                    0,
                    format!(
                        "Usage: xtask check-airlock [--json [--stable]] [--planted <{}>] [--measure [--alt-target [--verify-control | --emit-closure-receipt <FILE>]]]\n",
                        PLANTED_AIRLOCK_CASES.join("|")
                    ),
                    String::new(),
                );
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("unknown flag '{other}' for `xtask check-airlock`\n"),
                );
            }
        }
    }
    if verify_control && (!measure || !alt_target || emit_receipt.is_some() || planted.is_some()) {
        return (
            2,
            String::new(),
            "--verify-control requires --measure --alt-target without a plant or receipt\n".into(),
        );
    }
    if emit_receipt.is_some() && (!measure || !alt_target) {
        return (
            2,
            String::new(),
            "--emit-closure-receipt requires --measure --alt-target\n".to_owned(),
        );
    }
    if emit_receipt.is_some() && planted.is_some() {
        return (
            2,
            String::new(),
            "--emit-closure-receipt cannot be combined with --planted\n".to_owned(),
        );
    }
    if alt_target && !measure {
        return (
            2,
            String::new(),
            "--alt-target requires --measure\n".to_owned(),
        );
    }
    if measure && planted.is_some() {
        return (
            2,
            String::new(),
            "--measure cannot be combined with --planted\n".to_owned(),
        );
    }
    if measure {
        let resolved_receipt = emit_receipt.map(|p| {
            if p.is_absolute() {
                p
            } else {
                repo_root.join(p)
            }
        });
        let result = if verify_control {
            owner::measure_and_replay(repo_root)
        } else {
            measure_facts_with_receipt(repo_root, alt_target, resolved_receipt.as_deref())
        };
        return match result {
            Ok(j) => (0, format!("{j}\n"), String::new()),
            Err(f) => (
                f.exit_code,
                format!("{}\n", f.to_json(None)),
                format!("{f}\n"),
            ),
        };
    }
    if let Some(case) = planted {
        return match run_negative_case(repo_root, &case) {
            Err(f) => (
                f.exit_code,
                format!("{}\n", f.to_json(Some(&case))),
                format!("{f}\n"),
            ),
            Ok(()) => {
                let f = AirlockFailure::not_on_allowlist(
                    "planted-not-refused",
                    format!("planted defect '{case}' unexpectedly passed audit:ingest-airlock"),
                );
                (
                    f.exit_code,
                    format!("{}\n", f.to_json(Some(&case))),
                    format!("{f}\n"),
                )
            }
        };
    }
    match check_ingest_airlock(repo_root) {
        Ok(rep) => {
            if json {
                (0, format!("{}\n", rep.to_json(stable)), String::new())
            } else {
                (0, format!("{}\n", rep.summary_line()), String::new())
            }
        }
        Err(f) => (
            f.exit_code,
            format!("{}\n", f.to_json(None)),
            format!("{f}\n"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::e2e::log::JsonValue;
    use crate::e2e::run::resolve_or_build_fdcare_ingest_bin;

    fn json_str<'a>(v: &'a JsonValue, key: &str) -> Option<&'a str> {
        v.as_object()
            .and_then(|m| m.get(key))
            .and_then(JsonValue::as_str)
    }

    fn crossing_scratch(producer: &str) -> (PathBuf, String) {
        let scratch = scratch_dir("producer-binding-test");
        let path = scratch.join(CONTROL_GATE_CROSSING);
        fs::create_dir_all(path.parent().expect("gate dir")).expect("mkdir gate");
        let text = format!(
            "{{\"format\":\"FMT-CROSS-1\",\"contract\":{{\"producer\":\"{producer}\"}}}}\n"
        );
        fs::write(&path, &text).expect("write crossing");
        let stdout = format!(
            "{{\"ok\":true,\"gate_manifest_blake3\":\"{}\"}}\n",
            Digest32::blake3(text.as_bytes()).to_hex()
        );
        (scratch, stdout)
    }

    #[test]
    fn control_producer_binding_accepts_the_row_producer_and_refuses_swap_tamper_and_absence() {
        let producer = Digest32::blake3(b"built closure").to_hex();
        let (scratch, stdout) = crossing_scratch(&producer);
        assert_eq!(
            verify_control_producer(&scratch, stdout.as_bytes(), &producer).unwrap(),
            producer
        );

        let swapped = Digest32::blake3(b"another build").to_hex();
        let e = verify_control_producer(&scratch, stdout.as_bytes(), &swapped).unwrap_err();
        assert_eq!(
            (e.code, e.limit, e.exit_code),
            ("FDCARE-REF-514", "producer", 8)
        );

        // A crossing rewritten after the call no longer matches the digest the call reported.
        let path = scratch.join(CONTROL_GATE_CROSSING);
        let tampered = fs::read_to_string(&path)
            .unwrap()
            .replace(&producer, &swapped);
        fs::write(&path, tampered).unwrap();
        let e = verify_control_producer(&scratch, stdout.as_bytes(), &swapped).unwrap_err();
        assert_eq!((e.code, e.limit), ("FDCARE-REF-514", "producer"));
        assert!(e.detail.contains("reported"), "{}", e.detail);

        let empty = scratch_dir("producer-binding-absent");
        let e = verify_control_producer(&empty, stdout.as_bytes(), &producer).unwrap_err();
        assert_eq!((e.code, e.limit), ("FDCARE-REF-514", "producer"));
        let e = verify_control_producer(&scratch, b"{\"ok\":true}", &producer).unwrap_err();
        assert_eq!(e.limit, "producer");
        let _ = fs::remove_dir_all(&scratch);
        let _ = fs::remove_dir_all(&empty);
    }

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("repo root")
            .to_path_buf()
    }

    fn live_row() -> AirlockRow {
        parse_airlock_rows(&repo_root())
            .expect("rows parse")
            .into_iter()
            .find(|r| r.bin == INGEST_BIN)
            .expect("ingest row")
    }

    fn sh_budget() -> ResourceBudget {
        ResourceBudget {
            stdout_max_bytes: 4096,
            stderr_max_bytes: 4096,
            line_max_bytes: 1024,
            max_lines: 8,
            schema: SCHEMA_NDJSON_OBJECT.to_owned(),
            required_keys: vec![],
            cpu_ms: 60_000,
            memory_bytes: 1 << 30,
            deadline_ms: 20_000,
        }
    }

    fn sh(script: &str) -> CallSpec<'static> {
        CallSpec {
            args: vec!["-c".to_owned(), script.to_owned()],
            ..CallSpec::default()
        }
    }

    #[test]
    fn row_parses_with_every_limit_bounded_and_receipts_open() {
        let row = live_row();
        assert_eq!(row.lane, "ingest");
        assert_eq!(row.effect, EffectClass::Pure);
        assert_eq!(row.closure, row.producer);
        assert!(row.receipts.is_empty(), "no independent receipt exists yet");
        assert!(row.budget.cpu_ms > 0 && row.budget.deadline_ms > 0 && row.budget.memory_bytes > 0);
        assert_eq!(row.budget.schema, SCHEMA_NDJSON_OBJECT);
    }

    #[test]
    fn closure_digest_is_recomputed_and_matches_the_row() {
        let row = live_row();
        let computed = verify_row_digests(&repo_root(), &row).expect("row digests verify");
        assert_eq!(computed, row.closure);
    }

    #[test]
    fn closure_digest_not_equal_to_producer_refuses_514() {
        let mut row = live_row();
        row.producer = Digest32::blake3(b"somebody else").to_hex();
        let err = verify_row_digests(&repo_root(), &row).expect_err("must refuse");
        assert_eq!(
            (err.code, err.exit_code, err.limit),
            ("FDCARE-REF-514", 8, "closure")
        );
        assert_eq!(err.fix, "rebuild at the pin");
    }

    #[test]
    fn stale_closure_or_sibling_digest_refuses_514() {
        let mut row = live_row();
        row.closure = Digest32::blake3(b"stale").to_hex();
        row.producer = row.closure.clone();
        assert_eq!(
            verify_row_digests(&repo_root(), &row)
                .expect_err("stale closure")
                .code,
            "FDCARE-REF-514"
        );
        let mut row = live_row();
        row.sibling_trees[0].digest = Digest32::blake3(b"stale core").to_hex();
        assert_eq!(
            verify_row_digests(&repo_root(), &row)
                .expect_err("stale sibling")
                .code,
            "FDCARE-REF-514"
        );
        let mut row = live_row();
        row.sibling_trees.clear();
        assert_eq!(
            verify_row_digests(&repo_root(), &row)
                .expect_err("unrecorded sibling")
                .code,
            "FDCARE-REF-514"
        );
    }

    #[test]
    fn ingest_bins_all_have_rows_and_a_planted_second_bin_refuses_524() {
        let root = repo_root();
        let rows = parse_airlock_rows(&root).expect("rows");
        assert_eq!(
            check_bins_have_rows(&root, &rows).expect("clean"),
            vec![INGEST_BIN.to_owned()]
        );
        let err = run_negative_case(&root, "second-bin").expect_err("second bin must refuse");
        assert_eq!(
            (err.code, err.exit_code, err.limit),
            ("FDCARE-REF-524", 8, "second-bin")
        );
        assert!(
            err.detail.contains("fdcare-ingest-shadow"),
            "{}",
            err.detail
        );
        assert_eq!(err.fix, "wait, or draft an amendment");
    }

    #[test]
    fn planted_second_bin_through_cargo_toml_refuses_524() {
        let tmp = scratch_dir("toml-bin");
        copy_for_second_bin(&repo_root(), &tmp).expect("copy");
        fs::remove_file(tmp.join("closures/ingest/src/bin/fdcare-ingest-shadow.rs")).ok();
        fs::remove_dir(tmp.join("closures/ingest/src/bin")).ok();
        let manifest = tmp.join("closures/ingest/Cargo.toml");
        let mut text = fs::read_to_string(&manifest).expect("manifest");
        text.push_str("\n[[bin]]\nname = \"fdcare-ingest-second\"\npath = \"src/main.rs\"\n");
        fs::write(&manifest, text).expect("write");
        let rows = parse_airlock_rows(&tmp).expect("rows");
        let err = check_bins_have_rows(&tmp, &rows).expect_err("second [[bin]]");
        assert_eq!(err.code, "FDCARE-REF-524");
        assert!(err.detail.contains("fdcare-ingest-second"));
    }

    #[test]
    fn row_with_a_zero_limit_or_unknown_schema_is_not_a_row() {
        let tmp = scratch_dir("zero-limit");
        fs::create_dir_all(tmp.join("registries")).expect("dir");
        let live = fs::read_to_string(repo_root().join(AIRLOCKS_REGISTRY)).expect("read");
        let broken = live.replace("deadline_ms = 120000", "deadline_ms = 0");
        fs::write(tmp.join(AIRLOCKS_REGISTRY), broken).expect("write");
        let err = parse_airlock_rows(&tmp).expect_err("zero deadline");
        assert_eq!(err.code, "FDCARE-REF-524");
        let unknown = live.replace(SCHEMA_NDJSON_OBJECT, "free-text");
        fs::write(tmp.join(AIRLOCKS_REGISTRY), unknown).expect("write");
        assert_eq!(
            parse_airlock_rows(&tmp).expect_err("schema").code,
            "FDCARE-REF-524"
        );
    }

    #[test]
    fn supervisor_passes_clean_ndjson_and_reports_measurements() {
        let out = run_airlocked(
            Path::new("/bin/sh"),
            &sh("printf '{\"ok\":true}\\n{\"ok\":false}\\n'"),
            &sh_budget(),
        )
        .expect("clean call");
        assert_eq!(out.exit_code, Some(0));
        assert_eq!(out.lines, 2);
        assert_eq!(out.stdout, b"{\"ok\":true}\n{\"ok\":false}\n");
    }

    #[test]
    fn supervisor_refuses_stdout_overrun_and_withholds_output() {
        let mut b = sh_budget();
        b.stdout_max_bytes = 64;
        let err = run_airlocked(
            Path::new("/bin/sh"),
            &sh("i=0; while [ $i -lt 400 ]; do printf '{\"a\":1}\\n'; i=$((i+1)); done"),
            &b,
        )
        .expect_err("stdout overrun");
        assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "stdout"));
    }

    #[test]
    fn supervisor_refuses_overlong_line_and_too_many_lines() {
        let mut b = sh_budget();
        b.line_max_bytes = 16;
        let err = run_airlocked(
            Path::new("/bin/sh"),
            &sh("printf '{\"key\":\"0123456789abcdefghij\"}\\n'"),
            &b,
        )
        .expect_err("long line");
        assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "line"));
        let mut b = sh_budget();
        b.max_lines = 2;
        let err = run_airlocked(Path::new("/bin/sh"), &sh("printf '{}\\n{}\\n{}\\n'"), &b)
            .expect_err("line count");
        assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "lines"));
    }

    #[test]
    fn supervisor_refuses_schema_violations() {
        for (script, why) in [
            ("echo not-json", "not JSON"),
            ("echo '[1,2]'", "JSON array"),
            ("echo '{\"ok\":true}'; echo oops", "second line"),
            ("printf '\\377\\n'", "not UTF-8"),
        ] {
            let err =
                run_airlocked(Path::new("/bin/sh"), &sh(script), &sh_budget()).expect_err(why);
            assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "schema"), "{why}");
        }
        let mut b = sh_budget();
        b.required_keys = vec!["command".to_owned()];
        let err = run_airlocked(Path::new("/bin/sh"), &sh("echo '{\"ok\":true}'"), &b)
            .expect_err("missing required key");
        assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "schema"));
    }

    #[test]
    fn supervisor_kills_on_deadline() {
        let mut b = sh_budget();
        b.deadline_ms = 250;
        let t = Instant::now();
        let err =
            run_airlocked(Path::new("/bin/sh"), &sh("exec sleep 30"), &b).expect_err("deadline");
        assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "deadline"));
        assert!(
            t.elapsed() < Duration::from_secs(10),
            "child must be killed, not awaited"
        );
    }

    #[test]
    fn supervisor_kills_on_sampled_memory_and_cpu_overrun() {
        let mut b = sh_budget();
        b.memory_bytes = 64 * 1024;
        let err =
            run_airlocked(Path::new("/bin/sh"), &sh("exec sleep 30"), &b).expect_err("memory");
        assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "memory"));
        let mut b = sh_budget();
        b.cpu_ms = 30;
        let err = run_airlocked(
            Path::new("/bin/sh"),
            &sh("i=0; while [ $i -lt 100000000 ]; do i=$((i+1)); done"),
            &b,
        )
        .expect_err("cpu");
        assert_eq!((err.code, err.limit), ("FDCARE-REF-524", "cpu"));
    }

    #[test]
    fn supervisor_refuses_a_binary_that_is_not_the_admitted_one_before_it_starts() {
        let mut spec = sh("echo '{}'");
        spec.expect_binary = Some(Digest32::blake3(b"not /bin/sh").to_hex());
        let err = run_airlocked(Path::new("/bin/sh"), &spec, &sh_budget()).expect_err("digest");
        assert_eq!(
            (err.code, err.exit_code, err.limit),
            ("FDCARE-REF-514", 8, "binary")
        );
        spec.expect_binary = Some(file_digest_hex(Path::new("/bin/sh")).expect("digest"));
        run_airlocked(Path::new("/bin/sh"), &spec, &sh_budget()).expect("the admitted digest runs");
    }

    #[test]
    fn supervisor_refuses_an_absent_binary_515() {
        let err = run_airlocked(
            Path::new("/nonexistent/fdcare-ingest"),
            &CallSpec::default(),
            &sh_budget(),
        )
        .expect_err("absent");
        assert_eq!((err.code, err.exit_code), ("FDCARE-REF-515", 5));
    }

    #[test]
    fn binary_digest_is_compared_only_in_the_admitted_environment_on_a_reproducing_host() {
        let mut row = live_row();
        row.build_env = "env-a".to_owned();
        row.build_hosts = vec!["host-1".to_owned(), "host-2".to_owned()];
        let env = |name: &str, host: &str| BuildEnv {
            name: name.to_owned(),
            hostname: host.to_owned(),
        };
        assert!(env("env-a", "host-1").comparable_with(&row));
        assert!(env("env-a", "host-2").comparable_with(&row));
        assert!(
            !env("env-a", "host-3").comparable_with(&row),
            "unobserved host"
        );
        assert!(
            !env("env-b", "host-1").comparable_with(&row),
            "other toolchain"
        );
    }

    #[test]
    fn ps_time_formats_parse() {
        assert_eq!(parse_ps_time_ms("0:00.05"), Some(50));
        assert_eq!(parse_ps_time_ms("1:02.50"), Some(62_500));
        assert_eq!(parse_ps_time_ms("1:02:03"), Some(3_723_000));
        assert_eq!(parse_ps_time_ms("0:07"), Some(7_000));
    }

    /// Calls of the real binary stream large inputs and are sampled; run them one at a time.
    static REAL_BIN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn real_bin() -> (PathBuf, std::sync::MutexGuard<'static, ()>) {
        let guard = REAL_BIN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let bin = resolve_or_build_fdcare_ingest_bin(&repo_root()).expect("build fdcare-ingest");
        (bin, guard)
    }

    #[test]
    fn real_ingest_control_call_runs_within_the_row_budget() {
        let root = repo_root();
        let scratch = scratch_dir("ut-control");
        let (bin, _guard) = real_bin();
        let out = run_airlocked(&bin, &control_call(&root, &scratch), &live_row().budget)
            .expect("real control call within budget");
        assert_eq!(out.exit_code, Some(0));
        assert!(out.lines >= 1);
        let v = parse_json(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .expect("line"),
        )
        .expect("json");
        assert_eq!(json_str(&v, "command"), Some("check-fault"));
        assert_eq!(json_str(&v, "phase"), Some("pass"));
    }

    fn planted_real(case: &str) -> AirlockFailure {
        let root = repo_root();
        let (bin, _guard) = real_bin();
        let scratch = scratch_dir(&format!("ut-{case}"));
        let (spec, budget) = budget_negative_case(&root, case, &live_row(), &scratch);
        let failure =
            run_airlocked(&bin, &spec, &budget).expect_err("planted negative must refuse");
        if matches!(case, "cpu" | "memory" | "deadline") {
            assert!(
                fs::read_dir(&scratch)
                    .expect("existing scratch store")
                    .next()
                    .is_none(),
                "{case}: verify must leave the empty store untouched"
            );
        }
        failure
    }

    #[test]
    fn real_ingest_stdout_overrun_refuses_524() {
        let e = planted_real("stdout");
        assert_eq!(
            (e.code, e.exit_code, e.limit),
            ("FDCARE-REF-524", 8, "stdout"),
            "{e}"
        );
    }

    #[test]
    fn real_ingest_schema_violation_refuses_524() {
        let e = planted_real("schema");
        assert_eq!(
            (e.code, e.exit_code, e.limit),
            ("FDCARE-REF-524", 8, "schema"),
            "{e}"
        );
    }

    #[test]
    fn real_ingest_cpu_overrun_refuses_524() {
        let e = planted_real("cpu");
        assert_eq!(
            (e.code, e.exit_code, e.limit),
            ("FDCARE-REF-524", 8, "cpu"),
            "{e}"
        );
    }

    #[test]
    fn real_ingest_memory_overrun_refuses_524() {
        let e = planted_real("memory");
        assert_eq!(
            (e.code, e.exit_code, e.limit),
            ("FDCARE-REF-524", 8, "memory"),
            "{e}"
        );
    }

    #[test]
    fn real_ingest_deadline_overrun_refuses_524() {
        let e = planted_real("deadline");
        assert_eq!(
            (e.code, e.exit_code, e.limit),
            ("FDCARE-REF-524", 8, "deadline"),
            "{e}"
        );
    }

    #[test]
    fn real_ingest_binary_digest_mismatch_refuses_514_before_running() {
        let root = repo_root();
        let (bin, _guard) = real_bin();
        let mut spec = control_call(&root, &scratch_dir("ut-bin"));
        spec.expect_binary = Some(Digest32::blake3(b"a different binary").to_hex());
        let e = run_airlocked(&bin, &spec, &live_row().budget).expect_err("digest mismatch");
        assert_eq!(
            (e.code, e.exit_code, e.limit),
            ("FDCARE-REF-514", 8, "binary")
        );
    }

    #[test]
    fn unknown_planted_case_is_rejected() {
        let (code, _, err) = execute_check_airlock_subcommand(
            &["--planted".to_owned(), "nope".to_owned()],
            &repo_root(),
        );
        assert_eq!(code, 8, "{err}");
    }

    #[test]
    fn closure_receipt_builder_and_emit_cli_enforce_529_and_flags() {
        assert_eq!(utc_iso8601_from_unix_secs(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_iso8601_from_unix_secs(1_796_342_400), "2026-12-04T00:00:00Z");
        assert!(is_remote_git_url("https://github.com/Dicklesworthstone/franken_deathcare.git"));
        assert!(is_remote_git_url("ssh://git@github.com/org/repo.git"));
        assert!(is_remote_git_url("git@github.com:org/repo.git"));
        assert!(!is_remote_git_url("/tmp/local-bare.git"));
        assert!(!is_remote_git_url("../local-bare.git"));
        assert!(!is_remote_git_url("file:///tmp/local-bare.git"));

        let row = live_row();
        let good = build_closure_receipt_from_measurement(&ClosureReceiptBuildInput {
            row_id: &row.id,
            source_tree_hex: &row.closure,
            dependency_closure: Digest32::blake3(b"fdcare:test:ingest-lock"),
            command_env_key: &row.build_env,
            primary_binary_hex: &row.binary,
            alt_binary_hex: &row.binary,
            siblings: &row.sibling_trees,
            origin: "https://github.com/Dicklesworthstone/franken_deathcare.git",
            commit: "8f6820d536fe133fc39d75f9eb3e970caf51fa48",
            retrieved_by: "xtask-check-airlock-measure",
            timestamp_utc: "2026-12-04T09:00:00Z",
            remote_fetchable: true,
            host: "vmi1152480",
            os_arch: "x86_64-unknown-linux-gnu",
        })
        .expect("matching alt-target must build valid FMT-CLOSURE-1 receipt");
        let canonical = good.to_canonical_toml();
        assert_eq!(ClosureReceipt::decode_canonical(&canonical), Ok(good));

        let mismatched_alt = Digest32::blake3(b"non-reproducible-alt-build").to_hex();
        let err = build_closure_receipt_from_measurement(&ClosureReceiptBuildInput {
            row_id: &row.id,
            source_tree_hex: &row.closure,
            dependency_closure: Digest32::blake3(b"fdcare:test:ingest-lock"),
            command_env_key: &row.build_env,
            primary_binary_hex: &row.binary,
            alt_binary_hex: &mismatched_alt,
            siblings: &row.sibling_trees,
            origin: "https://github.com/Dicklesworthstone/franken_deathcare.git",
            commit: "8f6820d536fe133fc39d75f9eb3e970caf51fa48",
            retrieved_by: "xtask-check-airlock-measure",
            timestamp_utc: "2026-12-04T09:00:00Z",
            remote_fetchable: true,
            host: "vmi1152480",
            os_arch: "x86_64-unknown-linux-gnu",
        })
        .expect_err("mismatched alt-target rebuild must refuse 529");
        assert_eq!(
            (err.code, err.name, err.exit_code, err.fix),
            ("FDCARE-REF-529", "ClosureNotReproducible", 8, "archive the gap")
        );

        let root = repo_root();
        assert_eq!(
            execute_check_airlock_subcommand(
                &["--emit-closure-receipt".to_owned(), "out.toml".to_owned()],
                &root
            )
            .0,
            2
        );
        assert_eq!(
            execute_check_airlock_subcommand(
                &[
                    "--measure".to_owned(),
                    "--emit-closure-receipt".to_owned(),
                    "out.toml".to_owned()
                ],
                &root
            )
            .0,
            2
        );
        assert_eq!(
            execute_check_airlock_subcommand(&["--alt-target".to_owned()], &root).0,
            2
        );
        assert_eq!(
            execute_check_airlock_subcommand(&["--json".to_owned(), "--json".to_owned()], &root).0,
            2
        );
        let (c_help, out_help, _) =
            execute_check_airlock_subcommand(&["--help".to_owned()], &root);
        assert_eq!(c_help, 0);
        assert!(out_help.contains("--emit-closure-receipt"), "{out_help}");
    }
}
