//! Bounded deterministic JSON and rights codec shared with ingest crossings.

use super::{CaptureStatus, ResolverMetadata, SnapshotRefusal};
use crate::ids::{Digest32, PolicyRef};
use crate::rights::{
    AccessState, ExclusionGround, ExportForm, FreshnessState, LicenceLane, LicenceObligation,
    Purpose, RetentionRule, ShareAlikeLicence, SourceDisposition, SourceRights, TermsStatus,
};
use crate::time::{CivilDate, DcInstant};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Array(Vec<Self>),
    Object(BTreeMap<String, Self>),
}

impl JsonValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Self]> {
        match self {
            Self::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, Self>> {
        match self {
            Self::Object(m) => Some(m),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
    nodes: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
            depth: 0,
            nodes: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        if self.depth >= 32 || self.nodes >= 100_000 {
            return Err("JSON nesting or value limit exceeded".to_owned());
        }
        self.nodes += 1;
        self.depth += 1;
        self.skip_ws();
        let Some(b) = self.peek() else {
            return Err("unexpected EOF".to_owned());
        };
        let result = match b {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonValue::Str),
            b't' => self.expect_lit(b"true").map(|()| JsonValue::Bool(true)),
            b'f' => self.expect_lit(b"false").map(|()| JsonValue::Bool(false)),
            b'n' => self.expect_lit(b"null").map(|()| JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_int(),
            other => Err(format!(
                "unexpected byte '{}' at {}",
                other as char, self.pos
            )),
        };
        self.depth -= 1;
        result
    }

    fn expect_lit(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("expected literal at {}", self.pos))
        }
    }

    fn parse_int(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digit_start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos == digit_start {
            return Err(format!("invalid integer at {start}"));
        }
        if self.pos - digit_start > 1 && self.bytes[digit_start] == b'0' {
            return Err("leading zero in JSON integer".to_owned());
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| format!("utf8 int error: {e}"))?;
        let n = slice
            .parse::<i64>()
            .map_err(|e| format!("i64 parse error '{slice}': {e}"))?;
        Ok(JsonValue::Int(n))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("expected '\"' at {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            if out.len() > 65_536 {
                return Err("JSON string limit exceeded".to_owned());
            }
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.pos >= self.bytes.len() {
                        return Err("unterminated escape".to_owned());
                    }
                    let esc = self.bytes[self.pos];
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("truncated \\u escape".to_owned());
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| "invalid \\u utf8".to_owned())?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| format!("invalid \\u hex '{hex}'"))?;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| format!("invalid unicode scalar {code:#x}"))?;
                            out.push(ch);
                            self.pos += 4;
                        }
                        other => return Err(format!("invalid escape '\\{}'", other as char)),
                    }
                }
                0..=0x1f => return Err("unescaped control byte in JSON string".to_owned()),
                _ => {
                    let start = self.pos - 1;
                    let rest = std::str::from_utf8(&self.bytes[start..])
                        .map_err(|e| format!("invalid utf-8 in string: {e}"))?;
                    let ch = rest.chars().next().ok_or_else(|| "eof in str".to_owned())?;
                    out.push(ch);
                    self.pos = start + ch.len_utf8();
                }
            }
        }
        Err("unterminated string".to_owned())
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(format!("expected ',' or ']' at {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("expected ':' at {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            if map.insert(key.clone(), val).is_some() {
                return Err(format!("duplicate JSON key '{key}'"));
            }
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(format!("expected ',' or '}}' at {}", self.pos)),
            }
        }
    }
}

pub fn parse_json(input: &str) -> Result<JsonValue, String> {
    if input.len() > 1024 * 1024 {
        return Err("JSON byte limit exceeded".to_owned());
    }
    let mut p = JsonParser::new(input);
    let val = p.parse_value()?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(format!("trailing bytes at offset {}", p.pos));
    }
    Ok(val)
}

pub fn push_json_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
}

#[doc(hidden)]
pub fn push_json_str(out: &mut String, s: &str) {
    out.push('"');
    push_json_escaped(out, s);
    out.push('"');
}

#[doc(hidden)]
pub fn req_json_str<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
    sid: Option<&str>,
) -> Result<&'a str, SnapshotRefusal> {
    obj.get(key).and_then(JsonValue::as_str).ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("missing required string field '{key}'"),
        )
    })
}

#[doc(hidden)]
pub fn opt_json_str(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    sid: Option<&str>,
) -> Result<Option<String>, SnapshotRefusal> {
    match obj.get(key) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Str(s)) => Ok(Some(s.clone())),
        _ => Err(SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("optional field '{key}' must be string or null"),
        )),
    }
}

#[doc(hidden)]
pub fn req_json_i64(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    sid: Option<&str>,
) -> Result<i64, SnapshotRefusal> {
    obj.get(key).and_then(JsonValue::as_i64).ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("missing required integer field '{key}'"),
        )
    })
}

#[doc(hidden)]
pub fn req_json_u64(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
    sid: Option<&str>,
) -> Result<u64, SnapshotRefusal> {
    let n = req_json_i64(obj, key, sid)?;
    u64::try_from(n).map_err(|_| {
        SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("field '{key}' must be non-negative, got {n}"),
        )
    })
}

#[doc(hidden)]
pub fn parse_licence_lane(raw: &str, sid: Option<&str>) -> Result<LicenceLane, SnapshotRefusal> {
    match raw {
        "CoreT0T1" => Ok(LicenceLane::CoreT0T1),
        "OdblT1Sa" => Ok(LicenceLane::OdblT1Sa),
        "WonderSuppressed" => Ok(LicenceLane::WonderSuppressed),
        "InternalT2" => Ok(LicenceLane::InternalT2),
        other => Err(SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("unknown LicenceLane '{other}'"),
        )),
    }
}

/// Parse ISO `YYYY-MM-DD` civil date into S0 `CivilDate`.
pub fn parse_civil_date_iso(raw: &str, sid: Option<&str>) -> Result<CivilDate, SnapshotRefusal> {
    let parts: Vec<&str> = raw.split('-').collect();
    if parts.len() != 3 {
        return Err(SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("invalid ISO CivilDate '{raw}'"),
        ));
    }
    let y = parts[0].parse::<i16>().map_err(|_| {
        SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("invalid year in '{raw}'"),
        )
    })?;
    let m = parts[1].parse::<u8>().map_err(|_| {
        SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("invalid month in '{raw}'"),
        )
    })?;
    let d = parts[2].parse::<u8>().map_err(|_| {
        SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), format!("invalid day in '{raw}'"))
    })?;
    CivilDate::new(y, m, d).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("bad CivilDate '{raw}': {e}"),
        )
    })
}

#[doc(hidden)]
pub fn encode_freshness_json(f: FreshnessState, out: &mut String) {
    match f {
        FreshnessState::Current => out.push_str("{\"state\":\"Current\"}"),
        FreshnessState::MonthlyBatchPending => out.push_str("{\"state\":\"MonthlyBatchPending\"}"),
        FreshnessState::Stale { silent_days } => {
            out.push_str("{\"silent_days\":");
            out.push_str(&silent_days.to_string());
            out.push_str(",\"state\":\"Stale\"}");
        }
    }
}

#[doc(hidden)]
pub fn decode_freshness_json(
    val: &JsonValue,
    sid: Option<&str>,
) -> Result<FreshnessState, SnapshotRefusal> {
    let obj = val.as_object().ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "freshness must be object")
    })?;
    match req_json_str(obj, "state", sid)? {
        "Current" => Ok(FreshnessState::Current),
        "MonthlyBatchPending" => Ok(FreshnessState::MonthlyBatchPending),
        "Stale" => {
            let days = req_json_u64(obj, "silent_days", sid)?;
            let silent_days = u32::try_from(days).map_err(|_| {
                SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "silent_days overflow")
            })?;
            Ok(FreshnessState::Stale { silent_days })
        }
        other => Err(SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("unknown freshness state '{other}'"),
        )),
    }
}

#[doc(hidden)]
pub fn encode_access_state_json(access: &AccessState, out: &mut String) {
    match access {
        AccessState::Forbidden { policy } => {
            out.push_str("{\"kind\":\"Forbidden\",\"policy\":");
            push_json_str(out, policy.as_str());
            out.push('}');
        }
        other => {
            out.push_str("{\"kind\":");
            push_json_str(out, other.as_str());
            out.push('}');
        }
    }
}

#[doc(hidden)]
pub fn decode_access_state_json(
    val: &JsonValue,
    sid: Option<&str>,
) -> Result<AccessState, SnapshotRefusal> {
    let obj = val.as_object().ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "access must be object")
    })?;
    match req_json_str(obj, "kind", sid)? {
        "BulkDownload" => Ok(AccessState::BulkDownload),
        "PublicIndividualDocument" => Ok(AccessState::PublicIndividualDocument),
        "PublicOnRequest" => Ok(AccessState::PublicOnRequest),
        "OperatorControlled" => Ok(AccessState::OperatorControlled),
        "Licensed" => Ok(AccessState::Licensed),
        "RestrictedPartner" => Ok(AccessState::RestrictedPartner),
        "NotCollected" => Ok(AccessState::NotCollected),
        "UnknownAvailability" => Ok(AccessState::UnknownAvailability),
        "Forbidden" => {
            let p = req_json_str(obj, "policy", sid)?;
            let pref = PolicyRef::mint(p).map_err(|e| {
                SnapshotRefusal::manifest_corrupt(
                    sid.map(str::to_owned),
                    format!("bad policy ref: {e}"),
                )
            })?;
            Ok(AccessState::Forbidden { policy: pref })
        }
        other => Err(SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("unknown AccessState '{other}'"),
        )),
    }
}

#[doc(hidden)]
pub fn encode_capture_status_json(status: &CaptureStatus, out: &mut String) {
    match status {
        CaptureStatus::Captured {
            url,
            http_status,
            byte_len,
        } => {
            out.push_str("{\"byte_len\":");
            out.push_str(&byte_len.to_string());
            out.push_str(",\"http_status\":");
            out.push_str(&http_status.to_string());
            out.push_str(",\"kind\":\"Captured\",\"url\":");
            push_json_str(out, url);
            out.push('}');
        }
        CaptureStatus::OperatorProvided { byte_len } => {
            out.push_str("{\"byte_len\":");
            out.push_str(&byte_len.to_string());
            out.push_str(",\"kind\":\"OperatorProvided\"}");
        }
        CaptureStatus::Fixture {
            fixture_id,
            byte_len,
        } => {
            out.push_str("{\"byte_len\":");
            out.push_str(&byte_len.to_string());
            out.push_str(",\"fixture_id\":");
            push_json_str(out, fixture_id);
            out.push_str(",\"kind\":\"Fixture\"}");
        }
        CaptureStatus::Missing {
            reason,
            operator_bead,
        } => {
            out.push_str("{\"kind\":\"Missing\",\"operator_bead\":");
            match operator_bead {
                Some(b) => push_json_str(out, b),
                None => out.push_str("null"),
            }
            out.push_str(",\"reason\":");
            push_json_str(out, reason);
            out.push('}');
        }
    }
}

#[doc(hidden)]
pub fn decode_capture_status_json(
    val: &JsonValue,
    sid: Option<&str>,
) -> Result<CaptureStatus, SnapshotRefusal> {
    let obj = val.as_object().ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "capture_status must be object")
    })?;
    match req_json_str(obj, "kind", sid)? {
        "Captured" => {
            let url = req_json_str(obj, "url", sid)?.to_owned();
            let http_status =
                u16::try_from(req_json_u64(obj, "http_status", sid)?).map_err(|_| {
                    SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "bad http_status")
                })?;
            let byte_len = req_json_u64(obj, "byte_len", sid)?;
            Ok(CaptureStatus::Captured {
                url,
                http_status,
                byte_len,
            })
        }
        "OperatorProvided" => Ok(CaptureStatus::OperatorProvided {
            byte_len: req_json_u64(obj, "byte_len", sid)?,
        }),
        "Fixture" => {
            let fixture_id = req_json_str(obj, "fixture_id", sid)?.to_owned();
            let byte_len = req_json_u64(obj, "byte_len", sid)?;
            Ok(CaptureStatus::Fixture {
                fixture_id,
                byte_len,
            })
        }
        "Missing" => {
            let reason = req_json_str(obj, "reason", sid)?.to_owned();
            let operator_bead = opt_json_str(obj, "operator_bead", sid)?;
            Ok(CaptureStatus::Missing {
                reason,
                operator_bead,
            })
        }
        other => Err(SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("unknown capture_status kind '{other}'"),
        )),
    }
}

#[doc(hidden)]
pub fn encode_source_rights_json(r: &SourceRights, out: &mut String) {
    out.push_str("{\"disposition\":");
    match &r.disposition {
        SourceDisposition::Admitted => out.push_str("{\"kind\":\"Admitted\"}"),
        SourceDisposition::Excluded { ground } => {
            out.push_str("{\"ground\":");
            match ground {
                ExclusionGround::PolicyForbidden { reason } => {
                    out.push_str("{\"kind\":\"PolicyForbidden\",\"reason\":");
                    push_json_str(out, reason);
                    out.push('}');
                }
                ExclusionGround::LicenceRequired { licensor } => {
                    out.push_str("{\"kind\":\"LicenceRequired\",\"licensor\":");
                    push_json_str(out, licensor);
                    out.push('}');
                }
            }
            out.push_str(",\"kind\":\"Excluded\"}");
        }
    }
    out.push_str(",\"export\":[");
    for (idx, ef) in r.export.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let s = match ef {
            ExportForm::Raw => "Raw",
            ExportForm::ReleaseView => "ReleaseView",
            ExportForm::Aggregates => "Aggregates",
            ExportForm::Moments => "Moments",
        };
        push_json_str(out, s);
    }
    out.push_str("],\"lineage\":");
    push_json_str(out, &r.lineage.to_hex());
    out.push_str(",\"obligations\":[");
    for (idx, ob) in r.obligations.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match ob {
            LicenceObligation::Attribution { text } => {
                out.push_str("{\"kind\":\"Attribution\",\"text\":");
                push_json_str(out, &text.to_hex());
                out.push('}');
            }
            LicenceObligation::ShareAlike { licence } => {
                let l = match licence {
                    ShareAlikeLicence::Odbl10 => "Odbl10",
                };
                out.push_str("{\"kind\":\"ShareAlike\",\"licence\":");
                push_json_str(out, l);
                out.push('}');
            }
            LicenceObligation::Suppression { rule } => {
                out.push_str("{\"kind\":\"Suppression\",\"rule\":");
                push_json_str(out, rule);
                out.push('}');
            }
            LicenceObligation::NoReidentification => {
                out.push_str("{\"kind\":\"NoReidentification\"}");
            }
            LicenceObligation::NoRedistribution => {
                out.push_str("{\"kind\":\"NoRedistribution\"}");
            }
            LicenceObligation::NoMarketingUse => {
                out.push_str("{\"kind\":\"NoMarketingUse\"}");
            }
            LicenceObligation::NoAiTraining => {
                out.push_str("{\"kind\":\"NoAiTraining\"}");
            }
            LicenceObligation::AgreementTerms { agreement } => {
                out.push_str("{\"agreement\":");
                push_json_str(out, &agreement.to_hex());
                out.push_str(",\"kind\":\"AgreementTerms\"}");
            }
        }
    }
    out.push_str("],\"purposes\":[");
    for (idx, p) in r.purposes.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match p {
            Purpose::Any => out.push_str("{\"kind\":\"Any\"}"),
            Purpose::StatisticalReportingAnalysis => {
                out.push_str("{\"kind\":\"StatisticalReportingAnalysis\"}");
            }
            Purpose::Calibration => out.push_str("{\"kind\":\"Calibration\"}"),
            Purpose::LicensingSpotCheck => out.push_str("{\"kind\":\"LicensingSpotCheck\"}"),
            Purpose::Declared(id) => {
                out.push_str("{\"id\":");
                push_json_str(out, id);
                out.push_str(",\"kind\":\"Declared\"}");
            }
        }
    }
    out.push_str("],\"retention\":[");
    for (idx, rr) in r.retention.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        match rr {
            RetentionRule::Indefinite => out.push_str("{\"kind\":\"Indefinite\"}"),
            RetentionRule::CurrentVintageOnly => {
                out.push_str("{\"kind\":\"CurrentVintageOnly\"}");
            }
            RetentionRule::UntilAgreementEnds(d) => {
                out.push_str("{\"agreement\":");
                push_json_str(out, &d.to_hex());
                out.push_str(",\"kind\":\"UntilAgreementEnds\"}");
            }
            RetentionRule::ErasableOnRequest => {
                out.push_str("{\"kind\":\"ErasableOnRequest\"}");
            }
        }
    }
    out.push_str("],\"terms\":");
    match r.terms {
        TermsStatus::Confirmed(d) => {
            out.push_str("{\"digest\":");
            push_json_str(out, &d.to_hex());
            out.push_str(",\"kind\":\"Confirmed\"}");
        }
        TermsStatus::Unconfirmed => out.push_str("{\"kind\":\"Unconfirmed\"}"),
        TermsStatus::Held { since } => {
            out.push_str("{\"kind\":\"Held\",\"since_us\":");
            out.push_str(&since.as_micros().to_string());
            out.push('}');
        }
    }
    out.push('}');
}

#[doc(hidden)]
pub fn decode_source_rights_json(
    val: &JsonValue,
    sid: Option<&str>,
) -> Result<SourceRights, SnapshotRefusal> {
    let obj = val.as_object().ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "rights must be JSON object")
    })?;
    let lineage = Digest32::from_hex(req_json_str(obj, "lineage", sid)?).map_err(|e| {
        SnapshotRefusal::manifest_corrupt(
            sid.map(str::to_owned),
            format!("bad rights.lineage: {e}"),
        )
    })?;

    let mut obligations = BTreeSet::new();
    let raw_obs = obj
        .get("obligations")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "missing rights.obligations")
        })?;
    for item in raw_obs {
        let m = item.as_object().ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "obligation must be object")
        })?;
        let ob = match req_json_str(m, "kind", sid)? {
            "Attribution" => LicenceObligation::Attribution {
                text: Digest32::from_hex(req_json_str(m, "text", sid)?).map_err(|e| {
                    SnapshotRefusal::manifest_corrupt(
                        sid.map(str::to_owned),
                        format!("bad hex: {e}"),
                    )
                })?,
            },
            "ShareAlike" => match req_json_str(m, "licence", sid)? {
                "Odbl10" => LicenceObligation::ShareAlike {
                    licence: ShareAlikeLicence::Odbl10,
                },
                other => {
                    return Err(SnapshotRefusal::manifest_corrupt(
                        sid.map(str::to_owned),
                        format!("unknown share-alike '{other}'"),
                    ));
                }
            },
            "Suppression" => LicenceObligation::Suppression {
                rule: req_json_str(m, "rule", sid)?.to_owned(),
            },
            "NoReidentification" => LicenceObligation::NoReidentification,
            "NoRedistribution" => LicenceObligation::NoRedistribution,
            "NoMarketingUse" => LicenceObligation::NoMarketingUse,
            "NoAiTraining" => LicenceObligation::NoAiTraining,
            "AgreementTerms" => LicenceObligation::AgreementTerms {
                agreement: Digest32::from_hex(req_json_str(m, "agreement", sid)?).map_err(|e| {
                    SnapshotRefusal::manifest_corrupt(
                        sid.map(str::to_owned),
                        format!("bad hex: {e}"),
                    )
                })?,
            },
            other => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    sid.map(str::to_owned),
                    format!("unknown obligation '{other}'"),
                ));
            }
        };
        obligations.insert(ob);
    }

    let mut purposes = BTreeSet::new();
    let raw_p = obj
        .get("purposes")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "missing rights.purposes")
        })?;
    for item in raw_p {
        let m = item.as_object().ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "purpose must be object")
        })?;
        let p = match req_json_str(m, "kind", sid)? {
            "Any" => Purpose::Any,
            "StatisticalReportingAnalysis" => Purpose::StatisticalReportingAnalysis,
            "Calibration" => Purpose::Calibration,
            "LicensingSpotCheck" => Purpose::LicensingSpotCheck,
            "Declared" => Purpose::Declared(req_json_str(m, "id", sid)?.to_owned()),
            other => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    sid.map(str::to_owned),
                    format!("unknown purpose '{other}'"),
                ));
            }
        };
        purposes.insert(p);
    }

    let mut export = BTreeSet::new();
    let raw_e = obj
        .get("export")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "missing rights.export")
        })?;
    for item in raw_e {
        let s = item.as_str().ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "export entry must be string")
        })?;
        let ef = match s {
            "Raw" => ExportForm::Raw,
            "ReleaseView" => ExportForm::ReleaseView,
            "Aggregates" => ExportForm::Aggregates,
            "Moments" => ExportForm::Moments,
            other => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    sid.map(str::to_owned),
                    format!("unknown export form '{other}'"),
                ));
            }
        };
        export.insert(ef);
    }

    let mut retention = BTreeSet::new();
    let raw_r = obj
        .get("retention")
        .and_then(JsonValue::as_array)
        .ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "missing rights.retention")
        })?;
    for item in raw_r {
        let m = item.as_object().ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "retention must be object")
        })?;
        let rr = match req_json_str(m, "kind", sid)? {
            "Indefinite" => RetentionRule::Indefinite,
            "CurrentVintageOnly" => RetentionRule::CurrentVintageOnly,
            "UntilAgreementEnds" => RetentionRule::UntilAgreementEnds(
                Digest32::from_hex(req_json_str(m, "agreement", sid)?).map_err(|e| {
                    SnapshotRefusal::manifest_corrupt(
                        sid.map(str::to_owned),
                        format!("bad hex: {e}"),
                    )
                })?,
            ),
            "ErasableOnRequest" => RetentionRule::ErasableOnRequest,
            other => {
                return Err(SnapshotRefusal::manifest_corrupt(
                    sid.map(str::to_owned),
                    format!("unknown retention '{other}'"),
                ));
            }
        };
        retention.insert(rr);
    }

    let t_obj = obj
        .get("terms")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "missing rights.terms")
        })?;
    let terms = match req_json_str(t_obj, "kind", sid)? {
        "Confirmed" => TermsStatus::Confirmed(
            Digest32::from_hex(req_json_str(t_obj, "digest", sid)?).map_err(|e| {
                SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), format!("bad hex: {e}"))
            })?,
        ),
        "Unconfirmed" => TermsStatus::Unconfirmed,
        "Held" => TermsStatus::Held {
            since: DcInstant::from_micros(req_json_i64(t_obj, "since_us", sid)?),
        },
        other => {
            return Err(SnapshotRefusal::manifest_corrupt(
                sid.map(str::to_owned),
                format!("unknown terms status '{other}'"),
            ));
        }
    };

    let d_obj = obj
        .get("disposition")
        .and_then(JsonValue::as_object)
        .ok_or_else(|| {
            SnapshotRefusal::manifest_corrupt(sid.map(str::to_owned), "missing rights.disposition")
        })?;
    let disposition = match req_json_str(d_obj, "kind", sid)? {
        "Admitted" => SourceDisposition::Admitted,
        "Excluded" => {
            let g_obj = d_obj
                .get("ground")
                .and_then(JsonValue::as_object)
                .ok_or_else(|| {
                    SnapshotRefusal::manifest_corrupt(
                        sid.map(str::to_owned),
                        "Excluded missing ground",
                    )
                })?;
            let ground = match req_json_str(g_obj, "kind", sid)? {
                "PolicyForbidden" => ExclusionGround::PolicyForbidden {
                    reason: req_json_str(g_obj, "reason", sid)?.to_owned(),
                },
                "LicenceRequired" => ExclusionGround::LicenceRequired {
                    licensor: req_json_str(g_obj, "licensor", sid)?.to_owned(),
                },
                other => {
                    return Err(SnapshotRefusal::manifest_corrupt(
                        sid.map(str::to_owned),
                        format!("unknown exclusion ground '{other}'"),
                    ));
                }
            };
            SourceDisposition::Excluded { ground }
        }
        other => {
            return Err(SnapshotRefusal::manifest_corrupt(
                sid.map(str::to_owned),
                format!("unknown disposition '{other}'"),
            ));
        }
    };

    Ok(SourceRights {
        obligations,
        purposes,
        export,
        retention,
        terms,
        lineage,
        disposition,
    })
}

#[doc(hidden)]
pub fn encode_resolver_json(value: Option<&ResolverMetadata>, out: &mut String) {
    let Some(value) = value else {
        out.push_str("null");
        return;
    };
    out.push_str("{\"adapter\":");
    push_json_str(out, &value.adapter);
    out.push_str(",\"endpoint_url\":");
    push_json_str(out, &value.endpoint_url);
    out.push_str(",\"max_age_seconds\":");
    out.push_str(&value.max_age_seconds.to_string());
    out.push_str(",\"release_available_lo_us\":");
    out.push_str(&value.release_available_lo.as_micros().to_string());
    out.push_str(",\"terms_blake3\":");
    push_json_str(out, &value.terms_blake3.to_hex());
    out.push('}');
}

#[doc(hidden)]
pub fn decode_resolver_json(
    value: &JsonValue,
) -> Result<Option<ResolverMetadata>, SnapshotRefusal> {
    if matches!(value, JsonValue::Null) {
        return Ok(None);
    }
    let obj = value.as_object().ok_or_else(|| {
        SnapshotRefusal::manifest_corrupt(None, "resolver must be object or null")
    })?;
    Ok(Some(ResolverMetadata {
        adapter: req_json_str(obj, "adapter", None)?.to_owned(),
        endpoint_url: req_json_str(obj, "endpoint_url", None)?.to_owned(),
        release_available_lo: DcInstant::from_micros(req_json_i64(
            obj,
            "release_available_lo_us",
            None,
        )?),
        max_age_seconds: req_json_u64(obj, "max_age_seconds", None)?,
        terms_blake3: Digest32::from_hex(req_json_str(obj, "terms_blake3", None)?).map_err(
            |_| SnapshotRefusal::manifest_corrupt(None, "invalid resolver terms digest"),
        )?,
    }))
}
