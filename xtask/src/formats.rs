//! `xtask freeze-formats --check` and `xtask formats` (`ADR-LEDGER-03`, §12.3–§12.4, App. K.2, `BD-034`).
//!
//! Enforces the M0 persisted & wire format freeze:
//! - Validates `registries/formats.toml` covers all 63 Appendix K `FMT-*` entries with canonical
//!   H.1 `[meta]` BLAKE3 digest and zero duplicates.
//! - Verifies each frozen M0 binary format (`goldens/formats/<FMT>.golden.toml`) against the
//!   **real** hand-written little-endian encoders and decoders in `fdcare-ledger::formats`
//!   (`golden:formats-m0`), plus exact binary-decoder <-> `fuzz:<format>` list equality and
//!   bounded zero-panic fuzz execution.
//! - Verifies `FMT-SCALAR-1` mandatory `BD-034` / `ADR-LEDGER-09` fixtures.
//! - Verifies frozen text and registry formats against their pinned goldens and readers.
//! - `--emit-golden <FMT-ID>` writes a missing golden from its live generator and refuses to
//!   rewrite a filed golden whose bytes differ.
//! - Verifies version bumps (`N+1`) require an explicit `[[migration]]` record keeping historic
//!   bytes/proofs and an N-1 reader.
//! - Enforces `ADR-LEDGER-03` dependency lints: zero `serde` in binary-format crates, and zero
//!   persisted types imported from `asupersync`, `FrankenSim`, `fsqlite`, or `FA`.
//! - Tracks every `pending` M0 format with its owning bead (for `BD-064` `--strict-no-pending`)
//!   and leaves M1+ formats `draft`.
//! - Emits structured non-PII `schema_version = 1` JSONL logs to `target/test-logs/formats-freeze.jsonl`.

#![forbid(unsafe_code)]

mod assetbase;
pub(crate) mod inventory;
mod issuer_mirror;
mod trust_base;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::e2e::log::{JsonValue, parse_json};
use crate::stack::{
    ClosureReceipt, ClosureWireVersion, FMT_CLOSURE_1_SCHEMA_SIGNATURE, RebuildAttestation,
    RetrievalReceipt, SiblingTreeDigest,
};
use fdcare_core::acts::{HumanId, HumanRoleKey};
use fdcare_core::ids::{Digest32, RoleId, Sha256, TenantId};
use fdcare_core::registry::{TomlValue, canonical_digest, load_meta, parse_toml};
use fdcare_core::rights::lineage::{ARM_D_OVERTURE_RELEASE, OvertureLicence, OvertureTheme};
use fdcare_core::rights::terms::{
    FMT_TERMS_1_SCHEMA_SIGNATURE, TermsDocument, TermsError, TermsRow, TermsWireVersion,
};
use fdcare_core::rights::{LicenceObligation, ShareAlikeLicence};
use fdcare_ledger::formats::{
    FROZEN_M0_BINARY_FORMATS, FrozenFormatBundle, N_MINUS_1_NONE_TOKEN, VecFormatTraceSink,
    build_all_frozen_binary_bundles, bytes_to_hex, run_all_binary_fuzzers,
    verify_bd034_scalar_fixtures, verify_pinned_golden_toml,
};

/// Default JSONL log path for `xtask freeze-formats` and `e2e:formats-freeze`.
pub const DEFAULT_FORMATS_LOG_RELPATH: &str = "target/test-logs/formats-freeze.jsonl";

/// Relative path to the format freeze registry.
pub const FORMATS_REGISTRY_RELPATH: &str = "registries/formats.toml";

/// Relative path to the M0 format goldens directory.
pub const FORMATS_GOLDENS_RELDIR: &str = "goldens/formats";

/// Relative path to the `golden:formats-m0` manifest recording inputs and source digests.
pub const FORMATS_MANIFEST_RELPATH: &str = "goldens/formats/manifest.toml";

/// The 15 text/registry/JSONL M0 formats frozen directly (`BD-034`, `BD-055` `FMT-VERBS-1`,
/// `BD-009` `FMT-VINTAGE-1` + `FMT-CROSS-1`, fdc-97uu `FMT-TERMS-1`, `BD-225` `FMT-CLOSURE-1`,
/// `BD-040` `FMT-ISSUER-MIRROR-1`, `BD-043` `FMT-ASSETBASE-CORE-1` + `FMT-ASSETBASE-ODBL-1`, ADR-SUB-12 `FMT-TRUSTBASE-1`;
/// plus `FMT-ENV-1` frozen by `BD-054` and `FMT-EVIDBUNDLE-1` frozen by `BD-227`).
pub const FROZEN_M0_TEXT_FORMATS: &[&str] = &[
    "FMT-STACK-1",
    "FMT-ALLOW-1",
    "FMT-LIFT-1",
    "FMT-ASK-1",
    "FMT-RESACT-1",
    "FMT-EDITION-1",
    "FMT-VERBS-1",
    "FMT-VINTAGE-1",
    "FMT-CROSS-1",
    "FMT-TERMS-1",
    "FMT-CLOSURE-1",
    issuer_mirror::FORMAT,
    "FMT-ASSETBASE-CORE-1",
    "FMT-ASSETBASE-ODBL-1",
    trust_base::FORMAT,
];

/// Binary-format crates where `serde` is unconditionally forbidden (`ADR-LEDGER-03`).
pub const BINARY_FORMAT_CRATES: &[&str] = &[
    "fdcare-core",
    "fdcare-claim",
    "fdcare-ledger",
    "fdcare-sealer",
    "fdcare-law",
    "fdcare-world",
    "fdcare-gym",
    "fdcare-runtime",
];

/// Persisted-format crates scanned for forbidden sibling persisted types (`ADR-LEDGER-03`).
pub const PERSISTED_FORMAT_CRATES: &[&str] = &[
    "fdcare-core",
    "fdcare-claim",
    "fdcare-ledger",
    "fdcare-sealer",
    "fdcare-law",
    "fdcare-world",
];

/// All 63 Appendix K.2 `FMT-*` identifiers.
pub const APPENDIX_K_FORMAT_IDS: &[&str] = &[
    "FMT-ALLOW-1",
    "FMT-ANCHOR-1",
    "FMT-ASK-1",
    "FMT-ASSETBASE-CORE-1",
    "FMT-ASSETBASE-ODBL-1",
    "FMT-ATLAS-1",
    "FMT-ATLAS-2",
    "FMT-ATLAS-3",
    "FMT-ATLAS-4",
    "FMT-BOOKPLAN-1",
    "FMT-CARDPIN-1",
    "FMT-CAS-1",
    "FMT-CERT-1",
    "FMT-CLAIM-1",
    "FMT-CLOSURE-1",
    "FMT-COLUMN-1",
    "FMT-CONTRACT-1",
    "FMT-CROSS-1",
    "FMT-CUSTODY-1",
    "FMT-CUSTODY-2",
    "FMT-CUSTODY-3",
    "FMT-CUSTODY-4",
    "FMT-EDITION-1",
    "FMT-ENV-1",
    "FMT-ESTATE-1",
    "FMT-EVIDBUNDLE-1",
    "FMT-EVIDMAN-1",
    "FMT-FAKEY-1",
    "FMT-FAOUTBOX-1",
    "FMT-FAVERBS-1",
    "FMT-FCST-1",
    "FMT-IMPORT-1",
    "FMT-ISSUER-MIRROR-1",
    "FMT-LEDGER-1",
    "FMT-LIFT-1",
    "FMT-LINEAGE-1",
    "FMT-MCPCALL-1",
    "FMT-MUTUALAID-1",
    "FMT-OPJ-1",
    "FMT-OPS-SWAP-1",
    "FMT-POSTMAN-1",
    "FMT-PRICELIST-1",
    "FMT-RECOVERY-1",
    "FMT-RELEASE-1",
    "FMT-RESACT-1",
    "FMT-RESERVATION-1",
    "FMT-SCALAR-1",
    "FMT-SCORECARD-1",
    "FMT-SEALER-1",
    "FMT-SETTLE-1",
    "FMT-SPACE-1",
    "FMT-STACK-1",
    "FMT-SUPP-CELL-1",
    "FMT-SURF-1",
    "FMT-SVC-1",
    "FMT-TAPE-1",
    "FMT-TERMS-1",
    "FMT-TRUST-1",
    "FMT-TRUSTBASE-1",
    "FMT-UTTER-1",
    "FMT-VERBS-1",
    "FMT-VINTAGE-1",
    "FMT-WITNESS-1",
];

/// Structured error returned by `freeze-formats --check` naming the offending format and rule.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatFreezeViolation {
    pub format_id: String,
    pub rule: &'static str,
    pub exit_code: i32,
    pub detail: String,
}

impl FormatFreezeViolation {
    fn new(
        format_id: impl Into<String>,
        rule: &'static str,
        exit_code: i32,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            format_id: format_id.into(),
            rule,
            exit_code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for FormatFreezeViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "format freeze failure [{}] format={} (exit {}): {}",
            self.rule, self.format_id, self.exit_code, self.detail
        )
    }
}

/// Parsed `[[format]]` row from `registries/formats.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatRegistryRow {
    pub id: String,
    pub owner_section: String,
    pub owning_bead: String,
    pub version: String,
    pub n_minus_1_version: String,
    pub codec: String,
    pub serde_permitted: bool,
    pub freeze_status: String,
    pub status: String,
    pub milestone: String,
    pub decoder_crate: String,
    pub decoder_module: String,
    pub fuzz_target: String,
    pub schema_digest: Option<String>,
    pub golden_dir: Option<String>,
    pub golden_path: Option<String>,
    pub golden_manifest_digest: Option<String>,
    pub golden_digests: Vec<String>,
}

/// Parsed `[[migration]]` row from `registries/formats.toml` justifying a version > 1 bump.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatMigrationRow {
    pub format_id: String,
    pub from_version: String,
    pub to_version: String,
    pub writes_new_segment: bool,
    pub preserves_historic_bytes: bool,
    pub n_minus_1_reader_verified: bool,
    pub note: String,
}

/// Non-PII structured JSONL trace record emitted by `xtask freeze-formats`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormatFreezeLogRecord {
    pub step_index: usize,
    pub event: String,
    pub format_id: String,
    pub rule: String,
    pub digest: String,
    pub outcome: String,
    pub detail: String,
}

impl FormatFreezeLogRecord {
    #[must_use]
    pub fn to_jsonl(&self) -> String {
        format!(
            "{{\"schema_version\":1,\"record\":\"step\",\"step_index\":{},\"event\":\"{}\",\"format_id\":\"{}\",\"rule\":\"{}\",\"digest\":\"{}\",\"outcome\":\"{}\",\"detail\":\"{}\"}}",
            self.step_index,
            json_escape(&self.event),
            json_escape(&self.format_id),
            json_escape(&self.rule),
            json_escape(&self.digest),
            json_escape(&self.outcome),
            json_escape(&self.detail),
        )
    }
}

/// Options controlling `check_frozen_formats`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FreezeFormatsOptions {
    pub strict_no_pending: bool,
    pub run_fuzzers: bool,
    pub fuzz_iterations: usize,
    pub log_path: Option<PathBuf>,
}

impl Default for FreezeFormatsOptions {
    fn default() -> Self {
        Self {
            strict_no_pending: false,
            run_fuzzers: true,
            fuzz_iterations: 200,
            log_path: None,
        }
    }
}

/// Deterministic summary produced by a passing `check_frozen_formats`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FreezeFormatsReport {
    pub total_formats: usize,
    pub frozen_binary_formats: usize,
    pub frozen_text_formats: usize,
    pub pending_m0_formats: Vec<(String, String)>,
    pub draft_later_formats: usize,
    pub binary_fuzz_targets_verified: usize,
    pub binary_fuzz_iterations_total: usize,
    pub scalar_fixtures_verified: bool,
    pub serde_free_binary_crates: usize,
    pub sibling_type_free_crates: usize,
    pub manifest_digest: String,
    pub registry_digest: String,
    pub log_path: Option<String>,
    pub log_digest: Option<String>,
}

impl FreezeFormatsReport {
    #[must_use]
    pub fn to_json(&self) -> String {
        let pending_json = self
            .pending_m0_formats
            .iter()
            .map(|(id, bead)| {
                format!(
                    "{{\"id\":\"{}\",\"owning_bead\":\"{}\"}}",
                    json_escape(id),
                    json_escape(bead)
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let log_json = match &self.log_path {
            Some(p) => format!("\"{}\"", json_escape(p)),
            None => "null".to_owned(),
        };
        let log_digest_json = match &self.log_digest {
            Some(d) => format!("\"{}\"", json_escape(d)),
            None => "null".to_owned(),
        };
        format!(
            "{{\"ok\":true,\"command\":\"freeze-formats\",\"total_formats\":{},\"frozen_binary_formats\":{},\"frozen_text_formats\":{},\"pending_m0_count\":{},\"pending_m0\":[{}],\"draft_later_formats\":{},\"binary_fuzz_targets_verified\":{},\"binary_fuzz_iterations_total\":{},\"scalar_fixtures_verified\":{},\"serde_free_binary_crates\":{},\"sibling_type_free_crates\":{},\"manifest_digest\":\"{}\",\"registry_digest\":\"{}\",\"log_path\":{},\"log_digest\":{}}}",
            self.total_formats,
            self.frozen_binary_formats,
            self.frozen_text_formats,
            self.pending_m0_formats.len(),
            pending_json,
            self.draft_later_formats,
            self.binary_fuzz_targets_verified,
            self.binary_fuzz_iterations_total,
            self.scalar_fixtures_verified,
            self.serde_free_binary_crates,
            self.sibling_type_free_crates,
            json_escape(&self.manifest_digest),
            json_escape(&self.registry_digest),
            log_json,
            log_digest_json,
        )
    }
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

pub(crate) fn parse_format_registry(
    raw: &str,
) -> Result<(String, Vec<FormatRegistryRow>, Vec<FormatMigrationRow>), FormatFreezeViolation> {
    let doc = parse_toml(raw).map_err(|e| {
        FormatFreezeViolation::new(
            "FMT-FORMATS-1",
            "formats.registry.parse",
            8,
            format!("registries/formats.toml parse failed: {e}"),
        )
    })?;
    let meta = load_meta(&doc).map_err(|e| {
        FormatFreezeViolation::new(
            "FMT-FORMATS-1",
            "formats.registry.meta",
            8,
            format!("registries/formats.toml [meta] invalid: {e}"),
        )
    })?;
    if meta.schema != "fdcare.formats/1" || meta.format.as_deref() != Some("FMT-FORMATS-1") {
        return Err(FormatFreezeViolation::new(
            "FMT-FORMATS-1",
            "formats.registry.meta",
            8,
            format!(
                "unexpected [meta] schema='{}' format='{:?}'",
                meta.schema, meta.format
            ),
        ));
    }
    let computed_digest = canonical_digest(&doc).to_hex();
    let recorded_digest = meta.digest.map(|d| d.to_hex());
    if recorded_digest.as_deref() != Some(computed_digest.as_str()) {
        return Err(FormatFreezeViolation::new(
            "FMT-FORMATS-1",
            "formats.registry.digest",
            8,
            format!(
                "registries/formats.toml [meta].digest mismatch: recorded={recorded_digest:?} computed={computed_digest}"
            ),
        ));
    }

    let arr = doc
        .get("format")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| {
            FormatFreezeViolation::new(
                "FMT-FORMATS-1",
                "formats.registry.rows",
                8,
                "missing [[format]] array",
            )
        })?;
    let mut rows = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let tbl = item.as_table().ok_or_else(|| {
            FormatFreezeViolation::new(
                "FMT-FORMATS-1",
                "formats.registry.row",
                8,
                format!("[[format]][{idx}] is not a table"),
            )
        })?;
        let req_str = |k: &str, id_hint: &str| -> Result<String, FormatFreezeViolation> {
            tbl.get(k)
                .and_then(TomlValue::as_str)
                .map(str::to_owned)
                .ok_or_else(|| {
                    FormatFreezeViolation::new(
                        id_hint,
                        "formats.registry.field",
                        8,
                        format!("[[format]][{idx}] missing string field '{k}'"),
                    )
                })
        };
        let id = req_str("id", &format!("row-{idx}"))?;
        let owner_section = req_str("owner_section", &id)?;
        let owning_bead = req_str("owning_bead", &id)?;
        let version = req_str("version", &id)?;
        let n_minus_1_version = req_str("n_minus_1_version", &id)?;
        let codec = req_str("codec", &id)?;
        let serde_permitted = tbl
            .get("serde_permitted")
            .and_then(TomlValue::as_bool)
            .ok_or_else(|| {
                FormatFreezeViolation::new(
                    &id,
                    "formats.registry.field",
                    8,
                    "missing boolean field 'serde_permitted'",
                )
            })?;
        let freeze_status = req_str("freeze_status", &id)?;
        let status = req_str("status", &id)?;
        let milestone = req_str("milestone", &id)?;
        let decoder_crate = req_str("decoder_crate", &id)?;
        let decoder_module = req_str("decoder_module", &id)?;
        let fuzz_target = tbl
            .get("fuzz_target")
            .and_then(TomlValue::as_str)
            .unwrap_or("")
            .to_owned();
        let schema_digest = tbl
            .get("schema_digest")
            .and_then(TomlValue::as_str)
            .map(str::to_owned);
        let golden_dir = tbl
            .get("golden_dir")
            .and_then(TomlValue::as_str)
            .map(str::to_owned);
        let golden_path = tbl
            .get("golden_path")
            .and_then(TomlValue::as_str)
            .map(str::to_owned);
        let golden_manifest_digest = tbl
            .get("golden_manifest_digest")
            .and_then(TomlValue::as_str)
            .map(str::to_owned);
        let mut golden_digests = Vec::new();
        if let Some(gd_arr) = tbl.get("golden_digests").and_then(TomlValue::as_array) {
            for entry in gd_arr {
                let s = entry.as_str().ok_or_else(|| {
                    FormatFreezeViolation::new(
                        &id,
                        "formats.registry.golden_digests",
                        8,
                        "golden_digests entries must be strings",
                    )
                })?;
                golden_digests.push(s.to_owned());
            }
        }
        rows.push(FormatRegistryRow {
            id,
            owner_section,
            owning_bead,
            version,
            n_minus_1_version,
            codec,
            serde_permitted,
            freeze_status,
            status,
            milestone,
            decoder_crate,
            decoder_module,
            fuzz_target,
            schema_digest,
            golden_dir,
            golden_path,
            golden_manifest_digest,
            golden_digests,
        });
    }

    let mut migrations = Vec::new();
    if let Some(m_arr) = doc.get("migration").and_then(TomlValue::as_array) {
        for (idx, item) in m_arr.iter().enumerate() {
            let tbl = item.as_table().ok_or_else(|| {
                FormatFreezeViolation::new(
                    "FMT-FORMATS-1",
                    "formats.migration.row",
                    8,
                    format!("[[migration]][{idx}] is not a table"),
                )
            })?;
            let get_s = |k: &str| -> Result<String, FormatFreezeViolation> {
                tbl.get(k)
                    .and_then(TomlValue::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| {
                        FormatFreezeViolation::new(
                            "FMT-FORMATS-1",
                            "formats.migration.field",
                            8,
                            format!("[[migration]][{idx}] missing string field '{k}'"),
                        )
                    })
            };
            let get_b = |k: &str| -> Result<bool, FormatFreezeViolation> {
                tbl.get(k).and_then(TomlValue::as_bool).ok_or_else(|| {
                    FormatFreezeViolation::new(
                        "FMT-FORMATS-1",
                        "formats.migration.field",
                        8,
                        format!("[[migration]][{idx}] missing bool field '{k}'"),
                    )
                })
            };
            migrations.push(FormatMigrationRow {
                format_id: get_s("format_id")?,
                from_version: get_s("from_version")?,
                to_version: get_s("to_version")?,
                writes_new_segment: get_b("writes_new_segment")?,
                preserves_historic_bytes: get_b("preserves_historic_bytes")?,
                n_minus_1_reader_verified: get_b("n_minus_1_reader_verified")?,
                note: get_s("note")?,
            });
        }
    }

    Ok((computed_digest, rows, migrations))
}

fn parse_major_version(version: &str) -> Option<u32> {
    let head = version.split('.').next()?;
    head.parse::<u32>().ok()
}

fn check_migration_requirement(
    row: &FormatRegistryRow,
    migrations: &[FormatMigrationRow],
) -> Result<(), FormatFreezeViolation> {
    let Some(major) = parse_major_version(&row.version) else {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.version.invalid",
            8,
            format!("non-numeric major version '{}'", row.version),
        ));
    };
    if major <= 1 {
        return Ok(());
    }
    let prev_expected = (major - 1).to_string();
    if row.n_minus_1_version != prev_expected {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.migration.n_minus_1",
            8,
            format!(
                "version {} requires n_minus_1_version = '{}' (got '{}')",
                row.version, prev_expected, row.n_minus_1_version
            ),
        ));
    }
    let Some(mig) = migrations
        .iter()
        .find(|m| m.format_id == row.id && m.to_version == row.version)
    else {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.migration.missing",
            8,
            format!(
                "version {} bump on frozen format '{}' lacks a [[migration]] record (ADR-LEDGER-03)",
                row.version, row.id
            ),
        ));
    };
    if mig.from_version != prev_expected {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.migration.from_version",
            8,
            format!(
                "migration for '{}' has from_version='{}', expected '{}'",
                row.id, mig.from_version, prev_expected
            ),
        ));
    }
    if !mig.writes_new_segment || !mig.preserves_historic_bytes || !mig.n_minus_1_reader_verified {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.migration.incomplete",
            8,
            format!(
                "migration for '{}' must set writes_new_segment=true, preserves_historic_bytes=true, n_minus_1_reader_verified=true",
                row.id
            ),
        ));
    }
    Ok(())
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate_vintage_jsonl_line(line: &str, allow_n_minus_1: bool) -> Result<bool, String> {
    use fdcare_core::rights::source_manifest::{ManifestVersion, SourceManifest};
    let manifest = SourceManifest::from_json_line_with_compat(line, allow_n_minus_1)
        .map_err(|error| error.to_string())?;
    Ok(manifest.wire_version == ManifestVersion::V1)
}

fn validate_jsonl_format_payload(
    format_id: &str,
    payload: &str,
    allow_n_minus_1: bool,
) -> Result<bool, String> {
    let lines: Vec<&str> = payload.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return Err(format!("{format_id} payload is empty"));
    }
    match format_id {
        "FMT-VINTAGE-1" => {
            let mut used_prev = false;
            for line in lines {
                if validate_vintage_jsonl_line(line, allow_n_minus_1)? {
                    used_prev = true;
                }
            }
            Ok(used_prev)
        }
        "FMT-CROSS-1" => {
            let hdr_val = parse_json(lines[0].trim())
                .map_err(|e| format!("FMT-CROSS-1 header JSON parse error: {e}"))?;
            let hdr = hdr_val
                .as_object()
                .ok_or_else(|| "FMT-CROSS-1 header must be a JSON object".to_owned())?;
            let schema = hdr
                .get("schema")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| "FMT-CROSS-1 header missing 'schema'".to_owned())?;
            let format = hdr
                .get("format")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| "FMT-CROSS-1 header missing 'format'".to_owned())?;
            let version = hdr
                .get("version")
                .and_then(JsonValue::as_i128)
                .ok_or_else(|| "FMT-CROSS-1 header missing integer 'version'".to_owned())?;
            let used_prev = if schema == "fdcare.crossing/0"
                && format == "FMT-CROSS-0"
                && version == 0
                && allow_n_minus_1
            {
                true
            } else if schema == "fdcare.crossing/1" && format == "FMT-CROSS-1" && version == 1 {
                false
            } else {
                return Err(format!(
                    "bad FMT-CROSS-1 header schema={schema} format={format} version={version}"
                ));
            };
            let contract = hdr
                .get("contract")
                .and_then(JsonValue::as_object)
                .ok_or_else(|| "FMT-CROSS-1 header missing 'contract' object".to_owned())?;
            for ckey in [
                "schema",
                "rights",
                "lineage",
                "determinism",
                "producer",
                "uncertainty",
                "status",
            ] {
                if contract.get(ckey).and_then(JsonValue::as_str).is_none() {
                    return Err(format!("FMT-CROSS-1 contract missing '{ckey}'"));
                }
            }
            if contract
                .get("manifests")
                .and_then(JsonValue::as_array)
                .is_none()
            {
                return Err("FMT-CROSS-1 contract missing 'manifests' array".to_owned());
            }
            let expected_count = hdr
                .get("manifest_count")
                .and_then(JsonValue::as_i128)
                .ok_or_else(|| "FMT-CROSS-1 header missing integer 'manifest_count'".to_owned())?;
            let row_lines = &lines[1..];
            if row_lines.is_empty() || row_lines.len() as i128 != expected_count {
                return Err(format!(
                    "FMT-CROSS-1 manifest_count={expected_count} != actual rows={}",
                    row_lines.len()
                ));
            }
            let recorded_rows_b3 = hdr
                .get("rows_blake3")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| "FMT-CROSS-1 header missing 'rows_blake3'".to_owned())?;
            if !is_hex64(recorded_rows_b3) {
                return Err("FMT-CROSS-1 'rows_blake3' must be 64-char hex".to_owned());
            }
            let mut rows_body = String::new();
            for row_line in row_lines {
                rows_body.push_str(row_line);
                rows_body.push('\n');
                validate_vintage_jsonl_line(row_line, allow_n_minus_1)?;
            }
            let actual_rows_b3 = Digest32::blake3(rows_body.as_bytes()).to_hex();
            if actual_rows_b3 != recorded_rows_b3 {
                return Err(format!(
                    "FMT-CROSS-1 rows_blake3 mismatch: recorded={recorded_rows_b3} actual={actual_rows_b3}"
                ));
            }
            Ok(used_prev)
        }
        other => Err(format!("unsupported JSONL format validator '{other}'")),
    }
}

/// Validate a single text/registry/JSONL format golden payload against its frozen schema contract.
pub fn validate_text_format_payload(
    format_id: &str,
    payload: &str,
    allow_n_minus_1: bool,
) -> Result<bool, String> {
    if matches!(format_id, "FMT-VINTAGE-1" | "FMT-CROSS-1") {
        return validate_jsonl_format_payload(format_id, payload, allow_n_minus_1);
    }
    if format_id == "FMT-EVIDBUNDLE-1" {
        return crate::evidence::validate_payload(payload, allow_n_minus_1);
    }
    if format_id == "FMT-TERMS-1" {
        return TermsDocument::decode_with_compat(payload, allow_n_minus_1)
            .map(|(_, version)| version == TermsWireVersion::V0)
            .map_err(|e| e.to_string());
    }
    if assetbase::FORMATS.contains(&format_id) {
        return assetbase::validate(format_id, payload);
    }
    if format_id == trust_base::FORMAT {
        return trust_base::validate(payload);
    }
    if format_id == issuer_mirror::FORMAT {
        return issuer_mirror::validate(payload);
    }
    if format_id == "FMT-CLOSURE-1" {
        return ClosureReceipt::decode_with_compat(payload, allow_n_minus_1)
            .map(|(_, version)| version == ClosureWireVersion::V0)
            .map_err(|e| e.to_string());
    }
    let doc = parse_toml(payload).map_err(|e| format!("TOML parse error: {e}"))?;
    let meta = doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| "missing [meta] table".to_owned())?;
    let schema = meta
        .get("schema")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| "missing [meta].schema".to_owned())?;
    let format = meta
        .get("format")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| "missing [meta].format".to_owned())?;

    let mut used_n_minus_1 = false;
    match format_id {
        "FMT-STACK-1" => {
            if schema == "fdcare.stack_lock/0" && format == "FMT-STACK-0" && allow_n_minus_1 {
                used_n_minus_1 = true;
            } else if schema != "fdcare.stack_lock/1" || format != "FMT-STACK-1" {
                return Err(format!(
                    "bad stack lock meta schema={schema} format={format}"
                ));
            }
            let rows = doc
                .get("row")
                .and_then(TomlValue::as_array)
                .ok_or_else(|| "FMT-STACK-1 requires [[row]] array".to_owned())?;
            if rows.is_empty() {
                return Err("FMT-STACK-1 requires >= 1 [[row]] entry".to_owned());
            }
            for r in rows {
                let t = r.as_table().ok_or_else(|| "row must be table".to_owned())?;
                for key in ["id", "posture", "pin", "confined_to", "admitted", "status"] {
                    if t.get(key).and_then(TomlValue::as_str).is_none() {
                        return Err(format!("FMT-STACK-1 row missing string '{key}'"));
                    }
                }
            }
        }
        "FMT-ALLOW-1" => {
            if schema == "fdcare.allowlist/0" && format == "FMT-ALLOW-0" && allow_n_minus_1 {
                used_n_minus_1 = true;
            } else if schema != "fdcare.allowlist/1" || format != "FMT-ALLOW-1" {
                return Err(format!(
                    "bad allowlist meta schema={schema} format={format}"
                ));
            }
            if meta
                .get("active_milestone")
                .and_then(TomlValue::as_str)
                .is_none()
            {
                return Err("FMT-ALLOW-1 requires [meta].active_milestone".to_owned());
            }
            let ms = doc
                .get("milestone")
                .and_then(TomlValue::as_array)
                .ok_or_else(|| "FMT-ALLOW-1 requires [[milestone]] array".to_owned())?;
            if ms.is_empty() {
                return Err("FMT-ALLOW-1 requires >= 1 [[milestone]] row".to_owned());
            }
            for m in ms {
                let t = m
                    .as_table()
                    .ok_or_else(|| "milestone must be table".to_owned())?;
                if t.get("id").and_then(TomlValue::as_str).is_none()
                    || t.get("milestone").and_then(TomlValue::as_str).is_none()
                    || t.get("max_main_crates")
                        .and_then(TomlValue::as_i128)
                        .is_none()
                {
                    return Err(
                        "FMT-ALLOW-1 milestone missing id/milestone/max_main_crates".to_owned()
                    );
                }
            }
        }
        "FMT-LIFT-1" => {
            if schema == "fdcare.lifts/0" && format == "FMT-LIFT-0" && allow_n_minus_1 {
                used_n_minus_1 = true;
            } else if schema != "fdcare.lifts/1" || format != "FMT-LIFT-1" {
                return Err(format!("bad lifts meta schema={schema} format={format}"));
            }
            let lifts = doc
                .get("lift")
                .and_then(TomlValue::as_array)
                .ok_or_else(|| "FMT-LIFT-1 requires [[lift]] array".to_owned())?;
            if lifts.is_empty() {
                return Err("FMT-LIFT-1 requires >= 1 [[lift]] row".to_owned());
            }
            for l in lifts {
                let t = l
                    .as_table()
                    .ok_or_else(|| "lift must be table".to_owned())?;
                for key in ["id", "pin", "origin", "rev", "target", "status"] {
                    if t.get(key).and_then(TomlValue::as_str).is_none() {
                        return Err(format!("FMT-LIFT-1 lift missing '{key}'"));
                    }
                }
                let rev = t.get("rev").and_then(TomlValue::as_str).unwrap_or("");
                if rev.len() != 40 || !rev.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(format!(
                        "FMT-LIFT-1 rev must be 40-char hex (P-9), got '{rev}'"
                    ));
                }
            }
        }
        "FMT-ASK-1" => {
            if schema == "fdcare.upstream_asks/0" && format == "FMT-ASK-0" && allow_n_minus_1 {
                used_n_minus_1 = true;
            } else if schema != "fdcare.upstream_asks/1" || format != "FMT-ASK-1" {
                return Err(format!("bad asks meta schema={schema} format={format}"));
            }
            let asks = doc
                .get("ask")
                .and_then(TomlValue::as_array)
                .ok_or_else(|| "FMT-ASK-1 requires [[ask]] array".to_owned())?;
            if asks.is_empty() {
                return Err("FMT-ASK-1 requires >= 1 [[ask]] row".to_owned());
            }
            for a in asks {
                let t = a.as_table().ok_or_else(|| "ask must be table".to_owned())?;
                for key in [
                    "id", "repo", "what", "priority", "fallback", "needed", "citation",
                ] {
                    if t.get(key).and_then(TomlValue::as_str).is_none() {
                        return Err(format!("FMT-ASK-1 ask missing '{key}'"));
                    }
                }
            }
        }
        "FMT-RESACT-1" => {
            if schema == "fdcare.reserved_acts/0" && format == "FMT-RESACT-0" && allow_n_minus_1 {
                used_n_minus_1 = true;
            } else if schema != "fdcare.reserved_acts/1" || format != "FMT-RESACT-1" {
                return Err(format!(
                    "bad reserved_acts meta schema={schema} format={format}"
                ));
            }
            let acts = doc
                .get("act")
                .and_then(TomlValue::as_array)
                .ok_or_else(|| "FMT-RESACT-1 requires [[act]] array".to_owned())?;
            if acts.is_empty() {
                return Err("FMT-RESACT-1 requires >= 1 [[act]] row".to_owned());
            }
            for a in acts {
                let t = a.as_table().ok_or_else(|| "act must be table".to_owned())?;
                for key in ["id", "jurisdiction", "world_ceiling", "legal_status"] {
                    if t.get(key).and_then(TomlValue::as_str).is_none() {
                        return Err(format!("FMT-RESACT-1 act missing '{key}'"));
                    }
                }
                if t.get("subject").and_then(TomlValue::as_table).is_none() {
                    return Err("FMT-RESACT-1 act missing subject table".to_owned());
                }
                if t.get("distinct_person_groups")
                    .and_then(TomlValue::as_array)
                    .is_none()
                {
                    return Err("FMT-RESACT-1 act missing distinct_person_groups array".to_owned());
                }
            }
        }
        "FMT-EDITION-1" => {
            if schema == "fdcare.edition/0" && format == "FMT-EDITION-0" && allow_n_minus_1 {
                used_n_minus_1 = true;
            } else if schema != "fdcare.edition/1" || format != "FMT-EDITION-1" {
                return Err(format!("bad edition meta schema={schema} format={format}"));
            }
            for key in [
                "id",
                "jurisdiction",
                "topic",
                "kernel",
                "verification",
                "verified_to",
            ] {
                if doc.get(key).and_then(TomlValue::as_str).is_none() {
                    return Err(format!("FMT-EDITION-1 missing top-level '{key}'"));
                }
            }
            if doc.get("effective").and_then(TomlValue::as_table).is_none() {
                return Err("FMT-EDITION-1 missing [effective] table".to_owned());
            }
            if doc.get("aspects").and_then(TomlValue::as_array).is_none() {
                return Err("FMT-EDITION-1 missing [[aspects]] array".to_owned());
            }
        }
        "FMT-VERBS-1" => {
            if schema == "fdcare.verbs/0" && format == "FMT-VERBS-0" && allow_n_minus_1 {
                used_n_minus_1 = true;
            } else if schema != "fdcare.verbs/1" || format != "FMT-VERBS-1" {
                return Err(format!("bad verbs meta schema={schema} format={format}"));
            }
            let verbs = doc
                .get("verb")
                .and_then(TomlValue::as_array)
                .ok_or_else(|| "FMT-VERBS-1 requires [[verb]] array".to_owned())?;
            if verbs.is_empty() {
                return Err("FMT-VERBS-1 requires >= 1 [[verb]] row".to_owned());
            }
            for v in verbs {
                let t = v
                    .as_table()
                    .ok_or_else(|| "verb must be table".to_owned())?;
                for key in [
                    "id",
                    "name",
                    "cluster",
                    "milestone",
                    "kind",
                    "action_class",
                    "input_schema",
                    "output_schema",
                    "latency",
                    "idempotency",
                    "dry_run",
                    "summary",
                    "bead",
                    "status",
                ] {
                    if t.get(key).and_then(TomlValue::as_str).is_none() {
                        return Err(format!("FMT-VERBS-1 verb missing string '{key}'"));
                    }
                }
                if t.get("mcp").and_then(TomlValue::as_table).is_none() {
                    return Err("FMT-VERBS-1 verb missing `mcp` table".to_owned());
                }
                if t.get("worlds").and_then(TomlValue::as_array).is_none() {
                    return Err("FMT-VERBS-1 verb missing `worlds` array".to_owned());
                }
            }
        }
        other => return Err(format!("unsupported text format validator '{other}'")),
    }

    if let Some(rec_digest) = meta.get("digest").and_then(TomlValue::as_str) {
        let computed = canonical_digest(&doc).to_hex();
        if rec_digest != computed {
            return Err(format!(
                "{format_id} [meta].digest mismatch: recorded={rec_digest} computed={computed}"
            ));
        }
    }

    Ok(used_n_minus_1)
}

fn decode_hex_bytes(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err(format!("odd hex length {}", hex.len()));
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hi = (bytes[i] as char)
            .to_digit(16)
            .ok_or_else(|| format!("invalid hex char at {i}"))?;
        let lo = (bytes[i + 1] as char)
            .to_digit(16)
            .ok_or_else(|| format!("invalid hex char at {}", i + 1))?;
        out.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    Ok(out)
}

/// Whether a text format has no older version.
fn starts_at_version_1(format_id: &str) -> bool {
    assetbase::FORMATS.contains(&format_id)
        || [issuer_mirror::FORMAT, trust_base::FORMAT].contains(&format_id)
}

fn verify_text_golden_file(
    row: &FormatRegistryRow,
    raw: &str,
) -> Result<(String, usize), FormatFreezeViolation> {
    let doc = parse_toml(raw).map_err(|e| {
        FormatFreezeViolation::new(
            &row.id,
            "formats.text.golden_parse",
            8,
            format!("text golden parse failed: {e}"),
        )
    })?;
    let fmt_tbl = doc
        .get("format")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| {
            FormatFreezeViolation::new(&row.id, "formats.text.meta", 8, "missing [format] table")
        })?;
    let id = fmt_tbl.get("id").and_then(TomlValue::as_str).unwrap_or("");
    if id != row.id {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.text.id",
            8,
            format!("golden [format].id='{id}' != '{}'", row.id),
        ));
    }
    let schema_spec = fmt_tbl
        .get("schema_signature")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| {
            FormatFreezeViolation::new(
                &row.id,
                "formats.text.schema_spec",
                8,
                "missing schema_signature",
            )
        })?;
    let recorded_digest = fmt_tbl
        .get("schema_digest")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| {
            FormatFreezeViolation::new(
                &row.id,
                "formats.text.schema_digest",
                8,
                "missing schema_digest",
            )
        })?;
    let expected_digest = Digest32::blake3(schema_spec.as_bytes()).to_hex();
    if !recorded_digest.eq(&expected_digest) {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.text.schema_drift",
            8,
            format!(
                "schema_digest drift on {}: recorded={recorded_digest} computed={expected_digest}",
                row.id
            ),
        ));
    }
    if let Some(reg_sd) = &row.schema_digest
        && !reg_sd.eq(recorded_digest)
    {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.text.registry_schema_drift",
            8,
            format!(
                "registry schema_digest mismatch on {}: registry={reg_sd} golden={recorded_digest}",
                row.id
            ),
        ));
    }

    let vectors = doc
        .get("vector")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| {
            FormatFreezeViolation::new(&row.id, "formats.text.vectors", 8, "missing [[vector]]")
        })?;
    let mut saw_minimal = false;
    let mut saw_typical = false;
    let mut saw_boundary = false;
    let mut saw_n_minus_1 = false;
    let mut saw_malformed = false;
    let mut refused_version_0 = false;
    // These formats start at version 1, so they have no older bytes to read. The golden has to
    // say so, and has to show that the reader refuses version 0 for its version. Any other text
    // format keeps its older reader, whatever its registry row claims.
    let no_older_version = row.n_minus_1_version == N_MINUS_1_NONE_TOKEN;
    let declared = fmt_tbl.get("n_minus_1_version").and_then(TomlValue::as_str);
    if no_older_version
        && !(starts_at_version_1(&row.id) && declared == Some(N_MINUS_1_NONE_TOKEN))
    {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.text.n_minus_1",
            8,
            format!(
                "only {}, {} and {} may claim n_minus_1_version = \"{N_MINUS_1_NONE_TOKEN}\", and the golden must say it too",
                assetbase::FORMATS.join(", "),
                issuer_mirror::FORMAT,
                trust_base::FORMAT
            ),
        ));
    }

    for (idx, item) in vectors.iter().enumerate() {
        let vt = item.as_table().ok_or_else(|| {
            FormatFreezeViolation::new(
                &row.id,
                "formats.text.vector",
                8,
                format!("vector[{idx}] is not a table"),
            )
        })?;
        let vname = vt.get("name").and_then(TomlValue::as_str).unwrap_or("?");
        let vkind = vt.get("kind").and_then(TomlValue::as_str).unwrap_or("");
        let expect_ok = vt
            .get("expect_ok")
            .and_then(TomlValue::as_bool)
            .ok_or_else(|| {
                FormatFreezeViolation::new(
                    &row.id,
                    "formats.text.vector",
                    8,
                    format!("vector '{vname}' missing expect_ok"),
                )
            })?;
        let hex = vt.get("hex").and_then(TomlValue::as_str).ok_or_else(|| {
            FormatFreezeViolation::new(
                &row.id,
                "formats.text.vector",
                8,
                format!("vector '{vname}' missing hex"),
            )
        })?;
        let rec_b3 = vt
            .get("blake3")
            .and_then(TomlValue::as_str)
            .ok_or_else(|| {
                FormatFreezeViolation::new(
                    &row.id,
                    "formats.text.vector",
                    8,
                    format!("vector '{vname}' missing blake3"),
                )
            })?;
        let raw_bytes = decode_hex_bytes(hex).map_err(|e| {
            FormatFreezeViolation::new(
                &row.id,
                "formats.text.vector_hex",
                8,
                format!("vector '{vname}' invalid hex: {e}"),
            )
        })?;
        let actual_b3 = Digest32::blake3(&raw_bytes).to_hex();
        if actual_b3 != rec_b3 {
            return Err(FormatFreezeViolation::new(
                &row.id,
                "formats.text.byte_drift",
                8,
                format!(
                    "frozen vector '{vname}' byte flip detected on {}: recorded={rec_b3} actual={actual_b3}",
                    row.id
                ),
            ));
        }
        let payload = String::from_utf8(raw_bytes).map_err(|e| {
            FormatFreezeViolation::new(
                &row.id,
                "formats.text.utf8",
                8,
                format!("vector '{vname}' non-UTF8: {e}"),
            )
        })?;
        let res = validate_text_format_payload(&row.id, &payload, true);
        match (expect_ok, res) {
            (true, Ok(used_prev)) => match vkind {
                "minimal" => saw_minimal = true,
                "typical" => saw_typical = true,
                "boundary" => saw_boundary = true,
                "n_minus_1" => {
                    if !used_prev {
                        return Err(FormatFreezeViolation::new(
                            &row.id,
                            "formats.text.n_minus_1",
                            8,
                            format!("vector '{vname}' did not exercise N-1 reader on {}", row.id),
                        ));
                    }
                    saw_n_minus_1 = true;
                }
                _ => {}
            },
            (true, Err(err)) => {
                return Err(FormatFreezeViolation::new(
                    &row.id,
                    "formats.text.reader_reject",
                    8,
                    format!("valid vector '{vname}' failed reader on {}: {err}", row.id),
                ));
            }
            (false, Err(_)) => {
                if vkind == "malformed" {
                    saw_malformed = true;
                    // The version has to be all that is wrong with it.
                    if vname == "malformed_version_0" {
                        let current = if row.id == trust_base::FORMAT {
                            trust_base::at_current_version(&payload)
                        } else {
                            payload.replacen("\"version\":0,", "\"version\":1,", 1)
                        };
                        refused_version_0 |= current != payload
                            && validate_text_format_payload(&row.id, &current, false).is_ok();
                    }
                }
            }
            (false, Ok(_)) => {
                return Err(FormatFreezeViolation::new(
                    &row.id,
                    "formats.text.malformed_accepted",
                    8,
                    format!(
                        "malformed vector '{vname}' was unexpectedly accepted by {}",
                        row.id
                    ),
                ));
            }
        }
    }

    let older_version_covered = if no_older_version {
        refused_version_0 && !saw_n_minus_1
    } else {
        saw_n_minus_1
    };
    if !(saw_minimal && saw_typical && saw_boundary && older_version_covered && saw_malformed) {
        return Err(FormatFreezeViolation::new(
            &row.id,
            "formats.text.coverage",
            8,
            format!(
                "text golden for {} must cover minimal/typical/boundary/{}/malformed",
                row.id,
                if no_older_version { "malformed_version_0" } else { "n_minus_1" }
            ),
        ));
    }

    Ok((expected_digest, vectors.len()))
}

/// Verify `serde` does not appear as a dependency in any binary-format crate (`ADR-LEDGER-03`).
pub fn check_serde_absent_from_binary_crates(
    repo_root: &Path,
) -> Result<usize, FormatFreezeViolation> {
    let mut checked = 0usize;
    for &crate_name in BINARY_FORMAT_CRATES {
        let cargo_path = repo_root.join("crates").join(crate_name).join("Cargo.toml");
        let raw = fs::read_to_string(&cargo_path).map_err(|e| {
            FormatFreezeViolation::new(
                crate_name,
                "formats.deps.cargo_read",
                8,
                format!("failed to read {}: {e}", cargo_path.display()),
            )
        })?;
        let doc = parse_toml(&raw).map_err(|e| {
            FormatFreezeViolation::new(
                crate_name,
                "formats.deps.cargo_parse",
                8,
                format!("failed to parse {}: {e}", cargo_path.display()),
            )
        })?;
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(tbl) = doc.get(section).and_then(TomlValue::as_table) {
                for dep_key in tbl.keys() {
                    if dep_key == "serde"
                        || dep_key.starts_with("serde_")
                        || dep_key.starts_with("serde-")
                    {
                        return Err(FormatFreezeViolation::new(
                            crate_name,
                            "formats.deps.serde_forbidden",
                            8,
                            format!(
                                "binary-format crate '{crate_name}' must never depend on '{dep_key}' in [{section}] (ADR-LEDGER-03)"
                            ),
                        ));
                    }
                }
            }
        }
        checked += 1;
    }
    Ok(checked)
}

/// Strip `//` line comments, `/* ... */` block comments, and quoted string literals from Rust source
/// so dependency-lint scans inspect only actual code tokens (never doc comments or error messages).
fn strip_rust_comments_and_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0usize;
    let mut block_depth = 0usize;
    while i < bytes.len() {
        if block_depth > 0 {
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                block_depth += 1;
                i += 2;
            } else if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                block_depth -= 1;
                i += 2;
            } else {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            block_depth = 1;
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            out.push(' ');
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Forbidden sibling crates whose types may never appear as persisted types (`ADR-LEDGER-03`).
const FORBIDDEN_SIBLING_CRATE_TOKENS: &[&str] = &[
    "asupersync",
    "frankensim",
    "fsqlite",
    "franken_sqlite",
    "franken_accounting",
    "fs_blake3",
    "fs_math",
];

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_rs_files(&p, out)?;
        } else if p.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(p);
        }
    }
    Ok(())
}

/// Verify no persisted-format crate imports types from `asupersync`, `FrankenSim`, `fsqlite`, or `FA`
/// (`ADR-LEDGER-03`).
pub fn check_no_sibling_persisted_types(repo_root: &Path) -> Result<usize, FormatFreezeViolation> {
    let mut checked_crates = 0usize;
    for &crate_name in PERSISTED_FORMAT_CRATES {
        let cargo_path = repo_root.join("crates").join(crate_name).join("Cargo.toml");
        let raw_cargo = fs::read_to_string(&cargo_path).map_err(|e| {
            FormatFreezeViolation::new(
                crate_name,
                "formats.sibling.cargo_read",
                8,
                format!("failed to read {}: {e}", cargo_path.display()),
            )
        })?;
        let doc = parse_toml(&raw_cargo).map_err(|e| {
            FormatFreezeViolation::new(
                crate_name,
                "formats.sibling.cargo_parse",
                8,
                format!("failed to parse {}: {e}", cargo_path.display()),
            )
        })?;
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(tbl) = doc.get(section).and_then(TomlValue::as_table) {
                for dep_key in tbl.keys() {
                    let norm = dep_key.to_ascii_lowercase().replace('-', "_");
                    if FORBIDDEN_SIBLING_CRATE_TOKENS
                        .iter()
                        .any(|&tok| norm == tok)
                    {
                        return Err(FormatFreezeViolation::new(
                            crate_name,
                            "formats.sibling.persisted_dep",
                            8,
                            format!(
                                "persisted-format crate '{crate_name}' must not depend on forbidden sibling crate '{dep_key}' (ADR-LEDGER-03)"
                            ),
                        ));
                    }
                }
            }
        }

        let src_dir = repo_root.join("crates").join(crate_name).join("src");
        let mut rs_files = Vec::new();
        collect_rs_files(&src_dir, &mut rs_files)
            .map_err(|e| FormatFreezeViolation::new(crate_name, "formats.sibling.scan", 8, e))?;
        for rs_path in rs_files {
            let src = fs::read_to_string(&rs_path).map_err(|e| {
                FormatFreezeViolation::new(
                    crate_name,
                    "formats.sibling.read_rs",
                    8,
                    format!("failed to read {}: {e}", rs_path.display()),
                )
            })?;
            let stripped = strip_rust_comments_and_strings(&src);
            for (line_no, line) in stripped.lines().enumerate() {
                let trimmed = line.trim();
                let is_import = trimmed.starts_with("use ")
                    || trimmed.starts_with("pub use ")
                    || trimmed.starts_with("extern crate ");
                let lower = trimmed.to_ascii_lowercase();
                for &tok in FORBIDDEN_SIBLING_CRATE_TOKENS {
                    let path_prefix = format!("{tok}::");
                    let import_hit = is_import
                        && (lower.contains(&path_prefix) || lower.ends_with(&format!(" {tok};")));
                    let direct_path_hit = lower.contains(&path_prefix);
                    if import_hit || direct_path_hit {
                        let rel_rs = rs_path.strip_prefix(repo_root).unwrap_or(&rs_path);
                        return Err(FormatFreezeViolation::new(
                            crate_name,
                            "formats.sibling.persisted_type",
                            8,
                            format!(
                                "forbidden sibling persisted type reference '{tok}' at {}:{} (ADR-LEDGER-03)",
                                rel_rs.display(),
                                line_no + 1
                            ),
                        ));
                    }
                }
            }
        }
        checked_crates += 1;
    }
    Ok(checked_crates)
}

fn check_formats_manifest(
    repo_root: &Path,
    actual_file_digests: &BTreeMap<String, String>,
) -> Result<String, FormatFreezeViolation> {
    let manifest_path = repo_root.join(FORMATS_MANIFEST_RELPATH);
    let raw = fs::read_to_string(&manifest_path).map_err(|e| {
        FormatFreezeViolation::new(
            "golden:formats-m0",
            "formats.manifest.read",
            8,
            format!("missing {}: {e}", manifest_path.display()),
        )
    })?;
    let doc = parse_toml(&raw).map_err(|e| {
        FormatFreezeViolation::new(
            "golden:formats-m0",
            "formats.manifest.parse",
            8,
            format!("manifest parse error: {e}"),
        )
    })?;
    let meta = doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| {
            FormatFreezeViolation::new(
                "golden:formats-m0",
                "formats.manifest.meta",
                8,
                "manifest missing [meta]",
            )
        })?;
    let recorded_manifest_digest =
        meta.get("digest")
            .and_then(TomlValue::as_str)
            .ok_or_else(|| {
                FormatFreezeViolation::new(
                    "golden:formats-m0",
                    "formats.manifest.digest",
                    8,
                    "manifest [meta] missing digest",
                )
            })?;
    let computed_manifest_digest = canonical_digest(&doc).to_hex();
    if recorded_manifest_digest != computed_manifest_digest {
        return Err(FormatFreezeViolation::new(
            "golden:formats-m0",
            "formats.manifest.digest",
            8,
            format!(
                "manifest [meta].digest mismatch: recorded={recorded_manifest_digest} computed={computed_manifest_digest}"
            ),
        ));
    }

    let entries = doc
        .get("golden")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| {
            FormatFreezeViolation::new(
                "golden:formats-m0",
                "formats.manifest.entries",
                8,
                "manifest missing [[golden]] array",
            )
        })?;
    let mut recorded_map = BTreeMap::new();
    for item in entries {
        let t = item.as_table().ok_or_else(|| {
            FormatFreezeViolation::new(
                "golden:formats-m0",
                "formats.manifest.entry",
                8,
                "[[golden]] entry must be table",
            )
        })?;
        let fid = t
            .get("format_id")
            .and_then(TomlValue::as_str)
            .unwrap_or("?");
        let path = t.get("path").and_then(TomlValue::as_str).ok_or_else(|| {
            FormatFreezeViolation::new(fid, "formats.manifest.path", 8, "missing path")
        })?;
        let b3 = t.get("blake3").and_then(TomlValue::as_str).ok_or_else(|| {
            FormatFreezeViolation::new(fid, "formats.manifest.blake3", 8, "missing blake3")
        })?;
        let _source_digest = t
            .get("source_digest")
            .and_then(TomlValue::as_str)
            .ok_or_else(|| {
                FormatFreezeViolation::new(
                    fid,
                    "formats.manifest.source_digest",
                    8,
                    "missing source_digest",
                )
            })?;
        recorded_map.insert(path.to_owned(), (fid.to_owned(), b3.to_owned()));
    }

    for (relpath, actual_b3) in actual_file_digests {
        let Some((fid, rec_b3)) = recorded_map.get(relpath) else {
            return Err(FormatFreezeViolation::new(
                relpath,
                "formats.manifest.missing_entry",
                8,
                format!("golden '{relpath}' is missing from {FORMATS_MANIFEST_RELPATH}"),
            ));
        };
        if rec_b3 != actual_b3 {
            return Err(FormatFreezeViolation::new(
                fid,
                "formats.manifest.byte_drift",
                8,
                format!(
                    "manifest BLAKE3 mismatch on '{relpath}': recorded={rec_b3} actual={actual_b3}"
                ),
            ));
        }
    }

    Ok(computed_manifest_digest)
}

fn write_log_records(
    log_path: &Path,
    records: &[FormatFreezeLogRecord],
) -> Result<String, FormatFreezeViolation> {
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            FormatFreezeViolation::new(
                "FMT-FORMATS-1",
                "formats.log.mkdir",
                5,
                format!("failed to create log dir {}: {e}", parent.display()),
            )
        })?;
    }
    let mut body = String::new();
    for rec in records {
        body.push_str(&rec.to_jsonl());
        body.push('\n');
    }
    fs::write(log_path, body.as_bytes()).map_err(|e| {
        FormatFreezeViolation::new(
            "FMT-FORMATS-1",
            "formats.log.write",
            5,
            format!("failed to write {}: {e}", log_path.display()),
        )
    })?;
    Ok(Digest32::blake3(body.as_bytes()).to_hex())
}

/// Run the full `xtask freeze-formats --check` verification against `repo_root`.
pub fn check_frozen_formats(
    repo_root: &Path,
    options: &FreezeFormatsOptions,
) -> Result<FreezeFormatsReport, FormatFreezeViolation> {
    let mut logs: Vec<FormatFreezeLogRecord> = Vec::new();
    let push_log = |logs: &mut Vec<FormatFreezeLogRecord>,
                    event: &str,
                    format_id: &str,
                    rule: &str,
                    digest: &str,
                    outcome: &str,
                    detail: String| {
        let step_index = logs.len();
        logs.push(FormatFreezeLogRecord {
            step_index,
            event: event.to_owned(),
            format_id: format_id.to_owned(),
            rule: rule.to_owned(),
            digest: digest.to_owned(),
            outcome: outcome.to_owned(),
            detail,
        });
    };

    let finish_err = |logs: &mut Vec<FormatFreezeLogRecord>,
                      err: FormatFreezeViolation|
     -> FormatFreezeViolation {
        push_log(
            logs,
            "freeze_formats_fail",
            &err.format_id,
            err.rule,
            "",
            "fail",
            err.detail.clone(),
        );
        if let Some(lp) = &options.log_path {
            let _ = write_log_records(lp, logs);
        }
        err
    };

    let reg_path = repo_root.join(FORMATS_REGISTRY_RELPATH);
    let reg_raw = match fs::read_to_string(&reg_path) {
        Ok(s) => s,
        Err(e) => {
            return Err(finish_err(
                &mut logs,
                FormatFreezeViolation::new(
                    "FMT-FORMATS-1",
                    "formats.registry.read",
                    8,
                    format!("failed to read {}: {e}", reg_path.display()),
                ),
            ));
        }
    };
    let (registry_digest, rows, migrations) = match parse_format_registry(&reg_raw) {
        Ok(parsed) => parsed,
        Err(err) => return Err(finish_err(&mut logs, err)),
    };
    push_log(
        &mut logs,
        "registry_parsed",
        "FMT-FORMATS-1",
        "formats.registry.meta",
        &registry_digest,
        "ok",
        format!("rows={} migrations={}", rows.len(), migrations.len()),
    );

    inventory::validate(&rows).map_err(|e| finish_err(&mut logs, e))?;

    // Build real binary golden bundles from live encoders/decoders.
    let binary_bundles = match build_all_frozen_binary_bundles() {
        Ok(b) => b,
        Err(e) => {
            return Err(finish_err(
                &mut logs,
                FormatFreezeViolation::new(
                    "golden:formats-m0",
                    "formats.binary.build_bundles",
                    8,
                    e,
                ),
            ));
        }
    };
    let bundle_map: BTreeMap<&str, _> = binary_bundles.iter().map(|b| (b.format_id, b)).collect();

    let mut actual_golden_file_digests: BTreeMap<String, String> = BTreeMap::new();
    let mut registry_binary_fuzz_pairs: BTreeSet<(String, String)> = BTreeSet::new();
    let mut verified = BTreeSet::new();
    let mut draft_later_formats = 0usize;
    let mut ledger_sink = VecFormatTraceSink::new();

    for row in &rows {
        match row.freeze_status.as_str() {
            "frozen" => {
                if let Err(err) = check_migration_requirement(row, &migrations) {
                    return Err(finish_err(&mut logs, err));
                }
                if row.codec == "binary-le-handwritten" {
                    if row.serde_permitted {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.binary.serde_permitted",
                                8,
                                "binary format must set serde_permitted = false (ADR-LEDGER-03)",
                            ),
                        ));
                    }
                    let Some(bundle) = bundle_map.get(row.id.as_str()) else {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.binary.unknown_bundle",
                                8,
                                format!(
                                    "no live binary encoder bundle registered for '{}'",
                                    row.id
                                ),
                            ),
                        ));
                    };
                    if row.version != bundle.version.to_string() {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.binary.version_drift",
                                8,
                                format!(
                                    "registry version '{}' != live encoder version '{}'",
                                    row.version, bundle.version
                                ),
                            ),
                        ));
                    }
                    let expected_n_minus_1 = bundle.n_minus_1_token();
                    if row.n_minus_1_version != expected_n_minus_1 {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.binary.n_minus_1_drift",
                                8,
                                format!(
                                    "registry n_minus_1_version '{}' != live '{}'",
                                    row.n_minus_1_version, expected_n_minus_1
                                ),
                            ),
                        ));
                    }
                    let expected_fuzz = bundle.fuzz_target.unwrap_or("");
                    if row.fuzz_target != expected_fuzz {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.fuzz.mismatch",
                                8,
                                format!(
                                    "registry fuzz_target '{}' != binary decoder fuzz_target '{expected_fuzz}'",
                                    row.fuzz_target
                                ),
                            ),
                        ));
                    }
                    registry_binary_fuzz_pairs.insert((row.id.clone(), row.fuzz_target.clone()));

                    let rel_golden = row.golden_path.clone().unwrap_or_else(|| {
                        format!("{FORMATS_GOLDENS_RELDIR}/{}.golden.toml", row.id)
                    });
                    let golden_full = repo_root.join(&rel_golden);
                    let raw_golden = match fs::read_to_string(&golden_full) {
                        Ok(s) => s,
                        Err(e) => {
                            return Err(finish_err(
                                &mut logs,
                                FormatFreezeViolation::new(
                                    &row.id,
                                    "formats.binary.golden_missing",
                                    8,
                                    format!("missing golden {}: {e}", golden_full.display()),
                                ),
                            ));
                        }
                    };
                    let file_b3 = Digest32::blake3(raw_golden.as_bytes()).to_hex();
                    let expected_entry = format!("{}.golden.toml:{file_b3}", row.id);
                    if !row.golden_digests.iter().any(|g| g == &expected_entry) {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.binary.golden_digest_drift",
                                8,
                                format!(
                                    "frozen golden '{}' file digest drifted from registries/formats.toml (actual={file_b3})",
                                    rel_golden
                                ),
                            ),
                        ));
                    }
                    if let Some(reg_sd) = &row.schema_digest {
                        let live_sd = bundle.schema_digest.to_hex();
                        if reg_sd != &live_sd {
                            return Err(finish_err(
                                &mut logs,
                                FormatFreezeViolation::new(
                                    &row.id,
                                    "formats.binary.schema_digest_drift",
                                    8,
                                    format!(
                                        "schema_digest mismatch on {}: registry={reg_sd} live={live_sd}",
                                        row.id
                                    ),
                                ),
                            ));
                        }
                    }
                    if let Err(err) =
                        verify_pinned_golden_toml(&raw_golden, bundle, &mut ledger_sink)
                    {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.binary.golden_verify",
                                8,
                                err.to_string(),
                            ),
                        ));
                    }
                    actual_golden_file_digests.insert(rel_golden, file_b3.clone());
                    verified.insert(row.id.as_str());
                    push_log(
                        &mut logs,
                        "binary_format_verified",
                        &row.id,
                        "golden:formats-m0",
                        &file_b3,
                        "ok",
                        format!(
                            "v={} n_minus_1={} vectors={} fuzz={}",
                            row.version,
                            row.n_minus_1_version,
                            bundle.vectors.len(),
                            row.fuzz_target
                        ),
                    );
                } else if row.id == "FMT-ENV-1" {
                    // Use the same semantic and inventory gate as check-envelopes, with
                    // this exact parsed row. Never resolve a path supplied by a pin.
                    crate::envelopes::verify_inventory(repo_root, row, &[]).map_err(|err| {
                        finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                "FMT-ENV-1",
                                "formats.env.inventory",
                                i32::from(err.exit_code()),
                                err.to_string(),
                            ),
                        )
                    })?;
                    verified.insert(row.id.as_str());
                    push_log(
                        &mut logs,
                        "text_format_verified",
                        "FMT-ENV-1",
                        "golden:formats-m0",
                        row.golden_manifest_digest.as_deref().unwrap_or(""),
                        "ok",
                        format!(
                            "v={} n_minus_1={} files={}",
                            row.version,
                            row.n_minus_1_version,
                            row.golden_digests.len()
                        ),
                    );
                } else {
                    let rel_golden = row.golden_path.clone().unwrap_or_else(|| {
                        format!("{FORMATS_GOLDENS_RELDIR}/{}.golden.toml", row.id)
                    });
                    let golden_full = repo_root.join(&rel_golden);
                    let raw_golden = match fs::read_to_string(&golden_full) {
                        Ok(s) => s,
                        Err(e) => {
                            return Err(finish_err(
                                &mut logs,
                                FormatFreezeViolation::new(
                                    &row.id,
                                    "formats.text.golden_missing",
                                    8,
                                    format!("missing text golden {}: {e}", golden_full.display()),
                                ),
                            ));
                        }
                    };
                    let file_b3 = Digest32::blake3(raw_golden.as_bytes()).to_hex();
                    let expected_entry = format!("{}.golden.toml:{file_b3}", row.id);
                    if !row.golden_digests.iter().any(|g| g == &expected_entry) {
                        return Err(finish_err(
                            &mut logs,
                            FormatFreezeViolation::new(
                                &row.id,
                                "formats.text.golden_digest_drift",
                                8,
                                format!(
                                    "frozen text golden '{}' file digest drifted from registries/formats.toml (actual={file_b3})",
                                    rel_golden
                                ),
                            ),
                        ));
                    }
                    let (_sd, vcount) = match verify_text_golden_file(row, &raw_golden) {
                        Ok(res) => res,
                        Err(err) => return Err(finish_err(&mut logs, err)),
                    };
                    // Also validate the real live workspace file under the frozen reader!
                    if let Some(live_rel) = live_workspace_file_for_text_format(&row.id) {
                        let live_path = repo_root.join(live_rel);
                        let live_raw = match fs::read_to_string(&live_path) {
                            Ok(s) => s,
                            Err(e) => {
                                return Err(finish_err(
                                    &mut logs,
                                    FormatFreezeViolation::new(
                                        &row.id,
                                        "formats.text.live_missing",
                                        8,
                                        format!("missing live file {}: {e}", live_path.display()),
                                    ),
                                ));
                            }
                        };
                        if let Err(e) = validate_text_format_payload(&row.id, &live_raw, false) {
                            return Err(finish_err(
                                &mut logs,
                                FormatFreezeViolation::new(
                                    &row.id,
                                    "formats.text.live_invalid",
                                    8,
                                    format!(
                                        "live file '{live_rel}' failed frozen {} reader: {e}",
                                        row.id
                                    ),
                                ),
                            ));
                        }
                    }
                    actual_golden_file_digests.insert(rel_golden, file_b3.clone());
                    verified.insert(row.id.as_str());
                    push_log(
                        &mut logs,
                        "text_format_verified",
                        &row.id,
                        "golden:formats-m0",
                        &file_b3,
                        "ok",
                        format!(
                            "v={} n_minus_1={} vectors={vcount}",
                            row.version, row.n_minus_1_version
                        ),
                    );
                }
            }
            "pending" => {}
            "draft" => {
                draft_later_formats += 1;
            }
            other => {
                return Err(finish_err(
                    &mut logs,
                    FormatFreezeViolation::new(
                        &row.id,
                        "formats.registry.status",
                        8,
                        format!("invalid freeze_status '{other}' (expected frozen|pending|draft)"),
                    ),
                ));
            }
        }
    }

    // Strict exact list equality: binary decoders <-> fuzz targets.
    let live_binary_fuzz_pairs: BTreeSet<(String, String)> = FROZEN_M0_BINARY_FORMATS
        .iter()
        .map(|&(id, target)| (id.to_owned(), target.to_owned()))
        .collect();
    if registry_binary_fuzz_pairs != live_binary_fuzz_pairs {
        return Err(finish_err(
            &mut logs,
            FormatFreezeViolation::new(
                "golden:formats-m0",
                "formats.fuzz.list_equality",
                8,
                format!(
                    "binary decoder <-> fuzz target list mismatch: registry={:?} live={:?}",
                    registry_binary_fuzz_pairs, live_binary_fuzz_pairs
                ),
            ),
        ));
    }

    // Verify FMT-SCALAR-1 mandatory BD-034 fixtures.
    if let Err(e) = verify_bd034_scalar_fixtures() {
        return Err(finish_err(
            &mut logs,
            FormatFreezeViolation::new("FMT-SCALAR-1", "formats.scalar.fixtures", 8, e),
        ));
    }

    // A missing, duplicated or unexpected report cannot stand in for a covered decoder.
    let mut binary_fuzz_iterations_total = 0usize;
    if options.run_fuzzers {
        match run_all_binary_fuzzers(options.fuzz_iterations, 0xBD34_2026, &mut ledger_sink) {
            Ok(reports) => {
                let observed: BTreeSet<_> = reports.iter()
                    .map(|r| (r.format_id.to_owned(), r.fuzz_target.to_owned()))
                    .collect();
                if observed != live_binary_fuzz_pairs || observed.len() != reports.len()
                    || reports.iter().any(|r| r.iterations != options.fuzz_iterations)
                {
                    return Err(finish_err(&mut logs, FormatFreezeViolation::new(
                        "golden:formats-m0", "formats.fuzz.coverage", 8,
                        "fuzz reports must cover each binary decoder exactly once at the requested depth",
                    )));
                }
                for rep in &reports {
                    binary_fuzz_iterations_total += rep.iterations;
                }
                push_log(
                    &mut logs,
                    "binary_fuzzers_ok",
                    "golden:formats-m0",
                    "formats.fuzz.bounded",
                    "",
                    "ok",
                    format!(
                        "targets={} iterations_total={}",
                        reports.len(),
                        binary_fuzz_iterations_total
                    ),
                );
            }
            Err(e) => {
                return Err(finish_err(
                    &mut logs,
                    FormatFreezeViolation::new("golden:formats-m0", "formats.fuzz.run", 8, e),
                ));
            }
        }
    }

    // ADR-LEDGER-03 dependency lints: zero serde in binary crates + zero sibling persisted types.
    let serde_free_binary_crates = match check_serde_absent_from_binary_crates(repo_root) {
        Ok(n) => n,
        Err(err) => return Err(finish_err(&mut logs, err)),
    };
    let sibling_type_free_crates = match check_no_sibling_persisted_types(repo_root) {
        Ok(n) => n,
        Err(err) => return Err(finish_err(&mut logs, err)),
    };
    push_log(
        &mut logs,
        "dependency_lints_ok",
        "ADR-LEDGER-03",
        "formats.deps",
        "",
        "ok",
        format!(
            "serde_free_binary_crates={serde_free_binary_crates} sibling_type_free_crates={sibling_type_free_crates}"
        ),
    );

    // Verify goldens/formats/manifest.toml records every golden file + inputs & source digests.
    let manifest_digest = match check_formats_manifest(repo_root, &actual_golden_file_digests) {
        Ok(d) => d,
        Err(err) => return Err(finish_err(&mut logs, err)),
    };
    push_log(
        &mut logs,
        "manifest_verified",
        "golden:formats-m0",
        "formats.manifest",
        &manifest_digest,
        "ok",
        format!("files={}", actual_golden_file_digests.len()),
    );

    let coverage = inventory::coverage(&verified).map_err(|e| finish_err(&mut logs, e))?;
    if options.strict_no_pending {
        coverage.strict().map_err(|e| finish_err(&mut logs, e))?;
        if !options.run_fuzzers || options.fuzz_iterations == 0 {
            return Err(finish_err(&mut logs, FormatFreezeViolation::new(
                "golden:formats-m0", "formats.fuzz.coverage", 8,
                "strict M0 exit requires a bounded run of every binary fuzz target",
            )));
        }
    }

    let (log_path_str, log_digest) = if let Some(lp) = &options.log_path {
        let d = write_log_records(lp, &logs)?;
        (Some(lp.display().to_string()), Some(d))
    } else {
        (None, None)
    };

    Ok(FreezeFormatsReport {
        total_formats: rows.len(),
        frozen_binary_formats: coverage.binary,
        frozen_text_formats: coverage.text,
        pending_m0_formats: coverage.pending,
        draft_later_formats,
        binary_fuzz_targets_verified: live_binary_fuzz_pairs.len(),
        binary_fuzz_iterations_total,
        scalar_fixtures_verified: true,
        serde_free_binary_crates,
        sibling_type_free_crates,
        manifest_digest,
        registry_digest,
        log_path: log_path_str,
        log_digest,
    })
}

fn live_workspace_file_for_text_format(format_id: &str) -> Option<&'static str> {
    match format_id {
        "FMT-STACK-1" => Some("franken-stack.lock"),
        "FMT-ALLOW-1" => Some("registries/allowlist.toml"),
        "FMT-LIFT-1" => Some("registries/lifts.toml"),
        "FMT-ASK-1" => Some("registries/upstream_asks.toml"),
        "FMT-RESACT-1" => Some("registries/reserved_acts.toml"),
        "FMT-EDITION-1" => Some("registries/editions/US-TX/preneed/tx-preneed-2026-synth.toml"),
        "FMT-VERBS-1" => Some("registries/verbs.toml"),
        "FMT-VINTAGE-1" => Some("data/snapshots/week1/week1_rows.jsonl"),
        "FMT-CROSS-1" => Some("data/snapshots/week1/week1_manifest.jsonl"),
        "FMT-EVIDBUNDLE-1" => Some(crate::evidence::BUNDLE_PATH),
        trust_base::FORMAT => Some(crate::trust_base::TRUST_BASE_REGISTRY),
        _ => None,
    }
}

/// The files under `repo_root` that [`check_frozen_formats`] reads, relative, for evidence that cites its verdict and
/// must be re-checked offline over the same bytes (the M0 evidence bundle). Only files that exist are listed: where
/// one is missing the check fails on it, and fails the same way wherever the listed files are laid out.
///
/// Kept in step with the reads above by `e2e:m0-evidence-claims`, which runs the check again over only the files a
/// bundle lists and fails when its verdict differs.
pub fn frozen_check_inputs(repo_root: &Path) -> BTreeSet<String> {
    let mut inputs: BTreeSet<String> = [FORMATS_REGISTRY_RELPATH, FORMATS_MANIFEST_RELPATH]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let rows = fs::read_to_string(repo_root.join(FORMATS_REGISTRY_RELPATH))
        .ok()
        .and_then(|raw| parse_format_registry(&raw).ok())
        .map(|(_, rows, _)| rows)
        .unwrap_or_default();
    for row in rows.iter().filter(|r| r.freeze_status == "frozen") {
        let binary = row.codec == "binary-le-handwritten";
        if !binary && row.id == "FMT-ENV-1" {
            // `envelopes::verify_inventory`: three registries and the whole envelope goldens directory.
            for name in ["verbs.toml", "refusals.toml", "refusal_families.toml"] {
                inputs.insert(format!("registries/{name}"));
            }
            let dir = crate::envelopes::ENVELOPE_GOLDENS_RELDIR;
            for entry in fs::read_dir(repo_root.join(dir)).into_iter().flatten().flatten() {
                if entry.file_type().is_ok_and(|t| t.is_file())
                    && let Some(name) = entry.file_name().to_str()
                {
                    inputs.insert(format!("{dir}/{name}"));
                }
            }
            continue;
        }
        inputs.insert(
            row.golden_path
                .clone()
                .unwrap_or_else(|| format!("{FORMATS_GOLDENS_RELDIR}/{}.golden.toml", row.id)),
        );
        if !binary && let Some(live) = live_workspace_file_for_text_format(&row.id) {
            inputs.insert(live.to_owned());
        }
    }
    // The ADR-LEDGER-03 dependency lints.
    for name in BINARY_FORMAT_CRATES.iter().chain(PERSISTED_FORMAT_CRATES) {
        inputs.insert(format!("crates/{name}/Cargo.toml"));
    }
    for name in PERSISTED_FORMAT_CRATES {
        let mut sources = Vec::new();
        let _ = collect_rs_files(&repo_root.join("crates").join(name).join("src"), &mut sources);
        inputs.extend(
            sources
                .iter()
                .filter_map(|p| p.strip_prefix(repo_root).ok()?.to_str().map(|s| s.replace('\\', "/"))),
        );
    }
    inputs.retain(|rel| repo_root.join(rel).is_file());
    inputs
}

// ============================================================================
// FMT-TERMS-1 golden generator and `freeze-formats --emit-golden` (fdc-97uu)
// ============================================================================

/// Path of the `FMT-TERMS-1` golden fixture.
pub const FMT_TERMS_1_GOLDEN_RELPATH: &str = "goldens/formats/FMT-TERMS-1.golden.toml";

fn terms_admitted_by(human: u64) -> Result<HumanRoleKey, String> {
    Ok(HumanRoleKey {
        human: HumanId::mint(human),
        role: RoleId::mint("data-steward").map_err(|e| e.to_string())?,
        tenant: TenantId::mint("T-PROGRAM").map_err(|e| e.to_string())?,
    })
}

/// A synthetic, labelled terms-text digest (the golden pins the codec, not a publisher's page).
fn terms_text_sha256(tag: &str) -> Sha256 {
    Sha256::digest(format!("fdcare:formats:fmt-terms-1:terms-text:{tag}").as_bytes())
}

fn attribution(tag: &str) -> LicenceObligation {
    LicenceObligation::Attribution {
        text: Digest32::blake3(format!("fdcare:formats:fmt-terms-1:attribution:{tag}").as_bytes()),
    }
}

fn terms_row(
    source_id: &str,
    theme: Option<&str>,
    release: Option<&str>,
    licence: &str,
    obligations: Vec<LicenceObligation>,
    human: u64,
) -> Result<TermsRow, String> {
    Ok(TermsRow {
        source_id: source_id.to_owned(),
        theme: theme.map(str::to_owned),
        provider: None,
        region: None,
        release: release.map(str::to_owned),
        licence: licence.to_owned(),
        obligations: obligations.into_iter().collect(),
        terms_sha256: terms_text_sha256(&format!(
            "{source_id}:{}:{}",
            theme.unwrap_or("-"),
            release.unwrap_or("-")
        )),
        admitted_by: terms_admitted_by(human)?,
    })
}

/// The documents `FMT-TERMS-1`'s valid golden vectors render: `(minimal, typical, boundary)`.
///
/// Minimal is one public-domain row with no optional axis and no obligation. Typical is the six
/// Overture themes of the arm-D release (Places and Addresses attribution only, the other four
/// ODbL share-alike), OpenStreetMap, and CDC WONDER's suppression terms. Boundary fills every
/// axis with escaped and non-ASCII text, carries all eight obligations and the largest TOML
/// `human`, beside a row of the same source and theme with absent axes (which sorts first).
pub fn fmt_terms_1_golden_documents()
-> Result<(TermsDocument, TermsDocument, TermsDocument), String> {
    let err = |e: TermsError| e.to_string();
    let minimal = TermsDocument::new(vec![terms_row(
        "4.02",
        None,
        None,
        "LicenseRef-us-public-domain",
        Vec::new(),
        1,
    )?])
    .map_err(err)?;

    let mut typical_rows = Vec::new();
    for theme in OvertureTheme::ALL {
        let (licence, mut obligations) = match theme.licence() {
            OvertureLicence::AttributionOnly => ("CDLA-Permissive-2.0", Vec::new()),
            OvertureLicence::Odbl => (
                "ODbL-1.0",
                vec![LicenceObligation::ShareAlike {
                    licence: ShareAlikeLicence::Odbl10,
                }],
            ),
        };
        obligations.push(attribution(&format!("overture:{}", theme.as_str())));
        typical_rows.push(terms_row(
            "4.16",
            Some(theme.as_str()),
            Some(ARM_D_OVERTURE_RELEASE),
            licence,
            obligations,
            2,
        )?);
    }
    typical_rows.push(terms_row(
        "4.03",
        None,
        None,
        "ODbL-1.0",
        vec![
            attribution("osm"),
            LicenceObligation::ShareAlike {
                licence: ShareAlikeLicence::Odbl10,
            },
        ],
        2,
    )?);
    typical_rows.push(terms_row(
        "1.02",
        None,
        None,
        "LicenseRef-cdc-wonder-dua",
        vec![
            LicenceObligation::Suppression {
                rule: "NCHS-suppress-1-9".to_owned(),
            },
            LicenceObligation::NoReidentification,
        ],
        3,
    )?);
    let typical = TermsDocument::new(typical_rows).map_err(err)?;

    let mut full = terms_row(
        "4.16",
        Some("places"),
        Some(ARM_D_OVERTURE_RELEASE),
        "LicenseRef-boundary.v1+",
        vec![
            attribution("boundary"),
            LicenceObligation::ShareAlike {
                licence: ShareAlikeLicence::Odbl10,
            },
            LicenceObligation::Suppression {
                rule: "rule with \"quotes\", a backslash \\ and \u{e9}".to_owned(),
            },
            LicenceObligation::NoReidentification,
            LicenceObligation::NoRedistribution,
            LicenceObligation::NoMarketingUse,
            LicenceObligation::NoAiTraining,
            LicenceObligation::AgreementTerms {
                agreement: Digest32::blake3(b"fdcare:formats:fmt-terms-1:agreement:boundary"),
            },
        ],
        u64::try_from(i64::MAX).map_err(|e| e.to_string())?,
    )?;
    full.provider = Some("provider \"q\" \\ r\u{e9}sum\u{e9}".to_owned());
    full.region = Some("US-TX".to_owned());
    let absent_axes = terms_row(
        "4.16",
        Some("places"),
        None,
        "CDLA-Permissive-2.0",
        vec![attribution("overture:places")],
        4,
    )?;
    let boundary = TermsDocument::new(vec![full, absent_axes]).map_err(err)?;
    Ok((minimal, typical, boundary))
}

fn mutate(text: &str, from: &str, to: &str) -> Result<String, String> {
    if text.contains(from) {
        Ok(text.replacen(from, to, 1))
    } else {
        Err(format!("FMT-TERMS-1 golden mutation target {from:?} absent"))
    }
}

/// One golden vector: `(name, kind, expect_ok, payload, note)`.
pub type TextGoldenVector = (&'static str, &'static str, bool, String, &'static str);

/// `FMT-TERMS-1`'s golden vectors: the valid ones are [`TermsDocument::to_canonical_toml`] output
/// (and its `N-1` header form), the malformed ones that output with one defect each.
pub fn fmt_terms_1_golden_vectors() -> Result<Vec<TextGoldenVector>, String> {
    let (minimal, typical, boundary) = fmt_terms_1_golden_documents()?;
    let min = minimal.to_canonical_toml();
    let typ = typical.to_canonical_toml();
    let bnd = boundary.to_canonical_toml();
    let LicenceObligation::Attribution { text: osm_text } = attribution("osm") else {
        return Err("attribution() must build an Attribution".to_owned());
    };
    let osm_attr = format!(
        "{{ kind = \"Attribution\", text = \"{}\" }}",
        osm_text.to_hex()
    );
    let share = "{ kind = \"ShareAlike\", licence = \"Odbl10\" }";
    let osm_list = format!("[{osm_attr}, {share}]");
    let (head, row) = min
        .split_once("\n[[terms]]")
        .ok_or_else(|| "minimal render has no [[terms]] row".to_owned())?;
    let min_sha = minimal
        .rows()
        .first()
        .map(|r| r.terms_sha256.to_hex())
        .ok_or_else(|| "minimal document has no row".to_owned())?;
    // Move the first row (1.02, the smallest key) to the end.
    let (lead, rest) = typ
        .split_once("\n[[terms]]")
        .ok_or_else(|| "typical render has no [[terms]] row".to_owned())?;
    let (first_row, others) = rest
        .split_once("\n[[terms]]")
        .ok_or_else(|| "typical render has one row".to_owned())?;
    let reordered = format!("{lead}\n[[terms]]{others}\n[[terms]]{first_row}");
    Ok(vec![
        ("minimal", "minimal", true, min.clone(), "one public-domain row, no optional axis, no obligation"),
        ("typical", "typical", true, typ.clone(), "six Overture themes of one release, OpenStreetMap and CDC WONDER"),
        ("boundary", "boundary", true, bnd, "every axis with escaped and non-ASCII text, all eight obligations, human = i64::MAX, beside the same source and theme with absent axes"),
        ("n_minus_1", "n_minus_1", true, minimal.to_v0_toml_for_compat_test(), "N-1 FMT-TERMS-0 header"),
        ("malformed_unsorted_obligations", "malformed", false, mutate(&typ, &osm_list, &format!("[{share}, {osm_attr}]"))?, "obligations out of canonical order"),
        ("malformed_duplicate_obligation", "malformed", false, mutate(&typ, &osm_list, &format!("[{osm_attr}, {osm_attr}, {share}]"))?, "the same obligation twice"),
        ("malformed_unsorted_rows", "malformed", false, reordered, "rows out of canonical key order"),
        ("malformed_duplicate_row_key", "malformed", false, format!("{head}\n[[terms]]{row}\n[[terms]]{row}"), "two rows for one source x theme x provider x region x release"),
        ("malformed_unknown_key", "malformed", false, mutate(&min, "licence = ", "license = \"CC0-1.0\"\nlicence = ")?, "a key the format does not define"),
        ("malformed_missing_key", "malformed", false, mutate(&min, &format!("terms_sha256 = \"{min_sha}\"\n"), "")?, "terms_sha256 absent"),
        ("malformed_uppercase_hex", "malformed", false, mutate(&min, &min_sha, &min_sha.to_ascii_uppercase())?, "non-canonical uppercase hex"),
        ("malformed_duplicate_toml_key", "malformed", false, mutate(&min, "licence = ", "licence = \"CC0-1.0\"\nlicence = ")?, "a TOML key twice"),
        ("malformed_unknown_obligation_kind", "malformed", false, mutate(&typ, "kind = \"NoReidentification\"", "kind = \"NoReidentify\"")?, "unknown obligation kind"),
        ("malformed_unknown_version", "malformed", false, mutate(&mutate(&min, "fdcare.terms/1", "fdcare.terms/2")?, "\"FMT-TERMS-1\"", "\"FMT-TERMS-2\"")?, "N+1 version refused"),
    ])
}

fn toml_basic_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `FMT-TERMS-1`'s golden fixture text (the file at [`FMT_TERMS_1_GOLDEN_RELPATH`] must equal it).
pub fn fmt_terms_1_golden_toml() -> Result<String, String> {
    let vectors = fmt_terms_1_golden_vectors()?;
    let schema_digest = Digest32::blake3(FMT_TERMS_1_SCHEMA_SIGNATURE.as_bytes()).to_hex();
    let source_digest = vectors
        .iter()
        .find(|v| v.1 == "typical")
        .map(|v| Digest32::blake3(v.3.as_bytes()).to_hex())
        .ok_or_else(|| "FMT-TERMS-1 has no typical vector".to_owned())?;
    let mut out = String::new();
    out.push_str("# Frozen text-toml-strict format golden fixture (`golden:formats-m0`, ADR-LEDGER-03, fdc-97uu).\n");
    out.push_str("# Generated by `cargo run -p xtask -- freeze-formats --emit-golden FMT-TERMS-1` from the real\n");
    out.push_str("# fdcare_core::rights::terms encoder; each malformed vector is its output with one defect.\n\n");
    out.push_str("[format]\nid = \"FMT-TERMS-1\"\nowner_section = \"§32.4\"\nowning_bead = \"BD-223\"\n");
    out.push_str("version = 1\nn_minus_1_version = 0\nkind = \"text_toml\"\n");
    out.push_str("decoder_crate = \"fdcare-core\"\ndecoder_module = \"fdcare_core::rights::terms\"\n");
    out.push_str(&format!(
        "schema_signature = {}\nschema_digest = \"{schema_digest}\"\nsource_digest = \"{source_digest}\"\nvector_count = {}\n",
        toml_basic_string(FMT_TERMS_1_SCHEMA_SIGNATURE),
        vectors.len()
    ));
    for (name, kind, expect_ok, payload, note) in &vectors {
        let bytes = payload.as_bytes();
        out.push_str(&format!(
            "\n[[vector]]\nname = \"{name}\"\nkind = \"{kind}\"\nexpect_ok = {expect_ok}\nbyte_len = {}\nblake3 = \"{}\"\nhex = \"{}\"\nnote = {}\n",
            bytes.len(),
            Digest32::blake3(bytes).to_hex(),
            bytes_to_hex(bytes),
            toml_basic_string(note)
        ));
    }
    Ok(out)
}

/// Path of the `FMT-CLOSURE-1` golden fixture.
pub const FMT_CLOSURE_1_GOLDEN_RELPATH: &str = "goldens/formats/FMT-CLOSURE-1.golden.toml";

/// The receipts `FMT-CLOSURE-1`'s valid golden vectors render: `(minimal, typical, boundary)`.
pub fn fmt_closure_1_golden_receipts()
-> Result<(ClosureReceipt, ClosureReceipt, ClosureReceipt), String> {
    let min_out = Digest32::blake3(b"fdcare:formats:fmt-closure-1:minimal:output");
    let minimal = ClosureReceipt {
        row: "FD-AS-00".to_owned(),
        source_tree: Digest32::blake3(b"fdcare:formats:fmt-closure-1:minimal:source"),
        dependency_closure: Digest32::blake3(b"fdcare:formats:fmt-closure-1:minimal:deps"),
        command_env: Digest32::blake3(b"fdcare:formats:fmt-closure-1:minimal:env"),
        output: min_out,
        sibling_trees: Vec::new(),
        retrieval: RetrievalReceipt {
            origin: "https://crates.io/crates/asupersync".to_owned(),
            commit: "0000000000000000000000000000000000000001".to_owned(),
            retrieved_by: "cargo-vendor-check".to_owned(),
            retrieved_at: "2026-11-30T00:00:00Z".to_owned(),
            remote_fetchable: true,
            archive_blake3: Digest32::blake3(b"fdcare:formats:fmt-closure-1:minimal:archive"),
        },
        rebuilt_on: RebuildAttestation {
            host: "vmi1152480".to_owned(),
            os_arch: "x86_64-unknown-linux-gnu".to_owned(),
            rebuilt_at: "2026-11-30T00:05:00Z".to_owned(),
            clean_dir: true,
            output_blake3: min_out,
        },
    };
    let typ_out = Digest32::blake3(b"fdcare:formats:fmt-closure-1:typical:output");
    let typical = ClosureReceipt {
        row: "airlock-fdcare-ingest".to_owned(),
        source_tree: Digest32::blake3(b"fdcare:formats:fmt-closure-1:typical:source"),
        dependency_closure: Digest32::blake3(b"fdcare:formats:fmt-closure-1:typical:deps"),
        command_env: Digest32::blake3(b"fdcare:formats:fmt-closure-1:typical:env"),
        output: typ_out,
        sibling_trees: vec![SiblingTreeDigest {
            name: "crates/fdcare-core".to_owned(),
            blake3: Digest32::blake3(b"fdcare:formats:fmt-closure-1:typical:sibling:fdcare-core"),
        }],
        retrieval: RetrievalReceipt {
            origin: "https://github.com/Dicklesworthstone/franken_deathcare.git".to_owned(),
            commit: "b6672c860c7988b465b743a13747d68bbe96f0c5".to_owned(),
            retrieved_by: "airlock-rebuilder".to_owned(),
            retrieved_at: "2026-12-03T23:54:04Z".to_owned(),
            remote_fetchable: true,
            archive_blake3: Digest32::blake3(b"fdcare:formats:fmt-closure-1:typical:archive"),
        },
        rebuilt_on: RebuildAttestation {
            host: "vmi1152480".to_owned(),
            os_arch: "x86_64-unknown-linux-gnu".to_owned(),
            rebuilt_at: "2026-12-03T23:55:12Z".to_owned(),
            clean_dir: true,
            output_blake3: typ_out,
        },
    };
    let bnd_out = Digest32::blake3(b"fdcare:formats:fmt-closure-1:boundary:output");
    let boundary = ClosureReceipt {
        row: "FD-FSIM-BIN".to_owned(),
        source_tree: Digest32::blake3(b"fdcare:formats:fmt-closure-1:boundary:source"),
        dependency_closure: Digest32::blake3(b"fdcare:formats:fmt-closure-1:boundary:deps"),
        command_env: Digest32::blake3(b"fdcare:formats:fmt-closure-1:boundary:env"),
        output: bnd_out,
        sibling_trees: vec![
            SiblingTreeDigest {
                name: "crates/fdcare-core".to_owned(),
                blake3: Digest32::blake3(b"fdcare:formats:fmt-closure-1:boundary:sib:a"),
            },
            SiblingTreeDigest {
                name: "siblings/fs-det-math \"v1\" \\ résumé".to_owned(),
                blake3: Digest32::blake3(b"fdcare:formats:fmt-closure-1:boundary:sib:b"),
            },
        ],
        retrieval: RetrievalReceipt {
            origin: "local-archive://owner/frankensim (P-9 local-only commit)".to_owned(),
            commit: "abcdef0123456789abcdef0123456789abcdef01".to_owned(),
            retrieved_by: "steward \"q\" \\ résumé".to_owned(),
            retrieved_at: "2024-02-29T23:59:59Z".to_owned(),
            remote_fetchable: false,
            archive_blake3: Digest32::blake3(b"fdcare:formats:fmt-closure-1:boundary:archive"),
        },
        rebuilt_on: RebuildAttestation {
            host: "clean-builder-02.internal".to_owned(),
            os_arch: "aarch64-apple-darwin".to_owned(),
            rebuilt_at: "2026-12-04T00:00:00Z".to_owned(),
            clean_dir: true,
            output_blake3: bnd_out,
        },
    };
    for r in [&minimal, &typical, &boundary] {
        r.validate().map_err(|e| e.to_string())?;
    }
    Ok((minimal, typical, boundary))
}

/// `FMT-CLOSURE-1`'s golden vectors (minimal, typical, boundary, N-1, plus 10 single-defect
/// malformed vectors covering 529 rebuild mismatch/dirty dir, P-9 short commit, ordering, unknown
/// keys, duplicate keys, uppercase hex, and N+1 version refusal).
pub fn fmt_closure_1_golden_vectors() -> Result<Vec<TextGoldenVector>, String> {
    let (minimal, typical, boundary) = fmt_closure_1_golden_receipts()?;
    let min = minimal.to_canonical_toml();
    let typ = typical.to_canonical_toml();
    let bnd = boundary.to_canonical_toml();
    let n_minus_1 = minimal.to_v0_toml_for_compat_test();
    let mutate = |src: &str, from: &str, to: &str| -> Result<String, String> {
        if from == to {
            return Err(format!("FMT-CLOSURE-1 golden mutation is a no-op on {from:?}"));
        }
        if src.contains(from) {
            Ok(src.replacen(from, to, 1))
        } else {
            Err(format!("FMT-CLOSURE-1 golden mutation target {from:?} absent"))
        }
    };
    let min_out = minimal.output.to_hex();
    let bad_out = Digest32::blake3(b"fdcare:formats:fmt-closure-1:rebuilt-mismatch").to_hex();
    let sib_a = format!(
        "{{ name = {}, blake3 = \"{}\" }}",
        toml_basic_string(&boundary.sibling_trees[0].name),
        boundary.sibling_trees[0].blake3.to_hex()
    );
    let sib_b = format!(
        "{{ name = {}, blake3 = \"{}\" }}",
        toml_basic_string(&boundary.sibling_trees[1].name),
        boundary.sibling_trees[1].blake3.to_hex()
    );
    let bnd_sib_list = format!("[{sib_a}, {sib_b}]");
    Ok(vec![
        ("minimal", "minimal", true, min.clone(), "single closure row with empty sibling_trees"),
        ("typical", "typical", true, typ, "airlock-fdcare-ingest closure binding fdcare-core sibling tree"),
        ("boundary", "boundary", true, bnd.clone(), "multiple sibling trees with escaped/UTF-8 names, leap-day timestamp, remote_fetchable=false"),
        ("n_minus_1", "n_minus_1", true, n_minus_1, "N-1 FMT-CLOSURE-0 header"),
        (
            "malformed_rebuild_mismatch_529",
            "malformed",
            false,
            mutate(
                &min,
                &format!("output_blake3 = \"{min_out}\""),
                &format!("output_blake3 = \"{bad_out}\""),
            )?,
            "rebuilt_on.output_blake3 disagrees with receipt.output (refuses 529)",
        ),
        (
            "malformed_dirty_rebuild_529",
            "malformed",
            false,
            mutate(&min, "clean_dir = true", "clean_dir = false")?,
            "clean_dir = false violates ADR-SUB-08 clean-directory rebuild (refuses 529)",
        ),
        (
            "malformed_short_commit_p9",
            "malformed",
            false,
            mutate(&min, "commit = \"0000000000000000000000000000000000000001\"", "commit = \"0000001\"")?,
            "short git commit SHA violates P-9 40-char pin rule (refuses 513)",
        ),
        (
            "malformed_unsorted_siblings",
            "malformed",
            false,
            mutate(&bnd, &bnd_sib_list, &format!("[{sib_b}, {sib_a}]"))?,
            "sibling_trees out of ascending name order",
        ),
        (
            "malformed_duplicate_sibling",
            "malformed",
            false,
            mutate(&bnd, &bnd_sib_list, &format!("[{sib_a}, {sib_a}]"))?,
            "duplicate sibling tree name",
        ),
        (
            "malformed_unknown_key",
            "malformed",
            false,
            mutate(&min, "row = ", "extra_key = \"nope\"\nrow = ")?,
            "unknown key in [receipt]",
        ),
        (
            "malformed_missing_key",
            "malformed",
            false,
            mutate(&min, &format!("command_env = \"{}\"\n", minimal.command_env.to_hex()), "")?,
            "command_env digest absent",
        ),
        (
            "malformed_uppercase_hex",
            "malformed",
            false,
            mutate(&min, &min_out, &min_out.to_ascii_uppercase())?,
            "non-canonical uppercase hex digest",
        ),
        (
            "malformed_duplicate_toml_key",
            "malformed",
            false,
            mutate(&min, "row = ", "row = \"DUP\"\nrow = ")?,
            "duplicate TOML key",
        ),
        (
            "malformed_unknown_version",
            "malformed",
            false,
            mutate(
                &mutate(&min, "fdcare.closure/1", "fdcare.closure/2")?,
                "\"FMT-CLOSURE-1\"",
                "\"FMT-CLOSURE-2\"",
            )?,
            "N+1 version refused",
        ),
    ])
}

/// `FMT-CLOSURE-1`'s golden fixture text (the file at [`FMT_CLOSURE_1_GOLDEN_RELPATH`] must equal it).
pub fn fmt_closure_1_golden_toml() -> Result<String, String> {
    let vectors = fmt_closure_1_golden_vectors()?;
    let schema_digest = Digest32::blake3(FMT_CLOSURE_1_SCHEMA_SIGNATURE.as_bytes()).to_hex();
    let source_digest = vectors
        .iter()
        .find(|v| v.1 == "typical")
        .map(|v| Digest32::blake3(v.3.as_bytes()).to_hex())
        .ok_or_else(|| "FMT-CLOSURE-1 has no typical vector".to_owned())?;
    let mut out = String::new();
    out.push_str("# Frozen text-toml-strict format golden fixture (`golden:formats-m0`, ADR-LEDGER-03, BD-225).\n");
    out.push_str("# Generated by `cargo run -p xtask -- freeze-formats --emit-golden FMT-CLOSURE-1` from the real\n");
    out.push_str("# xtask::stack ClosureReceipt encoder; each malformed vector is its output with one defect.\n\n");
    out.push_str("[format]\nid = \"FMT-CLOSURE-1\"\nowner_section = \"§29.5\"\nowning_bead = \"BD-225\"\n");
    out.push_str("version = 1\nn_minus_1_version = 0\nkind = \"text_toml\"\n");
    out.push_str("decoder_crate = \"xtask\"\ndecoder_module = \"xtask::stack\"\n");
    out.push_str(&format!(
        "schema_signature = {}\nschema_digest = \"{schema_digest}\"\nsource_digest = \"{source_digest}\"\nvector_count = {}\n",
        toml_basic_string(FMT_CLOSURE_1_SCHEMA_SIGNATURE),
        vectors.len()
    ));
    for (name, kind, expect_ok, payload, note) in &vectors {
        let bytes = payload.as_bytes();
        out.push_str(&format!(
            "\n[[vector]]\nname = \"{name}\"\nkind = \"{kind}\"\nexpect_ok = {expect_ok}\nbyte_len = {}\nblake3 = \"{}\"\nhex = \"{}\"\nnote = {}\n",
            bytes.len(),
            Digest32::blake3(bytes).to_hex(),
            bytes_to_hex(bytes),
            toml_basic_string(note)
        ));
    }
    Ok(out)
}

/// The golden fixture text for `format_id` from its live generator: a frozen binary bundle's
/// `render_golden_toml`, [`fmt_terms_1_golden_toml`], [`fmt_closure_1_golden_toml`], or the
/// assetbase, issuer-mirror or trust-base generator.
pub fn render_format_golden(format_id: &str) -> Result<String, String> {
    if format_id == "FMT-TERMS-1" {
        return fmt_terms_1_golden_toml();
    }
    if format_id == "FMT-CLOSURE-1" {
        return fmt_closure_1_golden_toml();
    }
    if assetbase::FORMATS.contains(&format_id) {
        return assetbase::golden_toml(format_id);
    }
    if format_id == trust_base::FORMAT {
        return trust_base::golden_toml();
    }
    if format_id == issuer_mirror::FORMAT {
        return issuer_mirror::golden_toml();
    }
    build_all_frozen_binary_bundles()?
        .iter()
        .find(|b| b.format_id == format_id)
        .map(FrozenFormatBundle::render_golden_toml)
        .ok_or_else(|| {
            format!("no golden generator for '{format_id}' (frozen binary formats, FMT-TERMS-1, FMT-CLOSURE-1, FMT-ISSUER-MIRROR-1, FMT-ASSETBASE-CORE-1, FMT-ASSETBASE-ODBL-1, FMT-TRUSTBASE-1)")
        })
}

/// `freeze-formats --emit-golden <FMT-ID>`: write `goldens/formats/<FMT-ID>.golden.toml` from its
/// live generator when the file is absent; report it unchanged when the filed bytes are equal;
/// refuse (exit 8) when a filed golden differs, since a frozen golden is never rewritten in place.
/// With `print`, write nothing: the golden goes to stdout and its digests to stderr, for builds
/// that run on another machine.
fn emit_format_golden(repo_root: &Path, format_id: &str, print: bool) -> (i32, String, String) {
    let text = match render_format_golden(format_id) {
        Ok(t) => t,
        Err(e) => return (2, String::new(), format!("freeze-formats --emit-golden: {e}\n")),
    };
    let rel = format!("{FORMATS_GOLDENS_RELDIR}/{format_id}.golden.toml");
    let path = repo_root.join(&rel);
    let header = parse_toml(&text)
        .ok()
        .and_then(|d| d.get("format").and_then(TomlValue::as_table).cloned())
        .unwrap_or_default();
    let field = |k: &str| match header.get(k) {
        Some(TomlValue::Str(s)) => s.clone(),
        Some(TomlValue::Int(n)) => n.to_string(),
        _ => String::new(),
    };
    let summary = format!(
        "blake3={}, schema_digest={}, source_digest={}, vectors={}, n_minus_1_version={}",
        Digest32::blake3(text.as_bytes()).to_hex(),
        field("schema_digest"),
        field("source_digest"),
        field("vector_count"),
        field("n_minus_1_version")
    );
    if print {
        return (0, text, format!("freeze-formats: printed {rel} ({summary})\n"));
    }
    match fs::read_to_string(&path) {
        Ok(filed) if filed == text => (
            0,
            format!("freeze-formats: unchanged {rel} ({summary})\n"),
            String::new(),
        ),
        Ok(_) => (
            8,
            String::new(),
            format!(
                "formats.golden.emit_refused: {rel} is filed with different bytes; a frozen golden is never rewritten in place (a wire change is N+1 with a [[migration]])\n"
            ),
        ),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let written = path
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::write(&path, &text));
            match written {
                Ok(()) => (
                    0,
                    format!("freeze-formats: wrote {rel} ({summary})\n"),
                    String::new(),
                ),
                Err(e) => (2, String::new(), format!("freeze-formats: {}: {e}\n", path.display())),
            }
        }
        Err(e) => (2, String::new(), format!("freeze-formats: {}: {e}\n", path.display())),
    }
}

/// Render a human-readable summary table for `xtask formats`.
pub fn render_formats_table(repo_root: &Path) -> Result<String, FormatFreezeViolation> {
    let raw = fs::read_to_string(repo_root.join(FORMATS_REGISTRY_RELPATH)).map_err(|e| {
        FormatFreezeViolation::new(
            "FMT-FORMATS-1",
            "formats.registry.read",
            8,
            format!("read failed: {e}"),
        )
    })?;
    let (_digest, rows, _migs) = parse_format_registry(&raw)?;
    let mut out = String::new();
    out.push_str(
        "ID                      | MS | STATUS  | VER | N-1 | OWNER  | BEAD       | FUZZ\n",
    );
    out.push_str("------------------------+----+---------+-----+-----+--------+------------+---------------------\n");
    for r in &rows {
        out.push_str(&format!(
            "{:<23} | {:<2} | {:<7} | {:<3} | {:<3} | {:<6} | {:<10} | {}\n",
            r.id,
            r.milestone,
            r.freeze_status,
            r.version,
            if r.n_minus_1_version.len() > 3 {
                "-"
            } else {
                &r.n_minus_1_version
            },
            r.owner_section,
            r.owning_bead,
            if r.fuzz_target.is_empty() {
                "-"
            } else {
                &r.fuzz_target
            }
        ));
    }
    Ok(out)
}

/// Negative defect self-test cases executed on isolated temp copies by `e2e:formats-freeze`.
pub const NEGATIVE_FORMAT_DEFECT_CASES: &[&str] = &[
    "byte-flip",
    "unversioned-field",
    "missing-migration",
    "serde-in-binary-crate",
    "sibling-persisted-type",
];

pub(crate) const EXIT_DEFECTS: &[(&str, &str, &str)] = &[
    ("draft-m0", "FMT-ISSUER-MIRROR-1", "formats.inventory.freeze_status"),
    ("postpone", "FMT-ISSUER-MIRROR-1", "formats.inventory.milestone"),
    ("wrong-owner", "FMT-ISSUER-MIRROR-1", "formats.inventory.owner"),
    ("missing-decoder", "FMT-ISSUER-MIRROR-1", "formats.inventory.decoder_module"),
    ("swap-id", "FMT-IMPOSTOR-1", "formats.registry.unexpected"),
    ("duplicate-id", "FMT-ENV-1", "formats.registry.duplicate"),
    ("extra-id", "FMT-EXTRA-1", "formats.registry.unexpected"),
];

fn copy_tree_for_sandbox(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("read_dir {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree_for_sandbox(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|e| format!("copy {}: {e}", from.display()))?;
        }
    }
    Ok(())
}

fn clone_repo_for_defect_check(repo_root: &Path, label: &str) -> Result<PathBuf, String> {
    static DEFECT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let base = std::env::var("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo_root.join("target").join("tmp-formats-defects"));
    let seq = DEFECT_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let sb = base.join(format!("fmt-defect-{label}-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&sb);
    fs::create_dir_all(&sb).map_err(|e| format!("create sandbox {}: {e}", sb.display()))?;
    fs::copy(
        repo_root.join("franken-stack.lock"),
        sb.join("franken-stack.lock"),
    )
    .map_err(|e| format!("copy stack lock: {e}"))?;
    copy_tree_for_sandbox(&repo_root.join("registries"), &sb.join("registries"))?;
    copy_tree_for_sandbox(
        &repo_root.join("goldens").join("formats"),
        &sb.join("goldens").join("formats"),
    )?;
    // Live payloads behind the frozen FMT-VINTAGE-1/FMT-CROSS-1 rows.
    copy_tree_for_sandbox(
        &repo_root.join("data/snapshots/week1"),
        &sb.join("data/snapshots/week1"),
    )?;
    // Live payload behind the frozen FMT-EVIDBUNDLE-1 row.
    let bundle = sb.join(crate::evidence::BUNDLE_PATH);
    if let Some(dir) = bundle.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    fs::copy(repo_root.join(crate::evidence::BUNDLE_PATH), &bundle)
        .map_err(|e| format!("copy evidence bundle: {e}"))?;
    copy_tree_for_sandbox(
        &repo_root.join("crates/fdcare-cli/tests/goldens/envelopes"),
        &sb.join("crates/fdcare-cli/tests/goldens/envelopes"),
    )?;
    for &c in BINARY_FORMAT_CRATES {
        let dst_crate = sb.join("crates").join(c);
        fs::create_dir_all(dst_crate.join("src")).map_err(|e| format!("mkdir crate: {e}"))?;
        fs::copy(
            repo_root.join("crates").join(c).join("Cargo.toml"),
            dst_crate.join("Cargo.toml"),
        )
        .map_err(|e| format!("copy Cargo.toml: {e}"))?;
        if PERSISTED_FORMAT_CRATES.contains(&c) {
            copy_tree_for_sandbox(
                &repo_root.join("crates").join(c).join("src"),
                &dst_crate.join("src"),
            )?;
        }
    }
    Ok(sb)
}

pub(crate) fn rewrite_registry_canonical_digest(raw: &str) -> Result<String, String> {
    let doc = parse_toml(raw).map_err(|e| format!("parse mutated formats.toml: {e}"))?;
    let new_digest = canonical_digest(&doc).to_hex();
    let mut out = String::new();
    let mut replaced = false;
    for line in raw.lines() {
        if !replaced && line.trim_start().starts_with("digest = ") {
            out.push_str(&format!("digest = \"{new_digest}\"\n"));
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !replaced {
        return Err("formats.toml missing [meta] digest line".to_owned());
    }
    Ok(out)
}

fn execute_negative_defect_case(
    repo_root: &Path,
    case: &str,
    json_mode: bool,
) -> (i32, String, String) {
    let sb = match clone_repo_for_defect_check(repo_root, case) {
        Ok(p) => p,
        Err(e) => return (5, String::new(), format!("sandbox setup failed: {e}\n")),
    };

    let apply_res: Result<(), String> = match case {
        name if EXIT_DEFECTS.iter().any(|d| d.0 == name) => {
            let path = sb.join(FORMATS_REGISTRY_RELPATH);
            fs::read_to_string(&path).map_err(|e| e.to_string())
                .and_then(|raw| inventory::plant(&raw, name))
                .and_then(|raw| fs::write(path, raw).map_err(|e| e.to_string()))
        }
        "byte-flip" => {
            let p = sb.join("goldens/formats/FMT-CAS-1.golden.toml");
            fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|raw| {
                    let mut_raw = raw.replacen("hex = \"46444353", "hex = \"46444352", 1);
                    fs::write(&p, mut_raw).map_err(|e| e.to_string())
                })
        }
        "unversioned-field" => {
            let gp = sb.join("goldens/formats/FMT-CERT-1.golden.toml");
            let rp = sb.join(FORMATS_REGISTRY_RELPATH);
            fs::read_to_string(&gp)
                .map_err(|e| e.to_string())
                .and_then(|graw| {
                    let gmut = graw.replace(
                        "schema_signature = \"",
                        "schema_signature = \"unversioned_extra:u64|",
                    );
                    let new_b3 = Digest32::blake3(gmut.as_bytes()).to_hex();
                    fs::write(&gp, &gmut).map_err(|e| e.to_string())?;
                    let rraw = fs::read_to_string(&rp).map_err(|e| e.to_string())?;
                    let old_line = rraw
                        .lines()
                        .find(|l| l.contains("FMT-CERT-1.golden.toml:"))
                        .ok_or_else(|| "missing FMT-CERT-1 digest line".to_owned())?
                        .to_owned();
                    let rmut = rraw.replace(
                        &old_line,
                        &format!("    \"FMT-CERT-1.golden.toml:{new_b3}\","),
                    );
                    let rmut = rewrite_registry_canonical_digest(&rmut)?;
                    fs::write(&rp, rmut).map_err(|e| e.to_string())
                })
        }
        "missing-migration" => {
            let rp = sb.join(FORMATS_REGISTRY_RELPATH);
            fs::read_to_string(&rp)
                .map_err(|e| e.to_string())
                .and_then(|rraw| {
                    let cut = rraw
                        .find("[[migration]]")
                        .ok_or_else(|| "missing [[migration]]".to_owned())?;
                    let rmut = rewrite_registry_canonical_digest(&rraw[..cut])?;
                    fs::write(&rp, rmut).map_err(|e| e.to_string())
                })
        }
        "serde-in-binary-crate" => {
            let cp = sb.join("crates/fdcare-ledger/Cargo.toml");
            fs::read_to_string(&cp)
                .map_err(|e| e.to_string())
                .and_then(|raw| {
                    fs::write(&cp, format!("{raw}\nserde = \"1.0\"\n")).map_err(|e| e.to_string())
                })
        }
        "sibling-persisted-type" => {
            let probe = sb.join("crates/fdcare-ledger/src/sibling_probe.rs");
            fs::write(&probe, "use asupersync::Cx;\n").map_err(|e| e.to_string())
        }
        other => {
            let _ = fs::remove_dir_all(&sb);
            return (
                2,
                String::new(),
                format!("unknown --defect-case '{other}'\n"),
            );
        }
    };

    if let Err(e) = apply_res {
        let _ = fs::remove_dir_all(&sb);
        return (5, String::new(), format!("defect mutation failed: {e}\n"));
    }

    let opts = FreezeFormatsOptions {
        strict_no_pending: false,
        run_fuzzers: false,
        fuzz_iterations: 0,
        log_path: None,
    };
    let res = check_frozen_formats(&sb, &opts);
    let _ = fs::remove_dir_all(&sb);

    match res {
        Ok(_) => (
            5,
            String::new(),
            format!("ERROR: defect case '{case}' unexpectedly passed freeze-formats --check\n"),
        ),
        Err(err) => {
            if json_mode {
                let line = format!(
                    "{{\"ok\":false,\"command\":\"freeze-formats\",\"defect_case\":\"{}\",\"format_id\":\"{}\",\"rule\":\"{}\",\"detail\":\"{}\"}}\n",
                    json_escape(case),
                    json_escape(&err.format_id),
                    json_escape(err.rule),
                    json_escape(&err.detail),
                );
                (err.exit_code, line, String::new())
            } else {
                (err.exit_code, String::new(), format!("{err}\n"))
            }
        }
    }
}

/// Execute `xtask freeze-formats [--check] [--strict-no-pending] [--json] [--no-fuzz] [--defect-case <case>] [--log-file <path>]`
/// or `xtask freeze-formats --emit-golden <FMT-ID>`.
pub fn execute_freeze_formats_subcommand(
    args: &[String],
    repo_root: &Path,
) -> (i32, String, String) {
    let mut json_mode = false;
    let mut strict_no_pending = false;
    let mut run_fuzzers = true;
    let mut log_path: Option<PathBuf> = None;
    let mut defect_case: Option<String> = None;
    let mut emit_golden: Option<String> = None;
    let mut print_golden = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => {}
            "--json" => json_mode = true,
            "--strict-no-pending" => strict_no_pending = true,
            "--no-fuzz" => run_fuzzers = false,
            "--defect-case" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        "missing value for --defect-case\n".to_owned(),
                    );
                };
                defect_case = Some(val.clone());
                i += 1;
            }
            "--emit-golden" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        "missing value for --emit-golden\n".to_owned(),
                    );
                };
                emit_golden = Some(val.clone());
                i += 1;
            }
            "--print" => print_golden = true,
            "--log-file" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        "missing value for --log-file\n".to_owned(),
                    );
                };
                let p = PathBuf::from(val);
                log_path = Some(if p.is_absolute() {
                    p
                } else {
                    repo_root.join(p)
                });
                i += 1;
            }
            "-h" | "--help" => {
                return (
                    0,
                    "Usage: xtask freeze-formats --check [--strict-no-pending] [--json] [--no-fuzz] [--defect-case <case>] [--log-file <path>]\n       xtask freeze-formats --emit-golden <FMT-ID> [--print]   (writes a missing golden, or prints it; never rewrites a filed one)\n".to_owned(),
                    String::new(),
                );
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!("unknown flag '{other}' for `xtask freeze-formats`\n"),
                );
            }
        }
        i += 1;
    }

    if let Some(format_id) = emit_golden {
        return emit_format_golden(repo_root, &format_id, print_golden);
    }
    if print_golden {
        return (2, String::new(), "--print needs --emit-golden <FMT-ID>\n".to_owned());
    }
    if let Some(case) = defect_case {
        return execute_negative_defect_case(repo_root, &case, json_mode);
    }

    let resolved_log = log_path.unwrap_or_else(|| repo_root.join(DEFAULT_FORMATS_LOG_RELPATH));
    let opts = FreezeFormatsOptions {
        strict_no_pending,
        run_fuzzers,
        fuzz_iterations: 200,
        log_path: Some(resolved_log.clone()),
    };

    match check_frozen_formats(repo_root, &opts) {
        Ok(report) => {
            if json_mode {
                (0, format!("{}\n", report.to_json()), String::new())
            } else {
                let msg = format!(
                    "ok: freeze-formats (total={}, frozen_binary={}, frozen_text={}, pending_m0={}, draft={}, fuzz_targets={}, fuzz_iters={}, manifest_digest={}, log={})\n",
                    report.total_formats,
                    report.frozen_binary_formats,
                    report.frozen_text_formats,
                    report.pending_m0_formats.len(),
                    report.draft_later_formats,
                    report.binary_fuzz_targets_verified,
                    report.binary_fuzz_iterations_total,
                    report.manifest_digest,
                    resolved_log.display()
                );
                (0, msg, String::new())
            }
        }
        Err(err) => {
            let stderr = format!("{err}\nlog_path={}\n", resolved_log.display());
            let stdout = if json_mode && err.rule == "formats.pending.strict_m0_exit" {
                format!("{{\"ok\":false,\"command\":\"freeze-formats\",\"rule\":\"{}\",\"detail\":\"{}\"}}\n",
                        err.rule, json_escape(&err.detail))
            } else {
                String::new()
            };
            (err.exit_code, stdout, stderr)
        }
    }
}

/// Execute `xtask formats [--json]`.
pub fn execute_formats_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let json_mode = args.iter().any(|a| a == "--json");
    if json_mode {
        let opts = FreezeFormatsOptions {
            strict_no_pending: false,
            run_fuzzers: false,
            fuzz_iterations: 0,
            log_path: None,
        };
        return match check_frozen_formats(repo_root, &opts) {
            Ok(rep) => (0, format!("{}\n", rep.to_json()), String::new()),
            Err(err) => (err.exit_code, String::new(), format!("{err}\n")),
        };
    }
    match render_formats_table(repo_root) {
        Ok(table) => (0, table, String::new()),
        Err(err) => (err.exit_code, String::new(), format!("{err}\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("xtask parent is repo root")
            .to_path_buf()
    }

    fn make_temp_sandbox(label: &str) -> PathBuf {
        let base = std::env::var("BUILD_SSD")
            .map(PathBuf::from)
            .unwrap_or_else(|_| repo_root().join("target").join("tmp-formats-tests"));
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("bd034-{label}-{}-{seq}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create sandbox dir");
        dir
    }

    fn copy_tree(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).expect("mkdir dst");
        for entry in fs::read_dir(src).expect("read_dir src") {
            let entry = entry.expect("dir entry");
            let from = entry.path();
            let to = dst.join(entry.file_name());
            if from.is_dir() {
                copy_tree(&from, &to);
            } else {
                fs::copy(&from, &to).expect("copy file");
            }
        }
    }

    /// Build a minimal isolated repo copy containing every file `check_frozen_formats` inspects.
    fn clone_repo_for_format_check(label: &str) -> PathBuf {
        let root = repo_root();
        let sb = make_temp_sandbox(label);
        fs::copy(
            root.join("franken-stack.lock"),
            sb.join("franken-stack.lock"),
        )
        .expect("copy franken-stack.lock");
        copy_tree(&root.join("registries"), &sb.join("registries"));
        copy_tree(
            &root.join("goldens").join("formats"),
            &sb.join("goldens").join("formats"),
        );
        // Live payloads behind the frozen FMT-VINTAGE-1/FMT-CROSS-1 rows.
        copy_tree(
            &root.join("data/snapshots/week1"),
            &sb.join("data/snapshots/week1"),
        );
        // Live payload behind the frozen FMT-EVIDBUNDLE-1 row.
        let bundle = sb.join(crate::evidence::BUNDLE_PATH);
        fs::create_dir_all(bundle.parent().expect("bundle dir")).expect("mkdir evidence");
        fs::copy(root.join(crate::evidence::BUNDLE_PATH), &bundle).expect("copy evidence bundle");
        copy_tree(
            &root.join("crates/fdcare-cli/tests/goldens/envelopes"),
            &sb.join("crates/fdcare-cli/tests/goldens/envelopes"),
        );
        for &c in BINARY_FORMAT_CRATES {
            let dst_crate = sb.join("crates").join(c);
            fs::create_dir_all(dst_crate.join("src")).expect("mkdir crate src");
            fs::copy(
                root.join("crates").join(c).join("Cargo.toml"),
                dst_crate.join("Cargo.toml"),
            )
            .expect("copy Cargo.toml");
            if PERSISTED_FORMAT_CRATES.contains(&c) {
                copy_tree(
                    &root.join("crates").join(c).join("src"),
                    &dst_crate.join("src"),
                );
            }
        }
        sb
    }

    fn recompute_registry_digest(raw: &str) -> String {
        let doc = parse_toml(raw).expect("parse mutated formats.toml");
        let new_digest = canonical_digest(&doc).to_hex();
        let mut out = String::new();
        let mut replaced = false;
        for line in raw.lines() {
            if !replaced && line.trim_start().starts_with("digest = ") {
                out.push_str(&format!("digest = \"{new_digest}\"\n"));
                replaced = true;
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
        assert!(replaced, "formats.toml must contain [meta] digest line");
        out
    }

    #[test]
    fn unit_xtask_formats_repo_passes_full_check_and_lists_pending_m0_beads() {
        let root = repo_root();
        let opts = FreezeFormatsOptions {
            strict_no_pending: false,
            run_fuzzers: true,
            fuzz_iterations: 100,
            log_path: None,
        };
        let report = check_frozen_formats(&root, &opts)
            .expect("live repository must pass xtask freeze-formats --check");
        assert_eq!(report.total_formats, APPENDIX_K_FORMAT_IDS.len());
        let (_, expected) = inventory::declared(include_str!("../../registries/formats.toml")).unwrap();
        assert_eq!(report.frozen_binary_formats, expected.binary);
        assert_eq!(report.frozen_text_formats, expected.text);
        assert_eq!(report.binary_fuzz_targets_verified, expected.binary);
        assert_eq!(report.binary_fuzz_iterations_total, expected.binary * 100);
        assert_eq!(report.pending_m0_formats, expected.pending);
        assert_eq!(report.draft_later_formats, 32);
        assert!(report.scalar_fixtures_verified);
        assert_eq!(report.serde_free_binary_crates, BINARY_FORMAT_CRATES.len());
        assert_eq!(
            report.sibling_type_free_crates,
            PERSISTED_FORMAT_CRATES.len()
        );
        for (id, bead) in &report.pending_m0_formats {
            assert!(
                bead.starts_with("BD-"),
                "pending format {id} must cite its owning BD-nnn bead, got '{bead}'"
            );
        }

        // Strict M0 exit mode (--strict-no-pending for BD-064) fails while any M0 format is pending.
        let strict_opts = FreezeFormatsOptions {
            strict_no_pending: true,
            run_fuzzers: false,
            fuzz_iterations: 0,
            log_path: None,
        };
        match expected.strict() {
            Ok(()) => {
                let skipped = check_frozen_formats(&root, &strict_opts).unwrap_err();
                assert_eq!(skipped.rule, "formats.fuzz.coverage");
                let complete = check_frozen_formats(&root, &FreezeFormatsOptions {
                    strict_no_pending: true,
                    ..opts
                }).unwrap();
                assert_eq!((complete.frozen_binary_formats, complete.frozen_text_formats), (14, 17));
                assert_eq!(complete.binary_fuzz_targets_verified, 14);
                assert_eq!(complete.binary_fuzz_iterations_total, 1400);
            }
            Err(wanted) => {
                let strict_err = check_frozen_formats(&root, &strict_opts).unwrap_err();
                assert_eq!(strict_err.rule, "formats.pending.strict_m0_exit");
                assert_eq!(strict_err.detail, wanted.detail);
                for excluded in ["BD-223", "BD-225", "BD-009"] {
                    assert!(!strict_err.detail.contains(excluded));
                }
            }
        }
    }

    #[test]
    fn unit_xtask_formats_byte_flip_in_frozen_golden_fails_naming_format() {
        let sb = clone_repo_for_format_check("byte-flip");
        let path = sb.join("goldens/formats/FMT-CAS-1.golden.toml");
        let raw = fs::read_to_string(&path).expect("read FMT-CAS-1 golden");
        // Flip one hex nibble inside the first vector's hex payload.
        let needle = "hex = \"46444353";
        assert!(raw.contains(needle));
        let mutated = raw.replacen(needle, "hex = \"46444352", 1);
        fs::write(&path, mutated).expect("write mutated golden");

        let opts = FreezeFormatsOptions {
            run_fuzzers: false,
            ..Default::default()
        };
        let err = check_frozen_formats(&sb, &opts)
            .expect_err("byte flip in frozen golden must fail check");
        assert_eq!(err.format_id, "FMT-CAS-1");
        assert!(
            err.to_string().contains("FMT-CAS-1"),
            "error must name FMT-CAS-1: {err}"
        );
        let _ = fs::remove_dir_all(&sb);
    }

    #[test]
    fn unit_xtask_formats_unversioned_schema_change_fails_naming_format() {
        let sb = clone_repo_for_format_check("schema-drift");
        let gpath = sb.join("goldens/formats/FMT-CERT-1.golden.toml");
        let graw = fs::read_to_string(&gpath).expect("read FMT-CERT-1 golden");
        let mutated_golden = graw.replace(
            "schema_signature = \"",
            "schema_signature = \"extra_unversioned_field:u64|",
        );
        fs::write(&gpath, &mutated_golden).expect("write mutated golden");

        // Even if someone updates the file digest in formats.toml without bumping version, the live
        // encoder schema_digest check catches the unversioned schema drift!
        let new_file_b3 = Digest32::blake3(mutated_golden.as_bytes()).to_hex();
        let rpath = sb.join(FORMATS_REGISTRY_RELPATH);
        let rraw = fs::read_to_string(&rpath).expect("read formats.toml");
        let old_line = rraw
            .lines()
            .find(|l| l.contains("FMT-CERT-1.golden.toml:"))
            .expect("find FMT-CERT-1 digest line")
            .to_owned();
        let rmut = rraw.replace(
            &old_line,
            &format!("    \"FMT-CERT-1.golden.toml:{new_file_b3}\","),
        );
        let rmut = recompute_registry_digest(&rmut);
        fs::write(&rpath, rmut).expect("write formats.toml");

        let opts = FreezeFormatsOptions {
            run_fuzzers: false,
            ..Default::default()
        };
        let err = check_frozen_formats(&sb, &opts)
            .expect_err("unversioned schema field change must fail check");
        assert_eq!(err.format_id, "FMT-CERT-1");
        let _ = fs::remove_dir_all(&sb);
    }

    #[test]
    fn unit_xtask_formats_version_n_plus_1_without_migration_fails() {
        let sb = clone_repo_for_format_check("missing-migration");
        let rpath = sb.join(FORMATS_REGISTRY_RELPATH);
        let rraw = fs::read_to_string(&rpath).expect("read formats.toml");
        // Strip the FMT-LEDGER-1 [[migration]] block (FMT-LEDGER-1 is v2 -> requires v1->v2 migration).
        let cut = rraw
            .find("[[migration]]")
            .expect("formats.toml must include [[migration]] for FMT-LEDGER-1 v2");
        let stripped = recompute_registry_digest(&rraw[..cut]);
        fs::write(&rpath, stripped).expect("write formats.toml without migration");

        let opts = FreezeFormatsOptions {
            run_fuzzers: false,
            ..Default::default()
        };
        let err = check_frozen_formats(&sb, &opts)
            .expect_err("N+1 version without [[migration]] must fail");
        assert_eq!(err.format_id, "FMT-LEDGER-1");
        assert_eq!(err.rule, "formats.migration.missing");
        let _ = fs::remove_dir_all(&sb);
    }

    #[test]
    fn unit_xtask_formats_serde_in_binary_crate_fails_dependency_lint() {
        let sb = clone_repo_for_format_check("serde-lint");
        let cpath = sb.join("crates/fdcare-ledger/Cargo.toml");
        let raw = fs::read_to_string(&cpath).expect("read fdcare-ledger Cargo.toml");
        let mutated = format!("{raw}\nserde = \"1.0\"\n");
        fs::write(&cpath, mutated).expect("write mutated Cargo.toml");

        let err = check_serde_absent_from_binary_crates(&sb)
            .expect_err("serde in binary-format crate must fail lint");
        assert_eq!(err.format_id, "fdcare-ledger");
        assert_eq!(err.rule, "formats.deps.serde_forbidden");
        let _ = fs::remove_dir_all(&sb);
    }

    #[test]
    fn unit_xtask_formats_sibling_persisted_types_fail_dependency_lint() {
        for (label, snippet) in [
            ("asupersync", "use asupersync::Cx;\n"),
            ("frankensim", "use frankensim::Event;\n"),
            ("fsqlite", "use fsqlite::Row;\n"),
            ("fa", "use franken_accounting::JournalEntry;\n"),
        ] {
            let sb = clone_repo_for_format_check(&format!("sibling-{label}"));
            let probe = sb.join("crates/fdcare-ledger/src/sibling_probe.rs");
            fs::write(&probe, snippet).expect("write sibling probe");

            let err = check_no_sibling_persisted_types(&sb)
                .expect_err("sibling persisted type import must fail lint");
            assert_eq!(err.format_id, "fdcare-ledger");
            assert_eq!(err.rule, "formats.sibling.persisted_type");
            let _ = fs::remove_dir_all(&sb);
        }
    }

    #[test]
    fn unit_xtask_formats_binary_decoders_and_fuzz_targets_exact_list_equality() {
        let root = repo_root();
        let raw = fs::read_to_string(root.join(FORMATS_REGISTRY_RELPATH))
            .expect("read registries/formats.toml");
        let (_digest, rows, _migs) = parse_format_registry(&raw).expect("parse formats.toml");
        let reg_pairs: BTreeSet<(String, String)> = rows
            .iter()
            .filter(|r| r.freeze_status == "frozen" && r.codec == "binary-le-handwritten")
            .map(|r| (r.id.clone(), r.fuzz_target.clone()))
            .collect();
        let live_pairs: BTreeSet<(String, String)> = FROZEN_M0_BINARY_FORMATS
            .iter()
            .map(|&(id, target)| (id.to_owned(), target.to_owned()))
            .collect();
        assert_eq!(reg_pairs, live_pairs);
        assert_eq!(reg_pairs.len(), inventory::declared(&raw).unwrap().1.binary);
    }

    #[test]
    fn unit_xtask_formats_terms_and_lineage_goldens_equal_their_generators() {
        let root = repo_root();
        let filed = fs::read_to_string(root.join(FMT_TERMS_1_GOLDEN_RELPATH))
            .expect("FMT-TERMS-1 golden");
        assert_eq!(
            filed,
            fmt_terms_1_golden_toml().expect("generate"),
            "regenerate with `cargo run -p xtask -- freeze-formats --emit-golden FMT-TERMS-1`"
        );
        let lineage = fs::read_to_string(root.join("goldens/formats/FMT-LINEAGE-1.golden.toml"))
            .expect("FMT-LINEAGE-1 golden");
        assert_eq!(lineage, render_format_golden("FMT-LINEAGE-1").expect("render"));
        assert!(lineage.contains("n_minus_1_version = \"none-initial-freeze\""));
        let closure = fs::read_to_string(root.join(FMT_CLOSURE_1_GOLDEN_RELPATH))
            .expect("FMT-CLOSURE-1 golden");
        assert_eq!(
            closure,
            fmt_closure_1_golden_toml().expect("generate closure"),
            "regenerate with `cargo run -p xtask -- freeze-formats --emit-golden FMT-CLOSURE-1`"
        );
        for id in assetbase::FORMATS
            .into_iter()
            .chain([issuer_mirror::FORMAT, trust_base::FORMAT])
        {
            let filed = fs::read_to_string(root.join(format!("goldens/formats/{id}.golden.toml")))
                .expect("filed golden");
            assert_eq!(filed, render_format_golden(id).expect("render"), "{id}");
        }
    }

    #[test]
    fn unit_xtask_formats_no_older_version_needs_a_version_0_refusal() {
        let raw = fs::read_to_string(repo_root().join(FORMATS_REGISTRY_RELPATH)).expect("registry");
        let (_, rows, _) = parse_format_registry(&raw).expect("parse formats.toml");
        for id in assetbase::FORMATS
            .into_iter()
            .chain([issuer_mirror::FORMAT, trust_base::FORMAT])
        {
            let mut row = rows.iter().find(|r| r.id == id).expect("row").clone();
            let golden = render_format_golden(id).expect("render");
            assert!(verify_text_golden_file(&row, &golden).is_ok(), "{id}");
            // Hiding the version-0 case, or claiming an older version, must both fail.
            let hidden = golden.replacen("name = \"malformed_version_0\"", "name = \"other\"", 1);
            assert_eq!(
                verify_text_golden_file(&row, &hidden).unwrap_err().rule,
                "formats.text.coverage"
            );
            let claims = golden.replacen(N_MINUS_1_NONE_TOKEN, "0", 1);
            assert_eq!(
                verify_text_golden_file(&row, &claims).unwrap_err().rule,
                "formats.text.n_minus_1"
            );
            // Nor will another malformed payload do under the version-0 name.
            let renamed = hidden
                .split_inclusive("[[vector]]\n")
                .map(|vector| {
                    if vector.contains("kind = \"malformed\"") && !vector.contains("name = \"other\"") {
                        let name = vector.lines().find(|l| l.starts_with("name = ")).expect("name");
                        vector.replacen(name, "name = \"malformed_version_0\"", 1)
                    } else {
                        vector.to_owned()
                    }
                })
                .collect::<String>();
            assert!(renamed.contains("name = \"malformed_version_0\""));
            assert_eq!(
                verify_text_golden_file(&row, &renamed).unwrap_err().rule,
                "formats.text.coverage"
            );
            row.n_minus_1_version = "0".to_owned();
            assert_eq!(
                verify_text_golden_file(&row, &golden).unwrap_err().rule,
                "formats.text.coverage"
            );
        }
        // A format with an older version cannot claim to have none.
        let mut terms = rows.iter().find(|r| r.id == "FMT-TERMS-1").expect("row").clone();
        let golden = fmt_terms_1_golden_toml().expect("render");
        assert!(verify_text_golden_file(&terms, &golden).is_ok());
        terms.n_minus_1_version = N_MINUS_1_NONE_TOKEN.to_owned();
        assert_eq!(
            verify_text_golden_file(&terms, &golden).unwrap_err().rule,
            "formats.text.n_minus_1"
        );
    }

    #[test]
    fn unit_xtask_formats_closure_validator_reads_n_and_gated_n_minus_1() {
        let (minimal, typical, boundary) = fmt_closure_1_golden_receipts().expect("receipts");
        for rec in [&minimal, &typical, &boundary] {
            let text = rec.to_canonical_toml();
            assert_eq!(validate_text_format_payload("FMT-CLOSURE-1", &text, false), Ok(false));
            assert_eq!(ClosureReceipt::decode_canonical(&text).as_ref(), Ok(rec));
        }
        let v0 = minimal.to_v0_toml_for_compat_test();
        assert_eq!(validate_text_format_payload("FMT-CLOSURE-1", &v0, true), Ok(true));
        assert!(validate_text_format_payload("FMT-CLOSURE-1", &v0, false).is_err());
        let vectors = fmt_closure_1_golden_vectors().expect("vectors");
        let mut malformed = 0usize;
        for (name, _kind, expect_ok, payload, _note) in &vectors {
            let res = validate_text_format_payload("FMT-CLOSURE-1", payload, true);
            assert_eq!(res.is_ok(), *expect_ok, "{name}: {res:?}");
            malformed += usize::from(!expect_ok);
        }
        assert_eq!(malformed, 10);
    }

    #[test]
    fn unit_xtask_formats_terms_validator_reads_n_and_gated_n_minus_1() {
        let (minimal, typical, boundary) = fmt_terms_1_golden_documents().expect("documents");
        for doc in [&minimal, &typical, &boundary] {
            let text = doc.to_canonical_toml();
            assert_eq!(validate_text_format_payload("FMT-TERMS-1", &text, false), Ok(false));
            assert_eq!(TermsDocument::decode_canonical(&text).as_ref(), Ok(doc));
        }
        let v0 = minimal.to_v0_toml_for_compat_test();
        assert_eq!(validate_text_format_payload("FMT-TERMS-1", &v0, true), Ok(true));
        assert!(validate_text_format_payload("FMT-TERMS-1", &v0, false).is_err());
        let vectors = fmt_terms_1_golden_vectors().expect("vectors");
        let mut malformed = 0usize;
        for (name, _kind, expect_ok, payload, _note) in &vectors {
            let res = validate_text_format_payload("FMT-TERMS-1", payload, true);
            assert_eq!(res.is_ok(), *expect_ok, "{name}: {res:?}");
            malformed += usize::from(!expect_ok);
        }
        assert_eq!(malformed, 10);
    }

    #[test]
    fn unit_xtask_formats_emit_golden_writes_absent_and_never_rewrites() {
        let sb = make_temp_sandbox("emit-golden");
        let args = |id: &str| vec!["--emit-golden".to_owned(), id.to_owned()];
        for id in [
            "FMT-TERMS-1",
            "FMT-LINEAGE-1",
            "FMT-CLOSURE-1",
            "FMT-ASSETBASE-CORE-1",
            "FMT-ASSETBASE-ODBL-1",
            "FMT-ISSUER-MIRROR-1",
            "FMT-ATLAS-2",
            "FMT-TRUSTBASE-1",
        ] {
            let path = sb.join(format!("goldens/formats/{id}.golden.toml"));
            let mut print = args(id);
            print.push("--print".to_owned());
            let (code, printed, err) = execute_freeze_formats_subcommand(&print, &sb);
            assert_eq!(code, 0, "{err}");
            let digest = Digest32::blake3(printed.as_bytes()).to_hex();
            let expected = format!("freeze-formats: printed goldens/formats/{id}.golden.toml (blake3={digest},");
            assert!(err.starts_with(&expected), "{err}");
            assert!(!path.exists(), "--print must not write {id}");
            let (code, out, err) = execute_freeze_formats_subcommand(&args(id), &sb);
            assert_eq!(code, 0, "{err}");
            let wrote = format!("freeze-formats: wrote goldens/formats/{id}.golden.toml (blake3=");
            assert!(out.starts_with(&wrote), "{out}");
            let written = fs::read_to_string(&path).expect("written golden");
            assert_eq!(written, printed);
            assert_eq!(written, render_format_golden(id).expect("render"));
            let (code, out, _) = execute_freeze_formats_subcommand(&args(id), &sb);
            assert_eq!(code, 0);
            assert!(out.starts_with("freeze-formats: unchanged "), "{out}");
            let tampered = written.replacen("hex = \"", "hex = \"00", 1);
            fs::write(&path, &tampered).expect("tamper");
            let (code, _, err) = execute_freeze_formats_subcommand(&args(id), &sb);
            assert_eq!(code, 8);
            assert!(err.starts_with("formats.golden.emit_refused:"), "{err}");
            assert_eq!(fs::read_to_string(&path).expect("kept"), tampered);
        }
        let (code, _, err) = execute_freeze_formats_subcommand(&args("FMT-ATLAS-3"), &sb);
        assert_eq!(code, 2);
        assert!(err.contains("no golden generator for 'FMT-ATLAS-3'"), "{err}");
        let (code, _, err) = execute_freeze_formats_subcommand(&["--emit-golden".to_owned()], &sb);
        assert_eq!((code, err.as_str()), (2, "missing value for --emit-golden\n"));
        let (code, _, err) = execute_freeze_formats_subcommand(&["--print".to_owned()], &sb);
        assert_eq!((code, err.as_str()), (2, "--print needs --emit-golden <FMT-ID>\n"));
    }

    #[test]
    fn unit_xtask_formats_scalar_fixtures_pass() {
        verify_bd034_scalar_fixtures().expect("all BD-034 FMT-SCALAR-1 fixtures must pass");
    }

    #[test]
    fn unit_xtask_formats_non_h1_row_status_fails_check() {
        let sb = clone_repo_for_format_check("bad-h1-status");
        let rpath = sb.join(FORMATS_REGISTRY_RELPATH);
        let rraw = fs::read_to_string(&rpath).expect("read formats.toml");
        let state = if rraw.contains("freeze_status = \"pending\"") { "pending" } else { "draft" };
        let mutated = rraw.replacen(
            &format!("freeze_status = \"{state}\"\nstatus = \"proposed\""),
            &format!("freeze_status = \"{state}\"\nstatus = \"pending\""),
            1,
        );
        assert_ne!(mutated, rraw, "must mutate one proposed row status");
        let recomputed = recompute_registry_digest(&mutated);
        fs::write(&rpath, recomputed).expect("write mutated formats.toml");

        let opts = FreezeFormatsOptions {
            run_fuzzers: false,
            ..Default::default()
        };
        let err = check_frozen_formats(&sb, &opts)
            .expect_err("non-H.1 status = \"pending\" must fail freeze-formats check");
        assert_eq!(err.rule, "formats.registry.h1_status");
        let _ = fs::remove_dir_all(&sb);
    }
}
