//! Stack lock (`FMT-STACK-1`), `xtask stack drift`, `xtask check-cx`, `xtask check-closure`,
//! `GATE-SUB-01`, and `GATE-PIN-BUMP` dry run (plan §29.4–§29.9, App. H.17; `BD-020`).
//!
//! Std-only (`#![forbid(unsafe_code)]`, zero external crates; reuses `fdcare-core::ids::Digest32`,
//! `crate::toml_lite`, `crate::e2e::log::parse_json`, and `crate::workspace` helpers).

#![forbid(unsafe_code)]

pub(crate) mod readmission;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::rights::closure::{
    INGEST_ROOT_INPUTS, INGEST_TREE_INPUTS, ingest_closure_digest, is_ingest_closure_input,
};

use crate::e2e::log::{JsonValue, parse_json};
use crate::toml_lite::{self, Document, Value};
use crate::workspace::{CheckFailure, sha256_hex};

/// Canonical `FMT-STACK-1` schema identifier in `franken-stack.lock`.
pub const STACK_LOCK_SCHEMA: &str = "fdcare.stack_lock/1";

/// Canonical format tag in `franken-stack.lock`.
pub const STACK_LOCK_FORMAT: &str = "FMT-STACK-1";

/// Pinned `asupersync` version under `FD-AS-00` (`ADR-SUB-02`).
pub const PINNED_ASUPERSYNC_VERSION: &str = "0.7.0";

/// Pinned crates.io SHA-256 checksum for `asupersync =0.7.0` (`E102`, `FD-AS-00`).
pub const PINNED_ASUPERSYNC_CHECKSUM: &str =
    "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2";

/// Required `asupersync` features (`ADR-SUB-02`, pin policy `P-3`).
pub const REQUIRED_ASUPERSYNC_FEATURES: &[&str] = &["process", "slim-runtime-profile"];

/// Forbidden `asupersync` features everywhere including dev/test (`P-3`, `E104`).
pub const FORBIDDEN_ASUPERSYNC_FEATURES: &[&str] = &[
    "sqlite",
    "kafka",
    "benchmark-adapters",
    "proc-macros",
    "test-internals",
];

/// Foreign runtime `Cx` / `Budget` tokens forbidden anywhere in the workspace (`INV-CX-4`).
pub const FORBIDDEN_FOREIGN_CX_TOKENS: &[&str] = &[
    "franken_kernel::Cx",
    "franken_kernel::Budget",
    "fs_exec::Cx",
    "fsqlite::Cx",
];

/// `asupersync` runtime symbols confined strictly to `fdcare-runtime` (`INV-CX-1`).
pub const CONFINED_ASUPERSYNC_SYMBOLS: &[&str] = &[
    "asupersync",
    "asupersync::Cx",
    "asupersync::Scope",
    "asupersync::Budget",
    "asupersync::Outcome",
];

/// Maximum number of touched crates allowed by `GATE-PIN-BUMP` (§29.9).
pub const PIN_BUMP_MAX_CRATES: usize = 8;

/// Maximum effort budget in tenths of an agent-day (`10` = `1.0` agent-day; `GATE-PIN-BUMP`).
pub const PIN_BUMP_MAX_AGENT_DAYS_TENTHS: u32 = 10;

/// Sibling git repositories whose pins MUST be full 40-character commit ids (`P-9`).
const GIT_SIBLING_ORIGINS: &[&str] = &["frankensim", "franken_mining", "franken_accounting", "dsr"];

/// Banned direct crate dependencies in the main closure (§29.4).
const BANNED_MAIN_CRATES: &[&str] = &[
    "tokio",
    "rusqlite",
    "libsqlite3-sys",
    "ort",
    "ort-sys",
    "arrow",
    "arrow-array",
    "arrow-schema",
    "parquet",
    "pyo3",
    "pyo3-ffi",
    "openssl",
    "openssl-sys",
    "aws-lc-sys",
    "aws-lc-rs",
    "fsqlite",
    "fastmcp",
    "fastmcp-rust",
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

const BANNED_MAIN_PREFIXES: &[&str] = &[
    "arrow-",
    "pyo3-",
    "fsqlite-",
    "fastmcp-",
    "frankensearch-",
    "fs-",
    "fa-",
];

/// Required `deny.toml` license clarify entries for rider-licensed Consume rows (`ADR-SUB-07`).
const REQUIRED_RIDER_CLARIFY_CRATES: &[&str] = &["asupersync"];

// ============================================================================
// Structured Non-PII Trace Events & Refusals (§29.8)
// ============================================================================

/// Structured decision-point log entry emitted by `xtask::stack` (ids and digests only, zero PII).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackTraceEvent {
    pub event: &'static str,
    pub row_id: Option<String>,
    pub closure: Option<String>,
    pub digest: Option<String>,
    pub refusal_code: Option<&'static str>,
    pub exit_code: Option<i32>,
    pub detail: String,
}

impl StackTraceEvent {
    /// Render as one deterministic single-line JSONL object.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(224);
        out.push_str("{\"event\":\"");
        push_json_escaped(&mut out, self.event);
        out.push_str("\",\"row_id\":");
        push_opt_json_str(&mut out, self.row_id.as_deref());
        out.push_str(",\"closure\":");
        push_opt_json_str(&mut out, self.closure.as_deref());
        out.push_str(",\"digest\":");
        push_opt_json_str(&mut out, self.digest.as_deref());
        out.push_str(",\"refusal_code\":");
        push_opt_json_str(&mut out, self.refusal_code);
        out.push_str(",\"exit_code\":");
        match self.exit_code {
            Some(c) => out.push_str(&c.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Structured refusal from `xtask::stack` matching exact plan §29.8 codes, exits, and fixes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFailure {
    pub code: &'static str,
    pub name: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub row_id: Option<String>,
    pub detail: String,
}

impl StackFailure {
    /// `FDCARE-REF-510` (`RuntimeIdNotUnique`, exit `8`, fix `"drop or airlock it"`).
    #[must_use]
    pub fn runtime_id_not_unique(row_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-510",
            name: "RuntimeIdNotUnique",
            exit_code: 8,
            fix: "drop or airlock it",
            row_id,
            detail: detail.into(),
        }
    }

    /// `FDCARE-REF-511` (`CxOutsideRuntime`, exit `8`, fix `"take KernelCtl"`).
    #[must_use]
    pub fn cx_outside_runtime(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-511",
            name: "CxOutsideRuntime",
            exit_code: 8,
            fix: "take KernelCtl",
            row_id: None,
            detail: detail.into(),
        }
    }

    /// `FDCARE-REF-512` (`BannedDependency`, exit `8`, fix `"its airlock row"`).
    #[must_use]
    pub fn banned_dependency(row_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-512",
            name: "BannedDependency",
            exit_code: 8,
            fix: "its airlock row",
            row_id,
            detail: detail.into(),
        }
    }

    /// `FDCARE-REF-513` (`StackLockDrift`, exit `6`, fix `"xtask stack drift"`).
    #[must_use]
    pub fn stack_lock_drift(row_id: Option<String>, detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-513",
            name: "StackLockDrift",
            exit_code: 6,
            fix: "xtask stack drift",
            row_id,
            detail: detail.into(),
        }
    }

    /// Convert to [`CheckFailure`] for workspace CLI integration.
    #[must_use]
    pub fn into_check_failure(self) -> CheckFailure {
        CheckFailure {
            code: self.code,
            name: self.name,
            exit_code: self.exit_code,
            fix: self.fix,
            detail: match self.row_id {
                Some(row) => format!("[{row}] {}", self.detail),
                None => self.detail,
            },
        }
    }

    /// Render a single refusal as deterministic robot JSON for `xtask` CLI / e2e assertions.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(200);
        out.push_str("{\"ok\":false,\"refusal_code\":\"");
        push_json_escaped(&mut out, self.code);
        out.push_str("\",\"refusal_name\":\"");
        push_json_escaped(&mut out, self.name);
        out.push_str("\",\"exit_code\":");
        out.push_str(&self.exit_code.to_string());
        out.push_str(",\"refusal_fix\":\"");
        push_json_escaped(&mut out, self.fix);
        out.push_str("\",\"row_id\":");
        push_opt_json_str(&mut out, self.row_id.as_deref());
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

impl fmt::Display for StackFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.row_id {
            Some(row) => write!(
                f,
                "{} {} (exit {}, row={row}): {} [fix: {}]",
                self.code, self.name, self.exit_code, self.detail, self.fix
            ),
            None => write!(
                f,
                "{} {} (exit {}): {} [fix: {}]",
                self.code, self.name, self.exit_code, self.detail, self.fix
            ),
        }
    }
}

impl std::error::Error for StackFailure {}

// ============================================================================
// FMT-STACK-1 Model, Parser, P-9 Validator, and Byte-Identical Serializer
// ============================================================================

/// Foundation dependency posture in `franken-stack.lock` (plan §29.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Posture {
    Toolchain,
    Consume,
    Lift,
    Data,
    Airlock,
    Oracle,
    Pattern,
}

impl Posture {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "Toolchain" => Some(Self::Toolchain),
            "Consume" => Some(Self::Consume),
            "Lift" => Some(Self::Lift),
            "Data" => Some(Self::Data),
            "Airlock" => Some(Self::Airlock),
            "Oracle" => Some(Self::Oracle),
            "Pattern" => Some(Self::Pattern),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Toolchain => "Toolchain",
            Self::Consume => "Consume",
            Self::Lift => "Lift",
            Self::Data => "Data",
            Self::Airlock => "Airlock",
            Self::Oracle => "Oracle",
            Self::Pattern => "Pattern",
        }
    }
}

/// Admission lifecycle status for a `franken-stack.lock` row (§29.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RowStatus {
    Candidate,
    Admitted,
}

impl RowStatus {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "candidate" => Some(Self::Candidate),
            "admitted" => Some(Self::Admitted),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Candidate => "candidate",
            Self::Admitted => "admitted",
        }
    }
}

/// `[meta]` header of `franken-stack.lock` (`FMT-STACK-1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackMeta {
    pub schema: String,
    pub format: String,
    pub owner: String,
    pub milestone: String,
}

/// One `[[row]]` entry in `franken-stack.lock` (`FMT-STACK-1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackRow {
    pub id: String,
    pub posture: Posture,
    pub crate_name: Option<String>,
    pub origin: Option<String>,
    pub pin: String,
    pub version: Option<String>,
    pub stable_s0: Option<String>,
    pub checksum: Option<String>,
    pub license_sha256: Option<String>,
    pub default_features: Option<bool>,
    pub features: Vec<String>,
    pub forbidden_features: Vec<String>,
    pub blob_ids: BTreeMap<String, String>,
    pub digest: Option<String>,
    pub path: Option<String>,
    pub binary_path: Option<String>,
    pub binary_digest: Option<String>,
    pub exit_table_path: Option<String>,
    pub exit_table_digest: Option<String>,
    pub source_availability: Option<String>,
    pub closure_receipt: Option<String>,
    pub confined_to: String,
    pub admitted: String,
    pub status: RowStatus,
    pub notes: String,
}

/// Parsed `franken-stack.lock` document (`FMT-STACK-1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackLock {
    pub header_comments: Vec<String>,
    pub meta: StackMeta,
    pub rows: Vec<StackRow>,
}

impl StackLock {
    /// Parse a `FMT-STACK-1` lock file and enforce structural/P-9 pin invariants.
    pub fn parse(raw: &str) -> Result<Self, StackFailure> {
        let mut header_comments = Vec::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                header_comments.push(line.to_owned());
            } else if !trimmed.is_empty() || !header_comments.is_empty() {
                break;
            }
        }

        let doc = toml_lite::parse(raw).map_err(|e| {
            StackFailure::stack_lock_drift(None, format!("failed to parse franken-stack.lock: {e}"))
        })?;

        let meta_tbl = doc.get("meta").and_then(Value::as_table).ok_or_else(|| {
            StackFailure::stack_lock_drift(None, "franken-stack.lock missing [meta] table")
        })?;
        let schema = req_meta_str(meta_tbl, "schema")?;
        let format = req_meta_str(meta_tbl, "format")?;
        let owner = req_meta_str(meta_tbl, "owner")?;
        let milestone = req_meta_str(meta_tbl, "milestone")?;

        if schema != STACK_LOCK_SCHEMA {
            return Err(StackFailure::stack_lock_drift(
                None,
                format!("[meta].schema '{schema}' != expected '{STACK_LOCK_SCHEMA}'"),
            ));
        }
        if format != STACK_LOCK_FORMAT {
            return Err(StackFailure::stack_lock_drift(
                None,
                format!("[meta].format '{format}' != expected '{STACK_LOCK_FORMAT}'"),
            ));
        }

        let raw_rows = doc.get("row").and_then(Value::as_array).ok_or_else(|| {
            StackFailure::stack_lock_drift(None, "franken-stack.lock missing [[row]] entries")
        })?;

        let mut rows = Vec::with_capacity(raw_rows.len());
        let mut seen_ids = BTreeSet::new();

        for (idx, item) in raw_rows.iter().enumerate() {
            let tbl = item.as_table().ok_or_else(|| {
                StackFailure::stack_lock_drift(None, format!("row[{idx}] is not a TOML table"))
            })?;
            let row = parse_stack_row(tbl, idx)?;
            if !seen_ids.insert(row.id.clone()) {
                return Err(StackFailure::stack_lock_drift(
                    Some(row.id.clone()),
                    format!("duplicate stack row id '{}'", row.id),
                ));
            }
            validate_row_pin_policy(&row)?;
            rows.push(row);
        }

        Ok(Self {
            header_comments,
            meta: StackMeta {
                schema,
                format,
                owner,
                milestone,
            },
            rows,
        })
    }

    /// Look up a row by its canonical foundation id (e.g. `"FD-AS-00"`).
    #[must_use]
    pub fn row(&self, id: &str) -> Option<&StackRow> {
        self.rows.iter().find(|r| r.id == id)
    }

    /// Mutable lookup of a row by canonical id (used by `GATE-PIN-BUMP` dry run fixtures).
    pub fn row_mut(&mut self, id: &str) -> Option<&mut StackRow> {
        self.rows.iter_mut().find(|r| r.id == id)
    }

    /// Canonical BLAKE3 digest of this lock's serialized bytes.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        Digest32::blake3(self.to_canonical_toml().as_bytes())
    }

    /// Deterministically serialize this lock to canonical `FMT-STACK-1` TOML.
    ///
    /// Re-parsing and re-serializing the output is guaranteed byte-identical.
    #[must_use]
    pub fn to_canonical_toml(&self) -> String {
        let mut out = String::with_capacity(4096);
        if !self.header_comments.is_empty() {
            for c in &self.header_comments {
                out.push_str(c);
                out.push('\n');
            }
            out.push('\n');
        }
        out.push_str("[meta]\n");
        write_kv_str(&mut out, "schema", &self.meta.schema);
        write_kv_str(&mut out, "format", &self.meta.format);
        write_kv_str(&mut out, "owner", &self.meta.owner);
        write_kv_str(&mut out, "milestone", &self.meta.milestone);

        for row in &self.rows {
            out.push_str("\n[[row]]\n");
            write_kv_str(&mut out, "id", &row.id);
            write_kv_str(&mut out, "posture", row.posture.as_str());
            if let Some(ref c) = row.crate_name {
                write_kv_str(&mut out, "crate", c);
            }
            if let Some(ref o) = row.origin {
                write_kv_str(&mut out, "origin", o);
            }
            write_kv_str(&mut out, "pin", &row.pin);
            if let Some(ref v) = row.version {
                write_kv_str(&mut out, "version", v);
            }
            if let Some(ref s0) = row.stable_s0 {
                write_kv_str(&mut out, "stable_s0", s0);
            }
            if let Some(ref csum) = row.checksum {
                write_kv_str(&mut out, "checksum", csum);
            }
            if let Some(ref lic) = row.license_sha256 {
                write_kv_str(&mut out, "license_sha256", lic);
            }
            if let Some(df) = row.default_features {
                out.push_str("default_features = ");
                out.push_str(if df { "true" } else { "false" });
                out.push('\n');
            }
            if !row.features.is_empty() {
                write_kv_str_array(&mut out, "features", &row.features);
            }
            if !row.forbidden_features.is_empty() {
                write_kv_str_array(&mut out, "forbidden_features", &row.forbidden_features);
            }
            if !row.blob_ids.is_empty() {
                out.push_str("blob_ids = { ");
                for (i, (k, v)) in row.blob_ids.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    write_toml_quoted(&mut out, k);
                    out.push_str(" = ");
                    write_toml_quoted(&mut out, v);
                }
                out.push_str(" }\n");
            }
            if let Some(ref d) = row.digest {
                write_kv_str(&mut out, "digest", d);
            }
            if let Some(ref p) = row.path {
                write_kv_str(&mut out, "path", p);
            }
            if let Some(ref bp) = row.binary_path {
                write_kv_str(&mut out, "binary_path", bp);
            }
            if let Some(ref bd) = row.binary_digest {
                write_kv_str(&mut out, "binary_digest", bd);
            }
            if let Some(ref ep) = row.exit_table_path {
                write_kv_str(&mut out, "exit_table_path", ep);
            }
            if let Some(ref ed) = row.exit_table_digest {
                write_kv_str(&mut out, "exit_table_digest", ed);
            }
            if let Some(ref sa) = row.source_availability {
                write_kv_str(&mut out, "source_availability", sa);
            }
            if let Some(ref cr) = row.closure_receipt {
                write_kv_str(&mut out, "closure_receipt", cr);
            }
            write_kv_str(&mut out, "confined_to", &row.confined_to);
            write_kv_str(&mut out, "admitted", &row.admitted);
            write_kv_str(&mut out, "status", row.status.as_str());
            write_kv_str(&mut out, "notes", &row.notes);
        }
        out
    }
}

fn req_meta_str(tbl: &BTreeMap<String, Value>, field: &str) -> Result<String, StackFailure> {
    tbl.get(field)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            StackFailure::stack_lock_drift(
                None,
                format!("franken-stack.lock [meta] missing non-empty '{field}'"),
            )
        })
}

fn req_row_str(
    tbl: &BTreeMap<String, Value>,
    row_id: Option<&str>,
    field: &str,
) -> Result<String, StackFailure> {
    tbl.get(field)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| {
            StackFailure::stack_lock_drift(
                row_id.map(str::to_owned),
                format!("stack row missing required non-empty '{field}'"),
            )
        })
}

fn opt_row_str(tbl: &BTreeMap<String, Value>, field: &str) -> Option<String> {
    tbl.get(field).and_then(Value::as_str).map(str::to_owned)
}

fn opt_row_str_vec(tbl: &BTreeMap<String, Value>, field: &str) -> Vec<String> {
    tbl.get(field)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_blob_ids_field(
    tbl: &BTreeMap<String, Value>,
    row_id: &str,
) -> Result<BTreeMap<String, String>, StackFailure> {
    let mut out = BTreeMap::new();
    let Some(val) = tbl.get("blob_ids") else {
        return Ok(out);
    };
    match val {
        Value::Table(map) => {
            for (k, v) in map {
                let Some(blob) = v.as_str() else {
                    return Err(StackFailure::stack_lock_drift(
                        Some(row_id.to_owned()),
                        format!("blob_ids['{k}'] must be a 40-char hex string"),
                    ));
                };
                out.insert(k.clone(), blob.to_owned());
            }
        }
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                let Some(s) = item.as_str() else {
                    return Err(StackFailure::stack_lock_drift(
                        Some(row_id.to_owned()),
                        format!("blob_ids[{idx}] must be a string"),
                    ));
                };
                if let Some((path, blob)) = s.split_once('=') {
                    out.insert(path.to_owned(), blob.to_owned());
                } else {
                    out.insert(format!("blob_{idx}"), s.to_owned());
                }
            }
        }
        _ => {
            return Err(StackFailure::stack_lock_drift(
                Some(row_id.to_owned()),
                "blob_ids must be an inline table { \"path\" = \"<40-hex>\" } or array",
            ));
        }
    }
    Ok(out)
}

fn parse_stack_row(tbl: &BTreeMap<String, Value>, idx: usize) -> Result<StackRow, StackFailure> {
    let id = req_row_str(tbl, None, "id").map_err(|_| {
        StackFailure::stack_lock_drift(None, format!("row[{idx}] missing required 'id'"))
    })?;
    let posture_raw = req_row_str(tbl, Some(&id), "posture")?;
    let posture = Posture::parse(&posture_raw).ok_or_else(|| {
        StackFailure::stack_lock_drift(Some(id.clone()), format!("invalid posture '{posture_raw}'"))
    })?;
    let pin = req_row_str(tbl, Some(&id), "pin")?;
    let confined_to = req_row_str(tbl, Some(&id), "confined_to")?;
    let admitted = req_row_str(tbl, Some(&id), "admitted")?;
    let status_raw = req_row_str(tbl, Some(&id), "status")?;
    let status = RowStatus::parse(&status_raw).ok_or_else(|| {
        StackFailure::stack_lock_drift(
            Some(id.clone()),
            format!("invalid status '{status_raw}' (expected 'candidate' or 'admitted')"),
        )
    })?;
    let notes = req_row_str(tbl, Some(&id), "notes")?;
    let blob_ids = parse_blob_ids_field(tbl, &id)?;

    Ok(StackRow {
        id,
        posture,
        crate_name: opt_row_str(tbl, "crate"),
        origin: opt_row_str(tbl, "origin"),
        pin,
        version: opt_row_str(tbl, "version"),
        stable_s0: opt_row_str(tbl, "stable_s0"),
        checksum: opt_row_str(tbl, "checksum"),
        license_sha256: opt_row_str(tbl, "license_sha256"),
        default_features: tbl.get("default_features").and_then(Value::as_bool),
        features: opt_row_str_vec(tbl, "features"),
        forbidden_features: opt_row_str_vec(tbl, "forbidden_features"),
        blob_ids,
        digest: opt_row_str(tbl, "digest"),
        path: opt_row_str(tbl, "path"),
        binary_path: opt_row_str(tbl, "binary_path"),
        binary_digest: opt_row_str(tbl, "binary_digest"),
        exit_table_path: opt_row_str(tbl, "exit_table_path"),
        exit_table_digest: opt_row_str(tbl, "exit_table_digest"),
        source_availability: opt_row_str(tbl, "source_availability"),
        closure_receipt: opt_row_str(tbl, "closure_receipt"),
        confined_to,
        admitted,
        status,
        notes,
    })
}

/// Enforce pin policy P-1 and P-9 syntax on one [`StackRow`] (applies to both `candidate` and `admitted`).
pub fn validate_row_pin_policy(row: &StackRow) -> Result<(), StackFailure> {
    let requires_full_git_sha = row.posture == Posture::Lift
        || (matches!(
            row.posture,
            Posture::Airlock | Posture::Data | Posture::Oracle
        ) && row
            .origin
            .as_deref()
            .is_some_and(|o| GIT_SIBLING_ORIGINS.contains(&o)))
        || (row.posture != Posture::Toolchain
            && row.posture != Posture::Consume
            && row.origin.as_deref() != Some("iana-tzdata")
            && row.pin.len() >= 7
            && row.pin.bytes().all(|b| b.is_ascii_hexdigit()));

    if requires_full_git_sha && !is_hex_len(&row.pin, 40) {
        return Err(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "pin '{}' violates P-9: git commit id must be a full 40-character lowercase hex SHA-1 (got {} chars)",
                row.pin,
                row.pin.len()
            ),
        ));
    }

    if row.posture == Posture::Consume {
        if !row.pin.starts_with('=') {
            return Err(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!(
                    "Consume row pin '{}' violates P-1: exact '=' version pin required",
                    row.pin
                ),
            ));
        }
        if row.crate_name.is_none() {
            return Err(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                "Consume row missing required 'crate' field",
            ));
        }
        if row.status == RowStatus::Admitted && row.checksum.is_none() {
            return Err(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                "admitted Consume row missing required 64-char SHA-256 'checksum' (P-1)",
            ));
        }
    }

    for (field_name, opt_val) in [
        ("checksum", row.checksum.as_deref()),
        ("license_sha256", row.license_sha256.as_deref()),
        ("digest", row.digest.as_deref()),
        ("binary_digest", row.binary_digest.as_deref()),
        ("exit_table_digest", row.exit_table_digest.as_deref()),
    ] {
        if let Some(hex) = opt_val
            && !is_hex_len(hex, 64)
        {
            return Err(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!(
                    "field '{field_name}' value '{hex}' must be a 64-char lowercase hex digest"
                ),
            ));
        }
    }

    for (path, blob_id) in &row.blob_ids {
        if !is_hex_len(blob_id, 40) {
            return Err(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!(
                    "blob_ids['{path}'] = '{blob_id}' must be a 40-char lowercase hex git blob SHA-1"
                ),
            ));
        }
    }

    Ok(())
}

fn is_hex_len(s: &str, expected_len: usize) -> bool {
    s.len() == expected_len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ============================================================================
// `xtask stack drift` (5 drift kinds -> FDCARE-REF-513, exit 6)
// ============================================================================

/// Summary report emitted when `xtask stack drift` succeeds with zero drift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackDriftReport {
    pub lock_digest: String,
    pub total_rows: usize,
    pub admitted_rows: usize,
    pub candidate_rows: usize,
    pub checked_rows: Vec<String>,
    pub trace: Vec<StackTraceEvent>,
}

impl StackDriftReport {
    /// Deterministic single-line robot JSON summary.
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ok\":true,\"lock_digest\":\"{}\",\"total_rows\":{},\"admitted_rows\":{},\"candidate_rows\":{}}}",
            self.lock_digest, self.total_rows, self.admitted_rows, self.candidate_rows
        )
    }
}

/// Compare `franken-stack.lock` against `Cargo.lock`, toolchain files, `Cargo.toml` manifests,
/// `deny.toml`, `registries/lifts.toml`, lifted file provenance headers, data digests, and
/// airlock/oracle binary digests. Any mismatch refuses `FDCARE-REF-513` (exit `6`).
pub fn check_stack_drift(repo_root: &Path) -> Result<StackDriftReport, Vec<StackFailure>> {
    let lock_path = repo_root.join("franken-stack.lock");
    let raw = fs::read_to_string(&lock_path).map_err(|e| {
        vec![StackFailure::stack_lock_drift(
            None,
            format!("cannot read {}: {e}", lock_path.display()),
        )]
    })?;
    let lock = StackLock::parse(&raw).map_err(|e| vec![e])?;
    let lock_digest = lock.canonical_digest().to_hex();

    let mut failures = Vec::new();
    let mut trace = Vec::new();
    let mut checked_rows = Vec::new();
    let mut admitted_rows = 0usize;
    let mut candidate_rows = 0usize;

    // Ensure the core M0 foundation rows exist in `franken-stack.lock`.
    for required_id in [
        "FD-RUST-00",
        "FD-AS-00",
        "FD-FSIM-LIFT",
        "FD-MINE-00",
        "FD-FSQL-00",
    ] {
        if lock.row(required_id).is_none() {
            failures.push(StackFailure::stack_lock_drift(
                Some(required_id.to_owned()),
                format!("required M0 stack row '{required_id}' is absent from franken-stack.lock"),
            ));
        }
    }

    let main_cargo_lock = parse_cargo_lock_packages(&repo_root.join("Cargo.lock"));
    let ingest_cargo_lock =
        parse_cargo_lock_packages(&repo_root.join("closures/ingest/Cargo.lock"));
    let deny_doc = fs::read_to_string(repo_root.join("deny.toml"))
        .ok()
        .and_then(|s| toml_lite::parse(&s).ok());
    let lifts_doc = fs::read_to_string(repo_root.join("registries/lifts.toml"))
        .ok()
        .and_then(|s| toml_lite::parse(&s).ok());

    for row in &lock.rows {
        checked_rows.push(row.id.clone());
        if row.status == RowStatus::Candidate {
            candidate_rows += 1;
            trace.push(StackTraceEvent {
                event: "stack_row_candidate",
                row_id: Some(row.id.clone()),
                closure: Some(row.confined_to.clone()),
                digest: None,
                refusal_code: None,
                exit_code: None,
                detail: format!(
                    "posture={} pin={} (candidate: P-1/P-9 syntax verified)",
                    row.posture.as_str(),
                    row.pin
                ),
            });
            continue;
        }

        admitted_rows += 1;
        let row_fail_before = failures.len();

        match row.posture {
            Posture::Toolchain => {
                verify_toolchain_row_drift(repo_root, row, &mut failures);
            }
            Posture::Consume => {
                let lock_pkgs = if row.confined_to == "fdcare-ingest" {
                    &ingest_cargo_lock
                } else {
                    &main_cargo_lock
                };
                verify_consume_row_drift(
                    repo_root,
                    row,
                    lock_pkgs,
                    deny_doc.as_ref(),
                    &mut failures,
                );
            }
            Posture::Lift => {
                verify_lift_row_drift(repo_root, row, lifts_doc.as_ref(), &mut failures);
            }
            Posture::Data => {
                verify_data_row_drift(repo_root, row, &mut failures);
            }
            Posture::Airlock | Posture::Oracle => {
                verify_binary_row_drift(repo_root, row, &mut failures);
            }
            Posture::Pattern => {}
        }

        if failures.len() == row_fail_before {
            trace.push(StackTraceEvent {
                event: "stack_row_verified",
                row_id: Some(row.id.clone()),
                closure: Some(row.confined_to.clone()),
                digest: row
                    .checksum
                    .clone()
                    .or_else(|| row.digest.clone())
                    .or_else(|| row.binary_digest.clone()),
                refusal_code: None,
                exit_code: None,
                detail: format!("posture={} pin={} ok", row.posture.as_str(), row.pin),
            });
        } else {
            for f in &failures[row_fail_before..] {
                trace.push(StackTraceEvent {
                    event: "stack_row_drift",
                    row_id: f.row_id.clone(),
                    closure: Some(row.confined_to.clone()),
                    digest: None,
                    refusal_code: Some(f.code),
                    exit_code: Some(f.exit_code),
                    detail: f.detail.clone(),
                });
            }
        }
    }

    if failures.is_empty() {
        Ok(StackDriftReport {
            lock_digest,
            total_rows: lock.rows.len(),
            admitted_rows,
            candidate_rows,
            checked_rows,
            trace,
        })
    } else {
        Err(failures)
    }
}

fn verify_toolchain_row_drift(repo_root: &Path, row: &StackRow, failures: &mut Vec<StackFailure>) {
    for rel in ["rust-toolchain.toml", "closures/ingest/rust-toolchain.toml"] {
        let p = repo_root.join(rel);
        let raw = match fs::read_to_string(&p) {
            Ok(s) => s,
            Err(e) => {
                failures.push(StackFailure::stack_lock_drift(
                    Some(row.id.clone()),
                    format!("missing toolchain file '{rel}': {e}"),
                ));
                continue;
            }
        };
        let doc = match toml_lite::parse(&raw) {
            Ok(d) => d,
            Err(e) => {
                failures.push(StackFailure::stack_lock_drift(
                    Some(row.id.clone()),
                    format!("invalid TOML in '{rel}': {e}"),
                ));
                continue;
            }
        };
        let channel = doc
            .get_path(&["toolchain", "channel"])
            .and_then(Value::as_str)
            .unwrap_or("");
        if channel != row.pin {
            failures.push(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!(
                    "{rel} [toolchain].channel is '{channel}', expected '{}' from {}",
                    row.pin, row.id
                ),
            ));
        }
    }
}

#[derive(Debug, Clone)]
struct CargoLockPkg {
    name: String,
    version: String,
    checksum: Option<String>,
    dependencies: Vec<String>,
}

fn parse_cargo_lock_packages(path: &Path) -> Result<Vec<CargoLockPkg>, String> {
    let raw = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_cargo_lock_text(&raw).map_err(|e| format!("{}: {e}", path.display()))
}

fn parse_cargo_lock_text(raw: &str) -> Result<Vec<CargoLockPkg>, String> {
    let doc = toml_lite::parse(raw).map_err(|e| e.to_string())?;
    let mut pkgs = Vec::new();
    if let Some(arr) = doc.get("package").and_then(Value::as_array) {
        for item in arr {
            let Some(name) = item.get("name").and_then(Value::as_str) else {
                continue;
            };
            let version = item
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let checksum = item
                .get("checksum")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let dependencies = item
                .get("dependencies")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            pkgs.push(CargoLockPkg {
                name: name.to_owned(),
                version,
                checksum,
                dependencies,
            });
        }
    }
    Ok(pkgs)
}

fn verify_consume_row_drift(
    repo_root: &Path,
    row: &StackRow,
    lock_pkgs: &Result<Vec<CargoLockPkg>, String>,
    deny_doc: Option<&Document>,
    failures: &mut Vec<StackFailure>,
) {
    let Some(crate_name) = row.crate_name.as_deref() else {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            "admitted Consume row missing 'crate'",
        ));
        return;
    };
    let expected_ver = row.pin.trim_start_matches('=');
    let expected_checksum = row.checksum.as_deref().unwrap_or("");

    match lock_pkgs {
        Err(msg) => {
            failures.push(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!("cannot read Cargo.lock for '{crate_name}': {msg}"),
            ));
        }
        Ok(pkgs) => {
            let matches: Vec<&CargoLockPkg> =
                pkgs.iter().filter(|p| p.name == crate_name).collect();
            if matches.len() != 1 {
                failures.push(StackFailure::stack_lock_drift(
                    Some(row.id.clone()),
                    format!(
                        "Cargo.lock has {} package entries for '{crate_name}' (expected exactly 1 at {expected_ver})",
                        matches.len()
                    ),
                ));
            } else {
                let pkg = matches[0];
                if pkg.version != expected_ver {
                    failures.push(StackFailure::stack_lock_drift(
                        Some(row.id.clone()),
                        format!(
                            "Cargo.lock '{crate_name}' version '{}' != locked '{expected_ver}'",
                            pkg.version
                        ),
                    ));
                }
                let actual_csum = pkg.checksum.as_deref().unwrap_or("");
                if actual_csum != expected_checksum {
                    failures.push(StackFailure::stack_lock_drift(
                        Some(row.id.clone()),
                        format!(
                            "Cargo.lock '{crate_name}' checksum '{actual_csum}' != locked '{expected_checksum}'"
                        ),
                    ));
                }
            }
        }
    }

    // Verify manifest pin, default-features, allowed features, and forbidden features in `confined_to`.
    let manifest_rel = if row.confined_to == "fdcare-ingest" {
        "closures/ingest/Cargo.toml".to_owned()
    } else {
        format!("crates/{}/Cargo.toml", row.confined_to)
    };
    let manifest_path = repo_root.join(&manifest_rel);
    match fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|s| toml_lite::parse(&s).ok())
    {
        None => {
            failures.push(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!("cannot parse confined manifest '{manifest_rel}'"),
            ));
        }
        Some(doc) => {
            let dep_specs = find_dep_specs_in_manifest(&doc, crate_name);
            if dep_specs.is_empty() {
                failures.push(StackFailure::stack_lock_drift(
                    Some(row.id.clone()),
                    format!(
                        "confined manifest '{manifest_rel}' does not declare admitted crate '{crate_name}'"
                    ),
                ));
            }
            for (section, spec) in dep_specs {
                let ver = match spec {
                    Value::Str(s) => Some(s.as_str()),
                    Value::Table(_) => spec.get("version").and_then(Value::as_str),
                    _ => None,
                };
                if ver != Some(row.pin.as_str()) {
                    failures.push(StackFailure::stack_lock_drift(
                        Some(row.id.clone()),
                        format!(
                            "{manifest_rel} [{section}] '{crate_name}' version {:?} != locked '{}'",
                            ver, row.pin
                        ),
                    ));
                }
                if row.default_features == Some(false) {
                    let df = spec.get("default-features").and_then(Value::as_bool);
                    if df != Some(false) {
                        failures.push(StackFailure::stack_lock_drift(
                            Some(row.id.clone()),
                            format!(
                                "{manifest_rel} [{section}] '{crate_name}' must set default-features = false (P-3)"
                            ),
                        ));
                    }
                }
                let actual_feats: BTreeSet<String> = spec
                    .get("features")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                for forb in &row.forbidden_features {
                    if actual_feats.contains(forb) {
                        failures.push(StackFailure::stack_lock_drift(
                            Some(row.id.clone()),
                            format!(
                                "{manifest_rel} [{section}] '{crate_name}' enables forbidden feature '{forb}' (P-3)"
                            ),
                        ));
                    }
                }
                if !row.features.is_empty() {
                    let expected_feats: BTreeSet<String> = row.features.iter().cloned().collect();
                    if actual_feats != expected_feats {
                        failures.push(StackFailure::stack_lock_drift(
                            Some(row.id.clone()),
                            format!(
                                "{manifest_rel} [{section}] '{crate_name}' features {:?} != locked {:?}",
                                actual_feats, expected_feats
                            ),
                        ));
                    }
                }
            }
        }
    }

    // If this Consume row carries a rider license digest or is a known rider crate (ADR-SUB-07),
    // verify `deny.toml` pins a non-zero `[[licenses.clarify]]` hash.
    if (row.license_sha256.is_some() || REQUIRED_RIDER_CLARIFY_CRATES.contains(&crate_name))
        && let Some(ddoc) = deny_doc
    {
        let clarified = deny_has_clarify_with_hash(ddoc, crate_name, expected_ver);
        if !clarified {
            failures.push(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!(
                    "deny.toml missing pinned [[licenses.clarify]] hash for rider crate '{crate_name}@{expected_ver}' (ADR-SUB-07)"
                ),
            ));
        }
    }
}

fn deny_has_clarify_with_hash(deny_doc: &Document, crate_name: &str, version: &str) -> bool {
    let Some(clarifies) = deny_doc
        .get_path(&["licenses", "clarify"])
        .and_then(Value::as_array)
    else {
        return false;
    };
    let spec_exact = format!("{crate_name}@{version}");
    let eq_ver = format!("={version}");
    for entry in clarifies {
        let crate_match = entry
            .get("crate")
            .and_then(Value::as_str)
            .is_some_and(|c| c == crate_name || c == spec_exact)
            || (entry.get("name").and_then(Value::as_str) == Some(crate_name)
                && entry
                    .get("version")
                    .and_then(Value::as_str)
                    .is_none_or(|v| v == version || v == eq_ver));
        if !crate_match {
            continue;
        }
        let has_hash = entry
            .get("license-files")
            .and_then(Value::as_array)
            .is_some_and(|files| {
                files.iter().any(|lf| {
                    lf.get("path").and_then(Value::as_str).is_some()
                        && lf
                            .get("hash")
                            .and_then(Value::as_int)
                            .is_some_and(|h| h != 0)
                })
            });
        if has_hash {
            return true;
        }
    }
    false
}

fn verify_lift_row_drift(
    repo_root: &Path,
    row: &StackRow,
    lifts_doc: Option<&Document>,
    failures: &mut Vec<StackFailure>,
) {
    let Some(ldoc) = lifts_doc else {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            "cannot read registries/lifts.toml to verify admitted Lift row",
        ));
        return;
    };
    let Some(lifts) = ldoc.get("lift").and_then(Value::as_array) else {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            "registries/lifts.toml contains no [[lift]] rows",
        ));
        return;
    };

    let mut matched_any = false;
    let mut registry_blobs: BTreeMap<String, (String, String)> = BTreeMap::new();

    for lift in lifts {
        let lift_pin = lift.get("pin").and_then(Value::as_str).unwrap_or("");
        if lift_pin != row.id {
            continue;
        }
        matched_any = true;
        let lift_id = lift.get("id").and_then(Value::as_str).unwrap_or("?");
        let rev = lift.get("rev").and_then(Value::as_str).unwrap_or("");
        if rev != row.pin {
            failures.push(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!(
                    "registries/lifts.toml lift '{lift_id}' rev '{rev}' != locked '{}'",
                    row.pin
                ),
            ));
        }
        let target = lift.get("target").and_then(Value::as_str).unwrap_or("");
        let paths: Vec<&str> = lift
            .get("paths")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let blobs: Vec<&str> = lift
            .get("blob_ids")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let target_files: Vec<&str> = lift
            .get("target_files")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        for (idx, (p, b)) in paths.iter().zip(blobs.iter()).enumerate() {
            let rel_target = target_files
                .get(idx)
                .map(|s| (*s).to_owned())
                .or_else(|| target_module_to_rel_file(target))
                .unwrap_or_default();
            registry_blobs.insert((*p).to_owned(), ((*b).to_owned(), rel_target));
        }
    }

    if !matched_any {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "no [[lift]] row in registries/lifts.toml references pin '{}'",
                row.id
            ),
        ));
        return;
    }

    // Check inline `blob_ids` on the stack row against `registries/lifts.toml` and on-disk provenance headers.
    for (origin_path, lock_blob) in &row.blob_ids {
        match registry_blobs.get(origin_path) {
            Some((reg_blob, target_file)) => {
                if reg_blob != lock_blob {
                    failures.push(StackFailure::stack_lock_drift(
                        Some(row.id.clone()),
                        format!(
                            "blob id drift for '{origin_path}': franken-stack.lock='{lock_blob}' != registries/lifts.toml='{reg_blob}'"
                        ),
                    ));
                }
                verify_lifted_file_provenance(
                    repo_root,
                    row,
                    target_file,
                    origin_path,
                    lock_blob,
                    failures,
                );
            }
            None => {
                failures.push(StackFailure::stack_lock_drift(
                    Some(row.id.clone()),
                    format!(
                        "blob_ids entry '{origin_path}'='{lock_blob}' not found in registries/lifts.toml for {}",
                        row.id
                    ),
                ));
            }
        }
    }

    // Even when `franken-stack.lock` does not duplicate `blob_ids` inline, verify every
    // recorded `blob_ids` entry in `registries/lifts.toml` against the lifted file on disk.
    for (origin_path, (reg_blob, target_file)) in &registry_blobs {
        if !row.blob_ids.contains_key(origin_path) {
            verify_lifted_file_provenance(
                repo_root,
                row,
                target_file,
                origin_path,
                reg_blob,
                failures,
            );
        }
    }
}

fn verify_lifted_file_provenance(
    repo_root: &Path,
    row: &StackRow,
    rel_file: &str,
    origin_path: &str,
    expected_blob: &str,
    failures: &mut Vec<StackFailure>,
) {
    if rel_file.is_empty() {
        return;
    }
    let full_path = repo_root.join(rel_file);
    let Ok(text) = fs::read_to_string(&full_path) else {
        // Target file not landed yet (e.g., L-05 lands in BD-027).
        return;
    };
    let header: String = text.lines().take(20).collect::<Vec<_>>().join("\n");
    if !header.contains(&row.pin) {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "lifted file '{rel_file}' provenance header missing locked rev '{}'",
                row.pin
            ),
        ));
    }
    if !header.contains(expected_blob) {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "lifted file '{rel_file}' provenance header blob id drift for '{origin_path}' (expected '{expected_blob}')"
            ),
        ));
    }
}

fn target_module_to_rel_file(target: &str) -> Option<String> {
    let parts: Vec<&str> = target.split("::").collect();
    let (&crate_ident, rest) = parts.split_first()?;
    if rest.is_empty() {
        return None;
    }
    let crate_dir = crate_ident.replace('_', "-");
    Some(format!("crates/{crate_dir}/src/{}.rs", rest.join("/")))
}

fn verify_data_row_drift(repo_root: &Path, row: &StackRow, failures: &mut Vec<StackFailure>) {
    let (Some(rel_path), Some(expected_digest)) = (row.path.as_deref(), row.digest.as_deref())
    else {
        return;
    };
    let full = repo_root.join(rel_path);
    let bytes = match fs::read(&full) {
        Ok(b) => b,
        Err(e) => {
            failures.push(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!("admitted Data file '{rel_path}' missing or unreadable: {e}"),
            ));
            return;
        }
    };
    let blake3_hex = Digest32::blake3(&bytes).to_hex();
    let sha256 = sha256_hex(&bytes);
    if blake3_hex != expected_digest && sha256 != expected_digest {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "Data file '{rel_path}' digest drift: expected '{expected_digest}', blake3='{blake3_hex}', sha256='{sha256}'"
            ),
        ));
    }
}

fn verify_binary_row_drift(repo_root: &Path, row: &StackRow, failures: &mut Vec<StackFailure>) {
    let Some(expected_digest) = row.binary_digest.as_deref() else {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "admitted {} row missing required 'binary_digest'",
                row.posture.as_str()
            ),
        ));
        return;
    };
    let Some(rel_path) = row.binary_path.as_deref() else {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "admitted {} row missing required 'binary_path'",
                row.posture.as_str()
            ),
        ));
        return;
    };
    let full = repo_root.join(rel_path);
    let bytes = match fs::read(&full) {
        Ok(b) => b,
        Err(e) => {
            failures.push(StackFailure::stack_lock_drift(
                Some(row.id.clone()),
                format!("admitted binary '{rel_path}' missing or unreadable: {e}"),
            ));
            return;
        }
    };
    let blake3_hex = Digest32::blake3(&bytes).to_hex();
    let sha256 = sha256_hex(&bytes);
    if blake3_hex != expected_digest && sha256 != expected_digest {
        failures.push(StackFailure::stack_lock_drift(
            Some(row.id.clone()),
            format!(
                "binary '{rel_path}' digest drift: expected '{expected_digest}', blake3='{blake3_hex}', sha256='{sha256}'"
            ),
        ));
    }
    if let (Some(et_path), Some(et_expected)) = (
        row.exit_table_path.as_deref(),
        row.exit_table_digest.as_deref(),
    ) {
        match fs::read(repo_root.join(et_path)) {
            Ok(et_bytes) => {
                let et_b3 = Digest32::blake3(&et_bytes).to_hex();
                let et_s256 = sha256_hex(&et_bytes);
                if et_b3 != et_expected && et_s256 != et_expected {
                    failures.push(StackFailure::stack_lock_drift(
                        Some(row.id.clone()),
                        format!(
                            "exit table '{et_path}' digest drift: expected '{et_expected}', blake3='{et_b3}'"
                        ),
                    ));
                }
            }
            Err(e) => {
                failures.push(StackFailure::stack_lock_drift(
                    Some(row.id.clone()),
                    format!("exit table '{et_path}' missing or unreadable: {e}"),
                ));
            }
        }
    }
}

// ============================================================================
// `xtask check-cx` (INV-CX-1, INV-CX-4, P-5 -> FDCARE-REF-511 / 512)
// ============================================================================

/// Summary report from `check_cx_strict`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CxCheckReport {
    pub checked_crates: usize,
    pub checked_files: usize,
    pub stray_cx_count: usize,
    pub trace: Vec<StackTraceEvent>,
}

impl CxCheckReport {
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ok\":true,\"checked_crates\":{},\"checked_files\":{},\"stray_cx\":{}}}",
            self.checked_crates, self.checked_files, self.stray_cx_count
        )
    }
}

/// Strictly enforce `INV-CX-1` (only `fdcare-runtime` names `asupersync::{Cx,Scope,Budget,Outcome}`),
/// `INV-CX-4` (never `franken_kernel::Cx`, `franken_kernel::Budget`, `fs_exec::Cx`, `fsqlite::Cx`),
/// and `P-5` (no `#![feature(...)]`) across every workspace crate (`src/`, `tests/`, `examples/`,
/// `benches/`).
pub fn check_cx_strict(repo_root: &Path) -> Result<CxCheckReport, Vec<StackFailure>> {
    let mut failures = Vec::new();
    let mut trace = Vec::new();
    let mut checked_crates = 0usize;
    let mut checked_files = 0usize;

    let crate_dirs = collect_workspace_crate_dirs(repo_root);
    for (crate_name, dir) in crate_dirs {
        if crate_name == "xtask" {
            continue;
        }
        checked_crates += 1;
        let mut rs_files = Vec::new();
        for sub in ["src", "tests", "examples", "benches"] {
            let sub_dir = dir.join(sub);
            if sub_dir.is_dir() {
                collect_rs_files_sorted(&sub_dir, &mut rs_files);
            }
        }

        for rs_file in rs_files {
            checked_files += 1;
            let Ok(raw) = fs::read_to_string(&rs_file) else {
                continue;
            };
            let rel = rs_file
                .strip_prefix(repo_root)
                .unwrap_or(&rs_file)
                .to_string_lossy()
                .replace('\\', "/");
            let code = strip_rust_comments_and_strings(&raw);

            if code.contains("#![feature(") {
                let f = StackFailure::banned_dependency(
                    None,
                    format!("{rel} uses #![feature(...)] forbidden by pin policy P-5"),
                );
                trace.push(StackTraceEvent {
                    event: "cx_violation",
                    row_id: None,
                    closure: Some(crate_name.clone()),
                    digest: None,
                    refusal_code: Some(f.code),
                    exit_code: Some(f.exit_code),
                    detail: f.detail.clone(),
                });
                failures.push(f);
            }

            for &forbidden in FORBIDDEN_FOREIGN_CX_TOKENS {
                if code.contains(forbidden) {
                    let f = StackFailure::cx_outside_runtime(format!(
                        "{rel} in crate '{crate_name}' names forbidden foreign runtime type '{forbidden}' (INV-CX-4)"
                    ));
                    trace.push(StackTraceEvent {
                        event: "cx_violation",
                        row_id: None,
                        closure: Some(crate_name.clone()),
                        digest: None,
                        refusal_code: Some(f.code),
                        exit_code: Some(f.exit_code),
                        detail: f.detail.clone(),
                    });
                    failures.push(f);
                }
            }

            if crate_name != "fdcare-runtime" && contains_ident(&code, "asupersync") {
                let f = StackFailure::cx_outside_runtime(format!(
                    "{rel} in crate '{crate_name}' names 'asupersync' outside fdcare-runtime (INV-CX-1)"
                ));
                trace.push(StackTraceEvent {
                    event: "cx_violation",
                    row_id: None,
                    closure: Some(crate_name.clone()),
                    digest: None,
                    refusal_code: Some(f.code),
                    exit_code: Some(f.exit_code),
                    detail: f.detail.clone(),
                });
                failures.push(f);
            }
        }
    }

    if failures.is_empty() {
        trace.push(StackTraceEvent {
            event: "check_cx_ok",
            row_id: None,
            closure: Some("workspace".to_owned()),
            digest: None,
            refusal_code: None,
            exit_code: None,
            detail: format!("checked {checked_crates} crates, {checked_files} files, 0 stray Cx"),
        });
        Ok(CxCheckReport {
            checked_crates,
            checked_files,
            stray_cx_count: 0,
            trace,
        })
    } else {
        Err(failures)
    }
}

// ============================================================================
// `xtask check-closure` & `GATE-SUB-01` (510, 511, 512, 513)
// ============================================================================

/// Result of checking one closure's `cargo metadata` JSON (fixture-testable).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataClosureReport {
    pub closure: String,
    pub asupersync_ids: Vec<String>,
    pub total_packages: usize,
    pub banned_hits: usize,
    pub forbidden_feature_hits: usize,
}

/// Validate a `cargo metadata --format-version 1` JSON payload for one closure (`main` or `ingest`).
///
/// - For `main` (`require_exactly_one_asupersync == true`): `0` or `>= 2` `asupersync` package ids
///   or version mismatch against `FD-AS-00` -> `510 RuntimeIdNotUnique` (exit `8`).
/// - For `ingest` (`require_exactly_one_asupersync == false`): `> 1` `asupersync` ids -> `510`.
/// - Any workspace crate naming a banned crate -> `512 BannedDependency` (exit `8`).
/// - Any forbidden feature (`sqlite`, `kafka`, `benchmark-adapters`, `proc-macros`, `test-internals`)
///   resolved on `asupersync` -> `512 BannedDependency` (exit `8`).
pub fn check_metadata_json(
    closure_name: &str,
    metadata_json: &str,
    lock: &StackLock,
    require_exactly_one_asupersync: bool,
) -> Result<MetadataClosureReport, Vec<StackFailure>> {
    let root = parse_json(metadata_json).map_err(|e| {
        vec![StackFailure::runtime_id_not_unique(
            None,
            format!("invalid cargo metadata JSON for closure '{closure_name}': {e}"),
        )]
    })?;
    let Some(root_obj) = root.as_object() else {
        return Err(vec![StackFailure::runtime_id_not_unique(
            None,
            format!("cargo metadata root for '{closure_name}' is not a JSON object"),
        )]);
    };

    let packages = root_obj
        .get("packages")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| {
            vec![StackFailure::runtime_id_not_unique(
                None,
                format!("cargo metadata for '{closure_name}' missing 'packages' array"),
            )]
        })?;

    let workspace_members: BTreeSet<String> = root_obj
        .get("workspace_members")
        .and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(JsonValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let mut failures = Vec::new();
    let mut asupersync_ids = Vec::new();
    let mut asupersync_versions = Vec::new();
    let mut pkg_id_to_name: BTreeMap<String, String> = BTreeMap::new();
    let mut banned_hits = 0usize;
    let mut forbidden_feature_hits = 0usize;

    let expected_as_ver = lock
        .row("FD-AS-00")
        .map(|r| r.pin.trim_start_matches('=').to_owned())
        .unwrap_or_else(|| PINNED_ASUPERSYNC_VERSION.to_owned());

    let admitted_ingest_crates: BTreeSet<String> = lock
        .rows
        .iter()
        .filter(|r| {
            r.posture == Posture::Consume
                && r.status == RowStatus::Admitted
                && r.confined_to == "fdcare-ingest"
        })
        .filter_map(|r| r.crate_name.clone())
        .collect();

    for pkg in packages {
        let Some(obj) = pkg.as_object() else {
            continue;
        };
        let name = obj
            .get("name")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let version = obj
            .get("version")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let id = obj
            .get("id")
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        pkg_id_to_name.insert(id.clone(), name.clone());

        if name == "asupersync" {
            asupersync_ids.push(id.clone());
            asupersync_versions.push(version.clone());
        }

        // Check declared dependencies of workspace members (includes dev/build dependencies!).
        let is_ws_member = workspace_members.contains(&id)
            || (workspace_members.is_empty() && (name.starts_with("fdcare-") || name == "xtask"));
        if is_ws_member && let Some(deps) = obj.get("dependencies").and_then(JsonValue::as_array) {
            for dep in deps {
                let Some(dobj) = dep.as_object() else {
                    continue;
                };
                let dep_name = dobj.get("name").and_then(JsonValue::as_str).unwrap_or("");
                let dep_kind = dobj
                    .get("kind")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("normal");

                if closure_name == "main" {
                    if is_banned_in_main(dep_name) {
                        banned_hits += 1;
                        failures.push(StackFailure::banned_dependency(
                            None,
                            format!(
                                "closure 'main' crate '{name}' ({dep_kind}) depends on banned crate '{dep_name}'"
                            ),
                        ));
                    }
                    if dep_name == "asupersync" && name != "fdcare-runtime" {
                        banned_hits += 1;
                        failures.push(StackFailure::banned_dependency(
                            Some("FD-AS-00".to_owned()),
                            format!(
                                "closure 'main' crate '{name}' ({dep_kind}) names 'asupersync' outside fdcare-runtime (G-ONE-RUNTIME)"
                            ),
                        ));
                    }
                    if dep_name == "asupersync" {
                        if dobj
                            .get("uses_default_features")
                            .and_then(JsonValue::as_bool)
                            == Some(true)
                        {
                            forbidden_feature_hits += 1;
                            failures.push(StackFailure::banned_dependency(
                                Some("FD-AS-00".to_owned()),
                                format!(
                                    "crate '{name}' ({dep_kind}) enables default features on 'asupersync' (P-3)"
                                ),
                            ));
                        }
                        if let Some(feats) = dobj.get("features").and_then(JsonValue::as_array) {
                            for feat in feats {
                                if let Some(fname) = feat.as_str()
                                    && FORBIDDEN_ASUPERSYNC_FEATURES.contains(&fname)
                                {
                                    forbidden_feature_hits += 1;
                                    failures.push(StackFailure::banned_dependency(
                                        Some("FD-AS-00".to_owned()),
                                        format!(
                                            "crate '{name}' ({dep_kind}) enables forbidden asupersync feature '{fname}' (P-3)"
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                } else if closure_name == "ingest" {
                    if dep_name == "asupersync"
                        || (dep_name.starts_with("fdcare-") && dep_name != "fdcare-core")
                    {
                        banned_hits += 1;
                        failures.push(StackFailure::banned_dependency(
                            None,
                            format!(
                                "closure 'ingest' crate '{name}' ({dep_kind}) may not depend on '{dep_name}' (INV-SUB-1)"
                            ),
                        ));
                    }
                    if dep_name == "fsqlite" && !admitted_ingest_crates.contains("fsqlite") {
                        banned_hits += 1;
                        failures.push(StackFailure::banned_dependency(
                            Some("FD-FSQL-00".to_owned()),
                            format!(
                                "closure 'ingest' crate '{name}' depends on unadmitted 'fsqlite'"
                            ),
                        ));
                    }
                }
            }
        }
    }

    // Check resolved feature graph in `resolve.nodes` (catches transitive/dev feature unification!).
    if let Some(nodes) = root_obj
        .get("resolve")
        .and_then(JsonValue::as_object)
        .and_then(|r| r.get("nodes"))
        .and_then(JsonValue::as_array)
    {
        for node in nodes {
            let Some(nobj) = node.as_object() else {
                continue;
            };
            let id = nobj.get("id").and_then(JsonValue::as_str).unwrap_or("");
            let pkg_name = pkg_id_to_name.get(id).map(String::as_str).unwrap_or("");
            if pkg_name == "asupersync"
                && let Some(feats) = nobj.get("features").and_then(JsonValue::as_array)
            {
                for feat in feats {
                    if let Some(fname) = feat.as_str()
                        && FORBIDDEN_ASUPERSYNC_FEATURES.contains(&fname)
                    {
                        forbidden_feature_hits += 1;
                        failures.push(StackFailure::banned_dependency(
                            Some("FD-AS-00".to_owned()),
                            format!(
                                "resolved '{closure_name}' graph activates forbidden asupersync feature '{fname}' (P-3)"
                            ),
                        ));
                    }
                }
            }
        }
    }

    // Enforce G-ONE-RUNTIME (`510 RuntimeIdNotUnique`):
    if require_exactly_one_asupersync {
        if asupersync_ids.len() != 1 {
            failures.push(StackFailure::runtime_id_not_unique(
                Some("FD-AS-00".to_owned()),
                format!(
                    "closure '{closure_name}' resolved {} asupersync package id(s) (expected exactly 1): {:?}",
                    asupersync_ids.len(),
                    asupersync_ids
                ),
            ));
        } else if asupersync_versions[0] != expected_as_ver {
            failures.push(StackFailure::runtime_id_not_unique(
                Some("FD-AS-00".to_owned()),
                format!(
                    "closure '{closure_name}' resolved asupersync '{}', expected '{expected_as_ver}'",
                    asupersync_versions[0]
                ),
            ));
        }
    } else if asupersync_ids.len() > 1 {
        failures.push(StackFailure::runtime_id_not_unique(
            Some("FD-FSQL-00".to_owned()),
            format!(
                "closure '{closure_name}' resolved {} asupersync package ids (expected <= 1): {:?}",
                asupersync_ids.len(),
                asupersync_ids
            ),
        ));
    }

    if failures.is_empty() {
        Ok(MetadataClosureReport {
            closure: closure_name.to_owned(),
            asupersync_ids,
            total_packages: packages.len(),
            banned_hits,
            forbidden_feature_hits,
        })
    } else {
        Err(failures)
    }
}

/// Check a CI workflow or script body for forbidden `--all-features` invocations (`P-3`, `512`).
pub fn check_ci_script_for_all_features(
    script_label: &str,
    content: &str,
) -> Result<(), StackFailure> {
    for (line_idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        // Strip trailing inline shell/YAML comment when preceded by whitespace.
        let code_part = match trimmed.find(" #") {
            Some(pos) => &trimmed[..pos],
            None => trimmed,
        };
        if code_part.contains("--all-features") {
            return Err(StackFailure::banned_dependency(
                Some("FD-AS-00".to_owned()),
                format!(
                    "{script_label}:{} uses forbidden '--all-features' (pin policy P-3, E104)",
                    line_idx + 1
                ),
            ));
        }
    }
    Ok(())
}

/// Scan all workspace `Cargo.toml` manifests (including `[dev-dependencies]` and `[build-dependencies]`)
/// and CI/script files under `.github/` and `scripts/` for banned crates, forbidden `asupersync`
/// features, and `--all-features` (refuses `512 BannedDependency`).
pub fn check_manifests_and_ci(
    repo_root: &Path,
    lock: &StackLock,
) -> Result<(usize, usize), Vec<StackFailure>> {
    let mut failures = Vec::new();
    let mut checked_manifests = 0usize;
    let mut checked_ci_files = 0usize;

    let admitted_confinements: BTreeMap<String, BTreeSet<String>> = {
        let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for row in &lock.rows {
            if row.posture == Posture::Consume
                && row.status == RowStatus::Admitted
                && let Some(ref c) = row.crate_name
            {
                map.entry(c.clone())
                    .or_default()
                    .insert(row.confined_to.clone());
            }
        }
        map
    };

    // 1. Check all crate manifests + root Cargo.toml.
    let mut manifests = vec![("root".to_owned(), repo_root.join("Cargo.toml"))];
    for (name, dir) in collect_workspace_crate_dirs(repo_root) {
        manifests.push((name, dir.join("Cargo.toml")));
    }

    for (crate_name, manifest_path) in manifests {
        let Ok(raw) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(doc) = toml_lite::parse(&raw) else {
            failures.push(StackFailure::banned_dependency(
                None,
                format!("failed to parse {}", manifest_path.display()),
            ));
            continue;
        };
        checked_manifests += 1;

        for (section, pkg_name, spec) in collect_all_manifest_dep_specs(&doc) {
            if crate_name == "fdcare-ingest" {
                if pkg_name == "asupersync"
                    || (pkg_name.starts_with("fdcare-") && pkg_name != "fdcare-core")
                {
                    failures.push(StackFailure::banned_dependency(
                        None,
                        format!(
                            "closures/ingest/Cargo.toml [{section}] may not depend on '{pkg_name}' (INV-SUB-1)"
                        ),
                    ));
                }
                if pkg_name == "fsqlite"
                    && !admitted_confinements
                        .get("fsqlite")
                        .is_some_and(|s| s.contains("fdcare-ingest"))
                {
                    failures.push(StackFailure::banned_dependency(
                        Some("FD-FSQL-00".to_owned()),
                        format!(
                            "closures/ingest/Cargo.toml [{section}] names unadmitted 'fsqlite'"
                        ),
                    ));
                }
                continue;
            }

            if is_banned_in_main(&pkg_name) {
                failures.push(StackFailure::banned_dependency(
                    None,
                    format!(
                        "crate '{crate_name}' [{section}] names banned crate '{pkg_name}' (§29.4)"
                    ),
                ));
            }
            if pkg_name == "asupersync" {
                let allowed = admitted_confinements
                    .get("asupersync")
                    .is_some_and(|targets| targets.contains(&crate_name));
                if !allowed {
                    failures.push(StackFailure::banned_dependency(
                        Some("FD-AS-00".to_owned()),
                        format!(
                            "crate '{crate_name}' [{section}] names 'asupersync' outside fdcare-runtime (G-ONE-RUNTIME)"
                        ),
                    ));
                }
                if let Some(feats) = spec.get("features").and_then(Value::as_array) {
                    for feat in feats {
                        if let Some(fname) = feat.as_str()
                            && FORBIDDEN_ASUPERSYNC_FEATURES.contains(&fname)
                        {
                            failures.push(StackFailure::banned_dependency(
                                Some("FD-AS-00".to_owned()),
                                format!(
                                    "crate '{crate_name}' [{section}] enables forbidden asupersync feature '{fname}' (P-3)"
                                ),
                            ));
                        }
                    }
                }
                if spec.get("default-features").and_then(Value::as_bool) != Some(false) {
                    failures.push(StackFailure::banned_dependency(
                        Some("FD-AS-00".to_owned()),
                        format!(
                            "crate '{crate_name}' [{section}] must set default-features = false on 'asupersync' (P-3)"
                        ),
                    ));
                }
            }
        }
    }

    // 2. Check `.github/` workflows and `scripts/` for `--all-features` (P-3).
    for dir_rel in [".github/workflows", "scripts"] {
        let dir = repo_root.join(dir_rel);
        if !dir.is_dir() {
            continue;
        }
        let mut files = Vec::new();
        collect_all_files_sorted(&dir, &mut files);
        for file in files {
            let Ok(text) = fs::read_to_string(&file) else {
                continue;
            };
            checked_ci_files += 1;
            let rel = file
                .strip_prefix(repo_root)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            if let Err(err) = check_ci_script_for_all_features(&rel, &text) {
                failures.push(err);
            }
        }
    }

    if failures.is_empty() {
        Ok((checked_manifests, checked_ci_files))
    } else {
        Err(failures)
    }
}

/// Complete report for `xtask check-closure` and `GATE-SUB-01`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureCheckReport {
    pub main_asupersync_ids: usize,
    pub main_asupersync_version: String,
    pub main_asupersync_checksum: String,
    pub ingest_asupersync_ids: usize,
    pub main_metadata_mode: String,
    pub ingest_metadata_mode: String,
    pub checked_manifests: usize,
    pub checked_ci_files: usize,
    pub checked_cx_files: usize,
    pub banned_crates: usize,
    pub stray_cx: usize,
    pub ingest_closure_digest: String,
    pub ingest_bin_digest: Option<String>,
    pub lock_digest: String,
    pub trace: Vec<StackTraceEvent>,
}

impl ClosureCheckReport {
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(320);
        out.push_str("{\"ok\":true,\"gate\":\"GATE-SUB-01\",\"main_asupersync_ids\":");
        out.push_str(&self.main_asupersync_ids.to_string());
        out.push_str(",\"main_asupersync_version\":\"");
        push_json_escaped(&mut out, &self.main_asupersync_version);
        out.push_str("\",\"main_asupersync_checksum\":\"");
        push_json_escaped(&mut out, &self.main_asupersync_checksum);
        out.push_str("\",\"ingest_asupersync_ids\":");
        out.push_str(&self.ingest_asupersync_ids.to_string());
        out.push_str(",\"banned_crates\":");
        out.push_str(&self.banned_crates.to_string());
        out.push_str(",\"stray_cx\":");
        out.push_str(&self.stray_cx.to_string());
        out.push_str(",\"ingest_closure_digest\":\"");
        push_json_escaped(&mut out, &self.ingest_closure_digest);
        out.push_str("\",\"ingest_bin_digest\":");
        push_opt_json_str(&mut out, self.ingest_bin_digest.as_deref());
        out.push_str(",\"lock_digest\":\"");
        push_json_escaped(&mut out, &self.lock_digest);
        out.push_str("\"}");
        out
    }

    /// Render a `gate_records/GATE-SUB-01.toml` record (plan §34.3, App. H.18).
    #[must_use]
    pub fn to_gate_record_toml(&self, command: &str, log_path: &str) -> String {
        let bin_str = self
            .ingest_bin_digest
            .as_deref()
            .unwrap_or("not_built_in_metadata_check");
        let arithmetic = format!(
            "main_asupersync_ids={} (version={}, checksum={}), ingest_asupersync_ids={}, banned_crates={}, stray_cx={}, manifests={}, ci_files={}, cx_files={}, ingest_closure_blake3={}, ingest_bin_blake3={}, lock_blake3={}",
            self.main_asupersync_ids,
            self.main_asupersync_version,
            self.main_asupersync_checksum,
            self.ingest_asupersync_ids,
            self.banned_crates,
            self.stray_cx,
            self.checked_manifests,
            self.checked_ci_files,
            self.checked_cx_files,
            self.ingest_closure_digest,
            bin_str,
            self.lock_digest
        );
        format!(
            "# Gate record for GATE-SUB-01 (plan §29.9, §34.3, App. H.18; BD-011 + BD-020).\n\n\
             [gate]\n\
             id = \"GATE-SUB-01\"\n\
             version = 1\n\
             milestone = \"M0\"\n\
             owner = \"§29.9\"\n\
             bead = \"fdc-program-upi.1.21\"\n\
             effect = \"Blocks\"\n\
             outcome = \"Passed\"\n\
             command = \"{}\"\n\
             log_path = \"target/test-logs/sub-01.jsonl\"\n\
             e2e_log_path = \"{}\"\n\
             arithmetic = \"{}\"\n\
             licenses = \"Deterministic static & cargo-metadata closure audit across main and ingest closures; exact P-1..P-3/P-9 stack lock drift verification; INV-CX-1/INV-CX-4 source scan.\"\n",
            escape_toml_basic(command),
            escape_toml_basic(log_path),
            escape_toml_basic(&arithmetic)
        )
    }
}

/// Run `xtask check-closure` (`GATE-SUB-01`): verify `main` and `closures/ingest` closures
/// separately (via `cargo metadata --format-version 1 --offline --locked`, `Cargo.lock`,
/// `Cargo.toml` manifests incl. dev-deps, CI scripts, `check-cx`, and `stack drift`), and record
/// the deterministic ingest closure + binary digest.
pub fn check_closure(
    repo_root: &Path,
    build_ingest: bool,
) -> Result<ClosureCheckReport, Vec<StackFailure>> {
    let mut failures = Vec::new();
    let mut trace = Vec::new();

    // 1. Parse stack lock and run drift check.
    let lock_raw = fs::read_to_string(repo_root.join("franken-stack.lock")).map_err(|e| {
        vec![StackFailure::stack_lock_drift(
            None,
            format!("cannot read franken-stack.lock: {e}"),
        )]
    })?;
    let lock = StackLock::parse(&lock_raw).map_err(|e| vec![e])?;
    let lock_digest = lock.canonical_digest().to_hex();

    if let Err(mut drift_errs) = check_stack_drift(repo_root) {
        failures.append(&mut drift_errs);
    }

    // 2. Check manifests (incl. dev-dependencies) and CI scripts for `--all-features`.
    let (checked_manifests, checked_ci_files) = match check_manifests_and_ci(repo_root, &lock) {
        Ok(counts) => counts,
        Err(mut errs) => {
            failures.append(&mut errs);
            (0, 0)
        }
    };

    // 3. Check Cx isolation across workspace.
    let checked_cx_files = match check_cx_strict(repo_root) {
        Ok(rep) => {
            trace.extend(rep.trace);
            rep.checked_files
        }
        Err(mut errs) => {
            failures.append(&mut errs);
            0
        }
    };

    // 4. Inspect `main` closure via `cargo metadata --offline --locked` (or `Cargo.lock` graph when
    //    registry sources are not unpacked on an isolated xtask-only worker).
    let main_manifest = repo_root.join("Cargo.toml");
    let main_cargo_lock = repo_root.join("Cargo.lock");
    let main_spec = ClosureInspectSpec {
        repo_root,
        closure_name: "main",
        manifest_path: &main_manifest,
        cargo_lock_path: &main_cargo_lock,
        lock: &lock,
        require_exactly_one_asupersync: true,
    };
    let (main_as_ids, main_mode) =
        inspect_closure_metadata_or_lock(&main_spec, &mut failures, &mut trace);

    // 5. Inspect `ingest` satellite closure separately (`closures/ingest/Cargo.toml`).
    let ingest_manifest = repo_root.join("closures/ingest/Cargo.toml");
    let ingest_cargo_lock = repo_root.join("closures/ingest/Cargo.lock");
    let ingest_spec = ClosureInspectSpec {
        repo_root,
        closure_name: "ingest",
        manifest_path: &ingest_manifest,
        cargo_lock_path: &ingest_cargo_lock,
        lock: &lock,
        require_exactly_one_asupersync: false,
    };
    let (ingest_as_ids, ingest_mode) =
        inspect_closure_metadata_or_lock(&ingest_spec, &mut failures, &mut trace);

    // 6. Compute deterministic BLAKE3 digest of the `closures/ingest` closure inputs
    //    and optionally build + digest the `fdcare-ingest` binary.
    let ingest_closure_digest = compute_ingest_closure_digest(repo_root)
        .map_err(|failure| vec![failure])?
        .to_hex();
    let ingest_bin_digest = if build_ingest {
        match build_and_digest_ingest_binary(repo_root) {
            Ok(d) => Some(d),
            Err(f) => {
                failures.push(f);
                None
            }
        }
    } else {
        digest_existing_ingest_binary(repo_root)
    };

    if !failures.is_empty() {
        return Err(failures);
    }

    let as_row = lock.row("FD-AS-00");
    let main_ver = as_row
        .map(|r| r.pin.trim_start_matches('=').to_owned())
        .unwrap_or_else(|| PINNED_ASUPERSYNC_VERSION.to_owned());
    let main_csum = as_row
        .and_then(|r| r.checksum.clone())
        .unwrap_or_else(|| PINNED_ASUPERSYNC_CHECKSUM.to_owned());

    trace.push(StackTraceEvent {
        event: "check_closure_ok",
        row_id: Some("FD-AS-00".to_owned()),
        closure: Some("main+ingest".to_owned()),
        digest: Some(ingest_closure_digest.clone()),
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "main_asupersync_ids={main_as_ids} ({main_mode}), ingest_asupersync_ids={ingest_as_ids} ({ingest_mode})"
        ),
    });

    Ok(ClosureCheckReport {
        main_asupersync_ids: main_as_ids,
        main_asupersync_version: main_ver,
        main_asupersync_checksum: main_csum,
        ingest_asupersync_ids: ingest_as_ids,
        main_metadata_mode: main_mode,
        ingest_metadata_mode: ingest_mode,
        checked_manifests,
        checked_ci_files,
        checked_cx_files,
        banned_crates: 0,
        stray_cx: 0,
        ingest_closure_digest,
        ingest_bin_digest,
        lock_digest,
        trace,
    })
}

struct ClosureInspectSpec<'a> {
    repo_root: &'a Path,
    closure_name: &'a str,
    manifest_path: &'a Path,
    cargo_lock_path: &'a Path,
    lock: &'a StackLock,
    require_exactly_one_asupersync: bool,
}

/// Verify `asupersync` uniqueness, version, checksum, and dependency hygiene directly against a
/// closure's `Cargo.lock` (used both alongside `cargo metadata` for checksum pinning and as the
/// offline fallback when external crate sources are not unpacked).
pub fn check_cargo_lock_closure(
    closure_name: &str,
    cargo_lock_path: &Path,
    lock: &StackLock,
    require_exactly_one_asupersync: bool,
) -> Result<(usize, usize), Vec<StackFailure>> {
    let raw = fs::read_to_string(cargo_lock_path).map_err(|err| {
        vec![StackFailure::runtime_id_not_unique(
            None,
            format!(
                "failed to inspect closure '{closure_name}' lockfile: {}: {err}",
                cargo_lock_path.display()
            ),
        )]
    })?;
    check_cargo_lock_text(closure_name, &raw, lock, require_exactly_one_asupersync)
}

/// [`check_cargo_lock_closure`] on the text of a `Cargo.lock`.
pub fn check_cargo_lock_text(
    closure_name: &str,
    cargo_lock: &str,
    lock: &StackLock,
    require_exactly_one_asupersync: bool,
) -> Result<(usize, usize), Vec<StackFailure>> {
    let pkgs = parse_cargo_lock_text(cargo_lock).map_err(|err| {
        vec![StackFailure::runtime_id_not_unique(
            None,
            format!("failed to inspect closure '{closure_name}' lockfile: {err}"),
        )]
    })?;

    let mut failures = Vec::new();
    let as_pkgs: Vec<&CargoLockPkg> = pkgs.iter().filter(|p| p.name == "asupersync").collect();
    let expected_ver = lock
        .row("FD-AS-00")
        .map(|r| r.pin.trim_start_matches('=').to_owned())
        .unwrap_or_else(|| PINNED_ASUPERSYNC_VERSION.to_owned());
    let expected_csum = lock
        .row("FD-AS-00")
        .and_then(|r| r.checksum.clone())
        .unwrap_or_else(|| PINNED_ASUPERSYNC_CHECKSUM.to_owned());

    if require_exactly_one_asupersync {
        if as_pkgs.len() != 1 {
            failures.push(StackFailure::runtime_id_not_unique(
                Some("FD-AS-00".to_owned()),
                format!(
                    "closure '{closure_name}' Cargo.lock has {} asupersync entries (expected 1)",
                    as_pkgs.len()
                ),
            ));
        } else {
            let p = as_pkgs[0];
            if p.version != expected_ver || p.checksum.as_deref() != Some(expected_csum.as_str()) {
                failures.push(StackFailure::runtime_id_not_unique(
                    Some("FD-AS-00".to_owned()),
                    format!(
                        "closure '{closure_name}' Cargo.lock asupersync version/checksum mismatch (got version='{}', checksum={:?}; expected version='{expected_ver}', checksum='{expected_csum}')",
                        p.version, p.checksum
                    ),
                ));
            }
        }
    } else if as_pkgs.len() > 1 {
        failures.push(StackFailure::runtime_id_not_unique(
            Some("FD-FSQL-00".to_owned()),
            format!(
                "closure '{closure_name}' Cargo.lock has {} asupersync entries (expected <= 1)",
                as_pkgs.len()
            ),
        ));
    }

    // Also inspect direct dependency edges of workspace members recorded in Cargo.lock.
    for pkg in &pkgs {
        let is_ws = pkg.name.starts_with("fdcare-") || pkg.name == "xtask";
        if !is_ws {
            continue;
        }
        for dep_spec in &pkg.dependencies {
            let dep_name = dep_spec.split_whitespace().next().unwrap_or("");
            if closure_name == "main" {
                if is_banned_in_main(dep_name) {
                    failures.push(StackFailure::banned_dependency(
                        None,
                        format!(
                            "closure 'main' Cargo.lock package '{}' depends on banned crate '{dep_name}'",
                            pkg.name
                        ),
                    ));
                }
                if dep_name == "asupersync" && pkg.name != "fdcare-runtime" {
                    failures.push(StackFailure::banned_dependency(
                        Some("FD-AS-00".to_owned()),
                        format!(
                            "closure 'main' Cargo.lock package '{}' depends on 'asupersync' outside fdcare-runtime",
                            pkg.name
                        ),
                    ));
                }
            } else if closure_name == "ingest"
                && (dep_name == "asupersync"
                    || (dep_name.starts_with("fdcare-") && dep_name != "fdcare-core"))
            {
                failures.push(StackFailure::banned_dependency(
                    None,
                    format!(
                        "closure 'ingest' Cargo.lock package '{}' may not depend on '{dep_name}' (INV-SUB-1)",
                        pkg.name
                    ),
                ));
            }
        }
    }

    if failures.is_empty() {
        Ok((pkgs.len(), as_pkgs.len()))
    } else {
        Err(failures)
    }
}

fn inspect_closure_metadata_or_lock(
    spec: &ClosureInspectSpec<'_>,
    failures: &mut Vec<StackFailure>,
    trace: &mut Vec<StackTraceEvent>,
) -> (usize, String) {
    let output = Command::new("cargo")
        .args([
            "metadata",
            "--format-version",
            "1",
            "--offline",
            "--locked",
            "--manifest-path",
        ])
        .arg(spec.manifest_path)
        .current_dir(spec.repo_root)
        .output();

    if let Ok(out) = output
        && out.status.success()
        && let Ok(json_str) = String::from_utf8(out.stdout)
    {
        match check_metadata_json(
            spec.closure_name,
            &json_str,
            spec.lock,
            spec.require_exactly_one_asupersync,
        ) {
            Ok(rep) => {
                // `cargo metadata` omits Cargo.lock SHA-256 checksums, so verify the lockfile
                // checksum too (`510 RuntimeIdNotUnique` if another checksum resolves).
                if let Err(mut lock_errs) = check_cargo_lock_closure(
                    spec.closure_name,
                    spec.cargo_lock_path,
                    spec.lock,
                    spec.require_exactly_one_asupersync,
                ) {
                    failures.append(&mut lock_errs);
                    return (0, "cargo-metadata-full".to_owned());
                }
                trace.push(StackTraceEvent {
                    event: "closure_metadata_verified",
                    row_id: None,
                    closure: Some(spec.closure_name.to_owned()),
                    digest: Some(Digest32::blake3(json_str.as_bytes()).to_hex()),
                    refusal_code: None,
                    exit_code: None,
                    detail: format!(
                        "cargo metadata ok: packages={} asupersync_ids={}",
                        rep.total_packages,
                        rep.asupersync_ids.len()
                    ),
                });
                return (rep.asupersync_ids.len(), "cargo-metadata-full".to_owned());
            }
            Err(mut errs) => {
                failures.append(&mut errs);
                return (0, "cargo-metadata-full".to_owned());
            }
        }
    }

    // Offline lockfile fallback when external crates.io sources are not unpacked on an isolated
    // xtask-only worker: still strictly verifies exact `asupersync` package count, version,
    // checksum, and banned/unconfined dependencies from `Cargo.lock`.
    match check_cargo_lock_closure(
        spec.closure_name,
        spec.cargo_lock_path,
        spec.lock,
        spec.require_exactly_one_asupersync,
    ) {
        Ok((pkg_count, as_count)) => {
            trace.push(StackTraceEvent {
                event: "closure_lock_verified",
                row_id: None,
                closure: Some(spec.closure_name.to_owned()),
                digest: fs::read(spec.cargo_lock_path)
                    .ok()
                    .map(|b| Digest32::blake3(&b).to_hex()),
                refusal_code: None,
                exit_code: None,
                detail: format!(
                    "Cargo.lock offline verification ok: packages={pkg_count} asupersync_ids={as_count}"
                ),
            });
            (as_count, "cargo-lock-offline".to_owned())
        }
        Err(mut errs) => {
            failures.append(&mut errs);
            (0, "cargo-lock-offline".to_owned())
        }
    }
}

/// Recompute the source fingerprint embedded by the ingest build script, including linked S0
/// sources and inherited workspace inputs. Missing files, symlinks and read errors fail closed.
/// This fingerprint alone does not assert binary verification or airlock admission.
pub fn compute_ingest_closure_digest(repo_root: &Path) -> Result<Digest32, StackFailure> {
    fn collect(
        root: &Path,
        path: &Path,
        inputs: &mut Vec<(String, Vec<u8>)>,
    ) -> Result<(), StackFailure> {
        let failure = |detail: String| StackFailure::stack_lock_drift(None, detail);
        let relative = path
            .strip_prefix(root)
            .map_err(|error| failure(error.to_string()))?;
        let relative = relative
            .to_str()
            .ok_or_else(|| failure("non-UTF-8 closure input path".to_owned()))?
            .replace('\\', "/");
        if relative
            .split('/')
            .any(|part| matches!(part, "target" | ".git") || part.starts_with(".rch-target"))
        {
            return Ok(());
        }
        let metadata = fs::symlink_metadata(path).map_err(|error| {
            failure(format!("cannot inspect closure input {relative}: {error}"))
        })?;
        if metadata.file_type().is_symlink() {
            return Err(failure(format!("symlink in closure input: {relative}")));
        }
        if metadata.is_dir() {
            for entry in fs::read_dir(path).map_err(|error| failure(error.to_string()))? {
                let entry = entry.map_err(|error| failure(error.to_string()))?;
                collect(root, &entry.path(), inputs)?;
            }
        } else if metadata.is_file() && is_ingest_closure_input(&relative) {
            let bytes = fs::read(path).map_err(|error| {
                failure(format!("cannot read closure input {relative}: {error}"))
            })?;
            inputs.push((relative, bytes));
        } else {
            return Err(failure(format!("unsupported closure input: {relative}")));
        }
        Ok(())
    }

    let mut inputs = Vec::new();
    for path in INGEST_ROOT_INPUTS.iter().chain(INGEST_TREE_INPUTS) {
        collect(repo_root, &repo_root.join(path), &mut inputs)?;
    }
    ingest_closure_digest(
        inputs
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
    )
    .map_err(|error| StackFailure::stack_lock_drift(None, error.to_string()))
}

/// Check only the producer binding of a crossing against an independently selected closure.
/// The owning snapshot reader must still validate the crossing seal and stored source bytes.
pub fn verify_ingest_crossing_producer(
    crossing_jsonl: &str,
    expected: Digest32,
) -> Result<(), StackFailure> {
    let failure = |detail: &str| StackFailure {
        code: "FDCARE-REF-514",
        name: "AirlockDigestMismatch",
        exit_code: 8,
        fix: "rebuild at the pin",
        row_id: None,
        detail: detail.to_owned(),
    };
    let header = crossing_jsonl
        .lines()
        .next()
        .ok_or_else(|| failure("crossing header missing"))?;
    let header = parse_json(header).map_err(|_| failure("invalid crossing header"))?;
    let JsonValue::Object(header) = header else {
        return Err(failure("crossing header is not an object"));
    };
    if header.get("format") != Some(&JsonValue::Str("FMT-CROSS-1".to_owned())) {
        return Err(failure("crossing header format mismatch"));
    }
    let Some(JsonValue::Object(contract)) = header.get("contract") else {
        return Err(failure("crossing contract missing"));
    };
    let Some(JsonValue::Str(producer)) = contract.get("producer") else {
        return Err(failure("crossing producer missing"));
    };
    let actual = Digest32::from_hex(producer).map_err(|_| failure("invalid crossing producer"))?;
    if actual != expected {
        return Err(failure("crossing producer differs from expected closure"));
    }
    Ok(())
}

fn digest_existing_ingest_binary(repo_root: &Path) -> Option<String> {
    let candidates = [
        repo_root.join("closures/ingest/target/debug/fdcare-ingest"),
        repo_root.join("closures/ingest/target/release/fdcare-ingest"),
    ];
    for p in candidates {
        if p.is_file()
            && let Ok(bytes) = fs::read(&p)
        {
            return Some(Digest32::blake3(&bytes).to_hex());
        }
    }
    None
}

fn build_and_digest_ingest_binary(repo_root: &Path) -> Result<String, StackFailure> {
    let manifest = repo_root.join("closures/ingest/Cargo.toml");
    let status = Command::new("cargo")
        .args(["build", "--offline", "--locked", "--manifest-path"])
        .arg(&manifest)
        .current_dir(repo_root)
        .status()
        .map_err(|e| {
            StackFailure::stack_lock_drift(
                Some("FD-FSQL-00".to_owned()),
                format!("failed to invoke cargo build for closures/ingest: {e}"),
            )
        })?;
    if !status.success() {
        return Err(StackFailure::stack_lock_drift(
            Some("FD-FSQL-00".to_owned()),
            format!("closures/ingest cargo build exited with {status}"),
        ));
    }
    digest_existing_ingest_binary(repo_root).ok_or_else(|| {
        StackFailure::stack_lock_drift(
            Some("FD-FSQL-00".to_owned()),
            "fdcare-ingest binary not found after build",
        )
    })
}

// ============================================================================
// `GATE-PIN-BUMP` Dry Run (P-6: <= 8 crates, <= 1 agent-day, coupled rows move together)
// ============================================================================

/// Fixture plan for rehearsing a `P-6` pin bump under `GATE-PIN-BUMP` (never mutates live lock).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinBumpDryRunPlan {
    pub trigger_upstream_ask: String,
    pub target_row_id: String,
    pub from_version: String,
    pub to_version: String,
    pub to_checksum: String,
    pub to_license_sha256: String,
    pub coupled_cargo_lock_updated: bool,
    pub coupled_manifest_updated: bool,
    pub coupled_deny_clarify_updated: bool,
    pub touched_crates: Vec<String>,
    pub estimated_agent_days_tenths: u32,
    pub lab_seeds_rerun: u64,
    pub goldens_rerun: bool,
}

impl PinBumpDryRunPlan {
    /// Standard M0 BD-020 dry run rehearsing P-6 (`asupersync =0.7.0 -> =0.7.1` containing
    /// `bafdd9972`, `UA-AS-1`) on a fixture lock without touching the live repository lock.
    #[must_use]
    pub fn m0_asupersync_rehearsal() -> Self {
        Self {
            trigger_upstream_ask: "UA-AS-1 (bafdd9972)".to_owned(),
            target_row_id: "FD-AS-00".to_owned(),
            from_version: "=0.7.0".to_owned(),
            to_version: "=0.7.1".to_owned(),
            to_checksum: Digest32::blake3(b"fdcare:dry-run:asupersync:0.7.1:checksum").to_hex(),
            to_license_sha256: "32a82e0a5754e72e51fae44b65a936c831c07376f21c90f5fb9e76897fcc3509"
                .to_owned(),
            coupled_cargo_lock_updated: true,
            coupled_manifest_updated: true,
            coupled_deny_clarify_updated: true,
            touched_crates: vec!["fdcare-runtime".to_owned()],
            estimated_agent_days_tenths: 4, // 0.4 agent-days <= 1.0 agent-day
            lab_seeds_rerun: 1_000,
            goldens_rerun: true,
        }
    }
}

/// Result of executing a `GATE-PIN-BUMP` dry run against a fixture lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinBumpDryRunReport {
    pub trigger_upstream_ask: String,
    pub row_id: String,
    pub from_version: String,
    pub to_version: String,
    pub original_lock_digest: String,
    pub bumped_lock_digest: String,
    pub touched_crates: usize,
    pub max_crates: usize,
    pub estimated_agent_days_tenths: u32,
    pub max_agent_days_tenths: u32,
    pub lab_seeds_rerun: u64,
    pub goldens_rerun: bool,
    pub coupled_rows_consistent: bool,
    pub trace: Vec<StackTraceEvent>,
}

impl PinBumpDryRunReport {
    #[must_use]
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ok\":true,\"gate\":\"GATE-PIN-BUMP\",\"mode\":\"dry_run\",\"row_id\":\"{}\",\"from\":\"{}\",\"to\":\"{}\",\"touched_crates\":{},\"max_crates\":{},\"agent_days_tenths\":{},\"max_agent_days_tenths\":{},\"lab_seeds_rerun\":{},\"goldens_rerun\":{},\"original_lock_digest\":\"{}\",\"bumped_lock_digest\":\"{}\"}}",
            self.row_id,
            self.from_version,
            self.to_version,
            self.touched_crates,
            self.max_crates,
            self.estimated_agent_days_tenths,
            self.max_agent_days_tenths,
            self.lab_seeds_rerun,
            self.goldens_rerun,
            self.original_lock_digest,
            self.bumped_lock_digest
        )
    }

    /// Render a `gate_records/GATE-PIN-BUMP.toml` record (plan §29.9, §34.3, App. H.18).
    #[must_use]
    pub fn to_gate_record_toml(&self, command: &str, log_path: &str) -> String {
        let arithmetic = format!(
            "mode=dry_run (fixture lock, live lock untouched), trigger={}, row={}, version={}->{}, touched_crates={}/{} (<=8), effort={}.{} agent-days (<=1.0), coupled_rows_consistent={}, lab_seeds_rerun={}, goldens_rerun={}, original_lock_blake3={}, bumped_lock_blake3={}",
            self.trigger_upstream_ask,
            self.row_id,
            self.from_version,
            self.to_version,
            self.touched_crates,
            self.max_crates,
            self.estimated_agent_days_tenths / 10,
            self.estimated_agent_days_tenths % 10,
            self.coupled_rows_consistent,
            self.lab_seeds_rerun,
            self.goldens_rerun,
            self.original_lock_digest,
            self.bumped_lock_digest
        );
        format!(
            "# Gate record for GATE-PIN-BUMP dry run (plan §29.9, §34.3, App. H.18; BD-020).\n\n\
             [gate]\n\
             id = \"GATE-PIN-BUMP\"\n\
             version = 1\n\
             milestone = \"M0\"\n\
             owner = \"§29.9\"\n\
             bead = \"fdc-program-upi.1.21\"\n\
             effect = \"Blocks\"\n\
             outcome = \"Passed\"\n\
             command = \"{}\"\n\
             log_path = \"{}\"\n\
             arithmetic = \"{}\"\n\
             licenses = \"ExactFixtures dry run rehearsing P-6 coupled pin bump on an isolated fixture lock (verified pass at <=8 crates and fail at 9 crates, fail on uncoupled lock/manifest/deny updates, and zero mutation of live franken-stack.lock).\"\n",
            escape_toml_basic(command),
            escape_toml_basic(log_path),
            escape_toml_basic(&arithmetic)
        )
    }
}

/// Execute `GATE-PIN-BUMP` dry run on a parsed fixture [`StackLock`] (never touches disk).
pub fn execute_pin_bump_dry_run(
    base_lock: &StackLock,
    plan: &PinBumpDryRunPlan,
) -> Result<PinBumpDryRunReport, Vec<StackFailure>> {
    let mut failures = Vec::new();
    let mut trace = Vec::new();
    let original_lock_digest = base_lock.canonical_digest().to_hex();

    if plan.touched_crates.len() > PIN_BUMP_MAX_CRATES {
        failures.push(StackFailure::stack_lock_drift(
            Some(plan.target_row_id.clone()),
            format!(
                "GATE-PIN-BUMP budget exceeded: {} touched crates > max {} ({:?})",
                plan.touched_crates.len(),
                PIN_BUMP_MAX_CRATES,
                plan.touched_crates
            ),
        ));
    }
    if plan.estimated_agent_days_tenths > PIN_BUMP_MAX_AGENT_DAYS_TENTHS {
        failures.push(StackFailure::stack_lock_drift(
            Some(plan.target_row_id.clone()),
            format!(
                "GATE-PIN-BUMP effort budget exceeded: {}.{} agent-days > max 1.0 agent-day",
                plan.estimated_agent_days_tenths / 10,
                plan.estimated_agent_days_tenths % 10
            ),
        ));
    }
    if !plan.coupled_cargo_lock_updated
        || !plan.coupled_manifest_updated
        || !plan.coupled_deny_clarify_updated
    {
        failures.push(StackFailure::stack_lock_drift(
            Some(plan.target_row_id.clone()),
            format!(
                "GATE-PIN-BUMP uncoupled bump: cargo_lock={} manifest={} deny_clarify={} (all coupled rows must move together)",
                plan.coupled_cargo_lock_updated,
                plan.coupled_manifest_updated,
                plan.coupled_deny_clarify_updated
            ),
        ));
    }
    if !plan.goldens_rerun || plan.lab_seeds_rerun == 0 {
        failures.push(StackFailure::stack_lock_drift(
            Some(plan.target_row_id.clone()),
            format!(
                "GATE-PIN-BUMP requires lab seeds and goldens re-run (lab_seeds_rerun={}, goldens_rerun={})",
                plan.lab_seeds_rerun, plan.goldens_rerun
            ),
        ));
    }

    let mut bumped = base_lock.clone();
    match bumped.row_mut(&plan.target_row_id) {
        None => {
            failures.push(StackFailure::stack_lock_drift(
                Some(plan.target_row_id.clone()),
                format!(
                    "target row '{}' not found in fixture franken-stack.lock",
                    plan.target_row_id
                ),
            ));
        }
        Some(row) => {
            if row.pin != plan.from_version {
                failures.push(StackFailure::stack_lock_drift(
                    Some(plan.target_row_id.clone()),
                    format!(
                        "base fixture row '{}' has pin '{}', expected from_version '{}'",
                        plan.target_row_id, row.pin, plan.from_version
                    ),
                ));
            }
            row.pin = plan.to_version.clone();
            if row.version.is_some() {
                row.version = Some(plan.to_version.clone());
            }
            row.checksum = Some(plan.to_checksum.clone());
            row.license_sha256 = Some(plan.to_license_sha256.clone());
            if let Err(err) = validate_row_pin_policy(row) {
                failures.push(err);
            }
        }
    }

    // Re-serialize and re-parse the bumped fixture lock to prove byte-identical round trip.
    let bumped_toml = bumped.to_canonical_toml();
    match StackLock::parse(&bumped_toml) {
        Ok(reparsed) => {
            if reparsed.to_canonical_toml() != bumped_toml {
                failures.push(StackFailure::stack_lock_drift(
                    Some(plan.target_row_id.clone()),
                    "bumped fixture lock failed byte-identical canonical round trip",
                ));
            }
        }
        Err(err) => failures.push(err),
    }

    let bumped_lock_digest = Digest32::blake3(bumped_toml.as_bytes()).to_hex();
    if failures.is_empty() {
        trace.push(StackTraceEvent {
            event: "pin_bump_dry_run_ok",
            row_id: Some(plan.target_row_id.clone()),
            closure: Some("main".to_owned()),
            digest: Some(bumped_lock_digest.clone()),
            refusal_code: None,
            exit_code: None,
            detail: format!(
                "{} -> {} touched_crates={}/{} seeds={}",
                plan.from_version,
                plan.to_version,
                plan.touched_crates.len(),
                PIN_BUMP_MAX_CRATES,
                plan.lab_seeds_rerun
            ),
        });
        Ok(PinBumpDryRunReport {
            trigger_upstream_ask: plan.trigger_upstream_ask.clone(),
            row_id: plan.target_row_id.clone(),
            from_version: plan.from_version.clone(),
            to_version: plan.to_version.clone(),
            original_lock_digest,
            bumped_lock_digest,
            touched_crates: plan.touched_crates.len(),
            max_crates: PIN_BUMP_MAX_CRATES,
            estimated_agent_days_tenths: plan.estimated_agent_days_tenths,
            max_agent_days_tenths: PIN_BUMP_MAX_AGENT_DAYS_TENTHS,
            lab_seeds_rerun: plan.lab_seeds_rerun,
            goldens_rerun: plan.goldens_rerun,
            coupled_rows_consistent: true,
            trace,
        })
    } else {
        Err(failures)
    }
}

/// Run the default M0 `GATE-PIN-BUMP` dry run against a clone of `<repo_root>/franken-stack.lock`.
pub fn run_repo_pin_bump_dry_run(
    repo_root: &Path,
) -> Result<PinBumpDryRunReport, Vec<StackFailure>> {
    let raw = fs::read_to_string(repo_root.join("franken-stack.lock")).map_err(|e| {
        vec![StackFailure::stack_lock_drift(
            None,
            format!("cannot read franken-stack.lock: {e}"),
        )]
    })?;
    let lock = StackLock::parse(&raw).map_err(|e| vec![e])?;
    execute_pin_bump_dry_run(&lock, &PinBumpDryRunPlan::m0_asupersync_rehearsal())
}

// ============================================================================
// Planted-defect runners for `e2e:stack-drift` (temp copy only, never mutates repo)
// ============================================================================

/// Execute `xtask stack drift --planted <kind>` on an isolated temporary copy of `repo_root`.
///
/// Supported kinds: `"checksum"`, `"short-git-id"`, `"toolchain"`, `"blob-id"`, `"binary-digest"`.
pub fn run_planted_stack_drift(
    repo_root: &Path,
    kind: &str,
) -> Result<StackDriftReport, Vec<StackFailure>> {
    let tmp = TempStackWorkspace::clone_from(repo_root, &format!("planted-drift-{kind}"));
    match kind {
        "checksum" => {
            let p = tmp.path().join("franken-stack.lock");
            let raw = fs::read_to_string(&p).unwrap_or_default();
            let bad = raw.replacen(
                PINNED_ASUPERSYNC_CHECKSUM,
                "0000000000000000000000000000000000000000000000000000000000000000",
                1,
            );
            let _ = fs::write(&p, bad);
        }
        "short-git-id" => {
            let p = tmp.path().join("franken-stack.lock");
            let raw = fs::read_to_string(&p).unwrap_or_default();
            let bad = raw.replacen("09fa00f3ff7670093ae7f53f7abd2bb1ca6b5d23", "09fa00f3ff", 1);
            let _ = fs::write(&p, bad);
        }
        "toolchain" => {
            let p = tmp.path().join("rust-toolchain.toml");
            let _ = fs::write(&p, "[toolchain]\nchannel = \"nightly-2026-07-06\"\n");
        }
        "blob-id" => {
            let p = tmp.path().join("registries/lifts.toml");
            let raw = fs::read_to_string(&p).unwrap_or_default();
            let bad = raw.replacen(
                "5cf0614a86d6ec7cf17a43b0e345ef74a6575a50",
                "1111111111111111111111111111111111111111",
                1,
            );
            let _ = fs::write(&p, bad);
        }
        "binary-digest" => {
            let bin_rel = "bin/fake_airlock.bin";
            let bin_full = tmp.path().join(bin_rel);
            if let Some(parent) = bin_full.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(&bin_full, b"tampered-airlock-binary");
            let p = tmp.path().join("franken-stack.lock");
            let mut raw = fs::read_to_string(&p).unwrap_or_default();
            raw.push_str(
                "\n[[row]]\n\
                 id = \"FD-FA-PLANTED\"\n\
                 posture = \"Airlock\"\n\
                 origin = \"franken_accounting\"\n\
                 pin = \"a9b50b3e8103141204a0dae0b9a08e32b66553ce\"\n\
                 binary_path = \"bin/fake_airlock.bin\"\n\
                 binary_digest = \"ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff\"\n\
                 confined_to = \"fdcare-bridge::fa\"\n\
                 admitted = \"M2\"\n\
                 status = \"admitted\"\n\
                 notes = \"Planted airlock binary drift fixture.\"\n",
            );
            let _ = fs::write(&p, raw);
        }
        other => {
            return Err(vec![StackFailure::stack_lock_drift(
                None,
                format!("unknown --planted drift kind '{other}'"),
            )]);
        }
    }
    check_stack_drift(tmp.path())
}

/// Execute `xtask check-cx --planted stray-cx` on an isolated temporary copy of `repo_root`.
pub fn run_planted_stray_cx(repo_root: &Path) -> Result<CxCheckReport, Vec<StackFailure>> {
    let tmp = TempStackWorkspace::clone_from(repo_root, "planted-stray-cx");
    let world_lib = tmp.path().join("crates/fdcare-world/src/lib.rs");
    let mut content = fs::read_to_string(&world_lib).unwrap_or_default();
    content.push_str("\nuse asupersync::Cx;\n");
    let _ = fs::write(&world_lib, content);
    check_cx_strict(tmp.path())
}

// ============================================================================
// CLI Entry Points for `xtask stack ...` & `xtask check-closure`
// ============================================================================

/// Execute `xtask stack <drift|show|pin-bump-dry-run>` and return exit code (0, 2, 6, 8).
pub fn run_stack_cli(args: &[String], repo_root: &Path) -> i32 {
    let (code, stdout, stderr) = execute_stack_subcommand(args, repo_root);
    if !stdout.is_empty() {
        print!("{stdout}");
    }
    if !stderr.is_empty() {
        eprint!("{stderr}");
    }
    code
}

/// Captured execution of `xtask stack ...` shared by CLI and in-process e2e harness.
pub fn execute_stack_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    const USAGE: &str = "Usage: xtask stack <drift [--planted <kind>]|show [--row <id>]|pin-bump-dry-run [--write-record]>\n";
    let Some(sub) = args.first().map(String::as_str) else {
        return (2, String::new(), USAGE.to_owned());
    };

    match sub {
        "-h" | "--help" | "help" => (0, USAGE.to_owned(), String::new()),
        "drift" => {
            let mut planted: Option<&str> = None;
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--planted" => {
                        if planted.is_some() {
                            return (2, String::new(), format!("duplicate --planted\n{USAGE}"));
                        }
                        let Some(val) = args
                            .get(i + 1)
                            .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                        else {
                            return (2, String::new(), format!("missing value after --planted\n{USAGE}"));
                        };
                        planted = Some(val.as_str());
                        i += 2;
                    }
                    "-h" | "--help" => return (0, USAGE.to_owned(), String::new()),
                    other => {
                        return (
                            2,
                            String::new(),
                            format!("unknown flag '{other}' for `xtask stack drift`\n{USAGE}"),
                        );
                    }
                }
            }
            let res = match planted {
                Some(kind) => run_planted_stack_drift(repo_root, kind),
                None => check_stack_drift(repo_root),
            };
            match res {
                Ok(rep) => (0, format!("{}\n", rep.to_json()), String::new()),
                Err(errs) => {
                    let code = errs.iter().map(|e| e.exit_code).max().unwrap_or(6);
                    let json = errs[0].to_json() + "\n";
                    let diag = errs
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("\n")
                        + "\n";
                    (code, json, diag)
                }
            }
        }
        "show" => {
            let mut row_filter: Option<&str> = None;
            let mut i = 1usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--row" => {
                        if row_filter.is_some() {
                            return (2, String::new(), format!("duplicate --row\n{USAGE}"));
                        }
                        let Some(val) = args
                            .get(i + 1)
                            .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                        else {
                            return (2, String::new(), format!("missing value after --row\n{USAGE}"));
                        };
                        row_filter = Some(val.as_str());
                        i += 2;
                    }
                    "-h" | "--help" => return (0, USAGE.to_owned(), String::new()),
                    other => {
                        return (
                            2,
                            String::new(),
                            format!("unknown flag '{other}' for `xtask stack show`\n{USAGE}"),
                        );
                    }
                }
            }
            let raw = match fs::read_to_string(repo_root.join("franken-stack.lock")) {
                Ok(s) => s,
                Err(e) => {
                    let f = StackFailure::stack_lock_drift(None, format!("cannot read lock: {e}"));
                    return (f.exit_code, format!("{}\n", f.to_json()), format!("{f}\n"));
                }
            };
            match StackLock::parse(&raw) {
                Ok(lock) => {
                    let mut out = String::new();
                    for r in &lock.rows {
                        if row_filter.is_some_and(|id| id != r.id) {
                            continue;
                        }
                        out.push_str(&format!(
                            "{} posture={} status={} pin={} confined_to={}\n",
                            r.id,
                            r.posture.as_str(),
                            r.status.as_str(),
                            r.pin,
                            r.confined_to
                        ));
                    }
                    (0, out, String::new())
                }
                Err(f) => (f.exit_code, format!("{}\n", f.to_json()), format!("{f}\n")),
            }
        }
        "pin-bump-dry-run" => {
            let mut write_record = false;
            for arg in &args[1..] {
                match arg.as_str() {
                    "--write-record" => {
                        if write_record {
                            return (2, String::new(), format!("duplicate --write-record\n{USAGE}"));
                        }
                        write_record = true;
                    }
                    "-h" | "--help" => return (0, USAGE.to_owned(), String::new()),
                    other => {
                        return (
                            2,
                            String::new(),
                            format!(
                                "unknown flag '{other}' for `xtask stack pin-bump-dry-run`\n{USAGE}"
                            ),
                        );
                    }
                }
            }
            match run_repo_pin_bump_dry_run(repo_root) {
                Ok(rep) => {
                    if write_record {
                        let rec = rep.to_gate_record_toml(
                            "cargo run -p xtask -- stack pin-bump-dry-run",
                            "target/test-logs/stack-drift.jsonl",
                        );
                        let p = repo_root.join("gate_records/GATE-PIN-BUMP.toml");
                        if let Err(e) = validate_writable_output_path(&p) {
                            return (5, String::new(), format!("{e}\n"));
                        }
                        if let Some(parent) = p.parent()
                            && let Err(e) = fs::create_dir_all(parent)
                        {
                            return (
                                5,
                                String::new(),
                                format!("failed creating {}: {e}\n", parent.display()),
                            );
                        }
                        if let Err(e) = fs::write(&p, rec) {
                            return (
                                5,
                                String::new(),
                                format!("failed writing {}: {e}\n", p.display()),
                            );
                        }
                    }
                    (0, format!("{}\n", rep.to_json()), String::new())
                }
                Err(errs) => {
                    let code = errs.iter().map(|e| e.exit_code).max().unwrap_or(6);
                    let json = errs[0].to_json() + "\n";
                    let diag = errs
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("\n")
                        + "\n";
                    (code, json, diag)
                }
            }
        }
        other => (
            2,
            String::new(),
            format!("unknown `xtask stack` subcommand '{other}'\n{USAGE}"),
        ),
    }
}

/// Captured execution of:
/// - `xtask check-closure [--build-ingest] [--write-record]`
/// - `xtask check-closure --verify-receipt <FILE> [--expected-output <64-hex>] [--check-airlock] [--allow-n-minus-1] [--json]`
pub fn execute_check_closure_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    const USAGE: &str = "Usage:\n  \
        xtask check-closure [--build-ingest] [--write-record]\n  \
        xtask check-closure --verify-receipt <FILE> [--expected-output <64-hex>] [--check-airlock] [--allow-n-minus-1] [--json]\n";
    let mut build_ingest = false;
    let mut write_record = false;
    let mut verify_receipt: Option<PathBuf> = None;
    let mut expected_output_raw: Option<String> = None;
    let mut check_airlock = false;
    let mut allow_n_minus_1 = false;
    let mut json_mode = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => return (0, USAGE.to_owned(), String::new()),
            "--build-ingest" => {
                if build_ingest {
                    return (2, String::new(), format!("duplicate --build-ingest\n{USAGE}"));
                }
                build_ingest = true;
                i += 1;
            }
            "--write-record" => {
                if write_record {
                    return (2, String::new(), format!("duplicate --write-record\n{USAGE}"));
                }
                write_record = true;
                i += 1;
            }
            "--verify-receipt" => {
                if verify_receipt.is_some() {
                    return (2, String::new(), format!("duplicate --verify-receipt\n{USAGE}"));
                }
                let Some(val) = args
                    .get(i + 1)
                    .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                else {
                    return (
                        2,
                        String::new(),
                        format!("missing file path after --verify-receipt\n{USAGE}"),
                    );
                };
                verify_receipt = Some(PathBuf::from(val));
                i += 2;
            }
            "--expected-output" => {
                if expected_output_raw.is_some() {
                    return (2, String::new(), format!("duplicate --expected-output\n{USAGE}"));
                }
                let Some(val) = args
                    .get(i + 1)
                    .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                else {
                    return (
                        2,
                        String::new(),
                        format!("missing 64-hex digest after --expected-output\n{USAGE}"),
                    );
                };
                expected_output_raw = Some(val.clone());
                i += 2;
            }
            "--check-airlock" => {
                if check_airlock {
                    return (2, String::new(), format!("duplicate --check-airlock\n{USAGE}"));
                }
                check_airlock = true;
                i += 1;
            }
            "--allow-n-minus-1" => {
                if allow_n_minus_1 {
                    return (2, String::new(), format!("duplicate --allow-n-minus-1\n{USAGE}"));
                }
                allow_n_minus_1 = true;
                i += 1;
            }
            "--json" => {
                if json_mode {
                    return (2, String::new(), format!("duplicate --json\n{USAGE}"));
                }
                json_mode = true;
                i += 1;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("unknown flag '{other}' for `xtask check-closure`\n{USAGE}"),
                );
            }
        }
    }

    if let Some(ref receipt_path) = verify_receipt {
        if build_ingest || write_record {
            return (
                2,
                String::new(),
                format!(
                    "--verify-receipt cannot be combined with --build-ingest or --write-record\n{USAGE}"
                ),
            );
        }
        let expected_output = match expected_output_raw.as_deref() {
            None => None,
            Some(hex) => {
                if !is_lower_hex_len(hex, 64) {
                    return (
                        2,
                        String::new(),
                        format!(
                            "--expected-output must be 64 lowercase hex characters, got '{hex}'\n{USAGE}"
                        ),
                    );
                }
                match Digest32::from_hex(hex) {
                    Ok(d) => Some(d),
                    Err(e) => {
                        return (
                            2,
                            String::new(),
                            format!("invalid --expected-output digest: {e}\n{USAGE}"),
                        );
                    }
                }
            }
        };
        let resolved_path = if receipt_path.is_absolute() {
            receipt_path.clone()
        } else {
            repo_root.join(receipt_path)
        };
        return match verify_closure_receipt_file(
            repo_root,
            &resolved_path,
            expected_output,
            check_airlock,
            allow_n_minus_1,
        ) {
            Ok(rep) => {
                let out = if json_mode {
                    format!("{}\n", rep.to_json())
                } else {
                    format!("{}\n", rep.summary_line())
                };
                (0, out, String::new())
            }
            Err(err) => {
                let out = if json_mode {
                    format!("{}\n", err.to_json())
                } else {
                    String::new()
                };
                (err.exit_code, out, format!("{err}\n"))
            }
        };
    }

    if expected_output_raw.is_some() || check_airlock || allow_n_minus_1 {
        return (
            2,
            String::new(),
            format!(
                "--expected-output, --check-airlock, and --allow-n-minus-1 require --verify-receipt <FILE>\n{USAGE}"
            ),
        );
    }

    match check_closure(repo_root, build_ingest) {
        Ok(rep) => {
            if write_record {
                let rec = rep.to_gate_record_toml(
                    "cargo run -p xtask -- check-closure",
                    "target/test-logs/stack-drift.jsonl",
                );
                let p = repo_root.join("gate_records/GATE-SUB-01.toml");
                if let Err(e) = validate_writable_output_path(&p) {
                    return (5, String::new(), format!("{e}\n"));
                }
                if let Some(parent) = p.parent()
                    && let Err(e) = fs::create_dir_all(parent)
                {
                    return (
                        5,
                        String::new(),
                        format!("failed creating {}: {e}\n", parent.display()),
                    );
                }
                if let Err(e) = fs::write(&p, rec) {
                    return (
                        5,
                        String::new(),
                        format!("failed writing {}: {e}\n", p.display()),
                    );
                }
            }
            (0, format!("{}\n", rep.to_json()), String::new())
        }
        Err(errs) => {
            let code = errs.iter().map(|e| e.exit_code).max().unwrap_or(8);
            let json = errs[0].to_json() + "\n";
            let diag = errs
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            (code, json, diag)
        }
    }
}

/// Captured execution of `xtask check-cx [--planted stray-cx]`.
pub fn execute_check_cx_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    const USAGE: &str = "Usage: xtask check-cx [--planted stray-cx]\n";
    let mut planted: Option<&str> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => return (0, USAGE.to_owned(), String::new()),
            "--planted" => {
                if planted.is_some() {
                    return (2, String::new(), format!("duplicate --planted\n{USAGE}"));
                }
                let Some(val) = args
                    .get(i + 1)
                    .filter(|s| !s.trim().is_empty() && !s.starts_with("--"))
                else {
                    return (2, String::new(), format!("missing value after --planted\n{USAGE}"));
                };
                planted = Some(val.as_str());
                i += 2;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("unknown flag '{other}' for `xtask check-cx`\n{USAGE}"),
                );
            }
        }
    }
    let res = match planted {
        Some("stray-cx") => run_planted_stray_cx(repo_root),
        Some(other) => Err(vec![StackFailure::cx_outside_runtime(format!(
            "unknown --planted cx kind '{other}'"
        ))]),
        None => check_cx_strict(repo_root),
    };
    match res {
        Ok(rep) => (0, format!("{}\n", rep.to_json()), String::new()),
        Err(errs) => {
            let code = errs.iter().map(|e| e.exit_code).max().unwrap_or(8);
            let json = errs[0].to_json() + "\n";
            let diag = errs
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            (code, json, diag)
        }
    }
}

// ============================================================================
// Internal Helpers
// ============================================================================

fn is_banned_in_main(pkg: &str) -> bool {
    BANNED_MAIN_CRATES.contains(&pkg)
        || BANNED_MAIN_PREFIXES
            .iter()
            .any(|prefix| pkg.starts_with(prefix))
}

fn find_dep_specs_in_manifest<'a>(doc: &'a Document, pkg_name: &str) -> Vec<(String, &'a Value)> {
    collect_all_manifest_dep_specs(doc)
        .into_iter()
        .filter(|(_, name, _)| name == pkg_name)
        .map(|(sec, _, val)| (sec, val))
        .collect()
}

fn collect_all_manifest_dep_specs(doc: &Document) -> Vec<(String, String, &Value)> {
    let mut out = Vec::new();
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(tbl) = doc.get(section).and_then(Value::as_table) {
            push_dep_specs(section, tbl, &mut out);
        }
    }
    if let Some(tbl) = doc
        .get_path(&["workspace", "dependencies"])
        .and_then(Value::as_table)
    {
        push_dep_specs("workspace.dependencies", tbl, &mut out);
    }
    if let Some(targets) = doc.get("target").and_then(Value::as_table) {
        for (cfg, cfg_val) in targets {
            for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
                if let Some(tbl) = cfg_val.get(section).and_then(Value::as_table) {
                    let label = format!("target.{cfg}.{section}");
                    push_dep_specs(&label, tbl, &mut out);
                }
            }
        }
    }
    out
}

fn push_dep_specs<'a>(
    section: &str,
    tbl: &'a BTreeMap<String, Value>,
    out: &mut Vec<(String, String, &'a Value)>,
) {
    for (alias, spec) in tbl {
        let pkg = spec
            .get("package")
            .and_then(Value::as_str)
            .unwrap_or(alias.as_str())
            .to_owned();
        out.push((section.to_owned(), pkg, spec));
    }
}

fn collect_workspace_crate_dirs(repo_root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let crates_dir = repo_root.join("crates");
    if let Ok(entries) = fs::read_dir(&crates_dir) {
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("Cargo.toml").is_file())
            .collect();
        dirs.sort();
        for d in dirs {
            if let Some(name) = d.file_name().and_then(|s| s.to_str()) {
                out.push((name.to_owned(), d));
            }
        }
    }
    let ingest_dir = repo_root.join("closures/ingest");
    if ingest_dir.join("Cargo.toml").is_file() {
        out.push(("fdcare-ingest".to_owned(), ingest_dir));
    }
    let xtask_dir = repo_root.join("xtask");
    if xtask_dir.join("Cargo.toml").is_file() {
        out.push(("xtask".to_owned(), xtask_dir));
    }
    out
}

fn collect_rs_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_rs_files_sorted(&p, out);
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

fn collect_all_files_sorted(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_all_files_sorted(&p, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

fn strip_rust_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut out = String::with_capacity(len);

    while i < len {
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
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

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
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

fn write_kv_str(out: &mut String, key: &str, val: &str) {
    out.push_str(key);
    out.push_str(" = ");
    write_toml_quoted(out, val);
    out.push('\n');
}

fn write_kv_str_array(out: &mut String, key: &str, vals: &[String]) {
    out.push_str(key);
    out.push_str(" = [");
    for (i, v) in vals.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_toml_quoted(out, v);
    }
    out.push_str("]\n");
}

fn write_toml_quoted(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn escape_toml_basic(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn push_opt_json_str(out: &mut String, val: Option<&str>) {
    match val {
        Some(s) => {
            out.push('"');
            push_json_escaped(out, s);
            out.push('"');
        }
        None => out.push_str("null"),
    }
}

fn push_json_escaped(out: &mut String, s: &str) {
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
}

// Isolated temporary workspace clone helper for planted-negative stack tests and e2e probes.
struct TempStackWorkspace {
    root: PathBuf,
}

impl TempStackWorkspace {
    fn clone_from(src_root: &Path, label: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let base = std::env::var_os("BUILD_SSD")
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var_os("BIG_SCRATCH").filter(|v| !v.is_empty()))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let root = base.join(format!("fdcare-stack-tmp-{pid}-{n}-{label}"));
        let _ = fs::create_dir_all(&root);

        for rel in [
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
        ] {
            let src = src_root.join(rel);
            if src.is_file() {
                let dst = root.join(rel);
                if let Some(parent) = dst.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::copy(&src, &dst);
            }
        }
        if src_root.join("data").is_dir() {
            copy_dir_shallow_skip_target(&src_root.join("data"), &root.join("data"));
        }
        if src_root.join("crates").is_dir() {
            copy_dir_shallow_skip_target(&src_root.join("crates"), &root.join("crates"));
        }
        if src_root.join("closures/ingest/src").is_dir() {
            copy_dir_shallow_skip_target(
                &src_root.join("closures/ingest/src"),
                &root.join("closures/ingest/src"),
            );
        }
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempStackWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn copy_dir_shallow_skip_target(src: &Path, dst: &Path) {
    let _ = fs::create_dir_all(dst);
    let Ok(entries) = fs::read_dir(src) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        if name == "target" {
            continue;
        }
        let target = dst.join(name);
        if p.is_dir() {
            copy_dir_shallow_skip_target(&p, &target);
        } else if p.is_file() {
            let _ = fs::copy(&p, &target);
        }
    }
}

// ============================================================================
// FMT-CLOSURE-1: ClosureReceipt strict TOML codec (§29.5, App. H.24, ADR-SUB-08)
// ============================================================================

/// `[meta].schema` of frozen `FMT-CLOSURE-1`.
pub const FMT_CLOSURE_1_SCHEMA: &str = "fdcare.closure/1";
/// `[meta].format` of frozen `FMT-CLOSURE-1`.
pub const FMT_CLOSURE_1_FORMAT: &str = "FMT-CLOSURE-1";
/// `[meta].schema` of the `N−1` compatibility header.
pub const FMT_CLOSURE_0_SCHEMA: &str = "fdcare.closure/0";
/// `[meta].format` of the `N−1` compatibility header.
pub const FMT_CLOSURE_0_FORMAT: &str = "FMT-CLOSURE-0";
/// Domain separation prefix for [`ClosureReceipt::canonical_digest`].
pub const FMT_CLOSURE_1_DOMAIN: &[u8] = b"fdcare:closure-receipt:v1\0";
/// Maximum byte length accepted for text fields in `FMT-CLOSURE-1`.
pub const MAX_CLOSURE_FIELD_LEN: usize = 256;

/// Frozen schema signature of `FMT-CLOSURE-1`; its BLAKE3 is `registries/formats.toml`'s `schema_digest`.
pub const FMT_CLOSURE_1_SCHEMA_SIGNATURE: &str = "FMT-CLOSURE-1|v1|text-toml-strict|schema=fdcare.closure/1\
|meta=schema,format|receipt=row,source_tree,dependency_closure,command_env,output,sibling_trees\
|sibling=name,blake3|retrieval=origin,commit,retrieved_by,retrieved_at,remote_fetchable,archive_blake3\
|rebuilt_on=host,os_arch,rebuilt_at,clean_dir,output_blake3\
|invariant=rebuilt_on.clean_dir==true&&rebuilt_on.output_blake3==receipt.output(529)\
|order=sibling_trees strictly ascending by name";

/// Wire version decoded from a `FMT-CLOSURE-1` / `FMT-CLOSURE-0` document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureWireVersion {
    V1,
    V0,
}

/// One path-based sibling source tree bound into a [`ClosureReceipt`] (§29.5, App. H.24).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SiblingTreeDigest {
    pub name: String,
    pub blake3: Digest32,
}

/// P-9 source-availability receipt bound into a [`ClosureReceipt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrievalReceipt {
    pub origin: String,
    pub commit: String,
    pub retrieved_by: String,
    pub retrieved_at: String,
    pub remote_fetchable: bool,
    pub archive_blake3: Digest32,
}

/// Clean-directory rebuild attestation bound into a [`ClosureReceipt`] (`ADR-SUB-08`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebuildAttestation {
    pub host: String,
    pub os_arch: String,
    pub rebuilt_at: String,
    pub clean_dir: bool,
    pub output_blake3: Digest32,
}

/// Structured error returned by `FMT-CLOSURE-1` decoding and verification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureReceiptError {
    pub code: &'static str,
    pub exit_code: i32,
    pub fix: &'static str,
    pub detail: String,
}

impl ClosureReceiptError {
    fn contract(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-526",
            exit_code: 8,
            fix: "xtask freeze-formats --check",
            detail: detail.into(),
        }
    }

    fn pin_drift(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-513",
            exit_code: 6,
            fix: "xtask stack drift",
            detail: detail.into(),
        }
    }

    fn not_reproducible(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-529",
            exit_code: 8,
            fix: "archive the gap",
            detail: detail.into(),
        }
    }

    fn airlock_mismatch(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-514",
            exit_code: 8,
            fix: "rebuild at the pin",
            detail: detail.into(),
        }
    }

    fn airlock_missing_row(detail: impl Into<String>) -> Self {
        Self {
            code: "FDCARE-REF-524",
            exit_code: 8,
            fix: "wait, or draft an amendment",
            detail: detail.into(),
        }
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(192);
        out.push_str("{\"ok\":false,\"refusal_code\":\"");
        push_json_escaped(&mut out, self.code);
        out.push_str("\",\"exit_code\":");
        out.push_str(&self.exit_code.to_string());
        out.push_str(",\"refusal_fix\":\"");
        push_json_escaped(&mut out, self.fix);
        out.push_str("\",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

impl fmt::Display for ClosureReceiptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (exit {}): {} [fix: {}]",
            self.code, self.exit_code, self.detail, self.fix
        )
    }
}

/// `FMT-CLOSURE-1` (`ClosureReceipt`, §29.5, App. H.24, `ADR-SUB-08`): binds the four closure
/// digests (`source_tree`, `dependency_closure`, `command_env`, `output`), reached sibling trees,
/// the P-9 `retrieval` source-availability receipt, and the clean-rebuild `rebuilt_on` attestation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureReceipt {
    pub row: String,
    pub source_tree: Digest32,
    pub dependency_closure: Digest32,
    pub command_env: Digest32,
    pub output: Digest32,
    pub sibling_trees: Vec<SiblingTreeDigest>,
    pub retrieval: RetrievalReceipt,
    pub rebuilt_on: RebuildAttestation,
}

fn is_lower_hex_len(raw: &str, expected_len: usize) -> bool {
    raw.len() == expected_len
        && raw
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_closure_text_field(
    field: &str,
    val: &str,
    max_len: usize,
) -> Result<(), ClosureReceiptError> {
    if val.trim().is_empty() || val != val.trim() {
        return Err(ClosureReceiptError::contract(format!(
            "FMT-CLOSURE-1 field '{field}' must be non-empty without leading/trailing whitespace"
        )));
    }
    if val.len() > max_len {
        return Err(ClosureReceiptError::contract(format!(
            "FMT-CLOSURE-1 field '{field}' exceeds {max_len} bytes ({})",
            val.len()
        )));
    }
    if val.chars().any(char::is_control) {
        return Err(ClosureReceiptError::contract(format!(
            "FMT-CLOSURE-1 field '{field}' must not contain control characters"
        )));
    }
    Ok(())
}

fn is_valid_utc_timestamp(raw: &str) -> bool {
    let b = raw.as_bytes();
    if b.len() != 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return false;
    }
    let digit_positions = [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18];
    if !digit_positions.iter().all(|&i| b[i].is_ascii_digit()) {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day), Ok(hour), Ok(min), Ok(sec)) = (
        raw[0..4].parse::<u32>(),
        raw[5..7].parse::<u32>(),
        raw[8..10].parse::<u32>(),
        raw[11..13].parse::<u32>(),
        raw[14..16].parse::<u32>(),
        raw[17..19].parse::<u32>(),
    ) else {
        return false;
    };
    if !(1970..=2100).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || hour > 23
        || min > 59
        || sec > 59
    {
        return false;
    }
    let leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    day <= max_day
}

fn escape_closure_toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn check_allowed_toml_keys(
    section: &str,
    tbl: &BTreeMap<String, fdcare_core::registry::TomlValue>,
    allowed: &[&str],
) -> Result<(), ClosureReceiptError> {
    for k in tbl.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(ClosureReceiptError::contract(format!(
                "FMT-CLOSURE-1 unexpected key '{k}' in {section}"
            )));
        }
    }
    Ok(())
}

fn req_core_str<'a>(
    section: &str,
    tbl: &'a BTreeMap<String, fdcare_core::registry::TomlValue>,
    key: &str,
) -> Result<&'a str, ClosureReceiptError> {
    tbl.get(key)
        .and_then(fdcare_core::registry::TomlValue::as_str)
        .ok_or_else(|| {
            ClosureReceiptError::contract(format!(
                "FMT-CLOSURE-1 missing or non-string '{section}.{key}'"
            ))
        })
}

fn req_core_bool(
    section: &str,
    tbl: &BTreeMap<String, fdcare_core::registry::TomlValue>,
    key: &str,
) -> Result<bool, ClosureReceiptError> {
    tbl.get(key)
        .and_then(fdcare_core::registry::TomlValue::as_bool)
        .ok_or_else(|| {
            ClosureReceiptError::contract(format!(
                "FMT-CLOSURE-1 missing or non-bool '{section}.{key}'"
            ))
        })
}

fn req_core_digest32(
    section: &str,
    tbl: &BTreeMap<String, fdcare_core::registry::TomlValue>,
    key: &str,
) -> Result<Digest32, ClosureReceiptError> {
    let raw = req_core_str(section, tbl, key)?;
    if !is_lower_hex_len(raw, 64) {
        return Err(ClosureReceiptError::contract(format!(
            "FMT-CLOSURE-1 '{section}.{key}' must be 64 lowercase hex characters, got '{raw}'"
        )));
    }
    Digest32::from_hex(raw).map_err(|e| {
        ClosureReceiptError::contract(format!("FMT-CLOSURE-1 invalid digest '{section}.{key}': {e}"))
    })
}

impl ClosureReceipt {
    /// Validate every `FMT-CLOSURE-1` structural, P-9, canonical-ordering, and reproducibility
    /// (`FDCARE-REF-529`) invariant.
    pub fn validate(&self) -> Result<(), ClosureReceiptError> {
        validate_closure_text_field("receipt.row", &self.row, 128)?;
        validate_closure_text_field("retrieval.origin", &self.retrieval.origin, MAX_CLOSURE_FIELD_LEN)?;
        if !is_lower_hex_len(&self.retrieval.commit, 40) {
            return Err(ClosureReceiptError::pin_drift(format!(
                "FMT-CLOSURE-1 retrieval.commit must be a full 40-char lowercase git commit id (P-9), got '{}'",
                self.retrieval.commit
            )));
        }
        validate_closure_text_field("retrieval.retrieved_by", &self.retrieval.retrieved_by, 128)?;
        if !is_valid_utc_timestamp(&self.retrieval.retrieved_at) {
            return Err(ClosureReceiptError::contract(format!(
                "FMT-CLOSURE-1 retrieval.retrieved_at must be ISO-8601 UTC YYYY-MM-DDTHH:MM:SSZ, got '{}'",
                self.retrieval.retrieved_at
            )));
        }
        validate_closure_text_field("rebuilt_on.host", &self.rebuilt_on.host, 128)?;
        validate_closure_text_field("rebuilt_on.os_arch", &self.rebuilt_on.os_arch, 64)?;
        if !is_valid_utc_timestamp(&self.rebuilt_on.rebuilt_at) {
            return Err(ClosureReceiptError::contract(format!(
                "FMT-CLOSURE-1 rebuilt_on.rebuilt_at must be ISO-8601 UTC YYYY-MM-DDTHH:MM:SSZ, got '{}'",
                self.rebuilt_on.rebuilt_at
            )));
        }
        if self.rebuilt_on.rebuilt_at < self.retrieval.retrieved_at {
            return Err(ClosureReceiptError::contract(format!(
                "FMT-CLOSURE-1 rebuilt_on.rebuilt_at '{}' precedes retrieval.retrieved_at '{}'",
                self.rebuilt_on.rebuilt_at, self.retrieval.retrieved_at
            )));
        }
        let mut prev_name: Option<&str> = None;
        for sib in &self.sibling_trees {
            validate_closure_text_field("receipt.sibling_trees.name", &sib.name, 128)?;
            if let Some(prev) = prev_name
                && sib.name.as_str() <= prev
            {
                return Err(ClosureReceiptError::contract(format!(
                    "FMT-CLOSURE-1 sibling_trees must be strictly ascending with unique names ('{}' after '{prev}')",
                    sib.name
                )));
            }
            prev_name = Some(sib.name.as_str());
        }
        if !self.rebuilt_on.clean_dir {
            return Err(ClosureReceiptError::not_reproducible(format!(
                "closure row '{}' was not rebuilt in a clean directory (ADR-SUB-08)",
                self.row
            )));
        }
        self.verify_rebuild_output(self.rebuilt_on.output_blake3)
    }

    /// Verify a clean rebuild produced bit-for-bit identical output (`FDCARE-REF-529`, exit `8`).
    pub fn verify_rebuild_output(&self, rebuilt_output: Digest32) -> Result<(), ClosureReceiptError> {
        if rebuilt_output != self.output {
            return Err(ClosureReceiptError::not_reproducible(format!(
                "closure row '{}' rebuild output mismatch: expected={}, rebuilt={}",
                self.row,
                self.output.to_hex(),
                rebuilt_output.to_hex()
            )));
        }
        Ok(())
    }

    fn render_toml(&self, schema: &str, format: &str) -> String {
        let siblings = if self.sibling_trees.is_empty() {
            "[]".to_owned()
        } else {
            let items: Vec<String> = self
                .sibling_trees
                .iter()
                .map(|s| {
                    format!(
                        "{{ name = {}, blake3 = \"{}\" }}",
                        escape_closure_toml_str(&s.name),
                        s.blake3.to_hex()
                    )
                })
                .collect();
            format!("[{}]", items.join(", "))
        };
        format!(
            "[meta]\n\
             schema = \"{schema}\"\n\
             format = \"{format}\"\n\
             \n\
             [receipt]\n\
             row = {}\n\
             source_tree = \"{}\"\n\
             dependency_closure = \"{}\"\n\
             command_env = \"{}\"\n\
             output = \"{}\"\n\
             sibling_trees = {siblings}\n\
             \n\
             [retrieval]\n\
             origin = {}\n\
             commit = {}\n\
             retrieved_by = {}\n\
             retrieved_at = {}\n\
             remote_fetchable = {}\n\
             archive_blake3 = \"{}\"\n\
             \n\
             [rebuilt_on]\n\
             host = {}\n\
             os_arch = {}\n\
             rebuilt_at = {}\n\
             clean_dir = {}\n\
             output_blake3 = \"{}\"\n",
            escape_closure_toml_str(&self.row),
            self.source_tree.to_hex(),
            self.dependency_closure.to_hex(),
            self.command_env.to_hex(),
            self.output.to_hex(),
            escape_closure_toml_str(&self.retrieval.origin),
            escape_closure_toml_str(&self.retrieval.commit),
            escape_closure_toml_str(&self.retrieval.retrieved_by),
            escape_closure_toml_str(&self.retrieval.retrieved_at),
            self.retrieval.remote_fetchable,
            self.retrieval.archive_blake3.to_hex(),
            escape_closure_toml_str(&self.rebuilt_on.host),
            escape_closure_toml_str(&self.rebuilt_on.os_arch),
            escape_closure_toml_str(&self.rebuilt_on.rebuilt_at),
            self.rebuilt_on.clean_dir,
            self.rebuilt_on.output_blake3.to_hex(),
        )
    }

    /// Canonical `FMT-CLOSURE-1` TOML serialization (deterministic, bit-stable).
    #[must_use]
    pub fn to_canonical_toml(&self) -> String {
        self.render_toml(FMT_CLOSURE_1_SCHEMA, FMT_CLOSURE_1_FORMAT)
    }

    /// `N−1` compatibility (`FMT-CLOSURE-0`) TOML rendering for golden/reader testing.
    #[must_use]
    pub fn to_v0_toml_for_compat_test(&self) -> String {
        self.render_toml(FMT_CLOSURE_0_SCHEMA, FMT_CLOSURE_0_FORMAT)
    }

    /// Domain-separated canonical BLAKE3 digest of this `ClosureReceipt` (§32.4
    /// `CrossingContract.producer`, §29.12 `BoundaryContract.closure`).
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        let body = self.to_canonical_toml();
        let mut preimage = Vec::with_capacity(FMT_CLOSURE_1_DOMAIN.len() + body.len());
        preimage.extend_from_slice(FMT_CLOSURE_1_DOMAIN);
        preimage.extend_from_slice(body.as_bytes());
        Digest32::blake3(&preimage)
    }

    /// Strictly decode a `FMT-CLOSURE-1` document (refuses `N−1`).
    pub fn decode_canonical(raw: &str) -> Result<Self, ClosureReceiptError> {
        let (receipt, _) = Self::decode_with_compat(raw, false)?;
        Ok(receipt)
    }

    /// Strictly decode a `FMT-CLOSURE-1` document, optionally accepting `N−1` (`FMT-CLOSURE-0`).
    pub fn decode_with_compat(
        raw: &str,
        allow_n_minus_1: bool,
    ) -> Result<(Self, ClosureWireVersion), ClosureReceiptError> {
        let doc = fdcare_core::registry::parse_toml(raw).map_err(|e| {
            ClosureReceiptError::contract(format!("FMT-CLOSURE-1 TOML parse error: {e}"))
        })?;
        check_allowed_toml_keys(
            "root",
            &doc.root,
            &["meta", "receipt", "retrieval", "rebuilt_on"],
        )?;

        let meta = doc
            .root
            .get("meta")
            .and_then(fdcare_core::registry::TomlValue::as_table)
            .ok_or_else(|| ClosureReceiptError::contract("FMT-CLOSURE-1 missing [meta] table"))?;
        check_allowed_toml_keys("[meta]", meta, &["schema", "format"])?;
        let schema = req_core_str("[meta]", meta, "schema")?;
        let format = req_core_str("[meta]", meta, "format")?;
        let version = match (schema, format) {
            (FMT_CLOSURE_1_SCHEMA, FMT_CLOSURE_1_FORMAT) => ClosureWireVersion::V1,
            (FMT_CLOSURE_0_SCHEMA, FMT_CLOSURE_0_FORMAT) if allow_n_minus_1 => {
                ClosureWireVersion::V0
            }
            _ => {
                return Err(ClosureReceiptError::contract(format!(
                    "FMT-CLOSURE-1 unsupported [meta] schema='{schema}' format='{format}' (allow_n_minus_1={allow_n_minus_1})"
                )));
            }
        };

        let rec = doc
            .root
            .get("receipt")
            .and_then(fdcare_core::registry::TomlValue::as_table)
            .ok_or_else(|| ClosureReceiptError::contract("FMT-CLOSURE-1 missing [receipt] table"))?;
        check_allowed_toml_keys(
            "[receipt]",
            rec,
            &[
                "row",
                "source_tree",
                "dependency_closure",
                "command_env",
                "output",
                "sibling_trees",
            ],
        )?;
        let row = req_core_str("[receipt]", rec, "row")?.to_owned();
        let source_tree = req_core_digest32("[receipt]", rec, "source_tree")?;
        let dependency_closure = req_core_digest32("[receipt]", rec, "dependency_closure")?;
        let command_env = req_core_digest32("[receipt]", rec, "command_env")?;
        let output = req_core_digest32("[receipt]", rec, "output")?;
        let sib_arr = rec
            .get("sibling_trees")
            .and_then(fdcare_core::registry::TomlValue::as_array)
            .ok_or_else(|| {
                ClosureReceiptError::contract("FMT-CLOSURE-1 missing or non-array [receipt].sibling_trees")
            })?;
        let mut sibling_trees = Vec::with_capacity(sib_arr.len());
        for (idx, item) in sib_arr.iter().enumerate() {
            let tbl = item.as_table().ok_or_else(|| {
                ClosureReceiptError::contract(format!(
                    "FMT-CLOSURE-1 [receipt].sibling_trees[{idx}] must be an inline table"
                ))
            })?;
            let sec = format!("[receipt].sibling_trees[{idx}]");
            check_allowed_toml_keys(&sec, tbl, &["name", "blake3"])?;
            let name = req_core_str(&sec, tbl, "name")?.to_owned();
            let blake3 = req_core_digest32(&sec, tbl, "blake3")?;
            sibling_trees.push(SiblingTreeDigest { name, blake3 });
        }

        let ret = doc
            .root
            .get("retrieval")
            .and_then(fdcare_core::registry::TomlValue::as_table)
            .ok_or_else(|| {
                ClosureReceiptError::contract("FMT-CLOSURE-1 missing [retrieval] table")
            })?;
        check_allowed_toml_keys(
            "[retrieval]",
            ret,
            &[
                "origin",
                "commit",
                "retrieved_by",
                "retrieved_at",
                "remote_fetchable",
                "archive_blake3",
            ],
        )?;
        let retrieval = RetrievalReceipt {
            origin: req_core_str("[retrieval]", ret, "origin")?.to_owned(),
            commit: req_core_str("[retrieval]", ret, "commit")?.to_owned(),
            retrieved_by: req_core_str("[retrieval]", ret, "retrieved_by")?.to_owned(),
            retrieved_at: req_core_str("[retrieval]", ret, "retrieved_at")?.to_owned(),
            remote_fetchable: req_core_bool("[retrieval]", ret, "remote_fetchable")?,
            archive_blake3: req_core_digest32("[retrieval]", ret, "archive_blake3")?,
        };

        let reb = doc
            .root
            .get("rebuilt_on")
            .and_then(fdcare_core::registry::TomlValue::as_table)
            .ok_or_else(|| {
                ClosureReceiptError::contract("FMT-CLOSURE-1 missing [rebuilt_on] table")
            })?;
        check_allowed_toml_keys(
            "[rebuilt_on]",
            reb,
            &["host", "os_arch", "rebuilt_at", "clean_dir", "output_blake3"],
        )?;
        let rebuilt_on = RebuildAttestation {
            host: req_core_str("[rebuilt_on]", reb, "host")?.to_owned(),
            os_arch: req_core_str("[rebuilt_on]", reb, "os_arch")?.to_owned(),
            rebuilt_at: req_core_str("[rebuilt_on]", reb, "rebuilt_at")?.to_owned(),
            clean_dir: req_core_bool("[rebuilt_on]", reb, "clean_dir")?,
            output_blake3: req_core_digest32("[rebuilt_on]", reb, "output_blake3")?,
        };

        let receipt = Self {
            row,
            source_tree,
            dependency_closure,
            command_env,
            output,
            sibling_trees,
            retrieval,
            rebuilt_on,
        };
        receipt.validate()?;
        Ok((receipt, version))
    }
}

/// Structured summary returned by [`verify_closure_receipt_file`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureReceiptVerification {
    pub path: String,
    pub wire_version: ClosureWireVersion,
    pub row: String,
    pub receipt_digest: Digest32,
    pub source_tree: Digest32,
    pub output: Digest32,
    pub sibling_count: usize,
    pub expected_output_verified: bool,
    pub airlock_row_verified: bool,
}

impl ClosureReceiptVerification {
    #[must_use]
    pub fn summary_line(&self) -> String {
        let ver = match self.wire_version {
            ClosureWireVersion::V1 => "v1",
            ClosureWireVersion::V0 => "v0",
        };
        format!(
            "ok: check-closure --verify-receipt (format=FMT-CLOSURE-1, version={ver}, row={}, receipt_digest={}, output={}, siblings={}, expected_output_verified={}, airlock_row_verified={})",
            self.row,
            self.receipt_digest.to_hex(),
            self.output.to_hex(),
            self.sibling_count,
            self.expected_output_verified,
            self.airlock_row_verified,
        )
    }

    #[must_use]
    pub fn to_json(&self) -> String {
        let ver = match self.wire_version {
            ClosureWireVersion::V1 => "v1",
            ClosureWireVersion::V0 => "v0",
        };
        let mut out = String::with_capacity(320);
        out.push_str("{\"ok\":true,\"command\":\"check-closure\",\"mode\":\"verify-receipt\",\"format\":\"FMT-CLOSURE-1\",\"wire_version\":\"");
        out.push_str(ver);
        out.push_str("\",\"path\":\"");
        push_json_escaped(&mut out, &self.path);
        out.push_str("\",\"row\":\"");
        push_json_escaped(&mut out, &self.row);
        out.push_str("\",\"receipt_digest\":\"");
        out.push_str(&self.receipt_digest.to_hex());
        out.push_str("\",\"source_tree\":\"");
        out.push_str(&self.source_tree.to_hex());
        out.push_str("\",\"output\":\"");
        out.push_str(&self.output.to_hex());
        out.push_str("\",\"sibling_count\":");
        out.push_str(&self.sibling_count.to_string());
        out.push_str(",\"expected_output_verified\":");
        out.push_str(if self.expected_output_verified { "true" } else { "false" });
        out.push_str(",\"airlock_row_verified\":");
        out.push_str(if self.airlock_row_verified { "true" } else { "false" });
        out.push('}');
        out
    }
}

fn is_macos_os_root_symlink(path: &Path) -> bool {
    cfg!(target_os = "macos")
        && matches!(
            path.to_str(),
            Some("/tmp" | "/var" | "/etc")
        )
}

fn validate_no_symlink_components(path: &Path, label: &str) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err(format!("{label} path must not be empty"));
    }
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(format!(
            "{label} '{}' must not contain '..' components",
            path.display()
        ));
    }
    let mut current = PathBuf::new();
    for part in path.components() {
        current.push(part.as_os_str());
        if matches!(part, Component::RootDir | Component::Prefix(_) | Component::CurDir) {
            continue;
        }
        if is_macos_os_root_symlink(&current) {
            continue;
        }
        let meta = fs::symlink_metadata(&current).map_err(|e| {
            format!("cannot stat {label} component '{}': {e}", current.display())
        })?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "{label} '{}' traverses symlink component '{}' (no symlinks)",
                path.display(),
                current.display()
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_writable_output_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Err("output path must not be empty".to_owned());
    }
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(format!(
            "refusing output path '{}' containing '..'",
            path.display()
        ));
    }
    let mut current = PathBuf::new();
    let total = path.components().count();
    for (idx, part) in path.components().enumerate() {
        current.push(part.as_os_str());
        if matches!(part, Component::RootDir | Component::Prefix(_) | Component::CurDir) {
            continue;
        }
        let is_leaf = idx + 1 == total;
        if !is_leaf && is_macos_os_root_symlink(&current) {
            continue;
        }
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "refusing to write through symlink '{}'",
                        current.display()
                    ));
                }
                if is_leaf && meta.is_dir() {
                    return Err(format!(
                        "refusing to overwrite directory '{}'",
                        current.display()
                    ));
                }
                if !is_leaf && !meta.is_dir() {
                    return Err(format!(
                        "non-directory parent component '{}'",
                        current.display()
                    ));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "cannot inspect output path component '{}': {e}",
                    current.display()
                ));
            }
        }
    }
    Ok(())
}

fn read_ordinary_toml_file(path: &Path, label: &str) -> Result<String, ClosureReceiptError> {
    const MAX_BYTES: u64 = 1024 * 1024;
    validate_no_symlink_components(path, label).map_err(ClosureReceiptError::contract)?;
    let meta = fs::symlink_metadata(path).map_err(|e| {
        ClosureReceiptError::contract(format!("cannot stat {label} '{}': {e}", path.display()))
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(ClosureReceiptError::contract(format!(
            "{label} '{}' must be an ordinary file (no symlinks)",
            path.display()
        )));
    }
    let file = fs::File::open(path).map_err(|e| {
        ClosureReceiptError::contract(format!("cannot open {label} '{}': {e}", path.display()))
    })?;
    let fmeta = file.metadata().map_err(|e| {
        ClosureReceiptError::contract(format!("cannot fstat {label} '{}': {e}", path.display()))
    })?;
    if !fmeta.is_file() {
        return Err(ClosureReceiptError::contract(format!(
            "{label} '{}' is not a regular file",
            path.display()
        )));
    }
    if fmeta.len() > MAX_BYTES {
        return Err(ClosureReceiptError::contract(format!(
            "{label} '{}' exceeds 1 MiB bound ({} bytes)",
            path.display(),
            fmeta.len()
        )));
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| {
            ClosureReceiptError::contract(format!("cannot read {label} '{}': {e}", path.display()))
        })?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(ClosureReceiptError::contract(format!(
            "{label} '{}' exceeds 1 MiB bound while reading",
            path.display()
        )));
    }
    String::from_utf8(bytes).map_err(|e| {
        ClosureReceiptError::contract(format!("{label} '{}' is not UTF-8: {e}", path.display()))
    })
}

fn verify_receipt_against_airlock_registry(
    repo_root: &Path,
    receipt: &ClosureReceipt,
) -> Result<(), ClosureReceiptError> {
    let airlocks_path = repo_root.join("registries/airlocks.toml");
    let raw = read_ordinary_toml_file(&airlocks_path, "registries/airlocks.toml")?;
    let doc = fdcare_core::registry::parse_toml(&raw).map_err(|e| {
        ClosureReceiptError::contract(format!("registries/airlocks.toml parse error: {e}"))
    })?;
    let meta = doc
        .root
        .get("meta")
        .and_then(fdcare_core::registry::TomlValue::as_table)
        .ok_or_else(|| ClosureReceiptError::contract("registries/airlocks.toml missing [meta]"))?;
    let schema = req_core_str("[meta]", meta, "schema")?;
    let format = req_core_str("[meta]", meta, "format")?;
    if schema != "fdcare.airlocks/1" || format != "FMT-AIRLOCK-1" {
        return Err(ClosureReceiptError::contract(format!(
            "registries/airlocks.toml unexpected [meta] schema='{schema}' format='{format}'"
        )));
    }
    let recorded_digest = req_core_str("[meta]", meta, "digest")?;
    let computed_digest = fdcare_core::registry::canonical_digest(&doc).to_hex();
    if recorded_digest != computed_digest {
        return Err(ClosureReceiptError::contract(format!(
            "registries/airlocks.toml [meta].digest mismatch: recorded={recorded_digest}, computed={computed_digest}"
        )));
    }
    let rows = doc
        .root
        .get("airlock")
        .and_then(fdcare_core::registry::TomlValue::as_array)
        .ok_or_else(|| {
            ClosureReceiptError::contract("registries/airlocks.toml missing [[airlock]] array")
        })?;
    let mut matched = None;
    for item in rows {
        if let Some(tbl) = item.as_table()
            && tbl.get("id").and_then(fdcare_core::registry::TomlValue::as_str)
                == Some(receipt.row.as_str())
        {
            if matched.is_some() {
                return Err(ClosureReceiptError::contract(format!(
                    "duplicate [[airlock]] row id '{}' in registries/airlocks.toml",
                    receipt.row
                )));
            }
            matched = Some(tbl);
        }
    }
    let Some(row) = matched else {
        return Err(ClosureReceiptError::airlock_missing_row(format!(
            "no [[airlock]] row '{}' in registries/airlocks.toml",
            receipt.row
        )));
    };
    let row_status = req_core_str("[[airlock]]", row, "status")?;
    if row_status != "active" {
        return Err(ClosureReceiptError::airlock_missing_row(format!(
            "[[airlock]] row '{}' has status '{row_status}' (must be 'active' for admission)",
            receipt.row
        )));
    }
    let row_closure = req_core_digest32("[[airlock]]", row, "closure")?;
    let row_producer = req_core_digest32("[[airlock]]", row, "producer")?;
    if row_producer != row_closure {
        return Err(ClosureReceiptError::contract(format!(
            "registries/airlocks.toml row '{}' producer={} != closure={}",
            receipt.row,
            row_producer.to_hex(),
            row_closure.to_hex()
        )));
    }
    if receipt.source_tree != row_closure {
        return Err(ClosureReceiptError::airlock_mismatch(format!(
            "closure receipt source_tree={} disagrees with registries/airlocks.toml row '{}' closure={}",
            receipt.source_tree.to_hex(),
            receipt.row,
            row_closure.to_hex()
        )));
    }
    let row_binary = req_core_digest32("[[airlock]]", row, "binary")?;
    if receipt.output != row_binary {
        return Err(ClosureReceiptError::airlock_mismatch(format!(
            "closure receipt output={} disagrees with registries/airlocks.toml row '{}' binary={}",
            receipt.output.to_hex(),
            receipt.row,
            row_binary.to_hex()
        )));
    }

    let mut expected_siblings = Vec::new();
    if let Some(sib_val) = row.get("sibling_trees") {
        let sib_arr = sib_val.as_array().ok_or_else(|| {
            ClosureReceiptError::contract(
                "registries/airlocks.toml sibling_trees must be an array",
            )
        })?;
        for (idx, item) in sib_arr.iter().enumerate() {
            let tbl = item.as_table().ok_or_else(|| {
                ClosureReceiptError::contract(format!(
                    "registries/airlocks.toml sibling_trees[{idx}] must be an inline table"
                ))
            })?;
            let path = req_core_str("[[airlock]].sibling_trees", tbl, "path")?.to_owned();
            let digest = req_core_digest32("[[airlock]].sibling_trees", tbl, "digest")?;
            expected_siblings.push(SiblingTreeDigest {
                name: path,
                blake3: digest,
            });
        }
    }
    expected_siblings.sort();
    if receipt.sibling_trees != expected_siblings {
        return Err(ClosureReceiptError::airlock_mismatch(format!(
            "closure receipt sibling_trees ({}) disagree with registries/airlocks.toml row '{}' ({})",
            receipt.sibling_trees.len(),
            receipt.row,
            expected_siblings.len()
        )));
    }
    Ok(())
}

/// Strictly decode and verify a `FMT-CLOSURE-1` receipt file from disk, enforcing symlink refusal,
/// `FDCARE-REF-529` clean-directory rebuild reproducibility, P-9 commit pin (`513`), optional
/// `expected_output` match (`529`), and optional `registries/airlocks.toml` row cross-check (`514`/`524`).
pub fn verify_closure_receipt_file(
    repo_root: &Path,
    receipt_path: &Path,
    expected_output: Option<Digest32>,
    check_airlock: bool,
    allow_n_minus_1: bool,
) -> Result<ClosureReceiptVerification, ClosureReceiptError> {
    let raw = read_ordinary_toml_file(receipt_path, "closure receipt")?;
    let (receipt, wire_version) = ClosureReceipt::decode_with_compat(&raw, allow_n_minus_1)?;
    let expected_output_verified = if let Some(exp) = expected_output {
        receipt.verify_rebuild_output(exp)?;
        true
    } else {
        false
    };
    let airlock_row_verified = if check_airlock {
        verify_receipt_against_airlock_registry(repo_root, &receipt)?;
        true
    } else {
        false
    };
    Ok(ClosureReceiptVerification {
        path: receipt_path.display().to_string(),
        wire_version,
        row: receipt.row.clone(),
        receipt_digest: receipt.canonical_digest(),
        source_tree: receipt.source_tree,
        output: receipt.output,
        sibling_count: receipt.sibling_trees.len(),
        expected_output_verified,
        airlock_row_verified,
    })
}

// ============================================================================
// Unit Tests (`unit:xtask::stack`, BD-020)
// ============================================================================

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
    fn lock_parses_and_reserializes_byte_identically() {
        let raw = fs::read_to_string(repo_root().join("franken-stack.lock"))
            .expect("read franken-stack.lock");
        let parsed = StackLock::parse(&raw).expect("parse live franken-stack.lock");
        let canonical = parsed.to_canonical_toml();
        let reparsed = StackLock::parse(&canonical).expect("reparse canonical lock");
        assert_eq!(reparsed, parsed);
        assert_eq!(
            reparsed.to_canonical_toml(),
            canonical,
            "FMT-STACK-1 round trip must be byte-identical"
        );
        // Live franken-stack.lock itself matches canonical serialization byte-for-byte.
        assert_eq!(canonical, raw);

        // Verify required M0 rows are present with exact pins.
        for id in [
            "FD-RUST-00",
            "FD-AS-00",
            "FD-FSIM-LIFT",
            "FD-MINE-00",
            "FD-FSQL-00",
        ] {
            assert!(parsed.row(id).is_some(), "missing M0 stack row {id}");
        }
        let as_row = parsed.row("FD-AS-00").expect("FD-AS-00");
        assert_eq!(as_row.checksum.as_deref(), Some(PINNED_ASUPERSYNC_CHECKSUM));
        assert_eq!(as_row.status, RowStatus::Admitted);
    }

    #[test]
    fn five_drift_kinds_each_refuse_513_with_exit_6_and_fix() {
        let root = repo_root();

        // 1. Checksum drift (FD-AS-00)
        let errs = run_planted_stack_drift(&root, "checksum").expect_err("checksum drift");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-513"
                    && e.exit_code == 6
                    && e.fix == "xtask stack drift"
                    && e.row_id.as_deref() == Some("FD-AS-00")
            }),
            "expected 513 on FD-AS-00 checksum drift, got {errs:?}"
        );

        // 2. 40-char git id truncated to 10 chars (P-9, FD-FSIM-LIFT)
        let errs = run_planted_stack_drift(&root, "short-git-id").expect_err("short git id");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-513"
                    && e.exit_code == 6
                    && e.fix == "xtask stack drift"
                    && e.row_id.as_deref() == Some("FD-FSIM-LIFT")
                    && e.detail.contains("P-9")
            }),
            "expected 513 P-9 short git id refusal, got {errs:?}"
        );

        // 3. Toolchain channel drift (FD-RUST-00)
        let errs = run_planted_stack_drift(&root, "toolchain").expect_err("toolchain drift");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-513"
                    && e.exit_code == 6
                    && e.row_id.as_deref() == Some("FD-RUST-00")
            }),
            "expected 513 on FD-RUST-00 toolchain drift, got {errs:?}"
        );

        // 4. Lift blob id drift (FD-FSIM-LIFT)
        let errs = run_planted_stack_drift(&root, "blob-id").expect_err("blob id drift");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-513"
                    && e.exit_code == 6
                    && e.row_id.as_deref() == Some("FD-FSIM-LIFT")
            }),
            "expected 513 on FD-FSIM-LIFT blob drift, got {errs:?}"
        );

        // 5. Binary digest drift (Airlock row)
        let errs = run_planted_stack_drift(&root, "binary-digest").expect_err("binary drift");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-513"
                    && e.exit_code == 6
                    && e.row_id.as_deref() == Some("FD-FA-PLANTED")
            }),
            "expected 513 on FD-FA-PLANTED binary digest drift, got {errs:?}"
        );
    }

    #[test]
    fn short_git_id_is_rejected_and_candidate_vs_admitted_enforced() {
        let short_lock = r#"
[meta]
schema = "fdcare.stack_lock/1"
format = "FMT-STACK-1"
owner = "§29.5"
milestone = "M0"

[[row]]
id = "FD-FSIM-LIFT"
posture = "Lift"
origin = "frankensim"
pin = "09fa00f3ff"
confined_to = "fdcare-core::lift"
admitted = "M0"
status = "candidate"
notes = "Short 10-char git id must be rejected by P-9 even on candidate rows."
"#;
        let err = StackLock::parse(short_lock).expect_err("10-char git id must fail P-9");
        assert_eq!(err.code, "FDCARE-REF-513");
        assert_eq!(err.exit_code, 6);
        assert_eq!(err.row_id.as_deref(), Some("FD-FSIM-LIFT"));

        // Candidate Consume row without checksum is valid; admitted Consume row without checksum fails 513.
        let candidate_ok = r#"
[meta]
schema = "fdcare.stack_lock/1"
format = "FMT-STACK-1"
owner = "§29.5"
milestone = "M0"

[[row]]
id = "FD-FSQL-00"
posture = "Consume"
crate = "fsqlite"
pin = "=0.5.1"
confined_to = "fdcare-ingest"
admitted = "M0"
status = "candidate"
notes = "Candidate row before lock checksum is recorded."
"#;
        let parsed = StackLock::parse(candidate_ok).expect("candidate row without checksum ok");
        assert_eq!(parsed.rows[0].status, RowStatus::Candidate);

        let admitted_no_csum =
            candidate_ok.replace("status = \"candidate\"", "status = \"admitted\"");
        let err = StackLock::parse(&admitted_no_csum)
            .expect_err("admitted Consume row without checksum must refuse 513");
        assert_eq!(err.code, "FDCARE-REF-513");
        assert_eq!(err.exit_code, 6);
    }

    #[test]
    fn cargo_metadata_fixtures_with_0_1_2_asupersync_ids() {
        let lock_raw = fs::read_to_string(repo_root().join("franken-stack.lock"))
            .expect("read franken-stack.lock");
        let lock = StackLock::parse(&lock_raw).expect("parse lock");

        // 0 asupersync ids in main -> 510 RuntimeIdNotUnique (exit 8)
        let meta_zero = r#"{
            "packages": [
                {"name":"fdcare-runtime","version":"0.1.0","id":"path+file:///ws/crates/fdcare-runtime#0.1.0","dependencies":[]}
            ],
            "workspace_members": ["path+file:///ws/crates/fdcare-runtime#0.1.0"],
            "resolve": {"nodes": []}
        }"#;
        let errs0 = check_metadata_json("main", meta_zero, &lock, true)
            .expect_err("0 asupersync ids in main must refuse 510");
        assert!(
            errs0
                .iter()
                .any(|e| e.code == "FDCARE-REF-510" && e.exit_code == 8)
        );

        // 1 asupersync id at pinned 0.7.0 -> Ok
        let meta_one = r#"{
            "packages": [
                {"name":"fdcare-runtime","version":"0.1.0","id":"path+file:///ws/crates/fdcare-runtime#0.1.0",
                 "dependencies":[{"name":"asupersync","kind":null,"uses_default_features":false,"features":["slim-runtime-profile","process"]}]},
                {"name":"asupersync","version":"0.7.0","id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","dependencies":[]}
            ],
            "workspace_members": ["path+file:///ws/crates/fdcare-runtime#0.1.0"],
            "resolve": {"nodes": [
                {"id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","features":["slim-runtime-profile","process"]}
            ]}
        }"#;
        let ok1 = check_metadata_json("main", meta_one, &lock, true)
            .expect("1 pinned asupersync id must pass");
        assert_eq!(ok1.asupersync_ids.len(), 1);

        // 2 asupersync ids (0.7.0 + 0.6.2) -> 510 RuntimeIdNotUnique (exit 8)
        let meta_two = r#"{
            "packages": [
                {"name":"fdcare-runtime","version":"0.1.0","id":"path+file:///ws/crates/fdcare-runtime#0.1.0",
                 "dependencies":[{"name":"asupersync","kind":null,"uses_default_features":false,"features":["slim-runtime-profile","process"]}]},
                {"name":"asupersync","version":"0.7.0","id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","dependencies":[]},
                {"name":"asupersync","version":"0.6.2","id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.6.2","dependencies":[]}
            ],
            "workspace_members": ["path+file:///ws/crates/fdcare-runtime#0.1.0"],
            "resolve": {"nodes": []}
        }"#;
        let errs2 = check_metadata_json("main", meta_two, &lock, true)
            .expect_err("2 asupersync ids in main must refuse 510");
        assert!(
            errs2
                .iter()
                .any(|e| e.code == "FDCARE-REF-510" && e.exit_code == 8)
        );

        // Wrong Cargo.lock checksum for asupersync 0.7.0 -> 510 RuntimeIdNotUnique (exit 8)
        let tmp = TempStackWorkspace::clone_from(&repo_root(), "bad-as-checksum-510");
        let lock_path = tmp.path().join("Cargo.lock");
        let raw_lock = fs::read_to_string(&lock_path).expect("read cloned Cargo.lock");
        let bad_lock = raw_lock.replacen(
            PINNED_ASUPERSYNC_CHECKSUM,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            1,
        );
        fs::write(&lock_path, bad_lock).expect("write mutated Cargo.lock");
        let errs_csum = check_cargo_lock_closure("main", &lock_path, &lock, true)
            .expect_err("mismatched asupersync checksum in Cargo.lock must refuse 510");
        assert!(
            errs_csum
                .iter()
                .any(|e| e.code == "FDCARE-REF-510" && e.exit_code == 8),
            "expected 510 RuntimeIdNotUnique on checksum mismatch, got {errs_csum:?}"
        );
    }

    #[test]
    fn banned_crate_forbidden_dev_feature_and_all_features_ci_refuse_512() {
        let root = repo_root();
        let lock_raw =
            fs::read_to_string(root.join("franken-stack.lock")).expect("read stack lock");
        let lock = StackLock::parse(&lock_raw).expect("parse lock");

        // 1. Banned crate `tokio` in main metadata -> 512
        let meta_banned = r#"{
            "packages": [
                {"name":"fdcare-world","version":"0.1.0","id":"path+file:///ws/crates/fdcare-world#0.1.0",
                 "dependencies":[{"name":"tokio","kind":null,"uses_default_features":true,"features":[]}]},
                {"name":"asupersync","version":"0.7.0","id":"registry+https://github.com/rust-lang/crates.io-index#asupersync@0.7.0","dependencies":[]}
            ],
            "workspace_members": ["path+file:///ws/crates/fdcare-world#0.1.0"],
            "resolve": {"nodes": []}
        }"#;
        let errs = check_metadata_json("main", meta_banned, &lock, true)
            .expect_err("banned crate tokio must refuse 512");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-512" && e.exit_code == 8)
        );

        // 2. Forbidden feature (`test-internals`) in `[dev-dependencies]` of `fdcare-runtime` -> 512
        let tmp_dev = TempStackWorkspace::clone_from(&root, "forb-dev-feat");
        let rt_toml = tmp_dev.path().join("crates/fdcare-runtime/Cargo.toml");
        let mut content = fs::read_to_string(&rt_toml).expect("read runtime Cargo.toml");
        content.push_str(
            "\n[dev-dependencies]\nasupersync = { version = \"=0.7.0\", default-features = false, features = [\"test-internals\"] }\n",
        );
        fs::write(&rt_toml, content).expect("write mutated runtime Cargo.toml");
        let dev_errs = check_manifests_and_ci(tmp_dev.path(), &lock)
            .expect_err("forbidden feature in dev-dependencies must refuse 512");
        assert!(
            dev_errs.iter().any(|e| {
                e.code == "FDCARE-REF-512"
                    && e.exit_code == 8
                    && e.detail.contains("test-internals")
            }),
            "expected 512 for dev-dependencies test-internals, got {dev_errs:?}"
        );

        // 3. `--all-features` in a CI script -> 512
        let ci_err = check_ci_script_for_all_features(
            ".github/workflows/ci.yml",
            "jobs:\n  test:\n    steps:\n      - run: cargo test --all-features\n",
        )
        .expect_err("--all-features in CI script must refuse 512");
        assert_eq!(ci_err.code, "FDCARE-REF-512");
        assert_eq!(ci_err.exit_code, 8);
    }

    #[test]
    fn stray_cx_and_foreign_cx_refuse_511_with_take_kernelctl_fix() {
        let root = repo_root();
        let errs = run_planted_stray_cx(&root).expect_err("stray Cx must refuse 511");
        assert!(
            errs.iter().any(|e| {
                e.code == "FDCARE-REF-511"
                    && e.exit_code == 8
                    && e.fix == "take KernelCtl"
                    && e.detail.contains("fdcare-world")
            }),
            "expected 511 CxOutsideRuntime, got {errs:?}"
        );

        // Foreign `franken_kernel::Cx` even inside `fdcare-runtime` must refuse 511 (INV-CX-4).
        let tmp = TempStackWorkspace::clone_from(&root, "foreign-cx");
        let rt_lib = tmp.path().join("crates/fdcare-runtime/src/lib.rs");
        let mut src = fs::read_to_string(&rt_lib).expect("read runtime lib.rs");
        src.push_str("\nfn bad_foreign(_cx: franken_kernel::Cx) {}\n");
        fs::write(&rt_lib, src).expect("write foreign Cx");
        let errs = check_cx_strict(tmp.path()).expect_err("franken_kernel::Cx must refuse 511");
        assert!(
            errs.iter()
                .any(|e| e.code == "FDCARE-REF-511" && e.detail.contains("franken_kernel::Cx")),
            "expected 511 for franken_kernel::Cx, got {errs:?}"
        );
    }

    #[test]
    fn pin_bump_dry_run_passes_at_8_crates_and_fails_at_9() {
        let lock_raw = fs::read_to_string(repo_root().join("franken-stack.lock"))
            .expect("read franken-stack.lock");
        let lock = StackLock::parse(&lock_raw).expect("parse lock");

        // Boundary pass: exactly 8 touched crates passes GATE-PIN-BUMP.
        let mut plan_8 = PinBumpDryRunPlan::m0_asupersync_rehearsal();
        plan_8.touched_crates = (1..=8).map(|i| format!("fdcare-crate-{i}")).collect();
        let rep_8 = execute_pin_bump_dry_run(&lock, &plan_8)
            .expect("GATE-PIN-BUMP dry run must pass at 8 crates");
        assert_eq!(rep_8.touched_crates, 8);
        assert_ne!(rep_8.original_lock_digest, rep_8.bumped_lock_digest);

        // Boundary fail: 9 touched crates fails GATE-PIN-BUMP.
        let mut plan_9 = plan_8;
        plan_9.touched_crates.push("fdcare-crate-9".to_owned());
        let errs_9 = execute_pin_bump_dry_run(&lock, &plan_9)
            .expect_err("GATE-PIN-BUMP dry run must fail at 9 crates");
        assert!(
            errs_9
                .iter()
                .any(|e| e.code == "FDCARE-REF-513" && e.detail.contains("9 touched crates")),
            "expected budget failure at 9 crates, got {errs_9:?}"
        );

        // Uncoupled bump (Cargo.lock lags behind stack lock) fails 513.
        let mut uncoupled = PinBumpDryRunPlan::m0_asupersync_rehearsal();
        uncoupled.coupled_cargo_lock_updated = false;
        let errs_uncoupled = execute_pin_bump_dry_run(&lock, &uncoupled)
            .expect_err("uncoupled bump must refuse 513");
        assert!(errs_uncoupled.iter().any(|e| e.code == "FDCARE-REF-513"));
    }

    #[test]
    fn live_repo_passes_stack_drift_check_cx_and_check_closure() {
        let root = repo_root();
        let drift = check_stack_drift(&root).expect("live repo must pass stack drift");
        assert!(drift.admitted_rows >= 3);
        let cx = check_cx_strict(&root).expect("live repo must pass check-cx");
        assert_eq!(cx.stray_cx_count, 0);
        let closure = check_closure(&root, false).expect("live repo must pass check-closure");
        assert_eq!(closure.main_asupersync_ids, 1);
        assert_eq!(closure.banned_crates, 0);
        assert_eq!(closure.stray_cx, 0);
        assert_eq!(closure.ingest_closure_digest.len(), 64);
    }

    #[test]
    fn closure_receipt_fmt_closure_1_round_trips_and_enforces_529_and_p9() {
        let out = Digest32::blake3(b"fdcare:closure:test:output");
        let receipt = ClosureReceipt {
            row: "airlock-fdcare-ingest".to_owned(),
            source_tree: Digest32::blake3(b"fdcare:closure:test:source"),
            dependency_closure: Digest32::blake3(b"fdcare:closure:test:deps"),
            command_env: Digest32::blake3(b"fdcare:closure:test:env"),
            output: out,
            sibling_trees: vec![SiblingTreeDigest {
                name: "crates/fdcare-core".to_owned(),
                blake3: Digest32::blake3(b"fdcare:closure:test:core"),
            }],
            retrieval: RetrievalReceipt {
                origin: "https://github.com/Dicklesworthstone/franken_deathcare.git".to_owned(),
                commit: "b6672c860c7988b465b743a13747d68bbe96f0c5".to_owned(),
                retrieved_by: "operator-build-check".to_owned(),
                retrieved_at: "2026-12-03T23:54:04Z".to_owned(),
                remote_fetchable: true,
                archive_blake3: Digest32::blake3(b"fdcare:closure:test:archive"),
            },
            rebuilt_on: RebuildAttestation {
                host: "vmi1152480".to_owned(),
                os_arch: "x86_64-unknown-linux-gnu".to_owned(),
                rebuilt_at: "2026-12-03T23:55:00Z".to_owned(),
                clean_dir: true,
                output_blake3: out,
            },
        };
        let toml = receipt.to_canonical_toml();
        let decoded = ClosureReceipt::decode_canonical(&toml).expect("round-trip FMT-CLOSURE-1");
        assert_eq!(decoded, receipt);
        assert_eq!(decoded.canonical_digest(), receipt.canonical_digest());

        // N-1 header accepted only when allow_n_minus_1 = true.
        let v0 = receipt.to_v0_toml_for_compat_test();
        assert!(ClosureReceipt::decode_canonical(&v0).is_err());
        let (d0, ver) = ClosureReceipt::decode_with_compat(&v0, true).expect("N-1 decode");
        assert_eq!(ver, ClosureWireVersion::V0);
        assert_eq!(d0, receipt);

        // Rebuild output mismatch refuses FDCARE-REF-529 (exit 8, fix "archive the gap").
        let mismatch = receipt
            .verify_rebuild_output(Digest32::blake3(b"different-binary"))
            .expect_err("mismatch must refuse 529");
        assert_eq!(mismatch.code, "FDCARE-REF-529");
        assert_eq!(mismatch.exit_code, 8);
        assert_eq!(mismatch.fix, "archive the gap");

        // Dirty rebuild (clean_dir = false) refuses FDCARE-REF-529.
        let dirty = toml.replace("clean_dir = true", "clean_dir = false");
        let dirty_err = ClosureReceipt::decode_canonical(&dirty).expect_err("dirty must refuse 529");
        assert_eq!(dirty_err.code, "FDCARE-REF-529");

        // Short git commit (P-9 violation) refuses FDCARE-REF-513.
        let short_sha = toml.replace(
            "b6672c860c7988b465b743a13747d68bbe96f0c5",
            "b6672c8",
        );
        let p9_err = ClosureReceipt::decode_canonical(&short_sha).expect_err("short sha -> 513");
        assert_eq!(p9_err.code, "FDCARE-REF-513");
        assert_eq!(p9_err.exit_code, 6);
    }

    #[test]
    fn check_closure_verify_receipt_cli_validates_airlock_and_refuses_defects_and_unknown_flags() {
        let root = repo_root();
        struct CleanDir(PathBuf);
        impl Drop for CleanDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let guard = CleanDir(std::env::temp_dir().join(format!(
            "fdcare-closure-receipt-unit-{}",
            std::process::id()
        )));
        let scratch = &guard.0;
        let _ = fs::remove_dir_all(scratch);
        fs::create_dir_all(scratch).expect("mkdir scratch");

        // Parse live registries/airlocks.toml so this test stays synchronized with admitted digests.
        let airlocks_raw =
            fs::read_to_string(root.join("registries/airlocks.toml")).expect("read airlocks.toml");
        let doc = fdcare_core::registry::parse_toml(&airlocks_raw).expect("parse airlocks.toml");
        let row = doc
            .root
            .get("airlock")
            .and_then(fdcare_core::registry::TomlValue::as_array)
            .and_then(|a| a.first())
            .and_then(fdcare_core::registry::TomlValue::as_table)
            .expect("first [[airlock]] row");
        let closure_hex = row
            .get("closure")
            .and_then(fdcare_core::registry::TomlValue::as_str)
            .expect("closure");
        let binary_hex = row
            .get("binary")
            .and_then(fdcare_core::registry::TomlValue::as_str)
            .expect("binary");
        let sib = row
            .get("sibling_trees")
            .and_then(fdcare_core::registry::TomlValue::as_array)
            .and_then(|a| a.first())
            .and_then(fdcare_core::registry::TomlValue::as_table)
            .expect("first sibling");
        let sib_path = sib
            .get("path")
            .and_then(fdcare_core::registry::TomlValue::as_str)
            .expect("sib path");
        let sib_digest = sib
            .get("digest")
            .and_then(fdcare_core::registry::TomlValue::as_str)
            .expect("sib digest");

        let binary = Digest32::from_hex(binary_hex).expect("binary digest");
        let receipt = ClosureReceipt {
            row: "airlock-fdcare-ingest".to_owned(),
            source_tree: Digest32::from_hex(closure_hex).expect("closure digest"),
            dependency_closure: Digest32::blake3(b"fdcare:test:deps"),
            command_env: Digest32::blake3(b"fdcare:test:env"),
            output: binary,
            sibling_trees: vec![SiblingTreeDigest {
                name: sib_path.to_owned(),
                blake3: Digest32::from_hex(sib_digest).expect("sib digest32"),
            }],
            retrieval: RetrievalReceipt {
                origin: "https://github.com/Dicklesworthstone/franken_deathcare.git".to_owned(),
                commit: "b6672c860c7988b465b743a13747d68bbe96f0c5".to_owned(),
                retrieved_by: "unit-test-verifier".to_owned(),
                retrieved_at: "2026-12-03T23:54:04Z".to_owned(),
                remote_fetchable: true,
                archive_blake3: Digest32::blake3(b"fdcare:test:archive"),
            },
            rebuilt_on: RebuildAttestation {
                host: "vmi1152480".to_owned(),
                os_arch: "x86_64-unknown-linux-gnu".to_owned(),
                rebuilt_at: "2026-12-03T23:55:00Z".to_owned(),
                clean_dir: true,
                output_blake3: binary,
            },
        };
        let valid_path = scratch.join("valid.closure.toml");
        fs::write(&valid_path, receipt.to_canonical_toml()).expect("write valid");

        // 1. Valid receipt + --expected-output + --check-airlock + --json passes exit 0.
        let (code, stdout, stderr) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                valid_path.to_string_lossy().into_owned(),
                "--expected-output".to_owned(),
                binary_hex.to_owned(),
                "--check-airlock".to_owned(),
                "--json".to_owned(),
            ],
            &root,
        );
        assert_eq!(code, 0, "stdout={stdout} stderr={stderr}");
        assert!(stdout.contains("\"ok\":true"), "{stdout}");
        assert!(stdout.contains("\"airlock_row_verified\":true"), "{stdout}");
        assert!(stdout.contains("\"expected_output_verified\":true"), "{stdout}");

        // 2. --expected-output mismatch refuses FDCARE-REF-529 (exit 8, fix "archive the gap").
        let wrong_out = Digest32::blake3(b"different-rebuild").to_hex();
        let (c_529, out_529, err_529) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                valid_path.to_string_lossy().into_owned(),
                "--expected-output".to_owned(),
                wrong_out,
                "--json".to_owned(),
            ],
            &root,
        );
        assert_eq!(c_529, 8);
        assert!(out_529.contains("FDCARE-REF-529"), "{out_529}");
        assert!(err_529.contains("archive the gap"), "{err_529}");

        // 3. Tampered source_tree vs airlocks.toml refuses FDCARE-REF-514 (exit 8).
        let mut bad_src = receipt.clone();
        bad_src.source_tree = Digest32::blake3(b"drifted-closure-tree");
        let bad_src_path = scratch.join("bad_src.closure.toml");
        fs::write(&bad_src_path, bad_src.to_canonical_toml()).expect("write bad src");
        let (c_514, out_514, _) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                bad_src_path.to_string_lossy().into_owned(),
                "--check-airlock".to_owned(),
                "--json".to_owned(),
            ],
            &root,
        );
        assert_eq!(c_514, 8);
        assert!(out_514.contains("FDCARE-REF-514"), "{out_514}");

        // 4. N-1 receipt refused without --allow-n-minus-1, accepted with it.
        let v0_path = scratch.join("v0.closure.toml");
        fs::write(&v0_path, receipt.to_v0_toml_for_compat_test()).expect("write v0");
        let (c_v0_deny, _, _) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                v0_path.to_string_lossy().into_owned(),
            ],
            &root,
        );
        assert_eq!(c_v0_deny, 8);
        let (c_v0_ok, out_v0_ok, _) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                v0_path.to_string_lossy().into_owned(),
                "--allow-n-minus-1".to_owned(),
                "--json".to_owned(),
            ],
            &root,
        );
        assert_eq!(c_v0_ok, 0);
        assert!(out_v0_ok.contains("\"wire_version\":\"v0\""), "{out_v0_ok}");

        // 5. Symlinked receipt file refused (526, exit 8).
        #[cfg(unix)]
        {
            let link_path = scratch.join("link.closure.toml");
            std::os::unix::fs::symlink(&valid_path, &link_path).expect("symlink");
            let (c_sym, _, err_sym) = execute_check_closure_subcommand(
                &[
                    "--verify-receipt".to_owned(),
                    link_path.to_string_lossy().into_owned(),
                ],
                &root,
            );
            assert_eq!(c_sym, 8);
            assert!(err_sym.contains("no symlinks"), "{err_sym}");
        }

        // 6. Unknown, duplicate, & conflicting flags refuse with exit 2.
        let (c_unk, _, _) =
            execute_check_closure_subcommand(&["--bogus-flag".to_owned()], &root);
        assert_eq!(c_unk, 2);
        let (c_dup, _, _) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                valid_path.to_string_lossy().into_owned(),
                "--verify-receipt".to_owned(),
                valid_path.to_string_lossy().into_owned(),
            ],
            &root,
        );
        assert_eq!(c_dup, 2);
        let (c_swallow, _, _) = execute_check_closure_subcommand(
            &["--verify-receipt".to_owned(), "--json".to_owned()],
            &root,
        );
        assert_eq!(c_swallow, 2);
        let (c_cx_unk, _, _) =
            execute_check_cx_subcommand(&["--bogus-flag".to_owned()], &root);
        assert_eq!(c_cx_unk, 2);
        let (c_cx_dup, _, _) = execute_check_cx_subcommand(
            &[
                "--planted".to_owned(),
                "stray-cx".to_owned(),
                "--planted".to_owned(),
                "stray-cx".to_owned(),
            ],
            &root,
        );
        assert_eq!(c_cx_dup, 2);
        let (c_help, out_help, _) =
            execute_check_closure_subcommand(&["--help".to_owned()], &root);
        assert_eq!(c_help, 0);
        assert!(out_help.contains("--verify-receipt"), "{out_help}");

        // 7. Ancestor directory symlink must be refused (526, exit 8).
        #[cfg(unix)]
        {
            let real_sub = scratch.join("real-sub");
            fs::create_dir_all(&real_sub).expect("mkdir real-sub");
            let inner = real_sub.join("receipt.closure.toml");
            fs::write(&inner, receipt.to_canonical_toml()).expect("write inner");
            let link_sub = scratch.join("link-sub");
            std::os::unix::fs::symlink(&real_sub, &link_sub).expect("symlink dir");
            let via_link = link_sub.join("receipt.closure.toml");
            let (c_dir_sym, _, err_dir_sym) = execute_check_closure_subcommand(
                &[
                    "--verify-receipt".to_owned(),
                    via_link.to_string_lossy().into_owned(),
                ],
                &root,
            );
            assert_eq!(c_dir_sym, 8);
            assert!(err_dir_sym.contains("symlink"), "{err_dir_sym}");
        }

        // 8. Inactive (status = "proposed") airlock row refuses 524; duplicate row id refuses 526.
        let orig_meta_digest = doc
            .root
            .get("meta")
            .and_then(fdcare_core::registry::TomlValue::as_table)
            .and_then(|m| m.get("digest"))
            .and_then(fdcare_core::registry::TomlValue::as_str)
            .expect("meta digest")
            .to_owned();
        let stamp_airlocks = |body: &str| -> String {
            let zero = "0".repeat(64);
            let tmp = body.replacen(
                &format!("digest = \"{orig_meta_digest}\""),
                &format!("digest = \"{zero}\""),
                1,
            );
            let parsed = fdcare_core::registry::parse_toml(&tmp).expect("parse synthetic airlocks");
            let d = fdcare_core::registry::canonical_digest(&parsed).to_hex();
            tmp.replacen(&format!("digest = \"{zero}\""), &format!("digest = \"{d}\""), 1)
        };
        let fake_root = scratch.join("fake-repo");
        fs::create_dir_all(fake_root.join("registries")).expect("mkdir fake registries");

        let proposed_toml =
            stamp_airlocks(&airlocks_raw.replacen("status = \"active\"", "status = \"proposed\"", 1));
        fs::write(fake_root.join("registries/airlocks.toml"), &proposed_toml)
            .expect("write proposed airlocks");
        let (c_prop, out_prop, err_prop) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                valid_path.to_string_lossy().into_owned(),
                "--check-airlock".to_owned(),
                "--json".to_owned(),
            ],
            &fake_root,
        );
        assert_eq!(c_prop, 8);
        assert!(out_prop.contains("FDCARE-REF-524"), "{out_prop}");
        assert!(err_prop.contains("status 'proposed'"), "{err_prop}");

        let (_, row_tail) = airlocks_raw.split_once("[[airlock]]").expect("row tail");
        let dup_toml = stamp_airlocks(&format!("{airlocks_raw}\n[[airlock]]{row_tail}"));
        fs::write(fake_root.join("registries/airlocks.toml"), &dup_toml)
            .expect("write dup airlocks");
        let (c_duprow, out_duprow, err_duprow) = execute_check_closure_subcommand(
            &[
                "--verify-receipt".to_owned(),
                valid_path.to_string_lossy().into_owned(),
                "--check-airlock".to_owned(),
                "--json".to_owned(),
            ],
            &fake_root,
        );
        assert_eq!(c_duprow, 8);
        assert!(out_duprow.contains("FDCARE-REF-526"), "{out_duprow}");
        assert!(err_duprow.contains("duplicate"), "{err_duprow}");
    }
}
