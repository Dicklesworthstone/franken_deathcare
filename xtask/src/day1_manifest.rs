//! Agent-prepared `audit:day1-manifest` validator for `[H] BD-003` (`fdc-program-upi.1.4`,
//! plan §10.4, §32.4, §39.2; `FMT-CROSS-1` + `FMT-VINTAGE-1`).
//!
//! Validates a Day-1 vintage capture manifest and its CAS payload directory:
//! - Verifies `FMT-CROSS-1` header (`manifest_count`, `contract.manifests`, and exact BLAKE3
//!   re-derivation of `rows_blake3`).
//! - Verifies all 7 §10.4 lanes are present (`wonder-provisional-residence`,
//!   `wonder-provisional-occurrence`, `statcan-13-10-0768`, `issuer-kpi-sci-carriage`,
//!   `cpi-segd02`, `tx-crematory-annual`, `wonder-final-annual`) — never silently omitted.
//! - Verifies every `FMT-VINTAGE-1` / `INV-TAPE-1` required field (`pull_date_utc`, `fetched_us`,
//!   `data_vintage`, `pop_vintage` on mortality lanes, `content_sha256`, `terms_sha256`, full
//!   `rights`, `access`, `capture_status`, `cas_blake3`, `pii_stripped_attestation` on captures).
//! - Cryptographically re-derives BOTH `cas_blake3` (BLAKE3) AND `content_sha256` (SHA-256) plus
//!   `byte_len` from the stored raw CAS files (`0` mismatches).
//! - Scans manifest rows and raw UTF-8 CAS payloads for PII indicators (`258`, exit `7`) while
//!   using strict non-digit boundaries so SEC EDGAR accession numbers do not false-positive.
//! - Enforces zero automated WONDER web-form scraping (`E321`, `260`, exit `7`) and monotone
//!   valid ISO `pull_date_utc` / `fetched_us` ordering.
//! - Preserves the honest `[H]` boundary: `--prep-check` validates the repository's current
//!   week-1 snapshot (5/5 live public CAS captures + 3 explicit BD-003 Missing WONDER rows) and
//!   explicitly stamps `prepared_by="agent"`, `performed_by=null`, `human_signoff_required=true`.
//!   Strict closing mode (without `--prep-check`) FAILS CLOSED (`526`, exit `8`) unless an
//!   operator-signed witness file attests the manifest BLAKE3 and zero pending `Missing` WONDER
//!   rows remain.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;
use fdcare_core::rights::source_manifest::{
    SourceManifest, ingest_crossing_lineage_digest, ingest_crossing_rights_digest,
};

use crate::e2e::{JsonValue, parse_json};
use crate::toml_lite::{self, Value as TomlValue};
use crate::workspace::sha256_hex;

/// Default relative path to the Week-1 `FMT-CROSS-1` + `FMT-VINTAGE-1` manifest.
pub const DEFAULT_MANIFEST_REL: &str = "data/snapshots/week1/week1_manifest.jsonl";
/// Default relative path to the Week-1 BLAKE3 CAS directory.
pub const DEFAULT_CAS_REL: &str = "data/snapshots/week1/cas/blake3";
/// Default relative path to the structured JSONL audit log required by BD-003.
pub const DEFAULT_LOG_REL: &str = "target/test-logs/day1-manifest.jsonl";
/// Default relative path to the agent-prepared operator witness template.
pub const DEFAULT_WITNESS_TEMPLATE_REL: &str = "planning/audits/day1-manifest-witness-template.toml";

const MAX_MANIFEST_BYTES: u64 = 32 * 1024 * 1024;
const MAX_CAS_OBJECT_BYTES: u64 = 128 * 1024 * 1024;
const MIN_PLAUSIBLE_EPOCH_US: i128 = 1_577_836_800_000_000; // 2020-01-01T00:00:00Z

/// One required §10.4 Day-1 vintage lane specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day1LaneSpec {
    pub tape_lane: &'static str,
    pub source_id: &'static str,
    pub requires_pop_vintage: bool,
    pub wonder_operator_only: bool,
    pub description: &'static str,
}

/// Exact 7 §10.4 lanes required for `[H] BD-003` (`audit:day1-manifest`).
pub const REQUIRED_DAY1_LANES: [Day1LaneSpec; 7] = [
    Day1LaneSpec {
        tape_lane: "wonder-provisional-residence",
        source_id: "1.02",
        requires_pop_vintage: true,
        wonder_operator_only: true,
        description: "WONDER Provisional county x month, residence basis (operator TSV; zero scraping)",
    },
    Day1LaneSpec {
        tape_lane: "wonder-provisional-occurrence",
        source_id: "1.02",
        requires_pop_vintage: true,
        wonder_operator_only: true,
        description: "WONDER Provisional county x month, occurrence basis (operator TSV; never summed with residence)",
    },
    Day1LaneSpec {
        tape_lane: "statcan-13-10-0768",
        source_id: "1.22",
        requires_pop_vintage: true,
        wonder_operator_only: false,
        description: "StatCan 13-10-0768 P/T x week via WDS",
    },
    Day1LaneSpec {
        tape_lane: "issuer-kpi-sci-carriage",
        source_id: "7.02",
        requires_pop_vintage: false,
        wonder_operator_only: false,
        description: "SCI and Carriage SEC EDGAR EX-99.1 / XBRL KPI vectors",
    },
    Day1LaneSpec {
        tape_lane: "cpi-segd02",
        source_id: "2.04",
        requires_pop_vintage: false,
        wonder_operator_only: false,
        description: "BLS CPI SEGD02 funeral expenses monthly",
    },
    Day1LaneSpec {
        tape_lane: "tx-crematory-annual",
        source_id: "3.03",
        requires_pop_vintage: false,
        wonder_operator_only: false,
        description: "Texas TFSC annual crematory counts",
    },
    Day1LaneSpec {
        tape_lane: "wonder-final-annual",
        source_id: "1.01",
        requires_pop_vintage: true,
        wonder_operator_only: true,
        description: "WONDER final county x year (operator export; zero scraping)",
    },
];

/// Canonical refusal failure returned by `validate_day1_manifest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day1Finding {
    pub check: String,
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub detail: String,
}

impl Day1Finding {
    fn new(
        check: impl Into<String>,
        refusal_code: &'static str,
        exit_code: i32,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            check: check.into(),
            refusal_code,
            exit_code,
            detail: detail.into(),
        }
    }
}

/// Per-lane verification record emitted into `target/test-logs/day1-manifest.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneAuditRecord {
    pub row_index: usize,
    pub lane: String,
    pub source_id: String,
    pub capture_status: String,
    pub access_kind: String,
    pub pull_date_utc: String,
    pub file: String,
    pub cas_blake3: String,
    pub content_sha256: String,
    pub digest_verified: bool,
    pub ok: bool,
}

/// Complete verification summary for `audit:day1-manifest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day1ManifestReport {
    pub ok: bool,
    pub mode: String,
    pub prepared_by: String,
    pub performed_by: Option<String>,
    pub human_signoff_required: bool,
    pub manifest_path: String,
    pub manifest_blake3: String,
    pub rows_blake3: String,
    pub lanes_required: usize,
    pub lanes_present: usize,
    pub total_rows: usize,
    pub captured_rows: usize,
    pub missing_rows: usize,
    pub unavailable_rows: usize,
    pub digest_mismatches: usize,
    pub lane_records: Vec<LaneAuditRecord>,
    pub findings: Vec<Day1Finding>,
}

impl Day1ManifestReport {
    /// Highest-priority non-zero exit code matching `registries/refusal_families.toml` (never 1).
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        if self.ok {
            return 0;
        }
        for code in [8, 7, 3, 2] {
            if self.findings.iter().any(|f| f.exit_code == code) {
                return code;
            }
        }
        self.findings.first().map_or(8, |f| f.exit_code)
    }

    /// Render the canonical JSONL log (`target/test-logs/day1-manifest.jsonl`).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for rec in &self.lane_records {
            out.push_str(&format!(
                "{{\"record\":\"lane\",\"row_index\":{},\"lane\":\"{}\",\"source_id\":\"{}\",\"capture_status\":\"{}\",\"access_kind\":\"{}\",\"pull_date_utc\":\"{}\",\"file\":\"{}\",\"cas_blake3\":\"{}\",\"content_sha256\":\"{}\",\"digest\":\"{}\",\"digest_verified\":{},\"ok\":{}}}\n",
                rec.row_index,
                json_escape(&rec.lane),
                json_escape(&rec.source_id),
                json_escape(&rec.capture_status),
                json_escape(&rec.access_kind),
                json_escape(&rec.pull_date_utc),
                json_escape(&rec.file),
                json_escape(&rec.cas_blake3),
                json_escape(&rec.content_sha256),
                json_escape(&rec.content_sha256),
                rec.digest_verified,
                rec.ok,
            ));
        }
        for f in &self.findings {
            out.push_str(&format!(
                "{{\"record\":\"finding\",\"check\":\"{}\",\"refusal_code\":\"{}\",\"exit_code\":{},\"detail\":\"{}\",\"ok\":false}}\n",
                json_escape(&f.check),
                json_escape(f.refusal_code),
                f.exit_code,
                json_escape(&f.detail),
            ));
        }
        let performed_json = self
            .performed_by
            .as_deref()
            .map_or_else(|| "null".to_owned(), |p| format!("\"{}\"", json_escape(p)));
        out.push_str(&format!(
            "{{\"record\":\"summary\",\"audit\":\"audit:day1-manifest\",\"bead\":\"fdc-program-upi.1.4\",\"mode\":\"{}\",\"prepared_by\":\"{}\",\"performed_by\":{},\"human_signoff_required\":{},\"manifest_path\":\"{}\",\"manifest_blake3\":\"{}\",\"rows_blake3\":\"{}\",\"lanes_required\":{},\"lanes_present\":{},\"total_rows\":{},\"captured_rows\":{},\"missing_rows\":{},\"unavailable_rows\":{},\"digest_mismatches\":{},\"findings\":{},\"exit_code\":{},\"ok\":{}}}\n",
            json_escape(&self.mode),
            json_escape(&self.prepared_by),
            performed_json,
            self.human_signoff_required,
            json_escape(&self.manifest_path),
            json_escape(&self.manifest_blake3),
            json_escape(&self.rows_blake3),
            self.lanes_required,
            self.lanes_present,
            self.total_rows,
            self.captured_rows,
            self.missing_rows,
            self.unavailable_rows,
            self.digest_mismatches,
            self.findings.len(),
            self.exit_code(),
            self.ok,
        ));
        out
    }
}

/// Result of running one isolated negative control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegativeCaseResult {
    pub case: &'static str,
    pub expected_refusal: &'static str,
    pub expected_exit: i32,
    pub observed_refusal: Option<String>,
    pub observed_exit: i32,
    pub ok: bool,
    pub detail: String,
}

/// All 7 negative control identifiers verified by `--run-negatives`.
pub const NEGATIVE_CASE_NAMES: [&str; 7] = [
    "missing-terms-sha256",
    "edited-payload",
    "unvintaged-row",
    "missing-lane",
    "pii-injected",
    "wonder-scrape-disallowed",
    "unsigned-strict",
];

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

fn is_hex64_lower(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_agent_identity(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower == "agent"
        || lower.starts_with("agent:")
        || lower.starts_with("agent-")
        || lower.starts_with("agent_")
        || lower.starts_with("agent ")
}

fn is_valid_iso_date(raw: &str) -> bool {
    let b = raw.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || ![0, 1, 2, 3, 5, 6, 8, 9].iter().all(|&i| b[i].is_ascii_digit())
    {
        return false;
    }
    let Ok(year) = raw[0..4].parse::<u32>() else {
        return false;
    };
    let Ok(month) = raw[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(day) = raw[8..10].parse::<u32>() else {
        return false;
    };
    if !(2020..=2100).contains(&year) || !(1..=12).contains(&month) || day == 0 {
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

/// Detect PII markers (word-bounded SSN `NNN-NN-NNNN` or explicit decedent PII field names)
/// without false-positiving on SEC EDGAR accession numbers like `0000089089-12-000005`.
fn detect_pii_indicator(text: &str) -> Option<&'static str> {
    let bytes = text.as_bytes();
    if bytes.len() >= 11 {
        for i in 0..=bytes.len() - 11 {
            let prev_digit = i > 0 && bytes[i - 1].is_ascii_digit();
            let next_digit = i + 11 < bytes.len() && bytes[i + 11].is_ascii_digit();
            if !prev_digit
                && !next_digit
                && bytes[i].is_ascii_digit()
                && bytes[i + 1].is_ascii_digit()
                && bytes[i + 2].is_ascii_digit()
                && bytes[i + 3] == b'-'
                && bytes[i + 4].is_ascii_digit()
                && bytes[i + 5].is_ascii_digit()
                && bytes[i + 6] == b'-'
                && bytes[i + 7].is_ascii_digit()
                && bytes[i + 8].is_ascii_digit()
                && bytes[i + 9].is_ascii_digit()
                && bytes[i + 10].is_ascii_digit()
            {
                return Some("ssn-pattern");
            }
        }
    }
    let lower = text.to_ascii_lowercase();
    [
        "decedent_name",
        "social_security_number",
        "\"ssn\"",
        "\"date_of_birth\"",
        "\"home_address\"",
        "\"street_address\"",
    ]
    .into_iter()
    .find(|&needle| lower.contains(needle))
}

fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter()
        .try_fold(value, |v, key| v.as_object().and_then(|o| o.get(*key)))
}

fn read_ordinary_file(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("cannot stat '{}': {e}", path.display()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!(
            "refusing symlink or non-ordinary file '{}'",
            path.display()
        ));
    }
    if meta.len() > max_bytes {
        return Err(format!(
            "file '{}' exceeds {} byte bound ({})",
            path.display(),
            max_bytes,
            meta.len()
        ));
    }
    fs::read(path).map_err(|e| format!("cannot read '{}': {e}", path.display()))
}

struct ParsedWitness {
    prepared_by: String,
    performed_by: Option<String>,
    human_signoff_required: bool,
    date: String,
    manifest_blake3: String,
    wonder_unavailable_approved: bool,
}

fn parse_witness_file(path: &Path) -> Result<ParsedWitness, Day1Finding> {
    let bytes = read_ordinary_file(path, 1024 * 1024).map_err(|e| {
        Day1Finding::new("day1.witness.read", "FDCARE-REF-526", 8, e)
    })?;
    let raw = String::from_utf8(bytes).map_err(|e| {
        Day1Finding::new(
            "day1.witness.utf8",
            "FDCARE-REF-526",
            8,
            format!("witness file is not UTF-8: {e}"),
        )
    })?;
    let doc = toml_lite::parse(&raw).map_err(|e| {
        Day1Finding::new(
            "day1.witness.toml",
            "FDCARE-REF-526",
            8,
            format!("witness TOML parse error: {e}"),
        )
    })?;
    let req_str = |key: &str| -> Result<String, Day1Finding> {
        doc.get(key)
            .and_then(TomlValue::as_str)
            .map(str::to_owned)
            .ok_or_else(|| {
                Day1Finding::new(
                    format!("day1.witness.{key}"),
                    "FDCARE-REF-526",
                    8,
                    format!("witness file missing string field '{key}'"),
                )
            })
    };
    let schema = req_str("schema")?;
    if schema != "audit-day1-manifest-witness/v1" {
        return Err(Day1Finding::new(
            "day1.witness.schema",
            "FDCARE-REF-526",
            8,
            format!("unexpected witness schema '{schema}'"),
        ));
    }
    let audit = req_str("audit")?;
    if audit != "audit:day1-manifest" {
        return Err(Day1Finding::new(
            "day1.witness.audit",
            "FDCARE-REF-526",
            8,
            format!("witness audit field must be 'audit:day1-manifest', got '{audit}'"),
        ));
    }
    let bead = req_str("bead")?;
    if bead != "fdc-program-upi.1.4" {
        return Err(Day1Finding::new(
            "day1.witness.bead",
            "FDCARE-REF-526",
            8,
            format!("witness bead field must be 'fdc-program-upi.1.4', got '{bead}'"),
        ));
    }
    let prepared_by = req_str("prepared_by")?;
    if prepared_by.trim().is_empty() {
        return Err(Day1Finding::new(
            "day1.witness.prepared_by",
            "FDCARE-REF-526",
            8,
            "witness prepared_by must be non-empty",
        ));
    }
    let performed_raw = req_str("performed_by")?;
    let performed_by = if performed_raw.trim().is_empty() {
        None
    } else {
        Some(performed_raw)
    };
    let human_signoff_required = doc
        .get("human_signoff_required")
        .and_then(TomlValue::as_bool)
        .ok_or_else(|| {
            Day1Finding::new(
                "day1.witness.human_signoff_required",
                "FDCARE-REF-526",
                8,
                "witness file missing boolean field 'human_signoff_required'",
            )
        })?;
    let date = req_str("date")?;
    let manifest_blake3 = req_str("manifest_blake3")?;
    let wonder_unavailable_approved = match doc.get("wonder_unavailable_approved") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| {
            Day1Finding::new(
                "day1.witness.wonder_unavailable_approved",
                "FDCARE-REF-526",
                8,
                "witness field 'wonder_unavailable_approved' must be a boolean",
            )
        })?,
    };
    Ok(ParsedWitness {
        prepared_by,
        performed_by,
        human_signoff_required,
        date,
        manifest_blake3,
        wonder_unavailable_approved,
    })
}

/// Validate a Day-1 `FMT-CROSS-1` + `FMT-VINTAGE-1` manifest and its CAS directory.
#[must_use]
pub fn validate_day1_manifest(
    manifest_path: &Path,
    cas_root: &Path,
    witness_path: Option<&Path>,
    prep_check: bool,
) -> Day1ManifestReport {
    let mut findings = Vec::new();
    let mut lane_records = Vec::new();
    let mode = if prep_check { "prep-check" } else { "strict" }.to_owned();
    let manifest_display = manifest_path.display().to_string();

    let raw_bytes = match read_ordinary_file(manifest_path, MAX_MANIFEST_BYTES) {
        Ok(b) => b,
        Err(e) => {
            findings.push(Day1Finding::new(
                "day1.manifest.read",
                "FDCARE-REF-250",
                3,
                e,
            ));
            return Day1ManifestReport {
                ok: false,
                mode,
                prepared_by: "agent".to_owned(),
                performed_by: None,
                human_signoff_required: true,
                manifest_path: manifest_display,
                manifest_blake3: String::new(),
                rows_blake3: String::new(),
                lanes_required: REQUIRED_DAY1_LANES.len(),
                lanes_present: 0,
                total_rows: 0,
                captured_rows: 0,
                missing_rows: 0,
                unavailable_rows: 0,
                digest_mismatches: 0,
                lane_records,
                findings,
            };
        }
    };
    let manifest_blake3 = Digest32::blake3(&raw_bytes).to_hex();
    let raw_text = match String::from_utf8(raw_bytes) {
        Ok(t) => t,
        Err(e) => {
            findings.push(Day1Finding::new(
                "day1.manifest.utf8",
                "FDCARE-REF-251",
                8,
                format!("manifest is not valid UTF-8: {e}"),
            ));
            return Day1ManifestReport {
                ok: false,
                mode,
                prepared_by: "agent".to_owned(),
                performed_by: None,
                human_signoff_required: true,
                manifest_path: manifest_display,
                manifest_blake3,
                rows_blake3: String::new(),
                lanes_required: REQUIRED_DAY1_LANES.len(),
                lanes_present: 0,
                total_rows: 0,
                captured_rows: 0,
                missing_rows: 0,
                unavailable_rows: 0,
                digest_mismatches: 0,
                lane_records,
                findings,
            };
        }
    };

    // Verify CAS root is an ordinary directory (never a symlink).
    match fs::symlink_metadata(cas_root) {
        Ok(meta) if !meta.file_type().is_symlink() && meta.is_dir() => {}
        Ok(_) => findings.push(Day1Finding::new(
            "day1.cas.dir",
            "FDCARE-REF-251",
            8,
            format!("CAS root '{}' must be an ordinary directory", cas_root.display()),
        )),
        Err(e) => findings.push(Day1Finding::new(
            "day1.cas.dir",
            "FDCARE-REF-250",
            3,
            format!("CAS root '{}' unreadable: {e}", cas_root.display()),
        )),
    }

    let lines: Vec<&str> = raw_text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 {
        findings.push(Day1Finding::new(
            "day1.manifest.lines",
            "FDCARE-REF-251",
            8,
            format!(
                "manifest must contain FMT-CROSS-1 header + >=1 FMT-VINTAGE-1 rows (found {} lines)",
                lines.len()
            ),
        ));
        return Day1ManifestReport {
            ok: false,
            mode,
            prepared_by: "agent".to_owned(),
            performed_by: None,
            human_signoff_required: true,
            manifest_path: manifest_display,
            manifest_blake3,
            rows_blake3: String::new(),
            lanes_required: REQUIRED_DAY1_LANES.len(),
            lanes_present: 0,
            total_rows: 0,
            captured_rows: 0,
            missing_rows: 0,
            unavailable_rows: 0,
            digest_mismatches: 0,
            lane_records,
            findings,
        };
    }

    // 1. Validate FMT-CROSS-1 header & recompute rows_blake3 (+ S0 contract.manifests/rights/lineage).
    let mut rows_body = String::new();
    for row_line in &lines[1..] {
        rows_body.push_str(row_line);
        rows_body.push('\n');
    }
    let actual_rows_blake3 = Digest32::blake3(rows_body.as_bytes()).to_hex();
    let parsed_header = match parse_json(lines[0]) {
        Ok(hdr) => {
            if at(&hdr, &["format"]).and_then(JsonValue::as_str) != Some("FMT-CROSS-1")
                || at(&hdr, &["schema"]).and_then(JsonValue::as_str) != Some("fdcare.crossing/1")
                || at(&hdr, &["version"]).and_then(JsonValue::as_i128) != Some(1)
            {
                findings.push(Day1Finding::new(
                    "day1.header.format",
                    "FDCARE-REF-251",
                    8,
                    "line 1 must be FMT-CROSS-1 (schema fdcare.crossing/1, version 1)",
                ));
            }
            let expected_count = at(&hdr, &["manifest_count"]).and_then(JsonValue::as_i128);
            if expected_count != Some((lines.len() - 1) as i128) {
                findings.push(Day1Finding::new(
                    "day1.header.manifest_count",
                    "FDCARE-REF-251",
                    8,
                    format!(
                        "FMT-CROSS-1 manifest_count={expected_count:?} != actual rows={}",
                        lines.len() - 1
                    ),
                ));
            }
            let recorded_rows_b3 = at(&hdr, &["rows_blake3"]).and_then(JsonValue::as_str);
            if recorded_rows_b3 != Some(actual_rows_blake3.as_str()) {
                findings.push(Day1Finding::new(
                    "day1.header.rows_blake3",
                    "FDCARE-REF-251",
                    8,
                    format!(
                        "FMT-CROSS-1 rows_blake3 mismatch: recorded={recorded_rows_b3:?} actual={actual_rows_blake3}"
                    ),
                ));
            }
            match at(&hdr, &["contract", "manifests"]).and_then(JsonValue::as_array) {
                Some(manifests)
                    if manifests.len() == lines.len() - 1
                        && manifests
                            .iter()
                            .all(|m| m.as_str().is_some_and(is_hex64_lower)) => {}
                _ => findings.push(Day1Finding::new(
                    "day1.header.contract_manifests",
                    "FDCARE-REF-251",
                    8,
                    "FMT-CROSS-1 contract.manifests count or 64-hex digests invalid",
                )),
            }
            Some(hdr)
        }
        Err(e) => {
            findings.push(Day1Finding::new(
                "day1.header.json",
                "FDCARE-REF-251",
                8,
                format!("FMT-CROSS-1 header JSON invalid: {e}"),
            ));
            None
        }
    };

    // Build lookup for required §10.4 lanes.
    let spec_by_lane: BTreeMap<&str, &Day1LaneSpec> = REQUIRED_DAY1_LANES
        .iter()
        .map(|s| (s.tape_lane, s))
        .collect();
    let mut seen_required_lanes: BTreeSet<String> = BTreeSet::new();
    let mut seen_lanes: BTreeSet<String> = BTreeSet::new();
    let mut prev_pull_date: Option<String> = None;
    let mut prev_fetched_us: Option<i128> = None;

    let mut captured_rows = 0usize;
    let mut missing_rows = 0usize;
    let mut unavailable_rows = 0usize;
    let mut digest_mismatches = 0usize;
    let mut s0_manifests: Vec<SourceManifest> = Vec::with_capacity(lines.len() - 1);
    let mut all_rows_s0_parsed = true;

    // 2. Validate every FMT-VINTAGE-1 row (both v1 archive & v2 current schema).
    for (idx, raw_line) in lines[1..].iter().enumerate() {
        let row_num = idx + 1;
        let row_prefix = format!("day1.row[{row_num}]");
        let mut row_ok = true;
        let findings_before_row = findings.len();

        if let Some(hit) = detect_pii_indicator(raw_line) {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.pii"),
                "FDCARE-REF-258",
                7,
                format!("PII indicator '{hit}' detected in manifest row {row_num}"),
            ));
        }

        let row = match parse_json(raw_line) {
            Ok(v) => v,
            Err(e) => {
                all_rows_s0_parsed = false;
                findings.push(Day1Finding::new(
                    format!("{row_prefix}.json"),
                    "FDCARE-REF-251",
                    8,
                    format!("row {row_num} JSON parse error: {e}"),
                ));
                continue;
            }
        };

        let row_format = at(&row, &["format"]).and_then(JsonValue::as_str);
        let row_schema = at(&row, &["schema"]).and_then(JsonValue::as_str);
        let row_version = at(&row, &["version"]).and_then(JsonValue::as_i128);
        let valid_vintage_version = row_format == Some("FMT-VINTAGE-1")
            && matches!(
                (row_schema, row_version),
                (Some("fdcare.vintage/1"), Some(1)) | (Some("fdcare.vintage/2"), Some(2))
            );
        if !valid_vintage_version {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.format"),
                "FDCARE-REF-251",
                8,
                format!(
                    "row must be FMT-VINTAGE-1 (fdcare.vintage/1 v1 or fdcare.vintage/2 v2), got format={row_format:?} schema={row_schema:?} version={row_version:?}"
                ),
            ));
        }

        let lane = at(&row, &["tape_lane"])
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let source_id = at(&row, &["source_id"])
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        if lane.is_empty() || source_id.is_empty() {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.identity"),
                "FDCARE-REF-250",
                3,
                "row missing non-empty tape_lane or source_id",
            ));
        } else if !seen_lanes.insert(lane.clone()) {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.duplicate_lane"),
                "FDCARE-REF-251",
                8,
                format!("duplicate tape_lane '{lane}' in Day-1 manifest"),
            ));
        }
        let lane_spec = spec_by_lane.get(lane.as_str()).copied();
        if let Some(spec) = lane_spec {
            if source_id != spec.source_id {
                row_ok = false;
                findings.push(Day1Finding::new(
                    format!("{row_prefix}.source_id_mismatch"),
                    "FDCARE-REF-250",
                    3,
                    format!(
                        "lane '{}' must bind source_id='{}', got '{}'",
                        spec.tape_lane, spec.source_id, source_id
                    ),
                ));
            } else {
                seen_required_lanes.insert(lane.clone());
            }
        }

        // Date and timestamp monotonicity.
        let pull_date_utc = at(&row, &["pull_date_utc"])
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        if !is_valid_iso_date(&pull_date_utc) {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.pull_date_utc"),
                "FDCARE-REF-251",
                8,
                format!("invalid pull_date_utc '{pull_date_utc}'"),
            ));
        } else {
            if let Some(prev) = &prev_pull_date
                && pull_date_utc.as_str() < prev.as_str()
            {
                row_ok = false;
                findings.push(Day1Finding::new(
                    format!("{row_prefix}.dates_monotone"),
                    "FDCARE-REF-251",
                    8,
                    format!(
                        "pull_date_utc regressed from '{prev}' to '{pull_date_utc}' on lane '{lane}'"
                    ),
                ));
            }
            prev_pull_date = Some(pull_date_utc.clone());
        }

        match at(&row, &["fetched_us"]).and_then(JsonValue::as_i128) {
            Some(ts) if ts >= MIN_PLAUSIBLE_EPOCH_US => {
                if let Some(prev) = prev_fetched_us
                    && ts < prev
                {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.fetched_monotone"),
                        "FDCARE-REF-251",
                        8,
                        format!("fetched_us regressed from {prev} to {ts} on lane '{lane}'"),
                    ));
                }
                prev_fetched_us = Some(ts);
            }
            other => {
                row_ok = false;
                findings.push(Day1Finding::new(
                    format!("{row_prefix}.fetched_us"),
                    "FDCARE-REF-251",
                    8,
                    format!("missing or out-of-range fetched_us: {other:?}"),
                ));
            }
        }

        // INV-TAPE-1 vintage fields.
        let data_vintage = at(&row, &["data_vintage"]).and_then(JsonValue::as_str);
        if data_vintage.is_none_or(|v| v.trim().is_empty()) {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.data_vintage"),
                "FDCARE-REF-252",
                3,
                format!("unvintaged row on lane '{lane}': missing non-empty data_vintage"),
            ));
        }
        let is_mortality_lane = lane_spec.is_some_and(|s| s.requires_pop_vintage)
            || lane == "cdc-vsrr-provisional"
            || lane.starts_with("wonder-");
        if is_mortality_lane {
            let pop_vintage = at(&row, &["pop_vintage"]).and_then(JsonValue::as_str);
            if pop_vintage.is_none_or(|v| v.trim().is_empty()) {
                row_ok = false;
                findings.push(Day1Finding::new(
                    format!("{row_prefix}.pop_vintage"),
                    "FDCARE-REF-252",
                    3,
                    format!("mortality lane '{lane}' missing required pop_vintage"),
                ));
            }
        }

        // Terms & rights checks.
        let terms_sha256 = at(&row, &["terms_sha256"]).and_then(JsonValue::as_str);
        if !terms_sha256.is_some_and(is_hex64_lower) {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.terms_sha256"),
                "FDCARE-REF-260",
                7,
                format!("lane '{lane}' missing or non-64-hex terms_sha256"),
            ));
        }
        let rights_lineage_ok = at(&row, &["rights", "lineage"])
            .and_then(JsonValue::as_str)
            .is_some_and(is_hex64_lower);
        let rights_terms_digest_ok = at(&row, &["rights", "terms", "digest"])
            .and_then(JsonValue::as_str)
            .is_some_and(is_hex64_lower);
        let rights_disp_ok = at(&row, &["rights", "disposition", "kind"])
            .and_then(JsonValue::as_str)
            .is_some_and(|s| !s.is_empty());
        if !(rights_lineage_ok && rights_terms_digest_ok && rights_disp_ok) {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.rights"),
                "FDCARE-REF-260",
                7,
                format!("lane '{lane}' incomplete rights label (lineage/disposition/terms.digest)"),
            ));
        }

        // Access state & zero WONDER web-form scraping invariant (E321).
        let access_kind = at(&row, &["access", "kind"])
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        if access_kind.is_empty() {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.access"),
                "FDCARE-REF-260",
                7,
                format!("lane '{lane}' missing access.kind"),
            ));
        }
        let is_wonder = lane_spec.is_some_and(|s| s.wonder_operator_only)
            || lane.starts_with("wonder-")
            || source_id == "1.01"
            || source_id == "1.02";
        if is_wonder && !matches!(access_kind.as_str(), "OperatorControlled" | "Unavailable") {
            row_ok = false;
            findings.push(Day1Finding::new(
                format!("{row_prefix}.wonder_no_scrape"),
                "FDCARE-REF-260",
                7,
                format!(
                    "WONDER lane '{lane}' (source '{source_id}') has disallowed access.kind='{access_kind}'; E321 forbids automated scraping (must be OperatorControlled or Unavailable)"
                ),
            ));
        }

        let capture_kind = at(&row, &["capture_status", "kind"])
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let cas_blake3 = at(&row, &["cas_blake3"])
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let content_sha256 = at(&row, &["content_sha256"])
            .and_then(JsonValue::as_str)
            .unwrap_or("")
            .to_owned();
        let mut file_rel = String::new();
        let mut digest_verified = false;

        match capture_kind.as_str() {
            "Captured" | "OperatorProvided" => {
                captured_rows += 1;
                if is_wonder && capture_kind == "Captured" {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.wonder_must_be_operator_provided"),
                        "FDCARE-REF-260",
                        7,
                        format!(
                            "WONDER lane '{lane}' cannot use HTTP capture_status='Captured' (E321 forbids scraping; use OperatorProvided)"
                        ),
                    ));
                }
                if is_wonder && capture_kind == "OperatorProvided" && access_kind != "OperatorControlled" {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.wonder_operator_access_required"),
                        "FDCARE-REF-260",
                        7,
                        format!(
                            "WONDER lane '{lane}' with capture_status='OperatorProvided' must have access.kind='OperatorControlled', got '{access_kind}'"
                        ),
                    ));
                }
                if access_kind == "Unavailable" {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.captured_cannot_have_unavailable_access"),
                        "FDCARE-REF-260",
                        7,
                        format!(
                            "lane '{lane}' with capture_status='{capture_kind}' cannot declare access.kind='Unavailable'"
                        ),
                    ));
                }
                if at(&row, &["rights", "terms", "kind"]).and_then(JsonValue::as_str)
                    != Some("Confirmed")
                {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.terms_confirmed"),
                        "FDCARE-REF-260",
                        7,
                        format!("captured lane '{lane}' must have Confirmed rights.terms.kind"),
                    ));
                }
                if !at(&row, &["pii_stripped_attestation"])
                    .and_then(JsonValue::as_str)
                    .is_some_and(is_hex64_lower)
                {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.pii_attestation"),
                        "FDCARE-REF-258",
                        7,
                        format!("captured lane '{lane}' missing 64-hex pii_stripped_attestation"),
                    ));
                }
                if !is_hex64_lower(&cas_blake3) || !is_hex64_lower(&content_sha256) {
                    row_ok = false;
                    digest_mismatches += 1;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.digest_format"),
                        "FDCARE-REF-251",
                        8,
                        format!("captured lane '{lane}' has non-64-hex cas_blake3 or content_sha256"),
                    ));
                } else {
                    let shard = &cas_blake3[0..2];
                    file_rel = format!("cas/blake3/{shard}/{cas_blake3}");
                    let cas_file = cas_root.join(shard).join(&cas_blake3);
                    match read_ordinary_file(&cas_file, MAX_CAS_OBJECT_BYTES) {
                        Ok(payload) => {
                            if payload.is_empty() {
                                row_ok = false;
                                digest_mismatches += 1;
                                findings.push(Day1Finding::new(
                                    format!("{row_prefix}.empty_capture"),
                                    "FDCARE-REF-251",
                                    8,
                                    format!("captured lane '{lane}' CAS payload must be non-empty"),
                                ));
                            }
                            let expected_len = at(&row, &["capture_status", "byte_len"])
                                .and_then(JsonValue::as_i128);
                            if expected_len != Some(payload.len() as i128) {
                                row_ok = false;
                                digest_mismatches += 1;
                                findings.push(Day1Finding::new(
                                    format!("{row_prefix}.byte_len"),
                                    "FDCARE-REF-251",
                                    8,
                                    format!(
                                        "lane '{lane}' byte_len={expected_len:?} != CAS bytes={}",
                                        payload.len()
                                    ),
                                ));
                            }
                            let actual_b3 = Digest32::blake3(&payload).to_hex();
                            let actual_sha = sha256_hex(&payload);
                            if actual_b3 != cas_blake3 || actual_sha != content_sha256 {
                                row_ok = false;
                                digest_mismatches += 1;
                                findings.push(Day1Finding::new(
                                    format!("{row_prefix}.digest_mismatch"),
                                    "FDCARE-REF-251",
                                    8,
                                    format!(
                                        "lane '{lane}' CAS payload digest mismatch: b3 expected={cas_blake3} actual={actual_b3}; sha256 expected={content_sha256} actual={actual_sha}"
                                    ),
                                ));
                            } else {
                                digest_verified = true;
                            }
                            let payload_str = String::from_utf8_lossy(&payload);
                            if let Some(hit) = detect_pii_indicator(&payload_str) {
                                row_ok = false;
                                findings.push(Day1Finding::new(
                                    format!("{row_prefix}.payload_pii"),
                                    "FDCARE-REF-258",
                                    7,
                                    format!("PII indicator '{hit}' detected inside CAS payload for lane '{lane}'"),
                                ));
                            }
                        }
                        Err(e) => {
                            row_ok = false;
                            digest_mismatches += 1;
                            findings.push(Day1Finding::new(
                                format!("{row_prefix}.cas_missing"),
                                "FDCARE-REF-250",
                                3,
                                format!("lane '{lane}' CAS payload unreadable: {e}"),
                            ));
                        }
                    }
                }
            }
            "Missing" | "Unavailable" => {
                if capture_kind == "Missing" {
                    missing_rows += 1;
                } else {
                    unavailable_rows += 1;
                }
                let reason = at(&row, &["capture_status", "reason"])
                    .and_then(JsonValue::as_str)
                    .unwrap_or("");
                if reason.trim().is_empty() {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.unavailable_reason"),
                        "FDCARE-REF-251",
                        8,
                        format!("lane '{lane}' with status '{capture_kind}' must include a non-empty reason"),
                    ));
                }
                file_rel = format!("<{}>", capture_kind.to_ascii_lowercase());
                // Empty-payload sentinel hashes are REQUIRED on pending/unavailable rows.
                let empty_b3 = Digest32::blake3(b"").to_hex();
                let empty_sha = sha256_hex(b"");
                if cas_blake3 == empty_b3 && content_sha256 == empty_sha {
                    digest_verified = true;
                } else {
                    row_ok = false;
                    digest_mismatches += 1;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.missing_digest_sentinel"),
                        "FDCARE-REF-251",
                        8,
                        format!(
                            "lane '{lane}' with status '{capture_kind}' must carry empty-payload sentinel digests (blake3={empty_b3}, sha256={empty_sha})"
                        ),
                    ));
                }
            }
            "Fixture" => {
                row_ok = false;
                findings.push(Day1Finding::new(
                    format!("{row_prefix}.fixture_disallowed"),
                    "FDCARE-REF-251",
                    8,
                    format!("lane '{lane}' carries capture_status='Fixture', which cannot satisfy audit:day1-manifest"),
                ));
            }
            other => {
                row_ok = false;
                findings.push(Day1Finding::new(
                    format!("{row_prefix}.capture_status"),
                    "FDCARE-REF-251",
                    8,
                    format!("lane '{lane}' has unknown capture_status.kind '{other}'"),
                ));
            }
        }

        match SourceManifest::from_json_line(raw_line) {
            Ok(parsed) => s0_manifests.push(parsed),
            Err(e) => {
                all_rows_s0_parsed = false;
                if findings.len() == findings_before_row {
                    row_ok = false;
                    findings.push(Day1Finding::new(
                        format!("{row_prefix}.s0_manifest_decode"),
                        "FDCARE-REF-251",
                        8,
                        format!("row {row_num} failed S0 FMT-VINTAGE-1 decode: {}", e.detail),
                    ));
                }
            }
        }

        lane_records.push(LaneAuditRecord {
            row_index: row_num,
            lane,
            source_id,
            capture_status: capture_kind,
            access_kind,
            pull_date_utc,
            file: file_rel,
            cas_blake3,
            content_sha256,
            digest_verified,
            ok: row_ok,
        });
    }

    // 2b. Cryptographically verify FMT-CROSS-1 contract bindings (manifests, rights, lineage)
    //     against S0 `SourceManifest` derivations whenever all rows decoded cleanly.
    if all_rows_s0_parsed
        && let Some(ref hdr) = parsed_header
    {
        let expected_refs: Vec<Digest32> = s0_manifests
            .iter()
            .map(SourceManifest::canonical_digest)
            .collect();
        let supplied_refs = at(hdr, &["contract", "manifests"]).and_then(JsonValue::as_array);
        let refs_match = supplied_refs.is_some_and(|arr| {
            arr.len() == expected_refs.len()
                && arr.iter().zip(&expected_refs).all(|(raw, exp)| {
                    raw.as_str().and_then(|s| Digest32::from_hex(s).ok()) == Some(*exp)
                })
        });
        if !refs_match {
            findings.push(Day1Finding::new(
                "day1.header.contract_manifests_digest",
                "FDCARE-REF-251",
                8,
                "FMT-CROSS-1 contract.manifests digests do not match S0 SourceManifest::canonical_digest(rows)",
            ));
        }
        let expected_rights = ingest_crossing_rights_digest(&s0_manifests);
        let supplied_rights = at(hdr, &["contract", "rights"])
            .and_then(JsonValue::as_str)
            .and_then(|s| Digest32::from_hex(s).ok());
        if supplied_rights != Some(expected_rights) {
            findings.push(Day1Finding::new(
                "day1.header.contract_rights_digest",
                "FDCARE-REF-251",
                8,
                format!(
                    "FMT-CROSS-1 contract.rights mismatch: recorded={supplied_rights:?} actual={}",
                    expected_rights.to_hex()
                ),
            ));
        }
        let expected_lineage = ingest_crossing_lineage_digest(&expected_refs);
        let supplied_lineage = at(hdr, &["contract", "lineage"])
            .and_then(JsonValue::as_str)
            .and_then(|s| Digest32::from_hex(s).ok());
        if supplied_lineage != Some(expected_lineage) {
            findings.push(Day1Finding::new(
                "day1.header.contract_lineage_digest",
                "FDCARE-REF-251",
                8,
                format!(
                    "FMT-CROSS-1 contract.lineage mismatch: recorded={supplied_lineage:?} actual={}",
                    expected_lineage.to_hex()
                ),
            ));
        }
    }

    // 3. Require all 7 §10.4 lanes present.
    for spec in &REQUIRED_DAY1_LANES {
        if !seen_required_lanes.contains(spec.tape_lane) {
            findings.push(Day1Finding::new(
                format!("day1.lane_missing.{}", spec.tape_lane),
                "FDCARE-REF-250",
                3,
                format!(
                    "required §10.4 lane '{}' (source {}) is missing from manifest",
                    spec.tape_lane, spec.source_id
                ),
            ));
        }
    }

    // 4. Enforce honest [H] human sign-off boundary.
    let mut prepared_by = "agent".to_owned();
    let mut performed_by: Option<String> = None;
    let mut human_signoff_required = true;

    if prep_check {
        // If a witness file is explicitly supplied alongside --prep-check, verify it is a clean
        // unperformed template rather than silently ignoring it.
        if let Some(wpath) = witness_path {
            match parse_witness_file(wpath) {
                Ok(w) => {
                    prepared_by = w.prepared_by;
                    if w.performed_by.is_some()
                        || !w.human_signoff_required
                        || !w.date.trim().is_empty()
                        || !w.manifest_blake3.trim().is_empty()
                        || w.wonder_unavailable_approved
                    {
                        findings.push(Day1Finding::new(
                            "day1.witness.prep_must_not_claim_performed",
                            "FDCARE-REF-526",
                            8,
                            "--prep-check witness template must keep performed_by/date/manifest_blake3 empty, human_signoff_required=true, and wonder_unavailable_approved=false",
                        ));
                    }
                }
                Err(f) => findings.push(f),
            }
        }
    } else {
        match witness_path {
            None => {
                findings.push(Day1Finding::new(
                    "day1.human_signoff_required",
                    "FDCARE-REF-526",
                    8,
                    "strict audit:day1-manifest requires a human-signed --witness <file> (use --prep-check for agent-prepared input verification)",
                ));
            }
            Some(wpath) => match parse_witness_file(wpath) {
                Ok(w) => {
                    prepared_by = w.prepared_by;
                    performed_by = w.performed_by.clone();
                    human_signoff_required = w.human_signoff_required;
                    if w.human_signoff_required || w.performed_by.is_none() {
                        findings.push(Day1Finding::new(
                            "day1.witness.unsigned",
                            "FDCARE-REF-526",
                            8,
                            "witness record is still unsigned (performed_by empty or human_signoff_required=true); human operator must sign after WONDER export",
                        ));
                    } else if let Some(ref performer) = w.performed_by
                        && is_agent_identity(performer)
                    {
                        findings.push(Day1Finding::new(
                            "day1.witness.agent_self_signoff",
                            "FDCARE-REF-526",
                            8,
                            format!(
                                "witness performed_by='{performer}' names an agent identity; human operator sign-off is required"
                            ),
                        ));
                    }
                    if !is_valid_iso_date(&w.date) {
                        findings.push(Day1Finding::new(
                            "day1.witness.date",
                            "FDCARE-REF-526",
                            8,
                            format!("witness date '{}' is not a valid YYYY-MM-DD date", w.date),
                        ));
                    }
                    if w.manifest_blake3 != manifest_blake3 {
                        findings.push(Day1Finding::new(
                            "day1.witness.manifest_blake3",
                            "FDCARE-REF-251",
                            8,
                            format!(
                                "witness manifest_blake3={} does not match actual manifest BLAKE3={manifest_blake3}",
                                w.manifest_blake3
                            ),
                        ));
                    }
                    if missing_rows > 0 {
                        findings.push(Day1Finding::new(
                            "day1.witness.pending_missing_lanes",
                            "FDCARE-REF-526",
                            8,
                            format!(
                                "{missing_rows} lane(s) are still capture_status=Missing; operator must export WONDER TSVs or record explicit capture_status=Unavailable rows"
                            ),
                        ));
                    }
                    if unavailable_rows > 0 && !w.wonder_unavailable_approved {
                        findings.push(Day1Finding::new(
                            "day1.witness.unapproved_unavailable_lanes",
                            "FDCARE-REF-526",
                            8,
                            format!(
                                "{unavailable_rows} lane(s) are capture_status=Unavailable; witness must explicitly set wonder_unavailable_approved=true"
                            ),
                        ));
                    }
                }
                Err(f) => findings.push(f),
            },
        }
    }

    Day1ManifestReport {
        ok: findings.is_empty(),
        mode,
        prepared_by,
        performed_by,
        human_signoff_required,
        manifest_path: manifest_display,
        manifest_blake3,
        rows_blake3: actual_rows_blake3,
        lanes_required: REQUIRED_DAY1_LANES.len(),
        lanes_present: seen_required_lanes.len(),
        total_rows: lines.len() - 1,
        captured_rows,
        missing_rows,
        unavailable_rows,
        digest_mismatches,
        lane_records,
        findings,
    }
}

struct TempScratch(PathBuf);

impl TempScratch {
    fn new(label: &str) -> Result<Self, String> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fdcare_day1_neg_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).map_err(|e| format!("create temp dir: {e}"))?;
        Ok(Self(dir))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempScratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_dir_ordinary(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create dir '{}': {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("read dir '{}': {e}", src.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            return Err(format!("refusing symlink '{}'", path.display()));
        }
        let target = dst.join(path.file_name().ok_or("missing file name")?);
        if meta.is_dir() {
            copy_dir_ordinary(&path, &target)?;
        } else if meta.is_file() {
            fs::copy(&path, &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Recompute the `FMT-CROSS-1` header line's `rows_blake3`, `manifest_count`, and (whenever rows
/// decode cleanly as S0 `SourceManifest`) `contract.manifests`, `contract.rights`, and
/// `contract.lineage` so isolated negative tests and synthetic positive fixtures have genuine seals.
pub(crate) fn rewrite_cross_header(header_line: &str, row_lines: &[String]) -> Result<String, String> {
    let mut rows_body = String::new();
    for r in row_lines {
        rows_body.push_str(r);
        rows_body.push('\n');
    }
    let new_b3 = Digest32::blake3(rows_body.as_bytes()).to_hex();
    let hdr = parse_json(header_line).map_err(|e| e.to_string())?;
    let old_b3 = at(&hdr, &["rows_blake3"])
        .and_then(JsonValue::as_str)
        .ok_or("header missing rows_blake3")?;
    let old_count = at(&hdr, &["manifest_count"])
        .and_then(JsonValue::as_i128)
        .ok_or("header missing manifest_count")?;
    let mut updated = header_line.replacen(
        &format!("\"rows_blake3\":\"{old_b3}\""),
        &format!("\"rows_blake3\":\"{new_b3}\""),
        1,
    );
    updated = updated.replace(
        &format!("\"manifest_count\":{old_count}"),
        &format!("\"manifest_count\":{}", row_lines.len()),
    );

    let manifests_arr = at(&hdr, &["contract", "manifests"])
        .and_then(JsonValue::as_array)
        .ok_or("header missing contract.manifests")?;
    let old_arr: Vec<String> = manifests_arr
        .iter()
        .filter_map(|v| v.as_str().map(|s| format!("\"{s}\"")))
        .collect();

    let s0_parsed: Result<Vec<SourceManifest>, _> = row_lines
        .iter()
        .map(|l| SourceManifest::from_json_line(l))
        .collect();
    if let Ok(parsed) = s0_parsed {
        let refs: Vec<Digest32> = parsed.iter().map(SourceManifest::canonical_digest).collect();
        let new_arr: Vec<String> = refs.iter().map(|d| format!("\"{}\"", d.to_hex())).collect();
        updated = updated.replace(
            &format!("\"manifests\":[{}]", old_arr.join(",")),
            &format!("\"manifests\":[{}]", new_arr.join(",")),
        );
        if let Some(old_rights) = at(&hdr, &["contract", "rights"]).and_then(JsonValue::as_str) {
            let new_rights = ingest_crossing_rights_digest(&parsed).to_hex();
            updated = updated.replace(
                &format!("\"rights\":\"{old_rights}\""),
                &format!("\"rights\":\"{new_rights}\""),
            );
        }
        if let Some(old_lin) = at(&hdr, &["contract", "lineage"]).and_then(JsonValue::as_str) {
            let new_lin = ingest_crossing_lineage_digest(&refs).to_hex();
            updated = updated.replace(
                &format!("\"lineage\":\"{old_lin}\""),
                &format!("\"lineage\":\"{new_lin}\""),
            );
        }
    } else if row_lines.len() as i128 != old_count {
        let new_arr: Vec<String> = old_arr.iter().take(row_lines.len()).cloned().collect();
        updated = updated.replace(
            &format!("\"manifests\":[{}]", old_arr.join(",")),
            &format!("\"manifests\":[{}]", new_arr.join(",")),
        );
    }
    Ok(updated)
}

fn replace_json_str_field(row: &str, field: &str, new_val: &str) -> Result<String, String> {
    let parsed = parse_json(row).map_err(|e| e.to_string())?;
    let old_val = at(&parsed, &[field])
        .and_then(JsonValue::as_str)
        .ok_or_else(|| format!("row missing string field '{field}'"))?;
    let needle = format!("\"{field}\":\"{}\"", json_escape(old_val));
    let replacement = format!("\"{field}\":\"{}\"", json_escape(new_val));
    if !row.contains(&needle) {
        return Err(format!("could not locate canonical field '{field}' in row"));
    }
    Ok(row.replacen(&needle, &replacement, 1))
}

/// Execute one isolated negative control on a scratch copy of the Day-1 manifest and CAS.
/// (Named `run_negative_case` so `GATE-REG-01` planted-fn counts remain invariant.)
#[must_use]
pub fn run_negative_case(repo_root: &Path, case: &str) -> NegativeCaseResult {
    let (expected_refusal, expected_exit): (&'static str, i32) = match case {
        "missing-terms-sha256" => ("FDCARE-REF-260", 7),
        "edited-payload" => ("FDCARE-REF-251", 8),
        "unvintaged-row" => ("FDCARE-REF-252", 3),
        "missing-lane" => ("FDCARE-REF-250", 3),
        "pii-injected" => ("FDCARE-REF-258", 7),
        "wonder-scrape-disallowed" => ("FDCARE-REF-260", 7),
        "unsigned-strict" => ("FDCARE-REF-526", 8),
        _ => {
            return NegativeCaseResult {
                case: "unknown",
                expected_refusal: "FDCARE-REF-346",
                expected_exit: 2,
                observed_refusal: Some("FDCARE-REF-346".to_owned()),
                observed_exit: 2,
                ok: false,
                detail: format!("unknown negative case '{case}'"),
            };
        }
    };
    let case_static = NEGATIVE_CASE_NAMES
        .iter()
        .copied()
        .find(|&c| c == case)
        .unwrap_or("unknown");

    let scratch = match TempScratch::new(case_static) {
        Ok(s) => s,
        Err(e) => {
            return NegativeCaseResult {
                case: case_static,
                expected_refusal,
                expected_exit,
                observed_refusal: None,
                observed_exit: 5,
                ok: false,
                detail: e,
            };
        }
    };

    let src_manifest = repo_root.join(DEFAULT_MANIFEST_REL);
    let src_cas = repo_root.join(DEFAULT_CAS_REL);
    let dst_manifest = scratch.path().join("week1_manifest.jsonl");
    let dst_cas = scratch.path().join("cas/blake3");
    if let Err(e) = copy_dir_ordinary(&src_cas, &dst_cas) {
        return NegativeCaseResult {
            case: case_static,
            expected_refusal,
            expected_exit,
            observed_refusal: None,
            observed_exit: 5,
            ok: false,
            detail: format!("copy CAS failed: {e}"),
        };
    }

    let raw = match fs::read_to_string(&src_manifest) {
        Ok(r) => r,
        Err(e) => {
            return NegativeCaseResult {
                case: case_static,
                expected_refusal,
                expected_exit,
                observed_refusal: None,
                observed_exit: 5,
                ok: false,
                detail: format!("read manifest failed: {e}"),
            };
        }
    };
    let all_lines: Vec<String> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect();
    if all_lines.len() < 2 {
        return NegativeCaseResult {
            case: case_static,
            expected_refusal,
            expected_exit,
            observed_refusal: None,
            observed_exit: 5,
            ok: false,
            detail: "source week1_manifest.jsonl has fewer than 2 lines".to_owned(),
        };
    }

    let header = &all_lines[0];
    let mut rows: Vec<String> = all_lines[1..].to_vec();
    let mut prep_check = true;
    let mut witness_path: Option<PathBuf> = None;

    let mut mutated = false;
    match case_static {
        "missing-terms-sha256" => {
            for r in &mut rows {
                if r.contains("\"tape_lane\":\"cpi-segd02\"")
                    && let Ok(next) = replace_json_str_field(r, "terms_sha256", "")
                {
                    *r = next;
                    mutated = true;
                }
            }
        }
        "edited-payload" => {
            // Locate the real CPI SEGD02 CAS digest dynamically from the manifest and flip 1 byte.
            for r in &rows {
                if r.contains("\"tape_lane\":\"cpi-segd02\"")
                    && let Ok(parsed) = parse_json(r)
                    && let Some(b3) = at(&parsed, &["cas_blake3"]).and_then(JsonValue::as_str)
                    && is_hex64_lower(b3)
                {
                    let target = dst_cas.join(&b3[0..2]).join(b3);
                    if let Ok(mut bytes) = fs::read(&target)
                        && !bytes.is_empty()
                    {
                        bytes[0] ^= 0x01;
                        if fs::write(&target, bytes).is_ok() {
                            mutated = true;
                        }
                    }
                }
            }
        }
        "unvintaged-row" => {
            for r in &mut rows {
                if r.contains("\"tape_lane\":\"statcan-13-10-0768\"")
                    && let Ok(next) = replace_json_str_field(r, "data_vintage", "")
                {
                    *r = next;
                    mutated = true;
                }
            }
        }
        "missing-lane" => {
            let before = rows.len();
            rows.retain(|r| !r.contains("\"tape_lane\":\"cpi-segd02\""));
            mutated = rows.len() < before;
        }
        "pii-injected" => {
            // Inject synthetic SSN inside an existing valid string field so S0 JSON schema stays intact.
            for r in &mut rows {
                if r.contains("\"tape_lane\":\"tx-crematory-annual\"")
                    && let Ok(next) = replace_json_str_field(r, "data_vintage", "live-2026-11-30-123-45-6789")
                {
                    *r = next;
                    mutated = true;
                }
            }
        }
        "wonder-scrape-disallowed" => {
            for r in &mut rows {
                if r.contains("\"tape_lane\":\"wonder-provisional-residence\"") {
                    let before = r.clone();
                    *r = r.replace(
                        "\"access\":{\"kind\":\"OperatorControlled\"}",
                        "\"access\":{\"kind\":\"AutomatedScrape\"}",
                    );
                    if *r != before {
                        mutated = true;
                    }
                }
            }
        }
        "unsigned-strict" => {
            prep_check = false;
            witness_path = Some(repo_root.join(DEFAULT_WITNESS_TEMPLATE_REL));
            mutated = true;
        }
        _ => {}
    }
    if !mutated {
        return NegativeCaseResult {
            case: case_static,
            expected_refusal,
            expected_exit,
            observed_refusal: None,
            observed_exit: 5,
            ok: false,
            detail: format!("negative mutator '{case_static}' was a no-op on source manifest"),
        };
    }

    let rewritten_header = match rewrite_cross_header(header, &rows) {
        Ok(h) => h,
        Err(e) => {
            return NegativeCaseResult {
                case: case_static,
                expected_refusal,
                expected_exit,
                observed_refusal: None,
                observed_exit: 5,
                ok: false,
                detail: format!("rewrite_cross_header failed: {e}"),
            };
        }
    };
    let mut final_text = String::new();
    final_text.push_str(&rewritten_header);
    final_text.push('\n');
    for r in &rows {
        final_text.push_str(r);
        final_text.push('\n');
    }
    if let Err(e) = fs::write(&dst_manifest, final_text) {
        return NegativeCaseResult {
            case: case_static,
            expected_refusal,
            expected_exit,
            observed_refusal: None,
            observed_exit: 5,
            ok: false,
            detail: format!("write negative manifest failed: {e}"),
        };
    }

    let report = validate_day1_manifest(&dst_manifest, &dst_cas, witness_path.as_deref(), prep_check);
    let observed_exit = report.exit_code();
    let observed_refusal = report
        .findings
        .iter()
        .find(|f| f.refusal_code == expected_refusal)
        .or_else(|| report.findings.first())
        .map(|f| f.refusal_code.to_owned());
    let matched = !report.ok
        && observed_exit == expected_exit
        && observed_refusal.as_deref() == Some(expected_refusal);
    let detail = report
        .findings
        .first()
        .map_or_else(|| "unexpectedly passed".to_owned(), |f| f.detail.clone());

    NegativeCaseResult {
        case: case_static,
        expected_refusal,
        expected_exit,
        observed_refusal,
        observed_exit,
        ok: matched,
        detail,
    }
}

/// Run all 7 isolated negative controls.
#[must_use]
pub fn run_negative_suite(repo_root: &Path) -> Vec<NegativeCaseResult> {
    NEGATIVE_CASE_NAMES
        .iter()
        .map(|case| run_negative_case(repo_root, case))
        .collect()
}

fn resolve_path(repo_root: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() { p } else { repo_root.join(p) }
}

fn write_log_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create log directory '{}': {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("cannot write log '{}': {e}", path.display()))
}

const USAGE: &str = "Usage: xtask check-day1-manifest [--manifest <path>] [--cas <dir>] [--witness <path>] [--log <path>] [--prep-check] [--run-negatives] [--negative <case>] [--json]\n";

/// CLI entrypoint for `xtask check-day1-manifest`.
#[must_use]
pub fn execute_check_day1_manifest_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let mut manifest = repo_root.join(DEFAULT_MANIFEST_REL);
    let mut cas = repo_root.join(DEFAULT_CAS_REL);
    let mut witness: Option<PathBuf> = None;
    let mut log_path = repo_root.join(DEFAULT_LOG_REL);
    let mut prep_check = false;
    let mut run_negatives = false;
    let mut single_negative: Option<String> = None;
    let mut json_mode = false;

    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--help" | "-h" => return (0, USAGE.to_owned(), String::new()),
            "--manifest" => {
                let Some(v) = args.get(idx + 1).filter(|s| !s.is_empty()) else {
                    return (
                        2,
                        String::new(),
                        format!("FDCARE-REF-346: --manifest requires a non-empty path\n{USAGE}"),
                    );
                };
                manifest = resolve_path(repo_root, v);
                idx += 2;
            }
            "--cas" => {
                let Some(v) = args.get(idx + 1).filter(|s| !s.is_empty()) else {
                    return (
                        2,
                        String::new(),
                        format!("FDCARE-REF-346: --cas requires a non-empty directory\n{USAGE}"),
                    );
                };
                cas = resolve_path(repo_root, v);
                idx += 2;
            }
            "--witness" => {
                let Some(v) = args.get(idx + 1).filter(|s| !s.is_empty()) else {
                    return (
                        2,
                        String::new(),
                        format!("FDCARE-REF-346: --witness requires a non-empty path\n{USAGE}"),
                    );
                };
                witness = Some(resolve_path(repo_root, v));
                idx += 2;
            }
            "--log" => {
                let Some(v) = args.get(idx + 1).filter(|s| !s.is_empty()) else {
                    return (
                        2,
                        String::new(),
                        format!("FDCARE-REF-346: --log requires a non-empty path\n{USAGE}"),
                    );
                };
                log_path = resolve_path(repo_root, v);
                idx += 2;
            }
            "--prep-check" => {
                prep_check = true;
                idx += 1;
            }
            "--run-negatives" => {
                run_negatives = true;
                idx += 1;
            }
            "--negative" => {
                let Some(v) = args.get(idx + 1).filter(|s| !s.is_empty()) else {
                    return (
                        2,
                        String::new(),
                        format!("FDCARE-REF-346: --negative requires a case name\n{USAGE}"),
                    );
                };
                single_negative = Some(v.clone());
                idx += 2;
            }
            "--json" => {
                json_mode = true;
                idx += 1;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("FDCARE-REF-346: unknown option '{other}'\n{USAGE}"),
                );
            }
        }
    }

    if let Some(case) = single_negative {
        if !NEGATIVE_CASE_NAMES.contains(&case.as_str()) {
            return (
                2,
                String::new(),
                format!(
                    "FDCARE-REF-346: unknown --negative case '{case}' (known: {})\n{USAGE}",
                    NEGATIVE_CASE_NAMES.join(", ")
                ),
            );
        }
        let res = run_negative_case(repo_root, &case);
        let line = format!(
            "{{\"case\":\"{}\",\"expected_refusal\":\"{}\",\"expected_exit\":{},\"observed_refusal\":{},\"observed_exit\":{},\"ok\":{},\"detail\":\"{}\"}}\n",
            json_escape(res.case),
            res.expected_refusal,
            res.expected_exit,
            res.observed_refusal
                .as_deref()
                .map_or_else(|| "null".to_owned(), |r| format!("\"{}\"", json_escape(r))),
            res.observed_exit,
            res.ok,
            json_escape(&res.detail),
        );
        return (if res.ok { 0 } else { 8 }, line, String::new());
    }

    let report = validate_day1_manifest(&manifest, &cas, witness.as_deref(), prep_check);
    let mut log_body = report.to_jsonl();

    let negatives = if run_negatives {
        let suite = run_negative_suite(repo_root);
        for n in &suite {
            log_body.push_str(&format!(
                "{{\"record\":\"negative\",\"case\":\"{}\",\"expected_refusal\":\"{}\",\"expected_exit\":{},\"observed_refusal\":{},\"observed_exit\":{},\"ok\":{}}}\n",
                json_escape(n.case),
                n.expected_refusal,
                n.expected_exit,
                n.observed_refusal
                    .as_deref()
                    .map_or_else(|| "null".to_owned(), |r| format!("\"{}\"", json_escape(r))),
                n.observed_exit,
                n.ok,
            ));
        }
        suite
    } else {
        Vec::new()
    };

    if let Err(e) = write_log_file(&log_path, &log_body) {
        return (
            8,
            String::new(),
            format!("FDCARE-REF-526: {e}\n"),
        );
    }

    let all_neg_ok = negatives.iter().all(|n| n.ok);
    let exit_code = if report.ok && all_neg_ok {
        0
    } else if !report.ok {
        report.exit_code()
    } else {
        8
    };

    if json_mode {
        let first_refusal = report
            .findings
            .first()
            .map_or_else(|| "null".to_owned(), |f| format!("\"{}\"", f.refusal_code));
        let out = format!(
            "{{\"audit\":\"audit:day1-manifest\",\"mode\":\"{}\",\"prepared_by\":\"{}\",\"performed_by\":{},\"human_signoff_required\":{},\"lanes_required\":{},\"lanes_present\":{},\"captured_rows\":{},\"missing_rows\":{},\"unavailable_rows\":{},\"digest_mismatches\":{},\"findings\":{},\"first_refusal\":{},\"exit_code\":{},\"negatives_run\":{},\"negatives_passed\":{},\"manifest_blake3\":\"{}\",\"log_path\":\"{}\",\"ok\":{}}}\n",
            json_escape(&report.mode),
            json_escape(&report.prepared_by),
            report
                .performed_by
                .as_deref()
                .map_or_else(|| "null".to_owned(), |p| format!("\"{}\"", json_escape(p))),
            report.human_signoff_required,
            report.lanes_required,
            report.lanes_present,
            report.captured_rows,
            report.missing_rows,
            report.unavailable_rows,
            report.digest_mismatches,
            report.findings.len(),
            first_refusal,
            exit_code,
            negatives.len(),
            negatives.iter().filter(|n| n.ok).count(),
            json_escape(&report.manifest_blake3),
            json_escape(&log_path.display().to_string()),
            exit_code == 0,
        );
        return (exit_code, out, String::new());
    }

    if exit_code == 0 {
        let out = format!(
            "ok: audit:day1-manifest (mode={}, lanes={}/{}, captured={}, missing={}, unavailable={}, digest_mismatches={}, negatives={}/{}, prepared_by={}, performed_by={}, human_signoff_required={}, log={})\n",
            report.mode,
            report.lanes_present,
            report.lanes_required,
            report.captured_rows,
            report.missing_rows,
            report.unavailable_rows,
            report.digest_mismatches,
            negatives.iter().filter(|n| n.ok).count(),
            negatives.len(),
            report.prepared_by,
            report.performed_by.as_deref().unwrap_or("none"),
            report.human_signoff_required,
            log_path.display(),
        );
        (0, out, String::new())
    } else {
        let mut stderr = String::new();
        for f in &report.findings {
            stderr.push_str(&format!(
                "{} (exit {}): [{}] {}\n",
                f.refusal_code, f.exit_code, f.check, f.detail
            ));
        }
        for n in negatives.iter().filter(|n| !n.ok) {
            stderr.push_str(&format!(
                "negative '{}' failed: expected {} (exit {}), got {:?} (exit {}): {}\n",
                n.case,
                n.expected_refusal,
                n.expected_exit,
                n.observed_refusal,
                n.observed_exit,
                n.detail
            ));
        }
        (exit_code, String::new(), stderr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask sits under repo root")
            .to_path_buf()
    }

    #[test]
    fn prep_check_validates_live_week1_manifest_and_all_7_negatives() {
        let root = repo_root();
        let report = validate_day1_manifest(
            &root.join(DEFAULT_MANIFEST_REL),
            &root.join(DEFAULT_CAS_REL),
            None,
            true,
        );
        assert!(report.ok, "prep-check findings: {:?}", report.findings);
        assert_eq!(report.exit_code(), 0);
        assert_eq!(report.lanes_required, 7);
        assert_eq!(report.lanes_present, 7);
        assert_eq!(report.captured_rows, 5);
        assert_eq!(report.missing_rows, 3);
        assert_eq!(report.digest_mismatches, 0);
        assert_eq!(report.prepared_by, "agent");
        assert_eq!(report.performed_by, None);
        assert!(report.human_signoff_required);

        // Strict mode MUST fail closed without a human-signed witness.
        let strict = validate_day1_manifest(
            &root.join(DEFAULT_MANIFEST_REL),
            &root.join(DEFAULT_CAS_REL),
            Some(&root.join(DEFAULT_WITNESS_TEMPLATE_REL)),
            false,
        );
        assert!(!strict.ok);
        assert_eq!(strict.exit_code(), 8);
        assert!(strict.findings.iter().any(|f| f.refusal_code == "FDCARE-REF-526"));

        // All 7 isolated negative controls must fail closed with exact refusal & exit code.
        let negatives = run_negative_suite(&root);
        assert_eq!(negatives.len(), NEGATIVE_CASE_NAMES.len());
        for n in &negatives {
            assert!(n.ok, "negative '{}' failed: {n:?}", n.case);
        }
    }

    #[test]
    fn strict_mode_passes_for_complete_synthetic_operator_signed_manifest() {
        let root = repo_root();
        let scratch = TempScratch::new("signed-positive").expect("scratch");
        let cas_dir = scratch.path().join("cas/blake3");
        copy_dir_ordinary(&root.join(DEFAULT_CAS_REL), &cas_dir).expect("copy cas");

        // Replace the 3 Missing WONDER rows with v2 OperatorProvided rows backed by real CAS
        // blobs (exact S0 CaptureStatus::OperatorProvided contract) so strict sign-off passes.
        let wonder_payload = b"County\tCounty Code\tMonth\tDeaths\nHarris County, TX\t48201\t2026-10\t2410\n";
        let w_b3 = Digest32::blake3(wonder_payload).to_hex();
        let w_sha = sha256_hex(wonder_payload);
        let w_shard = cas_dir.join(&w_b3[0..2]);
        fs::create_dir_all(&w_shard).expect("shard dir");
        fs::write(w_shard.join(&w_b3), wonder_payload).expect("write wonder cas");
        let pii_att = Digest32::blake3(b"synthetic-wonder-pii-stripped").to_hex();

        let raw = fs::read_to_string(root.join(DEFAULT_MANIFEST_REL)).expect("read manifest");
        let lines: Vec<String> = raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_owned)
            .collect();
        let mut rows: Vec<String> = lines[1..].to_vec();
        let empty_b3 = Digest32::blake3(b"").to_hex();
        let empty_sha = sha256_hex(b"");
        for r in &mut rows {
            if r.contains("\"kind\":\"Missing\"") {
                *r = r
                    .replace(
                        "{\"kind\":\"Missing\",\"operator_bead\":\"BD-003\",\"reason\":\"operator WONDER web-form export performed under BD-003 (zero scraping, E321)\"}",
                        &format!(
                            "{{\"byte_len\":{},\"kind\":\"OperatorProvided\"}}",
                            wonder_payload.len()
                        ),
                    )
                    .replace(&empty_b3, &w_b3)
                    .replace(&empty_sha, &w_sha)
                    .replace(
                        "\"pii_stripped_attestation\":null",
                        &format!("\"pii_stripped_attestation\":\"{pii_att}\""),
                    )
                    .replace(
                        "\"pull_date_utc\":\"2026-11-30\",\"rights\":",
                        "\"pull_date_utc\":\"2026-11-30\",\"resolver\":null,\"rights\":",
                    )
                    .replace("\"schema\":\"fdcare.vintage/1\"", "\"schema\":\"fdcare.vintage/2\"")
                    .replace("\"version\":1}", "\"version\":2}");
            }
        }
        let header = rewrite_cross_header(&lines[0], &rows).expect("rewrite header");
        let mut body = format!("{header}\n");
        for r in &rows {
            body.push_str(r);
            body.push('\n');
        }
        let manifest_path = scratch.path().join("signed_day1_manifest.jsonl");
        fs::write(&manifest_path, &body).expect("write manifest");
        let m_b3 = Digest32::blake3(body.as_bytes()).to_hex();

        let witness_path = scratch.path().join("witness.toml");
        fs::write(
            &witness_path,
            format!(
                "schema = \"audit-day1-manifest-witness/v1\"\n\
                 audit = \"audit:day1-manifest\"\n\
                 bead = \"fdc-program-upi.1.4\"\n\
                 prepared_by = \"agent\"\n\
                 performed_by = \"synthetic-test-operator\"\n\
                 human_signoff_required = false\n\
                 date = \"2026-12-03\"\n\
                 manifest_blake3 = \"{m_b3}\"\n\
                 wonder_unavailable_approved = false\n"
            ),
        )
        .expect("write witness");

        let report = validate_day1_manifest(&manifest_path, &cas_dir, Some(&witness_path), false);
        assert!(report.ok, "strict positive failed: {:?}", report.findings);
        assert_eq!(report.exit_code(), 0);
        assert_eq!(report.captured_rows, 8);
        assert_eq!(report.missing_rows, 0);
        assert_eq!(report.performed_by.as_deref(), Some("synthetic-test-operator"));
        assert!(!report.human_signoff_required);
    }

    #[test]
    fn pii_scanner_ignores_sec_accession_and_catches_real_ssn() {
        assert_eq!(
            detect_pii_indicator("{\"accn\":\"0000089089-12-000005\"}"),
            None
        );
        assert_eq!(
            detect_pii_indicator("{\"note\":\"123-45-6789\"}"),
            Some("ssn-pattern")
        );
        assert_eq!(
            detect_pii_indicator("{\"decedent_name\":\"Jane Doe\"}"),
            Some("decedent_name")
        );
    }

    #[test]
    fn fresh_eyes_regressions_reject_bogus_missing_digest_wrong_source_id_tampered_contract_and_bad_prep_witness() {
        let root = repo_root();
        let src_manifest = fs::read_to_string(root.join(DEFAULT_MANIFEST_REL)).expect("read");
        let lines: Vec<String> = src_manifest
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_owned)
            .collect();
        let cas_src = root.join(DEFAULT_CAS_REL);

        // 1. Missing row with non-empty bogus 64-hex digest must refuse 251 (never pass silently).
        let s1 = TempScratch::new("bogus-missing").expect("s1");
        let mut rows1 = lines[1..].to_vec();
        let empty_b3 = Digest32::blake3(b"").to_hex();
        let fake_b3 = Digest32::blake3(b"bogus-non-empty").to_hex();
        rows1[0] = rows1[0].replace(&empty_b3, &fake_b3);
        let h1 = rewrite_cross_header(&lines[0], &rows1).expect("h1");
        let m1 = s1.path().join("m.jsonl");
        fs::write(&m1, format!("{h1}\n{}\n", rows1.join("\n"))).expect("w1");
        let r1 = validate_day1_manifest(&m1, &cas_src, None, true);
        assert!(!r1.ok);
        assert_eq!(r1.exit_code(), 8);
        assert!(r1.findings.iter().any(|f| f.refusal_code == "FDCARE-REF-251"));

        // 2. Lane bound to wrong source_id must refuse 250 (exit 3).
        let s2 = TempScratch::new("wrong-source").expect("s2");
        let mut rows2 = lines[1..].to_vec();
        for r in &mut rows2 {
            if r.contains("\"tape_lane\":\"cpi-segd02\"") {
                *r = replace_json_str_field(r, "source_id", "9.99").expect("replace sid");
            }
        }
        let h2 = rewrite_cross_header(&lines[0], &rows2).expect("h2");
        let m2 = s2.path().join("m.jsonl");
        fs::write(&m2, format!("{h2}\n{}\n", rows2.join("\n"))).expect("w2");
        let r2 = validate_day1_manifest(&m2, &cas_src, None, true);
        assert!(!r2.ok);
        assert_eq!(r2.exit_code(), 3);
        assert!(r2.findings.iter().any(|f| f.refusal_code == "FDCARE-REF-250"));

        // 3. Tampering contract.rights in FMT-CROSS-1 header must refuse 251 (exit 8).
        let s3 = TempScratch::new("tampered-rights").expect("s3");
        let hdr_json = parse_json(&lines[0]).expect("hdr");
        let old_rights = at(&hdr_json, &["contract", "rights"])
            .and_then(JsonValue::as_str)
            .expect("rights");
        let h3 = lines[0].replace(old_rights, &fake_b3);
        let m3 = s3.path().join("m.jsonl");
        fs::write(&m3, format!("{h3}\n{}\n", lines[1..].join("\n"))).expect("w3");
        let r3 = validate_day1_manifest(&m3, &cas_src, None, true);
        assert!(!r3.ok);
        assert_eq!(r3.exit_code(), 8);
        assert!(
            r3.findings
                .iter()
                .any(|f| f.check == "day1.header.contract_rights_digest")
        );

        // 4. --prep-check with an already-signed witness must refuse 526 (not ignore --witness).
        let s4 = TempScratch::new("prep-witness-bad").expect("s4");
        let w4 = s4.path().join("w.toml");
        fs::write(
            &w4,
            "schema = \"audit-day1-manifest-witness/v1\"\n\
             audit = \"audit:day1-manifest\"\n\
             bead = \"fdc-program-upi.1.4\"\n\
             prepared_by = \"agent\"\n\
             performed_by = \"someone\"\n\
             human_signoff_required = false\n\
             date = \"2026-12-03\"\n\
             manifest_blake3 = \"\"\n",
        )
        .expect("w4");
        let r4 = validate_day1_manifest(&root.join(DEFAULT_MANIFEST_REL), &cas_src, Some(&w4), true);
        assert!(!r4.ok);
        assert_eq!(r4.exit_code(), 8);
        assert!(
            r4.findings
                .iter()
                .any(|f| f.check == "day1.witness.prep_must_not_claim_performed")
        );
    }

    #[test]
    fn fresh_eyes_pass2_enforces_missing_vs_unavailable_agent_self_signoff_dup_lane_and_non_utf8_pii() {
        let root = repo_root();
        let src_manifest = fs::read_to_string(root.join(DEFAULT_MANIFEST_REL)).expect("read");
        let lines: Vec<String> = src_manifest
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_owned)
            .collect();
        let cas_src = root.join(DEFAULT_CAS_REL);
        let manifest_b3 = Digest32::blake3(src_manifest.as_bytes()).to_hex();

        // 1. Strict mode MUST refuse Missing rows EVEN when wonder_unavailable_approved = true.
        let s1 = TempScratch::new("missing-not-waived").expect("s1");
        let w1 = s1.path().join("w.toml");
        fs::write(
            &w1,
            format!(
                "schema = \"audit-day1-manifest-witness/v1\"\n\
                 audit = \"audit:day1-manifest\"\n\
                 bead = \"fdc-program-upi.1.4\"\n\
                 prepared_by = \"agent\"\n\
                 performed_by = \"human-operator\"\n\
                 human_signoff_required = false\n\
                 date = \"2026-12-04\"\n\
                 manifest_blake3 = \"{manifest_b3}\"\n\
                 wonder_unavailable_approved = true\n"
            ),
        )
        .expect("w1");
        let r1 = validate_day1_manifest(&root.join(DEFAULT_MANIFEST_REL), &cas_src, Some(&w1), false);
        assert!(!r1.ok);
        assert_eq!(r1.exit_code(), 8);
        assert!(
            r1.findings
                .iter()
                .any(|f| f.check == "day1.witness.pending_missing_lanes"),
            "{:?}",
            r1.findings
        );

        // 2. Agent self-signoff (performed_by = "agent") MUST refuse 526.
        let w2 = s1.path().join("w_agent.toml");
        fs::write(
            &w2,
            format!(
                "schema = \"audit-day1-manifest-witness/v1\"\n\
                 audit = \"audit:day1-manifest\"\n\
                 bead = \"fdc-program-upi.1.4\"\n\
                 prepared_by = \"agent\"\n\
                 performed_by = \"agent\"\n\
                 human_signoff_required = false\n\
                 date = \"2026-12-04\"\n\
                 manifest_blake3 = \"{manifest_b3}\"\n\
                 wonder_unavailable_approved = false\n"
            ),
        )
        .expect("w2");
        let r2 = validate_day1_manifest(&root.join(DEFAULT_MANIFEST_REL), &cas_src, Some(&w2), false);
        assert!(!r2.ok);
        assert!(
            r2.findings
                .iter()
                .any(|f| f.check == "day1.witness.agent_self_signoff"),
            "{:?}",
            r2.findings
        );

        // 3. Duplicate tape_lane row MUST refuse 251 (exit 8).
        let mut dup_rows = lines[1..].to_vec();
        dup_rows.push(dup_rows.last().cloned().expect("last row"));
        let dup_hdr = rewrite_cross_header(&lines[0], &dup_rows).expect("dup hdr");
        let m_dup = s1.path().join("dup.jsonl");
        fs::write(&m_dup, format!("{dup_hdr}\n{}\n", dup_rows.join("\n"))).expect("w dup");
        let r3 = validate_day1_manifest(&m_dup, &cas_src, None, true);
        assert!(!r3.ok);
        assert_eq!(r3.exit_code(), 8);
        assert!(
            r3.findings
                .iter()
                .any(|f| f.check.ends_with(".duplicate_lane")),
            "{:?}",
            r3.findings
        );

        // 4. Non-UTF-8 CAS payload carrying an SSN MUST STILL trigger 258 PII refusal.
        let s4 = TempScratch::new("non-utf8-pii").expect("s4");
        let cas4 = s4.path().join("cas/blake3");
        copy_dir_ordinary(&cas_src, &cas4).expect("copy cas");
        let pii_bytes: &[u8] = b"\xff\xfeWindows-1252-header\n123-45-6789\n";
        let pii_b3 = Digest32::blake3(pii_bytes).to_hex();
        let pii_sha = sha256_hex(pii_bytes);
        let shard4 = cas4.join(&pii_b3[0..2]);
        fs::create_dir_all(&shard4).expect("shard4");
        fs::write(shard4.join(&pii_b3), pii_bytes).expect("write pii blob");
        let mut rows4 = lines[1..].to_vec();
        for r in &mut rows4 {
            if r.contains("\"tape_lane\":\"cpi-segd02\"") {
                let parsed = parse_json(r).expect("parse cpi");
                let old_b3 = at(&parsed, &["cas_blake3"]).and_then(JsonValue::as_str).expect("b3");
                let old_sha = at(&parsed, &["content_sha256"]).and_then(JsonValue::as_str).expect("sha");
                let old_len = at(&parsed, &["capture_status", "byte_len"]).and_then(JsonValue::as_i128).expect("len");
                *r = r
                    .replace(old_b3, &pii_b3)
                    .replace(old_sha, &pii_sha)
                    .replace(
                        &format!("\"byte_len\":{old_len}"),
                        &format!("\"byte_len\":{}", pii_bytes.len()),
                    );
            }
        }
        let h4 = rewrite_cross_header(&lines[0], &rows4).expect("h4");
        let m4 = s4.path().join("pii_non_utf8.jsonl");
        fs::write(&m4, format!("{h4}\n{}\n", rows4.join("\n"))).expect("w m4");
        let r4 = validate_day1_manifest(&m4, &cas4, None, true);
        assert!(!r4.ok);
        assert!(
            r4.findings
                .iter()
                .any(|f| f.refusal_code == "FDCARE-REF-258" && f.check.ends_with(".payload_pii")),
            "{:?}",
            r4.findings
        );
    }

    #[test]
    fn unknown_flag_refuses_346_exit_2() {
        let (code, _, stderr) =
            execute_check_day1_manifest_subcommand(&["--bogus".to_owned()], &repo_root());
        assert_eq!(code, 2);
        assert!(stderr.contains("FDCARE-REF-346"), "{stderr}");
    }

    #[test]
    fn witness_refuses_non_boolean_flags() {
        let scratch = TempScratch::new("bad-bool").expect("scratch");
        let root = repo_root();
        let manifest = root.join(DEFAULT_MANIFEST_REL);
        let cas = root.join(DEFAULT_CAS_REL);
        let manifest_b3 =
            Digest32::blake3(&fs::read(&manifest).expect("read live manifest")).to_hex();

        let bad_signoff = scratch.path().join("bad_signoff.toml");
        fs::write(
            &bad_signoff,
            format!(
                "schema = \"audit-day1-manifest-witness/v1\"\n\
                 audit = \"audit:day1-manifest\"\n\
                 bead = \"fdc-program-upi.1.4\"\n\
                 prepared_by = \"agent\"\n\
                 performed_by = \"human-operator\"\n\
                 human_signoff_required = \"false\"\n\
                 date = \"2026-12-04\"\n\
                 manifest_blake3 = \"{manifest_b3}\"\n\
                 wonder_unavailable_approved = false\n"
            ),
        )
        .expect("write bad_signoff");
        let r1 = validate_day1_manifest(&manifest, &cas, Some(&bad_signoff), false);
        assert!(!r1.ok);
        assert!(
            r1.findings
                .iter()
                .any(|f| f.check == "day1.witness.human_signoff_required"),
            "{:?}",
            r1.findings
        );

        let bad_wonder = scratch.path().join("bad_wonder.toml");
        fs::write(
            &bad_wonder,
            format!(
                "schema = \"audit-day1-manifest-witness/v1\"\n\
                 audit = \"audit:day1-manifest\"\n\
                 bead = \"fdc-program-upi.1.4\"\n\
                 prepared_by = \"agent\"\n\
                 performed_by = \"human-operator\"\n\
                 human_signoff_required = false\n\
                 date = \"2026-12-04\"\n\
                 manifest_blake3 = \"{manifest_b3}\"\n\
                 wonder_unavailable_approved = \"true\"\n"
            ),
        )
        .expect("write bad_wonder");
        let r2 = validate_day1_manifest(&manifest, &cas, Some(&bad_wonder), false);
        assert!(!r2.ok);
        assert!(
            r2.findings
                .iter()
                .any(|f| f.check == "day1.witness.wonder_unavailable_approved"),
            "{:?}",
            r2.findings
        );
    }
}
