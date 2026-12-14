//! Dated opening + signed source flows = closing, from retained SEC evidence.
//!
//! This reader composes the existing immutable filing reproductions without
//! changing their same-period identity rule or source fingerprint. Opening and
//! closing are instant cells; flows are duration cells with the exact declared
//! period. The independent recipe selects original cells, never literal amounts
//! or previously computed residuals. Every configured bundle fully replays before
//! selection. Original observation/capture clocks, rights and conflicted results
//! remain visible; the composition creates no capture, witness or gate record.
//!
//! The frozen reproduction API exposes exact values but not source periods or
//! byte ranges. Those metadata are read from its authenticated public JSONL
//! representation. Original HTML is never reparsed or reinterpreted here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fdcare_core::ids::Digest32;
use fdcare_core::rights::source_manifest::wire::{
    JsonValue, decode_source_rights_json, encode_source_rights_json, parse_json, push_json_str,
};
use fdcare_core::rights::{InputRole, LineageNode, OdblClass, SourceRights, TermsStatus};
use fdcare_core::time::CivilDate;

use crate::snapshot::SnapshotRefusal;

use super::archive::{MAX_REPORT_BYTES as MAX_SOURCE_REPORT_BYTES, replay_reproduction};
use super::reproduce::{ExactDecimal, ExtractedCell, MAX_CELLS, MAX_CHECKS};

pub const MAX_RECIPE_BYTES: usize = 128 * 1024;
pub const MAX_BUNDLES: usize = 16;
pub const MAX_FLOWS: usize = 256;
pub const MAX_REPORT_BYTES: usize = 16 * 1024 * 1024;
pub const READER_VERSION: &str = "fdcare.edgar-rollforward/1";
const MAX_SOURCE_RECORD_BYTES: usize = 512 * 1024;

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, detail)
}

fn pin_mismatch() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-235", code_num: 235, name: "DigestMismatch", exit_code: 8,
        fix: "verify the original evidence and independently recorded interpretation pin",
        source_id: None, detail: "the roll-forward recipe differs from its independent pin".into(),
    }
}

fn footing() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-144", code_num: 144, name: "PlugRow", exit_code: 3,
        fix: "Record the residual as `conflicted`", source_id: None,
        detail: "opening plus signed source flows does not foot to the published closing balance".into(),
    }
}

fn splice() -> SnapshotRefusal {
    SnapshotRefusal {
        code: "FDCARE-REF-261", code_num: 261, name: "ComparableBaseSpliceBlocked", exit_code: 3,
        fix: "Use one base year; never splice", source_id: None,
        detail: "roll-forward inputs have different comparable bases".into(),
    }
}

fn fields(value: &JsonValue) -> Result<&BTreeMap<String, JsonValue>, SnapshotRefusal> {
    value.as_object().ok_or_else(|| invalid("roll-forward input requires an object"))
}

fn keys(value: &BTreeMap<String, JsonValue>, expected: &[&str]) -> Result<(), SnapshotRefusal> {
    if value.len() != expected.len() || expected.iter().any(|key| !value.contains_key(*key)) {
        return Err(invalid("roll-forward recipe has missing or unsupported fields"));
    }
    Ok(())
}

fn text<'a>(value: &'a BTreeMap<String, JsonValue>, key: &str) -> Result<&'a str, SnapshotRefusal> {
    value.get(key).and_then(JsonValue::as_str)
        .ok_or_else(|| invalid("roll-forward text field is absent or invalid"))
}

fn integer(value: &BTreeMap<String, JsonValue>, key: &str) -> Result<i64, SnapshotRefusal> {
    value.get(key).and_then(JsonValue::as_i64)
        .ok_or_else(|| invalid("roll-forward integer field is absent or invalid"))
}

fn list<'a>(value: &'a BTreeMap<String, JsonValue>, key: &str) -> Result<&'a [JsonValue], SnapshotRefusal> {
    value.get(key).and_then(JsonValue::as_array)
        .ok_or_else(|| invalid("roll-forward array is absent or invalid"))
}

fn id(value: &BTreeMap<String, JsonValue>, key: &str) -> Result<String, SnapshotRefusal> {
    let raw = text(value, key)?;
    if !super::token(raw, 128) { return Err(invalid("invalid roll-forward identifier")); }
    Ok(raw.to_owned())
}

fn pin(raw: &str) -> Result<Digest32, SnapshotRefusal> {
    let digest = Digest32::from_hex(raw).map_err(|_| invalid("invalid roll-forward digest"))?;
    if digest.to_hex() != raw || digest == Digest32::from_bytes([0; 32]) {
        return Err(invalid("roll-forward pins require nonzero lowercase BLAKE3 digests"));
    }
    Ok(digest)
}

fn base_year(value: &BTreeMap<String, JsonValue>) -> Result<Option<i16>, SnapshotRefusal> {
    match value.get("comparable_base_year") {
        Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Int(year)) if (1..=9999).contains(year) => Ok(Some(*year as i16)),
        _ => Err(invalid("invalid roll-forward comparable base year")),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct CellRef { bundle: String, cell: String }

impl CellRef {
    fn parse(value: &JsonValue) -> Result<Self, SnapshotRefusal> {
        let value = fields(value)?;
        keys(value, &["bundle", "cell"])?;
        Ok(Self { bundle: id(value, "bundle")?, cell: id(value, "cell")? })
    }
}

struct Flow { id: String, cell: CellRef, sign: i8 }
struct Bundle { id: String, digest: Digest32 }

struct Recipe {
    digest: Digest32,
    issuer_cik: u32,
    period_start: CivilDate,
    period_end: CivilDate,
    unit: String,
    support: String,
    comparable_base_year: Option<i16>,
    bundles: Vec<Bundle>,
    opening: CellRef,
    flows: Vec<Flow>,
    closing: CellRef,
    last_digit: bool,
}

impl Recipe {
    fn parse(bytes: &[u8], expected: Digest32) -> Result<Self, SnapshotRefusal> {
        if bytes.is_empty() || bytes.len() > MAX_RECIPE_BYTES {
            return Err(invalid("roll-forward recipe is empty or exceeds its byte bound"));
        }
        let digest = Digest32::blake3(bytes);
        if digest != expected { return Err(pin_mismatch()); }
        let value = parse_json(std::str::from_utf8(bytes)
            .map_err(|_| invalid("roll-forward recipe is not UTF-8"))?)
            .map_err(|_| invalid("roll-forward recipe is malformed"))?;
        let root = fields(&value)?;
        keys(root, &["schema", "issuer_cik", "period_start", "period_end", "unit", "support",
            "comparable_base_year", "bundles", "opening", "flows", "closing", "rounding"])?;
        if text(root, "schema")? != READER_VERSION {
            return Err(invalid("unsupported roll-forward recipe schema"));
        }
        let issuer_cik = u32::try_from(integer(root, "issuer_cik")?)
            .map_err(|_| invalid("invalid roll-forward issuer"))?;
        if !matches!(issuer_cik, 89_089 | 1_016_281) {
            return Err(invalid("roll-forward requires a supported SEC issuer"));
        }
        let period_start = super::date(text(root, "period_start")?)?;
        let period_end = super::date(text(root, "period_end")?)?;
        if period_start > period_end || period_start.year() == 1 && period_start.month() == 1 && period_start.day() == 1 {
            return Err(invalid("roll-forward period has no valid opening date or is reversed"));
        }
        let unit = text(root, "unit")?.to_owned();
        if !matches!(unit.as_str(), "USD" | "USD_thousands" | "USD_millions" | "USD_billions") {
            return Err(invalid("unsupported roll-forward unit; no conversion is inferred"));
        }
        let support = id(root, "support")?;
        let comparable_base_year = base_year(root)?;
        let last_digit = match text(root, "rounding")? {
            "exact" => false,
            "last_digit" => true,
            _ => return Err(invalid("unsupported roll-forward rounding rule")),
        };
        let bundle_rows = list(root, "bundles")?;
        if bundle_rows.is_empty() || bundle_rows.len() > MAX_BUNDLES {
            return Err(invalid("roll-forward requires a bounded nonempty bundle set"));
        }
        let mut bundles = Vec::with_capacity(bundle_rows.len());
        let mut bundle_ids = BTreeSet::new();
        let mut bundle_pins = BTreeSet::new();
        for row in bundle_rows {
            let row = fields(row)?;
            keys(row, &["id", "digest"])?;
            let bundle = Bundle { id: id(row, "id")?, digest: pin(text(row, "digest")?)? };
            if !bundle_ids.insert(bundle.id.clone()) || !bundle_pins.insert(bundle.digest) {
                return Err(invalid("roll-forward repeats a bundle identity or pin"));
            }
            bundles.push(bundle);
        }
        bundles.sort_by(|left, right| left.id.cmp(&right.id));
        let opening = CellRef::parse(&root["opening"])?;
        let closing = CellRef::parse(&root["closing"])?;
        let flow_rows = list(root, "flows")?;
        if flow_rows.is_empty() || flow_rows.len() > MAX_FLOWS {
            return Err(invalid("roll-forward requires explicit, bounded source flow cells"));
        }
        let mut flows = Vec::with_capacity(flow_rows.len());
        let mut flow_ids = BTreeSet::new();
        for row in flow_rows {
            let row = fields(row)?;
            keys(row, &["id", "bundle", "cell", "sign"])?;
            let sign = match integer(row, "sign")? {
                1 => 1, -1 => -1,
                _ => return Err(invalid("roll-forward signs must be 1 or -1")),
            };
            let flow = Flow { id: id(row, "id")?, cell: CellRef {
                bundle: id(row, "bundle")?, cell: id(row, "cell")?,
            }, sign };
            if !flow_ids.insert(flow.id.clone()) { return Err(invalid("duplicate roll-forward flow identifier")); }
            flows.push(flow);
        }
        flows.sort_by(|left, right| left.id.cmp(&right.id));
        let mut references = BTreeSet::new();
        let mut used = BTreeSet::new();
        for reference in std::iter::once(&opening).chain(flows.iter().map(|flow| &flow.cell)).chain(std::iter::once(&closing)) {
            if !bundle_ids.contains(&reference.bundle) || !references.insert(reference.clone()) {
                return Err(invalid("roll-forward repeats a source cell or names an unconfigured bundle"));
            }
            used.insert(reference.bundle.clone());
        }
        if used != bundle_ids { return Err(invalid("roll-forward contains an unused bundle")); }
        Ok(Self { digest, issuer_cik, period_start, period_end, unit, support,
            comparable_base_year, bundles, opening, flows, closing, last_digit })
    }

    fn wanted(&self, bundle: &str) -> BTreeSet<String> {
        std::iter::once(&self.opening).chain(self.flows.iter().map(|flow| &flow.cell))
            .chain(std::iter::once(&self.closing)).filter(|reference| reference.bundle == bundle)
            .map(|reference| reference.cell.clone()).collect()
    }
}

/// A computed exact amount. It is never accepted as a replacement source cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RollForwardAmount { coefficient: i128, decimal_places: u8 }

impl RollForwardAmount {
    pub const fn coefficient(self) -> i128 { self.coefficient }
    pub const fn decimal_places(self) -> u8 { self.decimal_places }

    pub fn decimal_string(self) -> String {
        let digits = self.coefficient.unsigned_abs().to_string();
        let sign = if self.coefficient < 0 { "-" } else { "" };
        let places = usize::from(self.decimal_places);
        if places == 0 { return format!("{sign}{digits}"); }
        if digits.len() <= places { return format!("{sign}0.{}{digits}", "0".repeat(places - digits.len())); }
        let split = digits.len() - places;
        format!("{sign}{}.{}", &digits[..split], &digits[split..])
    }
}

/// Immutable composition with all original capture provenance in its JSONL.
#[derive(Clone, Debug)]
pub struct RollForwardReport {
    recipe_digest: Digest32,
    computation_digest: Digest32,
    opening: ExactDecimal,
    changes: RollForwardAmount,
    computed_closing: RollForwardAmount,
    closing: ExactDecimal,
    residual: RollForwardAmount,
    exit_code: i32,
    jsonl: String,
}

impl RollForwardReport {
    pub const fn recipe_digest(&self) -> Digest32 { self.recipe_digest }
    pub const fn computation_digest(&self) -> Digest32 { self.computation_digest }
    pub const fn opening(&self) -> ExactDecimal { self.opening }
    pub const fn changes(&self) -> RollForwardAmount { self.changes }
    pub const fn computed_closing(&self) -> RollForwardAmount { self.computed_closing }
    pub const fn closing(&self) -> ExactDecimal { self.closing }
    pub const fn residual(&self) -> RollForwardAmount { self.residual }
    pub const fn exit_code(&self) -> i32 { self.exit_code }
    pub fn to_jsonl(&self) -> String { self.jsonl.clone() }
}

struct SourceCell {
    value: ExtractedCell,
    period_start: Option<CivilDate>,
    period_end: CivilDate,
    start: usize,
    end: usize,
    json: String,
}

struct Source {
    id: String,
    bundle: Digest32,
    report: Digest32,
    source_id: String,
    document: Digest32,
    terms_sha256: String,
    rights: SourceRights,
    header: String,
    cells: BTreeMap<String, SourceCell>,
    identities: Vec<String>,
    conflicts: Vec<String>,
    exit_code: i32,
}

fn parse_record(raw: &str) -> Result<JsonValue, SnapshotRefusal> {
    if raw.is_empty() || raw.len() > MAX_SOURCE_RECORD_BYTES {
        return Err(invalid("retained reproduction record exceeds its supported bound"));
    }
    parse_json(raw).map_err(|_| invalid("retained reproduction JSONL cannot be interpreted"))
}

fn keep(raw: &str, budget: &mut usize) -> Result<String, SnapshotRefusal> {
    if raw.len() > MAX_REPORT_BYTES.saturating_sub(*budget) {
        return Err(invalid("roll-forward source provenance exceeds its output budget"));
    }
    *budget += raw.len();
    Ok(raw.to_owned())
}

fn load_source(
    root: &Path, bundle: &Bundle, recipe: &Recipe, budget: &mut usize,
) -> Result<Source, SnapshotRefusal> {
    // This verifies every original object, the reader pin and the entire recorded
    // reproduction before the composition can use even one selected source cell.
    let report = replay_reproduction(root, bundle.digest)?;
    let rendered = report.to_jsonl();
    if rendered.len() > MAX_SOURCE_REPORT_BYTES || !rendered.ends_with('\n') {
        return Err(invalid("retained reproduction has invalid framing or size"));
    }
    let mut lines = rendered.lines();
    let header = lines.next().ok_or_else(|| invalid("retained reproduction header is absent"))?;
    let header_value = parse_record(header)?;
    let header_fields = fields(&header_value)?;
    if text(header_fields, "record")? != "reproduction"
        || text(header_fields, "schema")? != "fdcare.edgar-reproduction-read/1"
        || integer(header_fields, "issuer_cik")? != i64::from(recipe.issuer_cik)
        || pin(text(header_fields, "recipe_digest")?)? != report.recipe_digest()
    {
        return Err(invalid("retained reproduction profile or issuer differs from the roll-forward"));
    }
    let source_id = text(header_fields, "source_id")?.to_owned();
    let rights = decode_source_rights_json(header_fields.get("rights")
        .ok_or_else(|| invalid("retained reproduction rights are absent"))?, Some(&source_id))?;
    let document = pin(text(header_fields, "document_blake3")?)?;
    let terms_sha256 = text(header_fields, "terms_sha256")?.to_owned();
    let wanted = recipe.wanted(&bundle.id);
    let typed: BTreeMap<_, _> = report.cells().iter().filter(|cell| wanted.contains(cell.id()))
        .map(|cell| (cell.id(), cell)).collect();
    let mut cells = BTreeMap::new();
    let mut identities = Vec::new();
    let mut conflicts = Vec::new();
    let mut counts = [0usize; 3];
    for (index, raw) in lines.enumerate() {
        if index >= MAX_CELLS + MAX_CHECKS * 2 {
            return Err(invalid("retained reproduction has too many records"));
        }
        let value = parse_record(raw)?;
        let row = fields(&value)?;
        match text(row, "record")? {
            "cell" => {
                counts[0] += 1;
                let name = text(row, "id")?;
                if let Some(&cell) = typed.get(name) {
                    // Use the existing typed value, never parse a replacement
                    // monetary literal from the roll-forward recipe or output.
                    if text(row, "coefficient")? != cell.value().coefficient().to_string()
                        || integer(row, "decimal_places")? != i64::from(cell.value().decimal_places())
                        || pin(text(row, "extraction_digest")?)? != cell.extraction_digest()
                    {
                        return Err(invalid("retained cell metadata differs from its typed value"));
                    }
                    let period_start = match row.get("period_start") {
                        Some(JsonValue::Null) => None,
                        Some(JsonValue::Str(raw)) => Some(super::date(raw)?),
                        _ => return Err(invalid("retained cell period start is invalid")),
                    };
                    let period_end = super::date(text(row, "period_end")?)?;
                    let start = usize::try_from(integer(row, "start")?)
                        .map_err(|_| invalid("retained source cell byte range is invalid"))?;
                    let end = usize::try_from(integer(row, "end")?)
                        .map_err(|_| invalid("retained source cell byte range is invalid"))?;
                    if start >= end { return Err(invalid("retained source cell byte range is empty")); }
                    let source = SourceCell { value: cell.clone(), period_start, period_end,
                        start, end, json: keep(raw, budget)? };
                    if cells.insert(name.to_owned(), source).is_some() {
                        return Err(invalid("retained reproduction repeats a selected source cell"));
                    }
                }
            }
            "identity" => {
                counts[1] += 1;
                identities.push(keep(raw, budget)?);
            },
            "conflicted_residual" => {
                counts[2] += 1;
                conflicts.push(keep(raw, budget)?);
            }
            _ => return Err(invalid("unsupported retained reproduction record")),
        }
    }
    if counts != [report.cells().len(), report.identities().len(), report.residuals().len()]
        || cells.len() != wanted.len()
    {
        return Err(invalid("roll-forward source cell is absent or retained report is incomplete"));
    }
    Ok(Source { id: bundle.id.clone(), bundle: bundle.digest,
        report: Digest32::blake3(rendered.as_bytes()), source_id, document, terms_sha256,
        rights, header: keep(header, budget)?, cells, identities, conflicts, exit_code: report.exit_code() })
}

fn selected<'a>(sources: &'a BTreeMap<String, Source>, reference: &CellRef)
    -> Result<(&'a Source, &'a SourceCell), SnapshotRefusal>
{
    let source = sources.get(&reference.bundle)
        .ok_or_else(|| invalid("roll-forward bundle is unavailable after replay"))?;
    let cell = source.cells.get(&reference.cell)
        .ok_or_else(|| invalid("roll-forward source cell is unavailable after replay"))?;
    Ok((source, cell))
}

fn scale(value: ExactDecimal, places: u8) -> Result<i128, SnapshotRefusal> {
    let shift = places.checked_sub(value.decimal_places())
        .ok_or_else(|| invalid("roll-forward would discard source precision"))?;
    10i128.checked_pow(u32::from(shift)).and_then(|factor| value.coefficient().checked_mul(factor))
        .ok_or_else(|| invalid("roll-forward exact arithmetic overflow"))
}

fn field(out: &mut String, name: &str, value: &str) {
    out.push(','); push_json_str(out, name); out.push(':'); push_json_str(out, value);
}

fn append(out: &mut String, line: &str) -> Result<(), SnapshotRefusal> {
    if line.len().checked_add(1).is_none_or(|size| size > MAX_REPORT_BYTES.saturating_sub(out.len())) {
        return Err(invalid("roll-forward output exceeds its byte bound"));
    }
    out.push_str(line); out.push('\n');
    Ok(())
}

fn lineage_json(node: &LineageNode) -> String {
    let mut out = String::from("{\"format\":\"FMT-LINEAGE-1\"");
    field(&mut out, "digest", &node.digest().to_hex());
    field(&mut out, "transform", &node.transform.to_hex());
    out.push_str(",\"odbl_class\":\"NotDerived\",\"inputs\":[");
    for (index, (digest, role)) in node.inputs.iter().enumerate() {
        if index != 0 { out.push(','); }
        out.push_str("{\"digest\":"); push_json_str(&mut out, &digest.to_hex());
        field(&mut out, "role", role.as_str()); out.push('}');
    }
    out.push_str("]}"); out
}

fn render_cell(
    out: &mut String, role: &str, source: &Source, cell: &SourceCell, flow: Option<&Flow>,
) -> Result<(), SnapshotRefusal> {
    let mut line = String::from("{\"record\":\"rollforward_cell\"");
    field(&mut line, "role", role);
    field(&mut line, "bundle", &source.id);
    field(&mut line, "bundle_digest", &source.bundle.to_hex());
    if let Some(flow) = flow {
        field(&mut line, "flow", &flow.id);
        line.push_str(&format!(",\"sign\":{}", flow.sign));
    }
    line.push_str(",\"source\":"); line.push_str(&cell.json); line.push('}');
    append(out, &line)
}

/// Fully replay every pinned bundle and evaluate one explicitly dated roll-forward.
/// The root is read-only. The independently pinned recipe supplies references and
/// signs, never observations, date overrides, terms readmission or gate authority.
pub fn reproduce_rollforward(
    root: &Path, recipe_bytes: &[u8], expected_recipe_digest: Digest32,
) -> Result<RollForwardReport, SnapshotRefusal> {
    let recipe = Recipe::parse(recipe_bytes, expected_recipe_digest)?;
    let mut sources = BTreeMap::new();
    let mut budget = 0usize;
    for bundle in &recipe.bundles {
        let source = load_source(root, bundle, &recipe, &mut budget)?;
        sources.insert(bundle.id.clone(), source);
    }
    // No calculation or output is selected until every complete retained report
    // has authenticated. Changed source terms cannot be hidden by cell selection.
    let mut terms: BTreeMap<&str, (&str, TermsStatus)> = BTreeMap::new();
    let mut joined: Option<SourceRights> = None;
    for source in sources.values() {
        let current = (source.terms_sha256.as_str(), source.rights.terms);
        if terms.insert(&source.source_id, current).is_some_and(|prior| prior != current) {
            return Err(SnapshotRefusal::terms_drift_quarantined(Some(source.source_id.clone()),
                "roll-forward source terms differ across retained filings"));
        }
        joined = Some(joined.map_or_else(|| source.rights.clone(), |rights| rights.join(&source.rights)));
    }
    let opening_day = recipe.period_start.checked_add_days(-1)
        .map_err(|_| invalid("roll-forward opening date is out of range"))?;
    let mut origins = BTreeSet::new();
    let mut places = 0u8;
    for reference in std::iter::once(&recipe.opening).chain(recipe.flows.iter().map(|flow| &flow.cell))
        .chain(std::iter::once(&recipe.closing))
    {
        let (source, cell) = selected(&sources, reference)?;
        if !origins.insert((source.document, cell.start, cell.end)) {
            return Err(invalid("roll-forward aliases the same original filing cell more than once"));
        }
        if cell.value.comparable_base_year() != recipe.comparable_base_year { return Err(splice()); }
        if cell.value.unit() != recipe.unit || cell.value.support() != recipe.support {
            return Err(invalid("roll-forward combines different units or supports"));
        }
        let valid_period = if reference == &recipe.opening {
            cell.period_start.is_none() && cell.period_end == opening_day
        } else if reference == &recipe.closing {
            cell.period_start.is_none() && cell.period_end == recipe.period_end
        } else {
            cell.period_start == Some(recipe.period_start) && cell.period_end == recipe.period_end
        };
        if !valid_period { return Err(invalid("roll-forward source dates do not match opening, duration or closing roles")); }
        places = places.max(cell.value.value().decimal_places());
    }
    let (_, opening_cell) = selected(&sources, &recipe.opening)?;
    let (_, closing_cell) = selected(&sources, &recipe.closing)?;
    let opening = opening_cell.value.value();
    let closing = closing_cell.value.value();
    let mut changes = 0i128;
    for flow in &recipe.flows {
        let (_, cell) = selected(&sources, &flow.cell)?;
        let value = scale(cell.value.value(), places)?;
        changes = if flow.sign == 1 { changes.checked_add(value) } else { changes.checked_sub(value) }
            .ok_or_else(|| invalid("roll-forward signed flow arithmetic overflow"))?;
    }
    let computed_closing = scale(opening, places)?.checked_add(changes)
        .ok_or_else(|| invalid("roll-forward closing arithmetic overflow"))?;
    let residual = scale(closing, places)?.checked_sub(computed_closing)
        .ok_or_else(|| invalid("roll-forward residual arithmetic overflow"))?;
    if residual != 0 && (!recipe.last_digit
        || residual.unsigned_abs() > 10u128.pow(u32::from(places - closing.decimal_places())))
    { return Err(footing()); }
    let amount = |coefficient| RollForwardAmount { coefficient, decimal_places: places };
    let changes = amount(changes);
    let computed_closing = amount(computed_closing);
    let residual = amount(residual);
    let exit_code = if sources.values().any(|source| source.exit_code == 4) { 4 } else { 0 };
    let reader = Digest32::blake3(include_bytes!("rollforward.rs"));
    let lineage = LineageNode {
        inputs: std::iter::once((recipe.digest, InputRole::Selection))
            .chain(sources.values().map(|source| (source.bundle, InputRole::ValueSource))).collect(),
        transform: reader, odbl: OdblClass::NotDerived,
    };
    let computation_digest = lineage.digest();
    let mut joined = joined.ok_or_else(|| invalid("roll-forward has no source rights"))?;
    joined.lineage = computation_digest;
    let mut header = String::from("{\"record\":\"rollforward\",\"schema\":\"fdcare.edgar-rollforward-read/1\"");
    field(&mut header, "reader", READER_VERSION);
    field(&mut header, "reader_digest", &reader.to_hex());
    field(&mut header, "recipe_digest", &recipe.digest.to_hex());
    field(&mut header, "computation_digest", &computation_digest.to_hex());
    header.push_str(&format!(",\"issuer_cik\":{}", recipe.issuer_cik));
    field(&mut header, "period_start", &recipe.period_start.to_string());
    field(&mut header, "period_end", &recipe.period_end.to_string());
    field(&mut header, "unit", &recipe.unit); field(&mut header, "support", &recipe.support);
    match recipe.comparable_base_year {
        Some(year) => header.push_str(&format!(",\"comparable_base_year\":{year}")),
        None => header.push_str(",\"comparable_base_year\":null"),
    }
    header.push_str(&format!(",\"bundle_count\":{},\"flow_count\":{},\"exit\":{exit_code}", sources.len(), recipe.flows.len()));
    header.push_str(",\"lineage\":"); header.push_str(&lineage_json(&lineage));
    header.push_str(",\"rights\":"); encode_source_rights_json(&joined, &mut header);
    header.push_str(",\"source_observation_dates_preserved\":true,\"new_source_capture\":false,\"independent_witness\":false,\"public_gate_passed\":false,\"execution_authorized\":false}");
    let mut jsonl = String::new(); append(&mut jsonl, &header)?;
    for source in sources.values() {
        let mut line = String::from("{\"record\":\"retained_reproduction\"");
        field(&mut line, "bundle", &source.id); field(&mut line, "bundle_digest", &source.bundle.to_hex());
        field(&mut line, "report_digest", &source.report.to_hex());
        line.push_str(&format!(",\"exit\":{},\"source\":", source.exit_code));
        line.push_str(&source.header); line.push('}'); append(&mut jsonl, &line)?;
    }
    let (source, cell) = selected(&sources, &recipe.opening)?;
    render_cell(&mut jsonl, "opening", source, cell, None)?;
    for flow in &recipe.flows {
        let (source, cell) = selected(&sources, &flow.cell)?;
        render_cell(&mut jsonl, "flow", source, cell, Some(flow))?;
    }
    let (source, cell) = selected(&sources, &recipe.closing)?;
    render_cell(&mut jsonl, "closing", source, cell, None)?;
    for source in sources.values() {
        for identity in &source.identities {
            let mut line = String::from("{\"record\":\"retained_identity\"");
            field(&mut line, "bundle", &source.id); field(&mut line, "bundle_digest", &source.bundle.to_hex());
            line.push_str(",\"source\":"); line.push_str(identity); line.push('}'); append(&mut jsonl, &line)?;
        }
        for conflict in &source.conflicts {
            let mut line = String::from("{\"record\":\"retained_conflicted_residual\"");
            field(&mut line, "bundle", &source.id); field(&mut line, "bundle_digest", &source.bundle.to_hex());
            line.push_str(",\"source\":"); line.push_str(conflict); line.push('}'); append(&mut jsonl, &line)?;
        }
    }
    let mut summary = String::from("{\"record\":\"rollforward_result\"");
    field(&mut summary, "opening", &opening.decimal_string());
    field(&mut summary, "signed_changes", &changes.decimal_string());
    field(&mut summary, "computed_closing", &computed_closing.decimal_string());
    field(&mut summary, "published_closing", &closing.decimal_string());
    field(&mut summary, "residual", &residual.decimal_string());
    field(&mut summary, "rounding", if recipe.last_digit { "last_digit" } else { "exact" });
    field(&mut summary, "status", if residual.coefficient == 0 { "Exact" } else { "RoundingResidual" });
    summary.push_str(&format!(",\"decimal_places\":{places},\"exit\":{exit_code}}}"));
    append(&mut jsonl, &summary)?;
    Ok(RollForwardReport { recipe_digest: recipe.digest, computation_digest, opening, changes,
        computed_closing, closing, residual, exit_code, jsonl })
}
