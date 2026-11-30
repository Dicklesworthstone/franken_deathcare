//! Definitional physical constants only (`ADR-UNIT-02`, `OPEN-UNIT-1`; BD-030).
//!
//! # Exact definitional constants (nothing else is a constant)
//!
//! - `1 ft = 381 / 1250 m` (exact; NIST SP 811 App. B.8 & B.6; 1959 International Yard and Pound Agreement)
//! - `1 lb (avoirdupois) = 45_359_237 / 100_000_000 kg` (exact; NIST SP 811 App. B.8 Footnote 22)
//! - `degC = (degF - 32) * 5 / 9` (exact; NIST SP 811 App. B.8; derived `40 degF = 40/9 degC`, `48 degF = 80/9 degC`)
//! - `K = degC + 5463 / 20` (exact; NIST SP 811 App. B.8)
//!
//! # Layer law & invariants
//!
//! - Std-only, zero Cargo dependencies, `#![forbid(unsafe_code)]`, stable `1.100` compatible.
//! - Zero `f64` literals for any definitional constant appear in Rust code; enforced by
//!   [`scan_rust_source_for_constant_float_literals`].
//! - **`OPEN-UNIT-1` fail-closed default:** Any constant whose primary source in
//!   `registries/constants.toml` is `Unread`, missing its source citation, or missing/invalid in
//!   its source digest defaults to **no conversion** (`FDCARE-REF-104 UnregisteredConversion`).
//! - Any non-definitional conversion arrives only via a registered [`super::ConversionCard`]
//!   inside its validity box (`104`).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use super::{ExactQty, ExactRational, UnitRef, UnitRefusal};
use crate::ids::Digest32;
use crate::money::{Rounding, RoundingAudit};
use crate::registry::{TomlDocument, TomlValue, canonical_digest, load_meta, parse_toml};

/// Embedded curated definitional-constants registry (`registries/constants.toml`).
pub const PINNED_CONSTANTS_TOML: &str = include_str!("../../../registries/constants.toml");

/// Required definitional constant row IDs (`ADR-UNIT-02`; nothing else is a constant).
pub const REQUIRED_CONSTANT_IDS: &[&str] = &[
    "CONST-FT-TO-M",
    "CONST-LB-TO-KG",
    "CONST-DEG-F-TO-C",
    "CONST-DEG-C-TO-K",
];

// ============================================================================
// Exact Rational Constants (zero float literals)
// ============================================================================

/// Exact meters per international foot (`381 / 1250`).
#[must_use]
pub const fn meters_per_foot() -> ExactRational {
    ExactRational {
        num: 381,
        den: 1250,
    }
}

/// Exact international feet per meter (`1250 / 381`).
#[must_use]
pub const fn feet_per_meter() -> ExactRational {
    ExactRational {
        num: 1250,
        den: 381,
    }
}

/// Exact kilograms per avoirdupois pound (`45_359_237 / 100_000_000`).
#[must_use]
pub const fn kg_per_pound() -> ExactRational {
    ExactRational {
        num: 45_359_237,
        den: 100_000_000,
    }
}

/// Exact avoirdupois pounds per kilogram (`100_000_000 / 45_359_237`).
#[must_use]
pub const fn pounds_per_kg() -> ExactRational {
    ExactRational {
        num: 100_000_000,
        den: 45_359_237,
    }
}

/// Exact Celsius-to-Kelvin offset (`5463 / 20`).
#[must_use]
pub const fn kelvin_offset_c() -> ExactRational {
    ExactRational { num: 5463, den: 20 }
}

/// Derived exact legal refrigeration bound: `40 degF = 40 / 9 degC` (`FL §497.386`, §8.4).
#[must_use]
pub const fn derived_40f_in_celsius() -> ExactRational {
    ExactRational { num: 40, den: 9 }
}

/// Derived exact legal refrigeration bound: `48 degF = 80 / 9 degC` (`WA WAC 246-500`, §8.4).
#[must_use]
pub const fn derived_48f_in_celsius() -> ExactRational {
    ExactRational { num: 80, den: 9 }
}

/// Exact `degF -> degC` conversion: `(f - 32) * 5 / 9`.
pub fn fahrenheit_to_celsius_exact(f: ExactRational) -> Result<ExactRational, UnitRefusal> {
    let shifted = f.checked_sub(ExactRational::from_int(32))?;
    shifted.checked_mul(ExactRational::new(5, 9)?)
}

/// Exact `degC -> degF` conversion: `c * 9 / 5 + 32`.
pub fn celsius_to_fahrenheit_exact(c: ExactRational) -> Result<ExactRational, UnitRefusal> {
    let scaled = c.checked_mul(ExactRational::new(9, 5)?)?;
    scaled.checked_add(ExactRational::from_int(32))
}

/// Exact `degC -> K` conversion: `c + 5463 / 20`.
pub fn celsius_to_kelvin_exact(c: ExactRational) -> Result<ExactRational, UnitRefusal> {
    c.checked_add(kelvin_offset_c())
}

/// Exact `K -> degC` conversion: `k - 5463 / 20`.
pub fn kelvin_to_celsius_exact(k: ExactRational) -> Result<ExactRational, UnitRefusal> {
    k.checked_sub(kelvin_offset_c())
}

// ============================================================================
// Registry-Backed Constants & OPEN-UNIT-1 Gate (`registries/constants.toml`)
// ============================================================================

/// Read status of a constant's primary standards document (`OPEN-UNIT-1`).
///
/// Any constant whose source could not be read remains [`ConstantReadStatus::Unread`],
/// for which the fail-closed default is **no conversion** (`FDCARE-REF-104`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ConstantReadStatus {
    /// Primary standards document read verbatim, archived in CAS, and digest-verified.
    Read,
    /// Primary standards document unread; conversion refuses `FDCARE-REF-104`.
    Unread,
}

impl ConstantReadStatus {
    /// Parse canonical string representation (`"Read"` or `"Unread"`).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "Read" => Some(Self::Read),
            "Unread" => Some(Self::Unread),
            _ => None,
        }
    }

    /// Canonical string label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::Unread => "Unread",
        }
    }
}

/// Exact rational law for a definitional constant (`y = (x + offset_before) * factor + offset_after`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConstantLaw {
    /// Multiplicative definitional factor (`y = x * factor`).
    Linear { factor: ExactRational },
    /// Exact affine definitional relation (`y = (x + offset_before) * factor + offset_after`).
    Affine {
        offset_before: ExactRational,
        factor: ExactRational,
        offset_after: ExactRational,
    },
}

impl ConstantLaw {
    /// Apply the forward law (`from_unit -> to_unit`) using exact integer rationals.
    pub fn apply_forward(self, x: ExactRational) -> Result<ExactRational, UnitRefusal> {
        match self {
            Self::Linear { factor } => x.checked_mul(factor),
            Self::Affine {
                offset_before,
                factor,
                offset_after,
            } => x
                .checked_add(offset_before)?
                .checked_mul(factor)?
                .checked_add(offset_after),
        }
    }

    /// Apply the exact inverse law (`to_unit -> from_unit`) using exact integer rationals.
    pub fn apply_inverse(self, y: ExactRational) -> Result<ExactRational, UnitRefusal> {
        match self {
            Self::Linear { factor } => y.checked_div(factor),
            Self::Affine {
                offset_before,
                factor,
                offset_after,
            } => y
                .checked_sub(offset_after)?
                .checked_div(factor)?
                .checked_sub(offset_before),
        }
    }

    /// Multiplicative scale factor of this law.
    #[must_use]
    pub const fn factor(self) -> ExactRational {
        match self {
            Self::Linear { factor } | Self::Affine { factor, .. } => factor,
        }
    }
}

/// Single curated row in `registries/constants.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ConstantRow {
    pub id: String,
    pub read_status: ConstantReadStatus,
    pub from_unit: String,
    pub to_unit: String,
    pub law: ConstantLaw,
    pub exact_formula: String,
    pub standard_id: String,
    pub source: String,
    pub source_cas_path: String,
    pub source_digest_hex: String,
    pub source_digest: Option<Digest32>,
    pub supporting_cas_paths: Vec<String>,
    pub as_of: String,
    pub anchors: Vec<String>,
}

impl ConstantRow {
    /// Return `true` iff this constant row is `Read` and carries a non-empty `source`,
    /// valid 64-hex `source_digest`, and valid ISO `as_of` date (`OPEN-UNIT-1`).
    #[must_use]
    pub fn is_admitted_for_conversion(&self) -> bool {
        self.read_status == ConstantReadStatus::Read
            && !self.source.trim().is_empty()
            && self.source_digest.is_some()
            && is_iso_date(&self.as_of)
    }
}

/// Machine-readable finding returned by [`ConstantsRegistry::validate_m0`] and
/// [`ConstantsRegistry::validate_sources_on_disk`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ConstantsAuditFinding {
    pub row_id: String,
    pub rule: &'static str,
    pub refusal_code: u16,
    pub detail: String,
}

/// Parsed `registries/constants.toml` registry with canonical BLAKE3 digest and exact laws.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ConstantsRegistry {
    pub meta_digest: Option<Digest32>,
    pub computed_digest: Digest32,
    pub rows: Vec<ConstantRow>,
}

impl ConstantsRegistry {
    /// Parse a `registries/constants.toml` document.
    ///
    /// Rejects any TOML float literal anywhere in the document (`FDCARE-REF-104`),
    /// enforcing that definitional constants are stored strictly as exact rational integers.
    pub fn from_toml_str(raw: &str) -> Result<Self, UnitRefusal> {
        let doc = parse_toml(raw).map_err(|e| UnitRefusal::UnregisteredConversion {
            from_unit: "constants.toml".to_string(),
            to_unit: "ExactRational".to_string(),
            reason: format!("TOML parse error: {e}"),
        })?;

        if let Some(float_path) = find_first_float_in_doc(&doc) {
            return Err(UnitRefusal::UnregisteredConversion {
                from_unit: "constants.toml".to_string(),
                to_unit: "ExactRational".to_string(),
                reason: format!(
                    "float literal forbidden in constants registry at '{float_path}' (ADR-UNIT-02)"
                ),
            });
        }

        let computed_digest = canonical_digest(&doc);
        let meta_digest = load_meta(&doc).ok().and_then(|m| m.digest);

        let arr = doc
            .get("constant")
            .and_then(TomlValue::as_array)
            .ok_or_else(|| UnitRefusal::UnregisteredConversion {
                from_unit: "constants.toml".to_string(),
                to_unit: "ExactRational".to_string(),
                reason: "missing [[constant]] array".to_string(),
            })?;

        let mut rows = Vec::with_capacity(arr.len());
        for (idx, item) in arr.iter().enumerate() {
            let tbl = item
                .as_table()
                .ok_or_else(|| UnitRefusal::UnregisteredConversion {
                    from_unit: "constants.toml".to_string(),
                    to_unit: "ExactRational".to_string(),
                    reason: format!("constant[{idx}] is not a table"),
                })?;

            let id = tbl
                .get("id")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .trim()
                .to_string();

            let read_raw = tbl
                .get("read_status")
                .and_then(TomlValue::as_str)
                .unwrap_or("Unread");
            let read_status = ConstantReadStatus::parse(read_raw).ok_or_else(|| {
                UnitRefusal::UnregisteredConversion {
                    from_unit: id.clone(),
                    to_unit: "ConstantReadStatus".to_string(),
                    reason: format!("invalid read_status '{read_raw}'"),
                }
            })?;

            let from_unit = tbl
                .get("from_unit")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let to_unit = tbl
                .get("to_unit")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .trim()
                .to_string();

            let num = tbl.get("num").and_then(TomlValue::as_i128).ok_or_else(|| {
                UnitRefusal::UnregisteredConversion {
                    from_unit: id.clone(),
                    to_unit: "ExactRational".to_string(),
                    reason: "missing integer `num`".to_string(),
                }
            })?;
            let den = tbl.get("den").and_then(TomlValue::as_i128).ok_or_else(|| {
                UnitRefusal::UnregisteredConversion {
                    from_unit: id.clone(),
                    to_unit: "ExactRational".to_string(),
                    reason: "missing integer `den`".to_string(),
                }
            })?;
            if den <= 0 {
                return Err(UnitRefusal::UnregisteredConversion {
                    from_unit: id,
                    to_unit: "ExactRational".to_string(),
                    reason: format!("denominator must be positive, got {den}"),
                });
            }
            let factor = ExactRational::new(num, den)?;

            let kind = tbl
                .get("kind")
                .and_then(TomlValue::as_str)
                .unwrap_or("Linear");
            let law = match kind {
                "Linear" => ConstantLaw::Linear { factor },
                "Affine" => {
                    let ob_num = tbl
                        .get("offset_before_num")
                        .and_then(TomlValue::as_i128)
                        .unwrap_or(0);
                    let ob_den = tbl
                        .get("offset_before_den")
                        .and_then(TomlValue::as_i128)
                        .unwrap_or(1);
                    let oa_num = tbl
                        .get("offset_after_num")
                        .and_then(TomlValue::as_i128)
                        .unwrap_or(0);
                    let oa_den = tbl
                        .get("offset_after_den")
                        .and_then(TomlValue::as_i128)
                        .unwrap_or(1);
                    ConstantLaw::Affine {
                        offset_before: ExactRational::new(ob_num, ob_den)?,
                        factor,
                        offset_after: ExactRational::new(oa_num, oa_den)?,
                    }
                }
                other => {
                    return Err(UnitRefusal::UnregisteredConversion {
                        from_unit: id,
                        to_unit: "ConstantLaw".to_string(),
                        reason: format!("unknown constant kind '{other}'"),
                    });
                }
            };

            let exact_formula = tbl
                .get("exact_formula")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_string();
            let standard_id = tbl
                .get("standard_id")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .to_string();
            let source = tbl
                .get("source")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let source_cas_path = tbl
                .get("source_cas_path")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let source_digest_hex = tbl
                .get("source_digest")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let source_digest = Digest32::from_hex(&source_digest_hex).ok();
            let supporting_cas_paths = tbl
                .get("supporting_cas_paths")
                .and_then(TomlValue::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(TomlValue::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let as_of = tbl
                .get("as_of")
                .and_then(TomlValue::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let anchors = tbl
                .get("anchors")
                .and_then(TomlValue::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(TomlValue::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();

            rows.push(ConstantRow {
                id,
                read_status,
                from_unit,
                to_unit,
                law,
                exact_formula,
                standard_id,
                source,
                source_cas_path,
                source_digest_hex,
                source_digest,
                supporting_cas_paths,
                as_of,
                anchors,
            });
        }

        Ok(Self {
            meta_digest,
            computed_digest,
            rows,
        })
    }

    /// Look up a constant row by its canonical ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&ConstantRow> {
        self.rows.iter().find(|r| r.id == id)
    }

    /// Validate all M0 `ADR-UNIT-02` & `OPEN-UNIT-1` structural invariants on this registry.
    pub fn validate_m0(&self) -> Result<(), Vec<ConstantsAuditFinding>> {
        let mut findings = Vec::new();

        match self.meta_digest {
            None => findings.push(ConstantsAuditFinding {
                row_id: "[meta]".to_string(),
                rule: "constants.meta.digest_missing",
                refusal_code: 526,
                detail: format!(
                    "missing [meta].digest (expected {})",
                    self.computed_digest.to_hex()
                ),
            }),
            Some(recorded) if recorded != self.computed_digest => {
                findings.push(ConstantsAuditFinding {
                    row_id: "[meta]".to_string(),
                    rule: "constants.meta.digest_mismatch",
                    refusal_code: 526,
                    detail: format!(
                        "[meta].digest {} != computed {}",
                        recorded.to_hex(),
                        self.computed_digest.to_hex()
                    ),
                });
            }
            Some(_) => {}
        }

        let mut seen = BTreeSet::new();
        for row in &self.rows {
            if row.id.is_empty() {
                findings.push(ConstantsAuditFinding {
                    row_id: "<missing>".to_string(),
                    rule: "constants.id.missing",
                    refusal_code: 526,
                    detail: "constant row missing `id`".to_string(),
                });
                continue;
            }
            if !seen.insert(row.id.clone()) {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.id.duplicate",
                    refusal_code: 526,
                    detail: format!("duplicate constant id '{}'", row.id),
                });
            }
            if !REQUIRED_CONSTANT_IDS.contains(&row.id.as_str()) {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.only_definitional",
                    refusal_code: 104,
                    detail: format!(
                        "constant '{}' is not in ADR-UNIT-02 definitional allowlist; non-definitional conversions require a ConversionCard",
                        row.id
                    ),
                });
            }
            if row.source.is_empty() {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.source.missing",
                    refusal_code: 104,
                    detail: format!(
                        "constant '{}' missing cited `source` URL or standard id",
                        row.id
                    ),
                });
            }
            if row.source_digest.is_none() {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.source_digest.invalid",
                    refusal_code: 104,
                    detail: format!(
                        "constant '{}' has missing or malformed 64-hex `source_digest` ('{}')",
                        row.id, row.source_digest_hex
                    ),
                });
            }
            if !is_iso_date(&row.as_of) {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.as_of.invalid",
                    refusal_code: 526,
                    detail: format!(
                        "constant '{}' has invalid ISO date `as_of` ('{}')",
                        row.id, row.as_of
                    ),
                });
            }
            if row.anchors.is_empty() {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.anchors.empty",
                    refusal_code: 526,
                    detail: format!("constant '{}' must carry non-empty `anchors`", row.id),
                });
            }
        }

        // Verify all 4 definitional constants exist and match exact rationals via cross-multiplication.
        for &req_id in REQUIRED_CONSTANT_IDS {
            let Some(row) = self.get(req_id) else {
                findings.push(ConstantsAuditFinding {
                    row_id: req_id.to_string(),
                    rule: "constants.required.missing",
                    refusal_code: 104,
                    detail: format!("required definitional constant '{req_id}' missing"),
                });
                continue;
            };
            let expected = expected_definitional_law(req_id);
            if let Some((exp_from, exp_to, exp_law)) = expected
                && (row.from_unit != exp_from || row.to_unit != exp_to || row.law != exp_law)
            {
                findings.push(ConstantsAuditFinding {
                    row_id: req_id.to_string(),
                    rule: "constants.exact_rational.mismatch",
                    refusal_code: 104,
                    detail: format!(
                        "constant '{req_id}' expected {exp_from}->{exp_to} {exp_law:?}, got {}->{} {:?}",
                        row.from_unit, row.to_unit, row.law
                    ),
                });
            }
        }

        if findings.is_empty() {
            Ok(())
        } else {
            Err(findings)
        }
    }

    /// Re-derive the BLAKE3 digest of every `Read` constant's archived CAS source file on disk
    /// (plus any supporting CAS files) and confirm each matches its recorded digest.
    pub fn validate_sources_on_disk(
        &self,
        repo_root: &Path,
    ) -> Result<(), Vec<ConstantsAuditFinding>> {
        let mut findings = Vec::new();
        for row in &self.rows {
            if row.read_status != ConstantReadStatus::Read {
                continue;
            }
            let Some(expected_digest) = row.source_digest else {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.source_digest.missing",
                    refusal_code: 104,
                    detail: format!("Read constant '{}' missing valid source_digest", row.id),
                });
                continue;
            };
            if row.source_cas_path.is_empty() {
                findings.push(ConstantsAuditFinding {
                    row_id: row.id.clone(),
                    rule: "constants.source_cas.missing",
                    refusal_code: 104,
                    detail: format!("Read constant '{}' missing `source_cas_path`", row.id),
                });
                continue;
            }
            let full = repo_root.join(&row.source_cas_path);
            match fs::read(&full) {
                Ok(bytes) => {
                    let actual = Digest32::blake3(&bytes);
                    if actual != expected_digest {
                        findings.push(ConstantsAuditFinding {
                            row_id: row.id.clone(),
                            rule: "constants.source_digest.mismatch",
                            refusal_code: 104,
                            detail: format!(
                                "CAS blob '{}' BLAKE3 {} != recorded source_digest {}",
                                row.source_cas_path,
                                actual.to_hex(),
                                expected_digest.to_hex()
                            ),
                        });
                    }
                }
                Err(err) => {
                    findings.push(ConstantsAuditFinding {
                        row_id: row.id.clone(),
                        rule: "constants.source_cas.unreadable",
                        refusal_code: 104,
                        detail: format!("failed to read CAS blob '{}': {err}", row.source_cas_path),
                    });
                }
            }

            for sup in &row.supporting_cas_paths {
                let sup_full = repo_root.join(sup);
                match fs::read(&sup_full) {
                    Ok(bytes) => {
                        let actual = Digest32::blake3(&bytes).to_hex();
                        let stem_matches = Path::new(sup)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .is_some_and(|stem| stem == actual);
                        if !stem_matches {
                            findings.push(ConstantsAuditFinding {
                                row_id: row.id.clone(),
                                rule: "constants.supporting_cas.digest_mismatch",
                                refusal_code: 104,
                                detail: format!(
                                    "supporting CAS blob '{sup}' BLAKE3 {actual} does not match content-addressed filename"
                                ),
                            });
                        }
                    }
                    Err(err) => {
                        findings.push(ConstantsAuditFinding {
                            row_id: row.id.clone(),
                            rule: "constants.supporting_cas.unreadable",
                            refusal_code: 104,
                            detail: format!("failed to read supporting CAS blob '{sup}': {err}"),
                        });
                    }
                }
            }
        }

        if findings.is_empty() {
            Ok(())
        } else {
            Err(findings)
        }
    }

    /// Convert an [`ExactQty`] using ONLY definitional constants admitted as `Read` in `self`.
    ///
    /// Enforces `OPEN-UNIT-1`: if a required constant's source is `Unread` (or missing source/digest),
    /// refuses `FDCARE-REF-104 UnregisteredConversion` ("default: no conversion").
    pub fn convert_definitional(
        &self,
        qty: &ExactQty,
        target_unit: &UnitRef,
        rounding: &Rounding,
    ) -> Result<(ExactQty, RoundingAudit), UnitRefusal> {
        if qty.unit() == target_unit {
            return qty.rescale_with_rounding(rounding);
        }
        let r = qty.to_rational()?;
        let from_code = qty.unit().code();
        let to_code = target_unit.code();

        let converted = match (from_code, to_code) {
            ("ft", "m") => self
                .require_admitted("CONST-FT-TO-M", from_code, to_code)?
                .law
                .apply_forward(r)?,
            ("m", "ft") => self
                .require_admitted("CONST-FT-TO-M", from_code, to_code)?
                .law
                .apply_inverse(r)?,
            ("lb", "kg") => self
                .require_admitted("CONST-LB-TO-KG", from_code, to_code)?
                .law
                .apply_forward(r)?,
            ("kg", "lb") => self
                .require_admitted("CONST-LB-TO-KG", from_code, to_code)?
                .law
                .apply_inverse(r)?,
            ("degF", "degC") => self
                .require_admitted("CONST-DEG-F-TO-C", from_code, to_code)?
                .law
                .apply_forward(r)?,
            ("degC", "degF") => self
                .require_admitted("CONST-DEG-F-TO-C", from_code, to_code)?
                .law
                .apply_inverse(r)?,
            ("degC", "K") => self
                .require_admitted("CONST-DEG-C-TO-K", from_code, to_code)?
                .law
                .apply_forward(r)?,
            ("K", "degC") => self
                .require_admitted("CONST-DEG-C-TO-K", from_code, to_code)?
                .law
                .apply_inverse(r)?,
            ("degF", "K") => {
                let c_row = self.require_admitted("CONST-DEG-F-TO-C", from_code, to_code)?;
                let k_row = self.require_admitted("CONST-DEG-C-TO-K", from_code, to_code)?;
                k_row.law.apply_forward(c_row.law.apply_forward(r)?)?
            }
            ("K", "degF") => {
                let k_row = self.require_admitted("CONST-DEG-C-TO-K", from_code, to_code)?;
                let c_row = self.require_admitted("CONST-DEG-F-TO-C", from_code, to_code)?;
                c_row.law.apply_inverse(k_row.law.apply_inverse(r)?)?
            }
            _ => {
                return Err(UnitRefusal::UnregisteredConversion {
                    from_unit: qty.unit().to_string(),
                    to_unit: target_unit.to_string(),
                    reason: "no registered definitional constant connects these units".to_string(),
                });
            }
        };

        converted.round_to_exact_qty(target_unit.clone(), rounding)
    }

    fn require_admitted(
        &self,
        const_id: &str,
        from_unit: &str,
        to_unit: &str,
    ) -> Result<&ConstantRow, UnitRefusal> {
        let Some(row) = self.get(const_id) else {
            return Err(UnitRefusal::UnregisteredConversion {
                from_unit: from_unit.to_string(),
                to_unit: to_unit.to_string(),
                reason: format!(
                    "OPEN-UNIT-1: definitional constant '{const_id}' absent from registry; default is no conversion"
                ),
            });
        };
        if !row.is_admitted_for_conversion() {
            return Err(UnitRefusal::UnregisteredConversion {
                from_unit: from_unit.to_string(),
                to_unit: to_unit.to_string(),
                reason: format!(
                    "OPEN-UNIT-1: definitional constant '{const_id}' has read_status={} or incomplete source/digest; default is no conversion",
                    row.read_status.as_str()
                ),
            });
        }
        Ok(row)
    }
}

fn expected_definitional_law(id: &str) -> Option<(&'static str, &'static str, ConstantLaw)> {
    match id {
        "CONST-FT-TO-M" => Some((
            "ft",
            "m",
            ConstantLaw::Linear {
                factor: meters_per_foot(),
            },
        )),
        "CONST-LB-TO-KG" => Some((
            "lb",
            "kg",
            ConstantLaw::Linear {
                factor: kg_per_pound(),
            },
        )),
        "CONST-DEG-F-TO-C" => Some((
            "degF",
            "degC",
            ConstantLaw::Affine {
                offset_before: ExactRational { num: -32, den: 1 },
                factor: ExactRational { num: 5, den: 9 },
                offset_after: ExactRational { num: 0, den: 1 },
            },
        )),
        "CONST-DEG-C-TO-K" => Some((
            "degC",
            "K",
            ConstantLaw::Affine {
                offset_before: ExactRational { num: 0, den: 1 },
                factor: ExactRational { num: 1, den: 1 },
                offset_after: kelvin_offset_c(),
            },
        )),
        _ => None,
    }
}

fn find_first_float_in_doc(doc: &TomlDocument) -> Option<String> {
    fn walk(prefix: &str, val: &TomlValue) -> Option<String> {
        match val {
            TomlValue::Float(raw) => Some(format!("{prefix}={raw}")),
            TomlValue::Table(map) => {
                for (k, v) in map {
                    let next = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    if let Some(hit) = walk(&next, v) {
                        return Some(hit);
                    }
                }
                None
            }
            TomlValue::Array(items) => {
                for (idx, item) in items.iter().enumerate() {
                    let next = format!("{prefix}[{idx}]");
                    if let Some(hit) = walk(&next, item) {
                        return Some(hit);
                    }
                }
                None
            }
            TomlValue::Str(_) | TomlValue::Int(_) | TomlValue::Bool(_) => None,
        }
    }
    for (k, v) in &doc.root {
        if let Some(hit) = walk(k, v) {
            return Some(hit);
        }
    }
    None
}

fn is_iso_date(raw: &str) -> bool {
    let b = raw.as_bytes();
    if b.len() != 10 {
        return false;
    }
    b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
}

/// Return the parsed embedded `registries/constants.toml` registry (`OPEN-UNIT-1`).
pub fn pinned_constants_registry() -> Result<&'static ConstantsRegistry, UnitRefusal> {
    static PINNED: OnceLock<Result<ConstantsRegistry, UnitRefusal>> = OnceLock::new();
    PINNED
        .get_or_init(|| ConstantsRegistry::from_toml_str(PINNED_CONSTANTS_TOML))
        .as_ref()
        .map_err(Clone::clone)
}

/// Canonical BLAKE3 digest of the embedded `registries/constants.toml` registry.
#[must_use]
pub fn pinned_constants_digest() -> Option<Digest32> {
    pinned_constants_registry()
        .ok()
        .map(|reg| reg.computed_digest)
}

/// Convert an [`ExactQty`] using only registered, `Read`-verified definitional constants
/// (`ft <-> m`, `lb <-> kg`, `degF <-> degC <-> K`) and a declared [`Rounding`].
///
/// Any other unit pair or any `Unread` constant refuses `FDCARE-REF-104 UnregisteredConversion`.
pub fn convert_definitional(
    qty: &ExactQty,
    target_unit: &UnitRef,
    rounding: &Rounding,
) -> Result<(ExactQty, RoundingAudit), UnitRefusal> {
    let reg = pinned_constants_registry()?;
    reg.convert_definitional(qty, target_unit, rounding)
}

// ============================================================================
// Float-Literal Code Lint (ADR-UNIT-02: zero f64 definitional constants in code)
// ============================================================================

/// A prohibited floating-point constant literal detected in Rust source code.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FloatLiteralFinding {
    pub line: usize,
    pub token: String,
    pub reason: &'static str,
}

/// Normalized decimal prefixes forbidden as Rust float literals in code (`ADR-UNIT-02`).
///
/// Covers `0.3048`, `3.048e-1`, `0.45359237`, `0.4535924`, `4.5359237e-1`,
/// `4.444...` (40 F), `8.888...` (48 F), `0.5555...` (5/9), `1.8` (9/5),
/// `273.15` (K offset), and `459.67` (Rankine/F offset).
const FORBIDDEN_FLOAT_PATTERNS: &[(&str, &str)] = &[
    (
        "0.3048",
        "float literal for ft->m (must use exact 381/1250)",
    ),
    (
        "3.048e-1",
        "float literal for ft->m (must use exact 381/1250)",
    ),
    (
        "3.048e-01",
        "float literal for ft->m (must use exact 381/1250)",
    ),
    (
        "3.2808",
        "float literal for m->ft (must use exact 1250/381)",
    ),
    (
        "0.45359",
        "float literal for lb->kg (must use exact 45359237/100000000)",
    ),
    (
        "4.5359",
        "float literal for lb->kg (must use exact 45359237/100000000)",
    ),
    (
        "2.2046",
        "float literal for kg->lb (must use exact 100000000/45359237)",
    ),
    (
        "4.444",
        "float literal for 40 degF in degC (must use exact 40/9)",
    ),
    (
        "8.888",
        "float literal for 48 degF in degC (must use exact 80/9)",
    ),
    ("0.5555", "float literal for 5/9 (must use exact 5/9)"),
    ("1.8", "float literal for 9/5 (must use exact 9/5)"),
    (
        "273.15",
        "float literal for K/degC offset (must use exact 5463/20)",
    ),
    (
        "459.67",
        "float literal for K/degF offset (must use exact rationals)",
    ),
];

/// Scan Rust source code (ignoring comments and string literals) for prohibited
/// floating-point literals representing definitional constants (`ADR-UNIT-02`).
#[must_use]
pub fn scan_rust_source_for_constant_float_literals(source: &str) -> Vec<FloatLiteralFinding> {
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut findings = Vec::new();

    while i < len {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        // Skip line comments `//...`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Skip nested block comments `/* ... */`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if bytes[i] == b'\n' {
                    line += 1;
                    i += 1;
                } else if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Skip raw string literals `r#"..."#` or `br#"..."#`
        if (b == b'r' || (b == b'b' && i + 1 < len && bytes[i + 1] == b'r'))
            && let Some((end_idx, added_lines)) = try_skip_raw_string(bytes, i)
        {
            i = end_idx;
            line += added_lines;
            continue;
        }
        // Skip normal string literals `"..."`
        if b == b'"' {
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(len);
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    if bytes[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        // Skip char literals `'x'` (avoid consuming lifetimes `'a`)
        if b == b'\'' {
            if i + 2 < len && bytes[i + 1] == b'\\' {
                i += 2;
                while i < len && bytes[i] != b'\'' && bytes[i] != b'\n' {
                    i += 1;
                }
                if i < len && bytes[i] == b'\'' {
                    i += 1;
                }
                continue;
            } else if i + 2 < len && bytes[i + 2] == b'\'' {
                i += 3;
                continue;
            }
        }
        // Numeric literal token starting at an ASCII digit not preceded by an identifier char.
        let prev_is_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if b.is_ascii_digit() && !prev_is_ident {
            let start = i;
            let mut has_dot = false;
            let mut has_exp = false;
            while i < len {
                let c = bytes[i];
                if c.is_ascii_digit() || c == b'_' {
                    i += 1;
                } else if c == b'.'
                    && !has_dot
                    && !has_exp
                    && i + 1 < len
                    && bytes[i + 1].is_ascii_digit()
                {
                    has_dot = true;
                    i += 1;
                } else if (c == b'e' || c == b'E') && !has_exp {
                    has_exp = true;
                    i += 1;
                    if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            // Consume optional float type suffix (`f32`/`f64`).
            let num_end = i;
            let mut has_float_suffix = false;
            if i + 3 <= len && (&bytes[i..i + 3] == b"f32" || &bytes[i..i + 3] == b"f64") {
                has_float_suffix = true;
                i += 3;
            }
            if has_dot || has_exp || has_float_suffix {
                let raw_tok = &source[start..num_end];
                let normalized: String = raw_tok
                    .chars()
                    .filter(|&c| c != '_')
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                for &(pat, reason) in FORBIDDEN_FLOAT_PATTERNS {
                    let line_text = source.lines().nth(line.saturating_sub(1)).unwrap_or("");
                    let line_lower = line_text.to_ascii_lowercase();
                    let is_temp_context = line_lower.contains("temp")
                        || line_lower.contains("fahr")
                        || line_lower.contains("cels")
                        || line_lower.contains("deg_f")
                        || line_lower.contains("deg_c")
                        || line_lower.contains("f_to_c")
                        || line_lower.contains("c_to_f")
                        || line_lower.contains("kelvin");
                    let is_match = if pat == "1.8" {
                        is_temp_context
                            && (normalized == "1.8"
                                || normalized == "1.80"
                                || normalized == "1.800")
                    } else {
                        normalized.starts_with(pat)
                    };
                    if is_match {
                        findings.push(FloatLiteralFinding {
                            line,
                            token: source[start..i].to_string(),
                            reason,
                        });
                        break;
                    }
                }
            }
            continue;
        }
        i += 1;
    }

    findings
}

fn try_skip_raw_string(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let mut i = start;
    if bytes.get(i) == Some(&b'b') {
        i += 1;
    }
    if bytes.get(i) != Some(&b'r') {
        return None;
    }
    i += 1;
    let mut hashes = 0usize;
    while bytes.get(i) == Some(&b'#') {
        hashes += 1;
        i += 1;
    }
    if bytes.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    let mut lines = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            lines += 1;
        }
        if bytes[i] == b'"' {
            let mut matched = 0usize;
            while matched < hashes && bytes.get(i + 1 + matched) == Some(&b'#') {
                matched += 1;
            }
            if matched == hashes {
                return Some((i + 1 + hashes, lines));
            }
        }
        i += 1;
    }
    Some((bytes.len(), lines))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::RoundingRule;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .to_path_buf()
    }

    #[test]
    fn definitional_constants_equal_exact_rationals_by_cross_multiplication() {
        // Cross-multiplied integer equality (zero floats): a/b == c/d <=> a*d == c*b.
        let ft = meters_per_foot();
        assert_eq!(ft.num() * 1250, 381 * ft.den());
        assert_eq!(ft.num() * 10_000, 3048 * ft.den());

        let lb = kg_per_pound();
        assert_eq!(lb.num() * 100_000_000, 45_359_237 * lb.den());

        // Inverse exact identities.
        assert_eq!(
            meters_per_foot()
                .checked_mul(feet_per_meter())
                .expect("exact product"),
            ExactRational::from_int(1)
        );
        assert_eq!(
            kg_per_pound()
                .checked_mul(pounds_per_kg())
                .expect("exact product"),
            ExactRational::from_int(1)
        );

        // Derived legal refrigeration bounds: 40 degF == 40/9 degC, 48 degF == 80/9 degC.
        let c40 = fahrenheit_to_celsius_exact(ExactRational::from_int(40)).expect("40 F");
        assert_eq!(c40, derived_40f_in_celsius());
        assert_eq!(c40.num() * 9, 40 * c40.den());

        let c48 = fahrenheit_to_celsius_exact(ExactRational::from_int(48)).expect("48 F");
        assert_eq!(c48, derived_48f_in_celsius());
        assert_eq!(c48.num() * 9, 80 * c48.den());

        // Kelvin offset exactness: 273.15 == 5463 / 20.
        let k0 = celsius_to_kelvin_exact(ExactRational::from_int(0)).expect("0 C");
        assert_eq!(k0.num() * 20, 5463 * k0.den());
        assert_eq!(
            kelvin_to_celsius_exact(k0).expect("back to C"),
            ExactRational::from_int(0)
        );
    }

    #[test]
    fn fahrenheit_celsius_exact_round_trip_ten_thousand_random_rationals() {
        // Deterministic SplitMix64 generator (zero external dependencies).
        let mut state: u64 = 0x5EED_BD30_2026_1130;
        let mut next_u64 = || {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };

        for _ in 0..10_000 {
            let raw_num = (next_u64() as i64) % 10_000_000;
            let raw_den = ((next_u64() % 10_000) + 1) as i128;
            let r = ExactRational::new(i128::from(raw_num), raw_den).expect("rational");

            let c = fahrenheit_to_celsius_exact(r).expect("F->C");
            let f_back = celsius_to_fahrenheit_exact(c).expect("C->F");
            assert_eq!(f_back, r, "F->C->F must round-trip exactly for {r}");

            let f = celsius_to_fahrenheit_exact(r).expect("C->F");
            let c_back = fahrenheit_to_celsius_exact(f).expect("F->C");
            assert_eq!(c_back, r, "C->F->C must round-trip exactly for {r}");
        }
    }

    #[test]
    fn live_constants_registry_validates_digests_and_open_unit_1_unread_refuses_104() {
        let reg = pinned_constants_registry().expect("pinned constants registry parses");
        assert_eq!(reg.rows.len(), REQUIRED_CONSTANT_IDS.len());
        reg.validate_m0()
            .expect("live constants registry passes M0 validation");
        reg.validate_sources_on_disk(&repo_root())
            .expect("live CAS blobs re-derive and match source_digest");

        // Planted negative 1: mark CONST-FT-TO-M as Unread -> OPEN-UNIT-1 refuses 104.
        let mut unread_reg = reg.clone();
        for row in &mut unread_reg.rows {
            if row.id == "CONST-FT-TO-M" {
                row.read_status = ConstantReadStatus::Unread;
            }
        }
        let qty_ft = ExactQty::parse_decimal("10", UnitRef::feet()).expect("10 ft");
        let rounding =
            Rounding::new(RoundingRule::HalfEven, 4, "test.open_unit_1").expect("rounding");
        let err = unread_reg
            .convert_definitional(&qty_ft, &UnitRef::meters(), &rounding)
            .expect_err("Unread constant must refuse 104 under OPEN-UNIT-1");
        assert_eq!(err.code(), 104);
        assert_eq!(err.exit_code(), 3);

        // Planted negative 2: missing source fails validate_m0.
        let mut no_src = reg.clone();
        no_src.rows[0].source.clear();
        let errs = no_src.validate_m0().expect_err("missing source must fail");
        assert!(errs.iter().any(|f| f.rule == "constants.source.missing"));

        // Planted negative 3: bad source digest fails validate_sources_on_disk.
        let mut bad_dig = reg.clone();
        bad_dig.rows[0].source_digest = Some(Digest32::blake3(b"tampered-source"));
        let errs = bad_dig
            .validate_sources_on_disk(&repo_root())
            .expect_err("bad source digest must fail");
        assert!(
            errs.iter()
                .any(|f| f.rule == "constants.source_digest.mismatch")
        );

        // Planted negative 4: float literal in constants.toml rejected on parse.
        let float_toml = PINNED_CONSTANTS_TOML.replace("num = 381", "num = 0.3048");
        let err = ConstantsRegistry::from_toml_str(&float_toml)
            .expect_err("float literal in constants.toml must refuse 104");
        assert_eq!(err.code(), 104);
    }

    #[test]
    fn no_float_constant_literals_in_core_sources_and_planted_negative_fails() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut checked_files = 0usize;
        let mut stack = vec![src_dir];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).expect("read src dir") {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                    let src = fs::read_to_string(&path).expect("read rust source");
                    let hits = scan_rust_source_for_constant_float_literals(&src);
                    assert!(
                        hits.is_empty(),
                        "prohibited float constant literal(s) in {}: {hits:?}",
                        path.display()
                    );
                    checked_files += 1;
                }
            }
        }
        assert!(
            checked_files >= 10,
            "expected >= 10 core source files scanned"
        );

        // Planted negatives: float literals in Rust code MUST be flagged.
        let planted_ft = "pub const METERS_PER_FOOT: f64 = 0.3048;\n";
        let planted_lb = "pub const KG_PER_LB: f64 = 0.45359237;\n";
        let planted_temp =
            "pub const TEMP_SCALE: f64 = 1.8;\npub const BOUND_40F_C: f64 = 4.4444;\n";
        let planted_k = "pub const KELVIN_OFF: f64 = 273.15;\n";
        assert_eq!(
            scan_rust_source_for_constant_float_literals(planted_ft).len(),
            1
        );
        assert_eq!(
            scan_rust_source_for_constant_float_literals(planted_lb).len(),
            1
        );
        assert_eq!(
            scan_rust_source_for_constant_float_literals(planted_temp).len(),
            2
        );
        assert_eq!(
            scan_rust_source_for_constant_float_literals(planted_k).len(),
            1
        );
    }
}
