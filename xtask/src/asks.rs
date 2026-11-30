//! Upstream-ask register (`FMT-ASK-1`) validation, filtering, planted-defect checks,
//! and CLI runner (`xtask asks`, `unit:xtask::asks`; plan §31.6, §33.11, ADR-UA-01,
//! INV-UA-1, BD-024).
//!
//! Std-only plus S0 `fdcare-core` (`#![forbid(unsafe_code)]`). Nothing is sent to any
//! upstream repository; sibling repositories are strictly read-only (`INV-UA-1`).

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::registry::{
    Milestone, RowStatus, TomlDocument, TomlValue, canonical_digest, parse_toml,
};

use crate::registries::looks_like_pii_text;

/// Repository-relative path of the upstream-ask register (`FMT-ASK-1`, §33.11).
pub const UPSTREAM_ASKS_RELPATH: &str = "registries/upstream_asks.toml";

/// Expected `[meta].schema` for `registries/upstream_asks.toml`.
pub const UPSTREAM_ASKS_SCHEMA: &str = "fdcare.upstream_asks/1";

/// Expected `[meta].format` for `registries/upstream_asks.toml`.
pub const UPSTREAM_ASKS_FORMAT: &str = "FMT-ASK-1";

/// Expected `[meta].owner` for `registries/upstream_asks.toml`.
pub const UPSTREAM_ASKS_OWNER: &str = "§33.11";

/// Allowlist of valid target sibling repositories and suite owners (§31.6, §33.11, §29.5).
pub const KNOWN_TARGET_REPOS: &[&str] = &[
    "asupersync",
    "fastmcp_rust",
    "fmd",
    "fnx",
    "franken_accounting",
    "franken_mining",
    "franken_ocr",
    "franken_whisper",
    "frankensim",
    "frankensqlite",
    "fsfs",
    "suite owners",
];

/// Valid `priority` field values for `FMT-ASK-1` rows (§31.6, §33.11).
pub const VALID_PRIORITIES: &[&str] = &["P0", "P1", "P2", "P3", "prop."];

/// Required canonical seed ask ids from plan §31.6 and §33.11 (BD-024 AC-6).
pub const REQUIRED_SEED_IDS: &[&str] = &[
    // Suite / runtime / closure asks named explicitly in AC-6
    "UA-AS-1",
    "UA-FSQL-1",
    "UA-FMCP-1",
    // FrankenSim UA-FSIM-01..27 including 25a/25b (§31.6)
    "UA-FSIM-01",
    "UA-FSIM-02",
    "UA-FSIM-03",
    "UA-FSIM-04",
    "UA-FSIM-05",
    "UA-FSIM-06",
    "UA-FSIM-07",
    "UA-FSIM-08",
    "UA-FSIM-09",
    "UA-FSIM-10",
    "UA-FSIM-11",
    "UA-FSIM-12",
    "UA-FSIM-13",
    "UA-FSIM-14",
    "UA-FSIM-15",
    "UA-FSIM-16",
    "UA-FSIM-17",
    "UA-FSIM-18",
    "UA-FSIM-19",
    "UA-FSIM-20",
    "UA-FSIM-21",
    "UA-FSIM-22",
    "UA-FSIM-23",
    "UA-FSIM-24",
    "UA-FSIM-25a",
    "UA-FSIM-25b",
    "UA-FSIM-26",
    "UA-FSIM-27",
    // FrankenAccounting UA-FA-01..23 (§33.11)
    "UA-FA-01",
    "UA-FA-02",
    "UA-FA-03",
    "UA-FA-04",
    "UA-FA-05",
    "UA-FA-06",
    "UA-FA-07",
    "UA-FA-08",
    "UA-FA-09",
    "UA-FA-10",
    "UA-FA-11",
    "UA-FA-12",
    "UA-FA-13",
    "UA-FA-14",
    "UA-FA-15",
    "UA-FA-16",
    "UA-FA-17",
    "UA-FA-18",
    "UA-FA-19",
    "UA-FA-20",
    "UA-FA-21",
    "UA-FA-22",
    "UA-FA-23",
];

/// Supported planted negative defect kinds for `xtask asks --planted <kind>`.
pub const PLANTED_DEFECT_KINDS: &[&str] = &[
    "missing-fallback",
    "bad-milestone",
    "duplicate-id",
    "unexpanded-multi-id",
    "missing-citation",
    "bad-citation-line",
    "unknown-repo",
    "missing-m0-bead",
    "sibling-edit",
    "dangling-ref",
    "tombstone-reused",
    "missing-beads-catalog",
];

/// Options controlling how `check_asks_with_options` resolves the bead catalog.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AsksCheckOptions {
    /// When `true`, require `.beads/issues.jsonl` directly and refuse fallback to
    /// `planning/plan_parts/P7_lead.md` (`ask.beads_catalog.unavailable`, exit `8`).
    pub require_beads_jsonl: bool,
}

static SANDBOX_SEQ: AtomicU64 = AtomicU64::new(0);

/// Valid `needed` horizon for an upstream ask (`ADR-UA-01`, §33.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NeededBy {
    M0,
    M1,
    M2,
    M3,
    M4,
    Real,
    None,
}

impl NeededBy {
    /// Parse a `needed` field or `--needed-by` CLI value (`M0`..`M4`, `real`, or `none`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "M0" => Some(Self::M0),
            "M1" => Some(Self::M1),
            "M2" => Some(Self::M2),
            "M3" => Some(Self::M3),
            "M4" => Some(Self::M4),
            "real" => Some(Self::Real),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    /// Canonical string representation matching `FMT-ASK-1`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M0 => "M0",
            Self::M1 => "M1",
            Self::M2 => "M2",
            Self::M3 => "M3",
            Self::M4 => "M4",
            Self::Real => "real",
            Self::None => "none",
        }
    }

    /// True when this ask is needed at `M0` or `M1` (requiring `consumed_by_bead`).
    #[must_use]
    pub const fn is_m0_or_m1(self) -> bool {
        matches!(self, Self::M0 | Self::M1)
    }

    /// True when an ask with `self` is needed at or before `ceiling`:
    /// - `M0..=M4`: returns asks with `M0..=ceiling` (excluding `real` and `none`).
    /// - `Real`: returns asks with `M0..=M4` or `real` (excluding `none`).
    /// - `None`: returns asks whose local path is already complete (`needed = "none"`).
    #[must_use]
    pub const fn is_needed_by(self, ceiling: Self) -> bool {
        match ceiling {
            Self::None => matches!(self, Self::None),
            Self::Real => !matches!(self, Self::None),
            Self::M0 => matches!(self, Self::M0),
            Self::M1 => matches!(self, Self::M0 | Self::M1),
            Self::M2 => matches!(self, Self::M0 | Self::M1 | Self::M2),
            Self::M3 => matches!(self, Self::M0 | Self::M1 | Self::M2 | Self::M3),
            Self::M4 => matches!(self, Self::M0 | Self::M1 | Self::M2 | Self::M3 | Self::M4),
        }
    }
}

impl fmt::Display for NeededBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Parsed in-repo file-and-line citation (`<repo-relative-file>:<1-based-line>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskCitation {
    pub file: String,
    pub line: usize,
}

impl AskCitation {
    /// Parse a strict `<repo-relative-file>:<1-based-line>` citation.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let Some((file_part, line_part)) = trimmed.rsplit_once(':') else {
            return Err(format!(
                "citation '{trimmed}' must have '<repo-relative-file>:<line>' format"
            ));
        };
        if file_part.is_empty()
            || file_part.starts_with('/')
            || file_part.starts_with('\\')
            || file_part.contains('\\')
            || file_part
                .split('/')
                .any(|seg| seg.is_empty() || seg == "." || seg == "..")
        {
            return Err(format!(
                "citation path '{file_part}' must be a clean repo-relative path without leading '/' or '..'"
            ));
        }
        if line_part.is_empty() || !line_part.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!(
                "citation line '{line_part}' must be a positive 1-based integer"
            ));
        }
        let line: usize = line_part
            .parse()
            .map_err(|_| format!("citation line '{line_part}' overflows usize"))?;
        if line == 0 {
            return Err("citation line must be >= 1 (1-based line number)".to_owned());
        }
        Ok(Self {
            file: file_part.to_owned(),
            line,
        })
    }
}

/// Parsed `[[ask]]` row from `registries/upstream_asks.toml` (`FMT-ASK-1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskRow {
    pub id: String,
    pub repo: String,
    pub what: String,
    pub priority: String,
    pub fallback: String,
    pub needed_raw: String,
    pub needed: Option<NeededBy>,
    pub citation: Option<String>,
    pub consumed_by_bead: Option<String>,
    pub anchors: Vec<String>,
    pub status: String,
    pub milestone: String,
    pub superseded_by: Option<String>,
}

/// Structured lint finding emitted by `xtask::asks`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskFinding {
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub rule: &'static str,
    pub row_id: String,
    pub detail: String,
    pub fix: &'static str,
}

impl AskFinding {
    /// Construct a standard `FDCARE-REF-526` (`ContractIncomplete`, exit `8`) finding.
    #[must_use]
    pub fn contract(
        rule: &'static str,
        row_id: impl Into<String>,
        detail: impl Into<String>,
        fix: &'static str,
    ) -> Self {
        Self {
            refusal_code: "FDCARE-REF-526",
            exit_code: 8,
            rule,
            row_id: row_id.into(),
            detail: detail.into(),
            fix,
        }
    }

    /// Construct a `FDCARE-REF-212` (`PiiInSharedFixture`, exit `7`) finding.
    #[must_use]
    pub fn pii(row_id: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            refusal_code: "FDCARE-REF-212",
            exit_code: 7,
            rule: "ask.pii.forbidden",
            row_id: row_id.into(),
            detail: detail.into(),
            fix: "replace the value with a synthetic id; personal data never enter a registry",
        }
    }

    /// Render a single finding as a deterministic JSON object.
    #[must_use]
    pub fn to_json_object(&self) -> String {
        let mut out = String::with_capacity(200);
        out.push_str("{\"refusal_code\":\"");
        push_json_escaped(&mut out, self.refusal_code);
        out.push_str("\",\"exit_code\":");
        out.push_str(&self.exit_code.to_string());
        out.push_str(",\"rule\":\"");
        push_json_escaped(&mut out, self.rule);
        out.push_str("\",\"row_id\":\"");
        push_json_escaped(&mut out, &self.row_id);
        out.push_str("\",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\",\"refusal_fix\":\"");
        push_json_escaped(&mut out, self.fix);
        out.push_str("\"}");
        out
    }
}

impl fmt::Display for AskFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} [{}] row={} (exit {}): {} [fix: {}]",
            self.refusal_code, self.rule, self.row_id, self.exit_code, self.detail, self.fix
        )
    }
}

impl std::error::Error for AskFinding {}

/// Structured decision-point trace record emitted by `check_asks` (zero PII).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskTraceEvent {
    pub stage: String,
    pub ask_id: String,
    pub digest: String,
    pub detail: String,
}

impl AskTraceEvent {
    #[must_use]
    pub fn to_json_object(&self) -> String {
        let mut out = String::with_capacity(140);
        out.push_str("{\"stage\":\"");
        push_json_escaped(&mut out, &self.stage);
        out.push_str("\",\"ask_id\":\"");
        push_json_escaped(&mut out, &self.ask_id);
        out.push_str("\",\"digest\":\"");
        push_json_escaped(&mut out, &self.digest);
        out.push_str("\",\"detail\":\"");
        push_json_escaped(&mut out, &self.detail);
        out.push_str("\"}");
        out
    }
}

/// Summary report returned when `check_asks` passes cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsksCheckReport {
    pub format: String,
    pub owner: String,
    pub digest: String,
    pub total_asks: usize,
    pub active_asks: usize,
    pub tombstoned_asks: usize,
    pub verified_citations: usize,
    pub bead_catalog_source: String,
    pub bead_catalog_count: usize,
    pub code_external_refs: usize,
    pub bead_external_refs: usize,
    pub verified_external_refs: usize,
    pub needed_counts: BTreeMap<String, usize>,
    pub trace: Vec<AskTraceEvent>,
}

impl AsksCheckReport {
    /// Deterministic single-line JSON report for `xtask asks check --json`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str("{\"ok\":true,\"format\":\"");
        push_json_escaped(&mut out, &self.format);
        out.push_str("\",\"owner\":\"");
        push_json_escaped(&mut out, &self.owner);
        out.push_str("\",\"digest\":\"");
        push_json_escaped(&mut out, &self.digest);
        out.push_str("\",\"total_asks\":");
        out.push_str(&self.total_asks.to_string());
        out.push_str(",\"active_asks\":");
        out.push_str(&self.active_asks.to_string());
        out.push_str(",\"tombstoned_asks\":");
        out.push_str(&self.tombstoned_asks.to_string());
        out.push_str(",\"verified_citations\":");
        out.push_str(&self.verified_citations.to_string());
        out.push_str(",\"bead_catalog_source\":\"");
        push_json_escaped(&mut out, &self.bead_catalog_source);
        out.push_str("\",\"bead_catalog_count\":");
        out.push_str(&self.bead_catalog_count.to_string());
        out.push_str(",\"code_external_refs\":");
        out.push_str(&self.code_external_refs.to_string());
        out.push_str(",\"bead_external_refs\":");
        out.push_str(&self.bead_external_refs.to_string());
        out.push_str(",\"verified_external_refs\":");
        out.push_str(&self.verified_external_refs.to_string());
        out.push_str(",\"needed_counts\":{");
        for (idx, (k, v)) in self.needed_counts.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('"');
            push_json_escaped(&mut out, k);
            out.push_str("\":");
            out.push_str(&v.to_string());
        }
        out.push_str("},\"trace\":[");
        for (idx, ev) in self.trace.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str(&ev.to_json_object());
        }
        out.push_str("]}");
        out
    }
}

/// Result of `list_asks` (`xtask asks list` / `xtask asks --needed-by Mk`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsksListReport {
    pub filter_needed_by: Option<String>,
    pub digest: String,
    pub total_matched: usize,
    pub ids: Vec<String>,
    pub rows: Vec<AskRow>,
}

impl AsksListReport {
    /// Deterministic single-line JSON output for `xtask asks list --json` / `--needed-by Mk --json`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::with_capacity(512);
        out.push_str("{\"ok\":true,\"format\":\"FMT-ASK-1\",\"digest\":\"");
        push_json_escaped(&mut out, &self.digest);
        out.push_str("\",\"filter_needed_by\":");
        match self.filter_needed_by.as_deref() {
            Some(f) => {
                out.push('"');
                push_json_escaped(&mut out, f);
                out.push('"');
            }
            None => out.push_str("null"),
        }
        out.push_str(",\"total_matched\":");
        out.push_str(&self.total_matched.to_string());
        out.push_str(",\"ids\":[");
        for (idx, id) in self.ids.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('"');
            push_json_escaped(&mut out, id);
            out.push('"');
        }
        out.push_str("],\"rows\":[");
        for (idx, row) in self.rows.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":\"");
            push_json_escaped(&mut out, &row.id);
            out.push_str("\",\"repo\":\"");
            push_json_escaped(&mut out, &row.repo);
            out.push_str("\",\"priority\":\"");
            push_json_escaped(&mut out, &row.priority);
            out.push_str("\",\"needed\":\"");
            push_json_escaped(&mut out, &row.needed_raw);
            out.push_str("\",\"fallback\":\"");
            push_json_escaped(&mut out, &row.fallback);
            out.push_str("\",\"citation\":");
            match row.citation.as_deref() {
                Some(c) => {
                    out.push('"');
                    push_json_escaped(&mut out, c);
                    out.push('"');
                }
                None => out.push_str("null"),
            }
            out.push_str(",\"consumed_by_bead\":");
            match row.consumed_by_bead.as_deref() {
                Some(b) => {
                    out.push('"');
                    push_json_escaped(&mut out, b);
                    out.push('"');
                }
                None => out.push_str("null"),
            }
            out.push('}');
        }
        out.push_str("]}");
        out
    }
}

// ---------------------------------------------------------------------------
// Pure validators
// ---------------------------------------------------------------------------

/// Return `true` when `id` looks like an unexpanded multi-id shorthand (e.g.
/// `UA-FSIM-04/10/11/16`, `UA-FA-12/13`, `UA-FNX-1, UA-FSRCH-1`, `UA-FSIM-01..03`).
#[must_use]
pub fn is_unexpanded_multi_id(id: &str) -> bool {
    id.contains('/')
        || id.contains(',')
        || id.contains(';')
        || id.contains("..")
        || id.contains('–')
        || id.contains('—')
        || id.chars().any(char::is_whitespace)
}

/// Return `true` when `id` matches canonical `FMT-ASK-1` syntax `UA-[A-Z]+-[0-9]+[a-z]?`.
#[must_use]
pub fn is_valid_ask_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("UA-") else {
        return false;
    };
    let Some((family, num)) = rest.split_once('-') else {
        return false;
    };
    if family.is_empty() || !family.bytes().all(|b| b.is_ascii_uppercase()) {
        return false;
    }
    if num.is_empty() {
        return false;
    }
    let bytes = num.as_bytes();
    let digit_end = bytes
        .iter()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(bytes.len());
    if digit_end == 0 {
        return false;
    }
    let suffix = &bytes[digit_end..];
    suffix.is_empty() || (suffix.len() == 1 && suffix[0].is_ascii_lowercase())
}

/// Return `true` when `fallback` is non-empty and names a concrete local path
/// rather than a placeholder such as `none`, `tbd`, `todo`, `n/a`, or `-`.
#[must_use]
pub fn is_concrete_fallback(fallback: &str) -> bool {
    let trimmed = fallback.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    !matches!(
        lower.as_str(),
        "none"
            | "none yet"
            | "n/a"
            | "na"
            | "tbd"
            | "todo"
            | "pending"
            | "unknown"
            | "-"
            | "—"
            | "–"
            | "nil"
            | "null"
    )
}

/// Return `true` when `bead_id` matches canonical plan bead id (`BD-<digits>`) or
/// beads tracker id (`fdc-<alnum/dot/dash>`).
#[must_use]
pub fn is_valid_bead_ref(bead_id: &str) -> bool {
    let trimmed = bead_id.trim();
    if let Some(digits) = trimmed.strip_prefix("BD-") {
        return !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    }
    if let Some(rest) = trimmed.strip_prefix("fdc-") {
        return !rest.is_empty()
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'));
    }
    false
}

/// Detect whether an ask row's `what` or `fallback` proposes editing, patching,
/// forking, committing to, or sending PRs/pushes to a sibling repository (`INV-UA-1`).
#[must_use]
pub fn proposes_sibling_edit(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    const FORBIDDEN_PATTERNS: &[(&str, &str)] = &[
        ("edit sibling", "proposes editing a sibling repository"),
        ("edit the sibling", "proposes editing a sibling repository"),
        ("modify sibling", "proposes modifying a sibling repository"),
        (
            "modify the sibling",
            "proposes modifying a sibling repository",
        ),
        (
            "modify upstream",
            "proposes modifying an upstream repository",
        ),
        ("patch sibling", "proposes patching a sibling repository"),
        (
            "patch the sibling",
            "proposes patching a sibling repository",
        ),
        (
            "patch in place",
            "proposes patching a sibling repository in place",
        ),
        (
            "commit to sibling",
            "proposes committing to a sibling repository",
        ),
        (
            "push to sibling",
            "proposes pushing to a sibling repository",
        ),
        ("git push", "proposes pushing changes upstream"),
        ("open pr", "proposes sending an upstream pull request"),
        ("open a pr", "proposes sending an upstream pull request"),
        ("send pr", "proposes sending an upstream pull request"),
        ("submit pr", "proposes submitting an upstream pull request"),
        ("fork sibling", "proposes forking a sibling repository"),
        ("fork upstream", "proposes forking an upstream repository"),
        (
            "write to sibling",
            "proposes writing into a sibling repository",
        ),
    ];
    for &(pat, reason) in FORBIDDEN_PATTERNS {
        if lower.contains(pat) {
            return Some(reason);
        }
    }
    const MUTATION_VERBS: &[&str] = &[
        "edit ",
        "modify ",
        "patch ",
        "fork ",
        "push to ",
        "commit to ",
        "write to ",
    ];
    for repo in KNOWN_TARGET_REPOS {
        if *repo == "suite owners" {
            continue;
        }
        for verb in MUTATION_VERBS {
            let needle = format!("{verb}{repo}");
            if let Some(pos) = lower.find(&needle) {
                let prefix = &lower[..pos];
                let negated = prefix.ends_with("never ")
                    || prefix.ends_with("not ")
                    || prefix.ends_with("no ");
                if !negated {
                    return Some("proposes mutating or forking a read-only sibling repository");
                }
            }
        }
    }
    None
}

/// Extract all standalone canonical `UA-[A-Z]+-[0-9]+[a-z]?` identifiers from arbitrary text.
///
/// Identifiers preceded by an alphanumeric, `-`, or `_` (such as `ADR-UA-01` or `INV-UA-1`)
/// are ignored.
#[must_use]
pub fn extract_ask_id_refs(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 5 <= bytes.len() {
        if bytes[i] == b'U' && bytes[i + 1] == b'A' && bytes[i + 2] == b'-' {
            let left_ok = i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'-'
                    || bytes[i - 1] == b'_');
            if left_ok {
                let mut j = i + 3;
                let fam_start = j;
                while j < bytes.len() && bytes[j].is_ascii_uppercase() {
                    j += 1;
                }
                if j > fam_start && j < bytes.len() && bytes[j] == b'-' {
                    j += 1;
                    let dig_start = j;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    if j > dig_start {
                        if j < bytes.len() && bytes[j].is_ascii_lowercase() {
                            j += 1;
                        }
                        let right_ok = j == bytes.len()
                            || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_');
                        if right_ok {
                            out.push(text[i..j].to_owned());
                            i = j;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    out
}

/// Filter parsed `AskRow`s to active rows needed at or before `ceiling`, sorted by `id`.
#[must_use]
pub fn filter_asks_needed_by(rows: &[AskRow], ceiling: NeededBy) -> Vec<&AskRow> {
    let mut matched: Vec<&AskRow> = rows
        .iter()
        .filter(|r| r.status == "active" && r.needed.is_some_and(|n| n.is_needed_by(ceiling)))
        .collect();
    matched.sort_by(|a, b| a.id.cmp(&b.id));
    matched
}

// ---------------------------------------------------------------------------
// Parsing & full repository check
// ---------------------------------------------------------------------------

/// Parse `registries/upstream_asks.toml` from `path` into its AST and structured [`AskRow`]s.
pub fn parse_asks_file(path: &Path) -> Result<(TomlDocument, Vec<AskRow>), Vec<AskFinding>> {
    let raw = fs::read_to_string(path).map_err(|e| {
        vec![AskFinding::contract(
            "ask.file.read",
            "<file>",
            format!("cannot read '{}': {e}", path.display()),
            "ensure registries/upstream_asks.toml exists and is readable UTF-8",
        )]
    })?;
    parse_asks_str(&raw)
}

/// Parse an in-memory `FMT-ASK-1` TOML string into its AST and structured [`AskRow`]s.
pub fn parse_asks_str(raw: &str) -> Result<(TomlDocument, Vec<AskRow>), Vec<AskFinding>> {
    let doc = parse_toml(raw).map_err(|e| {
        vec![AskFinding::contract(
            "ask.toml.parse",
            "<file>",
            format!("invalid TOML in upstream_asks.toml: {e}"),
            "fix TOML syntax in registries/upstream_asks.toml",
        )]
    })?;

    let mut rows = Vec::new();
    if let Some(arr) = doc.get("ask").and_then(TomlValue::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            let Some(tbl) = item.as_table() else {
                return Err(vec![AskFinding::contract(
                    "ask.row.type",
                    format!("ask[{idx}]"),
                    "expected [[ask]] table entry",
                    "define each ask as a [[ask]] table in registries/upstream_asks.toml",
                )]);
            };
            let id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let repo = tbl
                .get("repo")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let what = tbl
                .get("what")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let priority = tbl
                .get("priority")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let fallback = tbl
                .get("fallback")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let needed_raw = tbl
                .get("needed")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let needed = NeededBy::parse(&needed_raw);
            let citation = tbl
                .get("citation")
                .and_then(TomlValue::as_str)
                .map(ToOwned::to_owned);
            let consumed_by_bead = tbl
                .get("consumed_by_bead")
                .and_then(TomlValue::as_str)
                .map(ToOwned::to_owned);
            let anchors = tbl
                .get("anchors")
                .and_then(TomlValue::as_array)
                .map(|vals| {
                    vals.iter()
                        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let status = tbl
                .get("status")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let milestone = tbl
                .get("milestone")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            let superseded_by = tbl
                .get("superseded_by")
                .and_then(TomlValue::as_str)
                .map(ToOwned::to_owned);

            rows.push(AskRow {
                id,
                repo,
                what,
                priority,
                fallback,
                needed_raw,
                needed,
                citation,
                consumed_by_bead,
                anchors,
                status,
                milestone,
                superseded_by,
            });
        }
    }

    Ok((doc, rows))
}

/// Run every `FMT-ASK-1` / `ADR-UA-01` / `INV-UA-1` check against `repo_root`
/// using default [`AsksCheckOptions`] (fail-closed if no bead catalog is available).
pub fn check_asks(repo_root: &Path) -> Result<AsksCheckReport, Vec<AskFinding>> {
    check_asks_with_options(repo_root, &AsksCheckOptions::default())
}

/// Run every `FMT-ASK-1` / `ADR-UA-01` / `INV-UA-1` check against `repo_root`
/// with explicit [`AsksCheckOptions`].
///
/// Bead verification never fails open: `.beads/issues.jsonl` is read when present
/// (failing closed if empty or unreadable); when `.beads/issues.jsonl` is absent and
/// `options.require_beads_jsonl` is `false`, the canonical §41 bead table in
/// `planning/plan_parts/P7_lead.md` is verified and explicitly labeled in
/// `bead_catalog_source`; if neither catalog is available (or if `require_beads_jsonl`
/// is `true` and `.beads/issues.jsonl` is absent), returns `ask.beads_catalog.unavailable`.
pub fn check_asks_with_options(
    repo_root: &Path,
    options: &AsksCheckOptions,
) -> Result<AsksCheckReport, Vec<AskFinding>> {
    let asks_path = repo_root.join(UPSTREAM_ASKS_RELPATH);
    let (doc, rows) = parse_asks_file(&asks_path)?;
    let computed_digest = canonical_digest(&doc).to_hex();

    let mut findings = Vec::new();
    let mut trace = Vec::new();

    // 1. Validate [meta] header and canonical BLAKE3 digest.
    let meta = doc.get("meta").and_then(TomlValue::as_table);
    let mut meta_format = String::new();
    let mut meta_owner = String::new();
    match meta {
        None => {
            findings.push(AskFinding::contract(
                "ask.meta.invalid",
                "<meta>",
                "missing [meta] table in registries/upstream_asks.toml",
                "add [meta] with schema, format, owner, edit, milestone, and digest",
            ));
        }
        Some(m) => {
            let schema = m.get("schema").and_then(TomlValue::as_str).unwrap_or("");
            if schema != UPSTREAM_ASKS_SCHEMA {
                findings.push(AskFinding::contract(
                    "ask.meta.invalid",
                    "<meta>",
                    format!("[meta].schema='{schema}', expected '{UPSTREAM_ASKS_SCHEMA}'"),
                    "set [meta].schema = \"fdcare.upstream_asks/1\"",
                ));
            }
            meta_format = m
                .get("format")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            if meta_format != UPSTREAM_ASKS_FORMAT {
                findings.push(AskFinding::contract(
                    "ask.meta.invalid",
                    "<meta>",
                    format!("[meta].format='{meta_format}', expected '{UPSTREAM_ASKS_FORMAT}'"),
                    "set [meta].format = \"FMT-ASK-1\"",
                ));
            }
            meta_owner = m
                .get("owner")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_owned();
            if meta_owner != UPSTREAM_ASKS_OWNER {
                findings.push(AskFinding::contract(
                    "ask.meta.invalid",
                    "<meta>",
                    format!("[meta].owner='{meta_owner}', expected '{UPSTREAM_ASKS_OWNER}'"),
                    "set [meta].owner = \"§33.11\"",
                ));
            }
            let declared_digest = m.get("digest").and_then(TomlValue::as_str).unwrap_or("");
            if declared_digest != computed_digest {
                findings.push(AskFinding::contract(
                    "ask.meta.digest",
                    "<meta>",
                    format!(
                        "[meta].digest mismatch: declared='{declared_digest}', computed='{computed_digest}'"
                    ),
                    "recompute canonical BLAKE3 digest via `xtask registries digest upstream_asks.toml`",
                ));
            }
        }
    }

    trace.push(AskTraceEvent {
        stage: "meta_digest".to_owned(),
        ask_id: "<meta>".to_owned(),
        digest: computed_digest.clone(),
        detail: format!("parsed {} ask rows", rows.len()),
    });

    // Fail-closed bead catalog resolution (`.beads/issues.jsonl` or `planning/plan_parts/P7_lead.md`).
    // Never silently skip `consumed_by_bead` or bead `UA-*` reference checks when no catalog exists.
    let beads_scan = match load_bead_catalog(repo_root, options.require_beads_jsonl) {
        Ok(scan) => Some(scan),
        Err(finding) => {
            findings.push(finding);
            None
        }
    };

    // 2. Per-row validation (unique/non-tombstoned ids, expanded multi-id, repo allowlist,
    //    priority, fallback, needed, M0/M1 consumed_by_bead, citation file:line, anchors,
    //    sibling-edit prohibition, PII check).
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut tombstoned_ids: BTreeSet<String> = BTreeSet::new();
    let mut active_ids: BTreeSet<String> = BTreeSet::new();
    let mut all_valid_ids: BTreeSet<String> = BTreeSet::new();
    let mut line_count_cache: BTreeMap<String, Option<usize>> = BTreeMap::new();
    let mut needed_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut verified_citations = 0usize;

    // Pre-collect tombstoned ids so tombstone reuse is detected regardless of row order.
    for row in &rows {
        if row.status == "tombstoned" && !row.id.is_empty() {
            tombstoned_ids.insert(row.id.clone());
        }
    }

    for (idx, row) in rows.iter().enumerate() {
        let row_label = if row.id.trim().is_empty() {
            format!("ask[{idx}]")
        } else {
            row.id.clone()
        };

        // PII sweep across row strings (INV-P10).
        check_row_pii(row, &row_label, &mut findings);

        // ID checks.
        if row.id.trim().is_empty() {
            findings.push(AskFinding::contract(
                "ask.id.missing",
                row_label.clone(),
                format!("ask[{idx}] is missing a non-empty 'id' field"),
                "assign a canonical single id like 'UA-FSIM-01'",
            ));
        } else if is_unexpanded_multi_id(&row.id) {
            findings.push(AskFinding::contract(
                "ask.id.unexpanded",
                row_label.clone(),
                format!(
                    "multi-id shorthand '{}' must be expanded to one [[ask]] row per id",
                    row.id
                ),
                "expand multi-id rows (e.g. 04/10/11/16, 12/13) into one row per id with identical fields",
            ));
        } else if !is_valid_ask_id(&row.id) {
            findings.push(AskFinding::contract(
                "ask.id.format",
                row_label.clone(),
                format!(
                    "ask id '{}' does not match canonical pattern UA-[A-Z]+-[0-9]+[a-z]?",
                    row.id
                ),
                "use canonical ask id syntax such as 'UA-FSIM-01', 'UA-FSIM-25a', or 'UA-AS-1'",
            ));
        } else if !seen_ids.insert(row.id.clone()) {
            if tombstoned_ids.contains(&row.id) {
                findings.push(AskFinding::contract(
                    "ask.id.tombstone_reused",
                    row_label.clone(),
                    format!(
                        "ask id '{}' reuses a tombstoned id; ask ids are append-only and never reused",
                        row.id
                    ),
                    "mint a fresh unused ask id and keep the tombstoned row immutable",
                ));
            } else {
                findings.push(AskFinding::contract(
                    "ask.id.duplicate",
                    row_label.clone(),
                    format!(
                        "duplicate ask id '{}' in registries/upstream_asks.toml",
                        row.id
                    ),
                    "remove or renumber the duplicate [[ask]] entry so every id is unique",
                ));
            }
        } else {
            all_valid_ids.insert(row.id.clone());
        }

        // Status & milestone checks.
        let parsed_status = RowStatus::parse(&row.status);
        if parsed_status.is_none() {
            findings.push(AskFinding::contract(
                "ask.status.valid",
                row_label.clone(),
                format!(
                    "invalid status '{}'; expected active, tombstoned, or proposed",
                    row.status
                ),
                "set status = \"active\" (or \"tombstoned\" with superseded_by)",
            ));
        }
        if parsed_status == Some(RowStatus::Tombstoned)
            && row
                .superseded_by
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
        {
            findings.push(AskFinding::contract(
                "ask.tombstone.superseded_by",
                row_label.clone(),
                "tombstoned ask row must set non-empty 'superseded_by'",
                "set superseded_by = \"<new-id or resolution>\" on tombstoned rows",
            ));
        }
        if Milestone::parse(&row.milestone).is_none() {
            findings.push(AskFinding::contract(
                "ask.milestone.valid",
                row_label.clone(),
                format!("invalid milestone '{}'; expected M0..M4", row.milestone),
                "set milestone to one of M0, M1, M2, M3, M4",
            ));
        }

        if parsed_status == Some(RowStatus::Active) && !row.id.is_empty() {
            active_ids.insert(row.id.clone());
        }

        // Target repo allowlist.
        if !KNOWN_TARGET_REPOS.contains(&row.repo.as_str()) {
            findings.push(AskFinding::contract(
                "ask.repo.unknown",
                row_label.clone(),
                format!(
                    "unknown target repo '{}'; expected one of: {}",
                    row.repo,
                    KNOWN_TARGET_REPOS.join(", ")
                ),
                "use a registered sibling repo name from plan §31.6/§33.11 or franken-stack.lock",
            ));
        }

        // Content (`what`), priority, fallback, needed, M0/M1 bead ref.
        if row.what.trim().is_empty() {
            findings.push(AskFinding::contract(
                "ask.what.empty",
                row_label.clone(),
                "ask row has empty 'what' description",
                "describe the concrete upstream deliverable needed from the sibling repo",
            ));
        }
        if !VALID_PRIORITIES.contains(&row.priority.as_str()) {
            findings.push(AskFinding::contract(
                "ask.priority.invalid",
                row_label.clone(),
                format!(
                    "invalid priority '{}'; expected one of {}",
                    row.priority,
                    VALID_PRIORITIES.join(", ")
                ),
                "set priority to one of P0, P1, P2, P3, or prop.",
            ));
        }
        if !is_concrete_fallback(&row.fallback) {
            findings.push(AskFinding::contract(
                "ask.fallback.empty",
                row_label.clone(),
                format!(
                    "ask row '{}' lacks a concrete fail-closed local fallback (got '{}') [ADR-UA-01]",
                    row_label, row.fallback
                ),
                "provide a concrete local fallback path FDC executes until the ask lands (ADR-UA-01)",
            ));
        }

        match row.needed {
            None => {
                findings.push(AskFinding::contract(
                    "ask.needed.invalid",
                    row_label.clone(),
                    format!(
                        "invalid needed-by milestone '{}'; expected M0..M4, real, or none",
                        row.needed_raw
                    ),
                    "set needed to one of M0, M1, M2, M3, M4, real, or none",
                ));
            }
            Some(needed) => {
                if parsed_status == Some(RowStatus::Active) {
                    *needed_counts.entry(needed.as_str().to_owned()).or_insert(0) += 1;
                }
                if parsed_status == Some(RowStatus::Active) && needed.is_m0_or_m1() {
                    match row.consumed_by_bead.as_deref().map(str::trim) {
                        None | Some("") => {
                            findings.push(AskFinding::contract(
                                "ask.needed_m0_m1.missing_bead",
                                row_label.clone(),
                                format!(
                                    "row '{}' has needed='{}' and must set 'consumed_by_bead' naming the bead that consumes its fallback",
                                    row_label, needed
                                ),
                                "add consumed_by_bead = \"BD-NNN\" naming the M0/M1 bead consuming this fallback",
                            ));
                        }
                        Some(bead_ref) if !is_valid_bead_ref(bead_ref) => {
                            findings.push(AskFinding::contract(
                                "ask.needed_m0_m1.missing_bead",
                                row_label.clone(),
                                format!(
                                    "row '{}' has invalid consumed_by_bead='{}' (expected BD-<digits> or fdc-...)",
                                    row_label, bead_ref
                                ),
                                "set consumed_by_bead to a valid bead identifier such as 'BD-020'",
                            ));
                        }
                        Some(bead_ref) => {
                            if let Some(ref scan) = beads_scan
                                && !scan.bead_ids.contains(bead_ref)
                            {
                                findings.push(AskFinding::contract(
                                    "ask.needed_m0_m1.missing_bead",
                                    row_label.clone(),
                                    format!(
                                        "row '{}' cites consumed_by_bead='{}' which does not exist in {} ({})",
                                        row_label, bead_ref, scan.path_label, scan.source
                                    ),
                                    "set consumed_by_bead to an existing bead id from the bead catalog",
                                ));
                            }
                        }
                    }
                }
            }
        }

        // Citation verification: `<repo-relative-file>:<1-based-line>`.
        match row.citation.as_deref().map(str::trim) {
            None | Some("") => {
                findings.push(AskFinding::contract(
                    "ask.citation.missing",
                    row_label.clone(),
                    format!(
                        "ask row '{}' is missing required 'citation' (<file>:<line> in this repo)",
                        row_label
                    ),
                    "add citation = \"<repo-relative-file>:<line>\" pointing to the line that needs this ask",
                ));
            }
            Some(cit_raw) => match AskCitation::parse(cit_raw) {
                Err(reason) => {
                    findings.push(AskFinding::contract(
                        "ask.citation.invalid",
                        row_label.clone(),
                        reason,
                        "format citation as '<repo-relative-file>:<1-based-line>'",
                    ));
                }
                Ok(cit) => {
                    let line_count = *line_count_cache
                        .entry(cit.file.clone())
                        .or_insert_with(|| count_file_lines(&repo_root.join(&cit.file)));
                    match line_count {
                        None => {
                            findings.push(AskFinding::contract(
                                "ask.citation.file_missing",
                                row_label.clone(),
                                format!(
                                    "citation '{}' references nonexistent file '{}'",
                                    cit_raw, cit.file
                                ),
                                "cite an existing file and line in this repository",
                            ));
                        }
                        Some(total_lines) if cit.line > total_lines => {
                            findings.push(AskFinding::contract(
                                "ask.citation.line_out_of_range",
                                row_label.clone(),
                                format!(
                                    "citation '{}' exceeds line count {} of '{}'",
                                    cit_raw, total_lines, cit.file
                                ),
                                "update citation line number to an in-range 1-based line in the cited file",
                            ));
                        }
                        Some(_) => {
                            verified_citations += 1;
                        }
                    }
                }
            },
        }

        // Plan anchors required on active rows.
        if parsed_status == Some(RowStatus::Active) && row.anchors.is_empty() {
            findings.push(AskFinding::contract(
                "ask.anchors.missing",
                row_label.clone(),
                format!(
                    "ask row '{}' is missing non-empty 'anchors' array",
                    row_label
                ),
                "add anchors = [\"§31.6\", ...] citing the owning plan section or invariant",
            ));
        }

        // INV-UA-1: no row may propose editing/patching/forking/pushing to a sibling repository.
        if let Some(reason) =
            proposes_sibling_edit(&row.what).or_else(|| proposes_sibling_edit(&row.fallback))
        {
            findings.push(AskFinding::contract(
                "ask.sibling_edit.forbidden",
                row_label.clone(),
                format!(
                    "ask row '{}' violates INV-UA-1 ({reason}); sibling repositories are strictly read-only",
                    row_label
                ),
                "replace any sibling edit/patch/fork language with a read-only local fallback inside FDC",
            ));
        }
    }

    // 3. Seed completeness check (plan §31.6 / §33.11 required rows).
    for &required_id in REQUIRED_SEED_IDS {
        if !active_ids.contains(required_id) {
            findings.push(AskFinding::contract(
                "ask.seed.completeness",
                required_id,
                format!(
                    "required canonical seed row '{required_id}' from plan §31.6/§33.11 is missing or inactive"
                ),
                "restore the canonical seed row verbatim from plan §31.6 or §33.11",
            ));
        }
    }

    // 4. Cross-repo dangling UA-* reference check (registries, stack lock, receipts, crates, closures, beads).
    let code_refs = collect_code_ask_references(repo_root);
    let mut code_external_refs = 0usize;
    for (ask_ref, source_loc) in &code_refs {
        if !all_valid_ids.contains(ask_ref) {
            findings.push(AskFinding::contract(
                "ask.ref.dangling",
                ask_ref.clone(),
                format!(
                    "dangling upstream-ask reference '{ask_ref}' in '{source_loc}' has no row in registries/upstream_asks.toml"
                ),
                "register the referenced ask in registries/upstream_asks.toml or fix the typo",
            ));
        } else {
            code_external_refs += 1;
        }
    }

    let mut bead_external_refs = 0usize;
    if let Some(ref scan) = beads_scan {
        for (ask_ref, source_loc) in &scan.ask_refs {
            if !all_valid_ids.contains(ask_ref) {
                findings.push(AskFinding::contract(
                    "ask.ref.dangling",
                    ask_ref.clone(),
                    format!(
                        "dangling upstream-ask reference '{ask_ref}' in '{source_loc}' has no row in registries/upstream_asks.toml"
                    ),
                    "register the referenced ask in registries/upstream_asks.toml or fix the typo",
                ));
            } else {
                bead_external_refs += 1;
            }
        }
    }
    let verified_external_refs = code_external_refs + bead_external_refs;

    let (bead_catalog_source, bead_catalog_count) = match &beads_scan {
        Some(scan) => (scan.source.to_owned(), scan.bead_ids.len()),
        None => ("unavailable".to_owned(), 0),
    };

    trace.push(AskTraceEvent {
        stage: "verify_complete".to_owned(),
        ask_id: "FMT-ASK-1".to_owned(),
        digest: computed_digest.clone(),
        detail: format!(
            "active={} citations={} bead_catalog={}({}) code_refs={} bead_refs={} findings={}",
            active_ids.len(),
            verified_citations,
            bead_catalog_source,
            bead_catalog_count,
            code_external_refs,
            bead_external_refs,
            findings.len()
        ),
    });

    if !findings.is_empty() {
        return Err(findings);
    }

    Ok(AsksCheckReport {
        format: meta_format,
        owner: meta_owner,
        digest: computed_digest,
        total_asks: rows.len(),
        active_asks: active_ids.len(),
        tombstoned_asks: tombstoned_ids.len(),
        verified_citations,
        bead_catalog_source,
        bead_catalog_count,
        code_external_refs,
        bead_external_refs,
        verified_external_refs,
        needed_counts,
        trace,
    })
}

/// Validate `registries/upstream_asks.toml` (fail-closed) and list active rows,
/// optionally filtered to those needed at or before `needed_by`.
pub fn list_asks(
    repo_root: &Path,
    needed_by: Option<NeededBy>,
) -> Result<AsksListReport, Vec<AskFinding>> {
    let report = check_asks(repo_root)?;
    let (_doc, rows) = parse_asks_file(&repo_root.join(UPSTREAM_ASKS_RELPATH))?;
    let mut matched: Vec<AskRow> = match needed_by {
        Some(ceiling) => filter_asks_needed_by(&rows, ceiling)
            .into_iter()
            .cloned()
            .collect(),
        None => {
            let mut active: Vec<AskRow> =
                rows.into_iter().filter(|r| r.status == "active").collect();
            active.sort_by(|a, b| a.id.cmp(&b.id));
            active
        }
    };
    matched.sort_by(|a, b| a.id.cmp(&b.id));
    let ids = matched.iter().map(|r| r.id.clone()).collect();
    Ok(AsksListReport {
        filter_needed_by: needed_by.map(|n| n.as_str().to_owned()),
        digest: report.digest,
        total_matched: matched.len(),
        ids,
        rows: matched,
    })
}

// ---------------------------------------------------------------------------
// Planted negative defect harness (isolated temp copy; live repo untouched)
// ---------------------------------------------------------------------------

/// Run a planted negative defect check (`xtask asks --planted <kind>`) on an isolated
/// temporary copy of the registry and its cited files. Returns `(exit_code, stdout, stderr)`.
///
/// The planted copy's `[meta].digest` is re-stamped after mutation so the exact semantic
/// rule under test fires cleanly without stale-digest masking.
pub fn run_planted_asks_check(repo_root: &Path, kind: &str) -> (i32, String, String) {
    if !PLANTED_DEFECT_KINDS.contains(&kind) {
        let msg = format!(
            "unknown --planted kind '{kind}'; expected one of: {}",
            PLANTED_DEFECT_KINDS.join(", ")
        );
        return (2, String::new(), format!("{msg}\n"));
    }

    let sandbox = match TempSandbox::new(kind) {
        Ok(s) => s,
        Err(err) => return (5, String::new(), format!("planted sandbox error: {err}\n")),
    };

    if let Err(err) = stage_asks_sandbox(repo_root, sandbox.path()) {
        return (5, String::new(), format!("planted staging error: {err}\n"));
    }

    let asks_path = sandbox.path().join(UPSTREAM_ASKS_RELPATH);
    let raw = match fs::read_to_string(&asks_path) {
        Ok(s) => s,
        Err(e) => return (5, String::new(), format!("read sandbox asks: {e}\n")),
    };

    let mutated = match plant_defect_in_sandbox(sandbox.path(), &raw, kind) {
        Ok(s) => s,
        Err(err) => {
            return (
                5,
                String::new(),
                format!("plant defect '{kind}' failed: {err}\n"),
            );
        }
    };

    if let Err(err) = write_with_restamped_digest(&asks_path, &mutated) {
        return (
            5,
            String::new(),
            format!("restamp planted asks failed: {err}\n"),
        );
    }

    match check_asks(sandbox.path()) {
        Ok(_) => (
            8,
            format!(
                "{{\"ok\":false,\"planted_kind\":\"{kind}\",\"refusal_code\":\"FDCARE-REF-526\",\"rule\":\"ask.planted.undetected\",\"row_id\":\"<none>\",\"refusal_fix\":\"fix xtask::asks linter to catch planted defect '{kind}'\",\"detail\":\"planted defect '{kind}' unexpectedly passed\"}}"
            ),
            format!("ERROR: planted defect '{kind}' was not detected by check_asks\n"),
        ),
        Err(findings) => {
            let exit_code = findings.iter().map(|f| f.exit_code).max().unwrap_or(8);
            let json = render_findings_json(&findings, Some(kind));
            let stderr = match findings.first() {
                Some(primary) => format!("planted({kind}): {primary}\n"),
                None => format!("planted({kind}): check_asks returned empty error list\n"),
            };
            (exit_code, format!("{json}\n"), stderr)
        }
    }
}

fn plant_defect_in_sandbox(sandbox_root: &Path, raw: &str, kind: &str) -> Result<String, String> {
    let mut out = raw.to_owned();
    match kind {
        "missing-fallback" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-FSIM-91\"\n\
                 repo = \"frankensim\"\n\
                 what = \"planted ask with empty fallback\"\n\
                 priority = \"P1\"\n\
                 fallback = \"\"\n\
                 needed = \"M2\"\n\
                 citation = \"planning/plan_parts/P5A.md:884\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "bad-milestone" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-FSIM-92\"\n\
                 repo = \"frankensim\"\n\
                 what = \"planted ask with invalid needed milestone\"\n\
                 priority = \"P1\"\n\
                 fallback = \"local downstream pack in data/matdb/fdcare-v1\"\n\
                 needed = \"M9\"\n\
                 citation = \"planning/plan_parts/P5A.md:884\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "duplicate-id" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-AS-1\"\n\
                 repo = \"asupersync\"\n\
                 what = \"planted duplicate UA-AS-1 row\"\n\
                 priority = \"P0\"\n\
                 fallback = \"explicit service-handle passing (INV-CX-5)\"\n\
                 needed = \"none\"\n\
                 citation = \"crates/fdcare-runtime/src/sec.rs:109\"\n\
                 anchors = [\"§33.11\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "unexpanded-multi-id" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-FSIM-94/95\"\n\
                 repo = \"frankensim\"\n\
                 what = \"planted unexpanded multi-id shorthand row\"\n\
                 priority = \"P2\"\n\
                 fallback = \"local downstream pack in data/matdb/fdcare-v1\"\n\
                 needed = \"none\"\n\
                 citation = \"planning/plan_parts/P5A.md:891\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "missing-citation" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-FSIM-93\"\n\
                 repo = \"frankensim\"\n\
                 what = \"planted ask missing file:line citation\"\n\
                 priority = \"P1\"\n\
                 fallback = \"local downstream pack in data/matdb/fdcare-v1\"\n\
                 needed = \"none\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "bad-citation-line" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-FSIM-96\"\n\
                 repo = \"frankensim\"\n\
                 what = \"planted ask with out-of-range citation line\"\n\
                 priority = \"P1\"\n\
                 fallback = \"local downstream pack in data/matdb/fdcare-v1\"\n\
                 needed = \"none\"\n\
                 citation = \"rust-toolchain.toml:99999\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "unknown-repo" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-SPEC-97\"\n\
                 repo = \"unknown_sibling_repo\"\n\
                 what = \"planted ask targeting an unknown sibling repository\"\n\
                 priority = \"P2\"\n\
                 fallback = \"local FDC module without external dependency\"\n\
                 needed = \"none\"\n\
                 citation = \"planning/plan_parts/P5A.md:1553\"\n\
                 anchors = [\"§33.11\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "missing-m0-bead" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-SUITE-98\"\n\
                 repo = \"suite owners\"\n\
                 what = \"planted M1 ask missing consumed_by_bead\"\n\
                 priority = \"P1\"\n\
                 fallback = \"local M1 closure fallback\"\n\
                 needed = \"M1\"\n\
                 citation = \"rust-toolchain.toml:4\"\n\
                 anchors = [\"§33.11\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "sibling-edit" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-FSIM-99\"\n\
                 repo = \"frankensim\"\n\
                 what = \"edit frankensim directly to add refractory cards\"\n\
                 priority = \"P1\"\n\
                 fallback = \"patch frankensim in place and git push to sibling\"\n\
                 needed = \"none\"\n\
                 citation = \"planning/plan_parts/P5A.md:884\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "dangling-ref" => {
            let lifts_path = sandbox_root.join("registries/lifts.toml");
            let mut lifts_raw = fs::read_to_string(&lifts_path).unwrap_or_default();
            lifts_raw.push_str("\n# planted dangling ask reference: UA-FSIM-999\n");
            if let Some(parent) = lifts_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::write(&lifts_path, lifts_raw).map_err(|e| e.to_string())?;
        }
        "tombstone-reused" => {
            out.push_str(
                "\n[[ask]]\n\
                 id = \"UA-FSIM-90\"\n\
                 repo = \"frankensim\"\n\
                 what = \"retired ask tombstoned cleanly\"\n\
                 priority = \"P3\"\n\
                 fallback = \"local downstream pack in data/matdb/fdcare-v1\"\n\
                 needed = \"none\"\n\
                 citation = \"planning/plan_parts/P5A.md:884\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"tombstoned\"\n\
                 superseded_by = \"UA-FSIM-01\"\n\
                 milestone = \"M0\"\n\
                 \n\
                 [[ask]]\n\
                 id = \"UA-FSIM-90\"\n\
                 repo = \"frankensim\"\n\
                 what = \"planted reuse of tombstoned id\"\n\
                 priority = \"P2\"\n\
                 fallback = \"local downstream pack in data/matdb/fdcare-v1\"\n\
                 needed = \"none\"\n\
                 citation = \"planning/plan_parts/P5A.md:884\"\n\
                 anchors = [\"§31.6\"]\n\
                 status = \"active\"\n\
                 milestone = \"M0\"\n",
            );
        }
        "missing-beads-catalog" => {
            // Remove staged bead catalogs so fail-closed ask.beads_catalog.unavailable fires.
            let _ = fs::remove_file(sandbox_root.join(".beads/issues.jsonl"));
            let _ = fs::remove_file(sandbox_root.join("planning/plan_parts/P7_lead.md"));
        }
        other => return Err(format!("unsupported planted kind '{other}'")),
    }
    Ok(out)
}

fn write_with_restamped_digest(path: &Path, toml_text: &str) -> Result<(), String> {
    let doc = parse_toml(toml_text).map_err(|e| format!("parse mutated asks TOML: {e}"))?;
    let new_digest = canonical_digest(&doc).to_hex();
    let mut updated = String::with_capacity(toml_text.len() + 16);
    let mut replaced = false;
    for line in toml_text.lines() {
        if !replaced && line.trim_start().starts_with("digest = \"") {
            updated.push_str(&format!("digest = \"{new_digest}\"\n"));
            replaced = true;
        } else {
            updated.push_str(line);
            updated.push('\n');
        }
    }
    if !replaced {
        return Err("could not locate [meta] digest line to restamp".to_owned());
    }
    fs::write(path, updated).map_err(|e| format!("write restamped asks TOML: {e}"))
}

fn stage_asks_sandbox(repo_root: &Path, sandbox_root: &Path) -> Result<(), String> {
    let asks_src = repo_root.join(UPSTREAM_ASKS_RELPATH);
    let (_doc, rows) = parse_asks_file(&asks_src).map_err(|errs| {
        errs.into_iter()
            .map(|e| e.to_string())
            .collect::<Vec<_>>()
            .join("; ")
    })?;

    copy_rel_file(repo_root, sandbox_root, UPSTREAM_ASKS_RELPATH)?;
    if repo_root.join("registries/lifts.toml").is_file() {
        copy_rel_file(repo_root, sandbox_root, "registries/lifts.toml")?;
    }
    if repo_root.join("franken-stack.lock").is_file() {
        copy_rel_file(repo_root, sandbox_root, "franken-stack.lock")?;
    }
    if repo_root.join("rust-toolchain.toml").is_file() {
        copy_rel_file(repo_root, sandbox_root, "rust-toolchain.toml")?;
    }

    let mut copied: BTreeSet<String> = BTreeSet::new();
    for row in &rows {
        if let Some(cit_raw) = row.citation.as_deref()
            && let Ok(cit) = AskCitation::parse(cit_raw)
            && copied.insert(cit.file.clone())
            && repo_root.join(&cit.file).is_file()
        {
            copy_rel_file(repo_root, sandbox_root, &cit.file)?;
        }
    }

    // Stage a minimal deterministic bead catalog containing the M0/M1 fallback-consuming beads
    // so planted-defect sandboxes exercise the real fail-closed bead catalog path cleanly.
    let beads_dir = sandbox_root.join(".beads");
    fs::create_dir_all(&beads_dir)
        .map_err(|e| format!("create dir '{}': {e}", beads_dir.display()))?;
    let planted_beads = concat!(
        "{\"id\":\"fdc-program-upi.1.21\",\"external_ref\":\"BD-020\",\"title\":\"BD-020: Stack lock and closures\",\"description\":\"Consumes UA-SUITE-1 fallback\"}\n",
        "{\"id\":\"fdc-program-upi.1.25\",\"external_ref\":\"BD-024\",\"title\":\"BD-024: Upstream-ask register\",\"description\":\"Registers UA-AS-1 and UA-FSIM-01\"}\n",
    );
    fs::write(beads_dir.join("issues.jsonl"), planted_beads)
        .map_err(|e| format!("write sandbox .beads/issues.jsonl: {e}"))?;

    Ok(())
}

fn copy_rel_file(repo_root: &Path, sandbox_root: &Path, rel: &str) -> Result<(), String> {
    let src = repo_root.join(rel);
    let dst = sandbox_root.join(rel);
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("create dir '{}': {e}", parent.display()))?;
    }
    fs::copy(&src, &dst)
        .map_err(|e| format!("copy '{}' -> '{}': {e}", src.display(), dst.display()))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// CLI entry point (`xtask asks ...`)
// ---------------------------------------------------------------------------

/// Execute `xtask asks [check|list] [--needed-by <Mk|real|none>] [--planted <kind>] [--require-beads-jsonl] [--json]`.
///
/// Returns `(exit_code, stdout, stderr)` for uniform CLI and in-process e2e execution.
pub fn execute_asks_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let mut mode = "check";
    let mut json_output = false;
    let mut require_beads_jsonl = false;
    let mut needed_by_arg: Option<String> = None;
    let mut planted_arg: Option<String> = None;

    let mut i = 0;
    if let Some(first) = args.first().map(String::as_str) {
        match first {
            "-h" | "--help" | "help" => {
                return (0, format!("{}\n", asks_usage()), String::new());
            }
            "check" => {
                mode = "check";
                i = 1;
            }
            "list" => {
                mode = "list";
                i = 1;
            }
            _ => {}
        }
    }

    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => {
                return (0, format!("{}\n", asks_usage()), String::new());
            }
            "--json" => {
                json_output = true;
                i += 1;
            }
            "--require-beads-jsonl" => {
                require_beads_jsonl = true;
                i += 1;
            }
            "--needed-by" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        "missing value for --needed-by (expected M0..M4, real, or none)\n"
                            .to_owned(),
                    );
                };
                needed_by_arg = Some(val.clone());
                mode = "list";
                i += 2;
            }
            "--planted" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        format!(
                            "missing value for --planted (expected one of: {})\n",
                            PLANTED_DEFECT_KINDS.join(", ")
                        ),
                    );
                };
                planted_arg = Some(val.clone());
                i += 2;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!(
                        "unknown argument '{other}' for `xtask asks`\n{}\n",
                        asks_usage()
                    ),
                );
            }
        }
    }

    if let Some(kind) = planted_arg {
        let (code, stdout, stderr) = run_planted_asks_check(repo_root, &kind);
        if json_output {
            return (code, stdout, String::new());
        }
        return (code, String::new(), stderr);
    }

    let check_opts = AsksCheckOptions {
        require_beads_jsonl,
    };

    match mode {
        "check" => match check_asks_with_options(repo_root, &check_opts) {
            Ok(report) => {
                if json_output {
                    (0, format!("{}\n", report.to_json()), String::new())
                } else {
                    (
                        0,
                        format!(
                            "ok: asks check (format={}, active={}, citations={}, bead_catalog={}({}), code_refs={}, bead_refs={}, digest={})\n",
                            report.format,
                            report.active_asks,
                            report.verified_citations,
                            report.bead_catalog_source,
                            report.bead_catalog_count,
                            report.code_external_refs,
                            report.bead_external_refs,
                            report.digest
                        ),
                        String::new(),
                    )
                }
            }
            Err(findings) => {
                let exit_code = findings.iter().map(|f| f.exit_code).max().unwrap_or(8);
                if json_output {
                    (
                        exit_code,
                        format!("{}\n", render_findings_json(&findings, None)),
                        String::new(),
                    )
                } else {
                    let mut err = String::new();
                    for f in &findings {
                        err.push_str(&f.to_string());
                        err.push('\n');
                    }
                    (exit_code, String::new(), err)
                }
            }
        },
        "list" => {
            let ceiling = match needed_by_arg.as_deref() {
                None => None,
                Some(raw) => match NeededBy::parse(raw) {
                    Some(parsed) => Some(parsed),
                    None => {
                        let finding = AskFinding::contract(
                            "ask.needed.invalid",
                            "<cli>",
                            format!(
                                "invalid --needed-by '{raw}'; expected M0, M1, M2, M3, M4, real, or none"
                            ),
                            "pass --needed-by with one of M0, M1, M2, M3, M4, real, or none",
                        );
                        if json_output {
                            return (
                                2,
                                format!("{}\n", render_findings_json(&[finding], None)),
                                String::new(),
                            );
                        }
                        return (2, String::new(), format!("{finding}\n"));
                    }
                },
            };
            match list_asks(repo_root, ceiling) {
                Ok(report) => {
                    if json_output {
                        (0, format!("{}\n", report.to_json()), String::new())
                    } else {
                        let mut out = String::new();
                        for row in &report.rows {
                            out.push_str(&format!(
                                "{}\t{}\t{}\t{}\t{}\t{}\n",
                                row.id,
                                row.repo,
                                row.priority,
                                row.needed_raw,
                                row.citation.as_deref().unwrap_or("-"),
                                row.fallback
                            ));
                        }
                        (0, out, String::new())
                    }
                }
                Err(findings) => {
                    let exit_code = findings.iter().map(|f| f.exit_code).max().unwrap_or(8);
                    if json_output {
                        (
                            exit_code,
                            format!("{}\n", render_findings_json(&findings, None)),
                            String::new(),
                        )
                    } else {
                        let mut err = String::new();
                        for f in &findings {
                            err.push_str(&f.to_string());
                            err.push('\n');
                        }
                        (exit_code, String::new(), err)
                    }
                }
            }
        }
        _ => (2, String::new(), format!("{}\n", asks_usage())),
    }
}

/// CLI usage help for `xtask asks`.
#[must_use]
pub fn asks_usage() -> &'static str {
    "Usage: xtask asks [check|list] [--needed-by <M0..M4|real|none>] [--planted <kind>] [--require-beads-jsonl] [--json]\n\
     Subcommands:\n\
       check                   Validate registries/upstream_asks.toml (FMT-ASK-1, ADR-UA-01, INV-UA-1)\n\
       list                    List active upstream asks (sorted by id; optional --needed-by filter)\n\
       --needed-by <horizon>   Shorthand for `list --needed-by <M0..M4|real|none>`\n\
       --require-beads-jsonl   Require .beads/issues.jsonl directly (refuse plan §41 fallback)\n\
       --planted <kind>        Run planted negative defect check on an isolated temp copy"
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn check_row_pii(row: &AskRow, row_label: &str, findings: &mut Vec<AskFinding>) {
    let fields: [(&str, &str); 7] = [
        ("id", &row.id),
        ("repo", &row.repo),
        ("what", &row.what),
        ("priority", &row.priority),
        ("fallback", &row.fallback),
        ("needed", &row.needed_raw),
        ("citation", row.citation.as_deref().unwrap_or("")),
    ];
    for (field, val) in fields {
        if !val.is_empty() && looks_like_pii_text(val) {
            findings.push(AskFinding::pii(
                row_label.to_owned(),
                format!("field '{field}' matches forbidden personal-data pattern (INV-P10)"),
            ));
        }
    }
}

fn count_file_lines(path: &Path) -> Option<usize> {
    let content = fs::read_to_string(path).ok()?;
    Some(content.lines().count())
}

struct BeadsScan {
    source: &'static str,
    path_label: &'static str,
    bead_ids: BTreeSet<String>,
    ask_refs: Vec<(String, String)>,
}

/// Load a non-empty bead catalog fail-closed.
///
/// 1. When `.beads/issues.jsonl` exists on disk, parse it; if unreadable or empty, fail closed
///    (`ask.beads_catalog.unavailable`) rather than silently falling back.
/// 2. When `.beads/issues.jsonl` does not exist and `require_beads_jsonl` is `false`, load the
///    canonical §41 bead catalog from `planning/plan_parts/P7_lead.md` (which is synced to `rch`
///    remote workers where `.beads/` is excluded from rsync) and label the source `"plan_p7_lead"`.
/// 3. If neither catalog exists (or if `require_beads_jsonl` is `true` and `.beads/issues.jsonl`
///    is absent), fail closed with `ask.beads_catalog.unavailable`.
fn load_bead_catalog(repo_root: &Path, require_beads_jsonl: bool) -> Result<BeadsScan, AskFinding> {
    let beads_path = repo_root.join(".beads/issues.jsonl");
    if beads_path.exists() {
        return scan_beads_jsonl(&beads_path);
    }
    if require_beads_jsonl {
        return Err(AskFinding::contract(
            "ask.beads_catalog.unavailable",
            "<beads>",
            "bead catalog '.beads/issues.jsonl' is absent and --require-beads-jsonl was set; bead_refs cannot be verified fail-closed",
            "ensure .beads/issues.jsonl is present and readable before running `xtask asks check --require-beads-jsonl`",
        ));
    }
    let plan_beads_path = repo_root.join("planning/plan_parts/P7_lead.md");
    if plan_beads_path.is_file() {
        return scan_plan_p7_lead(&plan_beads_path);
    }
    Err(AskFinding::contract(
        "ask.beads_catalog.unavailable",
        "<beads>",
        "bead catalog unavailable: neither '.beads/issues.jsonl' nor 'planning/plan_parts/P7_lead.md' exists; consumed_by_bead and bead UA-* references cannot be verified",
        "restore .beads/issues.jsonl (or planning/plan_parts/P7_lead.md) so bead references are verified fail-closed",
    ))
}

fn scan_beads_jsonl(path: &Path) -> Result<BeadsScan, AskFinding> {
    let content = fs::read_to_string(path).map_err(|e| {
        AskFinding::contract(
            "ask.beads_catalog.unavailable",
            "<beads>",
            format!("cannot read '.beads/issues.jsonl': {e}"),
            "ensure .beads/issues.jsonl is readable UTF-8",
        )
    })?;
    let mut bead_ids = BTreeSet::new();
    let mut ask_refs = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(id) = extract_json_string_field(trimmed, "id") {
            bead_ids.insert(id);
        }
        if let Some(ext) = extract_json_string_field(trimmed, "external_ref") {
            bead_ids.insert(ext);
        }
        // Scan immutable bead spec fields only (ignore mutable comments/close_reason so
        // bead hand-off notes naming planted test IDs never cause false positives).
        for field in ["title", "description", "acceptance_criteria"] {
            if let Some(val) = extract_json_string_field(trimmed, field) {
                for ask_id in extract_ask_id_refs(&val) {
                    ask_refs.push((ask_id, format!(".beads/issues.jsonl:{}", idx + 1)));
                }
            }
        }
    }
    if bead_ids.is_empty() {
        return Err(AskFinding::contract(
            "ask.beads_catalog.unavailable",
            "<beads>",
            "'.beads/issues.jsonl' parsed 0 bead ids; cannot verify consumed_by_bead fail-closed",
            "populate .beads/issues.jsonl with valid bead JSONL records",
        ));
    }
    Ok(BeadsScan {
        source: "beads_jsonl",
        path_label: ".beads/issues.jsonl",
        bead_ids,
        ask_refs,
    })
}

fn scan_plan_p7_lead(path: &Path) -> Result<BeadsScan, AskFinding> {
    let content = fs::read_to_string(path).map_err(|e| {
        AskFinding::contract(
            "ask.beads_catalog.unavailable",
            "<beads>",
            format!("cannot read 'planning/plan_parts/P7_lead.md': {e}"),
            "ensure planning/plan_parts/P7_lead.md or .beads/issues.jsonl is readable",
        )
    })?;
    let mut bead_ids = BTreeSet::new();
    let mut ask_refs = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        for bd_id in extract_bd_bead_ids(line) {
            bead_ids.insert(bd_id);
        }
        for ask_id in extract_ask_id_refs(line) {
            ask_refs.push((
                ask_id,
                format!("planning/plan_parts/P7_lead.md:{}", idx + 1),
            ));
        }
    }
    if bead_ids.is_empty() {
        return Err(AskFinding::contract(
            "ask.beads_catalog.unavailable",
            "<beads>",
            "'planning/plan_parts/P7_lead.md' contained 0 BD-NNN bead ids; cannot verify consumed_by_bead fail-closed",
            "restore .beads/issues.jsonl or planning/plan_parts/P7_lead.md §41 bead table",
        ));
    }
    Ok(BeadsScan {
        source: "plan_p7_lead",
        path_label: "planning/plan_parts/P7_lead.md",
        bead_ids,
        ask_refs,
    })
}

fn extract_bd_bead_ids(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 <= bytes.len() {
        if bytes[i] == b'B' && bytes[i + 1] == b'D' && bytes[i + 2] == b'-' {
            let left_ok = i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'-'
                    || bytes[i - 1] == b'_');
            if left_ok {
                let mut j = i + 3;
                let dig_start = j;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if j > dig_start {
                    let right_ok =
                        j == bytes.len() || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_');
                    if right_ok {
                        out.push(text[i..j].to_owned());
                        i = j;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

/// Fast zero-dependency extractor for a top-level string field inside a single-line JSON object.
fn extract_json_string_field(line: &str, key: &str) -> Option<String> {
    let key_pat = format!("\"{key}\":");
    let after_colon = line.find(&key_pat)? + key_pat.len();
    let bytes = line.as_bytes();
    let mut i = after_colon;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    let mut out = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return Some(out),
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    return None;
                }
                match bytes[i] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000c}'),
                    b'u' if i + 4 < bytes.len()
                        && line.is_char_boundary(i + 1)
                        && line.is_char_boundary(i + 5) =>
                    {
                        let hex = &line[i + 1..i + 5];
                        if let Ok(cp) = u32::from_str_radix(hex, 16)
                            && let Some(ch) = char::from_u32(cp)
                        {
                            out.push(ch);
                        }
                        i += 4;
                    }
                    other => out.push(other as char),
                }
            }
            other => {
                if other < 0x80 {
                    out.push(other as char);
                } else {
                    let ch = line[i..].chars().next()?;
                    out.push(ch);
                    i += ch.len_utf8();
                    continue;
                }
            }
        }
        i += 1;
    }
    None
}

fn collect_code_ask_references(repo_root: &Path) -> Vec<(String, String)> {
    let mut refs = Vec::new();
    let mut files_to_scan: Vec<PathBuf> = Vec::new();

    // 1. All registries/*.toml except upstream_asks.toml itself.
    let reg_dir = repo_root.join("registries");
    if let Ok(entries) = fs::read_dir(&reg_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("toml")
                && p.file_name().and_then(|n| n.to_str()) != Some("upstream_asks.toml")
            {
                files_to_scan.push(p);
            }
        }
    }

    // 2. Stack lock & origin receipts.
    let stack_lock = repo_root.join("franken-stack.lock");
    if stack_lock.is_file() {
        files_to_scan.push(stack_lock);
    }
    let receipts_dir = repo_root.join("origin_archive/receipts");
    if let Ok(entries) = fs::read_dir(&receipts_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("toml") {
                files_to_scan.push(p);
            }
        }
    }

    // 3. Crates and closures manifests, contracts, and source files.
    for root_dir in ["crates", "closures"] {
        collect_source_files_recursive(&repo_root.join(root_dir), &mut files_to_scan);
    }

    files_to_scan.sort();
    for file_path in files_to_scan {
        let Ok(content) = fs::read_to_string(&file_path) else {
            continue;
        };
        let rel = file_path
            .strip_prefix(repo_root)
            .unwrap_or(&file_path)
            .to_string_lossy()
            .replace('\\', "/");
        for (idx, line) in content.lines().enumerate() {
            for ask_id in extract_ask_id_refs(line) {
                refs.push((ask_id, format!("{rel}:{}", idx + 1)));
            }
        }
    }

    refs
}

fn collect_source_files_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if p.is_dir() {
            if matches!(name_str.as_ref(), "target" | ".git" | "tests") {
                continue;
            }
            collect_source_files_recursive(&p, out);
        } else if matches!(name_str.as_ref(), "Cargo.toml" | "CONTRACT.md")
            || p.extension().and_then(|e| e.to_str()) == Some("rs")
        {
            out.push(p);
        }
    }
}

fn render_findings_json(findings: &[AskFinding], planted_kind: Option<&str>) -> String {
    let fallback_finding = AskFinding::contract(
        "ask.unknown",
        "<none>",
        "no findings reported",
        "inspect registries/upstream_asks.toml",
    );
    let primary = findings.first().unwrap_or(&fallback_finding);
    let mut out = String::with_capacity(384);
    out.push_str("{\"ok\":false,\"refusal_code\":\"");
    push_json_escaped(&mut out, primary.refusal_code);
    out.push_str("\",\"exit_code\":");
    out.push_str(&primary.exit_code.to_string());
    out.push_str(",\"rule\":\"");
    push_json_escaped(&mut out, primary.rule);
    out.push_str("\",\"row_id\":\"");
    push_json_escaped(&mut out, &primary.row_id);
    out.push_str("\",\"detail\":\"");
    push_json_escaped(&mut out, &primary.detail);
    out.push_str("\",\"refusal_fix\":\"");
    push_json_escaped(&mut out, primary.fix);
    out.push('"');
    if let Some(kind) = planted_kind {
        out.push_str(",\"planted_kind\":\"");
        push_json_escaped(&mut out, kind);
        out.push('"');
    }
    out.push_str(",\"findings\":[");
    for (idx, f) in findings.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&f.to_json_object());
    }
    out.push_str("]}");
    out
}

fn push_json_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
}

struct TempSandbox {
    root: PathBuf,
}

impl TempSandbox {
    fn new(tag: &str) -> Result<Self, String> {
        let base = std::env::var_os("BUILD_SSD")
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let pid = std::process::id();
        let seq = SANDBOX_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = base.join(format!("fdcare-asks-planted-{tag}-{pid}-{seq}"));
        fs::create_dir_all(&root)
            .map_err(|e| format!("create sandbox '{}': {e}", root.display()))?;
        Ok(Self { root })
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

// ---------------------------------------------------------------------------
// Unit tests (`unit:xtask::asks`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::default_repo_root;

    #[test]
    fn live_upstream_asks_register_passes_all_checks_and_seed_rows() {
        let repo = default_repo_root();
        let report = check_asks(&repo).expect("live registries/upstream_asks.toml must pass");
        assert_eq!(report.format, UPSTREAM_ASKS_FORMAT);
        assert_eq!(report.owner, UPSTREAM_ASKS_OWNER);
        assert_eq!(
            report.total_asks, 62,
            "expected all 62 expanded §31.6/§33.11 rows"
        );
        assert_eq!(report.active_asks, 62);
        assert_eq!(report.tombstoned_asks, 0);
        assert_eq!(report.verified_citations, 62);
        assert!(
            report.bead_catalog_count >= 324,
            "expected >= 324 bead ids in live catalog ({}), got {}",
            report.bead_catalog_source,
            report.bead_catalog_count
        );
        assert!(
            report.code_external_refs >= 7,
            "expected >= 7 verified code/contract/receipt UA-* refs, got {}",
            report.code_external_refs
        );
        match report.bead_catalog_source.as_str() {
            "beads_jsonl" => assert!(
                report.bead_external_refs >= 19,
                "expected >= 19 bead UA-* refs from .beads/issues.jsonl, got {}",
                report.bead_external_refs
            ),
            "plan_p7_lead" => assert_eq!(
                report.bead_external_refs, 7,
                "expected exact 7 UA-* ref occurrences in planning/plan_parts/P7_lead.md"
            ),
            other => panic!("unexpected bead_catalog_source '{other}'"),
        }
        assert_eq!(
            report.verified_external_refs,
            report.code_external_refs + report.bead_external_refs
        );
        assert_eq!(report.digest.len(), 64);
        assert!(!report.trace.is_empty());

        let json = report.to_json();
        assert!(json.contains("\"ok\":true"));
        assert!(json.contains("\"total_asks\":62"));
        assert!(json.contains("\"bead_catalog_source\":"));
    }

    #[test]
    fn temp_repo_fixture_verifies_exact_code_and_bead_ref_counts() {
        let repo = default_repo_root();
        let sandbox = TempSandbox::new("exact-counts").expect("sandbox");
        stage_asks_sandbox(&repo, sandbox.path()).expect("stage");
        copy_rel_file(&repo, sandbox.path(), "closures/ingest/CONTRACT.md")
            .expect("copy ingest CONTRACT.md");

        // Plant a self-contained `.beads/issues.jsonl` completely independent of what rch syncs:
        // 3 beads (6 ids: id + external_ref) referencing exactly 5 UA-* occurrences across specs.
        let planted_beads = concat!(
            "{\"id\":\"fdc-fix-1\",\"external_ref\":\"BD-020\",\"title\":\"Stack lock\",\"description\":\"Consumes UA-SUITE-1 and tracks UA-AS-1\"}\n",
            "{\"id\":\"fdc-fix-2\",\"external_ref\":\"BD-024\",\"title\":\"Upstream asks\",\"description\":\"Seeds UA-FSIM-01\"}\n",
            "{\"id\":\"fdc-fix-3\",\"external_ref\":\"BD-050\",\"title\":\"Accounting\",\"acceptance_criteria\":\"Covers UA-FA-04 and UA-FSQL-1\"}\n",
        );
        fs::write(sandbox.path().join(".beads/issues.jsonl"), planted_beads)
            .expect("write planted issues.jsonl");

        let report = check_asks_with_options(
            sandbox.path(),
            &AsksCheckOptions {
                require_beads_jsonl: true,
            },
        )
        .expect("self-contained fixture must pass");

        assert_eq!(report.total_asks, 62);
        assert_eq!(report.active_asks, 62);
        assert_eq!(report.verified_citations, 62);
        assert_eq!(report.bead_catalog_source, "beads_jsonl");
        assert_eq!(report.bead_catalog_count, 6);
        assert_eq!(
            report.code_external_refs, 7,
            "4 in sec.rs + 1 in closures/ingest/CONTRACT.md + 2 in FD-FSIM-LIFT.toml"
        );
        assert_eq!(report.bead_external_refs, 5);
        assert_eq!(report.verified_external_refs, 12);
    }

    #[test]
    fn missing_or_empty_beads_catalog_fails_closed() {
        let repo = default_repo_root();
        let sandbox = TempSandbox::new("missing-beads").expect("sandbox");
        stage_asks_sandbox(&repo, sandbox.path()).expect("stage");

        // 1. Neither `.beads/issues.jsonl` nor `planning/plan_parts/P7_lead.md` exists -> fail closed!
        let _ = fs::remove_file(sandbox.path().join(".beads/issues.jsonl"));
        let errs = check_asks(sandbox.path())
            .expect_err("absent bead catalog must fail closed, never pass silently");
        assert!(
            errs.iter().any(|f| {
                f.rule == "ask.beads_catalog.unavailable"
                    && f.row_id == "<beads>"
                    && f.refusal_code == "FDCARE-REF-526"
                    && f.exit_code == 8
            }),
            "expected ask.beads_catalog.unavailable, got {errs:?}"
        );

        let (code, stdout, _) =
            execute_asks_subcommand(&["check".to_owned(), "--json".to_owned()], sandbox.path());
        assert_eq!(code, 8);
        assert!(stdout.contains("\"ok\":false"));
        assert!(stdout.contains("\"rule\":\"ask.beads_catalog.unavailable\""));

        // 2. Empty `.beads/issues.jsonl` fails closed even when `planning/plan_parts/P7_lead.md` exists.
        copy_rel_file(&repo, sandbox.path(), "planning/plan_parts/P7_lead.md")
            .expect("copy P7_lead.md");
        fs::write(sandbox.path().join(".beads/issues.jsonl"), "").expect("write empty issues");
        let errs_empty = check_asks(sandbox.path())
            .expect_err("empty .beads/issues.jsonl must fail closed without falling back");
        assert!(
            errs_empty
                .iter()
                .any(|f| f.rule == "ask.beads_catalog.unavailable"),
            "expected ask.beads_catalog.unavailable for empty issues.jsonl, got {errs_empty:?}"
        );

        // 3. With `.beads/issues.jsonl` absent and `P7_lead.md` present:
        //    - default check uses explicit `plan_p7_lead` catalog (exact 324 BD ids, 7 UA refs)
        //      and STILL rejects a nonexistent M0 `consumed_by_bead` (`BD-999`);
        //    - `--require-beads-jsonl` fails closed with `ask.beads_catalog.unavailable`.
        let _ = fs::remove_file(sandbox.path().join(".beads/issues.jsonl"));
        let p7_report = check_asks(sandbox.path()).expect("plan_p7_lead catalog check passes");
        assert_eq!(p7_report.bead_catalog_source, "plan_p7_lead");
        assert_eq!(p7_report.bead_catalog_count, 324);
        assert_eq!(p7_report.code_external_refs, 6);
        assert_eq!(p7_report.bead_external_refs, 7);
        assert_eq!(p7_report.verified_external_refs, 13);

        let (strict_code, strict_out, _) = execute_asks_subcommand(
            &[
                "check".to_owned(),
                "--require-beads-jsonl".to_owned(),
                "--json".to_owned(),
            ],
            sandbox.path(),
        );
        assert_eq!(strict_code, 8);
        assert!(strict_out.contains("\"rule\":\"ask.beads_catalog.unavailable\""));

        let asks_path = sandbox.path().join(UPSTREAM_ASKS_RELPATH);
        let orig = fs::read_to_string(&asks_path).expect("read asks");
        let bad_bead = orig.replacen(
            "consumed_by_bead = \"BD-020\"",
            "consumed_by_bead = \"BD-999\"",
            1,
        );
        write_with_restamped_digest(&asks_path, &bad_bead).expect("restamp");
        let errs_bad_bead = check_asks(sandbox.path())
            .expect_err("nonexistent BD-999 must fail closed under plan_p7_lead too");
        assert!(
            errs_bad_bead
                .iter()
                .any(|f| f.rule == "ask.needed_m0_m1.missing_bead" && f.row_id == "UA-SUITE-1"),
            "expected missing_bead for BD-999 under plan_p7_lead, got {errs_bad_bead:?}"
        );
    }

    #[test]
    fn needed_by_filter_is_exact_for_all_horizons() {
        let repo = default_repo_root();

        let m0 = list_asks(&repo, Some(NeededBy::M0)).expect("list M0");
        assert_eq!(m0.ids, vec!["UA-SUITE-1"]);

        let m1 = list_asks(&repo, Some(NeededBy::M1)).expect("list M1");
        assert_eq!(m1.ids, vec!["UA-SUITE-1"]);

        let m2 = list_asks(&repo, Some(NeededBy::M2)).expect("list M2");
        assert_eq!(
            m2.ids,
            vec![
                "UA-FSIM-01",
                "UA-FSIM-02",
                "UA-FSIM-03",
                "UA-FSIM-19",
                "UA-FSQL-1",
                "UA-SUITE-1",
            ]
        );
        assert_eq!(m2.total_matched, 6);

        let m3 = list_asks(&repo, Some(NeededBy::M3)).expect("list M3");
        assert_eq!(m3.total_matched, 15);
        assert!(m3.ids.contains(&"UA-FA-04".to_owned()));
        assert!(m3.ids.contains(&"UA-FSIM-09".to_owned()));
        assert!(!m3.ids.contains(&"UA-FA-02".to_owned()));
        assert!(!m3.ids.contains(&"UA-FA-05".to_owned()));

        let m4 = list_asks(&repo, Some(NeededBy::M4)).expect("list M4");
        assert_eq!(m4.total_matched, 16);
        assert!(m4.ids.contains(&"UA-FA-02".to_owned()));
        assert!(!m4.ids.contains(&"UA-FA-05".to_owned()));

        let real = list_asks(&repo, Some(NeededBy::Real)).expect("list real");
        assert_eq!(real.total_matched, 17);
        assert!(real.ids.contains(&"UA-FA-05".to_owned()));
        assert!(!real.ids.contains(&"UA-AS-1".to_owned()));

        let none = list_asks(&repo, Some(NeededBy::None)).expect("list none");
        assert_eq!(none.total_matched, 45);
        assert!(none.ids.contains(&"UA-AS-1".to_owned()));
        assert!(none.ids.contains(&"UA-FSIM-27".to_owned()));

        let all = list_asks(&repo, None).expect("list all");
        assert_eq!(all.total_matched, 62);
        assert!(all.to_json().contains("\"total_matched\":62"));
    }

    #[test]
    fn canonical_digest_is_stable_under_key_reordering() {
        let a = r#"
[meta]
schema = "fdcare.upstream_asks/1"
format = "FMT-ASK-1"
owner = "§33.11"
edit = "curated"
milestone = "M0"
digest = "aaaa"

[[ask]]
id = "UA-AS-1"
repo = "asupersync"
what = "release 0.7.x"
priority = "P0"
fallback = "explicit service-handle passing"
needed = "none"
citation = "crates/fdcare-runtime/src/sec.rs:109"
anchors = ["§33.11"]
status = "active"
milestone = "M0"
"#;
        let b = r#"
[meta]
milestone = "M0"
edit = "curated"
owner = "§33.11"
format = "FMT-ASK-1"
schema = "fdcare.upstream_asks/1"
digest = "bbbb"

[[ask]]
milestone = "M0"
status = "active"
anchors = ["§33.11"]
citation = "crates/fdcare-runtime/src/sec.rs:109"
needed = "none"
fallback = "explicit service-handle passing"
priority = "P0"
what = "release 0.7.x"
repo = "asupersync"
id = "UA-AS-1"
"#;
        let (doc_a, _) = parse_asks_str(a).expect("parse a");
        let (doc_b, _) = parse_asks_str(b).expect("parse b");
        assert_eq!(canonical_digest(&doc_a), canonical_digest(&doc_b));
    }

    #[test]
    fn pure_validators_cover_all_invariants_and_edge_cases() {
        assert_eq!(NeededBy::parse("M0"), Some(NeededBy::M0));
        assert_eq!(NeededBy::parse("M4"), Some(NeededBy::M4));
        assert_eq!(NeededBy::parse("real"), Some(NeededBy::Real));
        assert_eq!(NeededBy::parse("none"), Some(NeededBy::None));
        assert_eq!(NeededBy::parse("M5"), None);
        assert_eq!(NeededBy::parse("Real"), None);
        assert!(NeededBy::M0.is_m0_or_m1());
        assert!(NeededBy::M1.is_m0_or_m1());
        assert!(!NeededBy::M2.is_m0_or_m1());

        assert!(is_valid_ask_id("UA-AS-1"));
        assert!(is_valid_ask_id("UA-FSIM-01"));
        assert!(is_valid_ask_id("UA-FSIM-25a"));
        assert!(is_valid_ask_id("UA-SUITE-2"));
        assert!(!is_valid_ask_id("UA-FSIM-04/10"));
        assert!(!is_valid_ask_id("UA-01"));
        assert!(!is_valid_ask_id("ua-as-1"));
        assert!(!is_valid_ask_id("UA-FSIM-"));

        assert!(is_unexpanded_multi_id("UA-FSIM-04/10/11/16"));
        assert!(is_unexpanded_multi_id("UA-FA-12/13"));
        assert!(is_unexpanded_multi_id("UA-FNX-1, UA-FSRCH-1"));
        assert!(is_unexpanded_multi_id("UA-FSIM-01..03"));
        assert!(!is_unexpanded_multi_id("UA-FSIM-25a"));

        assert!(is_concrete_fallback("PostEntry + dims + Workpaper"));
        assert!(!is_concrete_fallback(""));
        assert!(!is_concrete_fallback("   "));
        assert!(!is_concrete_fallback("none"));
        assert!(!is_concrete_fallback("TBD"));
        assert!(!is_concrete_fallback("n/a"));

        assert!(is_valid_bead_ref("BD-020"));
        assert!(is_valid_bead_ref("fdc-program-upi.1.25"));
        assert!(!is_valid_bead_ref("BD-"));
        assert!(!is_valid_bead_ref("random"));

        assert!(AskCitation::parse("crates/fdcare-runtime/src/sec.rs:109").is_ok());
        assert!(AskCitation::parse("/etc/passwd:1").is_err());
        assert!(AskCitation::parse("../escape.rs:1").is_err());
        assert!(AskCitation::parse("crates/fdcare-runtime/src/sec.rs:0").is_err());
        assert!(AskCitation::parse("crates/fdcare-runtime/src/sec.rs").is_err());

        assert!(proposes_sibling_edit("edit frankensim to add card").is_some());
        assert!(proposes_sibling_edit("fork franken_accounting").is_some());
        assert!(proposes_sibling_edit("open a pr upstream").is_some());
        assert!(proposes_sibling_edit("never fork franken_accounting").is_none());
        assert!(
            proposes_sibling_edit("keep fsqlite =0.5.1 confined inside closures/ingest").is_none()
        );

        let extracted = extract_ask_id_refs(
            "See ADR-UA-01, INV-UA-1, UA-AS-1, UA-FSIM-25a, and UA-FA-23 (not UA-01).",
        );
        assert_eq!(extracted, vec!["UA-AS-1", "UA-FSIM-25a", "UA-FA-23"]);
    }

    #[test]
    fn every_planted_defect_fails_naming_row_and_rule() {
        let repo = default_repo_root();
        let expected: &[(&str, &str, &str)] = &[
            ("missing-fallback", "ask.fallback.empty", "UA-FSIM-91"),
            ("bad-milestone", "ask.needed.invalid", "UA-FSIM-92"),
            ("duplicate-id", "ask.id.duplicate", "UA-AS-1"),
            ("unexpanded-multi-id", "ask.id.unexpanded", "UA-FSIM-94/95"),
            ("missing-citation", "ask.citation.missing", "UA-FSIM-93"),
            (
                "bad-citation-line",
                "ask.citation.line_out_of_range",
                "UA-FSIM-96",
            ),
            ("unknown-repo", "ask.repo.unknown", "UA-SPEC-97"),
            (
                "missing-m0-bead",
                "ask.needed_m0_m1.missing_bead",
                "UA-SUITE-98",
            ),
            ("sibling-edit", "ask.sibling_edit.forbidden", "UA-FSIM-99"),
            ("dangling-ref", "ask.ref.dangling", "UA-FSIM-999"),
            ("tombstone-reused", "ask.id.tombstone_reused", "UA-FSIM-90"),
            (
                "missing-beads-catalog",
                "ask.beads_catalog.unavailable",
                "<beads>",
            ),
        ];

        assert_eq!(expected.len(), PLANTED_DEFECT_KINDS.len());
        for &(kind, expected_rule, expected_row) in expected {
            let (code, stdout, stderr) = run_planted_asks_check(&repo, kind);
            assert_eq!(
                code, 8,
                "planted '{kind}' should exit 8; stdout={stdout} stderr={stderr}"
            );
            assert!(
                stdout.contains(&format!("\"rule\":\"{expected_rule}\"")),
                "planted '{kind}' missing rule '{expected_rule}' in {stdout}"
            );
            assert!(
                stdout.contains(&format!("\"row_id\":\"{expected_row}\"")),
                "planted '{kind}' missing row_id '{expected_row}' in {stdout}"
            );
            assert!(
                stdout.contains("\"refusal_code\":\"FDCARE-REF-526\""),
                "planted '{kind}' missing FDCARE-REF-526 in {stdout}"
            );
            assert!(
                stderr.contains(expected_rule) && stderr.contains(expected_row),
                "planted '{kind}' stderr should name rule and row: {stderr}"
            );
        }
    }

    #[test]
    fn cli_subcommand_handles_check_list_needed_by_and_errors() {
        let repo = default_repo_root();

        let (code, stdout, stderr) =
            execute_asks_subcommand(&["check".to_owned(), "--json".to_owned()], &repo);
        assert_eq!(code, 0, "stderr={stderr}");
        assert!(stdout.contains("\"ok\":true"));
        assert!(stdout.contains("\"total_asks\":62"));

        let (code, stdout, stderr) = execute_asks_subcommand(
            &[
                "--needed-by".to_owned(),
                "M2".to_owned(),
                "--json".to_owned(),
            ],
            &repo,
        );
        assert_eq!(code, 0, "stderr={stderr}");
        assert!(stdout.contains("\"total_matched\":6"));
        assert!(stdout.contains("\"UA-SUITE-1\""));
        assert!(stdout.contains("\"UA-FSQL-1\""));

        let (code, stdout, _) = execute_asks_subcommand(
            &[
                "--needed-by".to_owned(),
                "M9".to_owned(),
                "--json".to_owned(),
            ],
            &repo,
        );
        assert_eq!(code, 2);
        assert!(stdout.contains("\"rule\":\"ask.needed.invalid\""));

        let (code, stdout, _) = execute_asks_subcommand(&["--help".to_owned()], &repo);
        assert_eq!(code, 0);
        assert!(stdout.contains("Usage: xtask asks"));
    }

    #[test]
    fn beads_jsonl_dangling_ref_and_missing_m0_bead_resolution_are_enforced() {
        let repo = default_repo_root();
        let sandbox = TempSandbox::new("beads-check").expect("sandbox");
        stage_asks_sandbox(&repo, sandbox.path()).expect("stage");

        let beads_dir = sandbox.path().join(".beads");
        fs::create_dir_all(&beads_dir).expect("mkdir .beads");
        // Reference valid bead BD-020 plus a dangling ask UA-FA-99 in description,
        // while a comment field mentioning UA-FAKE-777 must be ignored.
        let line = r#"{"id":"fdc-test-1","external_ref":"BD-020","title":"Test","description":"Needs UA-FA-99","comments":"planted UA-FAKE-777"}"#;
        fs::write(beads_dir.join("issues.jsonl"), format!("{line}\n")).expect("write issues");

        // Also mutate UA-SUITE-1 to cite nonexistent BD-999 so both dangling bead UA ref
        // and nonexistent consumed_by_bead are verified fail-closed in one fixture.
        let asks_path = sandbox.path().join(UPSTREAM_ASKS_RELPATH);
        let orig = fs::read_to_string(&asks_path).expect("read asks");
        let mutated = orig.replacen(
            "consumed_by_bead = \"BD-020\"",
            "consumed_by_bead = \"BD-999\"",
            1,
        );
        write_with_restamped_digest(&asks_path, &mutated).expect("restamp");

        let errs = check_asks(sandbox.path())
            .expect_err("expected dangling ref and nonexistent M0 bead from bead catalog");
        assert!(
            errs.iter()
                .any(|f| f.rule == "ask.ref.dangling" && f.row_id == "UA-FA-99"),
            "expected UA-FA-99 dangling ref, got {errs:?}"
        );
        assert!(
            errs.iter()
                .any(|f| f.rule == "ask.needed_m0_m1.missing_bead" && f.row_id == "UA-SUITE-1"),
            "expected missing_bead for nonexistent BD-999 on UA-SUITE-1, got {errs:?}"
        );
        assert!(
            !errs.iter().any(|f| f.row_id == "UA-FAKE-777"),
            "mutable comments field must not trigger dangling-ref false positives: {errs:?}"
        );
    }

    #[test]
    fn pii_in_ask_row_is_refused_with_212_exit_7() {
        let repo = default_repo_root();
        let sandbox = TempSandbox::new("pii").expect("sandbox");
        stage_asks_sandbox(&repo, sandbox.path()).expect("stage");
        let asks_path = sandbox.path().join(UPSTREAM_ASKS_RELPATH);
        let mut raw = fs::read_to_string(&asks_path).expect("read");
        raw.push_str(
            "\n[[ask]]\n\
             id = \"UA-FSIM-88\"\n\
             repo = \"frankensim\"\n\
             what = \"contact 123 Maple Street\"\n\
             priority = \"P2\"\n\
             fallback = \"local downstream pack\"\n\
             needed = \"none\"\n\
             citation = \"planning/plan_parts/P5A.md:884\"\n\
             anchors = [\"§31.6\"]\n\
             status = \"active\"\n\
             milestone = \"M0\"\n",
        );
        write_with_restamped_digest(&asks_path, &raw).expect("restamp");

        let errs = check_asks(sandbox.path()).expect_err("expected PII refusal");
        assert!(
            errs.iter().any(|f| {
                f.rule == "ask.pii.forbidden"
                    && f.refusal_code == "FDCARE-REF-212"
                    && f.exit_code == 7
                    && f.row_id == "UA-FSIM-88"
            }),
            "expected FDCARE-REF-212 exit 7 for UA-FSIM-88, got {errs:?}"
        );
    }

    #[test]
    fn remaining_refusal_paths_and_public_helpers_are_covered() {
        let repo = default_repo_root();

        // Display & as_str for NeededBy
        assert_eq!(NeededBy::M2.as_str(), "M2");
        assert_eq!(format!("{}", NeededBy::Real), "real");
        assert_eq!(format!("{}", NeededBy::None), "none");

        // parse_asks_file missing file & parse_asks_str syntax error
        let missing = parse_asks_file(&repo.join("registries/does_not_exist_asks.toml"))
            .expect_err("missing file must error");
        assert_eq!(missing[0].rule, "ask.file.read");
        assert_eq!(missing[0].exit_code, 8);

        let bad_toml = parse_asks_str("[meta\nbroken = ").expect_err("bad TOML must error");
        assert_eq!(bad_toml[0].rule, "ask.toml.parse");

        // Stale digest (without restamp), missing citation file, missing anchors, bad priority,
        // missing tombstone superseded_by, and missing required seed row.
        let sandbox = TempSandbox::new("extra-rules").expect("sandbox");
        stage_asks_sandbox(&repo, sandbox.path()).expect("stage");
        let asks_path = sandbox.path().join(UPSTREAM_ASKS_RELPATH);
        let original = fs::read_to_string(&asks_path).expect("read");

        // 1. Stale digest detected directly.
        let stale = format!("{original}\n# trigger stale digest? No, mutate value:\n").replacen(
            "owner = \"§33.11\"",
            "owner = \"§33.11\"\nextra = \"x\"",
            1,
        );
        fs::write(&asks_path, &stale).expect("write stale");
        let errs = check_asks(sandbox.path()).expect_err("stale digest must fail");
        assert!(
            errs.iter().any(|f| f.rule == "ask.meta.digest"),
            "expected ask.meta.digest, got {errs:?}"
        );

        // 2. Missing citation file, missing anchors, invalid priority, tombstoned without superseded_by.
        let mut mutated = original.clone();
        mutated.push_str(
            "\n[[ask]]\n\
             id = \"UA-FSIM-85\"\n\
             repo = \"frankensim\"\n\
             what = \"bad priority, missing citation file, missing anchors\"\n\
             priority = \"P9\"\n\
             fallback = \"local downstream pack\"\n\
             needed = \"none\"\n\
             citation = \"crates/does_not_exist.rs:1\"\n\
             status = \"active\"\n\
             milestone = \"M0\"\n\
             \n\
             [[ask]]\n\
             id = \"UA-FSIM-86\"\n\
             repo = \"frankensim\"\n\
             what = \"tombstoned without superseded_by\"\n\
             priority = \"P3\"\n\
             fallback = \"local downstream pack\"\n\
             needed = \"none\"\n\
             citation = \"planning/plan_parts/P5A.md:884\"\n\
             anchors = [\"§31.6\"]\n\
             status = \"tombstoned\"\n\
             milestone = \"M0\"\n",
        );
        write_with_restamped_digest(&asks_path, &mutated).expect("restamp");
        let errs = check_asks(sandbox.path()).expect_err("expected multi-rule failure");
        for expected_rule in [
            "ask.priority.invalid",
            "ask.citation.file_missing",
            "ask.anchors.missing",
            "ask.tombstone.superseded_by",
        ] {
            assert!(
                errs.iter().any(|f| f.rule == expected_rule),
                "missing expected rule '{expected_rule}' in {errs:?}"
            );
        }

        // 3. filter_asks_needed_by ignores non-active rows.
        let (_doc, rows) = parse_asks_file(&asks_path).expect("parse mutated");
        let filtered = filter_asks_needed_by(&rows, NeededBy::None);
        assert!(
            !filtered.iter().any(|r| r.id == "UA-FSIM-86"),
            "tombstoned row must be excluded by filter_asks_needed_by"
        );

        // 4. Seed completeness check catches removal of a required seed row.
        let without_seed = original.replacen("id = \"UA-FSIM-01\"", "id = \"UA-FSIM-87\"", 1);
        write_with_restamped_digest(&asks_path, &without_seed).expect("restamp");
        let errs = check_asks(sandbox.path()).expect_err("expected seed completeness failure");
        assert!(
            errs.iter()
                .any(|f| f.rule == "ask.seed.completeness" && f.row_id == "UA-FSIM-01"),
            "expected ask.seed.completeness for UA-FSIM-01, got {errs:?}"
        );

        // 5. CLI usage errors and unknown --planted kind exit 2.
        let (code, _, stderr) = run_planted_asks_check(&repo, "not-a-defect");
        assert_eq!(code, 2);
        assert!(stderr.contains("unknown --planted kind"));

        let (code, _, _) = execute_asks_subcommand(&["--unknown-flag".to_owned()], &repo);
        assert_eq!(code, 2);

        let (code, _, _) = execute_asks_subcommand(&["--needed-by".to_owned()], &repo);
        assert_eq!(code, 2);

        let (code, stdout, _) = execute_asks_subcommand(
            &[
                "--planted".to_owned(),
                "missing-citation".to_owned(),
                "--json".to_owned(),
            ],
            &repo,
        );
        assert_eq!(code, 8);
        assert!(stdout.contains("\"rule\":\"ask.citation.missing\""));
        assert!(asks_usage().contains("xtask asks"));
    }
}
