//! Read-only, exact USD facts from retained SEC companyconcept captures.
//!
//! This narrow profile accepts a canonical FMT-VINTAGE-1 raw HTTP capture for
//! SCI or Carriage. It authenticates both content hashes against the supplied
//! manifest, then validates the complete native document before returning rows.
//! The manifest remains operator-supplied evidence: neither a SEC signature,
//! verified terms bytes, an independent witness, nor a first-publication proof.
//! Companyconcept facts do not establish EX-99.1 precision or comparable bases.

pub mod archive;
pub mod corpus;
pub mod locate;
pub mod mirror;
pub mod reproduce;
pub mod rollforward;
pub mod saved;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::Path;

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{
    JsonValue, encode_source_rights_json, parse_civil_date_iso, parse_json, push_json_str,
};
use fdcare_core::rights::{
    AccessState, ExportForm, LicenceLane, Purpose, RetentionRule, TermsStatus,
};
use fdcare_core::time::CivilDate;

use crate::snapshot::{
    CaptureStatus, SnapshotRefusal, SourceManifest, read_bounded, validate_manifest_semantics,
};

/// The shared JSON parser has the same one-MiB document ceiling.
pub const MAX_COMPANYCONCEPT_BYTES: usize = 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024;
pub const MAX_COMPANYCONCEPT_FACTS: usize = 4096;
pub const ADAPTER_VERSION: &str = "fdcare.sec-companyconcept-usd/1";
const MICROS_PER_DAY: i64 = 86_400_000_000;

fn invalid(detail: impl Into<String>) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(None, detail)
}

fn object(value: &JsonValue) -> Result<&BTreeMap<String, JsonValue>, SnapshotRefusal> {
    value.as_object().ok_or_else(|| invalid("companyconcept object expected"))
}

fn string<'a>(
    object: &'a BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<&'a str, SnapshotRefusal> {
    object.get(field).and_then(JsonValue::as_str)
        .ok_or_else(|| invalid(format!("missing or invalid companyconcept field: {field}")))
}

fn integer(object: &BTreeMap<String, JsonValue>, field: &str) -> Result<i64, SnapshotRefusal> {
    object.get(field).and_then(JsonValue::as_i64)
        .ok_or_else(|| invalid(format!("companyconcept {field} must be an exact i64 integer")))
}

fn optional_string<'a>(
    object: &'a BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Option<&'a str>, SnapshotRefusal> {
    match object.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Str(value)) => Ok(Some(value)),
        _ => Err(invalid(format!("companyconcept {field} must be a string or null"))),
    }
}

fn date(raw: &str) -> Result<CivilDate, SnapshotRefusal> {
    if raw.len() != 10 || !raw.is_ascii() {
        return Err(invalid("companyconcept dates require YYYY-MM-DD"));
    }
    let value = parse_civil_date_iso(raw, None)?;
    if !(1..=9999).contains(&value.year()) || value.to_string() != raw {
        return Err(invalid("companyconcept date is not canonical YYYY-MM-DD"));
    }
    Ok(value)
}

fn token(raw: &str, max: usize) -> bool {
    !raw.is_empty() && raw.len() <= max
        && raw.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
        && raw.as_bytes()[0].is_ascii_alphabetic()
}

fn text(raw: &str, max: usize) -> bool {
    !raw.trim().is_empty() && raw.len() <= max && !raw.chars().any(char::is_control)
}

fn accession_valid(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    bytes.len() == 20 && bytes.iter().enumerate().all(|(index, byte)| {
        if index == 10 || index == 13 { *byte == b'-' } else { byte.is_ascii_digit() }
    })
}

/// Exact native fact. The fiscal reporting focus is distinct from its period.
/// Missing start denotes the native instant shape; no start date is invented.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompanyConceptFact {
    source_index: usize,
    start: Option<CivilDate>,
    end: CivilDate,
    accession: String,
    filed: CivilDate,
    fiscal_year: i16,
    fiscal_period: String,
    form: String,
    frame: Option<String>,
    value_usd: i128,
    cell_digest: Digest32,
    extraction_digest: Digest32,
}

impl CompanyConceptFact {
    pub const fn source_index(&self) -> usize { self.source_index }
    pub const fn start(&self) -> Option<CivilDate> { self.start }
    pub const fn end(&self) -> CivilDate { self.end }
    pub fn accession(&self) -> &str { &self.accession }
    pub const fn filed(&self) -> CivilDate { self.filed }
    pub const fn fiscal_year(&self) -> i16 { self.fiscal_year }
    pub fn fiscal_period(&self) -> &str { &self.fiscal_period }
    pub fn form(&self) -> &str { &self.form }
    pub fn frame(&self) -> Option<&str> { self.frame.as_deref() }
    pub const fn value_usd(&self) -> i128 { self.value_usd }
    /// BLAKE3 of the canonical native JSON row, not of an invented filing cell.
    pub const fn cell_digest(&self) -> Digest32 { self.cell_digest }
    /// Binds manifest, exact source bytes, row locator, canonical row and parser.
    pub const fn extraction_digest(&self) -> Digest32 { self.extraction_digest }
}

/// Fully validated batch. Read access cannot mutate the authenticated rows.
#[derive(Clone, Debug)]
pub struct CompanyConceptBatch {
    manifest: SourceManifest,
    manifest_digest: Digest32,
    manifest_bytes_digest: Digest32,
    as_of: CivilDate,
    cik: u32,
    taxonomy: String,
    concept: String,
    entity_name: String,
    label: String,
    description: String,
    adapter_source_digest: Digest32,
    facts: Vec<CompanyConceptFact>,
}

impl CompanyConceptBatch {
    pub fn manifest(&self) -> &SourceManifest { &self.manifest }
    pub const fn manifest_digest(&self) -> Digest32 { self.manifest_digest }
    pub const fn as_of(&self) -> CivilDate { self.as_of }
    pub const fn cik(&self) -> u32 { self.cik }
    pub fn taxonomy(&self) -> &str { &self.taxonomy }
    pub fn concept(&self) -> &str { &self.concept }
    pub fn facts(&self) -> &[CompanyConceptFact] { &self.facts }

    /// A retained Stale declaration remains degraded; a raw capture otherwise
    /// establishes no claim that the source is current at the requested date.
    pub fn exit_code(&self) -> i32 {
        if self.manifest.freshness.is_stale() { 4 } else { 0 }
    }

    /// Deterministic JSONL: one provenance header followed by complete facts.
    /// USD values are decimal strings so downstream JSON cannot round integers.
    pub fn to_jsonl(&self) -> String {
        let mut out = String::from("{\"record\":\"companyconcept\",\"schema\":\"fdcare.sec-companyconcept-read/1\"");
        field(&mut out, "source_id", &self.manifest.source_id);
        number(&mut out, "cik", self.cik);
        field(&mut out, "entity_name", &self.entity_name);
        field(&mut out, "taxonomy", &self.taxonomy);
        field(&mut out, "concept", &self.concept);
        field(&mut out, "label", &self.label);
        field(&mut out, "description", &self.description);
        field(&mut out, "unit", "USD");
        field(&mut out, "as_of", &self.as_of.to_string());
        field(&mut out, "cutoff", "end_of_utc_day");
        field(&mut out, "manifest_digest", &self.manifest_digest.to_hex());
        field(&mut out, "manifest_bytes_blake3", &self.manifest_bytes_digest.to_hex());
        field(&mut out, "source_blake3", &self.manifest.cas_blake3.to_hex());
        field(&mut out, "source_sha256", &self.manifest.content_sha256.to_hex());
        field(&mut out, "terms_sha256", &self.manifest.terms_sha256.to_hex());
        field(&mut out, "data_vintage", &self.manifest.data_vintage);
        number(&mut out, "fetched_us", self.manifest.fetched.as_micros());
        field(&mut out, "capture_status", self.manifest.capture_status.kind_str());
        if let CaptureStatus::Captured { url, .. } = &self.manifest.capture_status {
            field(&mut out, "endpoint", url);
        }
        field(&mut out, "freshness_state",
            if self.manifest.freshness.is_stale() { "Stale" } else { "Unknown" });
        field(&mut out, "retained_freshness", self.manifest.freshness.as_str());
        match self.manifest.freshness.silent_days() {
            Some(days) => number(&mut out, "retained_silent_days", days),
            None => out.push_str(",\"retained_silent_days\":null"),
        }
        field(&mut out, "access", self.manifest.access.as_str());
        out.push_str(",\"rights\":");
        encode_source_rights_json(&self.manifest.rights, &mut out);
        field(&mut out, "adapter", ADAPTER_VERSION);
        field(&mut out, "adapter_source_blake3", &self.adapter_source_digest.to_hex());
        number(&mut out, "fact_count", self.facts.len());
        out.push_str(",\"reported_decimals\":null,\"comparable_base_year\":null");
        out.push_str(",\"content_matches_manifest\":true,\"manifest_trust\":\"operator_supplied\"");
        out.push_str(",\"terms_bytes_verified\":false,\"independent_witness\":false,\"first_publication_verified\":false}\n");
        for fact in &self.facts {
            out.push_str("{\"record\":\"fact\"");
            number(&mut out, "source_index", fact.source_index);
            field(&mut out, "source_locator", &format!("/units/USD/{}", fact.source_index));
            field(&mut out, "accession", &fact.accession);
            optional_field(&mut out, "start", fact.start.map(|d| d.to_string()).as_deref());
            field(&mut out, "end", &fact.end.to_string());
            field(&mut out, "filed", &fact.filed.to_string());
            number(&mut out, "fiscal_year", fact.fiscal_year);
            field(&mut out, "fiscal_period", &fact.fiscal_period);
            field(&mut out, "form", &fact.form);
            optional_field(&mut out, "frame", fact.frame.as_deref());
            field(&mut out, "unit", "USD");
            field(&mut out, "value_usd", &fact.value_usd.to_string());
            out.push_str(",\"reported_decimals\":null,\"comparable_base_year\":null");
            field(&mut out, "cell_canonical_blake3", &fact.cell_digest.to_hex());
            field(&mut out, "extraction_blake3", &fact.extraction_digest.to_hex());
            out.push_str("}\n");
        }
        out
    }
}

fn field(out: &mut String, name: &str, value: &str) {
    out.push(',');
    push_json_str(out, name);
    out.push(':');
    push_json_str(out, value);
}

fn number(out: &mut String, name: &str, value: impl std::fmt::Display) {
    out.push(',');
    push_json_str(out, name);
    out.push(':');
    out.push_str(&value.to_string());
}

fn optional_field(out: &mut String, name: &str, value: Option<&str>) {
    out.push(',');
    push_json_str(out, name);
    out.push(':');
    match value {
        Some(value) => push_json_str(out, value),
        None => out.push_str("null"),
    }
}

fn canonical_json(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        JsonValue::Int(value) => out.push_str(&value.to_string()),
        JsonValue::Str(value) => push_json_str(out, value),
        JsonValue::Array(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index != 0 { out.push(','); }
                canonical_json(value, out);
            }
            out.push(']');
        }
        JsonValue::Object(values) => {
            out.push('{');
            for (index, (key, value)) in values.iter().enumerate() {
                if index != 0 { out.push(','); }
                push_json_str(out, key);
                out.push(':');
                canonical_json(value, out);
            }
            out.push('}');
        }
    }
}

/// The issuer, the day of the capture and the address it was downloaded from. A page an operator
/// handed in, or one made up for a test, has no address of its own.
fn manifest_profile<'a>(manifest: &'a SourceManifest, data: &[u8], as_of: CivilDate)
    -> Result<(u32, CivilDate, Option<&'a str>), SnapshotRefusal>
{
    let cik = match manifest.source_id.as_str() {
        "7.02" => 89_089,
        "7.03" => 1_016_281,
        _ => return Err(SnapshotRefusal::source_missing(
            Some(manifest.source_id.clone()), "companyconcept supports only SCI 7.02 and Carriage 7.03",
        )),
    };
    validate_manifest_semantics(manifest, None, Some(data), false)?;
    if manifest.lane != LicenceLane::CoreT0T1
        || manifest.tape_lane != "issuer-kpi-sci-carriage"
        || manifest.domain != "public-operators"
        || manifest.resolver.is_some()
        || manifest.pop_vintage.is_some()
        || manifest.edition.is_some()
        || manifest.access != AccessState::BulkDownload
    {
        return Err(invalid("unsupported native companyconcept capture profile"));
    }
    if !manifest.rights.obligations.is_empty()
        || manifest.rights.purposes != BTreeSet::from([Purpose::Any])
        || !manifest.rights.export.contains(&ExportForm::Raw)
        || manifest.rights.retention.iter().any(|r| !matches!(r, RetentionRule::Indefinite))
    {
        return Err(SnapshotRefusal::rights_label_weakened(
            Some(manifest.source_id.clone()), "companyconcept read requires unrestricted public raw-data rights",
        ));
    }
    let zero = Digest32::from_bytes([0; 32]);
    if manifest.rights.lineage == zero
        || !matches!(manifest.rights.terms, TermsStatus::Confirmed(digest) if digest != zero)
        || manifest.terms_sha256 == Sha256::digest(&[])
        || manifest.terms_sha256 == Sha256::from_bytes([0; 32])
        || manifest.pii_stripped_attestation.is_none_or(|digest| digest == zero)
    {
        return Err(invalid("companyconcept provenance pins are absent"));
    }
    let (url, byte_len) = match &manifest.capture_status {
        CaptureStatus::Captured { url, http_status: 200, byte_len } => (Some(url.as_str()), *byte_len),
        CaptureStatus::OperatorProvided { byte_len } | CaptureStatus::Fixture { byte_len, .. } => {
            (None, *byte_len)
        }
        CaptureStatus::Missing { .. } => return Err(SnapshotRefusal::source_missing(
            Some(manifest.source_id.clone()), "companyconcept source was not captured",
        )),
        CaptureStatus::Captured { .. } => return Err(invalid("the download did not succeed")),
    };
    if u64::try_from(data.len()).ok() != Some(byte_len) {
        return Err(invalid("companyconcept capture byte count disagrees with its payload"));
    }
    let captured_date = CivilDate::from_unix_days(
        manifest.fetched.as_micros().div_euclid(MICROS_PER_DAY),
    ).map_err(|_| invalid("companyconcept capture timestamp is outside the date range"))?;
    if manifest.pull_date_utc != captured_date
        || captured_date > as_of
        || captured_date.year() < 1
    {
        return Err(invalid("companyconcept capture date is inconsistent or after the observation cutoff"));
    }
    Ok((cik, captured_date, url))
}

/// Authenticate and interpret one complete native companyconcept snapshot.
///
/// The supported JSON profile has one USD array of exact signed i64 numbers
/// (widened to i128 without rounding), periodic 10-K/10-Q filings and amendments.
/// Dates are validated independently; fiscal year never selects a calendar
/// period. No capture or filing newer than the requested UTC date is admitted.
/// The supplied manifest is not independently authenticated by this function.
pub fn read_companyconcept(
    manifest_bytes: &[u8],
    data: &[u8],
    as_of: CivilDate,
) -> Result<CompanyConceptBatch, SnapshotRefusal> {
    if manifest_bytes.is_empty() || manifest_bytes.len() > MAX_MANIFEST_BYTES
        || data.is_empty() || data.len() > MAX_COMPANYCONCEPT_BYTES
        || !(1..=9999).contains(&as_of.year())
    {
        return Err(invalid("companyconcept input is empty or exceeds the supported bounds"));
    }
    let manifest_text = std::str::from_utf8(manifest_bytes)
        .map_err(|_| invalid("companyconcept manifest must be UTF-8"))?;
    let manifest = SourceManifest::from_json_line(manifest_text)?;
    let (cik, captured_date, endpoint) = manifest_profile(&manifest, data, as_of)?;
    let endpoint = endpoint
        .ok_or_else(|| invalid("companyconcept requires a retained successful HTTP capture"))?;
    let document = parse_json(std::str::from_utf8(data)
        .map_err(|_| invalid("companyconcept JSON must be UTF-8"))?)
        .map_err(|_| invalid("companyconcept JSON is malformed or outside integer-profile limits"))?;
    let root = object(&document)?;
    if root.len() != 7 || integer(root, "cik")? != i64::from(cik) {
        return Err(invalid("companyconcept issuer or document fields disagree with its profile"));
    }
    let taxonomy = string(root, "taxonomy")?;
    let concept = string(root, "tag")?;
    let entity_name = string(root, "entityName")?;
    let label = string(root, "label")?;
    let description = string(root, "description")?;
    if !token(taxonomy, 64) || !token(concept, 128) || !text(entity_name, 256)
        || !text(label, 512) || !text(description, 8192)
        || endpoint != format!(
            "https://data.sec.gov/api/xbrl/companyconcept/CIK{cik:010}/{taxonomy}/{concept}.json",
        )
    {
        return Err(invalid("companyconcept identity or exact SEC endpoint does not match"));
    }
    let units = object(root.get("units").ok_or_else(|| invalid("companyconcept units missing"))?)?;
    if units.len() != 1 {
        return Err(invalid("companyconcept USD profile cannot discard additional unit arrays"));
    }
    let rows = units.get("USD").and_then(JsonValue::as_array)
        .ok_or_else(|| invalid("companyconcept requires an exact USD fact array"))?;
    if rows.is_empty() || rows.len() > MAX_COMPANYCONCEPT_FACTS {
        return Err(invalid("companyconcept fact count is outside the supported bounds"));
    }
    let manifest_digest = manifest.canonical_digest();
    let adapter_source_digest = Digest32::blake3(include_bytes!("edgar.rs"));
    let mut facts = Vec::with_capacity(rows.len());
    let mut contexts = BTreeSet::new();
    for (source_index, row) in rows.iter().enumerate() {
        let fields = object(row)?;
        if fields.keys().any(|key| !matches!(key.as_str(),
            "start" | "end" | "val" | "accn" | "fy" | "fp" | "form" | "filed" | "frame"))
        {
            return Err(invalid("companyconcept fact contains unsupported fields"));
        }
        let start = optional_string(fields, "start")?.map(date).transpose()?;
        let end = date(string(fields, "end")?)?;
        let filed = date(string(fields, "filed")?)?;
        let accession = string(fields, "accn")?;
        let fiscal_year = i16::try_from(integer(fields, "fy")?)
            .map_err(|_| invalid("companyconcept fiscal year is out of range"))?;
        let fiscal_period = string(fields, "fp")?;
        let form = string(fields, "form")?;
        let frame = optional_string(fields, "frame")?;
        let value_usd = i128::from(integer(fields, "val")?);
        if start.is_some_and(|start| start > end)
            || end > filed || filed > captured_date || filed > as_of
            || !accession_valid(accession)
            || !(1..=9999).contains(&fiscal_year)
            || !matches!(fiscal_period, "FY" | "Q1" | "Q2" | "Q3" | "Q4")
            || !matches!(form, "10-K" | "10-Q" | "10-K/A" | "10-Q/A")
            || frame.is_some_and(|frame| !token(frame, 32))
        {
            return Err(invalid("companyconcept fact has invalid or future filing context"));
        }
        // A filing-agent accession need not start with the issuer's own CIK.
        if !contexts.insert((accession.to_owned(), start, end)) {
            return Err(invalid("companyconcept contains a duplicate or conflicting filing context"));
        }
        let mut canonical_cell = String::new();
        canonical_json(row, &mut canonical_cell);
        let cell_digest = Digest32::blake3(canonical_cell.as_bytes());
        let mut extraction = Vec::from(b"fdcare:sec-companyconcept-extraction:v1\0".as_slice());
        extraction.extend_from_slice(manifest_digest.as_bytes());
        extraction.extend_from_slice(manifest.cas_blake3.as_bytes());
        extraction.extend_from_slice(
            &u64::try_from(source_index).map_err(|_| invalid("companyconcept row index overflow"))?.to_le_bytes(),
        );
        extraction.extend_from_slice(cell_digest.as_bytes());
        extraction.extend_from_slice(adapter_source_digest.as_bytes());
        facts.push(CompanyConceptFact {
            source_index, start, end, accession: accession.to_owned(), filed,
            fiscal_year, fiscal_period: fiscal_period.to_owned(), form: form.to_owned(),
            frame: frame.map(str::to_owned), value_usd, cell_digest,
            extraction_digest: Digest32::blake3(&extraction),
        });
    }
    facts.sort_by(|a, b| {
        (a.end, a.start, &a.accession).cmp(&(b.end, b.start, &b.accession))
    });
    Ok(CompanyConceptBatch {
        manifest_digest,
        manifest_bytes_digest: Digest32::blake3(manifest_bytes),
        as_of, cik,
        taxonomy: taxonomy.to_owned(), concept: concept.to_owned(),
        entity_name: entity_name.to_owned(), label: label.to_owned(),
        description: description.to_owned(), adapter_source_digest, facts, manifest,
    })
}

/// Operator CLI. All inputs are read-only; the entire batch is validated before
/// any stdout write. It performs no capture, ledger write or forecast resolution.
pub fn run_cli(args: &[String]) -> i32 {
    const USAGE: &str = "usage: fdcare-ingest edgar-read --manifest PATH --data PATH --as-of YYYY-MM-DD";
    let mut options = BTreeMap::new();
    if args.len() != 6 {
        eprintln!("{USAGE}");
        return 2;
    }
    for pair in args.as_chunks::<2>().0 {
        if !matches!(pair[0].as_str(), "--manifest" | "--data" | "--as-of")
            || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        {
            eprintln!("{USAGE}");
            return 2;
        }
    }
    let result = (|| {
        let manifest = read_bounded(Path::new(options["--manifest"]), MAX_MANIFEST_BYTES)
            .map_err(|_| invalid("cannot read bounded companyconcept manifest"))?;
        let data = read_bounded(Path::new(options["--data"]), MAX_COMPANYCONCEPT_BYTES)
            .map_err(|_| invalid("cannot read bounded companyconcept document"))?;
        let batch = read_companyconcept(&manifest, &data, date(options["--as-of"])?)?;
        io::stdout().lock().write_all(batch.to_jsonl().as_bytes())
            .map_err(|_| invalid("cannot write companyconcept output"))?;
        Ok::<i32, SnapshotRefusal>(batch.exit_code())
    })();
    match result {
        Ok(exit) => exit,
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}
