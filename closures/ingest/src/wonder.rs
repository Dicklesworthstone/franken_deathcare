//! Bounded native WONDER county/month export reader (BD-038).
//!
//! Reads operator exports only. No web scraping, capture attestation, witness or
//! forecast eligibility is created. The sidecar declares edition and vintages;
//! independent county and terms pins constrain the interpretation.
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::Path;

use fdcare_core::count::CountCell;
use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::registry::parse_toml;
use fdcare_core::rights::firewall::{detect_personal_data, push_json_str};
use fdcare_core::time::CivilDate;

use crate::delimited::DelimitedReader;
use crate::snapshot::{SnapshotRefusal, parse_civil_date_iso};

const MAX_EXPORT_BYTES: usize = 16 * 1024 * 1024;
const MAX_ROWS: usize = 100_000;
const MAX_SIDECAR_BYTES: usize = 16 * 1024;
const MAX_COUNTY_BYTES: usize = 128 * 1024;
const MAX_TERMS_BYTES: usize = 1024 * 1024;

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(Some("1.02".into()), detail)
}

fn special_refusal(code: u16, detail: &'static str) -> SnapshotRefusal {
    let catalog = fdcare_core::refusal::RefusalCatalog::embedded_m0();
    let entry = catalog.get_active(code).expect("registered M0 refusal");
    SnapshotRefusal {
        code: match code {
            101 => "FDCARE-REF-101",
            255 => "FDCARE-REF-255",
            _ => unreachable!(),
        },
        code_num: code,
        name: match code {
            101 => "BasisMismatch",
            _ => "WonderSuppressionViolation",
        },
        exit_code: i32::from(entry.exit.as_u8()),
        fix: match code {
            101 => "names the field",
            _ => "Emit \u{0060}Suppressed { lo: 0, hi: 9 }\u{0060}",
        },
        source_id: Some("1.02".into()),
        detail: detail.into(),
    }
}

/// Residence and occurrence are different measurands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WonderBasis {
    Residence,
    Occurrence,
}

impl WonderBasis {
    pub const fn lane(self) -> &'static str {
        match self {
            Self::Residence => "wonder-provisional-residence",
            Self::Occurrence => "wonder-provisional-occurrence",
        }
    }
}

/// Metadata supplied by the original export operator, never inferred from mtime.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WonderMetadata {
    pub basis: WonderBasis,
    pub edition: String,
    pub data_vintage: CivilDate,
    pub population_vintage: String,
    pub terms_sha256: Sha256,
    pub county_catalog_sha256: Sha256,
}

impl WonderMetadata {
    fn validate(&self) -> Result<(), SnapshotRefusal> {
        if self.population_vintage.trim().is_empty() {
            return Err(SnapshotRefusal::pop_vintage_missing(
                Some("1.02".into()),
                "missing population vintage",
            ));
        }
        if self.edition.trim().is_empty() {
            return Err(SnapshotRefusal::edition_rule_mismatch(
                Some("1.02".into()),
                "missing publisher edition",
            ));
        }
        if self.edition.len() > 128
            || self.population_vintage.len() > 128
            || self.edition.chars().any(char::is_control)
            || self.population_vintage.chars().any(char::is_control)
            || self.terms_sha256 == Sha256::from_bytes([0; 32])
            || self.county_catalog_sha256 == Sha256::from_bytes([0; 32])
        {
            return Err(invalid("invalid bounded metadata or source pin"));
        }
        check_pii(&self.edition)?;
        check_pii(&self.population_vintage)
    }

    /// Exactly six flat string fields; unknown and duplicate keys refuse.
    pub fn from_toml(bytes: &[u8]) -> Result<Self, SnapshotRefusal> {
        if bytes.len() > MAX_SIDECAR_BYTES {
            return Err(invalid("metadata byte budget exceeded"));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| invalid("invalid metadata UTF-8"))?;
        check_pii(text)?;
        let doc = parse_toml(text).map_err(|_| invalid("invalid WONDER metadata TOML"))?;
        let allowed = [
            "basis",
            "edition",
            "data_vintage",
            "pop_vintage",
            "terms_sha256",
            "county_catalog_sha256",
        ];
        if doc.root.keys().any(|key| !allowed.contains(&key.as_str())) {
            return Err(invalid("unknown WONDER metadata field"));
        }
        let string = |key: &str| {
            doc.get(key)
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
        };
        let missing = || {
            SnapshotRefusal::pop_vintage_missing(
                Some("1.02".into()),
                "WONDER requires data and population vintages",
            )
        };
        let data_vintage =
            parse_civil_date_iso(string("data_vintage").ok_or_else(missing)?, Some("1.02"))
                .map_err(|_| missing())?;
        let population_vintage = string("pop_vintage").ok_or_else(missing)?.to_owned();
        let edition = string("edition")
            .ok_or_else(|| {
                SnapshotRefusal::edition_rule_mismatch(
                    Some("1.02".into()),
                    "WONDER requires its publisher database edition",
                )
            })?
            .to_owned();
        let basis = match string("basis") {
            Some("residence") => WonderBasis::Residence,
            Some("occurrence") => WonderBasis::Occurrence,
            _ => {
                return Err(special_refusal(
                    101,
                    "basis must be residence or occurrence",
                ));
            }
        };
        let digest = |key: &str| {
            Sha256::from_hex(string(key).ok_or_else(|| invalid("missing source pin"))?)
                .map_err(|_| invalid("invalid source pin"))
        };
        let value = Self {
            basis,
            edition,
            data_vintage,
            population_vintage,
            terms_sha256: digest("terms_sha256")?,
            county_catalog_sha256: digest("county_catalog_sha256")?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Ordinary source missingness is not a shutdown or a released zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceCount {
    Count(CountCell),
    /// A withheld denominator has no published numeric interval. The mortality
    /// suppression bound must never be applied to a population denominator.
    Withheld,
    Missing,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceRate {
    Per100kMicros(i64),
    Suppressed,
    Unreliable,
    Missing,
    NotApplicable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WonderRow {
    pub county_fips: String,
    pub month: String,
    pub deaths: SourceCount,
    pub population: SourceCount,
    pub crude_rate: SourceRate,
    pub source_notes_digest: Digest32,
}

/// Changes are signed only when both vintages publish exact observations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revision {
    ObservedDelta(i128),
    ProtectedOrMissing,
    NewlyPublished,
    NoLongerPublished,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WonderBatch {
    pub metadata: WonderMetadata,
    pub raw_sha256: Sha256,
    pub publisher_notes_digest: Digest32,
    query_support_digest: Option<Digest32>,
    rows: Vec<WonderRow>,
}

impl WonderBatch {
    pub fn rows(&self) -> &[WonderRow] {
        &self.rows
    }

    /// Present only when the export carries a publisher query-criteria section.
    pub const fn query_support_digest(&self) -> Option<Digest32> {
        self.query_support_digest
    }

    /// Identity of sorted cells and their interpretation. Raw identity is separate.
    pub fn normalized_digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:wonder-native-read:v1\0".to_vec();
        for text in [
            self.metadata.basis.lane(),
            &self.metadata.edition,
            &self.metadata.data_vintage.to_string(),
            &self.metadata.population_vintage,
        ] {
            put_string(&mut bytes, text);
        }
        bytes.extend_from_slice(self.metadata.terms_sha256.as_bytes());
        bytes.extend_from_slice(self.metadata.county_catalog_sha256.as_bytes());
        bytes.extend_from_slice(self.publisher_notes_digest.as_bytes());
        for row in &self.rows {
            put_string(&mut bytes, &row_json(row));
        }
        Digest32::blake3(&bytes)
    }

    /// No subtraction of protected cells or totals; absent rows remain absent.
    pub fn revisions_from(
        &self,
        previous: &Self,
    ) -> Result<BTreeMap<(String, String), Revision>, SnapshotRefusal> {
        self.metadata.validate()?;
        previous.metadata.validate()?;
        if self.metadata.basis != previous.metadata.basis {
            return Err(special_refusal(
                101,
                "cannot compare residence and occurrence counts",
            ));
        }
        if self.metadata.terms_sha256 != previous.metadata.terms_sha256 {
            return Err(SnapshotRefusal::terms_drift_quarantined(
                Some("1.02".into()),
                "WONDER revisions require unchanged confirmed terms",
            ));
        }
        if self.query_support_digest.is_none()
            || self.query_support_digest != previous.query_support_digest
        {
            return Err(invalid(
                "revisions require identical published query support",
            ));
        }
        if self.metadata.edition != previous.metadata.edition
            || self.metadata.county_catalog_sha256 != previous.metadata.county_catalog_sha256
            || self.metadata.data_vintage <= previous.metadata.data_vintage
        {
            return Err(invalid(
                "revisions need increasing vintages and identical county and edition support",
            ));
        }
        let old: BTreeMap<_, _> = previous
            .rows
            .iter()
            .map(|r| ((r.county_fips.clone(), r.month.clone()), r.deaths))
            .collect();
        let new: BTreeMap<_, _> = self
            .rows
            .iter()
            .map(|r| ((r.county_fips.clone(), r.month.clone()), r.deaths))
            .collect();
        let keys: BTreeSet<_> = old.keys().chain(new.keys()).cloned().collect();
        Ok(keys
            .into_iter()
            .map(|key| {
                let delta = match (old.get(&key), new.get(&key)) {
                    (None, Some(_)) => Revision::NewlyPublished,
                    (Some(_), None) => Revision::NoLongerPublished,
                    (
                        Some(SourceCount::Count(CountCell::Observed(a))),
                        Some(SourceCount::Count(CountCell::Observed(b))),
                    ) => Revision::ObservedDelta(i128::from(*b) - i128::from(*a)),
                    _ => Revision::ProtectedOrMissing,
                };
                (key, delta)
            })
            .collect())
    }
}

fn check_pii(text: &str) -> Result<(), SnapshotRefusal> {
    if detect_personal_data(text).is_some()
        || text
            .split_whitespace()
            .any(|token| !token.contains("://") && token.contains('@') && token.contains('.'))
    {
        return Err(SnapshotRefusal::pii_at_ingest(
            Some("1.02".into()),
            "personal data detected in operator export",
        ));
    }
    Ok(())
}

fn parse_count(text: &str, mortality: bool) -> Result<SourceCount, SnapshotRefusal> {
    let count = match text.trim() {
        "Suppressed" | "*" if mortality => CountCell::wonder_suppressed(),
        "Suppressed" | "*" => return Ok(SourceCount::Withheld),
        "Missing" | "Not Available" | "" => return Ok(SourceCount::Missing),
        "Not Applicable" => return Ok(SourceCount::NotApplicable),
        text => CountCell::observed(parse_integer(text)?),
    };
    if mortality && count.validate_wonder_release().is_err() {
        return Err(special_refusal(
            255,
            "protected mortality count must remain a suppressed interval",
        ));
    }
    Ok(SourceCount::Count(count))
}

fn parse_integer(text: &str) -> Result<u64, SnapshotRefusal> {
    let parts: Vec<_> = text.split(',').collect();
    if parts
        .iter()
        .any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        || (parts.len() > 1 && (parts[0].len() > 3 || parts[1..].iter().any(|p| p.len() != 3)))
    {
        return Err(invalid("invalid exact WONDER count"));
    }
    parts
        .concat()
        .parse()
        .map_err(|_| invalid("WONDER count exceeds u64"))
}

fn parse_rate(text: &str) -> Result<SourceRate, SnapshotRefusal> {
    match text.trim() {
        "Suppressed" | "*" => Ok(SourceRate::Suppressed),
        "Unreliable" => Ok(SourceRate::Unreliable),
        "Missing" | "Not Available" | "" => Ok(SourceRate::Missing),
        "Not Applicable" => Ok(SourceRate::NotApplicable),
        text => {
            let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
            if fraction.len() > 6 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                return Err(invalid("invalid fixed-point WONDER rate"));
            }
            let whole =
                i64::try_from(parse_integer(whole)?).map_err(|_| invalid("rate overflow"))?;
            let frac = if fraction.is_empty() {
                0
            } else {
                fraction
                    .parse::<i64>()
                    .map_err(|_| invalid("rate fraction"))?
                    * 10_i64.pow(6 - fraction.len() as u32)
            };
            let value = whole
                .checked_mul(1_000_000)
                .and_then(|v| v.checked_add(frac))
                .ok_or_else(|| invalid("rate overflow"))?;
            Ok(SourceRate::Per100kMicros(value))
        }
    }
}

fn month(text: &str) -> Result<String, SnapshotRefusal> {
    let bytes = text.as_bytes();
    if bytes.len() != 7
        || !matches!(bytes[4], b'-' | b'/')
        || !bytes[..4].iter().chain(&bytes[5..]).all(u8::is_ascii_digit)
    {
        return Err(invalid("invalid WONDER month code"));
    }
    let year = text[..4].parse::<i16>().map_err(|_| invalid("year"))?;
    let month = text[5..].parse::<u8>().map_err(|_| invalid("month"))?;
    CivilDate::new(year, month, 1).map_err(|_| invalid("calendar month"))?;
    Ok(format!("{year:04}-{month:02}"))
}

/// Validate the entire export before returning any rows, never partial success.
pub fn parse_export(
    bytes: &[u8],
    metadata: WonderMetadata,
    counties: &[u8],
    terms: &[u8],
) -> Result<WonderBatch, SnapshotRefusal> {
    metadata.validate()?;
    if bytes.len() > MAX_EXPORT_BYTES
        || counties.len() > MAX_COUNTY_BYTES
        || terms.len() > MAX_TERMS_BYTES
    {
        return Err(invalid("WONDER input exceeds byte budget"));
    }
    if terms.is_empty() || Sha256::digest(terms) != metadata.terms_sha256 {
        return Err(SnapshotRefusal::terms_drift_quarantined(
            Some("1.02".into()),
            "terms differ from the operator pin",
        ));
    }
    if Sha256::digest(counties) != metadata.county_catalog_sha256 {
        return Err(invalid("county catalog differs from its pin"));
    }
    let county_text = std::str::from_utf8(counties).map_err(|_| invalid("county catalog UTF-8"))?;
    let mut county_set = BTreeSet::new();
    for code in county_text.lines() {
        if code.len() != 5 || !code.bytes().all(|b| b.is_ascii_digit()) || !county_set.insert(code)
        {
            return Err(invalid(
                "county catalog requires distinct five-digit FIPS rows",
            ));
        }
    }
    if county_set.is_empty() || county_set.len() > 10_000 {
        return Err(invalid("empty or oversized county catalog"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("WONDER UTF-8"))?;
    check_pii(text)?;
    let mut reader = DelimitedReader::new(bytes, b'\t', MAX_EXPORT_BYTES)?;
    let header = reader
        .next_record()?
        .ok_or_else(|| invalid("missing header"))?;
    let required = [
        "County",
        "County Code",
        "Month",
        "Month Code",
        "Deaths",
        "Population",
        "Crude Rate",
    ];
    let mut columns = BTreeMap::new();
    for (i, name) in header.iter().enumerate() {
        if (!required.contains(&name.as_str()) && name != "Notes")
            || columns.insert(name.as_str(), i).is_some()
        {
            return Err(invalid("unknown or duplicate WONDER column"));
        }
    }
    if required.iter().any(|key| !columns.contains_key(key)) {
        return Err(invalid("missing WONDER column"));
    }
    let mut rows = BTreeMap::new();
    let mut notes = Vec::new();
    let mut query_support = Vec::new();
    let mut has_query_support = false;
    let mut query_section_open = false;
    let mut query_entries = 0usize;
    let mut ambiguous_query_support = false;
    let mut in_notes = false;
    while let Some(record) = reader.next_record()? {
        if record.iter().all(|s| s.is_empty()) {
            query_section_open = false;
            continue;
        }
        if record[0].trim().starts_with("---") && record[1..].iter().all(|s| s.is_empty()) {
            in_notes = true;
            query_section_open = false;
            continue;
        }
        if in_notes {
            for value in &record {
                put_string(&mut notes, value);
            }
            for value in &record {
                let note = value.trim();
                if matches!(
                    note.trim_end_matches(':'),
                    "Query Parameters" | "Query Criteria"
                ) {
                    ambiguous_query_support |= has_query_support;
                    has_query_support = true;
                    query_section_open = true;
                } else if matches!(
                    note.trim_end_matches(':'),
                    "Notes" | "Citation" | "Suggested Citation" | "Caveats"
                ) {
                    query_section_open = false;
                } else if query_section_open
                    && !note.is_empty()
                    && !note.starts_with("Data Vintage:")
                    && !note.starts_with("Population Vintage:")
                {
                    query_entries += 1;
                    // Bind filters such as age, cause, sex and race, not the
                    // retrieval date in a separate citation section. Edition,
                    // basis, county support and terms are checked independently.
                    put_string(&mut query_support, note);
                }
                if let Some((key, value)) = value.split_once(':') {
                    let expected = match key.trim() {
                        "Data Vintage" => Some(metadata.data_vintage.to_string()),
                        "Population Vintage" => Some(metadata.population_vintage.clone()),
                        "Basis" => Some(
                            match metadata.basis {
                                WonderBasis::Residence => "residence",
                                WonderBasis::Occurrence => "occurrence",
                            }
                            .into(),
                        ),
                        _ => None,
                    };
                    if expected.is_some_and(|expected| expected != value.trim()) {
                        return Err(invalid("publisher notes disagree with metadata"));
                    }
                }
            }
            continue;
        }
        if record.len() != header.len() || rows.len() == MAX_ROWS {
            return Err(invalid("ragged or oversized WONDER table"));
        }
        let at = |key: &str| record[columns[key]].trim();
        let county = at("County Code");
        if !county_set.contains(county) {
            return Err(invalid("county absent from pinned catalog"));
        }
        let period = month(at("Month Code"))?;
        let deaths = parse_count(at("Deaths"), true)?;
        let population = parse_count(at("Population"), false)?;
        let crude_rate = parse_rate(at("Crude Rate"))?;
        if !matches!(deaths, SourceCount::Count(CountCell::Observed(_)))
            && matches!(crude_rate, SourceRate::Per100kMicros(_))
        {
            return Err(special_refusal(
                255,
                "numeric rate cannot expose a protected or missing count",
            ));
        }
        let source_notes_digest = Digest32::blake3(
            columns
                .get("Notes")
                .map_or(b"".as_slice(), |i| record[*i].as_bytes()),
        );
        let row = WonderRow {
            county_fips: county.into(),
            month: period.clone(),
            deaths,
            population,
            crude_rate,
            source_notes_digest,
        };
        if rows.insert((county.to_owned(), period), row).is_some() {
            return Err(invalid("duplicate county/month"));
        }
    }
    if rows.is_empty() {
        return Err(invalid("no WONDER observation rows"));
    }
    Ok(WonderBatch {
        metadata,
        raw_sha256: Sha256::digest(bytes),
        publisher_notes_digest: Digest32::blake3(&notes),
        query_support_digest: (has_query_support && query_entries > 0 && !ambiguous_query_support)
            .then(|| Digest32::blake3(&query_support)),
        rows: rows.into_values().collect(),
    })
}

fn put_string(bytes: &mut Vec<u8>, text: &str) {
    bytes.extend_from_slice(&(text.len() as u64).to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
}

fn quoted(text: &str) -> String {
    let mut out = String::new();
    push_json_str(&mut out, text);
    out
}

fn count_json(value: SourceCount) -> String {
    match value {
        SourceCount::Count(CountCell::Observed(n)) => {
            format!("{{\"kind\":\"observed\",\"value\":\"{n}\"}}")
        }
        SourceCount::Count(CountCell::Suppressed { lo, hi }) => {
            format!("{{\"kind\":\"suppressed\",\"lo\":\"{lo}\",\"hi\":\"{hi}\"}}")
        }
        SourceCount::Count(CountCell::MissingShutdown) => "{\"kind\":\"missing-shutdown\"}".into(),
        SourceCount::Withheld => "{\"kind\":\"withheld\"}".into(),
        SourceCount::Missing => "{\"kind\":\"missing\"}".into(),
        SourceCount::NotApplicable => "{\"kind\":\"not-applicable\"}".into(),
    }
}

fn row_json(row: &WonderRow) -> String {
    let rate = match row.crude_rate {
        SourceRate::Per100kMicros(n) => {
            format!("{{\"kind\":\"released\",\"micros_per_100k\":\"{n}\"}}")
        }
        SourceRate::Suppressed => "{\"kind\":\"suppressed\"}".into(),
        SourceRate::Unreliable => "{\"kind\":\"unreliable\"}".into(),
        SourceRate::Missing => "{\"kind\":\"missing\"}".into(),
        SourceRate::NotApplicable => "{\"kind\":\"not-applicable\"}".into(),
    };
    format!(
        "{{\"county_fips\":{},\"month\":{},\"deaths\":{},\"population\":{},\"crude_rate\":{},\"source_notes_digest\":\"{}\"}}",
        quoted(&row.county_fips),
        quoted(&row.month),
        count_json(row.deaths),
        count_json(row.population),
        rate,
        row.source_notes_digest
    )
}

fn read_file(path: &str, max: usize) -> Result<Vec<u8>, SnapshotRefusal> {
    let file = std::fs::File::open(Path::new(path)).map_err(|_| {
        SnapshotRefusal::source_missing(Some("1.02".into()), "cannot open WONDER input")
    })?;
    let metadata = file
        .metadata()
        .map_err(|_| invalid("cannot inspect input"))?;
    if !metadata.is_file() || metadata.len() > max as u64 {
        return Err(invalid("input must be a bounded regular file"));
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid("input read failed"))?;
    if bytes.len() > max {
        return Err(invalid("input grew beyond budget"));
    }
    Ok(bytes)
}

/// Read-only operator command emitting a summary followed by normalized JSONL rows.
pub fn run_cli(args: &[String]) -> i32 {
    let mut options = BTreeMap::new();
    if args.len() != 8
        || args.as_chunks::<2>().0.iter().any(|pair| {
            !matches!(
                pair[0].as_str(),
                "--config" | "--data" | "--counties" | "--terms"
            ) || options.insert(pair[0].as_str(), pair[1].as_str()).is_some()
        })
    {
        eprintln!(
            "usage: fdcare-ingest wonder-read --config META.toml --data EXPORT.tsv --counties PINNED_FIPS.txt --terms TERMS.txt"
        );
        return 2;
    }
    let result = (|| {
        let metadata =
            WonderMetadata::from_toml(&read_file(options["--config"], MAX_SIDECAR_BYTES)?)?;
        let bytes = read_file(options["--data"], MAX_EXPORT_BYTES)?;
        let counties = read_file(options["--counties"], MAX_COUNTY_BYTES)?;
        let terms = read_file(options["--terms"], MAX_TERMS_BYTES)?;
        parse_export(&bytes, metadata, &counties, &terms)
    })();
    match result {
        Ok(batch) => {
            let out = std::io::stdout();
            let mut out = out.lock();
            let write = (|| -> std::io::Result<()> {
                writeln!(
                    out,
                    "{{\"ok\":true,\"command\":\"wonder-read\",\"lane\":{},\"edition\":{},\"data_vintage\":{},\"pop_vintage\":{},\"metadata_basis\":\"operator-declared\",\"terms_sha256\":\"{}\",\"county_catalog_sha256\":\"{}\",\"raw_sha256\":\"{}\",\"normalized_digest\":\"{}\",\"publisher_notes_digest\":\"{}\",\"row_count\":\"{}\",\"witnessed\":false}}",
                    quoted(batch.metadata.basis.lane()),
                    quoted(&batch.metadata.edition),
                    quoted(&batch.metadata.data_vintage.to_string()),
                    quoted(&batch.metadata.population_vintage),
                    batch.metadata.terms_sha256,
                    batch.metadata.county_catalog_sha256,
                    batch.raw_sha256,
                    batch.normalized_digest(),
                    batch.publisher_notes_digest,
                    batch.rows.len()
                )?;
                for row in batch.rows() {
                    writeln!(out, "{}", row_json(row))?;
                }
                out.flush()
            })();
            if write.is_err() { 5 } else { 0 }
        }
        Err(error) => {
            println!("{}", error.to_json_line());
            error.exit_code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const COUNTIES: &[u8] = b"01001\n01003\n01005\n01007\n";
    const TERMS: &[u8] = b"synthetic test terms, not a live capture";
    const HEADER: &str = "County\tCounty Code\tMonth\tMonth Code\tDeaths\tPopulation\tCrude Rate\n";

    fn metadata() -> WonderMetadata {
        WonderMetadata {
            basis: WonderBasis::Residence,
            edition: "synthetic-provisional-v1".into(),
            data_vintage: CivilDate::new(2026, 11, 30).unwrap(),
            population_vintage: "synthetic-pop-2025".into(),
            terms_sha256: Sha256::digest(TERMS),
            county_catalog_sha256: Sha256::digest(COUNTIES),
        }
    }
    fn row(county: &str, count: &str, rate: &str) -> String {
        format!("Synthetic County\t{county}\tJanuary\t2026/01\t{count}\t100,000\t{rate}\n")
    }
    fn parse(rows: &str) -> Result<WonderBatch, SnapshotRefusal> {
        parse_export(
            format!("{HEADER}{rows}---\nQuery Parameters:\nGroup By: County; Month\nAll Causes\n")
                .as_bytes(),
            metadata(),
            COUNTIES,
            TERMS,
        )
    }
    #[test]
    fn zero_suppression_missing_and_unreliable_remain_distinct() {
        let batch = parse(
            &[
                row("01001", "0", "0.0"),
                row("01003", "Suppressed", "Suppressed"),
                row("01005", "Missing", "Not Applicable"),
                row("01007", "12", "Unreliable"),
            ]
            .concat(),
        )
        .unwrap();
        assert_eq!(
            batch.rows()[0].deaths,
            SourceCount::Count(CountCell::Observed(0))
        );
        assert_eq!(
            batch.rows()[1].deaths,
            SourceCount::Count(CountCell::wonder_suppressed())
        );
        assert_eq!(batch.rows()[2].deaths, SourceCount::Missing);
        assert_eq!(batch.rows()[3].crude_rate, SourceRate::Unreliable);
        assert_eq!(
            batch.rows()[0].population,
            SourceCount::Count(CountCell::Observed(100_000))
        );
    }
    #[test]
    fn protected_counts_and_rate_side_channels_refuse_255() {
        for n in 1..=9 {
            assert_eq!(
                parse(&row("01001", &n.to_string(), "Unreliable"))
                    .unwrap_err()
                    .code_num,
                255
            );
        }
        for count in ["Suppressed", "Missing"] {
            assert_eq!(parse(&row("01001", count, "7")).unwrap_err().code_num, 255);
        }
    }
    #[test]
    fn withheld_population_does_not_inherit_the_mortality_interval() {
        let batch =
            parse(&row("01001", "Suppressed", "Suppressed").replace("100,000", "Suppressed"))
                .unwrap();
        assert_eq!(batch.rows()[0].population, SourceCount::Withheld);
        assert_eq!(
            batch.rows()[0].deaths,
            SourceCount::Count(CountCell::wonder_suppressed())
        );
        assert!(row_json(&batch.rows()[0]).contains("\"population\":{\"kind\":\"withheld\"}"));
    }
    #[test]
    fn every_row_permutation_has_one_normalized_digest() {
        let rows = [
            row("01001", "0", "0"),
            row("01003", "12", "12.0"),
            row("01005", "Suppressed", "Suppressed"),
        ];
        let expected = parse(&rows.concat()).unwrap().normalized_digest();
        for indices in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            assert_eq!(
                parse(&indices.iter().map(|&i| rows[i].clone()).collect::<String>())
                    .unwrap()
                    .normalized_digest(),
                expected
            );
        }
    }
    #[test]
    fn bom_crlf_quotes_notes_and_fixed_point_rates() {
        let raw = format!("\u{feff}{HEADER}{}---\nData Vintage: 2026-11-30\nPopulation Vintage: synthetic-pop-2025\n", row("01001", "12", "12.000001"))
            .replace("Synthetic County", "\"Synthetic \"\"County\"\"\"").replace('\n', "\r\n");
        let batch = parse_export(raw.as_bytes(), metadata(), COUNTIES, TERMS).unwrap();
        assert_eq!(
            batch.rows()[0].crude_rate,
            SourceRate::Per100kMicros(12_000_001)
        );
        assert_ne!(batch.publisher_notes_digest, Digest32::blake3(b""));
    }
    #[test]
    fn unknown_county_duplicate_ragged_calendar_and_note_conflict_refuse() {
        let good = row("01001", "12", "12");
        for text in [
            row("99999", "12", "12"),
            good.repeat(2),
            good.replace("2026/01", "2026/13"),
            good.replace("\t12\n", "\n"),
        ] {
            assert_eq!(parse(&text).unwrap_err().code_num, 251);
        }
        assert_eq!(
            parse(&format!("{good}---\nData Vintage: 2026-10-31\n"))
                .unwrap_err()
                .code_num,
            251
        );
    }
    #[test]
    fn pins_and_pii_checked_before_returning_any_cell() {
        let good = format!("{HEADER}{}", row("01001", "12", "12"));
        assert_eq!(
            parse_export(good.as_bytes(), metadata(), COUNTIES, b"changed terms")
                .unwrap_err()
                .code_num,
            260
        );
        assert_eq!(
            parse_export(good.as_bytes(), metadata(), b"01001\n", TERMS)
                .unwrap_err()
                .code_num,
            251
        );
        for private in [
            "123-45-6789",
            "person@example.test",
            "decedent: Private Name",
        ] {
            let text = format!("{good}---\nhttps://example.test\n{private}\n");
            assert_eq!(
                parse_export(text.as_bytes(), metadata(), COUNTIES, TERMS)
                    .unwrap_err()
                    .code_num,
                258
            );
        }
        assert_eq!(
            parse_export(
                &vec![b'x'; MAX_EXPORT_BYTES + 1],
                metadata(),
                COUNTIES,
                TERMS
            )
            .unwrap_err()
            .code_num,
            251
        );
    }
    #[test]
    fn signed_revisions_never_recover_protected_or_missing_values() {
        let old = parse(
            &[
                row("01001", "12", "12"),
                row("01003", "Suppressed", "Suppressed"),
                row("01007", "10", "10"),
            ]
            .concat(),
        )
        .unwrap();
        let mut new = parse(
            &[
                row("01001", "11", "11"),
                row("01003", "10", "10"),
                row("01005", "0", "0"),
            ]
            .concat(),
        )
        .unwrap();
        new.metadata.data_vintage = CivilDate::new(2026, 12, 1).unwrap();
        let revisions = new.revisions_from(&old).unwrap();
        let key = |county: &str| (county.into(), "2026-01".into());
        assert_eq!(revisions[&key("01001")], Revision::ObservedDelta(-1));
        assert_eq!(revisions[&key("01003")], Revision::ProtectedOrMissing);
        assert_eq!(revisions[&key("01005")], Revision::NewlyPublished);
        assert_eq!(revisions[&key("01007")], Revision::NoLongerPublished);
        new.metadata.basis = WonderBasis::Occurrence;
        assert_eq!(new.revisions_from(&old).unwrap_err().code_num, 101);
    }
    #[test]
    fn revisions_bind_query_support_and_terms_and_require_known_query() {
        let raw = format!(
            "{HEADER}{}---\nCitation:\nRetrieved: 2026-11-30\n---\nQuery Parameters:\nCause: All Causes\nData Vintage: 2026-11-30\n",
            row("01001", "12", "Unreliable")
        );
        let old = parse_export(raw.as_bytes(), metadata(), COUNTIES, TERMS).unwrap();
        let mut next_metadata = metadata();
        next_metadata.data_vintage = CivilDate::new(2026, 12, 1).unwrap();
        let next_raw = raw
            .replace("2026-11-30", "2026-12-01")
            .replace("\t12\t", "\t11\t");
        let current =
            parse_export(next_raw.as_bytes(), next_metadata.clone(), COUNTIES, TERMS).unwrap();
        assert_eq!(
            current.revisions_from(&old).unwrap().values().next(),
            Some(&Revision::ObservedDelta(-1))
        );
        let changed_query = parse_export(
            next_raw.replace("All Causes", "Selected Causes").as_bytes(),
            next_metadata.clone(),
            COUNTIES,
            TERMS,
        )
        .unwrap();
        assert_eq!(
            changed_query.revisions_from(&old).unwrap_err().code_num,
            251
        );
        let missing_query = parse_export(
            format!("{HEADER}{}", row("01001", "11", "Unreliable")).as_bytes(),
            next_metadata,
            COUNTIES,
            TERMS,
        )
        .unwrap();
        assert_eq!(
            missing_query.revisions_from(&old).unwrap_err().code_num,
            251
        );
        let mut changed_terms = current;
        changed_terms.metadata.terms_sha256 = Sha256::digest(b"different confirmed terms");
        assert_eq!(
            changed_terms.revisions_from(&old).unwrap_err().code_num,
            260
        );
    }
    #[test]
    fn metadata_requires_vintages_edition_and_valid_pins() {
        let config = format!(
            "basis = \"residence\"\nedition = \"synthetic-provisional-v1\"\ndata_vintage = \"2026-11-30\"\npop_vintage = \"synthetic-pop-2025\"\nterms_sha256 = \"{}\"\ncounty_catalog_sha256 = \"{}\"\n",
            Sha256::digest(TERMS),
            Sha256::digest(COUNTIES)
        );
        assert_eq!(
            WonderMetadata::from_toml(config.as_bytes()).unwrap(),
            metadata()
        );
        assert_eq!(
            WonderMetadata::from_toml(
                config
                    .replace("data_vintage = \"2026-11-30\"\n", "")
                    .as_bytes()
            )
            .unwrap_err()
            .code_num,
            252
        );
        assert_eq!(
            WonderMetadata::from_toml(
                config
                    .replace("edition = \"synthetic-provisional-v1\"\n", "")
                    .as_bytes()
            )
            .unwrap_err()
            .code_num,
            271
        );
        assert!(
            WonderMetadata::from_toml(format!("{config}basis = \"occurrence\"\n").as_bytes())
                .is_err()
        );
    }
}
