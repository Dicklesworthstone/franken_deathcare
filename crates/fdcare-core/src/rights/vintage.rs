//! Canonical, bounded operator aggregate crossings shared by ingest and main.
//!
//! `FMT-VINTAGE-1` is one canonical JSON line. Integer fields are decimal JSON
//! integers, optional fields are `null`, and `rights_canonical` is the complete
//! S0 rights encoding in lowercase hex. Decoding reconstructs the admitted
//! public-source rights and compares the entire canonical document; it cannot
//! silently drop an obligation. Raw measurement CSV bytes retain both SHA-256
//! publisher checksums and BLAKE3 CAS identities.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::count::CountCell;
use crate::ids::{Digest32, Sha256};
use crate::time::{CivilDate, DcInstant};

use super::{LicenceLane, LicenceObligation, SourceRights};

pub const ADAPTER_ID: &str = "aggregate-measurements-v1";
pub const MAX_MANIFEST_BYTES: usize = 16 * 1024;
pub const MAX_CONTENT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_TERMS_BYTES: usize = 1024 * 1024;
pub const MAX_OBSERVATIONS: usize = 100_000;
pub const OBSERVATION_HEADER: &str =
    "question,slot,measurand,region,horizon_days,value_microunits,status";

/// Errors carry static diagnostics only: no source rows or confidential input
/// can be echoed into a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VintageError {
    code: u16,
    reason: &'static str,
}

impl VintageError {
    const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn refusal_code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        match self.code {
            250 | 252 => 3,
            251 => 8,
            _ => 7,
        }
    }
}

impl fmt::Display for VintageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for VintageError {}

const fn invalid() -> VintageError {
    VintageError::new(251, "invalid or noncanonical source crossing")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreshnessState {
    Current,
    MonthlyBatchPending,
    Stale { silent_days: u32 },
}

/// The implemented adapter accepts operator-held aggregate exports only.
/// Other access modes are named for interoperability but are not admitted by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessState {
    BulkDownload,
    PublicIndividualDocument,
    PublicOnRequest,
    OperatorControlled,
    Licensed,
    RestrictedPartner,
    NotCollected,
    UnknownAvailability,
}

impl AccessState {
    const fn as_str(self) -> &'static str {
        match self {
            Self::BulkDownload => "bulk-download",
            Self::PublicIndividualDocument => "public-individual-document",
            Self::PublicOnRequest => "public-on-request",
            Self::OperatorControlled => "operator-controlled",
            Self::Licensed => "licensed",
            Self::RestrictedPartner => "restricted-partner",
            Self::NotCollected => "not-collected",
            Self::UnknownAvailability => "unknown-availability",
        }
    }
}

/// Fixed admission rules for the implemented public §10.4 source subset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourcePolicy {
    pub source_slug: &'static str,
    pub licence_lane: LicenceLane,
    pub max_age_seconds: u64,
    pub population_required: bool,
    pub edition_required: bool,
    attribution_required: bool,
}

impl SourcePolicy {
    /// Conservative rights derived from the source catalog, never caller chosen.
    #[must_use]
    pub fn rights(self, content: Digest32, terms: Digest32) -> SourceRights {
        let mut rights = if self.licence_lane == LicenceLane::WonderSuppressed {
            SourceRights::wonder_suppressed(content, terms, "NCHS-9")
        } else {
            SourceRights::public_core(content, terms)
        };
        if self.attribution_required {
            rights
                .obligations
                .insert(LicenceObligation::Attribution { text: terms });
        }
        rights
    }
}

/// Resolve an R6 source and a §10.4 resolver lane together. T2 and ODbL inputs
/// require their own licensed crossing and are never relabeled as public data.
pub fn source_policy(source_id: &str, lane: &str) -> Result<SourcePolicy, VintageError> {
    let (
        source_slug,
        licence_lane,
        max_days,
        population_required,
        edition_required,
        attribution_required,
    ) = match (source_id, lane) {
        ("1.01", "wonder-final-annual") => (
            "cdc-wonder-1.01",
            LicenceLane::WonderSuppressed,
            400,
            true,
            true,
            true,
        ),
        ("1.02", "wonder-provisional-residence" | "wonder-provisional-occurrence") => (
            "cdc-wonder-1.02",
            LicenceLane::WonderSuppressed,
            45,
            true,
            true,
            true,
        ),
        ("1.22", "statcan-13-10-0768") => (
            "statcan-13-10-0768",
            LicenceLane::CoreT0T1,
            45,
            true,
            false,
            true,
        ),
        ("2.04", "cpi-segd02") => (
            "bls-cpi-segd02",
            LicenceLane::CoreT0T1,
            45,
            false,
            false,
            false,
        ),
        ("7.02" | "7.03", "issuer-kpi-sci-carriage") => (
            "sec-edgar-ex99-1",
            LicenceLane::CoreT0T1,
            110,
            false,
            false,
            false,
        ),
        ("3.03", _) => {
            return Err(VintageError::new(
                265,
                "licensed source requires its own rights-preserving adapter",
            ));
        }
        _ => {
            return Err(VintageError::new(
                250,
                "source and resolver lane are not admitted by this adapter",
            ));
        }
    };
    Ok(SourcePolicy {
        source_slug,
        licence_lane,
        max_age_seconds: max_days * 86_400,
        population_required,
        edition_required,
        attribution_required,
    })
}

/// Stable, domain-separated first-capture selector. Source, resolver lane and
/// vintage are individually length-prefixed so no concatenation is ambiguous.
#[must_use]
pub fn capture_key(source_id: &str, resolver_lane: &str, data_vintage: &str) -> Digest32 {
    let mut bytes = b"fdcare:ingest:first:v1\0".to_vec();
    for value in [source_id, resolver_lane, data_vintage] {
        bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
        bytes.extend_from_slice(value.as_bytes());
    }
    Digest32::blake3(&bytes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceManifest {
    pub source_id: String,
    pub resolver_lane: String,
    pub adapter: String,
    pub endpoint_url: String,
    pub fetched: DcInstant,
    pub release_available_lo: DcInstant,
    pub pull_date_utc: CivilDate,
    pub data_vintage: String,
    pub pop_vintage: Option<String>,
    pub content_digest: Digest32,
    pub terms_digest: Digest32,
    pub content_sha256: Sha256,
    pub terms_sha256: Sha256,
    pub rights: SourceRights,
    pub lane: LicenceLane,
    pub edition: Option<String>,
    pub access: AccessState,
    pub acquisition: Option<String>,
    pub pii_stripped_attestation: Option<Digest32>,
    pub freshness: FreshnessState,
    pub max_age_seconds: u64,
}

impl SourceManifest {
    pub fn source_slug(&self) -> Result<&'static str, VintageError> {
        Ok(source_policy(&self.source_id, &self.resolver_lane)?.source_slug)
    }

    pub fn validate(&self) -> Result<(), VintageError> {
        let policy = source_policy(&self.source_id, &self.resolver_lane)?;
        if self.adapter != ADAPTER_ID
            || !valid_identifier(&self.data_vintage)
            || self
                .pop_vintage
                .as_ref()
                .is_some_and(|s| !valid_identifier(s))
            || self.edition.as_ref().is_some_and(|s| !valid_identifier(s))
            || self
                .acquisition
                .as_ref()
                .is_some_and(|s| !valid_identifier(s))
            || self.access != AccessState::OperatorControlled
        {
            return Err(invalid());
        }
        if policy.population_required && self.pop_vintage.is_none() {
            return Err(VintageError::new(
                252,
                "mortality source requires a population vintage",
            ));
        }
        if policy.edition_required && self.edition.is_none() {
            return Err(VintageError::new(250, "WONDER source requires an edition"));
        }
        if self.lane != policy.licence_lane
            || self.rights != policy.rights(self.content_digest, self.terms_digest)
            || (self.max_age_seconds != policy.max_age_seconds
                // Existing aggregate captures froze a stricter 35-day StatCan
                // limit. Preserve their identities and that conservative bound;
                // newly captured releases use the plan's 45-day threshold.
                && !(self.source_id == "1.22"
                    && self.resolver_lane == "statcan-13-10-0768"
                    && self.max_age_seconds == 35 * 86_400))
        {
            return Err(VintageError::new(
                265,
                "source rights or derived lane differ from admission",
            ));
        }
        if self.fetched.as_micros() < 0
            || self.release_available_lo.as_micros() < 0
            || self.release_available_lo > self.fetched
            || CivilDate::from_unix_days(self.fetched.as_micros().div_euclid(86_400_000_000))
                .map_err(|_| invalid())?
                != self.pull_date_utc
        {
            return Err(invalid());
        }
        let elapsed = (self.fetched.as_micros() - self.release_available_lo.as_micros()) as u64;
        match self.freshness {
            FreshnessState::Current if elapsed > self.max_age_seconds * 1_000_000 => {
                return Err(invalid());
            }
            FreshnessState::Stale { silent_days }
                if u64::from(silent_days) != elapsed / 86_400_000_000 =>
            {
                return Err(invalid());
            }
            _ => {}
        }
        validate_endpoint(&self.source_id, &self.endpoint_url)?;
        Ok(())
    }

    /// Serialize one JSON line in a fixed field order; no whitespace or aliases.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, VintageError> {
        self.validate()?;
        let mut values = BTreeMap::new();
        let mut text = |key, value: String| {
            values.insert(key, JsonValue::Text(value));
        };
        text("access", self.access.as_str().into());
        text("adapter", self.adapter.clone());
        text("content_blake3", self.content_digest.to_hex());
        text("content_sha256", self.content_sha256.to_hex());
        text("data_vintage", self.data_vintage.clone());
        text("endpoint_url", self.endpoint_url.clone());
        text("format", "FMT-VINTAGE-1".into());
        text(
            "freshness",
            match self.freshness {
                FreshnessState::Current => "current".into(),
                FreshnessState::MonthlyBatchPending => "monthly-batch-pending".into(),
                FreshnessState::Stale { .. } => "stale".into(),
            },
        );
        text("licence_lane", self.lane.as_str().into());
        text("pull_date_utc", self.pull_date_utc.to_string());
        text("resolver_lane", self.resolver_lane.clone());
        let mut rights = Vec::new();
        self.rights.encode_canonical(&mut rights);
        text("rights_canonical", hex(&rights));
        text("source_id", self.source_id.clone());
        text("terms_blake3", self.terms_digest.to_hex());
        text("terms_sha256", self.terms_sha256.to_hex());
        for (key, value) in [
            ("acquisition", self.acquisition.clone()),
            ("edition", self.edition.clone()),
            (
                "pii_stripped_attestation",
                self.pii_stripped_attestation.map(|d| d.to_hex()),
            ),
            ("pop_vintage", self.pop_vintage.clone()),
        ] {
            values.insert(key, value.map_or(JsonValue::Null, JsonValue::Text));
        }
        for (key, value) in [
            ("fetched_micros", self.fetched.as_micros().to_string()),
            ("max_age_seconds", self.max_age_seconds.to_string()),
            (
                "release_available_lo_micros",
                self.release_available_lo.as_micros().to_string(),
            ),
            ("version", "1".to_string()),
        ] {
            values.insert(key, JsonValue::Integer(value));
        }
        values.insert(
            "silent_days",
            match self.freshness {
                FreshnessState::Stale { silent_days } => {
                    JsonValue::Integer(silent_days.to_string())
                }
                _ => JsonValue::Null,
            },
        );
        let mut out = String::from("{");
        for (i, (key, value)) in values.iter().enumerate() {
            if i != 0 {
                out.push(',');
            }
            out.push('"');
            out.push_str(key);
            out.push_str("\":");
            match value {
                JsonValue::Text(s) => {
                    out.push('"');
                    out.push_str(s);
                    out.push('"');
                }
                JsonValue::Integer(s) => out.push_str(s),
                JsonValue::Null => out.push_str("null"),
            }
        }
        out.push_str("}\n");
        if out.len() > MAX_MANIFEST_BYTES {
            return Err(invalid());
        }
        Ok(out.into_bytes())
    }

    /// Reject duplicate/unknown fields, alternate scalar encodings, unknown
    /// obligations, trailing records and any byte sequence not emitted above.
    pub fn decode_canonical(input: &[u8]) -> Result<Self, VintageError> {
        let fields = parse_json(input)?;
        let required = |key| match fields.get(key) {
            Some(JsonValue::Text(s)) => Ok(s.as_str()),
            _ => Err(invalid()),
        };
        let optional = |key| match fields.get(key) {
            Some(JsonValue::Text(s)) => Ok(Some(s.clone())),
            Some(JsonValue::Null) => Ok(None),
            _ => Err(invalid()),
        };
        let integer = |key| match fields.get(key) {
            Some(JsonValue::Integer(s)) => Ok(s.as_str()),
            _ => Err(invalid()),
        };
        if required("format")? != "FMT-VINTAGE-1"
            || integer("version")? != "1"
            || required("access")? != "operator-controlled"
        {
            return Err(invalid());
        }
        let source_id = required("source_id")?.to_string();
        let resolver_lane = required("resolver_lane")?.to_string();
        let policy = source_policy(&source_id, &resolver_lane)?;
        let digest = |key| Digest32::from_hex(required(key)?).map_err(|_| invalid());
        let content_digest = digest("content_blake3")?;
        let terms_digest = digest("terms_blake3")?;
        let fetched =
            DcInstant::from_micros(integer("fetched_micros")?.parse().map_err(|_| invalid())?);
        let freshness = match required("freshness")? {
            "current" => FreshnessState::Current,
            "monthly-batch-pending" => FreshnessState::MonthlyBatchPending,
            "stale" => FreshnessState::Stale {
                silent_days: integer("silent_days")?.parse().map_err(|_| invalid())?,
            },
            _ => return Err(invalid()),
        };
        let manifest = Self {
            source_id,
            resolver_lane,
            adapter: required("adapter")?.into(),
            endpoint_url: required("endpoint_url")?.into(),
            fetched,
            release_available_lo: DcInstant::from_micros(
                integer("release_available_lo_micros")?
                    .parse()
                    .map_err(|_| invalid())?,
            ),
            pull_date_utc: CivilDate::from_unix_days(
                fetched.as_micros().div_euclid(86_400_000_000),
            )
            .map_err(|_| invalid())?,
            data_vintage: required("data_vintage")?.into(),
            pop_vintage: optional("pop_vintage")?,
            content_digest,
            terms_digest,
            content_sha256: Sha256::from_hex(required("content_sha256")?).map_err(|_| invalid())?,
            terms_sha256: Sha256::from_hex(required("terms_sha256")?).map_err(|_| invalid())?,
            rights: policy.rights(content_digest, terms_digest),
            lane: policy.licence_lane,
            edition: optional("edition")?,
            access: AccessState::OperatorControlled,
            acquisition: optional("acquisition")?,
            pii_stripped_attestation: optional("pii_stripped_attestation")?
                .map(|s| Digest32::from_hex(&s).map_err(|_| invalid()))
                .transpose()?,
            freshness,
            max_age_seconds: integer("max_age_seconds")?.parse().map_err(|_| invalid())?,
        };
        if manifest.to_canonical_bytes()? != input {
            return Err(invalid());
        }
        Ok(manifest)
    }

    pub fn from_canonical_bytes(input: &[u8]) -> Result<Self, VintageError> {
        Self::decode_canonical(input)
    }

    pub fn digest(&self) -> Result<Digest32, VintageError> {
        Ok(Digest32::blake3(&self.to_canonical_bytes()?))
    }

    /// Authenticate exact held bytes before interpreting any measurement.
    pub fn verify_content(
        &self,
        content: &[u8],
        terms: &[u8],
    ) -> Result<Vec<SourceObservation>, VintageError> {
        self.validate()?;
        if content.len() > MAX_CONTENT_BYTES
            || terms.is_empty()
            || terms.len() > MAX_TERMS_BYTES
            || Digest32::blake3(content) != self.content_digest
            || Sha256::digest(content) != self.content_sha256
            || Digest32::blake3(terms) != self.terms_digest
            || Sha256::digest(terms) != self.terms_sha256
        {
            return Err(VintageError::new(
                251,
                "source content or terms digest does not authenticate",
            ));
        }
        let observations = decode_observations(content)?;
        if self.lane == LicenceLane::WonderSuppressed {
            for row in &observations {
                // No associated support count is available to establish safe
                // disclosure of rates. This adapter therefore admits counts only.
                if let ObservationValue::Observed(value) = row.value
                    && !u64::try_from(value)
                        .ok()
                        .filter(|microunits| microunits.is_multiple_of(1_000_000))
                        .is_some_and(|microunits| {
                            CountCell::observed(microunits / 1_000_000)
                                .validate_wonder_release()
                                .is_ok()
                        })
                {
                    return Err(VintageError::new(
                        255,
                        "WONDER requires integral released counts (zero or at least ten) or valueless suppression",
                    ));
                }
            }
        }
        Ok(observations)
    }
}

/// Integer measurements in exact microunits; ingest never supplies a forecast
/// category or caller-selected outcome. Missingness is explicit and valueless.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationValue {
    Observed(i64),
    Suppressed,
    Withdrawn,
    SourceGone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceObservation {
    pub question: String,
    pub slot: String,
    pub measurand: String,
    pub region: String,
    pub horizon_days: u32,
    pub value: ObservationValue,
}

/// A bounded unquoted RFC4180 subset: exactly seven columns, ASCII opaque
/// tokens, LF or CRLF rows, no embedded lines, no free-text/name/address fields.
/// All rows are checked, including those not selected by a downstream binding.
pub fn decode_observations(input: &[u8]) -> Result<Vec<SourceObservation>, VintageError> {
    if input.is_empty() || input.len() > MAX_CONTENT_BYTES || !input.ends_with(b"\n") {
        return Err(invalid());
    }
    let content = std::str::from_utf8(input).map_err(|_| invalid())?;
    let mut lines = content.lines();
    if lines.next() != Some(OBSERVATION_HEADER) {
        return Err(invalid());
    }
    let mut out = Vec::new();
    let mut keys = BTreeSet::new();
    for line in lines {
        if out.len() >= MAX_OBSERVATIONS || line.len() > 768 {
            return Err(invalid());
        }
        let fields: Vec<_> = line.split(',').collect();
        if fields.len() != 7 || !fields[..4].iter().all(|s| valid_identifier(s)) {
            return Err(invalid());
        }
        let horizon_days = parse_u32(fields[4])?;
        if horizon_days == 0 || horizon_days > 36_525 {
            return Err(invalid());
        }
        let value = match fields[6] {
            "observed" => {
                let v: i64 = fields[5].parse().map_err(|_| invalid())?;
                if v.to_string() != fields[5] {
                    return Err(invalid());
                }
                ObservationValue::Observed(v)
            }
            "suppressed" if fields[5].is_empty() => ObservationValue::Suppressed,
            "withdrawn" if fields[5].is_empty() => ObservationValue::Withdrawn,
            "source-gone" if fields[5].is_empty() => ObservationValue::SourceGone,
            _ => return Err(invalid()),
        };
        let key = (fields[0], fields[1], fields[2], fields[3], horizon_days);
        if !keys.insert(key) {
            return Err(VintageError::new(
                251,
                "duplicate aggregate measurement selector",
            ));
        }
        out.push(SourceObservation {
            question: fields[0].into(),
            slot: fields[1].into(),
            measurand: fields[2].into(),
            region: fields[3].into(),
            horizon_days,
            value,
        });
    }
    if out.is_empty() {
        return Err(invalid());
    }
    Ok(out)
}

/// Opaque input vocabulary used by both the capture config and row schema.
#[must_use]
pub fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b':'))
        && value != "."
        && value != ".."
}

fn parse_u32(s: &str) -> Result<u32, VintageError> {
    let value: u32 = s.parse().map_err(|_| invalid())?;
    if value.to_string() != s {
        return Err(invalid());
    }
    Ok(value)
}

fn validate_endpoint(source: &str, endpoint: &str) -> Result<(), VintageError> {
    if endpoint.len() > 2048
        || !endpoint.is_ascii()
        || endpoint
            .bytes()
            .any(|c| c <= b' ' || matches!(c, b'"' | b'\\' | b'?' | b'#' | b'@'))
    {
        return Err(invalid());
    }
    let Some(rest) = endpoint.strip_prefix("https://") else {
        return Err(invalid());
    };
    let host = rest.split('/').next().ok_or_else(invalid)?;
    let permitted = match source {
        "1.01" | "1.02" => host == "wonder.cdc.gov",
        "1.22" => matches!(host, "www150.statcan.gc.ca" | "www.statcan.gc.ca"),
        "2.04" => matches!(host, "api.bls.gov" | "download.bls.gov" | "www.bls.gov"),
        "7.02" | "7.03" => matches!(host, "www.sec.gov" | "data.sec.gov"),
        _ => false,
    };
    if !permitted {
        return Err(VintageError::new(
            250,
            "endpoint does not belong to the admitted source",
        ));
    }
    Ok(())
}

fn hex(input: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(input.len() * 2);
    for b in input {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 15) as usize] as char);
    }
    out
}

#[derive(Debug)]
enum JsonValue {
    Text(String),
    Integer(String),
    Null,
}

fn parse_json(input: &[u8]) -> Result<BTreeMap<String, JsonValue>, VintageError> {
    if input.len() > MAX_MANIFEST_BYTES || !input.starts_with(b"{") || !input.ends_with(b"}\n") {
        return Err(invalid());
    }
    let body = std::str::from_utf8(&input[1..input.len() - 2]).map_err(|_| invalid())?;
    let mut result = BTreeMap::new();
    let mut rest = body;
    while !rest.is_empty() {
        let (key, tail) = take_json_string(rest)?;
        rest = tail.strip_prefix(':').ok_or_else(invalid)?;
        let (value, tail) = if rest.starts_with('"') {
            let (v, tail) = take_json_string(rest)?;
            (JsonValue::Text(v.to_string()), tail)
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            let v = &rest[..end];
            let value = if v == "null" {
                JsonValue::Null
            } else if !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit() || c == b'-') {
                JsonValue::Integer(v.to_string())
            } else {
                return Err(invalid());
            };
            (value, &rest[end..])
        };
        if result.len() >= 32 || result.insert(key.to_string(), value).is_some() {
            return Err(invalid());
        }
        if tail.is_empty() {
            break;
        }
        rest = tail
            .strip_prefix(',')
            .filter(|s| !s.is_empty())
            .ok_or_else(invalid)?;
    }
    Ok(result)
}

fn take_json_string(input: &str) -> Result<(&str, &str), VintageError> {
    let value = input.strip_prefix('"').ok_or_else(invalid)?;
    let end = value.find('"').ok_or_else(invalid)?;
    let field = &value[..end];
    if field
        .bytes()
        .any(|c| !(0x20..0x7f).contains(&c) || c == b'\\')
    {
        return Err(invalid());
    }
    Ok((field, &value[end + 1..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> (SourceManifest, Vec<u8>, Vec<u8>) {
        let data =
            format!("{OBSERVATION_HEADER}\nq1,s1,cpi,US,30,301250000,observed\n").into_bytes();
        let terms = b"Public BLS statistical data terms".to_vec();
        let policy = source_policy("2.04", "cpi-segd02").unwrap();
        let content_digest = Digest32::blake3(&data);
        let terms_digest = Digest32::blake3(&terms);
        let fetched = DcInstant::from_micros(1_800_000_000_000_000);
        (
            SourceManifest {
                source_id: "2.04".into(),
                resolver_lane: "cpi-segd02".into(),
                adapter: ADAPTER_ID.into(),
                endpoint_url: "https://api.bls.gov/publicAPI/v2/timeseries/data/".into(),
                fetched,
                release_available_lo: DcInstant::from_micros(fetched.as_micros() - 1_000_000),
                pull_date_utc: CivilDate::from_unix_days(
                    fetched.as_micros().div_euclid(86_400_000_000),
                )
                .unwrap(),
                data_vintage: "2026-11".into(),
                pop_vintage: None,
                content_digest,
                terms_digest,
                content_sha256: Sha256::digest(&data),
                terms_sha256: Sha256::digest(&terms),
                rights: policy.rights(content_digest, terms_digest),
                lane: policy.licence_lane,
                edition: None,
                access: AccessState::OperatorControlled,
                acquisition: None,
                pii_stripped_attestation: None,
                freshness: FreshnessState::Current,
                max_age_seconds: policy.max_age_seconds,
            },
            data,
            terms,
        )
    }

    #[test]
    fn canonical_manifest_authenticates_both_algorithms_and_exact_bytes() {
        let (manifest, data, terms) = example();
        let bytes = manifest.to_canonical_bytes().unwrap();
        assert_eq!(SourceManifest::decode_canonical(&bytes).unwrap(), manifest);
        assert_eq!(manifest.digest().unwrap(), Digest32::blake3(&bytes));
        assert_eq!(
            manifest.verify_content(&data, &terms).unwrap()[0].value,
            ObservationValue::Observed(301250000)
        );
        let mut tampered = data.clone();
        tampered[OBSERVATION_HEADER.len() + 2] = b'2';
        assert_eq!(
            manifest
                .verify_content(&tampered, &terms)
                .unwrap_err()
                .code(),
            251
        );
        assert_eq!(
            manifest
                .verify_content(&data, b"changed")
                .unwrap_err()
                .code(),
            251
        );
        let mut bad_sha = manifest.clone();
        bad_sha.content_sha256 = Sha256::digest(b"different");
        assert_eq!(
            bad_sha.verify_content(&data, &terms).unwrap_err().code(),
            251
        );
        let alternate = String::from_utf8(bytes.clone())
            .unwrap()
            .replace("\"version\":1", "\"version\":01");
        assert!(SourceManifest::decode_canonical(alternate.as_bytes()).is_err());
        let duplicate = String::from_utf8(bytes)
            .unwrap()
            .replace("{", "{\"version\":1,");
        assert!(SourceManifest::decode_canonical(duplicate.as_bytes()).is_err());
    }

    #[test]
    fn rights_source_date_and_endpoint_fail_closed() {
        assert_eq!(invalid().exit_code(), 8);
        assert_eq!(
            source_policy("unknown", "unknown").unwrap_err().exit_code(),
            3
        );
        assert_eq!(
            source_policy("3.03", "tx-crematory-annual")
                .unwrap_err()
                .exit_code(),
            7
        );
        let (mut manifest, _, _) = example();
        manifest
            .rights
            .obligations
            .insert(LicenceObligation::NoMarketingUse);
        assert_eq!(manifest.to_canonical_bytes().unwrap_err().code(), 265);
        let (mut manifest, _, _) = example();
        manifest.endpoint_url = "https://api.bls.gov@attacker.invalid/".into();
        assert!(manifest.to_canonical_bytes().is_err());
        manifest.endpoint_url = "https://api.bls.gov/data?token=private".into();
        assert!(manifest.to_canonical_bytes().is_err());
        let (mut manifest, _, _) = example();
        manifest.release_available_lo = DcInstant::from_micros(manifest.fetched.as_micros() + 1);
        assert!(manifest.to_canonical_bytes().is_err());
        assert_eq!(
            source_policy("3.03", "tx-crematory-annual")
                .unwrap_err()
                .code(),
            265
        );
        assert_eq!(
            source_policy("2.04", "wonder-final-annual")
                .unwrap_err()
                .code(),
            250
        );
    }

    #[test]
    fn statcan_uses_45_days_without_rewriting_stricter_historical_captures() {
        let policy = source_policy("1.22", "statcan-13-10-0768").unwrap();
        assert_eq!(policy.max_age_seconds, 45 * 86_400);
        let (mut manifest, content, terms) = example();
        manifest.source_id = "1.22".into();
        manifest.resolver_lane = "statcan-13-10-0768".into();
        manifest.endpoint_url = "https://www150.statcan.gc.ca/t1/tbl1/".into();
        manifest.pop_vintage = Some("2026-vintage".into());
        manifest.rights = policy.rights(manifest.content_digest, manifest.terms_digest);
        for days in [35, 45] {
            manifest.max_age_seconds = days * 86_400;
            let bytes = manifest.to_canonical_bytes().unwrap();
            let reopened = SourceManifest::decode_canonical(&bytes).unwrap();
            assert_eq!(reopened, manifest);
            assert_eq!(reopened.to_canonical_bytes().unwrap(), bytes);
            assert!(reopened.verify_content(&content, &terms).is_ok());
        }
        manifest.max_age_seconds = 45 * 86_400;
        manifest.release_available_lo =
            DcInstant::from_micros(manifest.fetched.as_micros() - 45 * 86_400_000_000);
        assert!(manifest.to_canonical_bytes().is_ok());
        manifest.release_available_lo =
            DcInstant::from_micros(manifest.fetched.as_micros() - 46 * 86_400_000_000);
        assert_eq!(manifest.to_canonical_bytes().unwrap_err().code(), 251);
        manifest.freshness = FreshnessState::Stale { silent_days: 46 };
        assert!(manifest.to_canonical_bytes().is_ok());
        manifest.max_age_seconds = 46 * 86_400;
        assert_eq!(manifest.to_canonical_bytes().unwrap_err().code(), 265);
    }

    #[test]
    fn suppression_is_never_a_number_and_selection_is_unique() {
        let rows = format!("{OBSERVATION_HEADER}\r\nq,s,count,US,30,,suppressed\r\n");
        assert_eq!(
            decode_observations(rows.as_bytes()).unwrap()[0].value,
            ObservationValue::Suppressed
        );
        for row in [
            "q,s,count,US,30,0,suppressed",
            "q,s,count,US,30,-0,observed",
            "q,s,count,US,030,1,observed",
            "q,s,count,US,30,1e6,observed",
            "person@example.com,s,count,US,30,100,observed",
            "q,s,count,US,30,1,observed,extra",
        ] {
            assert!(
                decode_observations(format!("{OBSERVATION_HEADER}\n{row}\n").as_bytes()).is_err()
            );
        }
        let duplicate =
            format!("{OBSERVATION_HEADER}\nq,s,c,US,30,1,observed\nq,s,c,US,30,2,observed\n");
        assert!(decode_observations(duplicate.as_bytes()).is_err());
        assert_ne!(capture_key("a", "bc", "v"), capture_key("ab", "c", "v"));
        assert_ne!(capture_key("a", "b", "v"), capture_key("a", "c", "v"));
    }

    #[test]
    fn wonder_counts_preserve_suppression_and_refuse_unsafe_point_values() {
        let (mut manifest, _, terms) = example();
        manifest.source_id = "1.02".into();
        manifest.resolver_lane = "wonder-provisional-residence".into();
        manifest.endpoint_url = "https://wonder.cdc.gov/mcd-icd10-provisional.html".into();
        manifest.pop_vintage = Some("2025-vintage".into());
        manifest.edition = Some("provisional-2026-11".into());
        let policy = source_policy(&manifest.source_id, &manifest.resolver_lane).unwrap();
        manifest.lane = policy.licence_lane;
        manifest.max_age_seconds = policy.max_age_seconds;
        for (measurand, value, status, allowed) in [
            ("deaths.provisional.residence", "1000000", "observed", false),
            ("deaths.provisional.residence", "9000000", "observed", false),
            ("deaths.provisional.residence", "0", "observed", true),
            ("deaths.provisional.residence", "-1", "observed", false),
            ("deaths.provisional.residence", "500000", "observed", false),
            (
                "deaths.provisional.residence",
                "-1000000",
                "observed",
                false,
            ),
            (
                "deaths.provisional.residence",
                "10500000",
                "observed",
                false,
            ),
            ("deaths.provisional.residence", "10000000", "observed", true),
            ("deaths.provisional.residence", "", "suppressed", true),
        ] {
            let data = format!("{OBSERVATION_HEADER}\nq,s,{measurand},US,30,{value},{status}\n");
            manifest.content_digest = Digest32::blake3(data.as_bytes());
            manifest.content_sha256 = Sha256::digest(data.as_bytes());
            manifest.rights = policy.rights(manifest.content_digest, manifest.terms_digest);
            let result = manifest.verify_content(data.as_bytes(), &terms);
            if allowed {
                let rows = result.unwrap();
                assert_eq!(rows.len(), 1);
                assert_eq!(
                    rows[0].value,
                    if status == "observed" {
                        ObservationValue::Observed(value.parse().unwrap())
                    } else {
                        ObservationValue::Suppressed
                    }
                );
            } else {
                let refusal = result.unwrap_err();
                assert_eq!(refusal.code(), 255);
                assert_eq!(refusal.exit_code(), 7);
            }
        }
    }
}
