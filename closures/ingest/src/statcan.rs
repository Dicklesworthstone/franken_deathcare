//! Native Statistics Canada 13-10-0768 metadata and weekly aggregate CSV reads
//! (BD-039, ADR-DATA-02). A weekly reference period is not a weekly release.
//!
//! Publisher formats: https://www.statcan.gc.ca/en/developers/wds/user-guide and
//! https://www.statcan.gc.ca/en/developers/csv/user-guide. Symbol semantics:
//! https://www.statcan.gc.ca/en/concepts/definitions/guide-symbol.
//!
//! This adapter never invents counts for missing weeks, a suppression interval
//! for Canadian confidentiality markers, or a release/witness receipt. Native
//! reads do not change the forecast registry or silently become live evidence.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::Path;

use fdcare_core::count::CountCell;
use fdcare_core::ids::Digest32;
use fdcare_core::rights::FreshnessState;
use fdcare_core::rights::firewall::detect_personal_data;
use fdcare_core::time::{CivilDate, CivilDateTime, CivilTime, DcInstant, ZoneRef};

use crate::delimited::DelimitedReader;
use crate::snapshot::{JsonValue, SnapshotRefusal, parse_json, read_bounded};

pub const PRODUCT_ID: u32 = 13_100_768;
pub const STALE_AFTER_DAYS: u32 = 45;
pub const MAX_METADATA_BYTES: usize = 1024 * 1024;
pub const MAX_CSV_BYTES: usize = 64 * 1024 * 1024;
const MAX_ROWS: usize = 250_000;
const SOURCE_ID: &str = "1.22";
const VINTAGE_PREFIX: &str = "statcan-cube-";

fn invalid(detail: &'static str) -> SnapshotRefusal {
    SnapshotRefusal::manifest_corrupt(Some(SOURCE_ID.into()), detail)
}

fn required_string<'a>(
    object: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, SnapshotRefusal> {
    object
        .get(key)
        .and_then(JsonValue::as_str)
        .ok_or_else(|| invalid("StatCan metadata is missing a required string field"))
}

pub(crate) fn parse_date(value: &str) -> Result<CivilDate, SnapshotRefusal> {
    let bytes = value.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(i, b)| matches!(i, 4 | 7) || b.is_ascii_digit())
    {
        return Err(invalid(
            "StatCan dates must be valid YYYY-MM-DD calendar dates",
        ));
    }
    let year = value[..4]
        .parse()
        .map_err(|_| invalid("invalid StatCan year"))?;
    let month = value[5..7]
        .parse()
        .map_err(|_| invalid("invalid StatCan month"))?;
    let day = value[8..]
        .parse()
        .map_err(|_| invalid("invalid StatCan day"))?;
    CivilDate::new(year, month, day).map_err(|_| invalid("invalid StatCan calendar date"))
}

fn parse_release(value: &str) -> Result<(CivilDate, DcInstant), SnapshotRefusal> {
    // getCubeMetadata publishes a local Eastern timestamp, including DST. The
    // optional UTC form is used by getAllCubesList. Never treat a naive time as UTC.
    let (stamp, utc) = value
        .strip_suffix('Z')
        .map_or((value, false), |s| (s, true));
    if !stamp.is_ascii()
        || !matches!(stamp.len(), 16 | 19)
        || stamp.as_bytes()[10] != b'T'
        || stamp.as_bytes()[13] != b':'
        || (stamp.len() == 19 && stamp.as_bytes()[16] != b':')
    {
        return Err(invalid("invalid StatCan release timestamp"));
    }
    let date = parse_date(&stamp[..10])?;
    let part = |s: &str| -> Result<u8, SnapshotRefusal> {
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid("invalid StatCan release time"));
        }
        s.parse()
            .map_err(|_| invalid("invalid StatCan release time"))
    };
    let time = CivilTime::new(
        part(&stamp[11..13])?,
        part(&stamp[14..16])?,
        if stamp.len() == 19 {
            part(&stamp[17..19])?
        } else {
            0
        },
    )
    .map_err(|_| invalid("invalid StatCan release time"))?;
    let zone = if utc {
        ZoneRef::utc()
    } else {
        ZoneRef::new("America/Toronto")
            .map_err(|_| invalid("pinned Eastern time zone is unavailable"))?
    };
    let instant = CivilDateTime::new(date, time, zone)
        .to_instant()
        .map_err(|_| invalid("StatCan release timestamp is ambiguous or nonexistent"))?;
    Ok((date, instant))
}

/// Validated source clocks, independent of when a copy was downloaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatCanMetadata {
    pub cube_start: CivilDate,
    pub cube_end: CivilDate,
    pub release_date: CivilDate,
    pub release_at: DcInstant,
    pub content_digest: Digest32,
}

impl StatCanMetadata {
    fn validate(&self) -> Result<(), SnapshotRefusal> {
        let release_utc_date =
            CivilDate::from_unix_days(self.release_at.as_micros().div_euclid(86_400_000_000))
                .map_err(|_| invalid("invalid StatCan release calendar"))?;
        if self.cube_start > self.cube_end
            || self.cube_end > self.release_date
            || !(0..=1).contains(&release_utc_date.days_since(self.release_date))
        {
            return Err(invalid("StatCan source clocks are inconsistent"));
        }
        Ok(())
    }

    /// Accept the WDS one-result SUCCESS envelope or its extracted cube object.
    /// Unknown metadata fields are parsed and bounded; duplicate keys, error
    /// envelopes, mixed products, malformed calendars and changed cube ids refuse.
    pub fn parse(input: &[u8]) -> Result<Self, SnapshotRefusal> {
        if input.is_empty() || input.len() > MAX_METADATA_BYTES {
            return Err(invalid(
                "StatCan metadata is empty or exceeds the byte limit",
            ));
        }
        let text =
            std::str::from_utf8(input).map_err(|_| invalid("StatCan metadata is not UTF-8"))?;
        let root = parse_json(text)
            .map_err(|_| invalid("malformed, duplicated or oversized StatCan metadata"))?;
        let entry = if let Some(entries) = root.as_array() {
            if entries.len() != 1 {
                return Err(invalid(
                    "StatCan metadata must contain exactly one cube result",
                ));
            }
            &entries[0]
        } else {
            &root
        };
        let envelope = entry
            .as_object()
            .ok_or_else(|| invalid("StatCan metadata must be a cube object"))?;
        let cube = if let Some(object) = envelope.get("object") {
            if required_string(envelope, "status")? != "SUCCESS" {
                return Err(SnapshotRefusal::source_missing(
                    Some(SOURCE_ID.into()),
                    "StatCan WDS did not return a successful cube response",
                ));
            }
            object
                .as_object()
                .ok_or_else(|| invalid("StatCan WDS returned no cube object"))?
        } else {
            envelope
        };
        if cube
            .get("responseStatusCode")
            .is_some_and(|v| v.as_i64() != Some(0))
        {
            return Err(SnapshotRefusal::source_missing(
                Some(SOURCE_ID.into()),
                "StatCan cube response reports an error",
            ));
        }
        let product = cube
            .get("productId")
            .ok_or_else(|| invalid("missing StatCan product id"))?;
        let product = match product {
            JsonValue::Str(s) if s.bytes().all(|b| b.is_ascii_digit()) => s.parse::<u64>().ok(),
            JsonValue::Int(n) => u64::try_from(*n).ok(),
            _ => None,
        };
        if !matches!(product, Some(13_100_768 | 1_310_076_801)) {
            return Err(SnapshotRefusal::source_missing(
                Some(SOURCE_ID.into()),
                "StatCan cube identity changed; register the new source instead of rewriting this lane",
            ));
        }
        if cube
            .get("frequencyCode")
            .is_some_and(|v| v.as_i64() != Some(2))
        {
            return Err(invalid(
                "StatCan mortality reference periods must remain weekly",
            ));
        }
        let cube_start = parse_date(required_string(cube, "cubeStartDate")?)?;
        let cube_end = parse_date(required_string(cube, "cubeEndDate")?)?;
        let (release_date, release_at) = parse_release(required_string(cube, "releaseTime")?)?;
        if cube_start > cube_end || cube_end > release_date {
            return Err(invalid(
                "StatCan cube dates and release timestamp are out of order",
            ));
        }
        Ok(Self {
            cube_start,
            cube_end,
            release_date,
            release_at,
            content_digest: Digest32::blake3(input),
        })
    }

    /// Cube coverage older than 45 calendar days is stale. Day 45 remains
    /// current; day 46 is stale. Polling unchanged metadata never resets this clock.
    pub fn freshness(&self, as_of: CivilDate) -> Result<FreshnessState, SnapshotRefusal> {
        self.validate()?;
        if as_of < self.release_date {
            return Err(invalid(
                "StatCan release is later than the requested read date",
            ));
        }
        freshness_from_cube_end(self.cube_end, as_of)
    }

    /// Verify source availability against a real capture instant before it can
    /// be admitted as a successful live pull.
    pub fn capture_freshness(&self, fetched: DcInstant) -> Result<FreshnessState, SnapshotRefusal> {
        if self.release_at > fetched {
            return Err(invalid(
                "StatCan release timestamp is later than its capture",
            ));
        }
        let date = CivilDate::from_unix_days(fetched.as_micros().div_euclid(86_400_000_000))
            .map_err(|_| invalid("StatCan capture is outside the supported calendar"))?;
        self.freshness(date)
    }

    /// Carries both the data clock and release identity into existing immutable
    /// FMT-VINTAGE-1 rows without changing that frozen wire schema.
    #[must_use]
    pub fn vintage_key(&self) -> String {
        format!(
            "{VINTAGE_PREFIX}{}-release-{}",
            self.cube_end,
            self.release_at.as_micros()
        )
    }
}

fn freshness_from_cube_end(
    cube_end: CivilDate,
    as_of: CivilDate,
) -> Result<FreshnessState, SnapshotRefusal> {
    let days = as_of.days_since(cube_end);
    let silent_days = u32::try_from(days)
        .map_err(|_| invalid("StatCan cube end is later than the requested read date"))?;
    Ok(if silent_days > STALE_AFTER_DAYS {
        FreshnessState::Stale { silent_days }
    } else {
        FreshnessState::Current
    })
}

/// Recover the authenticated source clock from a native StatCan vintage key.
/// `None` identifies an older manifest which did not carry a cube-end clock.
pub fn vintage_freshness(
    vintage: &str,
    as_of: CivilDate,
) -> Result<Option<FreshnessState>, SnapshotRefusal> {
    let Some(rest) = vintage.strip_prefix(VINTAGE_PREFIX) else {
        return Ok(None);
    };
    let (date, release) = rest
        .split_once("-release-")
        .ok_or_else(|| invalid("malformed StatCan source vintage"))?;
    if release.is_empty() || !release.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid("invalid StatCan vintage release instant"));
    }
    let micros: i64 = release
        .parse()
        .map_err(|_| invalid("invalid StatCan vintage release instant"))?;
    let release_date = CivilDate::from_unix_days(micros.div_euclid(86_400_000_000))
        .map_err(|_| invalid("invalid StatCan vintage release calendar"))?;
    let cube_end = parse_date(date)?;
    if cube_end > release_date || release_date > as_of {
        return Err(invalid("StatCan vintage clocks are out of order"));
    }
    freshness_from_cube_end(cube_end, as_of).map(Some)
}

/// A confidentiality symbol has no asserted numeric support here. In
/// particular, Canada's `x` never inherits WONDER's unrelated [0, 9] policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatCanValue {
    Observed(u64),
    NotAvailable,
    MissingPeriod,
    NotApplicable,
    Suppressed,
    TooUnreliable,
    RoundedZero,
}

impl StatCanValue {
    #[must_use]
    pub const fn count_cell(self) -> Option<CountCell> {
        match self {
            Self::Observed(n) => Some(CountCell::Observed(n)),
            _ => None,
        }
    }

    #[must_use]
    pub const fn status(self) -> &'static str {
        match self {
            Self::Observed(_) => "observed",
            Self::NotAvailable => "not-available",
            Self::MissingPeriod => "missing-period",
            Self::NotApplicable => "not-applicable",
            Self::Suppressed => "suppressed",
            Self::TooUnreliable => "too-unreliable",
            Self::RoundedZero => "rounded-zero",
        }
    }
}

/// A publisher series and reference week. All source symbols are retained,
/// including quality, provisional/revised and terminated-series indicators.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatCanObservation {
    pub reference_date: CivilDate,
    pub geography: String,
    pub dguid: String,
    pub age_group: String,
    pub sex: String,
    pub vector: String,
    pub coordinate: String,
    pub value: StatCanValue,
    pub quality: String,
    pub symbol: String,
    pub terminated: bool,
}

impl StatCanObservation {
    fn same_support(&self, other: &Self) -> bool {
        (
            &self.geography,
            &self.dguid,
            &self.age_group,
            &self.sex,
            &self.coordinate,
        ) == (
            &other.geography,
            &other.dguid,
            &other.age_group,
            &other.sex,
            &other.coordinate,
        )
    }

    /// Stable internal read representation, not a public-release authorization.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let value = match self.value {
            StatCanValue::Observed(n) => n.to_string(),
            _ => "null".into(),
        };
        format!(
            "{{\"type\":\"statcan-observation\",\"reference_date\":\"{}\",\"geography\":{},\"dguid\":{},\"age_group\":{},\"sex\":{},\"vector\":{},\"coordinate\":{},\"status\":\"{}\",\"count\":{},\"quality\":{},\"symbol\":{},\"terminated\":{}}}",
            self.reference_date,
            json_string(&self.geography),
            json_string(&self.dguid),
            json_string(&self.age_group),
            json_string(&self.sex),
            json_string(&self.vector),
            json_string(&self.coordinate),
            self.value.status(),
            value,
            json_string(&self.quality),
            json_string(&self.symbol),
            self.terminated,
        )
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Parsed native batch with one immutable source observation per vector/week.
#[derive(Clone, Debug)]
pub struct StatCanBatch {
    pub metadata: StatCanMetadata,
    pub source_digest: Digest32,
    observations: BTreeMap<(String, CivilDate), StatCanObservation>,
}

const COLUMNS: [&str; 16] = [
    "REF_DATE",
    "GEO",
    "DGUID",
    "Age group",
    "Sex",
    "UOM",
    "UOM_ID",
    "SCALAR_FACTOR",
    "SCALAR_ID",
    "VECTOR",
    "COORDINATE",
    "VALUE",
    "STATUS",
    "SYMBOL",
    "TERMINATED",
    "DECIMALS",
];

fn printable_label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
}

fn geography_is_canadian(s: &str) -> bool {
    matches!(
        s,
        "Canada"
            | "Newfoundland and Labrador"
            | "Prince Edward Island"
            | "Nova Scotia"
            | "New Brunswick"
            | "Quebec"
            | "Qu\u{e9}bec"
            | "Ontario"
            | "Manitoba"
            | "Saskatchewan"
            | "Alberta"
            | "British Columbia"
            | "Yukon"
            | "Northwest Territories"
            | "Nunavut"
    )
}

fn parse_value(value: &str, status: &str) -> Result<(StatCanValue, String), SnapshotRefusal> {
    let withheld = match status {
        "." => Some(StatCanValue::NotAvailable),
        ".." => Some(StatCanValue::MissingPeriod),
        "..." => Some(StatCanValue::NotApplicable),
        "x" | "X" => Some(StatCanValue::Suppressed),
        "F" => Some(StatCanValue::TooUnreliable),
        "0s" => Some(StatCanValue::RoundedZero),
        "" | "A" | "B" | "C" | "D" | "E" => None,
        _ => return Err(invalid("unknown StatCan observation status")),
    };
    if let Some(withheld) = withheld {
        if !value.is_empty() && !(withheld == StatCanValue::RoundedZero && value == "0") {
            return Err(invalid(
                "withheld StatCan cell must not carry a numeric value",
            ));
        }
        return Ok((withheld, String::new()));
    }
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid(
            "StatCan death counts must be nonnegative integers with explicit missingness",
        ));
    }
    let n = value
        .parse::<u64>()
        .map_err(|_| invalid("StatCan death count exceeds u64"))?;
    Ok((StatCanValue::Observed(n), status.into()))
}

impl StatCanBatch {
    /// Read the English full-table CSV, using column names rather than order.
    /// No rates, scalar multiplication, new dimensions or cross-country rows
    /// are silently accepted as this weekly-count table.
    pub fn parse(metadata: StatCanMetadata, csv: &[u8]) -> Result<Self, SnapshotRefusal> {
        metadata.validate()?;
        let mut reader = DelimitedReader::new(csv, b',', MAX_CSV_BYTES)?;
        let text = std::str::from_utf8(csv).map_err(|_| invalid("StatCan CSV is not UTF-8"))?;
        if detect_personal_data(text).is_some()
            || text
                .split(|c: char| c.is_whitespace() || matches!(c, ',' | '"'))
                .any(|token| token.contains('@') && !token.contains("://"))
        {
            return Err(SnapshotRefusal::pii_at_ingest(
                Some(SOURCE_ID.into()),
                "personal-data markers are not admitted in a StatCan aggregate table",
            ));
        }
        let header = reader
            .next_record()?
            .ok_or_else(|| invalid("missing StatCan CSV header"))?;
        let positions: BTreeMap<&str, usize> = header
            .iter()
            .enumerate()
            .map(|(i, v)| (v.as_str(), i))
            .collect();
        if header.len() != COLUMNS.len()
            || positions.len() != header.len()
            || !COLUMNS.iter().all(|name| positions.contains_key(name))
        {
            return Err(invalid(
                "StatCan CSV header is missing, duplicated or outside the admitted table schema",
            ));
        }
        let mut observations = BTreeMap::new();
        let mut coordinates = BTreeSet::new();
        let mut series = BTreeMap::new();
        while let Some(row) = reader.next_record()? {
            if observations.len() == MAX_ROWS || row.len() != header.len() {
                return Err(invalid("StatCan CSV is ragged or exceeds the row limit"));
            }
            let get = |name: &str| row[positions[name]].as_str();
            let reference_date = parse_date(get("REF_DATE"))?;
            if reference_date < metadata.cube_start || reference_date > metadata.cube_end {
                return Err(invalid(
                    "StatCan reference week lies outside its cube metadata",
                ));
            }
            if !geography_is_canadian(get("GEO")) {
                return Err(SnapshotRefusal::pooled_domains_or_lanes(
                    Some(SOURCE_ID.into()),
                    "StatCan mortality rows must retain Canadian national or province/territory support",
                ));
            }
            if !printable_label(get("Age group")) || !printable_label(get("Sex")) {
                return Err(invalid("invalid StatCan age or sex dimension"));
            }
            let dguid = get("DGUID");
            if !(10..=20).contains(&dguid.len())
                || !dguid.bytes().all(|b| b.is_ascii_alphanumeric())
            {
                return Err(invalid("invalid StatCan geography identifier"));
            }
            if get("UOM") != "Number"
                || get("UOM_ID") != "223"
                || get("SCALAR_FACTOR") != "units"
                || get("SCALAR_ID") != "0"
                || get("DECIMALS") != "0"
            {
                return Err(invalid(
                    "StatCan mortality adapter accepts integral unscaled counts only",
                ));
            }
            let vector = get("VECTOR");
            let digits = vector
                .strip_prefix('v')
                .or_else(|| vector.strip_prefix('V'))
                .ok_or_else(|| invalid("invalid StatCan vector"))?;
            if digits.is_empty() || digits.len() > 10 || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(invalid("invalid StatCan vector"));
            }
            let vector = format!("v{digits}");
            let coordinate = get("COORDINATE");
            let components: Vec<_> = coordinate.split('.').collect();
            if components.is_empty()
                || components.len() > 10
                || components
                    .iter()
                    .any(|s| s.is_empty() || s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()))
            {
                return Err(invalid("invalid StatCan series coordinate"));
            }
            let identity = (
                get("GEO").to_owned(),
                dguid.to_owned(),
                get("Age group").to_owned(),
                get("Sex").to_owned(),
                coordinate.to_owned(),
            );
            if series.get(&vector).is_some_and(|old| old != &identity) {
                return Err(invalid(
                    "StatCan vector changes its support within one batch",
                ));
            }
            series.entry(vector.clone()).or_insert(identity);
            if !matches!(get("SYMBOL"), "" | "p" | "r") || !matches!(get("TERMINATED"), "" | "t") {
                return Err(invalid("unknown StatCan revision or termination symbol"));
            }
            let (value, quality) = parse_value(get("VALUE"), get("STATUS"))?;
            let observation = StatCanObservation {
                reference_date,
                geography: get("GEO").into(),
                dguid: dguid.into(),
                age_group: get("Age group").into(),
                sex: get("Sex").into(),
                vector: vector.clone(),
                coordinate: coordinate.into(),
                value,
                quality,
                symbol: get("SYMBOL").into(),
                terminated: get("TERMINATED") == "t",
            };
            if observations
                .insert((vector, reference_date), observation)
                .is_some()
                || !coordinates.insert((coordinate.to_owned(), reference_date))
            {
                return Err(invalid(
                    "duplicate StatCan vector or coordinate for a reference week",
                ));
            }
        }
        if observations.is_empty() {
            return Err(invalid("StatCan batch contains no observations"));
        }
        Ok(Self {
            metadata,
            source_digest: Digest32::blake3(csv),
            observations,
        })
    }

    #[must_use]
    pub fn observations(&self) -> &BTreeMap<(String, CivilDate), StatCanObservation> {
        &self.observations
    }

    /// A missing week remains absent. No interpolation or zero-filling occurs.
    #[must_use]
    pub fn observation(
        &self,
        vector: &str,
        reference_date: CivilDate,
    ) -> Option<&StatCanObservation> {
        self.observations.get(&(vector.to_owned(), reference_date))
    }

    /// Row-order independent digest of the interpretation, distinct from the
    /// exact publisher-byte digest retained on the batch.
    #[must_use]
    pub fn canonical_digest(&self) -> Digest32 {
        let mut bytes = format!(
            "fdcare:statcan-native:v1\n{}\n{}\n",
            self.metadata.cube_start,
            self.metadata.vintage_key()
        )
        .into_bytes();
        for observation in self.observations.values() {
            bytes.extend_from_slice(observation.to_json_line().as_bytes());
            bytes.push(b'\n');
        }
        Digest32::blake3(&bytes)
    }

    /// Compare the union of source vector/week keys. Published and disappeared
    /// rows remain distinct from explicit missingness, and every changed source
    /// value, quality, revision symbol or termination indicator is retained.
    /// Unchanged rows contribute to the counts but are not repeated in changes.
    pub fn compare_since(&self, previous: &Self) -> Result<StatCanComparison, SnapshotRefusal> {
        self.metadata.validate()?;
        previous.metadata.validate()?;
        if self.metadata.release_at <= previous.metadata.release_at {
            return Err(invalid(
                "StatCan revision comparison requires a later release",
            ));
        }
        // A vector's support must agree even when its reference weeks do not
        // overlap. Otherwise a changed series could appear as an innocent pair
        // of disappeared/published weeks and escape the comparison boundary.
        let old_series: BTreeMap<_, _> = previous
            .observations
            .values()
            .map(|observation| (observation.vector.as_str(), observation))
            .collect();
        for current in self.observations.values() {
            if old_series
                .get(current.vector.as_str())
                .is_some_and(|old| !current.same_support(old))
            {
                return Err(invalid(
                    "StatCan revision cannot compare changed series support",
                ));
            }
        }
        let keys: BTreeSet<_> = previous
            .observations
            .keys()
            .chain(self.observations.keys())
            .collect();
        let mut comparison = StatCanComparison {
            compared_observation_count: keys.len(),
            unchanged_observation_count: 0,
            changes: Vec::new(),
        };
        for key in keys {
            match (previous.observations.get(key), self.observations.get(key)) {
                (Some(before), Some(after)) if before == after => {
                    comparison.unchanged_observation_count += 1;
                }
                (Some(before), Some(after)) => {
                    comparison.changes.push(StatCanChange::Revised {
                        before: Box::new(before.clone()),
                        after: Box::new(after.clone()),
                    });
                }
                (None, Some(after)) => {
                    comparison.changes.push(StatCanChange::Published {
                        after: Box::new(after.clone()),
                    });
                }
                (Some(before), None) => {
                    comparison.changes.push(StatCanChange::Disappeared {
                        before: Box::new(before.clone()),
                    });
                }
                (None, None) => unreachable!("comparison keys come from the source union"),
            }
        }
        Ok(comparison)
    }

    /// Signed observed revisions only, retained for numeric-only callers.
    /// Use `compare_since` for publication, disappearance and source-state
    /// changes. Missing/confidential cells never become arithmetic inputs.
    pub fn revisions_since(
        &self,
        previous: &Self,
    ) -> Result<Vec<StatCanRevision>, SnapshotRefusal> {
        Ok(self.compare_since(previous)?.observed_revisions())
    }

    /// Emit internal native-batch reads after all rows and the source clock
    /// validate. Stale is a readable state; gate use refuses before any output.
    pub fn write_jsonl(
        &self,
        out: &mut impl Write,
        as_of: CivilDate,
        gate_eligible: bool,
    ) -> Result<i32, SnapshotRefusal> {
        let freshness = self.metadata.freshness(as_of)?;
        let (state, silent_days, exit) = match freshness {
            FreshnessState::Stale { silent_days } => {
                if gate_eligible {
                    return Err(SnapshotRefusal::source_stale(
                        Some(SOURCE_ID.into()),
                        "StatCan cube coverage is stale; no gate-eligible resolution or scoring",
                    ));
                }
                ("Stale", silent_days, 4)
            }
            _ => (
                "Current",
                as_of.days_since(self.metadata.cube_end) as u32,
                0,
            ),
        };
        writeln!(out,
            "{{\"type\":\"statcan-batch\",\"witnessed\":false,\"source_id\":\"1.22\",\"product_id\":{PRODUCT_ID},\"cube_end\":\"{}\",\"release_at_micros\":{},\"freshness_state\":\"{state}\",\"silent_days\":{silent_days},\"stale_blocks_resolution\":{},\"observation_count\":{},\"metadata_digest\":\"{}\",\"source_digest\":\"{}\",\"canonical_digest\":\"{}\"}}",
            self.metadata.cube_end, self.metadata.release_at.as_micros(),
            exit != 0, self.observations.len(), self.metadata.content_digest.to_hex(),
            self.source_digest.to_hex(), self.canonical_digest().to_hex()
        ).map_err(|_| invalid("cannot write StatCan batch output"))?;
        for observation in self.observations.values() {
            writeln!(out, "{}", observation.to_json_line())
                .map_err(|_| invalid("cannot write StatCan observation output"))?;
        }
        Ok(exit)
    }
}

/// Complete source changes, ordered by vector and reference week. The counts
/// cover the full union, including observations whose source state is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatCanComparison {
    pub compared_observation_count: usize,
    pub unchanged_observation_count: usize,
    pub changes: Vec<StatCanChange>,
}

impl StatCanComparison {
    /// Numeric revisions are a projection of the complete comparison, never an
    /// imputation of disappeared, published, withheld or rounded observations.
    #[must_use]
    pub fn observed_revisions(&self) -> Vec<StatCanRevision> {
        self.changes
            .iter()
            .filter_map(|change| match change {
                StatCanChange::Revised { before, after } => match (before.value, after.value) {
                    (StatCanValue::Observed(old), StatCanValue::Observed(new)) if old != new => {
                        Some(StatCanRevision {
                            vector: after.vector.clone(),
                            reference_date: after.reference_date,
                            before: old,
                            after: new,
                            delta: i128::from(new) - i128::from(old),
                        })
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }
}

/// Retained source endpoints of one changed vector/week. Absence is represented
/// by a missing endpoint, separately from every explicit `StatCanValue` state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatCanChange {
    Published {
        after: Box<StatCanObservation>,
    },
    Disappeared {
        before: Box<StatCanObservation>,
    },
    Revised {
        before: Box<StatCanObservation>,
        after: Box<StatCanObservation>,
    },
}

impl StatCanChange {
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Published { .. } => "published",
            Self::Disappeared { .. } => "disappeared",
            Self::Revised { .. } => "revised",
        }
    }

    #[must_use]
    pub fn before(&self) -> Option<&StatCanObservation> {
        match self {
            Self::Published { .. } => None,
            Self::Disappeared { before } | Self::Revised { before, .. } => Some(before),
        }
    }

    #[must_use]
    pub fn after(&self) -> Option<&StatCanObservation> {
        match self {
            Self::Disappeared { .. } => None,
            Self::Published { after } | Self::Revised { after, .. } => Some(after),
        }
    }

    /// A quality-only revision of an observed count has a zero delta. No other
    /// state, including rounded zero or a newly published count, supplies one.
    #[must_use]
    pub fn delta(&self) -> Option<i128> {
        match self {
            Self::Revised { before, after } => match (before.value, after.value) {
                (StatCanValue::Observed(old), StatCanValue::Observed(new)) => {
                    Some(i128::from(new) - i128::from(old))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// Internal comparison output. The historic numeric fields are retained;
    /// typed endpoints distinguish withheld values from absent source rows.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let observation = match self {
            Self::Published { after } | Self::Revised { after, .. } => after,
            Self::Disappeared { before } => before,
        };
        let count = |endpoint: Option<&StatCanObservation>| match endpoint.map(|v| v.value) {
            Some(StatCanValue::Observed(value)) => value.to_string(),
            _ => "null".into(),
        };
        let endpoint = |value: Option<&StatCanObservation>| {
            value.map_or_else(|| "null".into(), StatCanObservation::to_json_line)
        };
        format!(
            "{{\"type\":\"statcan-revision\",\"kind\":\"{}\",\"vector\":{},\"reference_date\":\"{}\",\"before\":{},\"after\":{},\"delta\":{},\"before_observation\":{},\"after_observation\":{}}}",
            self.kind(),
            json_string(&observation.vector),
            observation.reference_date,
            count(self.before()),
            count(self.after()),
            self.delta()
                .map_or_else(|| "null".into(), |value| json_string(&value.to_string())),
            endpoint(self.before()),
            endpoint(self.after()),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatCanRevision {
    pub vector: String,
    pub reference_date: CivilDate,
    pub before: u64,
    pub after: u64,
    pub delta: i128,
}

/// Executable native reader. Paths are read-only, and no network access or
/// forecast resolution is performed by this command.
pub fn run_cli(args: &[String]) -> i32 {
    const USAGE: &str = "usage: fdcare-ingest statcan-read --metadata WDS.json --data 13100768.csv --as-of YYYY-MM-DD [--gate-eligible]";
    let mut options = BTreeMap::new();
    let mut gate_eligible = false;
    let mut index = 0;
    while index < args.len() {
        if args[index] == "--gate-eligible" && !gate_eligible {
            gate_eligible = true;
            index += 1;
            continue;
        }
        if !matches!(args[index].as_str(), "--metadata" | "--data" | "--as-of")
            || index + 1 >= args.len()
            || options
                .insert(args[index].as_str(), args[index + 1].as_str())
                .is_some()
        {
            eprintln!("{USAGE}");
            return 2;
        }
        index += 2;
    }
    if options.len() != 3 {
        eprintln!("{USAGE}");
        return 2;
    }
    let result = (|| {
        let metadata = read_bounded(Path::new(options["--metadata"]), MAX_METADATA_BYTES)
            .map_err(|_| invalid("cannot read bounded StatCan metadata file"))?;
        let csv = read_bounded(Path::new(options["--data"]), MAX_CSV_BYTES)
            .map_err(|_| invalid("cannot read bounded StatCan CSV file"))?;
        let metadata = StatCanMetadata::parse(&metadata)?;
        let batch = StatCanBatch::parse(metadata, &csv)?;
        let as_of = parse_date(options["--as-of"])?;
        batch.write_jsonl(&mut io::stdout().lock(), as_of, gate_eligible)
    })();
    match result {
        Ok(exit) => exit,
        Err(refusal) => {
            eprintln!("{}", refusal.to_json_line());
            refusal.exit_code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata_json(cube_end: &str, release: &str) -> String {
        format!(
            r#"[{{"status":"SUCCESS","object":{{"responseStatusCode":0,"productId":"13100768","cubeStartDate":"2026-01-03","cubeEndDate":"{cube_end}","releaseTime":"{release}","frequencyCode":2}}}}]"#
        )
    }

    fn metadata() -> StatCanMetadata {
        StatCanMetadata::parse(metadata_json("2026-05-02", "2026-05-03T08:30").as_bytes()).unwrap()
    }

    fn row(date: &str, vector: u32, value: &str, status: &str, symbol: &str) -> String {
        format!(
            "{date},Ontario,2021A000235,All ages,Both sexes,Number,223,units,0,v{vector},1.1.{vector},{value},{status},{symbol},,0\n"
        )
    }

    fn csv(rows: &[String]) -> Vec<u8> {
        format!("{}\n{}", COLUMNS.join(","), rows.concat()).into_bytes()
    }

    #[test]
    fn pinned_publisher_metadata_parses_without_reshaping_the_wds_response() {
        // Exact, already committed publisher bytes; no synthetic observations
        // or test invocation are represented as a new source capture.
        let raw = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../data/snapshots/week1/cas/blake3/94/948491cfc27d8673d5644479810805963f1a06eb67edbc3f036e6cfabd392be2"
        ));
        let meta = StatCanMetadata::parse(raw).unwrap();
        assert_eq!(meta.cube_start, parse_date("2010-01-09").unwrap());
        assert_eq!(meta.cube_end, parse_date("2026-05-02").unwrap());
        assert_eq!(
            meta.release_at,
            parse_release("2026-07-09T12:30:00Z").unwrap().1
        );
        assert_eq!(
            meta.freshness(meta.release_date).unwrap(),
            FreshnessState::Stale { silent_days: 68 }
        );
        assert_eq!(
            meta.content_digest.to_hex(),
            "948491cfc27d8673d5644479810805963f1a06eb67edbc3f036e6cfabd392be2"
        );
    }

    #[test]
    fn source_clock_uses_cube_end_with_monotone_strict_45_day_boundary() {
        let meta = metadata();
        for days in 1..=120 {
            let as_of = meta.cube_end.checked_add_days(days).unwrap();
            let expected = if days > 45 {
                FreshnessState::Stale {
                    silent_days: days as u32,
                }
            } else {
                FreshnessState::Current
            };
            assert_eq!(meta.freshness(as_of).unwrap(), expected);
            assert_eq!(
                vintage_freshness(&meta.vintage_key(), as_of).unwrap(),
                Some(expected)
            );
        }
        let lagging =
            StatCanMetadata::parse(metadata_json("2026-05-02", "2026-07-09T08:30").as_bytes())
                .unwrap();
        assert_eq!(
            lagging
                .freshness(parse_date("2026-07-09").unwrap())
                .unwrap(),
            FreshnessState::Stale { silent_days: 68 }
        );
        assert!(meta.freshness(parse_date("2026-05-02").unwrap()).is_err());
        assert_eq!(
            vintage_freshness(
                "legacy-release-2026-05-03",
                parse_date("2026-05-03").unwrap()
            )
            .unwrap(),
            None
        );
        assert!(
            vintage_freshness(
                "statcan-cube-2026-05-02-release-bad",
                parse_date("2026-05-03").unwrap()
            )
            .is_err()
        );
    }

    #[test]
    fn eastern_release_times_honor_dst_and_capture_cannot_predate_release() {
        for (local, utc) in [
            ("2026-05-03T08:30", "2026-05-03T12:30:00Z"),
            ("2026-01-04T08:30", "2026-01-04T13:30:00Z"),
        ] {
            assert_eq!(
                parse_release(local).unwrap().1,
                parse_release(utc).unwrap().1
            );
        }
        assert!(parse_release("2026-03-08T02:30").is_err());
        assert!(parse_release("2026-11-01T01:30").is_err());
        let meta = metadata();
        assert!(
            meta.capture_freshness(DcInstant::from_micros(meta.release_at.as_micros() - 1))
                .is_err()
        );
        assert_eq!(
            meta.capture_freshness(meta.release_at).unwrap(),
            FreshnessState::Current
        );
        let mut forged = meta.clone();
        forged.release_date = parse_date("2026-01-01").unwrap();
        assert!(forged.freshness(parse_date("2026-08-01").unwrap()).is_err());
    }

    #[test]
    fn metadata_errors_moved_products_and_parser_bounds_refuse_without_echoing_values() {
        let good = metadata_json("2026-05-02", "2026-05-03T08:30");
        let numeric = good.replace("\"13100768\"", "13100768");
        assert!(StatCanMetadata::parse(numeric.as_bytes()).is_ok());
        let moved = good.replace("13100768", "13100783");
        assert_eq!(
            StatCanMetadata::parse(moved.as_bytes())
                .unwrap_err()
                .code_num,
            250
        );
        for bad in [
            good.replace("SUCCESS", "FAILURE"),
            good.replace("\"responseStatusCode\":0", "\"responseStatusCode\":1"),
            good.replace("\"frequencyCode\":2", "\"frequencyCode\":6"),
            good.replace(
                "\"cubeEndDate\":",
                "\"cubeEndDate\":\"2026-05-02\",\"cubeEndDate\":",
            ),
            good.replace("2026-05-02", "2026-02-30"),
            good.replace("2026-05-02", "2026-06-02"),
            good.replace("\"cubeEndDate\"", "\"missingCubeEndDate\""),
            format!("{}{}{}", "[".repeat(40), good, "]".repeat(40)),
            format!("{good} secret-marker"),
        ] {
            let error = StatCanMetadata::parse(bad.as_bytes()).unwrap_err();
            assert!(!error.detail.contains("secret-marker"));
        }
        assert!(StatCanMetadata::parse(&vec![b' '; MAX_METADATA_BYTES + 1]).is_err());
    }

    #[test]
    fn native_cells_keep_missing_suppression_quality_and_revision_symbols_distinct() {
        let rows = [
            row("2026-05-02", 1, "0", "", "p"),
            row("2026-05-02", 2, "17", "E", "r"),
            row("2026-05-02", 3, "", "..", ""),
            row("2026-05-02", 4, "", "x", ""),
            row("2026-05-02", 5, "", "F", ""),
            row("2026-05-02", 6, "", "...", ""),
            row("2026-05-02", 7, "0", "0s", ""),
            row("2026-05-02", 8, "", ".", ""),
        ];
        let batch = StatCanBatch::parse(metadata(), &csv(&rows)).unwrap();
        let date = parse_date("2026-05-02").unwrap();
        let expected = [
            StatCanValue::Observed(0),
            StatCanValue::Observed(17),
            StatCanValue::MissingPeriod,
            StatCanValue::Suppressed,
            StatCanValue::TooUnreliable,
            StatCanValue::NotApplicable,
            StatCanValue::RoundedZero,
            StatCanValue::NotAvailable,
        ];
        for (index, expected) in expected.into_iter().enumerate() {
            let actual = batch.observation(&format!("v{}", index + 1), date).unwrap();
            assert_eq!(actual.value, expected);
            assert!(actual.to_json_line().contains(actual.value.status()));
            assert_eq!(actual.value.count_cell().is_some(), index < 2);
        }
        assert_eq!(
            batch.observation("v1", date).unwrap().value.count_cell(),
            Some(CountCell::Observed(0))
        );
        assert_eq!(batch.observation("v2", date).unwrap().quality, "E");
        assert_eq!(batch.observation("v2", date).unwrap().symbol, "r");
        assert!(
            batch
                .observation("v1", parse_date("2026-04-25").unwrap())
                .is_none()
        );
    }

    #[test]
    fn row_order_and_column_order_do_not_change_native_identity() {
        let rows = [
            row("2026-05-02", 1, "10", "", ""),
            row("2026-05-02", 2, "20", "", ""),
            row("2026-05-02", 3, "30", "", ""),
        ];
        let first = StatCanBatch::parse(metadata(), &csv(&rows)).unwrap();
        for permutation in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let reordered = csv(&permutation.map(|i| rows[i].clone()));
            let batch = StatCanBatch::parse(metadata(), &reordered).unwrap();
            assert_eq!(batch.canonical_digest(), first.canonical_digest());
        }
        let original = String::from_utf8(csv(&rows)).unwrap();
        let reversed = original
            .lines()
            .map(|line| line.split(',').rev().collect::<Vec<_>>().join(","))
            .collect::<Vec<_>>()
            .join("\r\n");
        let quoted = format!(
            "\u{feff}{}\r\n",
            reversed
                .lines()
                .map(|line| line
                    .split(',')
                    .map(|v| format!("\"{v}\""))
                    .collect::<Vec<_>>()
                    .join(","))
                .collect::<Vec<_>>()
                .join("\r\n")
        );
        let batch = StatCanBatch::parse(metadata(), quoted.as_bytes()).unwrap();
        assert_eq!(batch.canonical_digest(), first.canonical_digest());
        assert_ne!(batch.source_digest, first.source_digest);
    }

    #[test]
    fn invalid_native_cells_and_conflicting_support_fail_as_a_whole_batch() {
        let good = csv(&[row("2026-05-02", 1, "10", "", "")]);
        let good = String::from_utf8(good).unwrap();
        for bad in [
            good.replace(",10,,,", ",10,x,,"),
            good.replace(",10,,,", ",-1,,,"),
            good.replace(",10,,,", ",1.5,,,"),
            good.replace(",10,,,", ",,,,"),
            good.replace(",223,", ",001,"),
            good.replace(",units,", ",thousands,"),
            good.replace("2026-05-02", "2026-05-09"),
            good.replace(",All ages,", ",\"All ages\nprivate\","),
            good.replace("VALUE", "STATUS"),
            format!("{good}{}", row("2026-05-02", 1, "10", "", "")),
            format!(
                "{good}{}",
                row("2026-04-25", 1, "10", "", "").replace("Ontario", "Quebec")
            ),
        ] {
            assert!(
                StatCanBatch::parse(metadata(), bad.as_bytes()).is_err(),
                "unexpectedly accepted: {bad}"
            );
        }
        let cross_domain = good.replace("Ontario", "Texas");
        assert_eq!(
            StatCanBatch::parse(metadata(), cross_domain.as_bytes())
                .unwrap_err()
                .code_num,
            226
        );
        let pii = good.replace(
            "All ages",
            "secret-person@example.org https://statcan.gc.ca",
        );
        let refusal = StatCanBatch::parse(metadata(), pii.as_bytes()).unwrap_err();
        assert_eq!(refusal.code_num, 258);
        assert!(!refusal.detail.contains("secret-person"));
    }

    #[test]
    fn signed_revisions_preserve_previous_values_and_skip_confidential_arithmetic() {
        let old = StatCanBatch::parse(
            metadata(),
            &csv(&[
                row("2026-05-02", 1, "20", "", "p"),
                row("2026-05-02", 2, "", "x", ""),
            ]),
        )
        .unwrap();
        let later =
            StatCanMetadata::parse(metadata_json("2026-05-09", "2026-05-10T08:30").as_bytes())
                .unwrap();
        let revised = StatCanBatch::parse(
            later.clone(),
            &csv(&[
                row("2026-05-02", 1, "12", "", "r"),
                row("2026-05-02", 2, "25", "", ""),
                row("2026-05-09", 1, "30", "", "p"),
            ]),
        )
        .unwrap();
        let before_digest = old.canonical_digest();
        let revisions = revised.revisions_since(&old).unwrap();
        assert_eq!(revisions.len(), 1);
        assert_eq!(
            (revisions[0].before, revisions[0].after, revisions[0].delta),
            (20, 12, -8)
        );
        assert_eq!(old.canonical_digest(), before_digest);
        assert!(old.revisions_since(&revised).is_err());
        let wrong_support = StatCanBatch::parse(
            later,
            &csv(&[row("2026-05-02", 1, "12", "", "r").replace("Ontario", "Quebec")]),
        )
        .unwrap();
        assert!(wrong_support.revisions_since(&old).is_err());
    }

    #[test]
    fn complete_comparison_retains_source_states_absence_and_non_numeric_changes() {
        let before_rows = [
            row("2026-04-25", 1, "15", "", ""),
            row("2026-05-02", 1, "20", "", "p"),
            row("2026-05-02", 2, "", "x", ""),
            row("2026-05-02", 3, "13", "", ""),
            row("2026-05-02", 4, "", "..", ""),
            row("2026-05-02", 5, "", "F", ""),
            row("2026-05-02", 6, "", "...", ""),
            row("2026-05-02", 7, "0", "E", "p"),
            row("2026-05-02", 8, "7", "", ""),
            row("2026-05-02", 9, "", "x", ""),
        ];
        let after_rows = [
            row("2026-05-02", 1, "12", "", "r"),
            row("2026-05-09", 1, "10", "", "p"),
            row("2026-05-02", 2, "25", "", ""),
            row("2026-05-02", 3, "", "x", ""),
            row("2026-05-02", 4, "", ".", ""),
            row("2026-05-02", 5, "0", "0s", ""),
            row("2026-05-02", 6, "", ".", ""),
            row("2026-05-02", 7, "0", "A", "r").replace(",r,,0", ",r,t,0"),
            row("2026-05-02", 9, "", "x", ""),
            row("2026-05-02", 10, "", "..", ""),
        ];
        let later =
            StatCanMetadata::parse(metadata_json("2026-05-09", "2026-05-10T08:30").as_bytes())
                .unwrap();
        let before = StatCanBatch::parse(metadata(), &csv(&before_rows)).unwrap();
        let after = StatCanBatch::parse(later.clone(), &csv(&after_rows)).unwrap();
        let digests = (before.canonical_digest(), after.canonical_digest());
        let report = after.compare_since(&before).unwrap();
        assert_eq!(report.compared_observation_count, 12);
        assert_eq!(report.unchanged_observation_count, 1);
        assert_eq!(report.changes.len(), 11);
        assert_eq!(
            report.observed_revisions(),
            after.revisions_since(&before).unwrap()
        );
        assert_eq!(report.observed_revisions().len(), 1);
        let date = parse_date("2026-05-02").unwrap();
        let find = |vector: &str, date| {
            report
                .changes
                .iter()
                .find(|change| {
                    let endpoint = change.after().or_else(|| change.before()).unwrap();
                    endpoint.vector == vector && endpoint.reference_date == date
                })
                .unwrap()
        };
        for (vector, old, new, delta) in [
            (
                "v1",
                StatCanValue::Observed(20),
                StatCanValue::Observed(12),
                Some(-8),
            ),
            (
                "v2",
                StatCanValue::Suppressed,
                StatCanValue::Observed(25),
                None,
            ),
            (
                "v3",
                StatCanValue::Observed(13),
                StatCanValue::Suppressed,
                None,
            ),
            (
                "v4",
                StatCanValue::MissingPeriod,
                StatCanValue::NotAvailable,
                None,
            ),
            (
                "v5",
                StatCanValue::TooUnreliable,
                StatCanValue::RoundedZero,
                None,
            ),
            (
                "v6",
                StatCanValue::NotApplicable,
                StatCanValue::NotAvailable,
                None,
            ),
            (
                "v7",
                StatCanValue::Observed(0),
                StatCanValue::Observed(0),
                Some(0),
            ),
        ] {
            let change = find(vector, date);
            assert_eq!(change.kind(), "revised");
            assert_eq!(change.before().unwrap().value, old);
            assert_eq!(change.after().unwrap().value, new);
            assert_eq!(change.delta(), delta);
            assert!(parse_json(&change.to_json_line()).is_ok());
        }
        let quality = find("v7", date);
        assert_eq!(quality.before().unwrap().quality, "E");
        assert_eq!(quality.after().unwrap().quality, "A");
        assert_eq!(quality.before().unwrap().symbol, "p");
        assert_eq!(quality.after().unwrap().symbol, "r");
        assert!(!quality.before().unwrap().terminated);
        assert!(quality.after().unwrap().terminated);
        for (vector, date, kind) in [
            ("v1", parse_date("2026-04-25").unwrap(), "disappeared"),
            ("v1", parse_date("2026-05-09").unwrap(), "published"),
            ("v8", date, "disappeared"),
            ("v10", date, "published"),
        ] {
            let change = find(vector, date);
            assert_eq!(change.kind(), kind);
            assert_eq!(change.delta(), None);
            assert_eq!(change.before().is_none(), kind == "published");
            assert_eq!(change.after().is_none(), kind == "disappeared");
        }
        let keys: Vec<_> = report
            .changes
            .iter()
            .map(|change| {
                let endpoint = change.after().or_else(|| change.before()).unwrap();
                (endpoint.vector.as_str(), endpoint.reference_date)
            })
            .collect();
        assert!(keys.windows(2).all(|pair| pair[0] < pair[1]));
        let mut reversed_before = before_rows;
        reversed_before.reverse();
        let mut reversed_after = after_rows;
        reversed_after.reverse();
        assert_eq!(
            StatCanBatch::parse(later, &csv(&reversed_after))
                .unwrap()
                .compare_since(&StatCanBatch::parse(metadata(), &csv(&reversed_before)).unwrap())
                .unwrap(),
            report
        );
        assert_eq!(
            (before.canonical_digest(), after.canonical_digest()),
            digests
        );
    }

    #[test]
    fn comparisons_preserve_full_signed_count_range_and_reject_disjoint_support_rebinding() {
        let before = StatCanBatch::parse(
            metadata(),
            &csv(&[
                row("2026-05-02", 1, &u64::MAX.to_string(), "", ""),
                row("2026-05-02", 2, "0", "", ""),
            ]),
        )
        .unwrap();
        let later =
            StatCanMetadata::parse(metadata_json("2026-05-09", "2026-05-10T08:30").as_bytes())
                .unwrap();
        let after = StatCanBatch::parse(
            later.clone(),
            &csv(&[
                row("2026-05-02", 1, "0", "", ""),
                row("2026-05-02", 2, &u64::MAX.to_string(), "", ""),
            ]),
        )
        .unwrap();
        let revisions = after.revisions_since(&before).unwrap();
        assert_eq!(revisions[0].delta, -i128::from(u64::MAX));
        assert_eq!(revisions[1].delta, i128::from(u64::MAX));
        let changed_support = StatCanBatch::parse(
            later,
            &csv(&[row("2026-05-09", 1, "0", "", "").replace("Ontario", "Quebec")]),
        )
        .unwrap();
        assert_eq!(
            changed_support.compare_since(&before).unwrap_err().code_num,
            251
        );
    }

    #[test]
    fn stale_native_reads_are_visible_but_never_gate_eligible() {
        let batch =
            StatCanBatch::parse(metadata(), &csv(&[row("2026-05-02", 1, "10", "", "")])).unwrap();
        let mut bytes = Vec::new();
        assert_eq!(
            batch
                .write_jsonl(&mut bytes, parse_date("2026-06-16").unwrap(), true)
                .unwrap(),
            0
        );
        assert!(
            String::from_utf8(bytes)
                .unwrap()
                .contains("\"freshness_state\":\"Current\"")
        );
        let mut bytes = Vec::new();
        assert_eq!(
            batch
                .write_jsonl(&mut bytes, parse_date("2026-06-17").unwrap(), false)
                .unwrap(),
            4
        );
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains("\"freshness_state\":\"Stale\""));
        assert!(text.contains("\"silent_days\":46"));
        assert!(text.contains("\"stale_blocks_resolution\":true"));
        let mut bytes = Vec::new();
        let error = batch
            .write_jsonl(&mut bytes, parse_date("2026-06-17").unwrap(), true)
            .unwrap_err();
        assert_eq!((error.code_num, error.exit_code), (234, 6));
        assert!(bytes.is_empty());
    }
}
