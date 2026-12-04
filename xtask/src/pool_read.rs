//! Agent-prepared `audit:pool-read` validator for `[H] BD-017` (`fdc-program-upi.1.18`,
//! plan §20, §24, §39.2; `OPEN-TRUST-1`, `ODR-06`, `ODR-11`, `RISK-03`).
//!
//! Validates a curator's pooled-care statutory read record covering:
//! - `CA-ON`: Ontario FBCSA `§53(2)` and O. Reg. 30/11 (remains `Unread` / `[U]` if source text
//!   is unreachable, e.g., HTTP 403 per `RISK-03` / `ODR-11`).
//! - `US-FL`: Florida ch. 497 — BOTH questions: (1) meaning of `"its"` care fund (`§497.268`),
//!   and (2) per-cemetery licensing (`Part II`, `§§497.260–497.287`).
//! - `US-TX`: Texas Health & Safety Code ch. 712 (`§§712.021–.041`) perpetual-care fund rules.
//!
//! Hard invariants enforced:
//! - **Zero rows labelled `Verified`** (`FDCARE-REF-490`, exit `7`): every row must be strictly
//!   `Assumed` or `Unread` until the distinct non-author verifier confirms under `BD-309` (`ODR-06`).
//! - Every row has a non-empty `citation`, `provision`, `source_url`, and valid ISO `as_of` date;
//!   in strict curator mode, also non-empty `curator`, valid ISO `date`, and `reading` / `reading_class`.
//! - If `source_digest_or_none == "none"` on `CA-ON §53(2)` (or any unread source), `status` MUST
//!   remain `Unread` (`[U]`, refusing `FDCARE-REF-110`, exit `3` if upgraded to `Assumed`).
//! - Whenever `source_digest_or_none != "none"` and `--cas <dir>` is supplied, the validator
//!   cryptographically re-derives BLAKE3 (and/or SHA-256) from the stored CAS object (`0` mismatches;
//!   `FDCARE-REF-251`, exit `8` on mismatch; `FDCARE-REF-250`, exit `3` on missing CAS).
//! - Header records `OPEN-TRUST-1` disposition (per-cemetery default retained), names `BD-309` as
//!   the verifier re-check step, and names `BD-004`'s M0 route (`Synthetic/Assumed`).
//! - Preserves the honest `[H]` boundary: `--prep-check` verifies the agent-prepared blank template
//!   (`planning/audits/pool-read-template.toml`) contains zero fabricated readings and stamps
//!   `prepared_by="agent"`, `performed_by=null`, `human_signoff_required=true`; strict mode FAILS
//!   CLOSED (`FDCARE-REF-526`, exit `8`) until a human law curator completes and signs a dated record.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::Digest32;

use crate::toml_lite::{self, Value as TomlValue};
use crate::workspace::sha256_hex;

/// Default relative path to the agent-prepared human-fillable template.
pub const DEFAULT_TEMPLATE_REL: &str = "planning/audits/pool-read-template.toml";
/// Default relative path to the structured JSONL audit log required by BD-017.
pub const DEFAULT_LOG_REL: &str = "target/test-logs/pool-read.jsonl";

const MAX_RECORD_BYTES: u64 = 2 * 1024 * 1024;
const MAX_CAS_BYTES: u64 = 32 * 1024 * 1024;

/// Required jurisdictions in `audit:pool-read`.
pub const REQUIRED_JURISDICTIONS: [&str; 3] = ["CA-ON", "US-FL", "US-TX"];

/// Required statutory question slots (`(jurisdiction, question_slug)`).
pub const REQUIRED_QUESTION_SLOTS: [(&str, &str); 4] = [
    ("CA-ON", "pooled-care-fund"),
    ("US-FL", "its-fund-meaning"),
    ("US-FL", "cemetery-licensing"),
    ("US-TX", "perpetual-care-fund"),
];

/// Canonical refusal failure returned by `validate_pool_read`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolReadFinding {
    pub check: String,
    pub refusal_code: &'static str,
    pub exit_code: i32,
    pub detail: String,
}

impl PoolReadFinding {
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

/// Per-row audit outcome logged into `target/test-logs/pool-read.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolRowAudit {
    pub id: String,
    pub jurisdiction: String,
    pub provision: String,
    pub question: String,
    pub citation: String,
    pub status: String,
    pub source_digest_or_none: String,
    pub digest_verified: bool,
    pub curator: String,
    pub date: String,
    pub ok: bool,
}

/// Full verification summary for `audit:pool-read`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolReadReport {
    pub ok: bool,
    pub mode: String,
    pub record_path: String,
    pub record_blake3: String,
    pub prepared_by: String,
    pub performed_by: Option<String>,
    pub human_signoff_required: bool,
    pub open_trust_1_disposition: String,
    pub verifier_recheck_bead: String,
    pub verifier_route_bead: String,
    pub verifier_route: String,
    pub jurisdictions_present: usize,
    pub total_rows: usize,
    pub assumed_rows: usize,
    pub unread_rows: usize,
    pub verified_rows: usize,
    pub rows: Vec<PoolRowAudit>,
    pub findings: Vec<PoolReadFinding>,
}

impl PoolReadReport {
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

    /// Render the canonical JSONL audit log (`target/test-logs/pool-read.jsonl`).
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for r in &self.rows {
            out.push_str(&format!(
                "{{\"record\":\"row\",\"id\":\"{}\",\"jurisdiction\":\"{}\",\"provision\":\"{}\",\"question\":\"{}\",\"citation\":\"{}\",\"status\":\"{}\",\"source_digest_or_none\":\"{}\",\"digest_verified\":{},\"curator\":\"{}\",\"date\":\"{}\",\"ok\":{}}}\n",
                json_escape(&r.id),
                json_escape(&r.jurisdiction),
                json_escape(&r.provision),
                json_escape(&r.question),
                json_escape(&r.citation),
                json_escape(&r.status),
                json_escape(&r.source_digest_or_none),
                r.digest_verified,
                json_escape(&r.curator),
                json_escape(&r.date),
                r.ok,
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
            "{{\"record\":\"summary\",\"audit\":\"audit:pool-read\",\"bead\":\"fdc-program-upi.1.18\",\"mode\":\"{}\",\"record_path\":\"{}\",\"record_blake3\":\"{}\",\"prepared_by\":\"{}\",\"performed_by\":{},\"human_signoff_required\":{},\"open_trust_1_disposition\":\"{}\",\"verifier_recheck_bead\":\"{}\",\"verifier_route_bead\":\"{}\",\"verifier_route\":\"{}\",\"jurisdictions_required\":3,\"jurisdictions_present\":{},\"total_rows\":{},\"assumed_rows\":{},\"unread_rows\":{},\"verified_rows\":{},\"findings\":{},\"exit_code\":{},\"ok\":{}}}\n",
            json_escape(&self.mode),
            json_escape(&self.record_path),
            json_escape(&self.record_blake3),
            json_escape(&self.prepared_by),
            performed_json,
            self.human_signoff_required,
            json_escape(&self.open_trust_1_disposition),
            json_escape(&self.verifier_recheck_bead),
            json_escape(&self.verifier_route_bead),
            json_escape(&self.verifier_route),
            self.jurisdictions_present,
            self.total_rows,
            self.assumed_rows,
            self.unread_rows,
            self.verified_rows,
            self.findings.len(),
            self.exit_code(),
            self.ok,
        ));
        out
    }
}

/// Result of one isolated negative control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolNegativeResult {
    pub case: &'static str,
    pub expected_refusal: &'static str,
    pub expected_exit: i32,
    pub observed_refusal: Option<String>,
    pub observed_exit: i32,
    pub ok: bool,
    pub detail: String,
}

/// All 7 isolated negative controls verified by `--run-negatives`.
pub const POOL_NEGATIVE_CASES: [&str; 7] = [
    "verified-label",
    "missing-citation",
    "missing-jurisdiction",
    "on-unread-marked-assumed",
    "missing-bd309-recheck",
    "cas-digest-mismatch",
    "unsigned-template-strict",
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

fn verify_cas_digest(cas_dir: &Path, digest: &str) -> Result<(), (&'static str, i32, String)> {
    let shard = &digest[0..2];
    let sharded = cas_dir.join(shard).join(digest);
    let flat = cas_dir.join(digest);
    let target = if fs::symlink_metadata(&sharded).is_ok() {
        sharded
    } else if fs::symlink_metadata(&flat).is_ok() {
        flat
    } else {
        return Err((
            "FDCARE-REF-250",
            3,
            format!(
                "CAS source object '{}' not found under '{}'",
                digest,
                cas_dir.display()
            ),
        ));
    };
    let bytes = read_ordinary_file(&target, MAX_CAS_BYTES)
        .map_err(|e| ("FDCARE-REF-251", 8, e))?;
    if bytes.is_empty() {
        return Err((
            "FDCARE-REF-251",
            8,
            format!("CAS statutory source object '{}' must be non-empty", target.display()),
        ));
    }
    let actual_b3 = Digest32::blake3(&bytes).to_hex();
    let actual_sha = sha256_hex(&bytes);
    if actual_b3 != digest && actual_sha != digest {
        return Err((
            "FDCARE-REF-251",
            8,
            format!(
                "CAS digest mismatch for '{}': blake3={actual_b3} sha256={actual_sha}",
                target.display()
            ),
        ));
    }
    Ok(())
}

/// Validate an `audit:pool-read` TOML record (and optionally re-derive source digests from `cas_dir`).
#[must_use]
pub fn validate_pool_read(
    record_path: &Path,
    cas_dir: Option<&Path>,
    prep_check: bool,
) -> PoolReadReport {
    let mut findings = Vec::new();
    let mut row_audits = Vec::new();
    let mode = if prep_check { "prep-check" } else { "strict" }.to_owned();
    let path_display = record_path.display().to_string();

    let raw_bytes = match read_ordinary_file(record_path, MAX_RECORD_BYTES) {
        Ok(b) => b,
        Err(e) => {
            findings.push(PoolReadFinding::new(
                "pool_read.read",
                "FDCARE-REF-110",
                3,
                e,
            ));
            return PoolReadReport {
                ok: false,
                mode,
                record_path: path_display,
                record_blake3: String::new(),
                prepared_by: "agent".to_owned(),
                performed_by: None,
                human_signoff_required: true,
                open_trust_1_disposition: String::new(),
                verifier_recheck_bead: String::new(),
                verifier_route_bead: String::new(),
                verifier_route: String::new(),
                jurisdictions_present: 0,
                total_rows: 0,
                assumed_rows: 0,
                unread_rows: 0,
                verified_rows: 0,
                rows: row_audits,
                findings,
            };
        }
    };
    let record_blake3 = Digest32::blake3(&raw_bytes).to_hex();
    let raw_text = match String::from_utf8(raw_bytes) {
        Ok(t) => t,
        Err(e) => {
            findings.push(PoolReadFinding::new(
                "pool_read.utf8",
                "FDCARE-REF-526",
                8,
                format!("record is not valid UTF-8: {e}"),
            ));
            return PoolReadReport {
                ok: false,
                mode,
                record_path: path_display,
                record_blake3,
                prepared_by: "agent".to_owned(),
                performed_by: None,
                human_signoff_required: true,
                open_trust_1_disposition: String::new(),
                verifier_recheck_bead: String::new(),
                verifier_route_bead: String::new(),
                verifier_route: String::new(),
                jurisdictions_present: 0,
                total_rows: 0,
                assumed_rows: 0,
                unread_rows: 0,
                verified_rows: 0,
                rows: row_audits,
                findings,
            };
        }
    };

    let doc = match toml_lite::parse(&raw_text) {
        Ok(d) => d,
        Err(e) => {
            findings.push(PoolReadFinding::new(
                "pool_read.toml",
                "FDCARE-REF-526",
                8,
                format!("TOML parse error: {e}"),
            ));
            return PoolReadReport {
                ok: false,
                mode,
                record_path: path_display,
                record_blake3,
                prepared_by: "agent".to_owned(),
                performed_by: None,
                human_signoff_required: true,
                open_trust_1_disposition: String::new(),
                verifier_recheck_bead: String::new(),
                verifier_route_bead: String::new(),
                verifier_route: String::new(),
                jurisdictions_present: 0,
                total_rows: 0,
                assumed_rows: 0,
                unread_rows: 0,
                verified_rows: 0,
                rows: row_audits,
                findings,
            };
        }
    };

    let get_str = |key: &str| -> String {
        doc.get(key)
            .and_then(TomlValue::as_str)
            .unwrap_or("")
            .to_owned()
    };

    if get_str("schema") != "audit-pool-read/v1" {
        findings.push(PoolReadFinding::new(
            "pool_read.schema",
            "FDCARE-REF-526",
            8,
            format!("expected schema='audit-pool-read/v1', got '{}'", get_str("schema")),
        ));
    }
    if get_str("audit") != "audit:pool-read" {
        findings.push(PoolReadFinding::new(
            "pool_read.audit",
            "FDCARE-REF-526",
            8,
            format!("expected audit='audit:pool-read', got '{}'", get_str("audit")),
        ));
    }
    if get_str("bead") != "fdc-program-upi.1.18" {
        findings.push(PoolReadFinding::new(
            "pool_read.bead",
            "FDCARE-REF-526",
            8,
            format!("expected bead='fdc-program-upi.1.18', got '{}'", get_str("bead")),
        ));
    }

    let prepared_by = get_str("prepared_by");
    if prepared_by.trim().is_empty() {
        findings.push(PoolReadFinding::new(
            "pool_read.prepared_by",
            "FDCARE-REF-526",
            8,
            "missing non-empty prepared_by",
        ));
    }
    let performed_raw = get_str("performed_by");
    let performed_by = if performed_raw.trim().is_empty() {
        None
    } else {
        Some(performed_raw)
    };
    let human_signoff_required = match doc.get("human_signoff_required").and_then(TomlValue::as_bool)
    {
        Some(v) => v,
        None => {
            findings.push(PoolReadFinding::new(
                "pool_read.human_signoff_required_type",
                "FDCARE-REF-526",
                8,
                "record missing boolean field 'human_signoff_required'",
            ));
            true
        }
    };

    let open_trust_1_disposition = get_str("open_trust_1_disposition");
    if !open_trust_1_disposition
        .to_ascii_lowercase()
        .contains("per-cemetery")
    {
        findings.push(PoolReadFinding::new(
            "pool_read.open_trust_1_disposition",
            "FDCARE-REF-526",
            8,
            "open_trust_1_disposition must record that the per-cemetery default is retained",
        ));
    }
    let verifier_recheck_bead = get_str("verifier_recheck_bead");
    if verifier_recheck_bead != "BD-309" {
        findings.push(PoolReadFinding::new(
            "pool_read.verifier_recheck_bead",
            "FDCARE-REF-526",
            8,
            format!("verifier_recheck_bead must be 'BD-309', got '{verifier_recheck_bead}'"),
        ));
    }
    let verifier_route_bead = get_str("verifier_route_bead");
    if verifier_route_bead != "BD-004" {
        findings.push(PoolReadFinding::new(
            "pool_read.verifier_route_bead",
            "FDCARE-REF-526",
            8,
            format!("verifier_route_bead must be 'BD-004', got '{verifier_route_bead}'"),
        ));
    }
    let verifier_route = get_str("verifier_route");
    if !(verifier_route.contains("Synthetic") && verifier_route.contains("Assumed")) {
        findings.push(PoolReadFinding::new(
            "pool_read.verifier_route",
            "FDCARE-REF-526",
            8,
            format!(
                "verifier_route must state BD-004 Synthetic/Assumed route, got '{verifier_route}'"
            ),
        ));
    }

    if prep_check {
        // Template prep-check MUST ensure the agent did NOT fabricate human sign-off.
        if performed_by.is_some() || !human_signoff_required {
            findings.push(PoolReadFinding::new(
                "pool_read.prep_must_not_claim_performed",
                "FDCARE-REF-526",
                8,
                "agent-prepared template must keep performed_by=\"\" and human_signoff_required=true",
            ));
        }
    } else if performed_by.is_none() || human_signoff_required {
        findings.push(PoolReadFinding::new(
            "pool_read.human_signoff_required",
            "FDCARE-REF-526",
            8,
            "strict audit:pool-read requires human curator sign-off (non-empty performed_by and human_signoff_required=false)",
        ));
    } else if let Some(ref performer) = performed_by
        && is_agent_identity(performer)
    {
        findings.push(PoolReadFinding::new(
            "pool_read.agent_self_signoff",
            "FDCARE-REF-526",
            8,
            format!(
                "performed_by='{performer}' names an agent identity; BD-017 requires a human law curator"
            ),
        ));
    }

    // Validate CAS directory if supplied.
    if let Some(cdir) = cas_dir {
        match fs::symlink_metadata(cdir) {
            Ok(meta) if !meta.file_type().is_symlink() && meta.is_dir() => {}
            Ok(_) => findings.push(PoolReadFinding::new(
                "pool_read.cas_dir",
                "FDCARE-REF-251",
                8,
                format!("CAS directory '{}' must be an ordinary directory (no symlinks)", cdir.display()),
            )),
            Err(e) => findings.push(PoolReadFinding::new(
                "pool_read.cas_dir",
                "FDCARE-REF-250",
                3,
                format!("CAS directory '{}' unreadable: {e}", cdir.display()),
            )),
        }
    }

    let rows_val = doc.get("row").and_then(TomlValue::as_array);
    let mut seen_jurisdictions = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut seen_slots = BTreeSet::new();
    let mut assumed_rows = 0usize;
    let mut unread_rows = 0usize;
    let mut verified_rows = 0usize;

    match rows_val {
        None => findings.push(PoolReadFinding::new(
            "pool_read.rows_missing",
            "FDCARE-REF-110",
            3,
            "record contains no [[row]] entries",
        )),
        Some(rows) => {
            for (idx, row_val) in rows.iter().enumerate() {
                let row_prefix = format!("pool_read.row[{}]", idx + 1);
                let mut row_ok = true;
                let rstr = |k: &str| -> String {
                    row_val
                        .get(k)
                        .and_then(TomlValue::as_str)
                        .unwrap_or("")
                        .to_owned()
                };
                let id = rstr("id");
                let jurisdiction = rstr("jurisdiction");
                let provision = rstr("provision");
                let question = rstr("question");
                let citation = rstr("citation");
                let source_url = rstr("source_url");
                let as_of = rstr("as_of");
                let source_digest = rstr("source_digest_or_none");
                let reading = rstr("reading");
                let reading_class = rstr("reading_class");
                let confidence_note = rstr("confidence_note");
                let status = rstr("status");
                let curator = rstr("curator");
                let date = rstr("date");

                if id.trim().is_empty() {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.id"),
                        "FDCARE-REF-526",
                        8,
                        "row missing non-empty id",
                    ));
                } else if !seen_ids.insert(id.clone()) {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.duplicate_id"),
                        "FDCARE-REF-526",
                        8,
                        format!("duplicate row id '{id}'"),
                    ));
                }

                if REQUIRED_JURISDICTIONS.contains(&jurisdiction.as_str()) {
                    seen_jurisdictions.insert(jurisdiction.clone());
                } else {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.jurisdiction"),
                        "FDCARE-REF-113",
                        3,
                        format!("unsupported or blank jurisdiction '{jurisdiction}'"),
                    ));
                }
                if question.trim().is_empty() {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.question"),
                        "FDCARE-REF-110",
                        3,
                        format!("row '{id}' missing statutory question slug"),
                    ));
                } else if !seen_slots.insert((jurisdiction.clone(), question.clone())) {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.duplicate_slot"),
                        "FDCARE-REF-526",
                        8,
                        format!("duplicate statutory question slot '{jurisdiction}/{question}'"),
                    ));
                }

                if provision.trim().is_empty() {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.provision"),
                        "FDCARE-REF-110",
                        3,
                        format!("row '{id}' missing provision"),
                    ));
                }
                if citation.trim().is_empty() {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.citation"),
                        "FDCARE-REF-110",
                        3,
                        format!("row '{id}' missing citation"),
                    ));
                }
                if source_url.trim().is_empty() {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.source_url"),
                        "FDCARE-REF-110",
                        3,
                        format!("row '{id}' missing source_url"),
                    ));
                }

                // Status check: ZERO rows may ever be Verified at BD-017.
                match status.as_str() {
                    "Assumed" => assumed_rows += 1,
                    "Unread" => unread_rows += 1,
                    "Verified" => {
                        verified_rows += 1;
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.no_verified_label"),
                            "FDCARE-REF-490",
                            7,
                            format!(
                                "row '{id}' illegally labelled Verified; BD-017 permits ONLY Assumed or Unread until BD-309 verifier confirmation"
                            ),
                        ));
                    }
                    other => {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.status"),
                            "FDCARE-REF-490",
                            7,
                            format!(
                                "row '{id}' has invalid status '{other}' (expected Assumed or Unread)"
                            ),
                        ));
                    }
                }

                // Source digest validation & ON [U] unread guard (ODR-11 / RISK-03).
                let mut digest_verified = false;
                if source_digest == "none" {
                    if status == "Assumed" {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.unread_source_cannot_be_assumed"),
                            "FDCARE-REF-110",
                            3,
                            format!(
                                "row '{id}' ({jurisdiction}) has source_digest_or_none='none' and MUST remain status='Unread' ([U])"
                            ),
                        ));
                    } else {
                        digest_verified = true;
                    }
                } else if is_hex64_lower(&source_digest) {
                    if let Some(cdir) = cas_dir {
                        match verify_cas_digest(cdir, &source_digest) {
                            Ok(()) => digest_verified = true,
                            Err((code, exit, detail)) => {
                                row_ok = false;
                                findings.push(PoolReadFinding::new(
                                    format!("{row_prefix}.cas_digest"),
                                    code,
                                    exit,
                                    detail,
                                ));
                            }
                        }
                    } else if !prep_check {
                        // Never claim digest_verified=true without re-deriving from CAS!
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.cas_dir_required"),
                            "FDCARE-REF-250",
                            3,
                            format!(
                                "row '{id}' declares source_digest_or_none='{source_digest}' but --cas <dir> was not provided to re-derive it"
                            ),
                        ));
                    }
                } else {
                    row_ok = false;
                    findings.push(PoolReadFinding::new(
                        format!("{row_prefix}.source_digest_or_none"),
                        "FDCARE-REF-251",
                        8,
                        format!(
                            "row '{id}' source_digest_or_none must be 'none' or 64-hex lowercase digest, got '{source_digest}'"
                        ),
                    ));
                }

                if prep_check {
                    // Agent template MUST NOT fabricate curator readings, curator name, dates, digests, or Assumed status.
                    if !reading.trim().is_empty()
                        || !curator.trim().is_empty()
                        || !as_of.trim().is_empty()
                        || !date.trim().is_empty()
                        || source_digest != "none"
                        || reading_class != "unread"
                        || status != "Unread"
                    {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.prep_no_fabricated_reading"),
                            "FDCARE-REF-526",
                            8,
                            format!(
                                "agent-prepared template row '{id}' must leave reading/curator/as_of/date blank, source_digest_or_none='none', reading_class='unread', and status='Unread'"
                            ),
                        ));
                    }
                } else {
                    // Strict curator-signed mode requires complete dates, curator, confidence note, and reading.
                    if !is_valid_iso_date(&as_of) {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.as_of"),
                            "FDCARE-REF-110",
                            3,
                            format!("row '{id}' has invalid as_of ISO date '{as_of}'"),
                        ));
                    }
                    if !is_valid_iso_date(&date) {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.date"),
                            "FDCARE-REF-526",
                            8,
                            format!("row '{id}' has invalid curator date '{date}'"),
                        ));
                    }
                    if curator.trim().is_empty() {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.curator"),
                            "FDCARE-REF-526",
                            8,
                            format!("row '{id}' missing curator identifier"),
                        ));
                    } else if is_agent_identity(&curator) {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.curator_cannot_be_agent"),
                            "FDCARE-REF-526",
                            8,
                            format!(
                                "row '{id}' curator='{curator}' names an agent identity; human law curator required"
                            ),
                        ));
                    }
                    if reading.trim().is_empty() {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.reading"),
                            "FDCARE-REF-526",
                            8,
                            format!("row '{id}' missing curator one-sentence reading"),
                        ));
                    }
                    if confidence_note.trim().is_empty() {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.confidence_note"),
                            "FDCARE-REF-526",
                            8,
                            format!("row '{id}' missing curator confidence_note"),
                        ));
                    }
                    if !matches!(
                        reading_class.as_str(),
                        "pooled_allowed" | "per_cemetery_only" | "unclear" | "unread"
                    ) {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.reading_class"),
                            "FDCARE-REF-526",
                            8,
                            format!("row '{id}' invalid reading_class '{reading_class}'"),
                        ));
                    }
                    if status == "Unread" && reading_class != "unread" {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.unread_class_mismatch"),
                            "FDCARE-REF-110",
                            3,
                            format!(
                                "row '{id}' has status='Unread' so reading_class must be 'unread', got '{reading_class}'"
                            ),
                        ));
                    }
                    if status == "Assumed" && reading_class == "unread" {
                        row_ok = false;
                        findings.push(PoolReadFinding::new(
                            format!("{row_prefix}.assumed_cannot_be_unread"),
                            "FDCARE-REF-110",
                            3,
                            format!(
                                "row '{id}' has status='Assumed' and cannot carry reading_class='unread'"
                            ),
                        ));
                    }
                }

                row_audits.push(PoolRowAudit {
                    id,
                    jurisdiction,
                    provision,
                    question,
                    citation,
                    status,
                    source_digest_or_none: source_digest,
                    digest_verified,
                    curator,
                    date,
                    ok: row_ok,
                });
            }
        }
    }

    // Require all 3 jurisdictions and all 4 statutory question slots.
    for jur in REQUIRED_JURISDICTIONS {
        if !seen_jurisdictions.contains(jur) {
            findings.push(PoolReadFinding::new(
                format!("pool_read.missing_jurisdiction.{jur}"),
                "FDCARE-REF-113",
                3,
                format!("required jurisdiction '{jur}' is missing from audit:pool-read"),
            ));
        }
    }
    for (jur, question) in REQUIRED_QUESTION_SLOTS {
        if !seen_slots.contains(&(jur.to_owned(), question.to_owned())) {
            findings.push(PoolReadFinding::new(
                format!("pool_read.missing_question.{jur}.{question}"),
                "FDCARE-REF-110",
                3,
                format!("required statutory question '{jur}/{question}' is missing"),
            ));
        }
    }

    PoolReadReport {
        ok: findings.is_empty(),
        mode,
        record_path: path_display,
        record_blake3,
        prepared_by,
        performed_by,
        human_signoff_required,
        open_trust_1_disposition,
        verifier_recheck_bead,
        verifier_route_bead,
        verifier_route,
        jurisdictions_present: seen_jurisdictions.len(),
        total_rows: row_audits.len(),
        assumed_rows,
        unread_rows,
        verified_rows,
        rows: row_audits,
        findings,
    }
}

struct TempScratch(PathBuf);

impl TempScratch {
    fn new(label: &str) -> Result<Self, String> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fdcare_pool_read_neg_{label}_{}_{seq}",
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

/// Build a synthetic curator-signed fixture + CAS files solely for self-testing the validator
/// and its isolated negative controls (never persisted as a repository audit record).
fn build_synthetic_curator_fixture(dir: &Path) -> Result<(PathBuf, PathBuf, String), String> {
    let cas_dir = dir.join("cas");
    fs::create_dir_all(&cas_dir).map_err(|e| e.to_string())?;
    let write_cas = |payload: &[u8]| -> Result<String, String> {
        let b3 = Digest32::blake3(payload).to_hex();
        let shard = cas_dir.join(&b3[0..2]);
        fs::create_dir_all(&shard).map_err(|e| e.to_string())?;
        fs::write(shard.join(&b3), payload).map_err(|e| e.to_string())?;
        Ok(b3)
    };
    let fl_fund_digest = write_cas(b"SYNTHETIC TEST FIXTURE: FL 497.268 care fund text")?;
    let fl_lic_digest = write_cas(b"SYNTHETIC TEST FIXTURE: FL 497.263 licensing text")?;
    let tx_digest = write_cas(b"SYNTHETIC TEST FIXTURE: TX HSC ch. 712 care fund text")?;

    let toml = format!(
        "schema = \"audit-pool-read/v1\"\n\
         audit = \"audit:pool-read\"\n\
         bead = \"fdc-program-upi.1.18\"\n\
         prepared_by = \"agent\"\n\
         performed_by = \"synthetic-test-curator\"\n\
         human_signoff_required = false\n\
         open_trust_1_disposition = \"per-cemetery-default-retained\"\n\
         verifier_recheck_bead = \"BD-309\"\n\
         verifier_route_bead = \"BD-004\"\n\
         verifier_route = \"Synthetic/Assumed until verifier engagement (ODR-06)\"\n\
         \n\
         [[row]]\n\
         id = \"CA-ON-FBCSA-53-2\"\n\
         jurisdiction = \"CA-ON\"\n\
         provision = \"FBCSA 2002 s.53(2) & O. Reg. 30/11\"\n\
         question = \"pooled-care-fund\"\n\
         citation = \"S.O. 2002, c. 33, s. 53(2)\"\n\
         source_url = \"https://www.ontario.ca/laws/statute/02f33\"\n\
         as_of = \"2026-12-03\"\n\
         source_digest_or_none = \"none\"\n\
         reading = \"Source returned HTTP 403 twice (RISK-03); primary text unread, stays [U].\"\n\
         reading_class = \"unread\"\n\
         confidence_note = \"Unreachable primary source; per-cemetery default retained.\"\n\
         status = \"Unread\"\n\
         curator = \"synthetic-test-curator\"\n\
         date = \"2026-12-03\"\n\
         \n\
         [[row]]\n\
         id = \"US-FL-497-268-FUND\"\n\
         jurisdiction = \"US-FL\"\n\
         provision = \"Fla. Stat. ch. 497, s. 497.268\"\n\
         question = \"its-fund-meaning\"\n\
         citation = \"Fla. Stat. § 497.268 (2026)\"\n\
         source_url = \"https://www.leg.state.fl.us/Statutes/index.cfm?App_mode=Display_Statute&URL=0400-0499/0497/Sections/0497.268.html\"\n\
         as_of = \"2026-12-03\"\n\
         source_digest_or_none = \"{fl_fund_digest}\"\n\
         reading = \"Synthetic fixture reading: per-cemetery care trust default retained pending BD-309.\"\n\
         reading_class = \"per_cemetery_only\"\n\
         confidence_note = \"Synthetic test fixture only.\"\n\
         status = \"Assumed\"\n\
         curator = \"synthetic-test-curator\"\n\
         date = \"2026-12-03\"\n\
         \n\
         [[row]]\n\
         id = \"US-FL-497-LICENSING\"\n\
         jurisdiction = \"US-FL\"\n\
         provision = \"Fla. Stat. ch. 497, Part II (ss. 497.260-497.287)\"\n\
         question = \"cemetery-licensing\"\n\
         citation = \"Fla. Stat. § 497.263 (2026)\"\n\
         source_url = \"https://www.flsenate.gov/Laws/Statutes/2026/497.263\"\n\
         as_of = \"2026-12-03\"\n\
         source_digest_or_none = \"{fl_lic_digest}\"\n\
         reading = \"Synthetic fixture reading: each cemetery licensed separately; per-cemetery default retained.\"\n\
         reading_class = \"per_cemetery_only\"\n\
         confidence_note = \"Synthetic test fixture only.\"\n\
         status = \"Assumed\"\n\
         curator = \"synthetic-test-curator\"\n\
         date = \"2026-12-03\"\n\
         \n\
         [[row]]\n\
         id = \"US-TX-HSC-712\"\n\
         jurisdiction = \"US-TX\"\n\
         provision = \"Tex. Health & Safety Code ch. 712 (ss. 712.021-712.041)\"\n\
         question = \"perpetual-care-fund\"\n\
         citation = \"Tex. Health & Safety Code ch. 712\"\n\
         source_url = \"https://tcss.legis.texas.gov/resources/HS/htm/HS.712.htm\"\n\
         as_of = \"2026-12-03\"\n\
         source_digest_or_none = \"{tx_digest}\"\n\
         reading = \"Synthetic fixture reading: per-cemetery trust fund under ch. 712; per-cemetery default retained.\"\n\
         reading_class = \"per_cemetery_only\"\n\
         confidence_note = \"Synthetic test fixture only.\"\n\
         status = \"Assumed\"\n\
         curator = \"synthetic-test-curator\"\n\
         date = \"2026-12-03\"\n"
    );
    let rec_path = dir.join("pool-read-synthetic.toml");
    fs::write(&rec_path, &toml).map_err(|e| e.to_string())?;
    Ok((rec_path, cas_dir, tx_digest))
}

/// Execute one isolated negative control (never named `planted`/`plant_` per `GATE-REG-01`).
#[must_use]
pub fn run_negative_case(repo_root: &Path, case: &str) -> PoolNegativeResult {
    let (expected_refusal, expected_exit): (&'static str, i32) = match case {
        "verified-label" => ("FDCARE-REF-490", 7),
        "missing-citation" => ("FDCARE-REF-110", 3),
        "missing-jurisdiction" => ("FDCARE-REF-113", 3),
        "on-unread-marked-assumed" => ("FDCARE-REF-110", 3),
        "missing-bd309-recheck" => ("FDCARE-REF-526", 8),
        "cas-digest-mismatch" => ("FDCARE-REF-251", 8),
        "unsigned-template-strict" => ("FDCARE-REF-526", 8),
        _ => {
            return PoolNegativeResult {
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
    let case_static = POOL_NEGATIVE_CASES
        .iter()
        .copied()
        .find(|&c| c == case)
        .unwrap_or("unknown");

    if case_static == "unsigned-template-strict" {
        let report = validate_pool_read(&repo_root.join(DEFAULT_TEMPLATE_REL), None, false);
        let observed_exit = report.exit_code();
        let observed_refusal = report
            .findings
            .iter()
            .find(|f| f.refusal_code == expected_refusal)
            .or_else(|| report.findings.first())
            .map(|f| f.refusal_code.to_owned());
        let ok = !report.ok
            && observed_exit == expected_exit
            && observed_refusal.as_deref() == Some(expected_refusal);
        let detail = report
            .findings
            .first()
            .map_or_else(|| "unexpectedly passed".to_owned(), |f| f.detail.clone());
        return PoolNegativeResult {
            case: case_static,
            expected_refusal,
            expected_exit,
            observed_refusal,
            observed_exit,
            ok,
            detail,
        };
    }

    let scratch = match TempScratch::new(case_static) {
        Ok(s) => s,
        Err(e) => {
            return PoolNegativeResult {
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
    let (rec_path, cas_dir, tx_digest) = match build_synthetic_curator_fixture(scratch.path()) {
        Ok(v) => v,
        Err(e) => {
            return PoolNegativeResult {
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

    let mut content = match fs::read_to_string(&rec_path) {
        Ok(c) => c,
        Err(e) => {
            return PoolNegativeResult {
                case: case_static,
                expected_refusal,
                expected_exit,
                observed_refusal: None,
                observed_exit: 5,
                ok: false,
                detail: e.to_string(),
            };
        }
    };

    let before = content.clone();
    let mut mutated = false;
    match case_static {
        "verified-label" => {
            content = content.replacen("status = \"Assumed\"", "status = \"Verified\"", 1);
            mutated = content != before && fs::write(&rec_path, &content).is_ok();
        }
        "missing-citation" => {
            content = content.replace("citation = \"Fla. Stat. § 497.268 (2026)\"", "citation = \"\"");
            mutated = content != before && fs::write(&rec_path, &content).is_ok();
        }
        "missing-jurisdiction" => {
            if let Some(pos) = content.find("[[row]]\nid = \"US-TX-HSC-712\"") {
                content.truncate(pos);
                mutated = content != before && fs::write(&rec_path, &content).is_ok();
            }
        }
        "on-unread-marked-assumed" => {
            content = content.replacen("status = \"Unread\"", "status = \"Assumed\"", 1);
            mutated = content != before && fs::write(&rec_path, &content).is_ok();
        }
        "missing-bd309-recheck" => {
            content = content.replace("verifier_recheck_bead = \"BD-309\"", "verifier_recheck_bead = \"\"");
            mutated = content != before && fs::write(&rec_path, &content).is_ok();
        }
        "cas-digest-mismatch" => {
            let cas_file = cas_dir.join(&tx_digest[0..2]).join(&tx_digest);
            mutated = fs::write(&cas_file, b"TAMPERED TX STATUTE TEXT").is_ok();
        }
        _ => {}
    }
    if !mutated {
        return PoolNegativeResult {
            case: case_static,
            expected_refusal,
            expected_exit,
            observed_refusal: None,
            observed_exit: 5,
            ok: false,
            detail: format!("negative mutator '{case_static}' was a no-op"),
        };
    }

    let report = validate_pool_read(&rec_path, Some(&cas_dir), false);
    let observed_exit = report.exit_code();
    let observed_refusal = report
        .findings
        .iter()
        .find(|f| f.refusal_code == expected_refusal)
        .or_else(|| report.findings.first())
        .map(|f| f.refusal_code.to_owned());
    let ok = !report.ok
        && observed_exit == expected_exit
        && observed_refusal.as_deref() == Some(expected_refusal);
    let detail = report
        .findings
        .first()
        .map_or_else(|| "unexpectedly passed".to_owned(), |f| f.detail.clone());

    PoolNegativeResult {
        case: case_static,
        expected_refusal,
        expected_exit,
        observed_refusal,
        observed_exit,
        ok,
        detail,
    }
}

/// Run all 7 isolated negative controls.
#[must_use]
pub fn run_negative_suite(repo_root: &Path) -> Vec<PoolNegativeResult> {
    POOL_NEGATIVE_CASES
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

const USAGE: &str = "Usage: xtask check-pool-read [--file <path>] [--cas <dir>] [--log <path>] [--prep-check] [--run-negatives] [--negative <case>] [--json]\n";

/// CLI entrypoint for `xtask check-pool-read`.
#[must_use]
pub fn execute_check_pool_read_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let mut record = repo_root.join(DEFAULT_TEMPLATE_REL);
    let mut cas: Option<PathBuf> = None;
    let mut log_path = repo_root.join(DEFAULT_LOG_REL);
    let mut prep_check = false;
    let mut run_negatives = false;
    let mut single_negative: Option<String> = None;
    let mut json_mode = false;

    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--help" | "-h" => return (0, USAGE.to_owned(), String::new()),
            "--file" => {
                let Some(v) = args.get(idx + 1).filter(|s| !s.is_empty()) else {
                    return (
                        2,
                        String::new(),
                        format!("FDCARE-REF-346: --file requires a non-empty path\n{USAGE}"),
                    );
                };
                record = resolve_path(repo_root, v);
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
                cas = Some(resolve_path(repo_root, v));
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
        if !POOL_NEGATIVE_CASES.contains(&case.as_str()) {
            return (
                2,
                String::new(),
                format!(
                    "FDCARE-REF-346: unknown --negative case '{case}' (known: {})\n{USAGE}",
                    POOL_NEGATIVE_CASES.join(", ")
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

    let report = validate_pool_read(&record, cas.as_deref(), prep_check);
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
        return (8, String::new(), format!("FDCARE-REF-526: {e}\n"));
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
            "{{\"audit\":\"audit:pool-read\",\"mode\":\"{}\",\"prepared_by\":\"{}\",\"performed_by\":{},\"human_signoff_required\":{},\"jurisdictions_present\":{},\"total_rows\":{},\"assumed_rows\":{},\"unread_rows\":{},\"verified_rows\":{},\"findings\":{},\"first_refusal\":{},\"exit_code\":{},\"verifier_recheck_bead\":\"{}\",\"verifier_route_bead\":\"{}\",\"negatives_run\":{},\"negatives_passed\":{},\"record_blake3\":\"{}\",\"log_path\":\"{}\",\"ok\":{}}}\n",
            json_escape(&report.mode),
            json_escape(&report.prepared_by),
            report
                .performed_by
                .as_deref()
                .map_or_else(|| "null".to_owned(), |p| format!("\"{}\"", json_escape(p))),
            report.human_signoff_required,
            report.jurisdictions_present,
            report.total_rows,
            report.assumed_rows,
            report.unread_rows,
            report.verified_rows,
            report.findings.len(),
            first_refusal,
            exit_code,
            json_escape(&report.verifier_recheck_bead),
            json_escape(&report.verifier_route_bead),
            negatives.len(),
            negatives.iter().filter(|n| n.ok).count(),
            json_escape(&report.record_blake3),
            json_escape(&log_path.display().to_string()),
            exit_code == 0,
        );
        return (exit_code, out, String::new());
    }

    if exit_code == 0 {
        let out = format!(
            "ok: audit:pool-read (mode={}, jurisdictions={}/3, rows={}, assumed={}, unread={}, verified={}, negatives={}/{}, prepared_by={}, performed_by={}, human_signoff_required={}, log={})\n",
            report.mode,
            report.jurisdictions_present,
            report.total_rows,
            report.assumed_rows,
            report.unread_rows,
            report.verified_rows,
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
    fn template_passes_prep_check_fails_strict_and_all_7_negatives_pass() {
        let root = repo_root();
        let template = root.join(DEFAULT_TEMPLATE_REL);

        let prep = validate_pool_read(&template, None, true);
        assert!(prep.ok, "prep-check failed: {:?}", prep.findings);
        assert_eq!(prep.jurisdictions_present, 3);
        assert_eq!(prep.total_rows, 4);
        assert_eq!(prep.verified_rows, 0);
        assert_eq!(prep.unread_rows, 4);
        assert_eq!(prep.prepared_by, "agent");
        assert_eq!(prep.performed_by, None);
        assert!(prep.human_signoff_required);

        let strict = validate_pool_read(&template, None, false);
        assert!(!strict.ok);
        assert_eq!(strict.exit_code(), 8);
        assert!(strict.findings.iter().any(|f| f.refusal_code == "FDCARE-REF-526"));

        let negatives = run_negative_suite(&root);
        assert_eq!(negatives.len(), POOL_NEGATIVE_CASES.len());
        for n in &negatives {
            assert!(n.ok, "negative '{}' failed: {n:?}", n.case);
        }
    }

    #[test]
    fn synthetic_curator_signed_fixture_passes_strict_mode_with_cas_verification() {
        let scratch = TempScratch::new("positive").expect("scratch");
        let (rec_path, cas_dir, _) =
            build_synthetic_curator_fixture(scratch.path()).expect("build fixture");
        let report = validate_pool_read(&rec_path, Some(&cas_dir), false);
        assert!(report.ok, "strict positive failed: {:?}", report.findings);
        assert_eq!(report.exit_code(), 0);
        assert_eq!(report.jurisdictions_present, 3);
        assert_eq!(report.total_rows, 4);
        assert_eq!(report.assumed_rows, 3);
        assert_eq!(report.unread_rows, 1);
        assert_eq!(report.verified_rows, 0);
        assert_eq!(report.performed_by.as_deref(), Some("synthetic-test-curator"));
        assert!(!report.human_signoff_required);
    }

    #[test]
    fn fresh_eyes_regressions_refuse_unverified_cas_duplicates_contradictory_class_and_blank_confidence() {
        let scratch = TempScratch::new("regressions").expect("scratch");
        let (rec_path, cas_dir, _) =
            build_synthetic_curator_fixture(scratch.path()).expect("build fixture");
        let base = fs::read_to_string(&rec_path).expect("read base");

        // 1. Strict mode with 64-hex source digests but NO --cas dir must refuse 250 (never lie digest_verified=true).
        let no_cas = validate_pool_read(&rec_path, None, false);
        assert!(!no_cas.ok);
        assert_eq!(no_cas.exit_code(), 3);
        assert!(no_cas.findings.iter().any(|f| f.refusal_code == "FDCARE-REF-250"));
        assert!(
            no_cas
                .rows
                .iter()
                .filter(|r| r.source_digest_or_none != "none")
                .all(|r| !r.digest_verified),
            "must never stamp digest_verified=true without CAS verification"
        );

        // 2. Contradictory status=Assumed with reading_class=unread must refuse 110 (exit 3).
        let p2 = scratch.path().join("contradictory.toml");
        fs::write(
            &p2,
            base.replacen("reading_class = \"per_cemetery_only\"", "reading_class = \"unread\"", 1),
        )
        .expect("w2");
        let r2 = validate_pool_read(&p2, Some(&cas_dir), false);
        assert!(!r2.ok);
        assert_eq!(r2.exit_code(), 3);
        assert!(
            r2.findings
                .iter()
                .any(|f| f.check.ends_with(".assumed_cannot_be_unread"))
        );

        // 3. Blank confidence_note in strict mode must refuse 526 (exit 8).
        let p3 = scratch.path().join("blank_conf.toml");
        fs::write(
            &p3,
            base.replacen("confidence_note = \"Synthetic test fixture only.\"", "confidence_note = \"\"", 1),
        )
        .expect("w3");
        let r3 = validate_pool_read(&p3, Some(&cas_dir), false);
        assert!(!r3.ok);
        assert_eq!(r3.exit_code(), 8);
        assert!(r3.findings.iter().any(|f| f.check.ends_with(".confidence_note")));

        // 4. Duplicate statutory question slot must refuse 526 (exit 8).
        let p4 = scratch.path().join("dup_slot.toml");
        let dup_row = base
            .split("[[row]]\nid = \"US-TX-HSC-712\"")
            .nth(1)
            .expect("tx row");
        fs::write(
            &p4,
            format!("{base}\n[[row]]\nid = \"US-TX-HSC-712-DUP\"{dup_row}"),
        )
        .expect("w4");
        let r4 = validate_pool_read(&p4, Some(&cas_dir), false);
        assert!(!r4.ok);
        assert_eq!(r4.exit_code(), 8);
        assert!(r4.findings.iter().any(|f| f.check.ends_with(".duplicate_slot")));
    }

    #[test]
    fn fresh_eyes_pass2_refuses_agent_self_signoff_empty_cas_and_blank_question() {
        let scratch = TempScratch::new("pass2").expect("scratch");
        let (rec_path, cas_dir, tx_digest) =
            build_synthetic_curator_fixture(scratch.path()).expect("build fixture");
        let base = fs::read_to_string(&rec_path).expect("read base");

        // 1. Agent self-signoff (performed_by="agent" and curator="agent") must refuse 526.
        let p1 = scratch.path().join("agent_self.toml");
        fs::write(
            &p1,
            base.replace("performed_by = \"synthetic-test-curator\"", "performed_by = \"agent\"")
                .replace("curator = \"synthetic-test-curator\"", "curator = \"agent\""),
        )
        .expect("w1");
        let r1 = validate_pool_read(&p1, Some(&cas_dir), false);
        assert!(!r1.ok);
        assert_eq!(r1.exit_code(), 8);
        assert!(r1.findings.iter().any(|f| f.check == "pool_read.agent_self_signoff"));
        assert!(
            r1.findings
                .iter()
                .any(|f| f.check.ends_with(".curator_cannot_be_agent"))
        );

        // 2. Empty 0-byte CAS object matching blake3(b"") must refuse 251 (exit 8).
        let empty_b3 = Digest32::blake3(b"").to_hex();
        let empty_shard = cas_dir.join(&empty_b3[0..2]);
        fs::create_dir_all(&empty_shard).expect("empty shard");
        fs::write(empty_shard.join(&empty_b3), b"").expect("write empty cas");
        let p2 = scratch.path().join("empty_cas.toml");
        fs::write(&p2, base.replace(&tx_digest, &empty_b3)).expect("w2");
        let r2 = validate_pool_read(&p2, Some(&cas_dir), false);
        assert!(!r2.ok);
        assert_eq!(r2.exit_code(), 8);
        assert!(r2.findings.iter().any(|f| f.refusal_code == "FDCARE-REF-251"));

        // 3. Blank question slug must refuse 110 (exit 3).
        let p3 = scratch.path().join("blank_q.toml");
        fs::write(
            &p3,
            base.replacen("question = \"perpetual-care-fund\"", "question = \"\"", 1),
        )
        .expect("w3");
        let r3 = validate_pool_read(&p3, Some(&cas_dir), false);
        assert!(!r3.ok);
        assert_eq!(r3.exit_code(), 3);
        assert!(r3.findings.iter().any(|f| f.check.ends_with(".question")));

        // 4. Non-boolean human_signoff_required must refuse 526 explicitly.
        let p4 = scratch.path().join("bad_bool.toml");
        fs::write(
            &p4,
            base.replacen(
                "human_signoff_required = false",
                "human_signoff_required = \"false\"",
                1,
            ),
        )
        .expect("w4");
        let r4 = validate_pool_read(&p4, Some(&cas_dir), false);
        assert!(!r4.ok);
        assert_eq!(r4.exit_code(), 8);
        assert!(
            r4.findings
                .iter()
                .any(|f| f.check == "pool_read.human_signoff_required_type"),
            "{:?}",
            r4.findings
        );
    }

    #[test]
    fn unknown_flag_refuses_346_exit_2() {
        let (code, _, stderr) =
            execute_check_pool_read_subcommand(&["--bogus".to_owned()], &repo_root());
        assert_eq!(code, 2);
        assert!(stderr.contains("FDCARE-REF-346"), "{stderr}");
    }
}
