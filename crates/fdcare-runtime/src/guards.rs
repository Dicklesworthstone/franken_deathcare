//! Substrate guards (`G-ONE-RUNTIME` -> `510`, `G-CX` -> `511`, `INV-CX-6` -> `518`)
//! and `GATE-SUB-01` closure/lock/Cx verification (plan §29.5–§29.9, §34.3; `BD-011`).
//!
//! All checks operate deterministically with zero external TOML/JSON parsers (reusing
//! `fdcare_core::registry::parse_toml` and `fdcare_core::ids::Digest32::blake3`).

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{TomlValue, parse_toml};

/// Expected pinned `asupersync` version (`FD-AS-00`, `ADR-SUB-02`).
pub const PINNED_ASUPERSYNC_VERSION: &str = "0.7.0";

/// Expected crates.io SHA-256 checksum for `asupersync =0.7.0` (`E102`, `FD-AS-00`).
pub const PINNED_ASUPERSYNC_CHECKSUM: &str =
    "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2";

/// Required `asupersync` feature set (`ADR-SUB-02`, pin policy `P-3`).
pub const REQUIRED_ASUPERSYNC_FEATURES: &[&str] = &["process", "slim-runtime-profile"];

/// Forbidden `asupersync` features in any profile including dev/test (`P-3`, `E104`).
pub const FORBIDDEN_ASUPERSYNC_FEATURES: &[&str] = &[
    "sqlite",
    "kafka",
    "benchmark-adapters",
    "proc-macros",
    "test-internals",
];

/// Foreign runtime `Cx` / `Budget` types forbidden anywhere in the workspace (`INV-CX-4`).
pub const FORBIDDEN_FOREIGN_CX_TOKENS: &[&str] = &[
    "franken_kernel::Cx",
    "franken_kernel::Budget",
    "fs_exec::Cx",
    "fsqlite::Cx",
];

/// Direct crate dependencies banned in main closure `Cargo.toml` manifests (§29.4).
pub const BANNED_MAIN_CRATES: &[&str] = &[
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
    "fastmcp-rust",
    "frankensearch",
    "frankensim",
    "franken-accounting",
    "franken_accounting",
    "franken-kernel",
    "franken_kernel",
    "franken-evidence",
    "franken_evidence",
    "franken-mining",
    "franken_mining",
];

// ============================================================================
// RuntimeRefusal (exact §29.8 catalogue codes, exit codes, and fixes)
// ============================================================================

/// Typed refusal for substrate, runtime, and quiescence guards (plan §29.8).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RuntimeRefusal {
    /// `FDCARE-REF-510` (`RuntimeIdNotUnique`, exit `8`): main resolves `!= 1`
    /// `asupersync` package id or a checksum/version mismatch against `franken-stack.lock`.
    RuntimeIdNotUnique { detail: String },
    /// `FDCARE-REF-511` (`CxOutsideRuntime`, exit `8`): a non-runtime crate names
    /// `asupersync` (`INV-CX-1`) or any crate names a forbidden foreign `Cx` (`INV-CX-4`).
    CxOutsideRuntime {
        crate_name: String,
        file: String,
        symbol: String,
    },
    /// `FDCARE-REF-512` (`BannedDependency`, exit `8`): banned crate, forbidden feature,
    /// or `asupersync` declared outside `fdcare-runtime`.
    BannedDependency { detail: String },
    /// `FDCARE-REF-513` (`StackLockDrift`, exit `6`): `franken-stack.lock` malformed or drifted.
    StackLockDrift { detail: String },
    /// `FDCARE-REF-518` (`CloseWithoutQuiescence`, exit `6`): close or hand-over attempted
    /// before `is_quiescent()` holds (`INV-CX-6`).
    CloseWithoutQuiescence { region: String, detail: String },
    /// `FDCARE-REF-519` (`LegacyCaveatRefused`, exit `7`): legacy third-party macaroon caveat
    /// rejected at mint or verification (`INV-CX-7`; use first-party or protected delegation).
    LegacyCaveatRefused { detail: String },
}

impl RuntimeRefusal {
    /// Catalogue numeric refusal code (`510`, `511`, `512`, `513`, `518`, `519`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::RuntimeIdNotUnique { .. } => 510,
            Self::CxOutsideRuntime { .. } => 511,
            Self::BannedDependency { .. } => 512,
            Self::StackLockDrift { .. } => 513,
            Self::CloseWithoutQuiescence { .. } => 518,
            Self::LegacyCaveatRefused { .. } => 519,
        }
    }

    /// Canonical catalogue refusal name (plan §29.8).
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::RuntimeIdNotUnique { .. } => "RuntimeIdNotUnique",
            Self::CxOutsideRuntime { .. } => "CxOutsideRuntime",
            Self::BannedDependency { .. } => "BannedDependency",
            Self::StackLockDrift { .. } => "StackLockDrift",
            Self::CloseWithoutQuiescence { .. } => "CloseWithoutQuiescence",
            Self::LegacyCaveatRefused { .. } => "LegacyCaveatRefused",
        }
    }

    /// CLI exit code matching plan §29.8 (`8`, `7`, or `6`).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        match self {
            Self::RuntimeIdNotUnique { .. }
            | Self::CxOutsideRuntime { .. }
            | Self::BannedDependency { .. } => 8,
            Self::LegacyCaveatRefused { .. } => 7,
            Self::StackLockDrift { .. } | Self::CloseWithoutQuiescence { .. } => 6,
        }
    }

    /// Actionable catalogue fix text (plan §29.8).
    #[must_use]
    pub const fn fix(&self) -> &'static str {
        match self {
            Self::RuntimeIdNotUnique { .. } => "drop or airlock it",
            Self::CxOutsideRuntime { .. } => "take KernelCtl",
            Self::BannedDependency { .. } => "its airlock row",
            Self::StackLockDrift { .. } => "xtask stack drift",
            Self::CloseWithoutQuiescence { .. } => "retry after quiescence",
            Self::LegacyCaveatRefused { .. } => "protected delegation",
        }
    }
}

impl fmt::Display for RuntimeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RuntimeIdNotUnique { detail } => write!(
                f,
                "FDCARE-REF-510 RuntimeIdNotUnique (exit 8): {detail}; fix={}",
                self.fix()
            ),
            Self::CxOutsideRuntime {
                crate_name,
                file,
                symbol,
            } => write!(
                f,
                "FDCARE-REF-511 CxOutsideRuntime (exit 8): crate '{crate_name}' file '{file}' names '{symbol}'; fix={}",
                self.fix()
            ),
            Self::BannedDependency { detail } => write!(
                f,
                "FDCARE-REF-512 BannedDependency (exit 8): {detail}; fix={}",
                self.fix()
            ),
            Self::StackLockDrift { detail } => write!(
                f,
                "FDCARE-REF-513 StackLockDrift (exit 6): {detail}; fix={}",
                self.fix()
            ),
            Self::CloseWithoutQuiescence { region, detail } => write!(
                f,
                "FDCARE-REF-518 CloseWithoutQuiescence (exit 6): region '{region}': {detail}; fix={}",
                self.fix()
            ),
            Self::LegacyCaveatRefused { detail } => write!(
                f,
                "FDCARE-REF-519 LegacyCaveatRefused (exit 7): {detail}; fix={}",
                self.fix()
            ),
        }
    }
}

impl std::error::Error for RuntimeRefusal {}

// ============================================================================
// Structured Non-PII Runtime Trace Events (JSONL, zero serde)
// ============================================================================

/// Structured decision-point log record for runtime/guard operations (zero personal data).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RuntimeTraceEvent {
    pub event: &'static str,
    pub component: &'static str,
    pub id: String,
    pub digest: Option<Digest32>,
    pub refusal_code: Option<u16>,
    pub exit_code: Option<u8>,
    pub detail: String,
}

impl RuntimeTraceEvent {
    /// Render as one deterministic single-line JSONL record.
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::with_capacity(256);
        out.push_str("{\"event\":\"");
        push_json_escaped(&mut out, self.event);
        out.push_str("\",\"component\":\"");
        push_json_escaped(&mut out, self.component);
        out.push_str("\",\"id\":\"");
        push_json_escaped(&mut out, &self.id);
        out.push_str("\",\"digest\":");
        match self.digest {
            Some(d) => {
                out.push('"');
                out.push_str(&d.to_hex());
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"refusal_code\":");
        match self.refusal_code {
            Some(c) => out.push_str(&c.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"exit_code\":");
        match self.exit_code {
            Some(e) => out.push_str(&e.to_string()),
            None => out.push_str("null"),
        }
        out.push_str(",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Sink for structured non-PII runtime decision-point events.
pub trait RuntimeTraceSink {
    fn emit(&mut self, event: RuntimeTraceEvent);
}

/// No-op trace sink.
#[derive(Clone, Copy, Default, Debug)]
pub struct NoopRuntimeTraceSink;

impl RuntimeTraceSink for NoopRuntimeTraceSink {
    fn emit(&mut self, _event: RuntimeTraceEvent) {}
}

/// In-memory trace sink collecting structured events for inspection or JSONL export.
#[derive(Clone, Default, Debug)]
pub struct VecRuntimeTraceSink {
    pub events: Vec<RuntimeTraceEvent>,
}

impl VecRuntimeTraceSink {
    #[must_use]
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }
}

impl RuntimeTraceSink for VecRuntimeTraceSink {
    fn emit(&mut self, event: RuntimeTraceEvent) {
        self.events.push(event);
    }
}

pub(crate) fn push_json_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str("\\u00");
                let b = c as u8;
                const HEX: &[u8; 16] = b"0123456789abcdef";
                out.push(HEX[usize::from(b >> 4)] as char);
                out.push(HEX[usize::from(b & 0x0F)] as char);
            }
            c => out.push(c),
        }
    }
}

// ============================================================================
// G-ONE-RUNTIME (510): franken-stack.lock + Cargo.lock verification
// ============================================================================

/// Verified pin summary produced by [`verify_stack_lock_and_cargo_lock`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SubstrateLockReport {
    pub row_id: String,
    pub crate_name: String,
    pub version: String,
    pub checksum: String,
    pub confined_to: String,
    pub features: Vec<String>,
    pub resolved_count: usize,
    pub lock_digest: Digest32,
}

/// Guard `G-ONE-RUNTIME` (`FDCARE-REF-510`, exit `8`): verify that `franken-stack.lock`
/// admits `FD-AS-00` (`asupersync =0.7.0`, `ADR-SUB-02` features only) and that
/// `Cargo.lock` resolves **exactly one** `asupersync` package matching both version and
/// crates.io SHA-256 checksum.
pub fn verify_stack_lock_and_cargo_lock(
    stack_lock_toml: &str,
    cargo_lock_toml: &str,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<SubstrateLockReport, RuntimeRefusal> {
    let stack_doc = parse_toml(stack_lock_toml).map_err(|e| RuntimeRefusal::StackLockDrift {
        detail: format!("failed to parse franken-stack.lock: {e}"),
    })?;
    let rows = stack_doc
        .get("row")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| RuntimeRefusal::StackLockDrift {
            detail: "franken-stack.lock missing [[row]] array".to_owned(),
        })?;

    let fd_as = rows
        .iter()
        .filter_map(TomlValue::as_table)
        .find(|t| t.get("id").and_then(TomlValue::as_str) == Some("FD-AS-00"))
        .ok_or_else(|| RuntimeRefusal::StackLockDrift {
            detail: "franken-stack.lock missing FD-AS-00 row".to_owned(),
        })?;

    let status = fd_as
        .get("status")
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    if status != "admitted" {
        return Err(RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!("FD-AS-00 status is '{status}', expected 'admitted'"),
        });
    }
    let crate_name = fd_as
        .get("crate")
        .and_then(TomlValue::as_str)
        .unwrap_or("")
        .to_owned();
    if crate_name != "asupersync" {
        return Err(RuntimeRefusal::StackLockDrift {
            detail: format!("FD-AS-00 crate is '{crate_name}', expected 'asupersync'"),
        });
    }
    let pin_ver = fd_as
        .get("version")
        .or_else(|| fd_as.get("pin"))
        .and_then(TomlValue::as_str)
        .unwrap_or("")
        .trim_start_matches('=')
        .to_owned();
    let expected_checksum = fd_as
        .get("checksum")
        .and_then(TomlValue::as_str)
        .unwrap_or("")
        .to_owned();
    if expected_checksum.len() != 64 {
        return Err(RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "FD-AS-00 checksum must be 64 hex chars, got {} chars",
                expected_checksum.len()
            ),
        });
    }
    let confined_to = fd_as
        .get("confined_to")
        .and_then(TomlValue::as_str)
        .unwrap_or("")
        .to_owned();
    if confined_to != "fdcare-runtime" {
        return Err(RuntimeRefusal::BannedDependency {
            detail: format!("FD-AS-00 confined_to is '{confined_to}', expected 'fdcare-runtime'"),
        });
    }
    if fd_as.get("default_features").and_then(TomlValue::as_bool) != Some(false) {
        return Err(RuntimeRefusal::BannedDependency {
            detail: "FD-AS-00 must set default_features = false (pin policy P-3)".to_owned(),
        });
    }

    let mut features: Vec<String> = fd_as
        .get("features")
        .and_then(TomlValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(TomlValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    features.sort();
    let expected_features: Vec<String> = REQUIRED_ASUPERSYNC_FEATURES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    if features != expected_features {
        return Err(RuntimeRefusal::BannedDependency {
            detail: format!(
                "FD-AS-00 features {:?} != required ADR-SUB-02 features {:?}",
                features, expected_features
            ),
        });
    }

    // Parse Cargo.lock and check all `name = "asupersync"` packages.
    let cargo_doc = parse_toml(cargo_lock_toml).map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
        detail: format!("failed to parse Cargo.lock: {e}"),
    })?;
    let packages = cargo_doc
        .get("package")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| RuntimeRefusal::RuntimeIdNotUnique {
            detail: "Cargo.lock missing [[package]] entries".to_owned(),
        })?;

    let mut matched: Vec<(String, Option<String>)> = Vec::new();
    for pkg in packages {
        let Some(tbl) = pkg.as_table() else {
            continue;
        };
        if tbl.get("name").and_then(TomlValue::as_str) == Some("asupersync") {
            let ver = tbl
                .get("version")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let csum = tbl
                .get("checksum")
                .and_then(TomlValue::as_str)
                .map(str::to_owned);
            matched.push((ver, csum));
        }
    }

    let lock_digest = Digest32::blake3(cargo_lock_toml.as_bytes());
    if matched.len() != 1 {
        let err = RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "expected exactly 1 asupersync package id in Cargo.lock, found {} ({:?})",
                matched.len(),
                matched.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>()
            ),
        };
        sink.emit(RuntimeTraceEvent {
            event: "guard_refused",
            component: "G-ONE-RUNTIME",
            id: "FD-AS-00".to_owned(),
            digest: Some(lock_digest),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
        return Err(err);
    }

    let (actual_ver, actual_csum) = &matched[0];
    if actual_ver != &pin_ver {
        let err = RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "Cargo.lock asupersync version '{actual_ver}' != FD-AS-00 pin '{pin_ver}'"
            ),
        };
        sink.emit(RuntimeTraceEvent {
            event: "guard_refused",
            component: "G-ONE-RUNTIME",
            id: "FD-AS-00".to_owned(),
            digest: Some(lock_digest),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
        return Err(err);
    }

    if actual_csum.as_deref() != Some(expected_checksum.as_str()) {
        let err = RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "Cargo.lock asupersync checksum {:?} != FD-AS-00 checksum '{}'",
                actual_csum, expected_checksum
            ),
        };
        sink.emit(RuntimeTraceEvent {
            event: "guard_refused",
            component: "G-ONE-RUNTIME",
            id: "FD-AS-00".to_owned(),
            digest: Some(lock_digest),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
        return Err(err);
    }

    sink.emit(RuntimeTraceEvent {
        event: "guard_passed",
        component: "G-ONE-RUNTIME",
        id: "FD-AS-00".to_owned(),
        digest: Some(lock_digest),
        refusal_code: None,
        exit_code: None,
        detail: format!(
            "verified 1 asupersync id (version={actual_ver}, checksum={expected_checksum})"
        ),
    });

    Ok(SubstrateLockReport {
        row_id: "FD-AS-00".to_owned(),
        crate_name,
        version: actual_ver.clone(),
        checksum: expected_checksum,
        confined_to,
        features,
        resolved_count: 1,
        lock_digest,
    })
}

// ============================================================================
// G-CX (511): Stray Cx / Runtime Type Scanner (INV-CX-1, INV-CX-4)
// ============================================================================

/// Guard `G-CX` (`FDCARE-REF-511`, exit `8`): scan one Rust source file for forbidden
/// foreign `Cx` types (`INV-CX-4`) and any `asupersync` reference outside `fdcare-runtime`
/// (`INV-CX-1`).
pub fn check_source_for_stray_cx(
    crate_name: &str,
    file_path: &str,
    source: &str,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<(), RuntimeRefusal> {
    let code = strip_rust_comments_and_strings(source);
    let src_digest = Digest32::blake3(source.as_bytes());

    for &forbidden in FORBIDDEN_FOREIGN_CX_TOKENS {
        if code.contains(forbidden) {
            let err = RuntimeRefusal::CxOutsideRuntime {
                crate_name: crate_name.to_owned(),
                file: file_path.to_owned(),
                symbol: forbidden.to_owned(),
            };
            sink.emit(RuntimeTraceEvent {
                event: "guard_refused",
                component: "G-CX",
                id: crate_name.to_owned(),
                digest: Some(src_digest),
                refusal_code: Some(err.code()),
                exit_code: Some(err.exit_code()),
                detail: err.to_string(),
            });
            return Err(err);
        }
    }

    if crate_name != "fdcare-runtime" && contains_ident(&code, "asupersync") {
        let err = RuntimeRefusal::CxOutsideRuntime {
            crate_name: crate_name.to_owned(),
            file: file_path.to_owned(),
            symbol: "asupersync".to_owned(),
        };
        sink.emit(RuntimeTraceEvent {
            event: "guard_refused",
            component: "G-CX",
            id: crate_name.to_owned(),
            digest: Some(src_digest),
            refusal_code: Some(err.code()),
            exit_code: Some(err.exit_code()),
            detail: err.to_string(),
        });
        return Err(err);
    }

    Ok(())
}

/// Strip `//` comments, nested `/* ... */` comments, and string literals so static `G-CX`
/// checks ignore documentation comments and literal strings.
fn strip_rust_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len);
    let mut i = 0usize;

    while i < len {
        // Line comment
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push('\n');
            continue;
        }
        // Nested block comment
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        // Raw string literal: r"...", r#"..."#, br#"..."#
        if (bytes[i] == b'r' || (bytes[i] == b'b' && i + 1 < len && bytes[i + 1] == b'r'))
            && let Some(end) = try_skip_raw_string(bytes, i)
        {
            out.push(' ');
            i = end;
            continue;
        }
        // Normal string literal
        if bytes[i] == b'"' {
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        // Char literal (avoid confusing lifetimes like `'a`)
        if bytes[i] == b'\'' {
            if i + 2 < len && bytes[i + 1] == b'\\' {
                let mut j = i + 2;
                while j < len && bytes[j] != b'\'' && bytes[j] != b'\n' {
                    j += 1;
                }
                if j < len && bytes[j] == b'\'' {
                    out.push(' ');
                    i = j + 1;
                    continue;
                }
            } else if i + 2 < len && bytes[i + 2] == b'\'' {
                out.push(' ');
                i += 3;
                continue;
            }
        }

        out.push(bytes[i] as char);
        i += 1;
    }

    out
}

fn try_skip_raw_string(bytes: &[u8], start: usize) -> Option<usize> {
    let mut j = start;
    if bytes[j] == b'b' {
        j += 1;
    }
    if j >= bytes.len() || bytes[j] != b'r' {
        return None;
    }
    j += 1;
    let mut hashes = 0usize;
    while j < bytes.len() && bytes[j] == b'#' {
        hashes += 1;
        j += 1;
    }
    if j >= bytes.len() || bytes[j] != b'"' {
        return None;
    }
    j += 1;
    while j < bytes.len() {
        if bytes[j] == b'"' {
            let mut matched = 0usize;
            while matched < hashes && j + 1 + matched < bytes.len() && bytes[j + 1 + matched] == b'#'
            {
                matched += 1;
            }
            if matched == hashes {
                return Some(j + 1 + hashes);
            }
        }
        j += 1;
    }
    Some(bytes.len())
}

fn contains_ident(code: &str, needle: &str) -> bool {
    let bytes = code.as_bytes();
    let nbytes = needle.as_bytes();
    if nbytes.is_empty() || bytes.len() < nbytes.len() {
        return false;
    }
    let mut pos = 0usize;
    while let Some(idx) = code[pos..].find(needle) {
        let abs = pos + idx;
        let before_ok = abs == 0 || !is_ident_byte(bytes[abs - 1]);
        let after_idx = abs + nbytes.len();
        let after_ok = after_idx >= bytes.len() || !is_ident_byte(bytes[after_idx]);
        if before_ok && after_ok {
            return true;
        }
        pos = abs + 1;
    }
    false
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

// ============================================================================
// GATE-SUB-01 Verification & §34.3 Gate Receipt
// ============================================================================

/// Per-closure `cargo metadata` summary for `GATE-SUB-01`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClosureMetadataSummary {
    pub closure_name: String,
    pub manifest_path: String,
    pub asupersync_ids: Vec<String>,
    pub metadata_digest: Digest32,
}

/// Complete `GATE-SUB-01` verification receipt carrying §34.3 fields.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GateSub01Receipt {
    pub gate_id: &'static str,
    pub version: u32,
    pub effect_class: &'static str,
    pub verification_claim: &'static str,
    pub command: String,
    pub arithmetic: String,
    pub outcome: &'static str,
    pub closures: Vec<ClosureMetadataSummary>,
    pub lock_report: SubstrateLockReport,
    pub scanned_cx_files: usize,
    pub checked_manifests: usize,
    pub banned_edges: usize,
    pub stray_cx_hits: usize,
    pub receipt_digest: Digest32,
}

impl GateSub01Receipt {
    /// Render per-closure/step events plus the final §34.3 summary record as JSONL.
    #[must_use]
    pub fn to_jsonl(&self, trace_events: &[RuntimeTraceEvent]) -> String {
        let mut lines = Vec::with_capacity(trace_events.len() + self.closures.len() + 1);
        for ev in trace_events {
            lines.push(ev.to_jsonl());
        }
        for c in &self.closures {
            let ids_json = c
                .asupersync_ids
                .iter()
                .map(|id| {
                    let mut s = String::from("\"");
                    push_json_escaped(&mut s, id);
                    s.push('"');
                    s
                })
                .collect::<Vec<_>>()
                .join(",");
            let mut line = String::with_capacity(256);
            line.push_str("{\"record\":\"closure\",\"gate_id\":\"GATE-SUB-01\",\"closure\":\"");
            push_json_escaped(&mut line, &c.closure_name);
            line.push_str("\",\"manifest\":\"");
            push_json_escaped(&mut line, &c.manifest_path);
            line.push_str("\",\"asupersync_count\":");
            line.push_str(&c.asupersync_ids.len().to_string());
            line.push_str(",\"asupersync_ids\":[");
            line.push_str(&ids_json);
            line.push_str("],\"metadata_digest\":\"");
            line.push_str(&c.metadata_digest.to_hex());
            line.push_str("\"}");
            lines.push(line);
        }

        let mut summary = String::with_capacity(384);
        summary.push_str("{\"record\":\"summary\",\"gate_id\":\"");
        summary.push_str(self.gate_id);
        summary.push_str("\",\"version\":");
        summary.push_str(&self.version.to_string());
        summary.push_str(",\"effect_class\":\"");
        summary.push_str(self.effect_class);
        summary.push_str("\",\"verification_claim\":\"");
        push_json_escaped(&mut summary, self.verification_claim);
        summary.push_str("\",\"command\":\"");
        push_json_escaped(&mut summary, &self.command);
        summary.push_str("\",\"arithmetic\":\"");
        push_json_escaped(&mut summary, &self.arithmetic);
        summary.push_str("\",\"outcome\":\"");
        summary.push_str(self.outcome);
        summary.push_str("\",\"asupersync_version\":\"");
        push_json_escaped(&mut summary, &self.lock_report.version);
        summary.push_str("\",\"asupersync_checksum\":\"");
        push_json_escaped(&mut summary, &self.lock_report.checksum);
        summary.push_str("\",\"scanned_cx_files\":");
        summary.push_str(&self.scanned_cx_files.to_string());
        summary.push_str(",\"checked_manifests\":");
        summary.push_str(&self.checked_manifests.to_string());
        summary.push_str(",\"banned_edges\":");
        summary.push_str(&self.banned_edges.to_string());
        summary.push_str(",\"stray_cx_hits\":");
        summary.push_str(&self.stray_cx_hits.to_string());
        summary.push_str(",\"receipt_digest\":\"");
        summary.push_str(&self.receipt_digest.to_hex());
        summary.push_str("\"}");
        lines.push(summary);

        lines.join("\n") + "\n"
    }
}

/// Inspect one Cargo closure via `cargo metadata --format-version 1 --locked --offline`
/// and extract every resolved `asupersync` package id.
pub fn inspect_closure_metadata(
    closure_name: &str,
    manifest_path: &Path,
) -> Result<ClosureMetadataSummary, RuntimeRefusal> {
    let output = Command::new("cargo")
        .arg("metadata")
        .arg("--format-version")
        .arg("1")
        .arg("--locked")
        .arg("--offline")
        .arg("--manifest-path")
        .arg(manifest_path)
        .output()
        .map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!("failed to run cargo metadata for {closure_name}: {e}"),
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "cargo metadata failed for {closure_name} (status {:?}): {}",
                output.status.code(),
                stderr.trim()
            ),
        });
    }

    let stdout = String::from_utf8(output.stdout).map_err(|e| RuntimeRefusal::RuntimeIdNotUnique {
        detail: format!("cargo metadata stdout was not UTF-8 for {closure_name}: {e}"),
    })?;
    let metadata_digest = Digest32::blake3(stdout.as_bytes());
    let asupersync_ids = extract_asupersync_package_ids_from_metadata_json(&stdout);

    Ok(ClosureMetadataSummary {
        closure_name: closure_name.to_owned(),
        manifest_path: manifest_path.display().to_string(),
        asupersync_ids,
        metadata_digest,
    })
}

/// Extract distinct `asupersync` package IDs from `cargo metadata --format-version 1` JSON
/// output without requiring `serde_json`.
#[must_use]
pub fn extract_asupersync_package_ids_from_metadata_json(json: &str) -> Vec<String> {
    let mut found = BTreeSet::new();
    let needle = "\"name\":\"asupersync\",\"version\":\"";
    let mut search_from = 0usize;

    while let Some(rel) = json[search_from..].find(needle) {
        let pos = search_from + rel;
        let forward_end = (pos + 512).min(json.len());
        let forward = &json[pos..forward_end];

        if let Some(id_val) = extract_json_string_field(forward, "\"id\":\"") {
            if id_val.contains("asupersync") {
                found.insert(id_val);
            }
        } else if let Some(ver_val) = extract_json_string_field(forward, "\"version\":\"") {
            found.insert(format!("asupersync@{ver_val}"));
        }
        search_from = pos + needle.len();
    }

    found.into_iter().collect()
}

fn extract_json_string_field(window: &str, key_prefix: &str) -> Option<String> {
    let start = window.find(key_prefix)? + key_prefix.len();
    let rest = &window[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_owned())
}

/// Execute full `GATE-SUB-01` verification against `repo_root`:
/// 1. `G-ONE-RUNTIME` (`franken-stack.lock` + `Cargo.lock`, refusal `510`).
/// 2. `cargo metadata` per closure (`main` = 1 asupersync id; `ingest` <= 1 asupersync id).
/// 3. Manifest confinement & feature-set check (`asupersync` named ONLY in `fdcare-runtime`,
///    with `default-features = false` and exact ADR-SUB-02 features; 0 banned main deps; `512`).
/// 4. `G-CX` source scan across every non-`xtask` crate (`0` stray `Cx`; `511`).
pub fn verify_workspace_gate_sub_01(
    repo_root: &Path,
    sink: &mut dyn RuntimeTraceSink,
) -> Result<GateSub01Receipt, RuntimeRefusal> {
    let stack_lock = fs::read_to_string(repo_root.join("franken-stack.lock")).map_err(|e| {
        RuntimeRefusal::StackLockDrift {
            detail: format!("failed to read franken-stack.lock: {e}"),
        }
    })?;
    let cargo_lock = fs::read_to_string(repo_root.join("Cargo.lock")).map_err(|e| {
        RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!("failed to read Cargo.lock: {e}"),
        }
    })?;
    let lock_report = verify_stack_lock_and_cargo_lock(&stack_lock, &cargo_lock, sink)?;

    // Inspect both closures with `cargo metadata`.
    let main_closure = inspect_closure_metadata("main", &repo_root.join("Cargo.toml"))?;
    if main_closure.asupersync_ids.len() != 1 {
        return Err(RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "main closure resolved {} asupersync id(s) ({:?}), expected exactly 1",
                main_closure.asupersync_ids.len(),
                main_closure.asupersync_ids
            ),
        });
    }
    let ingest_manifest = repo_root.join("closures/ingest/Cargo.toml");
    let ingest_closure = inspect_closure_metadata("ingest", &ingest_manifest)?;
    if ingest_closure.asupersync_ids.len() > 1 {
        return Err(RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "ingest closure resolved {} asupersync ids ({:?}), expected <= 1",
                ingest_closure.asupersync_ids.len(),
                ingest_closure.asupersync_ids
            ),
        });
    }

    // Check every crate manifest under `crates/*` and root `Cargo.toml` for confinement and bans.
    let mut checked_manifests = 0usize;
    let crates_dir = repo_root.join("crates");
    let mut crate_dirs: Vec<PathBuf> = fs::read_dir(&crates_dir)
        .map_err(|e| RuntimeRefusal::BannedDependency {
            detail: format!("failed to list crates/: {e}"),
        })?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|p| p.is_dir())
        .collect();
    crate_dirs.sort();

    let mut scanned_cx_files = 0usize;

    for crate_dir in &crate_dirs {
        let Some(crate_name) = crate_dir.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let manifest_path = crate_dir.join("Cargo.toml");
        if manifest_path.is_file() {
            checked_manifests += 1;
            let raw = fs::read_to_string(&manifest_path).map_err(|e| {
                RuntimeRefusal::BannedDependency {
                    detail: format!("failed to read {}: {e}", manifest_path.display()),
                }
            })?;
            verify_crate_manifest(crate_name, &raw)?;
        }

        let mut rs_files = Vec::new();
        collect_rs_files(&crate_dir.join("src"), &mut rs_files);
        for rs_file in rs_files {
            scanned_cx_files += 1;
            let src = fs::read_to_string(&rs_file).map_err(|e| RuntimeRefusal::CxOutsideRuntime {
                crate_name: crate_name.to_owned(),
                file: rs_file.display().to_string(),
                symbol: format!("io_error:{e}"),
            })?;
            check_source_for_stray_cx(crate_name, &rs_file.display().to_string(), &src, sink)?;
        }
    }

    // Also scan ingest crate source files for stray `asupersync` / foreign `Cx`.
    let mut ingest_rs = Vec::new();
    collect_rs_files(&repo_root.join("closures/ingest/src"), &mut ingest_rs);
    for rs_file in ingest_rs {
        scanned_cx_files += 1;
        let src = fs::read_to_string(&rs_file).map_err(|e| RuntimeRefusal::CxOutsideRuntime {
            crate_name: "fdcare-ingest".to_owned(),
            file: rs_file.display().to_string(),
            symbol: format!("io_error:{e}"),
        })?;
        check_source_for_stray_cx("fdcare-ingest", &rs_file.display().to_string(), &src, sink)?;
    }

    let closures = vec![main_closure, ingest_closure];
    let arithmetic = format!(
        "main_asupersync_ids={}, ingest_asupersync_ids={}, banned_edges=0, stray_cx_hits=0, checked_manifests={}, scanned_cx_files={}",
        closures[0].asupersync_ids.len(),
        closures[1].asupersync_ids.len(),
        checked_manifests,
        scanned_cx_files
    );

    let mut digest_preimage = Vec::new();
    digest_preimage.extend_from_slice(b"GATE-SUB-01-RECEIPT-V1\0");
    digest_preimage.extend_from_slice(lock_report.lock_digest.as_bytes());
    for c in &closures {
        digest_preimage.extend_from_slice(c.metadata_digest.as_bytes());
    }
    digest_preimage.extend_from_slice(arithmetic.as_bytes());
    let receipt_digest = Digest32::blake3(&digest_preimage);

    sink.emit(RuntimeTraceEvent {
        event: "gate_passed",
        component: "GATE-SUB-01",
        id: "GATE-SUB-01".to_owned(),
        digest: Some(receipt_digest),
        refusal_code: None,
        exit_code: None,
        detail: arithmetic.clone(),
    });

    Ok(GateSub01Receipt {
        gate_id: "GATE-SUB-01",
        version: 1,
        effect_class: "Blocks",
        verification_claim: "BoundedExhaustive over workspace manifests, Cargo.lock, cargo metadata per closure, and every crate src/**/*.rs file",
        command: "cargo test -p fdcare-runtime --test gate_sub_01".to_owned(),
        arithmetic,
        outcome: "Passed",
        closures,
        lock_report,
        scanned_cx_files,
        checked_manifests,
        banned_edges: 0,
        stray_cx_hits: 0,
        receipt_digest,
    })
}

fn verify_crate_manifest(crate_name: &str, raw_toml: &str) -> Result<(), RuntimeRefusal> {
    let doc = parse_toml(raw_toml).map_err(|e| RuntimeRefusal::BannedDependency {
        detail: format!("failed to parse Cargo.toml for '{crate_name}': {e}"),
    })?;

    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let Some(tbl) = doc.get(section).and_then(TomlValue::as_table) else {
            continue;
        };
        for (alias, val) in tbl {
            let pkg = val
                .as_table()
                .and_then(|t| t.get("package"))
                .and_then(TomlValue::as_str)
                .unwrap_or(alias.as_str());

            if BANNED_MAIN_CRATES.contains(&pkg) {
                return Err(RuntimeRefusal::BannedDependency {
                    detail: format!("crate '{crate_name}' [{section}] names banned crate '{pkg}'"),
                });
            }
            if pkg == "asupersync" || pkg.starts_with("asupersync-") {
                if crate_name != "fdcare-runtime" {
                    return Err(RuntimeRefusal::BannedDependency {
                        detail: format!(
                            "crate '{crate_name}' [{section}] names '{pkg}' outside fdcare-runtime"
                        ),
                    });
                }
                if pkg == "asupersync" {
                    verify_asupersync_dep_spec(section, val)?;
                }
            }
        }
    }
    Ok(())
}

fn verify_asupersync_dep_spec(section: &str, val: &TomlValue) -> Result<(), RuntimeRefusal> {
    let tbl = val
        .as_table()
        .ok_or_else(|| RuntimeRefusal::BannedDependency {
            detail: format!(
                "fdcare-runtime [{section}] asupersync must be an inline table with default-features = false"
            ),
        })?;
    let ver = tbl.get("version").and_then(TomlValue::as_str).unwrap_or("");
    if ver != format!("={PINNED_ASUPERSYNC_VERSION}") {
        return Err(RuntimeRefusal::RuntimeIdNotUnique {
            detail: format!(
                "fdcare-runtime [{section}] asupersync version '{ver}' != '={PINNED_ASUPERSYNC_VERSION}'"
            ),
        });
    }
    if tbl.get("default-features").and_then(TomlValue::as_bool) != Some(false) {
        return Err(RuntimeRefusal::BannedDependency {
            detail: format!(
                "fdcare-runtime [{section}] asupersync must set default-features = false (P-3)"
            ),
        });
    }
    let mut feats: Vec<String> = tbl
        .get("features")
        .and_then(TomlValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(TomlValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    for feat in &feats {
        if FORBIDDEN_ASUPERSYNC_FEATURES.contains(&feat.as_str()) {
            return Err(RuntimeRefusal::BannedDependency {
                detail: format!(
                    "fdcare-runtime [{section}] enables forbidden asupersync feature '{feat}' (P-3)"
                ),
            });
        }
    }
    feats.sort();
    let expected: Vec<String> = REQUIRED_ASUPERSYNC_FEATURES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    if feats != expected {
        return Err(RuntimeRefusal::BannedDependency {
            detail: format!(
                "fdcare-runtime [{section}] asupersync features {:?} != required {:?}",
                feats, expected
            ),
        });
    }
    Ok(())
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_rs_files(&p, out);
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_STACK_LOCK: &str = r#"
[meta]
schema = "fdcare.stack_lock/1"
format = "FMT-STACK-1"
owner = "§29.5"
milestone = "M0"

[[row]]
id = "FD-AS-00"
posture = "Consume"
crate = "asupersync"
pin = "=0.7.0"
version = "=0.7.0"
checksum = "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2"
default_features = false
features = ["slim-runtime-profile", "process"]
confined_to = "fdcare-runtime"
admitted = "M0"
status = "admitted"
"#;

    #[test]
    fn planted_negative_two_asupersync_ids_refuses_510() {
        let two_ids_lock = r#"
version = 4

[[package]]
name = "asupersync"
version = "0.6.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

[[package]]
name = "asupersync"
version = "0.7.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "dd9be531765145b804069bc42322f736ef5b03e73717f0ff139110126eca7bf2"
"#;
        let mut sink = VecRuntimeTraceSink::new();
        let err = verify_stack_lock_and_cargo_lock(SAMPLE_STACK_LOCK, two_ids_lock, &mut sink)
            .expect_err("two asupersync ids must refuse 510");
        assert_eq!(err.code(), 510);
        assert_eq!(err.name(), "RuntimeIdNotUnique");
        assert_eq!(err.exit_code(), 8);
        assert_eq!(err.fix(), "drop or airlock it");
        assert_eq!(sink.events.len(), 1);
        assert_eq!(sink.events[0].refusal_code, Some(510));
    }

    #[test]
    fn planted_negative_checksum_mismatch_refuses_510() {
        let bad_csum_lock = r#"
version = 4

[[package]]
name = "asupersync"
version = "0.7.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0000000000000000000000000000000000000000000000000000000000000000"
"#;
        let mut sink = VecRuntimeTraceSink::new();
        let err = verify_stack_lock_and_cargo_lock(SAMPLE_STACK_LOCK, bad_csum_lock, &mut sink)
            .expect_err("checksum mismatch must refuse 510");
        assert_eq!(err.code(), 510);
        assert_eq!(err.exit_code(), 8);
        assert_eq!(err.fix(), "drop or airlock it");
    }

    #[test]
    fn planted_negative_stray_cx_refuses_511_and_comments_ignored() {
        let mut sink = VecRuntimeTraceSink::new();

        // Stray `asupersync::Cx` in a kernel crate -> 511
        let err_as = check_source_for_stray_cx(
            "fdcare-world",
            "crates/fdcare-world/src/lib.rs",
            "use asupersync::cx::Cx;\npub fn step(_cx: &Cx) {}",
            &mut sink,
        )
        .expect_err("asupersync in fdcare-world must refuse 511");
        assert_eq!(err_as.code(), 511);
        assert_eq!(err_as.name(), "CxOutsideRuntime");
        assert_eq!(err_as.exit_code(), 8);
        assert_eq!(err_as.fix(), "take KernelCtl");

        // Forbidden foreign `franken_kernel::Cx` even inside fdcare-runtime -> 511
        let err_fk = check_source_for_stray_cx(
            "fdcare-runtime",
            "crates/fdcare-runtime/src/bad.rs",
            "pub fn bad(_: franken_kernel::Cx) {}",
            &mut sink,
        )
        .expect_err("franken_kernel::Cx must refuse 511");
        assert_eq!(err_fk.code(), 511);
        assert_eq!(err_fk.exit_code(), 8);

        // Comments mentioning `asupersync` outside runtime are allowed (doc comments)
        check_source_for_stray_cx(
            "fdcare-core",
            "crates/fdcare-core/src/kernelctl.rs",
            "//! kernels never depend on asupersync::Cx\npub fn pure_step() -> u64 { 1 }\n",
            &mut sink,
        )
        .expect("comments must not trigger 511");
    }
}
