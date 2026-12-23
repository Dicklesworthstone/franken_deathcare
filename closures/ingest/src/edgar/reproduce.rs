//! Bounded offline reproduction of pinned cells in an original SEC HTML filing.
//!
//! The recipe is independently pinned by the caller. It declares interpretation
//! (support, units, periods and comparable bases); original bytes establish only
//! the extracted text. This is not an automatic table selector, a rendered-page
//! interpretation, an independent witness, or a claim that any public gate passed.
//! No requests, captures, ledger writes or source corrections occur here.
//!
//! # Recipe `fdcare.edgar-reproduction/1`
//!
//! All fields are required, unknown fields refuse, byte ends are exclusive. The
//! `manifest_digest` is the manifest's canonical BLAKE3; `document_blake3` and
//! `document_sha256` name the complete original filing. `issuer_cik`, `accession`,
//! `filed`, `form`, and `document_url` describe one SCI or Carriage filing. A downloaded
//! page has to come from that address. For one an operator saved (see [`super::saved`]) the
//! recipe is the only word on it, and the report gives the manifest's `capture_status`.
//! `cells` contains entries shaped as follows (digest values below are labels):
//!
//! ```text
//! {"id":"funeral","start":120,"end":145,"cell_blake3":"<hex>",
//!  "context_start":70,"context_end":119,"context_blake3":"<hex>",
//!  "unit":"USD_thousands","support":"consolidated-revenue",
//!  "period_start":"2025-01-01","period_end":"2025-12-31",
//!  "comparable_base_year":null}
//! ```
//!
//! Both ranges must select complete, explicit `td`/`th` elements within a table
//! row, not substrings, attributes, comments or script/style contents, and not anything
//! inside an element that is not displayed. The context cell retains the source label.
//! Accepted are the markup and styles that filings use for figures, with the values
//! that leave the text in place and legible: see `safe_style`. Text in the colour of its
//! background, links, classes, IDs, unknown styles, raised marks or two lines in a
//! number, and ambiguous entities refuse. A figure tagged in inline XBRL has to carry
//! the scale of the unit the recipe declares. Scripts that sec.gov adds outside the
//! tables are skipped and never run; one inside a table refuses the filing.
//!
//! [`super::locate`] writes such a recipe from labels and headings.
//!
//! There is no claim that a pinned context proves the recipe's interpretation.
//!
//! Units are exactly `USD`, `USD_thousands`, `USD_millions`, `USD_billions`, `count`
//! for a whole number of things, such as services performed, or `percent`; no implicit
//! conversion occurs. A count with a `$`, a sign or decimals refuses, and so does a percent
//! with a `$` or a percent sign on anything else. An instant has `period_start:null`. A
//! comparable series must declare its base year; `null` denotes no comparable
//! basis and cannot be combined with a declared one.
//!
//! `identities` entries are `{"id":"revenue","total":"total","terms":[
//! {"cell":"funeral","sign":1},{"cell":"cemetery","sign":1}],
//! "rounding":"exact"}`. `last_digit` explicitly declares a rounded published
//! total and allows a signed residual of at most one unit of *that total's*
//! final displayed decimal place. Nothing is absorbed into another cell.
//!
//! `residuals` entries have `id`, `total`, and `terms` only. They calculate
//! `total - sum(terms)` on their own basis and are always reported `Conflicted`.
//! They cannot be used as identity terms. Every selected cell is authenticated
//! and parsed before any identity is evaluated or output is returned.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json, push_json_str};
use fdcare_core::rights::TermsStatus;
use fdcare_core::time::CivilDate;

use crate::snapshot::{SnapshotRefusal, SourceManifest};

use super::{accession_valid, date, integer, manifest_profile, object, string, token};

pub const MAX_FILING_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_RECIPE_BYTES: usize = 1024 * 1024;
pub const MAX_TERMS_BYTES: usize = 1024 * 1024;
pub const MAX_CELLS: usize = 2048;
pub const MAX_CHECKS: usize = 512;
pub const MAX_CELL_BYTES: usize = 16 * 1024;
pub const MAX_DECIMAL_PLACES: u8 = 18;
pub const ADAPTER_VERSION: &str = "fdcare.edgar-pinned-cells/1";

pub(super) fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, detail)
}

pub(super) fn digest_mismatch() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-235", code_num: 235, name: "DigestMismatch", exit_code: 8,
        fix: "never repaired in place; verify the original bytes and independent pins",
        source_id: None, detail: "filing, recipe, manifest or selected cell pin differs".into(),
    }
}

fn footing() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-144", code_num: 144, name: "PlugRow", exit_code: 3,
        fix: "Record the residual as `conflicted`", source_id: None,
        detail: "published identity does not foot within its declared rounding rule".into(),
    }
}

fn splice() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-261", code_num: 261, name: "ComparableBaseSpliceBlocked", exit_code: 3,
        fix: "Use one base year; never splice", source_id: None,
        detail: "identity or residual combines different comparable bases".into(),
    }
}

pub(super) fn keys(fields: &BTreeMap<String, JsonValue>, names: &[&str]) -> Result<(), SnapshotRefusal> {
    if fields.len() != names.len() || names.iter().any(|name| !fields.contains_key(*name)) {
        return Err(invalid("a recipe or template has missing or unsupported fields"));
    }
    Ok(())
}

fn digest(fields: &BTreeMap<String, JsonValue>, name: &str) -> Result<Digest32, SnapshotRefusal> {
    let raw = string(fields, name)?;
    let value = Digest32::from_hex(raw).map_err(|_| invalid("invalid recipe BLAKE3 pin"))?;
    if value.to_hex() != raw || value == Digest32::from_bytes([0; 32]) {
        return Err(invalid("recipe pins require nonzero lowercase BLAKE3 digests"));
    }
    Ok(value)
}

pub(super) fn identifier(fields: &BTreeMap<String, JsonValue>, name: &str) -> Result<String, SnapshotRefusal> {
    let value = string(fields, name)?;
    if !token(value, 128) {
        return Err(invalid("invalid reproduction identifier"));
    }
    Ok(value.to_owned())
}

pub(super) fn array<'a>(fields: &'a BTreeMap<String, JsonValue>, name: &str)
    -> Result<&'a [JsonValue], SnapshotRefusal>
{
    fields.get(name).and_then(JsonValue::as_array)
        .ok_or_else(|| invalid("reproduction array expected"))
}

fn index(fields: &BTreeMap<String, JsonValue>, name: &str) -> Result<usize, SnapshotRefusal> {
    usize::try_from(integer(fields, name)?)
        .map_err(|_| invalid("negative or overflowing filing byte offset"))
}

/// Exact displayed coefficient in its declared unit, retaining trailing
/// decimal zeroes as precision. No binary float enters the reproduction path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExactDecimal {
    coefficient: i128,
    decimal_places: u8,
}

impl ExactDecimal {
    pub const fn coefficient(self) -> i128 { self.coefficient }
    pub const fn decimal_places(self) -> u8 { self.decimal_places }

    /// Plain signed decimal, with the source's declared decimal precision.
    pub fn decimal_string(self) -> String {
        let digits = self.coefficient.unsigned_abs().to_string();
        let sign = if self.coefficient < 0 { "-" } else { "" };
        let places = usize::from(self.decimal_places);
        if places == 0 {
            return format!("{sign}{digits}");
        }
        if digits.len() <= places {
            return format!("{sign}0.{}{digits}", "0".repeat(places - digits.len()));
        }
        let split = digits.len() - places;
        format!("{sign}{}.{}", &digits[..split], &digits[split..])
    }

    fn at_scale(self, places: u8) -> Result<i128, SnapshotRefusal> {
        let shift = places.checked_sub(self.decimal_places)
            .ok_or_else(|| invalid("exact reproduction would discard decimal precision"))?;
        self.coefficient.checked_mul(10i128.pow(u32::from(shift)))
            .ok_or_else(|| invalid("exact reproduction arithmetic overflow"))
    }
}

fn parse_decimal(raw: &str) -> Result<ExactDecimal, SnapshotRefusal> {
    let mut value = raw.trim();
    let parentheses = value.starts_with('(') && value.ends_with(')');
    if parentheses { value = value[1..value.len() - 1].trim(); }
    let mut negative = parentheses;
    if value.starts_with('-') || value.starts_with('+') {
        if parentheses { return Err(invalid("ambiguous monetary sign")); }
        negative = value.starts_with('-');
        value = value[1..].trim();
    }
    if let Some(rest) = value.strip_prefix('$') { value = rest.trim(); }
    let parts: Vec<_> = value.split('.').collect();
    if parts.len() > 2 || parts[0].is_empty() {
        return Err(invalid("numeric filing cell is not an exact decimal"));
    }
    let groups: Vec<_> = parts[0].split(',').collect();
    if groups.len() > 1 && (groups[0].is_empty() || groups[0].len() > 3
        || groups.iter().skip(1).any(|group| group.len() != 3))
    {
        return Err(invalid("ambiguous monetary digit grouping"));
    }
    let fraction = parts.get(1).copied().unwrap_or("");
    if (parts.len() == 2 && fraction.is_empty()) || fraction.len() > usize::from(MAX_DECIMAL_PLACES)
        || groups.iter().any(|group| group.is_empty() || !group.bytes().all(|b| b.is_ascii_digit()))
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(invalid("numeric filing cell contains unsupported precision or text"));
    }
    let mut coefficient = 0i128;
    for byte in groups.iter().flat_map(|group| group.bytes()).chain(fraction.bytes()) {
        coefficient = coefficient.checked_mul(10)
            .and_then(|v| if negative { v.checked_sub(i128::from(byte - b'0')) }
                else { v.checked_add(i128::from(byte - b'0')) })
            .ok_or_else(|| invalid("exact monetary coefficient overflow"))?;
    }
    Ok(ExactDecimal { coefficient, decimal_places: fraction.len() as u8 })
}

/// Whether a cell's text is a number at all.
pub(super) fn readable_number(text: &str) -> bool {
    parse_decimal(text).is_ok() || parse_percent(text).is_ok()
}

/// A percentage, whose sign may stand in the cell or in the next one.
fn parse_percent(raw: &str) -> Result<ExactDecimal, SnapshotRefusal> {
    if raw.contains('$') { return Err(invalid("a percentage is not an amount of money")); }
    let raw = raw.trim();
    match raw.strip_suffix("%)") {
        Some(inside) => parse_decimal(&format!("{inside})")),
        None => parse_decimal(raw.strip_suffix('%').unwrap_or(raw)),
    }
}

#[derive(Clone, Debug)]
pub struct ExtractedCell {
    id: String,
    start: usize,
    end: usize,
    context_start: usize,
    context_end: usize,
    raw_text: String,
    context_text: String,
    unit: String,
    support: String,
    period_start: Option<CivilDate>,
    period_end: CivilDate,
    comparable_base_year: Option<i16>,
    value: ExactDecimal,
    cell_digest: Digest32,
    context_digest: Digest32,
    extraction_digest: Digest32,
}

impl ExtractedCell {
    pub fn id(&self) -> &str { &self.id }
    pub fn unit(&self) -> &str { &self.unit }
    pub fn support(&self) -> &str { &self.support }
    pub fn raw_text(&self) -> &str { &self.raw_text }
    pub fn context_text(&self) -> &str { &self.context_text }
    pub const fn value(&self) -> ExactDecimal { self.value }
    pub const fn comparable_base_year(&self) -> Option<i16> { self.comparable_base_year }
    pub const fn cell_digest(&self) -> Digest32 { self.cell_digest }
    pub const fn context_digest(&self) -> Digest32 { self.context_digest }
    /// Byte range of the numeric table cell in the filing.
    pub const fn range(&self) -> (usize, usize) { (self.start, self.end) }
    /// Start and end; an instant has no start.
    pub const fn period(&self) -> (Option<CivilDate>, CivilDate) { (self.period_start, self.period_end) }
    pub const fn extraction_digest(&self) -> Digest32 { self.extraction_digest }
}

#[derive(Clone, Debug)]
struct Check {
    id: String,
    total: String,
    terms: Vec<(String, i8)>,
    last_digit: bool,
}

/// Result of an exact source-cell expression. `residual` is always the signed
/// published total less its computed sum, never a balancing observation.
#[derive(Clone, Debug)]
pub struct ReproducedIdentity {
    check: Check,
    unit: String,
    support: String,
    total: ExactDecimal,
    sum: ExactDecimal,
    residual: ExactDecimal,
    conflicted: bool,
}

impl ReproducedIdentity {
    pub fn id(&self) -> &str { &self.check.id }
    pub fn total_cell(&self) -> &str { &self.check.total }
    /// Cells and their signs, by cell name.
    pub fn terms(&self) -> &[(String, i8)] { &self.check.terms }
    /// Whether the recipe declares the total rounded.
    pub const fn last_digit(&self) -> bool { self.check.last_digit }
    pub const fn total(&self) -> ExactDecimal { self.total }
    pub const fn sum(&self) -> ExactDecimal { self.sum }
    pub const fn residual(&self) -> ExactDecimal { self.residual }
    pub const fn conflicted(&self) -> bool { self.conflicted }
}

#[derive(Clone, Debug)]
pub struct ReproductionReport {
    manifest: SourceManifest,
    recipe_digest: Digest32,
    adapter_digest: Digest32,
    as_of: CivilDate,
    cik: u32,
    accession: String,
    filed: CivilDate,
    form: String,
    document_url: String,
    cells: Vec<ExtractedCell>,
    identities: Vec<ReproducedIdentity>,
    residuals: Vec<ReproducedIdentity>,
}

impl ReproductionReport {
    pub fn cells(&self) -> &[ExtractedCell] { &self.cells }
    pub fn identities(&self) -> &[ReproducedIdentity] { &self.identities }
    pub fn residuals(&self) -> &[ReproducedIdentity] { &self.residuals }
    pub const fn recipe_digest(&self) -> Digest32 { self.recipe_digest }
    pub const fn manifest(&self) -> &SourceManifest { &self.manifest }
    pub const fn as_of(&self) -> CivilDate { self.as_of }
    pub const fn issuer_cik(&self) -> u32 { self.cik }
    pub fn accession(&self) -> &str { &self.accession }
    pub const fn filed(&self) -> CivilDate { self.filed }
    pub fn form(&self) -> &str { &self.form }
    /// A recorded stale source remains degraded. Conflicted residuals also
    /// remain visible and degraded, including an explicitly preserved zero.
    pub fn exit_code(&self) -> i32 {
        if self.manifest.freshness.is_stale() || !self.residuals.is_empty() { 4 } else { 0 }
    }

    /// Complete deterministic JSONL, emitted only after the full input verifies.
    pub fn to_jsonl(&self) -> String {
        let mut out = String::from("{\"record\":\"reproduction\",\"schema\":\"fdcare.edgar-reproduction-read/1\"");
        field(&mut out, "adapter", ADAPTER_VERSION);
        field(&mut out, "adapter_digest", &self.adapter_digest.to_hex());
        field(&mut out, "recipe_digest", &self.recipe_digest.to_hex());
        field(&mut out, "manifest_digest", &self.manifest.canonical_digest().to_hex());
        field(&mut out, "source_id", &self.manifest.source_id);
        field(&mut out, "data_vintage", &self.manifest.data_vintage);
        field(&mut out, "capture_fetched_micros", &self.manifest.fetched.as_micros().to_string());
        field(&mut out, "capture_provenance", "operator_supplied_recipe_pinned");
        field(&mut out, "capture_status", self.manifest.capture_status.kind_str());
        field(&mut out, "document_blake3", &self.manifest.cas_blake3.to_hex());
        field(&mut out, "document_sha256", &self.manifest.content_sha256.to_hex());
        field(&mut out, "terms_sha256", &self.manifest.terms_sha256.to_hex());
        number(&mut out, "issuer_cik", self.cik);
        field(&mut out, "accession", &self.accession);
        field(&mut out, "filed", &self.filed.to_string());
        field(&mut out, "form", &self.form);
        field(&mut out, "document_url", &self.document_url);
        field(&mut out, "as_of", &self.as_of.to_string());
        field(&mut out, "freshness_state", if self.manifest.freshness.is_stale() { "Stale" } else { "Unknown" });
        field(&mut out, "context_interpretation", "independently_pinned_recipe");
        out.push_str(",\"terms_bytes_verified\":true,\"independent_witness\":false,\"first_publication_verified\":false,\"rendered_page_verified\":false,\"public_gate_passed\":false,\"rights\":");
        fdcare_core::rights::source_manifest::wire::encode_source_rights_json(&self.manifest.rights, &mut out);
        out.push_str("}\n");
        for cell in &self.cells {
            out.push_str("{\"record\":\"cell\"");
            field(&mut out, "id", &cell.id);
            number(&mut out, "start", cell.start);
            number(&mut out, "end", cell.end);
            number(&mut out, "context_start", cell.context_start);
            number(&mut out, "context_end", cell.context_end);
            field(&mut out, "raw_text", &cell.raw_text);
            field(&mut out, "context_text", &cell.context_text);
            field(&mut out, "unit", &cell.unit);
            field(&mut out, "support", &cell.support);
            match cell.period_start {
                Some(start) => field(&mut out, "period_start", &start.to_string()),
                None => out.push_str(",\"period_start\":null"),
            }
            field(&mut out, "period_end", &cell.period_end.to_string());
            match cell.comparable_base_year {
                Some(year) => number(&mut out, "comparable_base_year", year),
                None => out.push_str(",\"comparable_base_year\":null"),
            }
            field(&mut out, "value", &cell.value.decimal_string());
            field(&mut out, "coefficient", &cell.value.coefficient.to_string());
            number(&mut out, "decimal_places", cell.value.decimal_places);
            field(&mut out, "cell_digest", &cell.cell_digest.to_hex());
            field(&mut out, "context_digest", &cell.context_digest.to_hex());
            field(&mut out, "extraction_digest", &cell.extraction_digest.to_hex());
            out.push_str("}\n");
        }
        for identity in self.identities.iter().chain(self.residuals.iter()) {
            out.push_str("{\"record\":");
            push_json_str(&mut out, if identity.conflicted { "conflicted_residual" } else { "identity" });
            field(&mut out, "id", &identity.check.id);
            field(&mut out, "unit", &identity.unit);
            field(&mut out, "support", &identity.support);
            field(&mut out, "total_cell", &identity.check.total);
            field(&mut out, "total", &identity.total.decimal_string());
            field(&mut out, "sum", &identity.sum.decimal_string());
            field(&mut out, "residual", &identity.residual.decimal_string());
            field(&mut out, "status", if identity.conflicted { "Conflicted" }
                else if identity.residual.coefficient == 0 { "Exact" } else { "RoundingResidual" });
            field(&mut out, "rounding", if identity.check.last_digit { "last_digit" } else { "exact" });
            out.push_str(",\"terms\":[");
            for (i, (cell, sign)) in identity.check.terms.iter().enumerate() {
                if i > 0 { out.push(','); }
                out.push_str("{\"cell\":"); push_json_str(&mut out, cell);
                number(&mut out, "sign", sign); out.push('}');
            }
            out.push_str("]}\n");
        }
        out
    }
}

fn field(out: &mut String, name: &str, value: &str) {
    out.push(','); push_json_str(out, name); out.push(':'); push_json_str(out, value);
}
fn number(out: &mut String, name: &str, value: impl std::fmt::Display) {
    out.push(','); push_json_str(out, name); out.push(':'); out.push_str(&value.to_string());
}

fn parse_checks(rows: &[JsonValue], residual: bool) -> Result<Vec<Check>, SnapshotRefusal> {
    if rows.len() > MAX_CHECKS { return Err(invalid("too many reproduction checks")); }
    let mut checks = Vec::with_capacity(rows.len());
    let mut ids = BTreeSet::new();
    for row in rows {
        let fields = object(row)?;
        keys(fields, if residual { &["id", "total", "terms"] }
            else { &["id", "total", "terms", "rounding"] })?;
        let id = identifier(fields, "id")?;
        if !ids.insert(id.clone()) { return Err(invalid("duplicate reproduction check")); }
        let total = identifier(fields, "total")?;
        let term_rows = array(fields, "terms")?;
        if term_rows.is_empty() || term_rows.len() > MAX_CELLS {
            return Err(invalid("reproduction expression has no terms or too many terms"));
        }
        let mut terms = Vec::with_capacity(term_rows.len());
        let mut seen = BTreeSet::new();
        for term in term_rows {
            let term = object(term)?;
            keys(term, &["cell", "sign"])?;
            let cell = identifier(term, "cell")?;
            let sign = match integer(term, "sign")? {
                1 => 1, -1 => -1,
                _ => return Err(invalid("reproduction term sign must be 1 or -1")),
            };
            if cell == total || !seen.insert(cell.clone()) {
                return Err(invalid("reproduction expression repeats or balances its total cell"));
            }
            terms.push((cell, sign));
        }
        terms.sort_by(|a, b| a.0.cmp(&b.0));
        let last_digit = if residual { false } else { match string(fields, "rounding")? {
            "exact" => false, "last_digit" => true,
            _ => return Err(invalid("unknown reproduction rounding rule")),
        }};
        checks.push(Check { id, total, terms, last_digit });
    }
    checks.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(checks)
}

fn evaluate(check: Check, cells: &BTreeMap<String, ExtractedCell>, conflicted: bool)
    -> Result<ReproducedIdentity, SnapshotRefusal>
{
    let total = cells.get(&check.total).ok_or_else(|| invalid("missing pinned total cell"))?;
    let mut places = total.value.decimal_places;
    for (id, _) in &check.terms {
        let cell = cells.get(id).ok_or_else(|| invalid("missing pinned term cell or attempted residual plug"))?;
        if cell.comparable_base_year != total.comparable_base_year { return Err(splice()); }
        if cell.unit != total.unit || cell.support != total.support
            || cell.period_start != total.period_start || cell.period_end != total.period_end
        {
            return Err(invalid("reproduction combines different units, periods or supports"));
        }
        places = places.max(cell.value.decimal_places);
    }
    let mut sum = 0i128;
    for (id, sign) in &check.terms {
        let value = cells[id].value.at_scale(places)?;
        sum = if *sign == 1 { sum.checked_add(value) } else { sum.checked_sub(value) }
            .ok_or_else(|| invalid("exact reproduction arithmetic overflow"))?;
    }
    let residual = total.value.at_scale(places)?.checked_sub(sum)
        .ok_or_else(|| invalid("exact reproduction residual overflow"))?;
    if !conflicted && residual != 0 {
        let last_digit = 10u128.pow(u32::from(places - total.value.decimal_places));
        if !check.last_digit || residual.unsigned_abs() > last_digit { return Err(footing()); }
    }
    Ok(ReproducedIdentity {
        unit: total.unit.clone(), support: total.support.clone(), total: total.value,
        sum: ExactDecimal { coefficient: sum, decimal_places: places },
        residual: ExactDecimal { coefficient: residual, decimal_places: places },
        check, conflicted,
    })
}

/// Authenticate the complete filing/manifest/terms and independently pinned
/// recipe, then extract and reproduce all selected cells atomically.
pub fn reproduce_filing(
    manifest_bytes: &[u8], filing_bytes: &[u8], terms_bytes: &[u8], recipe_bytes: &[u8],
    expected_recipe_digest: Digest32, as_of: CivilDate,
) -> Result<ReproductionReport, SnapshotRefusal> {
    if manifest_bytes.is_empty() || manifest_bytes.len() > super::MAX_MANIFEST_BYTES
        || filing_bytes.is_empty() || filing_bytes.len() > MAX_FILING_BYTES
        || terms_bytes.is_empty() || terms_bytes.len() > MAX_TERMS_BYTES
        || recipe_bytes.is_empty() || recipe_bytes.len() > MAX_RECIPE_BYTES
        || !(1..=9999).contains(&as_of.year())
    { return Err(invalid("reproduction input is empty or exceeds a supported bound")); }
    let recipe_digest = Digest32::blake3(recipe_bytes);
    if recipe_digest != expected_recipe_digest { return Err(digest_mismatch()); }
    let recipe = parse_json(std::str::from_utf8(recipe_bytes)
        .map_err(|_| invalid("reproduction recipe must be UTF-8"))?)
        .map_err(|_| invalid("reproduction recipe is malformed"))?;
    let root = object(&recipe)?;
    keys(root, &["schema", "manifest_digest", "document_blake3", "document_sha256",
        "issuer_cik", "accession", "filed", "form", "document_url", "cells", "identities", "residuals"])?;
    if string(root, "schema")? != "fdcare.edgar-reproduction/1" {
        return Err(invalid("unsupported reproduction recipe schema"));
    }
    let manifest = SourceManifest::from_json_line(std::str::from_utf8(manifest_bytes)
        .map_err(|_| invalid("reproduction manifest must be UTF-8"))?)?;
    if digest(root, "manifest_digest")? != manifest.canonical_digest()
        || digest(root, "document_blake3")? != Digest32::blake3(filing_bytes)
        || string(root, "document_sha256")? != Sha256::digest(filing_bytes).to_hex()
    { return Err(digest_mismatch()); }
    let (cik, captured_date, endpoint) = manifest_profile(&manifest, filing_bytes, as_of)?;
    if Sha256::digest(terms_bytes) != manifest.terms_sha256
        || manifest.rights.terms != TermsStatus::Confirmed(Digest32::blake3(terms_bytes))
    {
        return Err(SnapshotRefusal::terms_drift_quarantined(Some(manifest.source_id.clone()),
            "retained terms bytes differ from the pinned source terms"));
    }
    let accession = string(root, "accession")?.to_owned();
    let form = string(root, "form")?.to_owned();
    let document_url = string(root, "document_url")?.to_owned();
    let filed = date(string(root, "filed")?)?;
    if !accession_valid(&accession) || integer(root, "issuer_cik")? != i64::from(cik)
        || !matches!(form.as_str(), "8-K" | "8-K/A" | "10-K" | "10-K/A" | "10-Q" | "10-Q/A")
        || filed > captured_date || filed > as_of
        || endpoint.is_some_and(|endpoint| endpoint != document_url)
    { return Err(invalid("filing recipe issuer, accession, date or URL is inconsistent")); }
    let prefix = format!("https://www.sec.gov/Archives/edgar/data/{cik}/{}/", accession.replace('-', ""));
    let Some(filename) = document_url.strip_prefix(&prefix) else {
        return Err(invalid("filing URL does not match the SEC issuer and accession"));
    };
    if filename.is_empty() || filename.len() > 180 || filename.contains("..")
        || !filename.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        || !(filename.ends_with(".htm") || filename.ends_with(".html"))
    { return Err(invalid("unsupported SEC HTML filing URL")); }
    let filing = std::str::from_utf8(filing_bytes).map_err(|_| invalid("filing must be UTF-8 HTML"))?;
    let ranges = cell_ranges(filing)?;
    let rows = array(root, "cells")?;
    if rows.is_empty() || rows.len() > MAX_CELLS { return Err(invalid("invalid selected cell count")); }
    let adapter_digest = Digest32::blake3(include_bytes!("reproduce.rs"));
    let mut cells = BTreeMap::new();
    let mut selected_ranges = BTreeSet::new();
    for row in rows {
        let fields = object(row)?;
        keys(fields, &["id", "start", "end", "cell_blake3", "context_start", "context_end",
            "context_blake3", "unit", "support", "period_start", "period_end", "comparable_base_year"])?;
        let id = identifier(fields, "id")?;
        let start = index(fields, "start")?;
        let end = index(fields, "end")?;
        let context_start = index(fields, "context_start")?;
        let context_end = index(fields, "context_end")?;
        if !ranges.contains(&(start, end)) || !ranges.contains(&(context_start, context_end))
            || (start, end) == (context_start, context_end) || !selected_ranges.insert((start, end))
            || end - start > MAX_CELL_BYTES || context_end - context_start > MAX_CELL_BYTES
        { return Err(invalid("recipe range is not a distinct complete table cell")); }
        let raw_cell = &filing_bytes[start..end];
        let raw_context = &filing_bytes[context_start..context_end];
        let cell_digest = Digest32::blake3(raw_cell);
        let context_digest = Digest32::blake3(raw_context);
        if cell_digest != digest(fields, "cell_blake3")? || context_digest != digest(fields, "context_blake3")? {
            return Err(digest_mismatch());
        }
        let (context_text, _) = cell_text(&filing[context_start..context_end], Part::Label)?;
        if context_text.trim().is_empty() || context_text.len() > 4096 {
            return Err(invalid("filing context label is absent or too long"));
        }
        let unit = string(fields, "unit")?.to_owned();
        let (raw_text, value) = figure(&filing[start..end], &unit)?;
        let support = identifier(fields, "support")?;
        let period_start = match fields.get("period_start") {
            Some(JsonValue::Null) => None,
            Some(JsonValue::Str(raw)) => Some(date(raw)?),
            _ => return Err(invalid("invalid filing period start")),
        };
        let period_end = date(string(fields, "period_end")?)?;
        let comparable_base_year = match fields.get("comparable_base_year") {
            Some(JsonValue::Null) => None,
            Some(JsonValue::Int(year)) if (1..=9999).contains(year) => Some(*year as i16),
            _ => return Err(invalid("invalid comparable base year")),
        };
        if period_end > filed || period_start.is_some_and(|start| start > period_end)
            || comparable_base_year.is_some_and(|year| year > filed.year())
        { return Err(invalid("filing period or comparable base follows the filing date")); }
        let mut extraction = Vec::from(b"fdcare:edgar-pinned-cell:v1\0".as_slice());
        extraction.extend_from_slice(manifest.canonical_digest().as_bytes());
        extraction.extend_from_slice(recipe_digest.as_bytes());
        extraction.extend_from_slice(adapter_digest.as_bytes());
        extraction.extend_from_slice(cell_digest.as_bytes());
        extraction.extend_from_slice(context_digest.as_bytes());
        extraction.extend_from_slice(id.as_bytes());
        let cell = ExtractedCell { id: id.clone(), start, end, context_start, context_end,
            raw_text, context_text, unit, support, period_start, period_end, comparable_base_year,
            value, cell_digest, context_digest, extraction_digest: Digest32::blake3(&extraction) };
        if cells.insert(id, cell).is_some() { return Err(invalid("duplicate selected cell identifier")); }
    }
    let checks = parse_checks(array(root, "identities")?, false)?;
    let residual_checks = parse_checks(array(root, "residuals")?, true)?;
    if checks.is_empty() { return Err(invalid("recipe must reproduce at least one identity")); }
    let mut result_ids = BTreeSet::new();
    for check in checks.iter().chain(residual_checks.iter()) {
        if cells.contains_key(&check.id) || !result_ids.insert(check.id.clone()) {
            return Err(invalid("reproduction result identifiers overlap source cells or each other"));
        }
    }
    let identities = checks.into_iter().map(|check| evaluate(check, &cells, false)).collect::<Result<_, _>>()?;
    let residuals = residual_checks.into_iter().map(|check| evaluate(check, &cells, true)).collect::<Result<_, _>>()?;
    Ok(ReproductionReport { manifest, recipe_digest, adapter_digest, as_of, cik, accession,
        filed, form, document_url, cells: cells.into_values().collect(), identities, residuals })
}

#[derive(Debug)]
pub(super) struct HtmlTag<'a> {
    pub(super) name: String,
    pub(super) closing: bool,
    pub(super) self_closing: bool,
    pub(super) attributes: &'a str,
    pub(super) end: usize,
}

/// Read one tag without interpreting `<` or `>` inside quoted attributes.
pub(super) fn html_tag(input: &str, start: usize) -> Result<HtmlTag<'_>, SnapshotRefusal> {
    let bytes = input.as_bytes();
    let mut at = start + 1;
    let closing = bytes.get(at) == Some(&b'/');
    if closing { at += 1; }
    let name_start = at;
    while bytes.get(at).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b':' || *b == b'-') { at += 1; }
    if at == name_start { return Err(invalid("unsupported or malformed HTML tag")); }
    let name = input[name_start..at].to_ascii_lowercase();
    let attributes_start = at;
    let mut quote = None;
    while at < bytes.len() {
        match (quote, bytes[at]) {
            (Some(q), b) if q == b => quote = None,
            (None, b'\'' | b'"') => quote = Some(bytes[at]),
            (None, b'>') => {
                let attributes = input[attributes_start..at].trim();
                let self_closing = attributes.ends_with('/');
                return Ok(HtmlTag { name, closing, self_closing,
                    attributes: if self_closing { attributes[..attributes.len()-1].trim() } else { attributes },
                    end: at + 1 });
            }
            (None, b'<') => return Err(invalid("nested HTML tag opener")),
            _ => {}
        }
        at += 1;
        if at - start > MAX_CELL_BYTES { return Err(invalid("HTML tag exceeds the supported bound")); }
    }
    Err(invalid("unterminated HTML tag"))
}

/// External identifiers may contain `>` and tag-shaped bytes. Skip the whole
/// quoted declaration; internal DTD subsets are outside this HTML profile.
fn doctype_end(input: &str, start: usize) -> Result<usize, SnapshotRefusal> {
    let mut quote = None;
    for (offset, byte) in input.as_bytes()[start + 9..].iter().copied().enumerate() {
        match (quote, byte) {
            (Some(q), b) if q == b => quote = None,
            (None, b'\'' | b'"') => quote = Some(byte),
            (None, b'>') => return Ok(start + 9 + offset + 1),
            (None, b'<' | b'[' | b']') => return Err(invalid("unsupported HTML doctype declaration")),
            _ => {}
        }
        if offset > MAX_CELL_BYTES { return Err(invalid("HTML declaration exceeds the supported bound")); }
    }
    Err(invalid("unterminated HTML doctype declaration"))
}

/// One table of a filing, with the complete cells a browser would show, row by row.
pub(super) struct Table {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) rows: Vec<Vec<(usize, usize)>>,
}

struct OpenTable {
    index: usize,
    /// The table, or the row group that is open, is not displayed.
    hidden: bool,
    hidden_group: bool,
    in_row: bool,
    cell: Option<(usize, String)>,
}

/// The value of one attribute as a browser reads it: the first of a repeated name, quoted or not.
pub(super) fn attribute<'a>(raw: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = raw;
    loop {
        rest = rest.trim_start_matches(|ch: char| ch.is_ascii_whitespace() || ch == '/');
        let first = rest.chars().next()?.len_utf8();
        let end = rest[first..].find(|ch: char| ch.is_ascii_whitespace() || matches!(ch, '=' | '/'))
            .map_or(rest.len(), |at| at + first);
        let key = &rest[..end];
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            (value, rest) = match after.chars().next() {
                Some(quote @ ('"' | '\'')) => after[1..].split_once(quote).unwrap_or((&after[1..], "")),
                _ => after.split_at(after.find(|ch: char| ch.is_ascii_whitespace()).unwrap_or(after.len())),
            };
        }
        if key.eq_ignore_ascii_case(name) { return Some(value); }
    }
}

/// Whether an element takes itself and its contents off the page. A comment or an escape in a style can
/// spell anything, so it counts as hiding.
fn hides(attributes: &str) -> bool {
    if attribute(attributes, "hidden").is_some() { return true; }
    let style: String = attribute(attributes, "style").unwrap_or("")
        .chars().filter(|ch| !ch.is_ascii_whitespace()).map(|ch| ch.to_ascii_lowercase()).collect();
    ["display:none", "visibility:hidden", "visibility:collapse", "/*", "\\"].iter().any(|part| style.contains(part))
}

/// Index actual explicit cells once. Raw-text elements, comments and anything that is not displayed
/// never contribute cell locations; optional/implicit HTML cell closures are refused as selectors
/// instead of guessed. Nested tables keep their own row/cell state.
pub(super) fn tables(input: &str) -> Result<Vec<Table>, SnapshotRefusal> {
    let mut found: Vec<Table> = Vec::new();
    let mut open: Vec<OpenTable> = Vec::new();
    // The outermost hidden element around the current position, and how many of its name are open.
    let mut hidden: Option<(String, usize)> = None;
    let mut count = 0;
    let mut raw: Option<(String, usize)> = None;
    // SEC serves inline XBRL with an XML declaration, which HTML reads as a comment.
    let mut at = if input.starts_with("<?xml") {
        input.find('>').ok_or_else(|| invalid("unterminated XML declaration"))? + 1
    } else { 0 };
    while at < input.len() {
        if input.as_bytes()[at] != b'<' { at += 1; continue; }
        if let Some((name, from)) = &raw {
            let ending = format!("</{name}");
            if !input[at..].get(..ending.len()).is_some_and(|v| v.eq_ignore_ascii_case(&ending)) {
                at += 1; continue;
            }
            let tag = html_tag(input, at)?;
            if tag.closing && tag.name == *name {
                let body = input[*from..at].to_ascii_lowercase();
                // A comment inside a script can move its end, and a style sheet can hide a table.
                if matches!(name.as_str(), "script" | "noscript") && body.contains("<!--")
                    || name == "style" && ["display", "visibility", "content", "\\"].iter().any(|word| body.contains(word))
                { return Err(invalid("a script or style sheet that can change what the filing shows")); }
                raw = None;
            }
            at = tag.end; continue;
        }
        if input[at..].starts_with("<!--") {
            let end = input[at + 4..].find("-->").ok_or_else(|| invalid("unterminated HTML comment"))?;
            at += 4 + end + 3; continue;
        }
        if input[at..].get(..9).is_some_and(|v| v.eq_ignore_ascii_case("<!doctype")) {
            at = doctype_end(input, at)?;
            continue;
        }
        let tag = html_tag(input, at)?;
        if let Some((name, depth)) = &mut hidden && *name == tag.name {
            if tag.closing { *depth -= 1; } else { *depth += 1; }
            if *depth == 0 { hidden = None; }
        }
        match (tag.name.as_str(), tag.closing) {
            // sec.gov adds its own scripts around the filings it serves. One outside every table is
            // skipped as the raw text it is; inside a table it could be part of a figure.
            ("script" | "noscript", false) if open.is_empty() => raw = Some((tag.name.clone(), tag.end)),
            // Stateful browser parsing is deliberately outside this profile, and plaintext consumes the
            // remainder.
            ("script" | "plaintext" | "noscript" | "select" | "template" | "frameset" | "frame" | "svg" | "math", false) => {
                return Err(invalid("executable or ambiguous HTML parsing context is unsupported"));
            }
            ("style" | "textarea" | "title" | "xmp" | "iframe" | "noembed" | "noframes", false) => {
                raw = Some((tag.name.clone(), tag.end));
            }
            ("table", false) if !tag.self_closing => {
                if open.len() >= 64 { return Err(invalid("HTML table nesting exceeds the supported bound")); }
                // A selected outer cell may not contain a nested table.
                if let Some(outer) = open.last_mut() { outer.cell = None; }
                let hidden = hidden.is_some() || hides(tag.attributes)
                    || open.last().is_some_and(|outer| outer.hidden || outer.hidden_group || !outer.in_row);
                open.push(OpenTable { index: found.len(), hidden, hidden_group: false, in_row: false, cell: None });
                found.push(Table { start: at, end: input.len(), rows: Vec::new() });
            }
            ("table", true) => if let Some(table) = open.pop() { found[table.index].end = tag.end; },
            ("thead" | "tbody" | "tfoot", _) => if let Some(table) = open.last_mut() {
                table.hidden_group = !tag.closing && hides(tag.attributes);
                (table.in_row, table.cell) = (false, None);
            },
            ("tr", closing) => if let Some(table) = open.last_mut() {
                table.in_row = !closing && !table.hidden && !table.hidden_group && !hides(tag.attributes);
                table.cell = None;
                if table.in_row { found[table.index].rows.push(Vec::new()); }
            },
            ("td" | "th", false) if !tag.self_closing => if let Some(table) = open.last_mut() {
                let unseen = hides(tag.attributes);
                table.cell = (table.in_row && !unseen).then(|| (at, tag.name.clone()));
                if unseen && hidden.is_none() { hidden = Some((tag.name.clone(), 1)); }
            },
            ("td" | "th", true) => {
                if let Some(table) = open.last_mut()
                    && let Some((start, name)) = table.cell.take()
                    && name == tag.name
                    && let Some(row) = found[table.index].rows.last_mut()
                {
                    count += 1;
                    if count > 100_000 { return Err(invalid("too many HTML table cells")); }
                    row.push((start, tag.end));
                }
            }
            (name, false) if hidden.is_none() && hides(tag.attributes)
                && !matches!(name, "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input" | "link"
                    | "meta" | "source" | "track" | "wbr") =>
            {
                hidden = Some((tag.name.clone(), 1));
            }
            _ => {}
        }
        at = tag.end;
    }
    Ok(found)
}

fn cell_ranges(input: &str) -> Result<BTreeSet<(usize, usize)>, SnapshotRefusal> {
    Ok(tables(input)?.into_iter().flat_map(|table| table.rows).flatten().collect())
}

/// What a selected cell is read as. A label may carry a raised footnote mark or a line break. In a
/// number either could change the figure.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part { Number, Label }

fn entities(input: &str, out: &mut String) -> Result<(), SnapshotRefusal> {
    let mut rest = input;
    while let Some(index) = rest.find('&') {
        out.push_str(&rest[..index]);
        rest = &rest[index + 1..];
        let end = rest.find(';').filter(|end| *end <= 12)
            .ok_or_else(|| invalid("ambiguous HTML entity in a selected cell"))?;
        let entity = &rest[..end];
        let ch = match entity {
            "nbsp" => ' ', "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'',
            _ => {
                let number = if let Some(hex) = entity.strip_prefix("#x").or_else(|| entity.strip_prefix("#X")) {
                    u32::from_str_radix(hex, 16).ok()
                } else if let Some(dec) = entity.strip_prefix('#') { dec.parse::<u32>().ok() } else { None };
                match number.and_then(char::from_u32) {
                    Some('\u{a0}') => ' ',
                    // Dashes and curly quotes, which labels use. No number contains one.
                    Some(ch @ ('\u{2013}' | '\u{2014}' | '\u{2018}'..='\u{201d}')) => ch,
                    Some(ch) if ch.is_ascii_graphic() || ch == ' ' => ch,
                    _ => return Err(invalid("unsupported HTML entity in a selected cell")),
                }
            }
        };
        out.push(ch); rest = &rest[end + 1..];
    }
    out.push_str(rest);
    Ok(())
}

/// Text and background colour, as inherited so far.
#[derive(Clone, Copy)]
struct Look { text: [u8; 3], background: [u8; 3] }

impl Look {
    /// Text in nearly the colour of its background is on the page but not to be seen.
    fn visible(self) -> bool {
        self.text.iter().zip(self.background).any(|(a, b)| a.abs_diff(b) >= 64)
    }
}

fn colour(value: &str) -> Option<[u8; 3]> {
    let digits = value.strip_prefix('#').filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let channel = |at: usize| match digits.len() {
        6 => u8::from_str_radix(&digits[2 * at..2 * at + 2], 16).ok(),
        3 => u8::from_str_radix(&digits[at..at + 1], 16).ok().map(|digit| digit * 17),
        _ => None,
    };
    Some([channel(0)?, channel(1)?, channel(2)?])
}

/// A plain decimal between two whole bounds: no expressions, escapes or scientific notation.
fn between(number: &str, least: i128, most: i128) -> bool {
    let (sign, digits) = number.strip_prefix('-').map_or((1, number), |digits| (-1, digits));
    digits.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && parse_decimal(digits).is_ok_and(|n| {
            let scale = 10i128.pow(u32::from(n.decimal_places));
            (least * scale..=most * scale).contains(&(n.coefficient * sign))
        })
}

/// A CSS length in `pt` or `px`, or a bare zero.
fn length(value: &str, least: i128, most: i128) -> bool {
    match value.strip_suffix("pt").or_else(|| value.strip_suffix("px")) {
        Some(number) => between(number, least, most),
        None => value == "0" && least <= 0,
    }
}

fn presentation_attributes(raw: &str, part: Part, look: &mut Look) -> Result<(), SnapshotRefusal> {
    let mut rest = raw;
    let mut names = BTreeSet::new();
    while !rest.trim().is_empty() {
        rest = rest.trim_start();
        let end = rest.find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')).unwrap_or(rest.len());
        if end == 0 { return Err(invalid("malformed selected-cell attribute")); }
        let name = rest[..end].to_ascii_lowercase();
        if !names.insert(name.clone()) { return Err(invalid("duplicate selected-cell attribute")); }
        rest = rest[end..].trim_start();
        rest = rest.strip_prefix('=').ok_or_else(|| invalid("unquoted or boolean selected-cell attribute"))?.trim_start();
        let quote = rest.as_bytes().first().copied().filter(|b| matches!(b, b'\'' | b'"'))
            .ok_or_else(|| invalid("selected-cell attributes must be quoted"))?;
        rest = &rest[1..];
        let end = rest.find(char::from(quote)).ok_or_else(|| invalid("unterminated selected-cell attribute"))?;
        let value = &rest[..end];
        if value.contains(['<', '>', '&', '\n', '\r']) {
            return Err(invalid("ambiguous selected-cell attribute value"));
        }
        let valid = match name.as_str() {
            "align" => matches!(value.to_ascii_lowercase().as_str(), "left" | "right" | "center"),
            "valign" => matches!(value.to_ascii_lowercase().as_str(), "top" | "middle" | "bottom" | "baseline"),
            "colspan" | "rowspan" => value.parse::<u16>().is_ok_and(|n| (1..=1000).contains(&n)),
            "style" => safe_style(value, part, look),
            _ => false,
        };
        if !valid { return Err(invalid("unsupported or potentially hidden selected-cell presentation")); }
        rest = &rest[end + 1..];
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return Err(invalid("selected-cell attributes require separators"));
        }
    }
    Ok(())
}

/// The style properties filings use in figures, each with the values that leave the text where it is
/// and legible. Anything else refuses.
fn safe_style(raw: &str, part: Part, look: &mut Look) -> bool {
    let mut seen = BTreeSet::new();
    raw.split(';').filter(|part| !part.trim().is_empty()).all(|property| {
        let Some((key, value)) = property.split_once(':') else { return false; };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().to_ascii_lowercase();
        if !seen.insert(key.clone()) { return false; }
        let label = part == Part::Label;
        match key.as_str() {
            "text-align" => matches!(value.as_str(), "left" | "right" | "center"),
            "vertical-align" => matches!(value.as_str(), "top" | "middle" | "bottom" | "baseline"),
            "font-weight" => matches!(value.as_str(), "normal" | "bold" | "100" | "200" | "300" | "400" | "500" | "600" | "700" | "800" | "900"),
            "font-style" => matches!(value.as_str(), "normal" | "italic"),
            "white-space" => matches!(value.as_str(), "normal" | "nowrap"),
            "text-decoration" => matches!(value.as_str(), "none" | "underline"),
            "font-family" => !value.is_empty() && value.len() <= 128 && value.bytes().all(|b| b.is_ascii_alphabetic() || matches!(b, b' ' | b'-' | b',' | b'\'' | b'"')),
            "font-size" => length(&value, 1, 200),
            "line-height" => value.strip_suffix('%').map_or_else(|| length(&value, 1, 200), |percent| between(percent, 50, 400)),
            "color" => colour(&value).is_some_and(|text| { look.text = text; true }),
            "background-color" => colour(&value).is_some_and(|background| { look.background = background; true }),
            "padding" | "margin" => (1..=4).contains(&value.split_ascii_whitespace().count())
                && value.split_ascii_whitespace().all(|side| length(side, 0, 200)),
            "padding-left" | "padding-right" | "padding-top" | "padding-bottom"
            | "margin-left" | "margin-right" | "margin-top" | "margin-bottom" => length(&value, 0, 200),
            "border" | "border-left" | "border-right" | "border-top" | "border-bottom" => {
                !value.is_empty() && value.split_ascii_whitespace().all(|word| {
                    matches!(word, "none" | "solid" | "double" | "dashed" | "dotted")
                        || length(word, 0, 20) || colour(word).is_some()
                })
            }
            "text-indent" => length(&value, if label { -200 } else { 0 }, 200),
            "position" => label && value == "relative",
            "top" | "bottom" => label && length(&value, -20, 20),
            _ => false,
        }
    })
}

/// The scale an inline-XBRL figure is tagged with, as a power of ten.
fn tagged_scale(raw: &str) -> Result<i64, SnapshotRefusal> {
    if raw.contains(['<', '>']) || attribute(raw, "style").is_some() || attribute(raw, "xsi:nil").is_some()
        || !matches!(attribute(raw, "format"), None | Some("ixt:num-dot-decimal" | "ixt:numdotdecimal"))
    {
        return Err(invalid("an inline-XBRL figure in an unsupported form"));
    }
    match attribute(raw, "scale") {
        None => Ok(0),
        Some(scale) => scale.parse().map_err(|_| invalid("malformed inline-XBRL scale")),
    }
}

/// The text of one selected cell, and the scale its filer tagged it with when it is inline XBRL.
/// Blocks and line breaks read as a space, so two printed lines never run into one number.
pub(super) fn cell_text(input: &str, part: Part) -> Result<(String, Option<i64>), SnapshotRefusal> {
    let mut out = String::new();
    let mut scale = None;
    let mut stack: Vec<(String, Look)> = Vec::new();
    let mut at = 0;
    while at < input.len() {
        if input.as_bytes()[at] == b'<' {
            let tag = html_tag(input, at)?;
            let name = tag.name.as_str();
            at = tag.end;
            if part == Part::Label && name == "br" && !stack.is_empty() { out.push(' '); continue; }
            let figure = part == Part::Number && name == "ix:nonfraction";
            let label = part == Part::Label && name == "sup";
            if !matches!(name, "td" | "th" | "div" | "p" | "span" | "b" | "strong" | "i" | "em" | "font") && !figure && !label
                || tag.self_closing
            { return Err(invalid("unsupported markup in a selected filing cell")); }
            if matches!(name, "div" | "p") { out.push(' '); }
            if tag.closing {
                if !tag.attributes.is_empty() || stack.pop().is_none_or(|(open, _)| open != name) {
                    return Err(invalid("unbalanced selected-cell markup"));
                }
            } else {
                let cell = matches!(name, "td" | "th");
                if stack.is_empty() != cell || stack.len() >= 32
                { return Err(invalid("nested or excessively deep selected-cell markup")); }
                let mut look = stack.last().map_or(Look { text: [0; 3], background: [255; 3] }, |(_, look)| *look);
                if figure {
                    if scale.replace(tagged_scale(tag.attributes)?).is_some() {
                        return Err(invalid("two inline-XBRL figures in one cell"));
                    }
                } else {
                    presentation_attributes(tag.attributes, part, &mut look)?;
                }
                stack.push((tag.name, look));
            }
        } else {
            let Some((_, look)) = stack.last() else { return Err(invalid("text outside the selected cell")); };
            let end = input[at..].find('<').map_or(input.len(), |offset| at + offset);
            let from = out.len();
            entities(&input[at..end], &mut out)?;
            if !look.visible() && !out[from..].trim().is_empty() {
                return Err(invalid("text in the colour of its background"));
            }
            at = end;
        }
    }
    if !stack.is_empty() || out.chars().any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r')) {
        return Err(invalid("invalid selected-cell text"));
    }
    Ok((out.trim().to_owned(), scale))
}

/// The power of ten a unit stands for, or `None` for a unit this reader does not know.
pub(super) fn unit_scale(unit: &str) -> Option<i64> {
    match unit {
        "USD" | "count" => Some(0),
        // A filer tags 64.4% as 0.644, printed two places up.
        "percent" => Some(-2),
        "USD_thousands" => Some(3),
        "USD_millions" => Some(6),
        "USD_billions" => Some(9),
        _ => None,
    }
}

/// Read a number cell in the unit its recipe declares.
pub(super) fn figure(cell: &str, unit: &str) -> Result<(String, ExactDecimal), SnapshotRefusal> {
    let (raw_text, tagged) = cell_text(cell, Part::Number)?;
    let value = if unit == "percent" { parse_percent(&raw_text)? } else { parse_decimal(&raw_text)? };
    let scale = unit_scale(unit).ok_or_else(|| invalid("unsupported or ambiguous filing unit"))?;
    if tagged.is_some_and(|tagged| tagged != scale) {
        return Err(invalid("the filing tags this figure in another scale than the recipe's unit"));
    }
    if unit == "count" && (raw_text.contains('$') || value.decimal_places != 0 || value.coefficient < 0) {
        return Err(invalid("a count is a whole number without a sign or a currency"));
    }
    Ok((raw_text, value))
}

#[cfg(test)]
mod fuzz {
    use super::*;

    /// Pieces a filing can contain, and ones it should not.
    const PIECES: [&str; 40] = [
        "<table>", "</table>", "<tr>", "</tr>", "<td>", "</td>", "<th>", "</th>", "<td colspan=\"2\">",
        "<td style=\"text-align:right\">", "<td/>", "<TD>", "<span>", "</span>", "<!--", "-->", "<!DOCTYPE html>",
        "<!doctype", "<style>", "</style>", "</styl", "<title>", "</title>", "<script>", "<", ">", "</", "\"", "'",
        "=", "&amp;", "&#160;", "&#x;", "&", "1,234", "$", "(5)", "\u{a0}", "é", "\u{1f600}",
    ];

    /// Every range the scanner reports is a cell of the text it was given, whatever that text is, and
    /// neither it nor the cell reader panics.
    #[test]
    fn edgar_table_reader_survives_any_markup() {
        // SplitMix64 with a fixed seed: the same documents on every machine.
        let mut state = 0x6564_6761_725f_3432_u64;
        let mut next = |bound: usize| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            usize::try_from((z ^ (z >> 31)) % bound as u64).expect("small")
        };
        let (mut accepted, mut refused, mut cells, mut read) = (0, 0, 0, 0);
        for round in 0..20_000 {
            // Half the documents start as a sound table, so the deeper states are reached too.
            let mut text = String::new();
            if round % 2 == 0 {
                text.push_str("<table><tr><th>Revenue</th><td>1,234</td></tr>");
            }
            for _ in 0..next(24) {
                text.push_str(PIECES[next(PIECES.len())]);
            }
            if round % 3 == 0 {
                let mut cut = next(text.len() + 1);
                while !text.is_char_boundary(cut) { cut -= 1; }
                text.truncate(cut);
            }
            match cell_ranges(&text) {
                Ok(ranges) => {
                    accepted += 1;
                    for (start, end) in ranges {
                        cells += 1;
                        let cell = text.get(start..end).expect("a range inside the document");
                        let lower = cell.to_ascii_lowercase();
                        assert!(lower.starts_with("<td") || lower.starts_with("<th"), "{text:?}: {cell:?}");
                        assert!(lower.ends_with('>'), "{text:?}: {cell:?}");
                        read += usize::from(cell_text(cell, Part::Number).is_ok() && cell_text(cell, Part::Label).is_ok());
                    }
                }
                Err(refusal) => {
                    assert_eq!(refusal.code_num, 251, "{text:?}");
                    refused += 1;
                }
            }
            let _ = (cell_text(&text, Part::Number), cell_text(&text, Part::Label));
        }
        // Both outcomes and both readers have to be reached often, or the run shows nothing.
        assert!(accepted > 1_000 && refused > 1_000, "accepted {accepted}, refused {refused}");
        assert!(cells > 1_000 && read > 1_000, "cells {cells}, read {read}");
    }
}
