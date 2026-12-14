//! Pinned extraction coverage over complete retained SEC reproduction bundles.
//!
//! A corpus recipe independently fixes its complete expected-cell denominator.
//! Every listed bundle is replayed at its original observation date before any
//! expected cell is selected. This is local extraction coverage, not a claim
//! about every cell in a filing, an independent witness, or GATE-PUB-01.
//!
//! The strict `fdcare.edgar-corpus/1` JSON object contains `id`, `bundles` (unique
//! canonical bundle digests), and `expected`. Each expected row has `id`,
//! `bundle_digest`, `cell_id`, `document_blake3`, `start`, `end`, `cell_digest`,
//! `context_digest`, `extraction_digest`, `value`, `unit`, `support`,
//! `period_start`, `period_end`, and `comparable_base_year`. Dates use YYYY-MM-DD;
//! the start and comparable base may be null. Values are canonical signed
//! decimals in their explicit USD unit, retaining displayed decimal precision.
//! No amounts, units, periods, comparable bases, or source clocks are inferred.
//!
//! Missing cells remain in the denominator. Every discrepancy is listed, and
//! repeated references or aliases of an original document byte range refuse.
//! Additional reproduced cells never count as successful expected cells. The
//! 95% comparison uses exact integer cross multiplication. A discrepancy or a
//! stale/conflicted input still returns exit 4 even when coverage reaches 95%.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fdcare_core::ids::Digest32;
use fdcare_core::rights::source_manifest::wire::{
    JsonValue, decode_source_rights_json, encode_source_rights_json, parse_json, push_json_str,
};
use fdcare_core::rights::{InputRole, LineageNode, OdblClass, SourceRights};

use crate::snapshot::SnapshotRefusal;

use super::archive::{MAX_REPORT_BYTES, replay_reproduction};
use super::reproduce::{MAX_CELL_BYTES, MAX_DECIMAL_PLACES, MAX_FILING_BYTES};

/// Matches the shared strict JSON parser's document ceiling.
pub const MAX_RECIPE_BYTES: usize = 1024 * 1024;
pub const MAX_EXPECTED_CELLS: usize = 1024;
pub const MAX_BUNDLES: usize = 32;
pub const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
const MAX_REPLAY_BYTES: usize = 128 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 32 * 1024;
const VALUE_FIELDS: [&str; 12] = [
    "document_blake3", "start", "end", "cell_digest", "context_digest",
    "extraction_digest", "value", "unit", "support", "period_start", "period_end",
    "comparable_base_year",
];
const EXPECTED_FIELDS: [&str; 15] = [
    "id", "bundle_digest", "cell_id", "document_blake3", "start", "end", "cell_digest",
    "context_digest", "extraction_digest", "value", "unit", "support", "period_start",
    "period_end", "comparable_base_year",
];

type Fields = BTreeMap<String, JsonValue>;
type OriginalCell = (Digest32, usize, usize);

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, detail)
}

fn digest_mismatch() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-235", code_num: 235, name: "DigestMismatch", exit_code: 8,
        fix: "verify the independent corpus recipe pin; never replace expected evidence in place",
        source_id: None, detail: "the corpus recipe differs from its independent pin".into(),
    }
}

fn fields(value: &JsonValue) -> Result<&Fields, SnapshotRefusal> {
    value.as_object().ok_or_else(|| invalid("corpus object expected"))
}

fn keys(value: &Fields, expected: &[&str]) -> Result<(), SnapshotRefusal> {
    if value.len() != expected.len() || expected.iter().any(|key| !value.contains_key(*key)) {
        return Err(invalid("corpus recipe has missing or unsupported fields"));
    }
    Ok(())
}

fn text<'a>(value: &'a Fields, key: &str) -> Result<&'a str, SnapshotRefusal> {
    value.get(key).and_then(JsonValue::as_str)
        .ok_or_else(|| invalid("corpus string field expected"))
}

fn identifier(value: &Fields, key: &str) -> Result<String, SnapshotRefusal> {
    let value = text(value, key)?;
    if !super::token(value, 128) { return Err(invalid("invalid corpus identifier")); }
    Ok(value.to_owned())
}

fn digest_text(raw: &str) -> Result<Digest32, SnapshotRefusal> {
    let digest = Digest32::from_hex(raw).map_err(|_| invalid("invalid corpus digest"))?;
    if digest.to_hex() != raw || digest == Digest32::from_bytes([0; 32]) {
        return Err(invalid("corpus digests require nonzero lowercase BLAKE3 pins"));
    }
    Ok(digest)
}

fn digest(value: &Fields, key: &str) -> Result<Digest32, SnapshotRefusal> {
    digest_text(text(value, key)?)
}

fn array<'a>(value: &'a Fields, key: &str) -> Result<&'a [JsonValue], SnapshotRefusal> {
    value.get(key).and_then(JsonValue::as_array)
        .ok_or_else(|| invalid("corpus array field expected"))
}

fn index(value: &Fields, key: &str) -> Result<usize, SnapshotRefusal> {
    value.get(key).and_then(JsonValue::as_i64).and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| invalid("corpus byte ranges require nonnegative exact integers"))
}

fn original(value: &Fields) -> Result<OriginalCell, SnapshotRefusal> {
    let start = index(value, "start")?;
    let end = index(value, "end")?;
    if start >= end || end > MAX_FILING_BYTES || end - start > MAX_CELL_BYTES {
        return Err(invalid("corpus original cell range exceeds the filing profile"));
    }
    Ok((digest(value, "document_blake3")?, start, end))
}

/// Validate the same coefficient and precision domain as ExactDecimal without
/// accepting source formatting, implicit rounding, or binary floating point.
fn canonical_decimal(raw: &str) -> Result<(), SnapshotRefusal> {
    if raw.is_empty() || raw.len() > 60 { return Err(invalid("invalid corpus exact decimal")); }
    let (sign, unsigned) = raw.strip_prefix('-').map_or(("", raw), |value| ("-", value));
    let mut parts = unsigned.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    if parts.next().is_some() || whole.is_empty()
        || (whole.len() > 1 && whole.starts_with('0'))
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.is_some_and(|value| value.is_empty()
            || value.len() > usize::from(MAX_DECIMAL_PLACES)
            || !value.bytes().all(|byte| byte.is_ascii_digit()))
    { return Err(invalid("corpus values require canonical signed decimal strings")); }
    let coefficient = format!("{sign}{whole}{}", fraction.unwrap_or(""))
        .parse::<i128>().map_err(|_| invalid("corpus exact decimal coefficient overflows"))?;
    if coefficient == 0 && !sign.is_empty() {
        return Err(invalid("corpus exact decimal cannot encode negative zero"));
    }
    Ok(())
}

fn values(value: &Fields) -> Result<Fields, SnapshotRefusal> {
    VALUE_FIELDS.iter().map(|key| {
        value.get(*key).cloned().map(|value| ((*key).to_owned(), value))
            .ok_or_else(|| invalid("corpus comparison metadata is incomplete"))
    }).collect()
}

struct ExpectedCell {
    id: String,
    bundle: Digest32,
    cell: String,
    values: Fields,
}

struct Recipe {
    id: String,
    pin: Digest32,
    bundles: BTreeSet<Digest32>,
    expected: Vec<ExpectedCell>,
}

fn recipe(bytes: &[u8], pin: Digest32) -> Result<Recipe, SnapshotRefusal> {
    if bytes.is_empty() || bytes.len() > MAX_RECIPE_BYTES {
        return Err(invalid("corpus recipe exceeds its byte bound"));
    }
    if Digest32::blake3(bytes) != pin { return Err(digest_mismatch()); }
    let parsed = parse_json(std::str::from_utf8(bytes)
        .map_err(|_| invalid("corpus recipe is not UTF-8"))?)
        .map_err(|_| invalid("corpus recipe is malformed bounded JSON"))?;
    let root = fields(&parsed)?;
    keys(root, &["schema", "id", "bundles", "expected"])?;
    if text(root, "schema")? != "fdcare.edgar-corpus/1" {
        return Err(invalid("unsupported corpus recipe schema"));
    }
    let id = identifier(root, "id")?;
    let bundle_rows = array(root, "bundles")?;
    if bundle_rows.is_empty() || bundle_rows.len() > MAX_BUNDLES {
        return Err(invalid("corpus bundle count exceeds its bound"));
    }
    let mut bundles = BTreeSet::new();
    for row in bundle_rows {
        let digest = digest_text(row.as_str().ok_or_else(|| invalid("corpus bundle pin expected"))?)?;
        if !bundles.insert(digest) { return Err(invalid("duplicate corpus bundle pin")); }
    }
    let rows = array(root, "expected")?;
    if rows.is_empty() || rows.len() > MAX_EXPECTED_CELLS {
        return Err(invalid("corpus expected-cell count exceeds its bound"));
    }
    let mut expected = Vec::with_capacity(rows.len());
    let mut ids = BTreeSet::new();
    let mut references = BTreeSet::new();
    let mut originals = BTreeSet::new();
    for row in rows {
        let value = fields(row)?;
        keys(value, &EXPECTED_FIELDS)?;
        let id = identifier(value, "id")?;
        let bundle = digest(value, "bundle_digest")?;
        let cell = identifier(value, "cell_id")?;
        if !bundles.contains(&bundle) || !ids.insert(id.clone())
            || !references.insert((bundle, cell.clone())) || !originals.insert(original(value)?)
        { return Err(invalid("corpus expected cells repeat or alias evidence, or name an unlisted bundle")); }
        for key in ["cell_digest", "context_digest", "extraction_digest"] { digest(value, key)?; }
        canonical_decimal(text(value, "value")?)?;
        if !matches!(text(value, "unit")?, "USD" | "USD_thousands" | "USD_millions" | "USD_billions") {
            return Err(invalid("unsupported corpus monetary unit"));
        }
        identifier(value, "support")?;
        let start = match value.get("period_start") {
            Some(JsonValue::Null) => None,
            Some(JsonValue::Str(raw)) => Some(super::date(raw)?),
            _ => return Err(invalid("invalid corpus period start")),
        };
        let end = super::date(text(value, "period_end")?)?;
        if start.is_some_and(|start| start > end) { return Err(invalid("corpus period is reversed")); }
        match value.get("comparable_base_year") {
            Some(JsonValue::Null) => {}
            Some(JsonValue::Int(year)) if (1..=9999).contains(year) => {}
            _ => return Err(invalid("invalid corpus comparable base year")),
        }
        expected.push(ExpectedCell { id, bundle, cell, values: values(value)? });
    }
    expected.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(Recipe { id, pin, bundles, expected })
}

struct VerifiedCell {
    original: OriginalCell,
    values: Fields,
}

struct VerifiedBundle {
    digest: Digest32,
    report_digest: Digest32,
    header: String,
    source: String,
    terms: String,
    rights: SourceRights,
    cells: BTreeMap<String, VerifiedCell>,
    checks: Vec<String>,
    exit: i32,
    stale: bool,
    conflicted: bool,
}

fn replay(root: &Path, pin: Digest32, budget: &mut usize) -> Result<VerifiedBundle, SnapshotRefusal> {
    let report = replay_reproduction(root, pin)?;
    let jsonl = report.to_jsonl();
    if jsonl.len() > MAX_REPORT_BYTES || jsonl.len() > MAX_REPLAY_BYTES.saturating_sub(*budget) {
        return Err(invalid("corpus replay reports exceed their combined byte bound"));
    }
    *budget += jsonl.len();
    let report_digest = Digest32::blake3(jsonl.as_bytes());
    let mut lines = jsonl.lines();
    let header = lines.next().ok_or_else(|| invalid("replayed corpus report has no header"))?;
    if header.len() > MAX_HEADER_BYTES { return Err(invalid("replayed corpus header exceeds its bound")); }
    let parsed = parse_json(header).map_err(|_| invalid("replayed corpus header is malformed"))?;
    let meta = fields(&parsed)?;
    if text(meta, "record")? != "reproduction"
        || text(meta, "schema")? != "fdcare.edgar-reproduction-read/1"
    { return Err(invalid("replayed corpus report has an unsupported schema")); }
    let document = text(meta, "document_blake3")?.to_owned();
    digest_text(&document)?;
    let source = text(meta, "source_id")?.to_owned();
    let terms = text(meta, "terms_sha256")?.to_owned();
    let rights = decode_source_rights_json(meta.get("rights")
        .ok_or_else(|| invalid("replayed corpus source rights are absent"))?, Some(&source))?;
    let stale = text(meta, "freshness_state")? == "Stale";
    let typed_cells: BTreeMap<_, _> = report.cells().iter().map(|cell| (cell.id(), cell)).collect();
    let mut cells = BTreeMap::new();
    let mut checks = Vec::new();
    for line in lines {
        let parsed = parse_json(line).map_err(|_| invalid("replayed corpus row is malformed"))?;
        let row = fields(&parsed)?;
        match text(row, "record")? {
            "cell" => {
                let id = text(row, "id")?;
                let cell = typed_cells.get(id).ok_or_else(|| invalid("replayed corpus cell identity differs"))?;
                if text(row, "value")? != cell.value().decimal_string()
                    || text(row, "unit")? != cell.unit() || text(row, "support")? != cell.support()
                    || digest(row, "cell_digest")? != cell.cell_digest()
                    || digest(row, "extraction_digest")? != cell.extraction_digest()
                { return Err(invalid("replayed corpus cell metadata differs")); }
                let mut row = row.clone();
                row.insert("document_blake3".into(), JsonValue::Str(document.clone()));
                let value = VerifiedCell { original: original(&row)?, values: values(&row)? };
                if cells.insert(id.to_owned(), value).is_some() {
                    return Err(invalid("replayed corpus report repeats a cell"));
                }
            }
            "identity" | "conflicted_residual" => checks.push(line.to_owned()),
            _ => return Err(invalid("replayed corpus report has an unsupported record")),
        }
    }
    if cells.len() != typed_cells.len() {
        return Err(invalid("replayed corpus cell metadata is incomplete"));
    }
    Ok(VerifiedBundle {
        digest: pin, report_digest, header: header.to_owned(), source, terms, rights, cells, checks,
        exit: report.exit_code(), stale, conflicted: !report.residuals().is_empty(),
    })
}

fn encode(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        JsonValue::Int(value) => out.push_str(&value.to_string()),
        JsonValue::Str(value) => push_json_str(out, value),
        JsonValue::Array(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index != 0 { out.push(','); }
                encode(value, out);
            }
            out.push(']');
        }
        JsonValue::Object(values) => {
            out.push('{');
            for (index, (key, value)) in values.iter().enumerate() {
                if index != 0 { out.push(','); }
                push_json_str(out, key); out.push(':'); encode(value, out);
            }
            out.push('}');
        }
    }
}

fn field(out: &mut String, name: &str, value: &str) {
    out.push(','); push_json_str(out, name); out.push(':'); push_json_str(out, value);
}

fn append(out: &mut String, line: &str) -> Result<(), SnapshotRefusal> {
    if line.len() >= MAX_OUTPUT_BYTES.saturating_sub(out.len()) {
        return Err(invalid("complete corpus report exceeds its output byte bound"));
    }
    out.push_str(line); out.push('\n');
    Ok(())
}

/// Complete local coverage and source provenance. The report contains only
/// selected comparison metadata, source headers and checks, never filing HTML
/// or raw/context cell text. It is produced only after the entire corpus verifies.
#[derive(Clone, Debug)]
pub struct CorpusReport {
    jsonl: String,
    matched: usize,
    expected: usize,
    threshold_met: bool,
    exit: i32,
}

impl CorpusReport {
    pub fn to_jsonl(&self) -> String { self.jsonl.clone() }
    pub const fn exit_code(&self) -> i32 { self.exit }
    pub const fn matched_count(&self) -> usize { self.matched }
    pub const fn expected_count(&self) -> usize { self.expected }
    pub const fn threshold_met(&self) -> bool { self.threshold_met }
}

/// Read every pinned bundle without changing evidence or accepting a new clock,
/// then compare exactly the complete independently pinned expected-cell list.
pub fn reproduce_corpus(
    root: &Path,
    recipe_bytes: &[u8],
    expected_recipe_digest: Digest32,
) -> Result<CorpusReport, SnapshotRefusal> {
    let recipe = recipe(recipe_bytes, expected_recipe_digest)?;
    let mut bundles = BTreeMap::new();
    let mut terms = BTreeMap::new();
    let mut joined_rights: Option<SourceRights> = None;
    let mut budget = 0;
    for pin in &recipe.bundles {
        let bundle = replay(root, *pin, &mut budget)?;
        let source_terms = (bundle.terms.clone(), bundle.rights.terms);
        if terms.get(&bundle.source).is_some_and(|prior| prior != &source_terms) {
            return Err(SnapshotRefusal::terms_drift_quarantined(Some(bundle.source.clone()),
                "corpus bundles retain different terms for the same source; explicit readmission is required"));
        }
        terms.insert(bundle.source.clone(), source_terms);
        joined_rights = Some(match joined_rights {
            Some(rights) => rights.join(&bundle.rights),
            None => bundle.rights.clone(),
        });
        bundles.insert(*pin, bundle);
    }

    // Expected values and the selected cell set are separate dependencies of
    // the recipe. Unselected bundles still influence rights and source state.
    let mut inputs = vec![(recipe.pin, InputRole::ValueSource), (recipe.pin, InputRole::Selection)];
    inputs.extend(recipe.bundles.iter().map(|pin| (*pin, InputRole::ValueSource)));
    inputs.sort(); inputs.dedup();
    let lineage = LineageNode { inputs, transform: Digest32::blake3(include_bytes!("corpus.rs")),
        odbl: OdblClass::NotDerived };
    let mut rights = joined_rights.ok_or_else(|| invalid("corpus has no source rights"))?;
    rights.lineage = lineage.digest();
    let mut rights_bytes = Vec::new(); rights.encode_canonical(&mut rights_bytes);

    let mut matched = 0usize;
    let mut mismatched = 0usize;
    let mut missing = 0usize;
    let mut used_originals = BTreeSet::new();
    let mut comparisons = Vec::with_capacity(recipe.expected.len());
    for expected in &recipe.expected {
        let bundle = bundles.get(&expected.bundle).ok_or_else(|| invalid("corpus bundle index is incomplete"))?;
        let observed = bundle.cells.get(&expected.cell);
        // Check actual authenticated identity independently of expected metadata.
        // A forged expected range cannot turn repeated captures into new successes.
        if observed.is_some_and(|cell| !used_originals.insert(cell.original)) {
            return Err(invalid("corpus expected references alias the same authenticated original cell"));
        }
        let differences: Vec<_> = observed.map_or_else(Vec::new, |cell| VALUE_FIELDS.iter()
            .filter(|key| expected.values.get(**key) != cell.values.get(**key))
            .map(|key| JsonValue::Str((*key).to_owned())).collect());
        let status = if observed.is_none() { missing += 1; "Missing" }
            else if differences.is_empty() { matched += 1; "Matched" }
            else { mismatched += 1; "Mismatch" };
        let mut line = String::from("{\"record\":\"corpus_cell\"");
        field(&mut line, "id", &expected.id);
        field(&mut line, "bundle_digest", &expected.bundle.to_hex());
        field(&mut line, "cell_id", &expected.cell);
        field(&mut line, "status", status);
        line.push_str(",\"expected\":"); encode(&JsonValue::Object(expected.values.clone()), &mut line);
        line.push_str(",\"observed\":");
        match observed {
            Some(cell) => encode(&JsonValue::Object(cell.values.clone()), &mut line),
            None => line.push_str("null"),
        }
        line.push_str(",\"mismatches\":"); encode(&JsonValue::Array(differences), &mut line);
        line.push('}'); comparisons.push(line);
    }
    let expected = recipe.expected.len();
    // Counts are capped at 1,024. Cross multiplication is exact and cannot overflow.
    let threshold_met = matched * 100 >= expected * 95;
    let degraded = matched != expected || bundles.values().any(|bundle| bundle.exit != 0);
    let exit = if degraded { 4 } else { 0 };
    let replayed: usize = bundles.values().map(|bundle| bundle.cells.len()).sum();
    let mut header = String::from("{\"record\":\"corpus\",\"schema\":\"fdcare.edgar-corpus-report/1\"");
    field(&mut header, "id", &recipe.id);
    field(&mut header, "recipe_digest", &recipe.pin.to_hex());
    field(&mut header, "adapter_digest", &Digest32::blake3(include_bytes!("corpus.rs")).to_hex());
    field(&mut header, "rights_digest", &Digest32::blake3(&rights_bytes).to_hex());
    header.push_str(",\"rights\":"); encode_source_rights_json(&rights, &mut header);
    field(&mut header, "lineage_digest", &lineage.digest().to_hex());
    header.push_str(",\"lineage\":{\"transform\":");
    push_json_str(&mut header, &lineage.transform.to_hex());
    header.push_str(",\"odbl_class\":\"NotDerived\",\"inputs\":[");
    for (index, (pin, role)) in lineage.inputs.iter().enumerate() {
        if index != 0 { header.push(','); }
        header.push_str("{\"digest\":"); push_json_str(&mut header, &pin.to_hex());
        field(&mut header, "role", match role {
            InputRole::Selection => "Selection",
            InputRole::ValueSource => "ValueSource",
            _ => return Err(invalid("corpus lineage has an unsupported role")),
        });
        header.push('}');
    }
    header.push_str("]}");
    field(&mut header, "coverage_scope", "complete expected-cell list in this independently pinned recipe; not all filing cells or a public gate");
    field(&mut header, "freshness_state", if bundles.values().any(|bundle| bundle.stale) { "Stale" } else { "Unknown" });
    header.push_str(&format!(
        ",\"bundle_count\":{},\"replayed_cell_records\":{replayed},\"expected_cells\":{expected},\"matched_cells\":{matched},\"mismatched_cells\":{mismatched},\"missing_cells\":{missing},\"coverage_numerator\":{matched},\"coverage_denominator\":{expected},\"threshold_numerator\":95,\"threshold_denominator\":100,\"threshold_met\":{threshold_met},\"conflicted_bundles\":{},\"exit\":{exit},\"source_manifest_rewritten\":false,\"new_source_capture\":false,\"independent_witness\":false,\"public_gate_passed\":false}}",
        bundles.len(), bundles.values().filter(|bundle| bundle.conflicted).count(),
    ));
    let mut jsonl = String::new(); append(&mut jsonl, &header)?;
    for bundle in bundles.values() {
        let referenced: BTreeSet<_> = recipe.expected.iter().filter(|cell| cell.bundle == bundle.digest)
            .map(|cell| cell.cell.as_str()).collect();
        let unlisted = bundle.cells.keys().filter(|id| !referenced.contains(id.as_str())).count();
        let mut line = String::from("{\"record\":\"corpus_bundle\"");
        field(&mut line, "bundle_digest", &bundle.digest.to_hex());
        field(&mut line, "report_digest", &bundle.report_digest.to_hex());
        line.push_str(&format!(",\"expected_references\":{},\"unlisted_cells\":{unlisted},\"exit\":{},\"reproduction\":{}}}",
            referenced.len(), bundle.exit, bundle.header));
        append(&mut jsonl, &line)?;
        for check in &bundle.checks {
            let mut line = String::from("{\"record\":\"corpus_source_check\"");
            field(&mut line, "bundle_digest", &bundle.digest.to_hex());
            line.push_str(",\"reproduced_check\":"); line.push_str(check); line.push('}');
            append(&mut jsonl, &line)?;
        }
    }
    for line in comparisons { append(&mut jsonl, &line)?; }
    Ok(CorpusReport { jsonl, matched, expected, threshold_met, exit })
}
