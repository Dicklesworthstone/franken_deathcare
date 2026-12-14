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
//! `filed`, `form`, and `document_url` describe one SCI or Carriage filing.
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
//! row, not substrings, attributes, comments or script/style contents. The context
//! cell retains the source label. Simple inline tags and a conservative set of
//! presentation attributes are accepted; scripts, links, hidden content, classes,
//! IDs, unknown styles, footnotes in numeric cells, and ambiguous entities refuse.
//! There is no claim that a pinned context proves the recipe's interpretation.
//!
//! Units are exactly `USD`, `USD_thousands`, `USD_millions`, or `USD_billions`;
//! no implicit conversion occurs. An instant has `period_start:null`. A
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

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, detail)
}

fn digest_mismatch() -> SnapshotRefusal {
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

fn keys(fields: &BTreeMap<String, JsonValue>, names: &[&str]) -> Result<(), SnapshotRefusal> {
    if fields.len() != names.len() || names.iter().any(|name| !fields.contains_key(*name)) {
        return Err(invalid("reproduction recipe has missing or unsupported fields"));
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

fn identifier(fields: &BTreeMap<String, JsonValue>, name: &str) -> Result<String, SnapshotRefusal> {
    let value = string(fields, name)?;
    if !token(value, 128) {
        return Err(invalid("invalid reproduction identifier"));
    }
    Ok(value.to_owned())
}

fn array<'a>(fields: &'a BTreeMap<String, JsonValue>, name: &str)
    -> Result<&'a [JsonValue], SnapshotRefusal>
{
    fields.get(name).and_then(JsonValue::as_array)
        .ok_or_else(|| invalid("reproduction array expected"))
}

fn index(fields: &BTreeMap<String, JsonValue>, name: &str) -> Result<usize, SnapshotRefusal> {
    usize::try_from(integer(fields, name)?)
        .map_err(|_| invalid("negative or overflowing filing byte offset"))
}

/// Exact displayed coefficient in its declared USD unit, retaining trailing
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
        || filed > captured_date || filed > as_of || document_url != endpoint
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
        let raw_text = cell_text(&filing[start..end])?;
        let context_text = cell_text(&filing[context_start..context_end])?;
        if context_text.trim().is_empty() || context_text.len() > 4096 {
            return Err(invalid("filing context label is absent or too long"));
        }
        let value = parse_decimal(&raw_text)?;
        let unit = string(fields, "unit")?.to_owned();
        if !matches!(unit.as_str(), "USD" | "USD_thousands" | "USD_millions" | "USD_billions") {
            return Err(invalid("unsupported or ambiguous filing unit"));
        }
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
struct HtmlTag<'a> {
    name: String,
    closing: bool,
    self_closing: bool,
    attributes: &'a str,
    end: usize,
}

/// Read one tag without interpreting `<` or `>` inside quoted attributes.
fn html_tag(input: &str, start: usize) -> Result<HtmlTag<'_>, SnapshotRefusal> {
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

/// Index actual explicit cells once. Raw-text elements and comments never
/// contribute cell locations; optional/implicit HTML cell closures are refused
/// as selectors instead of guessed. Nested tables keep their own row/cell state.
fn cell_ranges(input: &str) -> Result<BTreeSet<(usize, usize)>, SnapshotRefusal> {
    let mut ranges = BTreeSet::new();
    let mut tables: Vec<(bool, Option<(usize, String)>)> = Vec::new();
    let mut at = 0;
    let mut raw: Option<String> = None;
    while at < input.len() {
        if input.as_bytes()[at] != b'<' { at += 1; continue; }
        if let Some(name) = &raw {
            let ending = format!("</{name}");
            if !input[at..].get(..ending.len()).is_some_and(|v| v.eq_ignore_ascii_case(&ending)) {
                at += 1; continue;
            }
            let tag = html_tag(input, at)?;
            if tag.closing && tag.name == *name { raw = None; }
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
        match (tag.name.as_str(), tag.closing) {
            // Stateful browser parsing is deliberately outside this profile.
            // Script double-escape rules cannot be reduced to the first
            // </script> byte sequence, and plaintext consumes the remainder.
            ("script" | "plaintext" | "noscript" | "select" | "template" | "frameset" | "frame" | "svg" | "math", false) => {
                return Err(invalid("executable or ambiguous HTML parsing context is unsupported"));
            }
            ("style" | "textarea" | "title" | "xmp" | "iframe" | "noembed" | "noframes", false) => {
                raw = Some(tag.name.clone());
            }
            ("table", false) if !tag.self_closing => {
                if tables.len() >= 64 { return Err(invalid("HTML table nesting exceeds the supported bound")); }
                // A selected outer cell may not contain a nested table.
                if let Some((_, active)) = tables.last_mut() { *active = None; }
                tables.push((false, None));
            }
            ("table", true) => { tables.pop(); }
            ("tr", false) => if let Some(state) = tables.last_mut() { *state = (true, None); },
            ("tr", true) => if let Some(state) = tables.last_mut() { *state = (false, None); },
            ("td" | "th", false) if !tag.self_closing => {
                if let Some((true, active)) = tables.last_mut() { *active = Some((at, tag.name.clone())); }
            }
            ("td" | "th", true) => {
                if let Some((true, active)) = tables.last_mut()
                    && let Some((start, name)) = active.take()
                    && name == tag.name
                {
                    if ranges.len() >= 100_000 { return Err(invalid("too many HTML table cells")); }
                    ranges.insert((start, tag.end));
                }
            }
            _ => {}
        }
        at = tag.end;
    }
    Ok(ranges)
}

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

fn presentation_attributes(raw: &str) -> Result<(), SnapshotRefusal> {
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
            "style" => safe_style(value),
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

fn safe_style(raw: &str) -> bool {
    let mut seen = BTreeSet::new();
    raw.split(';').filter(|part| !part.trim().is_empty()).all(|part| {
        let Some((key, value)) = part.split_once(':') else { return false; };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().to_ascii_lowercase();
        if !seen.insert(key.clone()) { return false; }
        match key.as_str() {
            "text-align" => matches!(value.as_str(), "left" | "right" | "center"),
            "vertical-align" => matches!(value.as_str(), "top" | "middle" | "bottom" | "baseline"),
            "font-weight" => matches!(value.as_str(), "normal" | "bold" | "100" | "200" | "300" | "400" | "500" | "600" | "700" | "800" | "900"),
            "font-style" => matches!(value.as_str(), "normal" | "italic"),
            "white-space" => matches!(value.as_str(), "normal" | "nowrap"),
            "font-family" => !value.is_empty() && value.len() <= 128 && value.bytes().all(|b| b.is_ascii_alphabetic() || matches!(b, b' ' | b'-' | b',' | b'\'' | b'"')),
            "font-size" | "padding-left" | "padding-right" | "padding-top" | "padding-bottom" => {
                let Some(number) = value.strip_suffix("pt").or_else(|| value.strip_suffix("px")) else { return false; };
                // Parse using the same exact grammar; no CSS expressions, escapes,
                // percentages, scientific notation or negative sizes.
                number.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                    && parse_decimal(number).is_ok_and(|n| {
                        let scale = 10i128.pow(u32::from(n.decimal_places));
                        let minimum = if key == "font-size" { scale } else { 0 };
                        n.coefficient >= minimum && n.coefficient <= 200 * scale
                    })
            }
            _ => false,
        }
    })
}

fn cell_text(input: &str) -> Result<String, SnapshotRefusal> {
    let mut out = String::new();
    let mut stack = Vec::new();
    let mut at = 0;
    while at < input.len() {
        if input.as_bytes()[at] == b'<' {
            let tag = html_tag(input, at)?;
            if !matches!(tag.name.as_str(), "td" | "th" | "span" | "b" | "strong" | "i" | "em" | "font")
                || tag.self_closing
            { return Err(invalid("unsupported markup in a selected filing cell")); }
            if tag.closing {
                if !tag.attributes.is_empty() || stack.pop().as_deref() != Some(tag.name.as_str()) {
                    return Err(invalid("unbalanced selected-cell markup"));
                }
            } else {
                if (stack.is_empty() && !matches!(tag.name.as_str(), "td" | "th"))
                    || (!stack.is_empty() && matches!(tag.name.as_str(), "td" | "th")) || stack.len() >= 32
                { return Err(invalid("nested or excessively deep selected-cell markup")); }
                presentation_attributes(tag.attributes)?;
                stack.push(tag.name);
            }
            at = tag.end;
        } else {
            if stack.is_empty() { return Err(invalid("text outside the selected cell")); }
            let end = input[at..].find('<').map_or(input.len(), |offset| at + offset);
            entities(&input[at..end], &mut out)?;
            at = end;
        }
    }
    if !stack.is_empty() || out.chars().any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r')) {
        return Err(invalid("invalid selected-cell text"));
    }
    Ok(out.trim().to_owned())
}
