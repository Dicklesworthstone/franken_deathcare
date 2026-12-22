//! Shared bounded native WONDER county/month export reader (BD-038, BD-045).
//!
//! The ingest closure and world use this same pure parser and exact native
//! interpretation. I/O, source admission, capture and publication remain outside it.
//!
//! Reads operator exports only. No web scraping, capture attestation, witness or
//! forecast eligibility is created. The sidecar declares edition and vintages;
//! independent county and terms pins constrain the interpretation.
//!
//! The provisional database heads its place columns `Residence County` or `Occurrence County`, sums
//! rows in `Total` lines unless told not to, and dates itself in a caveat ("Deaths occurring through
//! ... as of ..."). A heading or date that disagrees with the sidecar refuses.
use std::collections::{BTreeMap, BTreeSet};

use crate::count::CountCell;
use crate::ids::{Digest32, Sha256};
use crate::registry::parse_toml;
use crate::rights::firewall::{detect_personal_data, push_json_str};
use crate::time::CivilDate;

use super::native_delimited::DelimitedReader;
use super::source_manifest::{SnapshotRefusal, wire::parse_civil_date_iso};

pub const MAX_EXPORT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_ROWS: usize = 100_000;
pub const MAX_SIDECAR_BYTES: usize = 16 * 1024;
pub const MAX_COUNTY_BYTES: usize = 128 * 1024;
pub const MAX_TERMS_BYTES: usize = 1024 * 1024;

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(Some("1.02".into()), detail)
}

fn special_refusal(code: u16, detail: &'static str) -> SnapshotRefusal {
    let catalog = crate::refusal::RefusalCatalog::embedded_m0();
    let entry = catalog.get_active(code).expect("registered M0 refusal");
    SnapshotRefusal {
        code: match code {
            101 => "FDCARE-REF-101",
            255 => "FDCARE-REF-255",
            726 => "FDCARE-REF-726",
            _ => unreachable!(),
        },
        code_num: code,
        name: match code {
            101 => "BasisMismatch",
            726 => "ExposureVintageMismatch",
            _ => "WonderSuppressionViolation",
        },
        exit_code: i32::from(entry.exit.as_u8()),
        fix: match code {
            101 => "names the field",
            726 => "`fdcare demand show --geo G`",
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
    /// The publisher's 95% confidence limits in micros per 100,000, when the export carries both.
    pub crude_rate_ci95: Option<(i64, i64)>,
    pub source_notes_digest: Digest32,
}

/// The ages a query selects, read from its published criteria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgeScope {
    /// No age criterion: the publisher prints none for all ages.
    All,
    Infant,
    /// Any other selection, one that merely includes infants among them.
    Groups,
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
    ages: AgeScope,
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

    /// Known only together with the criteria it is read from.
    pub const fn age_scope(&self) -> Option<AgeScope> {
        match self.query_support_digest {
            Some(_) => Some(self.ages),
            None => None,
        }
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
    /// Both captures must retain the same population vintage (726), even when
    /// county/month identifiers and observed counts are otherwise unchanged.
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
        if self.metadata.population_vintage != previous.metadata.population_vintage {
            return Err(special_refusal(
                726,
                "WONDER revisions require identical population vintages",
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

/// One line of the query criteria, if it selects ages.
fn age_criterion(note: &str) -> Option<AgeScope> {
    let (key, value) = note.split_once(':')?;
    let (key, value) = (key.trim(), value.trim());
    if key != "Age" && !key.ends_with("Age Groups") && !key.ends_with("Ages") {
        return None;
    }
    Some(match value {
        "All" | "All Ages" => AgeScope::All,
        "< 1 year" | "under 1 year" => AgeScope::Infant,
        _ if key == "Infant Age Groups" => AgeScope::Infant,
        _ => AgeScope::Groups,
    })
}

/// One line of the query criteria, if it selects places inside a state: by county, each with its
/// five-digit code as in "Autauga County, AL (01001)", or by how urban a county is. A whole state has
/// two digits, as in "Alabama (01)".
fn narrows_states(note: &str) -> bool {
    let Some((key, value)) = note.split_once(':') else {
        return false;
    };
    let county = value.split('(').skip(1).any(|rest| {
        rest.split_once(')')
            .is_some_and(|(code, _)| code.len() == 5 && code.bytes().all(|b| b.is_ascii_digit()))
    });
    county || (key.trim().ends_with("Urbanization") && !value.trim().starts_with("All"))
}

/// The date the database states for itself: "Deaths occurring through October 07, 2023 as of
/// October 15, 2023."
fn stated_vintage(note: &str) -> Result<Option<CivilDate>, SnapshotRefusal> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let Some((_, date)) = note
        .split_once("Deaths occurring through ")
        .and_then(|(_, rest)| rest.split_once(" as of "))
    else {
        return Ok(None);
    };
    let unreadable = || invalid("the publisher's own date is unreadable");
    let words: Vec<&str> = date
        .trim()
        .trim_end_matches('.')
        .split([' ', ','])
        .filter(|word| !word.is_empty())
        .collect();
    let [month, day, year] = words[..] else {
        return Err(unreadable());
    };
    let month = MONTHS
        .iter()
        .position(|name| *name == month)
        .ok_or_else(unreadable)?;
    CivilDate::new(
        year.parse().map_err(|_| unreadable())?,
        month as u8 + 1,
        day.parse().map_err(|_| unreadable())?,
    )
    .map(Some)
    .map_err(|_| unreadable())
}

/// A heading without its basis, and the basis it states.
fn split_basis(name: &str) -> (Option<WonderBasis>, &str) {
    for (word, basis) in [
        ("Residence ", WonderBasis::Residence),
        ("Occurrence ", WonderBasis::Occurrence),
    ] {
        if let Some(plain) = name.strip_prefix(word) {
            return (Some(basis), plain);
        }
    }
    (None, name)
}

/// Validate the entire export before returning any rows, never partial success.
///
/// A place is a county or a whole state, from an export grouped by state or from a state's `Total`
/// beside its counties. The county catalog lists a state as its FIPS code with county `000`. Where the
/// criteria select places inside a state, its row sums only those: its `Total` is then no cell, and an
/// export grouped by state refuses.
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
    let required = ["Month", "Month Code", "Deaths", "Population", "Crude Rate"];
    let limits = [
        "Crude Rate Lower 95% Confidence Interval",
        "Crude Rate Upper 95% Confidence Interval",
    ];
    let mut columns = BTreeMap::new();
    let mut stated_basis = None;
    for (i, name) in header.iter().enumerate() {
        let (basis, plain) = split_basis(name);
        let known = if matches!(plain, "County" | "County Code" | "State" | "State Code") {
            if stated_basis.is_some_and(|stated| stated != basis) {
                return Err(invalid("WONDER columns name places on different bases"));
            }
            stated_basis = Some(basis);
            true
        } else {
            basis.is_none()
                && (plain == "Notes" || required.contains(&plain) || limits.contains(&plain))
        };
        if !known || columns.insert(plain, i).is_some() {
            return Err(invalid("unknown or duplicate WONDER column"));
        }
    }
    // Both columns of a pair, or neither.
    let pair = |names: [&str; 2]| match names.map(|name| columns.contains_key(name)) {
        [true, true] => Ok(true),
        [false, false] => Ok(false),
        _ => Err(invalid("missing WONDER column")),
    };
    let has_limits = pair(limits)?;
    let has_county = pair(["County", "County Code"])?;
    let has_state = pair(["State", "State Code"])?;
    if !(has_county || has_state) || required.iter().any(|key| !columns.contains_key(key)) {
        return Err(invalid("missing WONDER column"));
    }
    if let Some(Some(basis)) = stated_basis
        && basis != metadata.basis
    {
        return Err(special_refusal(
            101,
            "the export's columns state another basis than its metadata",
        ));
    }
    let mut rows = BTreeMap::new();
    let mut notes = Vec::new();
    let mut query_support = Vec::new();
    let mut has_query_support = false;
    let mut query_section_open = false;
    let mut query_entries = 0usize;
    let mut ambiguous_query_support = false;
    let mut ages = None;
    let mut parts_of_states = false;
    let mut state_totals = Vec::new();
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
                    && !note.starts_with("Title:")
                    && !note.starts_with("Data Vintage:")
                    && !note.starts_with("Population Vintage:")
                {
                    query_entries += 1;
                    parts_of_states |= narrows_states(note);
                    if let Some(scope) = age_criterion(note) {
                        ambiguous_query_support |= ages.is_some();
                        ages = Some(scope);
                    }
                    // Bind filters such as age, cause, sex and race, not the
                    // operator's title for the file or the retrieval date in
                    // a separate citation section. Edition,
                    // basis, county support and terms are checked independently.
                    put_string(&mut query_support, note);
                }
                if stated_vintage(note)?.is_some_and(|date| date != metadata.data_vintage) {
                    return Err(invalid("publisher notes disagree with metadata"));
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
        let total = columns.contains_key("Notes") && at("Notes") == "Total";
        let place = if has_county && !(total && has_state && at("County Code").is_empty()) {
            at("County Code").to_owned()
        } else {
            format!("{}000", at("State Code"))
        };
        // A state's own total for one month is a cell of that state, if the catalog lists it. Every
        // other total sums a row's months or places and has no cell; the raw bytes keep it.
        if total
            && (!place.ends_with("000")
                || at("Month Code").is_empty()
                || !county_set.contains(place.as_str()))
        {
            continue;
        }
        if has_state && (at("State Code").len() != 2 || !place.starts_with(at("State Code"))) {
            return Err(invalid("state and county codes disagree"));
        }
        if !county_set.contains(place.as_str()) {
            return Err(invalid("county absent from pinned catalog"));
        }
        let period = month(at("Month Code"))?;
        let deaths = parse_count(at("Deaths"), true)?;
        let population = parse_count(at("Population"), false)?;
        let crude_rate = parse_rate(at("Crude Rate"))?;
        let crude_rate_ci95 = if has_limits {
            match (parse_rate(at(limits[0]))?, parse_rate(at(limits[1]))?) {
                (SourceRate::Per100kMicros(lo), SourceRate::Per100kMicros(hi)) => Some((lo, hi)),
                (SourceRate::Per100kMicros(_), _) | (_, SourceRate::Per100kMicros(_)) => {
                    return Err(invalid("one confidence limit without the other"));
                }
                _ => None,
            }
        } else {
            None
        };
        if !matches!(deaths, SourceCount::Count(CountCell::Observed(_)))
            && (matches!(crude_rate, SourceRate::Per100kMicros(_)) || crude_rate_ci95.is_some())
        {
            return Err(special_refusal(
                255,
                "numeric rate cannot expose a protected or missing count",
            ));
        }
        if let Some((lo, hi)) = crude_rate_ci95
            && (lo > hi
                || matches!(crude_rate, SourceRate::Per100kMicros(rate) if !(lo..=hi).contains(&rate)))
        {
            return Err(invalid("a rate lies outside its confidence limits"));
        }
        let source_notes_digest = Digest32::blake3(
            columns
                .get("Notes")
                .map_or(b"".as_slice(), |i| record[*i].as_bytes()),
        );
        let row = WonderRow {
            county_fips: place.clone(),
            month: period.clone(),
            deaths,
            population,
            crude_rate,
            crude_rate_ci95,
            source_notes_digest,
        };
        if total {
            state_totals.push((place.clone(), period.clone()));
        }
        if rows.insert((place, period), row).is_some() {
            return Err(invalid("duplicate county/month"));
        }
    }
    // The criteria stand below the table.
    if parts_of_states {
        for key in &state_totals {
            rows.remove(key);
        }
        if rows.keys().any(|(place, _)| place.ends_with("000")) {
            return Err(invalid(
                "a state's row sums only the places its criteria select",
            ));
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
        ages: ages.unwrap_or(AgeScope::All),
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
    // Only an export with limits has the field, so the others keep their recorded digests.
    let limits = row.crude_rate_ci95.map_or_else(String::new, |(lo, hi)| {
        format!(",\"crude_rate_ci95\":{{\"lo_micros_per_100k\":\"{lo}\",\"hi_micros_per_100k\":\"{hi}\"}}")
    });
    format!(
        "{{\"county_fips\":{},\"month\":{},\"deaths\":{},\"population\":{},\"crude_rate\":{rate}{limits},\"source_notes_digest\":\"{}\"}}",
        quoted(&row.county_fips),
        quoted(&row.month),
        count_json(row.deaths),
        count_json(row.population),
        row.source_notes_digest
    )
}

impl WonderRow {
    /// Canonical internal source interpretation, identical to the ingest
    /// adapter's row encoding. This is not a publication or release view.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        row_json(self)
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
    fn revisions_require_matching_population_vintages_even_for_identical_rows() {
        let raw = format!(
            "{HEADER}{}---\nQuery Parameters:\nGroup By: County; Month\nAll Causes\n",
            row("01001", "12", "Unreliable")
        );
        let previous = parse_export(raw.as_bytes(), metadata(), COUNTIES, TERMS).unwrap();
        let mut next_metadata = metadata();
        next_metadata.data_vintage = CivilDate::new(2026, 12, 1).unwrap();
        let unchanged =
            parse_export(raw.as_bytes(), next_metadata.clone(), COUNTIES, TERMS).unwrap();
        let key = (String::from("01001"), String::from("2026-01"));
        assert_eq!(
            unchanged.revisions_from(&previous).unwrap()[&key],
            Revision::ObservedDelta(0)
        );

        next_metadata.population_vintage = "synthetic-pop-2026".into();
        let changed = parse_export(raw.as_bytes(), next_metadata, COUNTIES, TERMS).unwrap();
        assert_eq!(changed.rows(), previous.rows());
        let error = changed.revisions_from(&previous).unwrap_err();
        assert_eq!(
            (error.code_num, error.name, error.exit_code),
            (726, "ExposureVintageMismatch", 3)
        );
        assert_eq!(error.code, "FDCARE-REF-726");
        assert_eq!(error.fix, "`fdcare demand show --geo G`");
        assert_eq!(previous.metadata.population_vintage, "synthetic-pop-2025");
        assert_eq!(changed.metadata.population_vintage, "synthetic-pop-2026");
        assert!(!error.detail.contains("synthetic-pop"));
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

    /// The layout and closing notes of an export of the provisional database as its site writes
    /// them; every number is made up.
    fn published(place: &str, columns: &str, rows: &str, criteria: &str) -> String {
        format!(
            "\"Notes\"\t{columns}\t\"Month\"\t\"Month Code\"\tDeaths\tPopulation\tCrude Rate\tCrude Rate Lower 95% Confidence Interval\tCrude Rate Upper 95% Confidence Interval\n{rows}\"---\"\n\"Dataset: Provisional Mortality Statistics, 2018 through Last Week\"\n\"Query Parameters:\"\n\"Title: monthly pull\"\n{criteria}\"Group By: {place}; Month\"\n\"Show Totals: True\"\n\"Show Zero Values: True\"\n\"Show Suppressed: True\"\n\"Calculate Rates Per: 100,000\"\n\"Rate Options: Default intercensal populations for years 2001-2009 (except Infant Age Groups)\"\n\"---\"\n\"Help: See http://wonder.cdc.gov/wonder/help/mcd-provisional.html for more information.\"\n\"---\"\n\"Query Date: Dec 4, 2026 6:43:49 AM\"\n\"---\"\n\"Suggested Citation: Centers for Disease Control and Prevention, National Center for Health Statistics. National Vital Statistics\"\n\"System, Provisional Mortality on CDC WONDER Online Database. Data are from the final Multiple Cause of Death Files, 2018-2024,\"\n\"and from provisional data for years 2025-2026, as compiled from data provided by the 57 vital statistics jurisdictions through\"\n\"the Vital Statistics Cooperative Program. Accessed at http://wonder.cdc.gov/mcd-icd10-provisional.html on Dec 4, 2026 6:43:49\"\n\"AM\"\n\"---\"\nCaveats:\n\"1. Population and rates are labeled 'Not Applicable' when location of Death's Occurrence, Autopsy, Place of Death, Weekday or\"\n\"Month are grouped by or limited, due to lack of a valid population. More information:\"\n\"http://wonder.cdc.gov/wonder/help/mcd-provisional.html#NotApplicableRates.\"\n\"2. Deaths occurring through November 21, 2026 as of November 30, 2026.\"\n"
        )
    }
    const BY_COUNTY: &str = "\"Residence County\"\t\"Residence County Code\"";
    fn county_line(code: &str, count: &str, rate: [&str; 3]) -> String {
        format!(
            "\t\"Synthetic County, AL\"\t\"{code}\"\t\"Jan., 2026 (provisional)\"\t\"2026/01\"\t{count}\t{}\t{}\t{}\t{}\n",
            if rate[0] == "Not Applicable" {
                "Not Applicable"
            } else {
                "100000"
            },
            rate[0],
            rate[1],
            rate[2]
        )
    }
    fn read(raw: &str) -> Result<WonderBatch, SnapshotRefusal> {
        parse_export(raw.as_bytes(), metadata(), COUNTIES, TERMS)
    }

    #[test]
    fn the_provisional_databases_own_layout_is_read() {
        let rows = [
            county_line("01001", "12", ["Not Applicable"; 3]),
            "\"Total\"\t\"Synthetic County, AL\"\t\"01001\"\t\t\t12\tNot Applicable\tNot Applicable\tNot Applicable\tNot Applicable\n".to_owned(),
            county_line("01003", "Suppressed", ["Not Applicable"; 3]),
            county_line("01005", "0", ["Not Applicable"; 3]),
        ]
        .concat();
        let raw = published("Residence County", BY_COUNTY, &rows, "");
        let batch = read(&raw).unwrap();
        // The total of the first county is no month of it.
        let cells: Vec<_> = batch
            .rows()
            .iter()
            .map(|row| (row.county_fips.as_str(), row.month.as_str(), row.deaths))
            .collect();
        assert_eq!(
            cells,
            [
                (
                    "01001",
                    "2026-01",
                    SourceCount::Count(CountCell::Observed(12))
                ),
                (
                    "01003",
                    "2026-01",
                    SourceCount::Count(CountCell::wonder_suppressed())
                ),
                (
                    "01005",
                    "2026-01",
                    SourceCount::Count(CountCell::Observed(0))
                ),
            ]
        );
        assert!(
            batch
                .rows()
                .iter()
                .all(|row| row.crude_rate == SourceRate::NotApplicable
                    && row.population == SourceCount::NotApplicable
                    && row.crude_rate_ci95.is_none())
        );
        assert_eq!(batch.age_scope(), Some(AgeScope::All));

        // A new title for the file is no new query; another cause is.
        let support = |raw: &str| read(raw).unwrap().query_support_digest().unwrap();
        assert_eq!(
            support(&raw),
            support(&raw.replace("monthly pull", "December pull"))
        );
        assert_ne!(
            support(&raw),
            support(&raw.replace("\"Show Totals: True\"", "\"UCD - ICD-10 Codes: C00-C97\""))
        );
        // The date the database gives for itself has to be the one the sidecar declares.
        for date in [
            "as of December 07, 2026.",
            "as of Smarch 30, 2026.",
            "as of November 2026.",
        ] {
            assert_eq!(
                read(&raw.replace("as of November 30, 2026.", date))
                    .unwrap_err()
                    .code_num,
                251,
                "{date}"
            );
        }
    }

    #[test]
    fn place_columns_state_their_basis_and_may_name_a_state() {
        let row = county_line("01001", "12", ["Not Applicable"; 3]);
        let occurrence = published(
            "Occurrence County",
            &BY_COUNTY.replace("Residence", "Occurrence"),
            &row,
            "",
        );
        assert_eq!(read(&occurrence).unwrap_err().code_num, 101);
        let mut elsewhere = metadata();
        elsewhere.basis = WonderBasis::Occurrence;
        assert!(parse_export(occurrence.as_bytes(), elsewhere, COUNTIES, TERMS).is_ok());

        let with_state = format!("\"Residence State\"\t\"Residence State Code\"\t{BY_COUNTY}");
        let both = |state: &str| {
            published(
                "Residence State; Residence County",
                &with_state,
                &row.replacen('\t', &format!("\t\"Alabama\"\t\"{state}\"\t"), 1),
                "",
            )
        };
        assert_eq!(read(&both("01")).unwrap().rows()[0].county_fips, "01001");
        for state in ["02", "0", ""] {
            assert_eq!(read(&both(state)).unwrap_err().code_num, 251, "{state}");
        }

        // A state's total for the month is its own cell where the catalog lists the state; its
        // total over all months never is one.
        let totals = format!(
            "{}\"Total\"\t\"Alabama\"\t\"01\"\t\t\t\"Jan., 2026 (provisional)\"\t\"2026/01\"\t99\t100000\t99.0\t80.5\t120.5\n\"Total\"\t\"Alabama\"\t\"01\"\t\t\t\t\t99\t100000\t99.0\t80.5\t120.5\n\"Total\"\t\t\t\t\t\t\t99\t100000\t99.0\t80.5\t120.5\n",
            row.replacen('\t', "\t\"Alabama\"\t\"01\"\t", 1)
        );
        let beside = published(
            "Residence State; Month; Residence County",
            &with_state,
            &totals,
            "",
        );
        assert_eq!(read(&beside).unwrap().rows().len(), 1);
        let catalog = b"01000\n01001\n";
        let mut listed = metadata();
        listed.county_catalog_sha256 = Sha256::digest(catalog);
        let batch = parse_export(beside.as_bytes(), listed.clone(), catalog, TERMS).unwrap();
        let places: Vec<_> = batch
            .rows()
            .iter()
            .map(|row| row.county_fips.as_str())
            .collect();
        assert_eq!(places, ["01000", "01001"]);
        assert_eq!(
            batch.rows()[0].crude_rate_ci95,
            Some((80_500_000, 120_500_000))
        );

        // The same for an export grouped by state.
        let whole = published(
            "Residence State",
            "\"Residence State\"\t\"Residence State Code\"",
            &county_line("01", "99", ["Not Applicable"; 3]),
            "",
        );
        assert_eq!(read(&whole).unwrap_err().code_num, 251);
        let batch = parse_export(whole.as_bytes(), listed.clone(), catalog, TERMS).unwrap();
        assert_eq!(batch.rows()[0].county_fips, "01000");

        // A query for some counties of a state has a `Total` of those counties, not of the state.
        let query = "\"Query Parameters:\"\n";
        for (criterion, whole_state) in [
            ("Residence States: Alabama (01)", true),
            ("Residence States: Autauga County, AL (01001)", false),
            ("Residence 2013 Urbanization: Large Central Metro", false),
        ] {
            let places = |raw: &str| {
                assert!(raw.contains(query));
                let raw = raw.replacen(query, &format!("{query}\"{criterion}\"\n"), 1);
                parse_export(raw.as_bytes(), listed.clone(), catalog, TERMS)
                    .map(|batch| {
                        let rows = batch.rows().iter();
                        rows.map(|row| row.county_fips.clone()).collect::<Vec<_>>()
                    })
                    .map_err(|refusal| refusal.code_num)
            };
            let (both, alone) = if whole_state {
                (vec!["01000", "01001"], Ok(vec!["01000".to_owned()]))
            } else {
                (vec!["01001"], Err(251))
            };
            assert_eq!(places(&beside).unwrap(), both, "{criterion}");
            assert_eq!(places(&whole), alone, "{criterion}");
        }

        for columns in [
            "\"Residence County\"\t\"Occurrence County Code\"",
            "\"Residence County\"\t\"Residence County\"",
            "\"Residence County\"\t\"County Code\"",
            "\"Residence County\"\t\"Residence Month\"",
        ] {
            let raw = published("Residence County", columns, &row, "");
            assert_eq!(read(&raw).unwrap_err().code_num, 251, "{columns}");
        }
    }

    #[test]
    fn confidence_limits_stay_with_their_rate_and_expose_nothing() {
        let limits = |rate: [&str; 3], count: &str| {
            read(&published(
                "Residence County",
                BY_COUNTY,
                &county_line("01001", count, rate),
                "",
            ))
        };
        let batch = limits(["12.0", "6.2", "21.0"], "12").unwrap();
        assert_eq!(
            batch.rows()[0].crude_rate_ci95,
            Some((6_200_000, 21_000_000))
        );
        let json = batch.rows()[0].to_json_line();
        assert!(json.contains("\"crude_rate_ci95\":{\"lo_micros_per_100k\":\"6200000\",\"hi_micros_per_100k\":\"21000000\"}"));
        assert_ne!(
            batch.normalized_digest(),
            limits(["12.0", "6.2", "21.1"], "12")
                .unwrap()
                .normalized_digest()
        );
        // An unreliable rate may still show its limits.
        let flagged = limits(["Unreliable", "6.2", "21.0"], "12").unwrap();
        assert_eq!(flagged.rows()[0].crude_rate, SourceRate::Unreliable);
        assert!(flagged.rows()[0].crude_rate_ci95.is_some());
        for (rate, count, code) in [
            (["12.0", "12.1", "21.0"], "12", 251),
            (["12.0", "6.2", "11.9"], "12", 251),
            (["Unreliable", "21.0", "6.2"], "12", 251),
            (["12.0", "6.2", "Unreliable"], "12", 251),
            (["Suppressed", "1.2", "9.9"], "Suppressed", 255),
        ] {
            assert_eq!(limits(rate, count).unwrap_err().code_num, code, "{rate:?}");
        }
        // Without the columns the row reads as it always did.
        assert!(
            !parse(&row("01001", "12", "12.0")).unwrap().rows()[0]
                .to_json_line()
                .contains("ci95")
        );
    }

    #[test]
    fn ages_are_read_from_the_criteria() {
        let row = county_line("01001", "12", ["Not Applicable"; 3]);
        for (criteria, expected) in [
            ("", Some(AgeScope::All)),
            ("\"Age: All Ages\"\n", Some(AgeScope::All)),
            (
                "\"Five-Year Age Groups: < 1 year\"\n",
                Some(AgeScope::Infant),
            ),
            ("\"Single-Year Ages: < 1 year\"\n", Some(AgeScope::Infant)),
            (
                "\"Infant Age Groups: 1 - 6 days; 7 - 27 days\"\n",
                Some(AgeScope::Infant),
            ),
            (
                "\"Ten-Year Age Groups: < 1 year; 1-4 years\"\n",
                Some(AgeScope::Groups),
            ),
            (
                "\"Ten-Year Age Groups: 85+ years\"\n",
                Some(AgeScope::Groups),
            ),
            // Two selections: which one the counts answer is not said.
            ("\"Age: All Ages\"\n\"Single-Year Ages: < 1 year\"\n", None),
        ] {
            let batch = read(&published("Residence County", BY_COUNTY, &row, criteria)).unwrap();
            assert_eq!(batch.age_scope(), expected, "{criteria}");
        }
        let raw = format!("{HEADER}{}", self::row("01001", "12", "Unreliable"));
        assert_eq!(read(&raw).unwrap().age_scope(), None);
    }
}
