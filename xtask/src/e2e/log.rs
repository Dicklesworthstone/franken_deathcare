//! Frozen v1 JSONL test-log schema, RFC 8259 JSON codec, RFC 6901 JSON Pointer,
//! timing-zeroing BLAKE3 digester, and >4 KiB CAS spilling (`fdc-program-upi.1.2`, plan §41.1).
//!
//! # Schema freeze contract
//! `E2E_LOG_SCHEMA_VERSION = 1` is frozen at M0: fields are never edited in place. Any schema
//! change must bump `schema_version` and register a new canonical schema descriptor and digest.
//!
//! # Determinism class
//! Exact, std-only (`#![forbid(unsafe_code)]`, zero external crates). Only `ts` and `duration_ms`
//! on step records are non-deterministic; `zero_timing_fields` zeroes both so re-runs with the
//! same `(world_id, seed)` are byte-identical.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::Digest32;

/// Frozen JSONL test-log schema version (never mutated in place; bump version to evolve).
pub const E2E_LOG_SCHEMA_VERSION: u32 = 1;

/// Canonical zeroed RFC 3339 UTC timestamp used when normalizing logs for determinism checks
/// and `log_digest` calculation.
pub const ZERO_TS_RFC3339: &str = "1970-01-01T00:00:00Z";

/// Maximum inline payload size in bytes before the harness spills payloads to CAS and logs only
/// the `cas:blake3:<hex>` digest reference.
pub const CAS_INLINE_THRESHOLD_BYTES: usize = 4096;

/// Prefix for content-addressed payload references recorded in `evidence_paths` and assertions.
pub const CAS_BLAKE3_PREFIX: &str = "cas:blake3:";

/// Maximum nesting depth allowed by the RFC 8259 JSON parser (prevents stack exhaustion).
const MAX_JSON_DEPTH: usize = 128;

/// Frozen canonical JSON descriptor for `schema_version = 1`.
///
/// Checked in verbatim at `xtask/tests/goldens/e2e_log_schema_v1.json`, with its BLAKE3 digest
/// pinned at `xtask/tests/goldens/e2e_log_schema_v1.digest` and [`E2E_LOG_SCHEMA_V1_DIGEST`].
pub const E2E_LOG_SCHEMA_V1_CANONICAL: &str = concat!(
    "{\n",
    "  \"cas_inline_threshold_bytes\": 4096,\n",
    "  \"cas_ref_prefix\": \"cas:blake3:\",\n",
    "  \"format\": \"FMT-E2E-LOG-1\",\n",
    "  \"log_digest_algorithm\": \"blake3\",\n",
    "  \"log_digest_scope\": \"timing_zeroed_step_records_jsonl\",\n",
    "  \"records\": {\n",
    "    \"index\": {\n",
    "      \"optional\": [],\n",
    "      \"required\": [\n",
    "        [\"schema_version\", \"u32(1)\"],\n",
    "        [\"record\", \"literal(index)\"],\n",
    "        [\"name\", \"string\"],\n",
    "        [\"test\", \"string\"],\n",
    "        [\"world_id\", \"string\"],\n",
    "        [\"seed\", \"u64\"],\n",
    "        [\"steps\", \"usize\"],\n",
    "        [\"passed\", \"usize\"],\n",
    "        [\"failed\", \"usize\"],\n",
    "        [\"log_path\", \"string\"],\n",
    "        [\"log_digest\", \"blake3_hex64\"]\n",
    "      ]\n",
    "    },\n",
    "    \"step\": {\n",
    "      \"optional\": [\n",
    "        [\"refusal_code\", \"string(FDCARE-REF-NNN)\"],\n",
    "        [\"refusal_fix\", \"string(non_empty_when_refusal_present)\"]\n",
    "      ],\n",
    "      \"required\": [\n",
    "        [\"schema_version\", \"u32(1)\"],\n",
    "        [\"record\", \"literal(step)\"],\n",
    "        [\"ts\", \"rfc3339_utc\"],\n",
    "        [\"step_index\", \"usize(monotonic_0_based)\"],\n",
    "        [\"test\", \"string\"],\n",
    "        [\"step\", \"string\"],\n",
    "        [\"command\", \"array<string>(argv_only)\"],\n",
    "        [\"world_id\", \"string(synthetic_sim)\"],\n",
    "        [\"seed\", \"u64\"],\n",
    "        [\"envelope_digest\", \"blake3_hex64\"],\n",
    "        [\"exit_code\", \"i32\"],\n",
    "        [\"duration_ms\", \"u64\"],\n",
    "        [\"evidence_paths\", \"array<string>\"],\n",
    "        [\"assertions\", \"array<{expect,observed,ok}>\"],\n",
    "        [\"result\", \"enum(pass|fail)\"]\n",
    "      ]\n",
    "    },\n",
    "    \"summary\": {\n",
    "      \"optional\": [],\n",
    "      \"required\": [\n",
    "        [\"schema_version\", \"u32(1)\"],\n",
    "        [\"record\", \"literal(summary)\"],\n",
    "        [\"test\", \"string\"],\n",
    "        [\"world_id\", \"string\"],\n",
    "        [\"seed\", \"u64\"],\n",
    "        [\"steps\", \"usize\"],\n",
    "        [\"passed\", \"usize\"],\n",
    "        [\"failed\", \"usize\"],\n",
    "        [\"failed_assertions\", \"array<{step_index,step,expect,observed}>\"],\n",
    "        [\"log_digest\", \"blake3_hex64\"],\n",
    "        [\"replay_command\", \"array<string>(argv_only)\"]\n",
    "      ]\n",
    "    }\n",
    "  },\n",
    "  \"schema_version\": 1,\n",
    "  \"timing_fields\": [\"ts\", \"duration_ms\"],\n",
    "  \"zero_ts\": \"1970-01-01T00:00:00Z\"\n",
    "}\n"
);

/// Pinned BLAKE3 hex digest of [`E2E_LOG_SCHEMA_V1_CANONICAL`].
pub const E2E_LOG_SCHEMA_V1_DIGEST: &str =
    "7b28cdabdeae3d703dae1865541cd3799d83fd7905f64122911c1a8969f67044";

/// Compute the BLAKE3 digest of the frozen v1 schema descriptor.
#[must_use]
pub fn schema_v1_digest() -> Digest32 {
    Digest32::blake3(E2E_LOG_SCHEMA_V1_CANONICAL.as_bytes())
}

/// Errors produced when parsing, validating, serializing, or storing JSONL test-log records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogError {
    JsonParse { offset: usize, message: String },
    InvalidPointer { pointer: String, message: String },
    SchemaViolation { field: String, message: String },
    Io { path: String, message: String },
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::JsonParse { offset, message } => {
                write!(f, "JSON parse error at byte {offset}: {message}")
            }
            Self::InvalidPointer { pointer, message } => {
                write!(f, "invalid JSON pointer '{pointer}': {message}")
            }
            Self::SchemaViolation { field, message } => {
                write!(f, "e2e log schema v1 violation at '{field}': {message}")
            }
            Self::Io { path, message } => {
                write!(f, "e2e log I/O error at '{path}': {message}")
            }
        }
    }
}

impl std::error::Error for LogError {}

/// Exact, std-only JSON value representation (RFC 8259).
///
/// Integers use `i128` so all `i32`/`i64`/`u64`/`usize` fields round-trip losslessly with exact
/// equality. Floating-point literals preserve their canonical lexical representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Int(i128),
    Float(String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    #[must_use]
    pub fn str(s: impl Into<String>) -> Self {
        Self::Str(s.into())
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_i128(&self) -> Option<i128> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_object(&self) -> Option<&BTreeMap<String, JsonValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    /// Render canonically as compact RFC 8259 JSON (sorted object keys).
    #[must_use]
    pub fn to_canonical_json(&self) -> String {
        format_json(self)
    }
}

/// RFC 6901 JSON Pointer (e.g. `""`, `"/ok"`, `"/nested/0/value"`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JsonPtr(String);

impl JsonPtr {
    /// Validate and construct an RFC 6901 JSON Pointer.
    pub fn new(raw: impl Into<String>) -> Result<Self, LogError> {
        let s = raw.into();
        if !s.is_empty() && !s.starts_with('/') {
            return Err(LogError::InvalidPointer {
                pointer: s,
                message: "JSON Pointer must be empty or start with '/'".to_owned(),
            });
        }
        // Validate escape sequences (`~` must be followed by `0` or `1`).
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'~' {
                if i + 1 >= bytes.len() || (bytes[i + 1] != b'0' && bytes[i + 1] != b'1') {
                    return Err(LogError::InvalidPointer {
                        pointer: s,
                        message: "invalid '~' escape; only '~0' and '~1' are legal in RFC 6901"
                            .to_owned(),
                    });
                }
                i += 2;
            } else {
                i += 1;
            }
        }
        Ok(Self(s))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Resolve this pointer against a parsed [`JsonValue`].
    #[must_use]
    pub fn resolve<'a>(&self, root: &'a JsonValue) -> Option<&'a JsonValue> {
        if self.0.is_empty() {
            return Some(root);
        }
        let mut cur = root;
        for raw_seg in self.0[1..].split('/') {
            let seg = decode_json_ptr_token(raw_seg);
            match cur {
                JsonValue::Object(map) => {
                    cur = map.get(&seg)?;
                }
                JsonValue::Array(items) => {
                    let idx = parse_rfc6901_array_index(&seg)?;
                    cur = items.get(idx)?;
                }
                _ => return None,
            }
        }
        Some(cur)
    }
}

impl fmt::Display for JsonPtr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn decode_json_ptr_token(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            match chars.next() {
                Some('1') => out.push('/'),
                Some('0') => out.push('~'),
                Some(other) => {
                    out.push('~');
                    out.push(other);
                }
                None => out.push('~'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_rfc6901_array_index(seg: &str) -> Option<usize> {
    if seg == "0" {
        return Some(0);
    }
    let bytes = seg.as_bytes();
    if bytes.is_empty() || bytes[0] == b'0' || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    seg.parse::<usize>().ok()
}

/// Step verdict recorded in `StepRecord.result`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepResult {
    Pass,
    Fail,
}

impl StepResult {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
        }
    }

    pub fn parse(s: &str) -> Result<Self, LogError> {
        match s {
            "pass" => Ok(Self::Pass),
            "fail" => Ok(Self::Fail),
            other => Err(LogError::SchemaViolation {
                field: "result".to_owned(),
                message: format!("expected 'pass' or 'fail', got '{other}'"),
            }),
        }
    }
}

/// One assertion evaluated during a step (`assertions: [{expect, observed, ok}]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssertionResult {
    pub expect: JsonValue,
    pub observed: JsonValue,
    pub ok: bool,
}

/// Reference to a failed assertion copied into the final [`SummaryRecord`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedAssertionRef {
    pub step_index: usize,
    pub step: String,
    pub expect: JsonValue,
    pub observed: JsonValue,
}

/// Per-step JSONL record (`schema_version: 1`, `record: "step"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepRecord {
    pub schema_version: u32,
    pub ts: String,
    pub step_index: usize,
    pub test: String,
    pub step: String,
    pub command: Vec<String>,
    pub world_id: String,
    pub seed: u64,
    pub envelope_digest: String,
    pub exit_code: i32,
    pub refusal_code: Option<String>,
    pub refusal_fix: Option<String>,
    pub duration_ms: u64,
    pub evidence_paths: Vec<String>,
    pub assertions: Vec<AssertionResult>,
    pub result: StepResult,
}

impl StepRecord {
    /// Return a copy of this record with non-deterministic timing fields zeroed.
    #[must_use]
    pub fn with_zeroed_timing(&self) -> Self {
        let mut copy = self.clone();
        copy.ts = ZERO_TS_RFC3339.to_owned();
        copy.duration_ms = 0;
        copy
    }

    /// Serialize this step record as one canonical single-line JSON object.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut w = JsonObjectWriter::new();
        w.field_u64("schema_version", u64::from(self.schema_version));
        w.field_str("record", "step");
        w.field_str("ts", &self.ts);
        w.field_usize("step_index", self.step_index);
        w.field_str("test", &self.test);
        w.field_str("step", &self.step);
        w.field_str_array("command", &self.command);
        w.field_str("world_id", &self.world_id);
        w.field_u64("seed", self.seed);
        w.field_str("envelope_digest", &self.envelope_digest);
        w.field_i64("exit_code", i64::from(self.exit_code));
        if let Some(code) = &self.refusal_code {
            w.field_str("refusal_code", code);
        }
        if let Some(fix) = &self.refusal_fix {
            w.field_str("refusal_fix", fix);
        }
        w.field_u64("duration_ms", self.duration_ms);
        w.field_str_array("evidence_paths", &self.evidence_paths);
        w.field_raw("assertions", &format_assertions(&self.assertions));
        w.field_str("result", self.result.as_str());
        w.finish()
    }

    /// Parse and strictly validate one `step` record from a parsed JSON object.
    pub fn from_object(obj: &BTreeMap<String, JsonValue>) -> Result<Self, LogError> {
        const ALLOWED: &[&str] = &[
            "schema_version",
            "record",
            "ts",
            "step_index",
            "test",
            "step",
            "command",
            "world_id",
            "seed",
            "envelope_digest",
            "exit_code",
            "refusal_code",
            "refusal_fix",
            "duration_ms",
            "evidence_paths",
            "assertions",
            "result",
        ];
        reject_unknown_keys(obj, ALLOWED, "step")?;

        let schema_version = require_schema_version(obj)?;
        let ts = require_string(obj, "ts")?;
        if !is_valid_rfc3339_utc(&ts) {
            return Err(LogError::SchemaViolation {
                field: "ts".to_owned(),
                message: format!("'{ts}' is not a valid RFC 3339 timestamp"),
            });
        }
        let step_index = require_usize(obj, "step_index")?;
        let test = require_non_empty_string(obj, "test")?;
        let step = require_non_empty_string(obj, "step")?;
        let command = require_string_vec(obj, "command")?;
        let world_id = require_non_empty_string(obj, "world_id")?;
        let seed = require_u64(obj, "seed")?;
        let envelope_digest = require_hex64(obj, "envelope_digest")?;
        let exit_code = require_i32(obj, "exit_code")?;
        let refusal_code = optional_string(obj, "refusal_code")?;
        let refusal_fix = optional_string(obj, "refusal_fix")?;
        let duration_ms = require_u64(obj, "duration_ms")?;
        let evidence_paths = require_string_vec(obj, "evidence_paths")?;
        let assertions = require_assertions(obj, "assertions")?;
        let result = StepResult::parse(&require_string(obj, "result")?)?;

        Ok(Self {
            schema_version,
            ts,
            step_index,
            test,
            step,
            command,
            world_id,
            seed,
            envelope_digest,
            exit_code,
            refusal_code,
            refusal_fix,
            duration_ms,
            evidence_paths,
            assertions,
            result,
        })
    }
}

/// Final summary record appended to every `target/test-logs/<name>.jsonl` (`record: "summary"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryRecord {
    pub schema_version: u32,
    pub test: String,
    pub world_id: String,
    pub seed: u64,
    pub steps: usize,
    pub passed: usize,
    pub failed: usize,
    pub failed_assertions: Vec<FailedAssertionRef>,
    pub log_digest: String,
    pub replay_command: Vec<String>,
}

impl SummaryRecord {
    /// Serialize this summary record as one canonical single-line JSON object.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut w = JsonObjectWriter::new();
        w.field_u64("schema_version", u64::from(self.schema_version));
        w.field_str("record", "summary");
        w.field_str("test", &self.test);
        w.field_str("world_id", &self.world_id);
        w.field_u64("seed", self.seed);
        w.field_usize("steps", self.steps);
        w.field_usize("passed", self.passed);
        w.field_usize("failed", self.failed);
        w.field_raw(
            "failed_assertions",
            &format_failed_assertions(&self.failed_assertions),
        );
        w.field_str("log_digest", &self.log_digest);
        w.field_str_array("replay_command", &self.replay_command);
        w.finish()
    }

    /// Parse and strictly validate one `summary` record from a parsed JSON object.
    pub fn from_object(obj: &BTreeMap<String, JsonValue>) -> Result<Self, LogError> {
        const ALLOWED: &[&str] = &[
            "schema_version",
            "record",
            "test",
            "world_id",
            "seed",
            "steps",
            "passed",
            "failed",
            "failed_assertions",
            "log_digest",
            "replay_command",
        ];
        reject_unknown_keys(obj, ALLOWED, "summary")?;

        let schema_version = require_schema_version(obj)?;
        let test = require_non_empty_string(obj, "test")?;
        let world_id = require_non_empty_string(obj, "world_id")?;
        let seed = require_u64(obj, "seed")?;
        let steps = require_usize(obj, "steps")?;
        let passed = require_usize(obj, "passed")?;
        let failed = require_usize(obj, "failed")?;
        if passed.saturating_add(failed) != steps {
            return Err(LogError::SchemaViolation {
                field: "steps".to_owned(),
                message: format!("passed ({passed}) + failed ({failed}) != steps ({steps})"),
            });
        }
        let failed_assertions = require_failed_assertions(obj, "failed_assertions")?;
        let log_digest = require_hex64(obj, "log_digest")?;
        let replay_command = require_string_vec(obj, "replay_command")?;
        if replay_command.is_empty() {
            return Err(LogError::SchemaViolation {
                field: "replay_command".to_owned(),
                message: "replay_command argv must not be empty".to_owned(),
            });
        }

        Ok(Self {
            schema_version,
            test,
            world_id,
            seed,
            steps,
            passed,
            failed,
            failed_assertions,
            log_digest,
            replay_command,
        })
    }
}

/// One row in `target/test-logs/INDEX.jsonl` written by `xtask e2e --all` (`record: "index"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexRecord {
    pub schema_version: u32,
    pub name: String,
    pub test: String,
    pub world_id: String,
    pub seed: u64,
    pub steps: usize,
    pub passed: usize,
    pub failed: usize,
    pub log_path: String,
    pub log_digest: String,
}

impl IndexRecord {
    /// Serialize this index record as one canonical single-line JSON object.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        let mut w = JsonObjectWriter::new();
        w.field_u64("schema_version", u64::from(self.schema_version));
        w.field_str("record", "index");
        w.field_str("name", &self.name);
        w.field_str("test", &self.test);
        w.field_str("world_id", &self.world_id);
        w.field_u64("seed", self.seed);
        w.field_usize("steps", self.steps);
        w.field_usize("passed", self.passed);
        w.field_usize("failed", self.failed);
        w.field_str("log_path", &self.log_path);
        w.field_str("log_digest", &self.log_digest);
        w.finish()
    }

    /// Parse and strictly validate one `index` record from a parsed JSON object.
    pub fn from_object(obj: &BTreeMap<String, JsonValue>) -> Result<Self, LogError> {
        const ALLOWED: &[&str] = &[
            "schema_version",
            "record",
            "name",
            "test",
            "world_id",
            "seed",
            "steps",
            "passed",
            "failed",
            "log_path",
            "log_digest",
        ];
        reject_unknown_keys(obj, ALLOWED, "index")?;

        let schema_version = require_schema_version(obj)?;
        let name = require_non_empty_string(obj, "name")?;
        let test = require_non_empty_string(obj, "test")?;
        let world_id = require_non_empty_string(obj, "world_id")?;
        let seed = require_u64(obj, "seed")?;
        let steps = require_usize(obj, "steps")?;
        let passed = require_usize(obj, "passed")?;
        let failed = require_usize(obj, "failed")?;
        if passed.saturating_add(failed) != steps {
            return Err(LogError::SchemaViolation {
                field: "steps".to_owned(),
                message: format!("passed ({passed}) + failed ({failed}) != steps ({steps})"),
            });
        }
        let log_path = require_non_empty_string(obj, "log_path")?;
        let log_digest = require_hex64(obj, "log_digest")?;

        Ok(Self {
            schema_version,
            name,
            test,
            world_id,
            seed,
            steps,
            passed,
            failed,
            log_path,
            log_digest,
        })
    }
}

/// Discriminated union of every record kind in the frozen v1 JSONL test-log schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogRecord {
    Step(Box<StepRecord>),
    Summary(SummaryRecord),
    Index(IndexRecord),
}

impl LogRecord {
    /// Serialize any log record as a canonical single-line JSON string.
    #[must_use]
    pub fn to_json_line(&self) -> String {
        match self {
            Self::Step(s) => s.to_json_line(),
            Self::Summary(s) => s.to_json_line(),
            Self::Index(i) => i.to_json_line(),
        }
    }

    /// Parse and strictly validate any single JSONL line into a [`LogRecord`].
    pub fn from_json_line(line: &str) -> Result<Self, LogError> {
        let trimmed = line.trim();
        let val = parse_json(trimmed)?;
        let obj = val.as_object().ok_or_else(|| LogError::SchemaViolation {
            field: "$".to_owned(),
            message: "JSONL record must be a JSON object".to_owned(),
        })?;
        let kind = require_string(obj, "record")?;
        match kind.as_str() {
            "step" => Ok(Self::Step(Box::new(StepRecord::from_object(obj)?))),
            "summary" => Ok(Self::Summary(SummaryRecord::from_object(obj)?)),
            "index" => Ok(Self::Index(IndexRecord::from_object(obj)?)),
            other => Err(LogError::SchemaViolation {
                field: "record".to_owned(),
                message: format!("unknown record kind '{other}' (expected step|summary|index)"),
            }),
        }
    }
}

/// Compute the deterministic BLAKE3 digest over the timing-zeroed step JSONL lines.
#[must_use]
pub fn compute_log_digest(steps: &[StepRecord]) -> Digest32 {
    let mut buf = String::new();
    for step in steps {
        buf.push_str(&step.with_zeroed_timing().to_json_line());
        buf.push('\n');
    }
    Digest32::blake3(buf.as_bytes())
}

/// Parse an entire JSONL test log, validate monotonic `step_index` and `summary.log_digest`,
/// and return the structured steps and final summary.
pub fn parse_test_log(jsonl: &str) -> Result<(Vec<StepRecord>, SummaryRecord), LogError> {
    let mut steps = Vec::new();
    let mut summary: Option<SummaryRecord> = None;

    for (line_no, raw_line) in jsonl.lines().enumerate() {
        if raw_line.trim().is_empty() {
            continue;
        }
        if summary.is_some() {
            return Err(LogError::SchemaViolation {
                field: format!("line {}", line_no + 1),
                message: "unexpected record after final summary record".to_owned(),
            });
        }
        match LogRecord::from_json_line(raw_line)? {
            LogRecord::Step(s) => {
                if s.step_index != steps.len() {
                    return Err(LogError::SchemaViolation {
                        field: format!("line {}.step_index", line_no + 1),
                        message: format!(
                            "non-monotonic step_index {} (expected {})",
                            s.step_index,
                            steps.len()
                        ),
                    });
                }
                steps.push(*s);
            }
            LogRecord::Summary(s) => {
                summary = Some(s);
            }
            LogRecord::Index(_) => {
                return Err(LogError::SchemaViolation {
                    field: format!("line {}", line_no + 1),
                    message: "index record is only valid inside INDEX.jsonl".to_owned(),
                });
            }
        }
    }

    let summary = summary.ok_or_else(|| LogError::SchemaViolation {
        field: "summary".to_owned(),
        message: "test log missing final summary record".to_owned(),
    })?;
    let expected_digest = compute_log_digest(&steps).to_hex();
    if summary.log_digest != expected_digest {
        return Err(LogError::SchemaViolation {
            field: "summary.log_digest".to_owned(),
            message: format!(
                "summary log_digest '{}' != computed timing-zeroed BLAKE3 '{}'",
                summary.log_digest, expected_digest
            ),
        });
    }
    Ok((steps, summary))
}

/// Zero timing fields (`ts` and `duration_ms`) across every line of a JSONL log so two
/// deterministic runs can be compared byte-for-byte.
pub fn zero_timing_fields(jsonl: &str) -> Result<String, LogError> {
    let mut out = String::new();
    for raw_line in jsonl.lines() {
        if raw_line.trim().is_empty() {
            continue;
        }
        let rec = LogRecord::from_json_line(raw_line)?;
        let normalized = match rec {
            LogRecord::Step(s) => LogRecord::Step(Box::new(s.with_zeroed_timing())),
            other => other,
        };
        out.push_str(&normalized.to_json_line());
        out.push('\n');
    }
    Ok(out)
}

/// Render a complete JSONL log file from step records and their summary record.
#[must_use]
pub fn render_test_log(steps: &[StepRecord], summary: &SummaryRecord) -> String {
    let mut out = String::new();
    for step in steps {
        out.push_str(&step.to_json_line());
        out.push('\n');
    }
    out.push_str(&summary.to_json_line());
    out.push('\n');
    out
}

fn cas_io(path: &Path, error: io::Error) -> LogError {
    LogError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}

// Only the log directory is caller-selected. Keep the shard and object underneath
// it, including when checking a saved run whose directories already exist.
fn cas_path(log_dir: &Path, hex: &str, create: bool) -> Result<PathBuf, LogError> {
    if !is_hex64(hex) {
        return Err(LogError::SchemaViolation {
            field: "cas_ref".to_owned(),
            message: "expected a 64-character lowercase hex digest".to_owned(),
        });
    }
    if create {
        fs::create_dir_all(log_dir).map_err(|e| cas_io(log_dir, e))?;
    }
    let mut path = log_dir.to_path_buf();
    for part in ["cas", "blake3", &hex[..2]] {
        path.push(part);
        if create
            && let Err(e) = fs::create_dir(&path)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(cas_io(&path, e));
        }
        let metadata = fs::symlink_metadata(&path).map_err(|e| cas_io(&path, e))?;
        if !metadata.is_dir() {
            return Err(LogError::SchemaViolation {
                field: "cas_ref".to_owned(),
                message: format!("expected a CAS directory at {}", path.display()),
            });
        }
    }
    Ok(path.join(hex))
}

/// Store a raw payload (> 4 KiB) in the harness CAS under `<log_dir>/cas/blake3/<aa>/<hex64>`.
///
/// Writes atomically via a unique sibling temp file and rename. Returns `(cas_ref, full_path)`
/// where `cas_ref` is `"cas:blake3:<hex64>"`.
pub fn store_cas_object(log_dir: &Path, bytes: &[u8]) -> Result<(String, PathBuf), LogError> {
    static NEXT_TMP: AtomicU64 = AtomicU64::new(0);
    let hex = Digest32::blake3(bytes).to_hex();
    let final_path = cas_path(log_dir, &hex, true)?;
    let reference = format!("{CAS_BLAKE3_PREFIX}{hex}");
    match fs::symlink_metadata(&final_path) {
        Ok(_) => {
            verify_cas_object(log_dir, &reference)?;
            return Ok((reference, final_path));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(cas_io(&final_path, e)),
    }

    // Equal payloads can be emitted concurrently by workers in the same process.
    let pid = std::process::id();
    let tmp_path = loop {
        let seq = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
        let tmp = final_path.with_file_name(format!(".{hex}.{pid}.{seq}.tmp"));
        match fs::File::create_new(&tmp) {
            Ok(mut file) => {
                file.write_all(bytes).map_err(|e| cas_io(&tmp, e))?;
                break tmp;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(cas_io(&tmp, e)),
        }
    };
    fs::rename(&tmp_path, &final_path).map_err(|e| cas_io(&final_path, e))?;
    Ok((reference, final_path))
}

/// Resolve and verify a `"cas:blake3:<hex64>"` reference stored under `<log_dir>/cas/blake3/`.
pub fn verify_cas_object(log_dir: &Path, cas_ref: &str) -> Result<Vec<u8>, LogError> {
    let hex = cas_ref
        .strip_prefix(CAS_BLAKE3_PREFIX)
        .ok_or_else(|| LogError::SchemaViolation {
            field: "cas_ref".to_owned(),
            message: format!("expected '{CAS_BLAKE3_PREFIX}<64hex>', got '{cas_ref}'"),
        })?;
    let path = cas_path(log_dir, hex, false)?;
    let metadata = fs::symlink_metadata(&path).map_err(|e| cas_io(&path, e))?;
    if !metadata.is_file() {
        return Err(LogError::SchemaViolation {
            field: "cas_ref".to_owned(),
            message: format!("expected a regular CAS file at {}", path.display()),
        });
    }
    let bytes = fs::read(&path).map_err(|e| cas_io(&path, e))?;
    let actual = Digest32::blake3(&bytes).to_hex();
    if actual != hex {
        return Err(LogError::SchemaViolation {
            field: "cas_ref".to_owned(),
            message: format!("CAS object digest mismatch: expected '{hex}', actual '{actual}'"),
        });
    }
    Ok(bytes)
}

/// Current UTC wall-clock timestamp formatted as RFC 3339 with millisecond precision.
#[must_use]
pub fn now_rfc3339_utc() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(dur) => format_rfc3339_utc(dur.as_secs(), dur.subsec_millis()),
        Err(_) => ZERO_TS_RFC3339.to_owned(),
    }
}

/// Format a Unix timestamp `(secs, millis)` as canonical RFC 3339 UTC (`YYYY-MM-DDTHH:MM:SS.mmmZ`
/// when `millis > 0`, or `YYYY-MM-DDTHH:MM:SSZ` when `millis == 0`).
#[must_use]
pub fn format_rfc3339_utc(unix_secs: u64, millis: u32) -> String {
    let days = (unix_secs / 86_400) as i64;
    let sec_of_day = unix_secs % 86_400;
    let hour = sec_of_day / 3600;
    let minute = (sec_of_day % 3600) / 60;
    let second = sec_of_day % 60;
    let (year, month, day) = civil_from_days(days);
    if millis == 0 {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    } else {
        let clamped = millis.min(999);
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{clamped:03}Z")
    }
}

/// Howard Hinnant's exact civil-from-days algorithm (days since 1970-01-01 -> `(year, month, day)`).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

/// Validate an RFC 3339 UTC timestamp string (`YYYY-MM-DDTHH:MM:SS(.frac)?(Z|[+-]HH:MM)`).
#[must_use]
pub fn is_valid_rfc3339_utc(ts: &str) -> bool {
    let b = ts.as_bytes();
    if !ts.is_ascii() || b.len() < 20 {
        return false;
    }
    if b[4] != b'-'
        || b[7] != b'-'
        || (b[10] != b'T' && b[10] != b't')
        || b[13] != b':'
        || b[16] != b':'
    {
        return false;
    }
    let Some(year) = parse_fixed_digits(&ts[0..4]) else {
        return false;
    };
    let Some(month) = parse_fixed_digits(&ts[5..7]) else {
        return false;
    };
    let Some(day) = parse_fixed_digits(&ts[8..10]) else {
        return false;
    };
    let Some(hour) = parse_fixed_digits(&ts[11..13]) else {
        return false;
    };
    let Some(minute) = parse_fixed_digits(&ts[14..16]) else {
        return false;
    };
    let Some(second) = parse_fixed_digits(&ts[17..19]) else {
        return false;
    };
    if !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return false;
    }

    let mut idx = 19;
    if idx < b.len() && b[idx] == b'.' {
        idx += 1;
        let frac_start = idx;
        while idx < b.len() && b[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx == frac_start {
            return false;
        }
    }
    let tz = &ts[idx..];
    if tz == "Z" || tz == "z" {
        return true;
    }
    if tz.len() == 6 {
        let tb = tz.as_bytes();
        if (tb[0] == b'+' || tb[0] == b'-')
            && tb[3] == b':'
            && let (Some(oh), Some(om)) =
                (parse_fixed_digits(&tz[1..3]), parse_fixed_digits(&tz[4..6]))
        {
            return oh <= 23 && om <= 59;
        }
    }
    false
}

fn parse_fixed_digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok()
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Check whether `s` is a 64-character lowercase hexadecimal digest string.
#[must_use]
pub fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

// ---------------------------------------------------------------------------
// Strict schema deserialization helpers
// ---------------------------------------------------------------------------

fn reject_unknown_keys(
    obj: &BTreeMap<String, JsonValue>,
    allowed: &[&str],
    record_kind: &str,
) -> Result<(), LogError> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(LogError::SchemaViolation {
                field: format!("{record_kind}.{key}"),
                message: format!(
                    "unknown field '{key}' in frozen schema v1 '{record_kind}' record"
                ),
            });
        }
    }
    Ok(())
}

fn require_schema_version(obj: &BTreeMap<String, JsonValue>) -> Result<u32, LogError> {
    let raw = require_u64(obj, "schema_version")?;
    if raw != u64::from(E2E_LOG_SCHEMA_VERSION) {
        return Err(LogError::SchemaViolation {
            field: "schema_version".to_owned(),
            message: format!(
                "unsupported schema_version {raw} (expected {E2E_LOG_SCHEMA_VERSION})"
            ),
        });
    }
    Ok(E2E_LOG_SCHEMA_VERSION)
}

fn require_string(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<String, LogError> {
    match obj.get(field) {
        Some(JsonValue::Str(s)) => Ok(s.clone()),
        Some(_) => Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "expected string".to_owned(),
        }),
        None => Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "missing required field".to_owned(),
        }),
    }
}

fn require_non_empty_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<String, LogError> {
    let s = require_string(obj, field)?;
    if s.trim().is_empty() {
        return Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "required string must not be empty".to_owned(),
        });
    }
    Ok(s)
}

fn optional_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Option<String>, LogError> {
    match obj.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "expected string or null".to_owned(),
        }),
    }
}

fn require_hex64(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<String, LogError> {
    let s = require_string(obj, field)?;
    if !is_hex64(&s) {
        return Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: format!("expected 64-char lowercase BLAKE3 hex digest, got '{s}'"),
        });
    }
    Ok(s)
}

fn require_u64(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<u64, LogError> {
    match obj.get(field) {
        Some(JsonValue::Int(n)) => u64::try_from(*n).map_err(|_| LogError::SchemaViolation {
            field: field.to_owned(),
            message: format!("integer {n} out of u64 range"),
        }),
        Some(_) => Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "expected unsigned integer".to_owned(),
        }),
        None => Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "missing required field".to_owned(),
        }),
    }
}

fn require_usize(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<usize, LogError> {
    let v = require_u64(obj, field)?;
    usize::try_from(v).map_err(|_| LogError::SchemaViolation {
        field: field.to_owned(),
        message: format!("integer {v} out of usize range"),
    })
}

fn require_i32(obj: &BTreeMap<String, JsonValue>, field: &str) -> Result<i32, LogError> {
    match obj.get(field) {
        Some(JsonValue::Int(n)) => i32::try_from(*n).map_err(|_| LogError::SchemaViolation {
            field: field.to_owned(),
            message: format!("integer {n} out of i32 range"),
        }),
        Some(_) => Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "expected signed 32-bit integer".to_owned(),
        }),
        None => Err(LogError::SchemaViolation {
            field: field.to_owned(),
            message: "missing required field".to_owned(),
        }),
    }
}

fn require_string_vec(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Vec<String>, LogError> {
    let items = obj
        .get(field)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| LogError::SchemaViolation {
            field: field.to_owned(),
            message: "expected array of strings".to_owned(),
        })?;
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let s = item.as_str().ok_or_else(|| LogError::SchemaViolation {
            field: format!("{field}[{idx}]"),
            message: "expected string element".to_owned(),
        })?;
        out.push(s.to_owned());
    }
    Ok(out)
}

fn require_assertions(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Vec<AssertionResult>, LogError> {
    let items = obj
        .get(field)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| LogError::SchemaViolation {
            field: field.to_owned(),
            message: "expected array of assertion objects".to_owned(),
        })?;
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let map = item.as_object().ok_or_else(|| LogError::SchemaViolation {
            field: format!("{field}[{idx}]"),
            message: "expected JSON object".to_owned(),
        })?;
        reject_unknown_keys(map, &["expect", "observed", "ok"], "assertion")?;
        let expect = map
            .get("expect")
            .ok_or_else(|| LogError::SchemaViolation {
                field: format!("{field}[{idx}].expect"),
                message: "missing required field".to_owned(),
            })?
            .clone();
        let observed = map
            .get("observed")
            .ok_or_else(|| LogError::SchemaViolation {
                field: format!("{field}[{idx}].observed"),
                message: "missing required field".to_owned(),
            })?
            .clone();
        let ok = map.get("ok").and_then(JsonValue::as_bool).ok_or_else(|| {
            LogError::SchemaViolation {
                field: format!("{field}[{idx}].ok"),
                message: "expected boolean".to_owned(),
            }
        })?;
        out.push(AssertionResult {
            expect,
            observed,
            ok,
        });
    }
    Ok(out)
}

fn require_failed_assertions(
    obj: &BTreeMap<String, JsonValue>,
    field: &str,
) -> Result<Vec<FailedAssertionRef>, LogError> {
    let items = obj
        .get(field)
        .and_then(JsonValue::as_array)
        .ok_or_else(|| LogError::SchemaViolation {
            field: field.to_owned(),
            message: "expected array of failed assertion objects".to_owned(),
        })?;
    let mut out = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        let map = item.as_object().ok_or_else(|| LogError::SchemaViolation {
            field: format!("{field}[{idx}]"),
            message: "expected JSON object".to_owned(),
        })?;
        reject_unknown_keys(
            map,
            &["step_index", "step", "expect", "observed"],
            "failed_assertion",
        )?;
        let step_index = require_usize(map, "step_index")?;
        let step = require_non_empty_string(map, "step")?;
        let expect = map
            .get("expect")
            .ok_or_else(|| LogError::SchemaViolation {
                field: format!("{field}[{idx}].expect"),
                message: "missing required field".to_owned(),
            })?
            .clone();
        let observed = map
            .get("observed")
            .ok_or_else(|| LogError::SchemaViolation {
                field: format!("{field}[{idx}].observed"),
                message: "missing required field".to_owned(),
            })?
            .clone();
        out.push(FailedAssertionRef {
            step_index,
            step,
            expect,
            observed,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Deterministic JSON serializer
// ---------------------------------------------------------------------------

struct JsonObjectWriter {
    buf: String,
    first: bool,
}

impl JsonObjectWriter {
    fn new() -> Self {
        Self {
            buf: String::from("{"),
            first: true,
        }
    }

    fn key(&mut self, name: &str) {
        if !self.first {
            self.buf.push(',');
        }
        self.first = false;
        write_json_string(name, &mut self.buf);
        self.buf.push(':');
    }

    fn field_str(&mut self, name: &str, val: &str) {
        self.key(name);
        write_json_string(val, &mut self.buf);
    }

    fn field_u64(&mut self, name: &str, val: u64) {
        self.key(name);
        self.buf.push_str(&val.to_string());
    }

    fn field_usize(&mut self, name: &str, val: usize) {
        self.key(name);
        self.buf.push_str(&val.to_string());
    }

    fn field_i64(&mut self, name: &str, val: i64) {
        self.key(name);
        self.buf.push_str(&val.to_string());
    }

    fn field_str_array(&mut self, name: &str, items: &[String]) {
        self.key(name);
        self.buf.push('[');
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.buf.push(',');
            }
            write_json_string(item, &mut self.buf);
        }
        self.buf.push(']');
    }

    fn field_raw(&mut self, name: &str, raw_json: &str) {
        self.key(name);
        self.buf.push_str(raw_json);
    }

    fn finish(mut self) -> String {
        self.buf.push('}');
        self.buf
    }
}

fn format_assertions(items: &[AssertionResult]) -> String {
    let mut buf = String::from("[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            buf.push(',');
        }
        buf.push_str("{\"expect\":");
        write_json_value(&item.expect, &mut buf);
        buf.push_str(",\"observed\":");
        write_json_value(&item.observed, &mut buf);
        buf.push_str(",\"ok\":");
        buf.push_str(if item.ok { "true" } else { "false" });
        buf.push('}');
    }
    buf.push(']');
    buf
}

fn format_failed_assertions(items: &[FailedAssertionRef]) -> String {
    let mut buf = String::from("[");
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            buf.push(',');
        }
        buf.push_str("{\"step_index\":");
        buf.push_str(&item.step_index.to_string());
        buf.push_str(",\"step\":");
        write_json_string(&item.step, &mut buf);
        buf.push_str(",\"expect\":");
        write_json_value(&item.expect, &mut buf);
        buf.push_str(",\"observed\":");
        write_json_value(&item.observed, &mut buf);
        buf.push('}');
    }
    buf.push(']');
    buf
}

/// Format any [`JsonValue`] as compact canonical RFC 8259 JSON.
#[must_use]
pub fn format_json(value: &JsonValue) -> String {
    let mut buf = String::new();
    write_json_value(value, &mut buf);
    buf
}

fn write_json_value(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(true) => out.push_str("true"),
        JsonValue::Bool(false) => out.push_str("false"),
        JsonValue::Int(n) => out.push_str(&n.to_string()),
        JsonValue::Float(raw) => out.push_str(raw),
        JsonValue::Str(s) => write_json_string(s, out),
        JsonValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json_value(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_json_string(k, out);
                out.push(':');
                write_json_value(v, out);
            }
            out.push('}');
        }
    }
}

fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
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
    out.push('"');
}

// ---------------------------------------------------------------------------
// Strict RFC 8259 JSON parser (std-only)
// ---------------------------------------------------------------------------

/// Parse a single RFC 8259 JSON value from `input`.
pub fn parse_json(input: &str) -> Result<JsonValue, LogError> {
    let mut parser = JsonParser {
        src: input,
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let val = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(LogError::JsonParse {
            offset: parser.pos,
            message: "unexpected trailing bytes after JSON value".to_owned(),
        });
    }
    Ok(val)
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, LogError> {
        if depth > MAX_JSON_DEPTH {
            return Err(LogError::JsonParse {
                offset: self.pos,
                message: "JSON nesting depth exceeded maximum".to_owned(),
            });
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal("null", JsonValue::Null),
            Some(b't') => self.parse_literal("true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal("false", JsonValue::Bool(false)),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(other) => Err(LogError::JsonParse {
                offset: self.pos,
                message: format!("unexpected byte 0x{other:02x}"),
            }),
            None => Err(LogError::JsonParse {
                offset: self.pos,
                message: "unexpected end of JSON input".to_owned(),
            }),
        }
    }

    fn parse_literal(&mut self, lit: &str, value: JsonValue) -> Result<JsonValue, LogError> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(value)
        } else {
            Err(LogError::JsonParse {
                offset: self.pos,
                message: format!("expected '{lit}'"),
            })
        }
    }

    fn parse_string(&mut self) -> Result<String, LogError> {
        let start = self.pos;
        if self.peek() != Some(b'"') {
            return Err(LogError::JsonParse {
                offset: start,
                message: "expected '\"'".to_owned(),
            });
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self.peek().ok_or(LogError::JsonParse {
                        offset: self.pos,
                        message: "unterminated escape sequence".to_owned(),
                    })?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                // High surrogate: require low surrogate pair.
                                if !self.bytes[self.pos..].starts_with(b"\\u") {
                                    return Err(LogError::JsonParse {
                                        offset: self.pos,
                                        message: "unpaired high UTF-16 surrogate".to_owned(),
                                    });
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(LogError::JsonParse {
                                        offset: self.pos,
                                        message: "invalid low UTF-16 surrogate".to_owned(),
                                    });
                                }
                                let combined = 0x10000
                                    + ((u32::from(code) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                let ch = char::from_u32(combined).ok_or(LogError::JsonParse {
                                    offset: self.pos,
                                    message: "invalid Unicode scalar".to_owned(),
                                })?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(LogError::JsonParse {
                                    offset: self.pos,
                                    message: "unexpected low UTF-16 surrogate".to_owned(),
                                });
                            } else {
                                let ch =
                                    char::from_u32(u32::from(code)).ok_or(LogError::JsonParse {
                                        offset: self.pos,
                                        message: "invalid Unicode scalar".to_owned(),
                                    })?;
                                out.push(ch);
                            }
                        }
                        other => {
                            return Err(LogError::JsonParse {
                                offset: self.pos - 1,
                                message: format!("invalid escape '\\{}'", other as char),
                            });
                        }
                    }
                }
                0x00..=0x1F => {
                    return Err(LogError::JsonParse {
                        offset: self.pos,
                        message: "unescaped control character in JSON string".to_owned(),
                    });
                }
                _ => {
                    let rest = &self.src[self.pos..];
                    let ch = rest.chars().next().ok_or(LogError::JsonParse {
                        offset: self.pos,
                        message: "invalid UTF-8 in JSON string".to_owned(),
                    })?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(LogError::JsonParse {
            offset: start,
            message: "unterminated JSON string".to_owned(),
        })
    }

    fn parse_hex4(&mut self) -> Result<u16, LogError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(LogError::JsonParse {
                offset: self.pos,
                message: "truncated \\uXXXX escape".to_owned(),
            });
        }
        let slice = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4]).map_err(|_| {
            LogError::JsonParse {
                offset: self.pos,
                message: "non-ASCII bytes inside \\uXXXX escape".to_owned(),
            }
        })?;
        let val = u16::from_str_radix(slice, 16).map_err(|_| LogError::JsonParse {
            offset: self.pos,
            message: format!("invalid hex escape '\\u{slice}'"),
        })?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<JsonValue, LogError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(LogError::JsonParse {
                    offset: self.pos,
                    message: "expected digit in JSON number".to_owned(),
                });
            }
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(LogError::JsonParse {
                    offset: self.pos,
                    message: "expected digit after decimal point".to_owned(),
                });
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(LogError::JsonParse {
                    offset: self.pos,
                    message: "expected digit in exponent".to_owned(),
                });
            }
        }
        let slice = &self.src[start..self.pos];
        if is_float {
            Ok(JsonValue::Float(slice.to_owned()))
        } else {
            let n = slice.parse::<i128>().map_err(|_| LogError::JsonParse {
                offset: start,
                message: format!("integer literal '{slice}' out of i128 range"),
            })?;
            Ok(JsonValue::Int(n))
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, LogError> {
        self.pos += 1; // '['
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => {
                    return Err(LogError::JsonParse {
                        offset: self.pos,
                        message: "expected ',' or ']' in JSON array".to_owned(),
                    });
                }
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, LogError> {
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
                return Err(LogError::JsonParse {
                    offset: self.pos,
                    message: "expected ':' after JSON object key".to_owned(),
                });
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => {
                    return Err(LogError::JsonParse {
                        offset: self.pos,
                        message: "expected ',' or '}' in JSON object".to_owned(),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod non_ascii_tests {
    use super::{is_valid_rfc3339_utc, parse_json};

    #[test]
    fn non_ascii_rfc3339_and_json_escape_do_not_panic() {
        assert!(!is_valid_rfc3339_utc("202§-01-01T00:00:00Z"));
        assert!(!is_valid_rfc3339_utc("§§-01-01T00:00:00Z"));
        assert!(!is_valid_rfc3339_utc("2026-01-01T00:00:00+0§:00"));
        assert!(parse_json("\"\\u1§§\"").is_err());
        assert!(parse_json("\"\\u§§\"").is_err());
        assert!(parse_json("§true").is_err());
    }
}
