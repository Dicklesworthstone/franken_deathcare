//! Std-only TOML subset parser, canonical serializer, BLAKE3 registry digester, and H.1 typed
//! registry loaders for FrankenDeathcare (`fdcare-core::registry`, layer S0; plan App. H.1).
//!
//! Zero external dependencies, `#![forbid(unsafe_code)]`, and compatible with both
//! `nightly-2026-08-31` (FD-RUST-00) and stable `1.100`.
//!
//! Populated by BD-007.

#![forbid(unsafe_code)]

pub mod source_watch;

use std::collections::BTreeMap;
use std::fmt;

use crate::ids::Digest32;

/// Domain separation prefix hashed before canonical registry bytes (App. H.1).
pub const REGISTRY_DIGEST_DOMAIN: &[u8] = b"fdcare:registry:v1\0";

/// Parsed TOML value for S0 std-only registry loading.
///
/// Integers parse as `i128` to support exact minor-unit money (`INV-MONEY-1`); floating-point
/// literals are preserved explicitly as [`TomlValue::Float`] so registry lints can reject float
/// money deterministically without silent conversion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TomlValue {
    Str(String),
    Int(i128),
    Float(String),
    Bool(bool),
    Array(Vec<TomlValue>),
    Table(BTreeMap<String, TomlValue>),
}

impl TomlValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_i128(&self) -> Option<i128> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_u16(&self) -> Option<u16> {
        self.as_i128().and_then(|n| u16::try_from(n).ok())
    }

    pub fn as_u8(&self) -> Option<u8> {
        self.as_i128().and_then(|n| u8::try_from(n).ok())
    }

    pub fn as_usize(&self) -> Option<usize> {
        self.as_i128().and_then(|n| usize::try_from(n).ok())
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[TomlValue]> {
        match self {
            Self::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    pub fn as_table(&self) -> Option<&BTreeMap<String, TomlValue>> {
        match self {
            Self::Table(map) => Some(map),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&TomlValue> {
        self.as_table().and_then(|t| t.get(key))
    }

    pub fn get_path(&self, path: &[&str]) -> Option<&TomlValue> {
        let mut cur = self;
        for seg in path {
            cur = cur.get(seg)?;
        }
        Some(cur)
    }
}

/// Parsed TOML document with lexicographically ordered root keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TomlDocument {
    pub root: BTreeMap<String, TomlValue>,
}

impl TomlDocument {
    pub fn get(&self, key: &str) -> Option<&TomlValue> {
        self.root.get(key)
    }

    pub fn get_path(&self, path: &[&str]) -> Option<&TomlValue> {
        let (first, rest) = path.split_first()?;
        let mut cur = self.root.get(*first)?;
        for seg in rest {
            cur = cur.get(seg)?;
        }
        Some(cur)
    }

    /// Return a clone of this document with `[meta] digest` stripped, suitable for canonical
    /// serialization and BLAKE3 digesting.
    pub fn without_meta_digest(&self) -> Self {
        let mut root = self.root.clone();
        if let Some(TomlValue::Table(meta)) = root.get_mut("meta") {
            meta.remove("digest");
        }
        Self { root }
    }
}

/// Typed error returned by S0 registry parsing and loading routines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    Parse {
        line: usize,
        message: String,
    },
    MissingField {
        context: String,
        field: String,
    },
    InvalidValue {
        context: String,
        field: String,
        detail: String,
    },
    FloatMoney {
        context: String,
        raw: String,
    },
    ForbiddenField {
        context: String,
        field: String,
        reason: String,
    },
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { line, message } => {
                write!(f, "registry TOML parse error at line {line}: {message}")
            }
            Self::MissingField { context, field } => {
                write!(f, "{context}: missing required field '{field}'")
            }
            Self::InvalidValue {
                context,
                field,
                detail,
            } => {
                write!(f, "{context}: invalid value for '{field}': {detail}")
            }
            Self::FloatMoney { context, raw } => {
                write!(
                    f,
                    "{context}: float money literal '{raw}' forbidden (INV-MONEY-1: use integer minor units)"
                )
            }
            Self::ForbiddenField {
                context,
                field,
                reason,
            } => {
                write!(f, "{context}: forbidden field '{field}': {reason}")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// App. H.1 `[meta] edit` mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EditMode {
    Curated,
    Generated,
}

impl EditMode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "curated" => Some(Self::Curated),
            "generated" => Some(Self::Generated),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Curated => "curated",
            Self::Generated => "generated",
        }
    }
}

/// App. H.1 row lifecycle status (`active`, `tombstoned`, or `proposed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RowStatus {
    Active,
    Tombstoned,
    Proposed,
}

impl RowStatus {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "active" => Some(Self::Active),
            "tombstoned" => Some(Self::Tombstoned),
            "proposed" => Some(Self::Proposed),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Tombstoned => "tombstoned",
            Self::Proposed => "proposed",
        }
    }
}

/// Program milestone (`M0`..=`M4`, totally ordered for inert-row gating).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Milestone {
    M0 = 0,
    M1 = 1,
    M2 = 2,
    M3 = 3,
    M4 = 4,
}

impl Milestone {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "M0" => Some(Self::M0),
            "M1" => Some(Self::M1),
            "M2" => Some(Self::M2),
            "M3" => Some(Self::M3),
            "M4" => Some(Self::M4),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M0 => "M0",
            Self::M1 => "M1",
            Self::M2 => "M2",
            Self::M3 => "M3",
            Self::M4 => "M4",
        }
    }
}

/// Currency code admitted by H.1 registry money literals (`USD` or `CAD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CurrencyCode {
    Usd,
    Cad,
}

impl CurrencyCode {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "USD" => Some(Self::Usd),
            "CAD" => Some(Self::Cad),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Cad => "CAD",
        }
    }
}

/// H.1 exact minor-unit money literal `{ minor = i128, currency = "USD" | "CAD" }` (`INV-MONEY-1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoneyLiteral {
    pub minor: i128,
    pub currency: CurrencyCode,
}

impl MoneyLiteral {
    /// Parse a money literal table, strictly rejecting floating-point `minor` values.
    pub fn from_toml(val: &TomlValue, context: &str) -> Result<Self, RegistryError> {
        let table = val.as_table().ok_or_else(|| RegistryError::InvalidValue {
            context: context.to_owned(),
            field: "money".to_owned(),
            detail: "expected inline table { minor = i128, currency = \"USD\"|\"CAD\" }".to_owned(),
        })?;
        let minor_val = table
            .get("minor")
            .ok_or_else(|| RegistryError::MissingField {
                context: context.to_owned(),
                field: "minor".to_owned(),
            })?;
        let minor = match minor_val {
            TomlValue::Int(n) => *n,
            TomlValue::Float(raw) => {
                return Err(RegistryError::FloatMoney {
                    context: context.to_owned(),
                    raw: raw.clone(),
                });
            }
            _ => {
                return Err(RegistryError::InvalidValue {
                    context: context.to_owned(),
                    field: "minor".to_owned(),
                    detail: "minor must be an integer (i128)".to_owned(),
                });
            }
        };
        let cur_raw = table
            .get("currency")
            .and_then(TomlValue::as_str)
            .ok_or_else(|| RegistryError::MissingField {
                context: context.to_owned(),
                field: "currency".to_owned(),
            })?;
        let currency = CurrencyCode::parse(cur_raw).ok_or_else(|| RegistryError::InvalidValue {
            context: context.to_owned(),
            field: "currency".to_owned(),
            detail: format!("unsupported currency '{cur_raw}'; expected USD or CAD"),
        })?;
        Ok(Self { minor, currency })
    }
}

/// Parsed `[meta]` header common to every App. H.1 registry TOML file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryMeta {
    pub schema: String,
    pub owner: String,
    pub edit: EditMode,
    pub digest: Option<Digest32>,
    pub digest_raw: Option<String>,
    pub milestone: Option<Milestone>,
    pub active_milestone: Option<Milestone>,
    pub format: Option<String>,
}

/// Check whether `schema` conforms to H.1 `"fdcare.<role>/<n>"`.
pub fn is_valid_schema_id(schema: &str) -> bool {
    let Some(rest) = schema.strip_prefix("fdcare.") else {
        return false;
    };
    let Some((role, ver)) = rest.split_once('/') else {
        return false;
    };
    if role.is_empty() || ver.is_empty() {
        return false;
    }
    let role_ok = role
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    let ver_ok = ver.bytes().all(|b| b.is_ascii_digit()) && ver != "0";
    role_ok && ver_ok
}

/// Parse `[meta]` from a [`TomlDocument`].
pub fn load_meta(doc: &TomlDocument) -> Result<RegistryMeta, RegistryError> {
    let meta = doc
        .get("meta")
        .and_then(TomlValue::as_table)
        .ok_or_else(|| RegistryError::MissingField {
            context: "registry".to_owned(),
            field: "[meta]".to_owned(),
        })?;

    let schema = req_str(meta, "meta", "schema")?;
    if !is_valid_schema_id(&schema) {
        return Err(RegistryError::InvalidValue {
            context: "[meta]".to_owned(),
            field: "schema".to_owned(),
            detail: format!("'{schema}' must match \"fdcare.<role>/<n>\""),
        });
    }

    let owner = req_str(meta, "meta", "owner")?;
    let edit_raw = req_str(meta, "meta", "edit")?;
    let edit = EditMode::parse(&edit_raw).ok_or_else(|| RegistryError::InvalidValue {
        context: "[meta]".to_owned(),
        field: "edit".to_owned(),
        detail: format!("'{edit_raw}' must be 'curated' or 'generated'"),
    })?;

    let digest_raw = meta
        .get("digest")
        .and_then(TomlValue::as_str)
        .map(str::to_owned);
    let digest = match &digest_raw {
        Some(hex) => Some(
            Digest32::from_hex(hex).map_err(|e| RegistryError::InvalidValue {
                context: "[meta]".to_owned(),
                field: "digest".to_owned(),
                detail: format!("invalid BLAKE3 hex digest '{hex}': {e}"),
            })?,
        ),
        None => None,
    };

    let milestone = match meta.get("milestone").and_then(TomlValue::as_str) {
        Some(raw) => Some(
            Milestone::parse(raw).ok_or_else(|| RegistryError::InvalidValue {
                context: "[meta]".to_owned(),
                field: "milestone".to_owned(),
                detail: format!("unknown milestone '{raw}'"),
            })?,
        ),
        None => None,
    };

    let active_milestone = match meta.get("active_milestone").and_then(TomlValue::as_str) {
        Some(raw) => Some(
            Milestone::parse(raw).ok_or_else(|| RegistryError::InvalidValue {
                context: "[meta]".to_owned(),
                field: "active_milestone".to_owned(),
                detail: format!("unknown milestone '{raw}'"),
            })?,
        ),
        None => None,
    };

    let format = meta
        .get("format")
        .and_then(TomlValue::as_str)
        .map(str::to_owned);

    Ok(RegistryMeta {
        schema,
        owner,
        edit,
        digest,
        digest_raw,
        milestone,
        active_milestone,
        format,
    })
}

/// Returns `true` iff a row compiles into the active runtime view at `active_milestone`:
/// `Proposed` rows compile to nothing, `Tombstoned` rows are inactive, and rows with
/// `row_milestone > active_milestone` are inert (App. H.1, GATE-SCOPE-01).
pub const fn row_is_compiled(
    status: RowStatus,
    row_milestone: Milestone,
    active_milestone: Milestone,
) -> bool {
    matches!(status, RowStatus::Active) && (row_milestone as u8) <= (active_milestone as u8)
}

/// Row of `registries/refusal_families.toml` (App. H.3, I.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalFamilyRow {
    pub id: String,
    pub exit: u8,
    pub codes: Vec<u16>,
    pub spares: Vec<u16>,
    pub recovery: String,
    pub declared_by: String,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Row of `registries/refusals.toml` (App. H.3, I.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalRow {
    pub id: String,
    pub code: u16,
    pub name: String,
    pub family: String,
    pub owner: String,
    pub fix_cmd: Option<String>,
    pub fix_hint: String,
    pub recovery: String,
    pub status: RowStatus,
    pub superseded_by: Option<u16>,
    pub milestone: Milestone,
}

/// Row of `registries/no_claim_words.toml` (App. H.3, §11.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoClaimWordRow {
    pub id: String,
    pub phrase: String,
    pub permitted: Vec<String>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Seed row of `registries/verbs.toml` (App. H.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbSeedRow {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub refusals: Vec<u16>,
    pub exits: Vec<u8>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Row of `registries/kernels.toml` (App. H.15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelRow {
    pub id: String,
    pub class: String,
    pub target: String,
    pub closure: Vec<String>,
    pub simd: String,
    pub reduction: String,
    pub isas: Vec<String>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// `[[lift]]` row of `registries/lifts.toml` (App. H.16, FMT-LIFT-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftRow {
    pub id: String,
    pub origin: String,
    pub rev: String,
    pub paths: Vec<String>,
    pub lines: usize,
    pub target: String,
    pub golden: String,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// `[[analogue]]` row of `registries/lifts.toml` (App. H.16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalogueRow {
    pub id: String,
    pub origin: String,
    pub target: String,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Row of `registries/upstream_asks.toml` (FMT-ASK-1, §33.11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamAskRow {
    pub id: String,
    pub repo: String,
    pub what: String,
    pub priority: String,
    pub fallback: String,
    pub needed: String,
    /// `<repo-relative file>:<line>` of the local path that stands in for the request.
    pub citation: Option<String>,
    pub consumed_by_bead: Option<String>,
    pub anchors: Vec<String>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Row of `registries/sources.toml` (App. H.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRow {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub tier: String,
    pub disposition: String,
    pub exclusion_ground: Option<String>,
    pub exclusion_basis: Option<String>,
    pub access: String,
    pub verification: String,
    pub status: RowStatus,
    pub milestone: Milestone,
    pub anchors: Vec<String>,
}

/// Generated row of `registries/excluded_sources.toml` (App. H.7, App. F.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExcludedSourceRow {
    pub id: String,
    pub source_id: String,
    pub name: String,
    pub ground: String,
    pub basis: String,
    pub status: RowStatus,
    pub milestone: Milestone,
    pub anchors: Vec<String>,
}

/// Row of `registries/distribution_targets.toml` (App. H.8; must stay empty through M4 per ODR-07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistributionTargetRow {
    pub id: String,
    pub name: String,
    pub status: RowStatus,
    pub milestone: Milestone,
}

// ---------------------------------------------------------------------------
// App. H.9 `lane_sink_matrix.toml` types & loader (BD-035; GATE-DATA-01 Arm A)
// ---------------------------------------------------------------------------

/// Exact number of cells in `registries/lane_sink_matrix.toml` (`7 × 8 × 2 × 2 = 224`; App. H.9).
pub const LANE_SINK_CELL_COUNT: usize = 7 * 8 * 2 * 2;

/// Arm A data/sensitivity class axis (`registries/lane_sink_matrix.toml`, App. H.9, §32.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaneClass {
    LCore,
    LOdbl,
    LSup,
    LInt,
    LBan,
    Pii,
    RiderBound,
}

impl LaneClass {
    pub const ALL: [Self; 7] = [
        Self::LCore,
        Self::LOdbl,
        Self::LSup,
        Self::LInt,
        Self::LBan,
        Self::Pii,
        Self::RiderBound,
    ];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "L-CORE" => Some(Self::LCore),
            "L-ODBL" => Some(Self::LOdbl),
            "L-SUP" => Some(Self::LSup),
            "L-INT" => Some(Self::LInt),
            "L-BAN" => Some(Self::LBan),
            "PII" => Some(Self::Pii),
            "RiderBound" => Some(Self::RiderBound),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LCore => "L-CORE",
            Self::LOdbl => "L-ODBL",
            Self::LSup => "L-SUP",
            Self::LInt => "L-INT",
            Self::LBan => "L-BAN",
            Self::Pii => "PII",
            Self::RiderBound => "RiderBound",
        }
    }

    /// Map a derived [`crate::rights::LicenceLane`] into its Arm A [`LaneClass`].
    #[must_use]
    pub const fn from_licence_lane(lane: crate::rights::LicenceLane) -> Self {
        match lane {
            crate::rights::LicenceLane::CoreT0T1 => Self::LCore,
            crate::rights::LicenceLane::OdblT1Sa => Self::LOdbl,
            crate::rights::LicenceLane::WonderSuppressed => Self::LSup,
            crate::rights::LicenceLane::InternalT2 => Self::LInt,
        }
    }

    /// Returns `true` for classes that are unconditionally forbidden on every sink at M0.
    #[must_use]
    pub const fn is_unconditionally_forbidden(self) -> bool {
        matches!(self, Self::LBan | Self::Pii | Self::RiderBound)
    }
}

impl fmt::Display for LaneClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Sink axis (`registries/lane_sink_matrix.toml`, App. H.9, §32.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SinkKind {
    Fixture,
    FaOutbox,
    McpPayload,
    Log,
    ErrorText,
    AgentContext,
    PublicRelease,
    UpstreamPatch,
}

impl SinkKind {
    pub const ALL: [Self; 8] = [
        Self::Fixture,
        Self::FaOutbox,
        Self::McpPayload,
        Self::Log,
        Self::ErrorText,
        Self::AgentContext,
        Self::PublicRelease,
        Self::UpstreamPatch,
    ];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "fixture" => Some(Self::Fixture),
            "fa_outbox" => Some(Self::FaOutbox),
            "mcp_payload" => Some(Self::McpPayload),
            "log" => Some(Self::Log),
            "error_text" => Some(Self::ErrorText),
            "agent_context" => Some(Self::AgentContext),
            "public_release" => Some(Self::PublicRelease),
            "upstream_patch" => Some(Self::UpstreamPatch),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fixture => "fixture",
            Self::FaOutbox => "fa_outbox",
            Self::McpPayload => "mcp_payload",
            Self::Log => "log",
            Self::ErrorText => "error_text",
            Self::AgentContext => "agent_context",
            Self::PublicRelease => "public_release",
            Self::UpstreamPatch => "upstream_patch",
        }
    }

    /// Returns `true` for external distribution sinks closed through M4 by ODR-07.
    #[must_use]
    pub const fn is_external_distribution(self) -> bool {
        matches!(self, Self::PublicRelease | Self::UpstreamPatch)
    }
}

impl fmt::Display for SinkKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Encoding axis (`raw` vs `derived`, App. H.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataEncoding {
    Raw,
    Derived,
}

impl DataEncoding {
    pub const ALL: [Self; 2] = [Self::Raw, Self::Derived];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "raw" => Some(Self::Raw),
            "derived" => Some(Self::Derived),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Derived => "derived",
        }
    }
}

impl fmt::Display for DataEncoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Flow path axis (`ingest` vs `read`, App. H.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataPath {
    Ingest,
    Read,
}

impl DataPath {
    pub const ALL: [Self; 2] = [Self::Ingest, Self::Read];

    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "ingest" => Some(Self::Ingest),
            "read" => Some(Self::Read),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ingest => "ingest",
            Self::Read => "read",
        }
    }
}

impl fmt::Display for DataPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Explicit per-cell firewall verdict (no default verdict; App. H.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CellVerdict {
    Allowed,
    Forbidden,
}

impl CellVerdict {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "allowed" => Some(Self::Allowed),
            "forbidden" => Some(Self::Forbidden),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::Forbidden => "forbidden",
        }
    }
}

impl fmt::Display for CellVerdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Composite 4-axis key identifying exactly one cell of `registries/lane_sink_matrix.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LaneSinkKey {
    pub class: LaneClass,
    pub sink: SinkKind,
    pub encoding: DataEncoding,
    pub path: DataPath,
}

impl LaneSinkKey {
    #[must_use]
    pub const fn new(
        class: LaneClass,
        sink: SinkKind,
        encoding: DataEncoding,
        path: DataPath,
    ) -> Self {
        Self {
            class,
            sink,
            encoding,
            path,
        }
    }

    /// Canonical row id for this 4-axis cell.
    #[must_use]
    pub fn canonical_cell_id(self) -> String {
        format!(
            "cell-{}-{}-{}-{}",
            self.class.as_str(),
            self.sink.as_str(),
            self.encoding.as_str(),
            self.path.as_str()
        )
    }

    /// Enumerate all `7 × 8 × 2 × 2 = 224` required keys in canonical order.
    #[must_use]
    pub fn all_keys() -> Vec<Self> {
        let mut keys = Vec::with_capacity(LANE_SINK_CELL_COUNT);
        for class in LaneClass::ALL {
            for sink in SinkKind::ALL {
                for encoding in DataEncoding::ALL {
                    for path in DataPath::ALL {
                        keys.push(Self::new(class, sink, encoding, path));
                    }
                }
            }
        }
        keys
    }
}

impl fmt::Display for LaneSinkKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({}, {}, {}, {})",
            self.class, self.sink, self.encoding, self.path
        )
    }
}

/// One `[[cell]]` row of `registries/lane_sink_matrix.toml` (App. H.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneSinkCell {
    pub id: String,
    pub key: LaneSinkKey,
    pub verdict: CellVerdict,
    pub refusal: Option<u16>,
    pub positive_control: Option<String>,
    pub plan_gap: bool,
    pub gap_note: Option<String>,
    pub anchors: Vec<String>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// One `[[positive_control]]` fixture row referenced by an `allowed` cell (App. H.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositiveControlFixture {
    pub id: String,
    pub key: LaneSinkKey,
    pub description: String,
    pub synthetic_payload: String,
    pub anchors: Vec<String>,
    pub status: RowStatus,
    pub milestone: Milestone,
}

/// Fail-closed firewall evaluation result against [`LaneSinkMatrix`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaneSinkDecision {
    Allowed {
        cell_id: String,
        positive_control: String,
    },
    Forbidden {
        cell_id: String,
        refusal_code: u16,
        plan_gap: bool,
    },
}

/// Allowed vs forbidden counts along one axis value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaneSinkAxisCount {
    pub allowed: usize,
    pub forbidden: usize,
}

impl LaneSinkAxisCount {
    #[must_use]
    pub const fn total(self) -> usize {
        self.allowed + self.forbidden
    }
}

/// Deterministic cell-count histogram pinned by `golden:lane-sink-matrix` (App. H.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneSinkHistogram {
    pub total_cells: usize,
    pub allowed_cells: usize,
    pub forbidden_cells: usize,
    pub plan_gap_cells: usize,
    pub positive_control_count: usize,
    pub by_class: BTreeMap<LaneClass, LaneSinkAxisCount>,
    pub by_sink: BTreeMap<SinkKind, LaneSinkAxisCount>,
    pub by_encoding: BTreeMap<DataEncoding, LaneSinkAxisCount>,
    pub by_path: BTreeMap<DataPath, LaneSinkAxisCount>,
    pub by_refusal: BTreeMap<u16, usize>,
}

/// Complete validated 224-cell `registries/lane_sink_matrix.toml` firewall table (App. H.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneSinkMatrix {
    cells: BTreeMap<LaneSinkKey, LaneSinkCell>,
    positive_controls: BTreeMap<String, PositiveControlFixture>,
}

impl LaneSinkMatrix {
    /// Parse and strictly validate all 224 explicit cells and their positive-control fixtures.
    ///
    /// Enforces:
    /// - Valid `class`, `sink`, `encoding`, `path`, and `verdict` labels (no unknown labels).
    /// - Zero duplicate keys and zero missing cells (`7 × 8 × 2 × 2 = 224`).
    /// - Every `forbidden` cell names a numeric refusal code and no `positive_control`.
    /// - Every `allowed` cell names an existing `positive_control` matching its key and no refusal.
    /// - Hard safety invariants: zero `allowed` cells for `L-BAN`, `RiderBound`, `PII`, `L-SUP`
    ///   raw, or `L-INT` raw; zero `allowed` cells for `plan_gap = true`.
    pub fn from_document(
        doc: &TomlDocument,
        active_milestone: Milestone,
    ) -> Result<Self, RegistryError> {
        let mut positive_controls = BTreeMap::new();
        if let Some(arr) = doc.get("positive_control").and_then(TomlValue::as_array) {
            for (idx, item) in arr.iter().enumerate() {
                let ctx = format!("positive_control[{idx}]");
                let tbl = req_table(item, &ctx)?;
                let status = parse_status(tbl, &ctx)?;
                let milestone = parse_milestone(tbl, &ctx)?;
                if !row_is_compiled(status, milestone, active_milestone) {
                    continue;
                }
                let id = req_str(tbl, &ctx, "id")?;
                let key = parse_lane_sink_key(tbl, &ctx)?;
                let description = req_str(tbl, &ctx, "description")?;
                let synthetic_payload = req_str(tbl, &ctx, "synthetic_payload")?;
                let anchors = opt_str_list(tbl, "anchors");
                if anchors.is_empty() {
                    return Err(RegistryError::MissingField {
                        context: ctx,
                        field: "anchors".to_owned(),
                    });
                }
                if positive_controls.contains_key(&id) {
                    return Err(RegistryError::InvalidValue {
                        context: ctx,
                        field: "id".to_owned(),
                        detail: format!("duplicate positive_control id '{id}'"),
                    });
                }
                positive_controls.insert(
                    id.clone(),
                    PositiveControlFixture {
                        id,
                        key,
                        description,
                        synthetic_payload,
                        anchors,
                        status,
                        milestone,
                    },
                );
            }
        }

        let arr = doc
            .get("cell")
            .and_then(TomlValue::as_array)
            .ok_or_else(|| RegistryError::MissingField {
                context: "lane_sink_matrix".to_owned(),
                field: "cell".to_owned(),
            })?;

        let mut cells = BTreeMap::new();
        let mut used_controls = std::collections::BTreeSet::new();

        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("cell[{idx}]");
            let tbl = req_table(item, &ctx)?;
            let status = parse_status(tbl, &ctx)?;
            let milestone = parse_milestone(tbl, &ctx)?;
            if !row_is_compiled(status, milestone, active_milestone) {
                continue;
            }
            let id = req_str(tbl, &ctx, "id")?;
            let key = parse_lane_sink_key(tbl, &ctx)?;
            let verdict_raw = req_str(tbl, &ctx, "verdict")?;
            let verdict =
                CellVerdict::parse(&verdict_raw).ok_or_else(|| RegistryError::InvalidValue {
                    context: ctx.clone(),
                    field: "verdict".to_owned(),
                    detail: format!("unknown verdict '{verdict_raw}'; expected allowed|forbidden"),
                })?;

            let refusal = match tbl.get("refusal") {
                None => None,
                Some(TomlValue::Str(s)) if s == "none" => None,
                Some(val) => {
                    let code = val.as_u16().ok_or_else(|| RegistryError::InvalidValue {
                        context: ctx.clone(),
                        field: "refusal".to_owned(),
                        detail: "refusal must be an integer refusal code (or omitted/\"none\" on allowed cells)"
                            .to_owned(),
                    })?;
                    Some(code)
                }
            };

            let positive_control = match tbl.get("positive_control") {
                None => None,
                Some(val) => {
                    let s = val.as_str().ok_or_else(|| RegistryError::InvalidValue {
                        context: ctx.clone(),
                        field: "positive_control".to_owned(),
                        detail: "positive_control must be a non-empty string fixture id".to_owned(),
                    })?;
                    if s.trim().is_empty() {
                        return Err(RegistryError::InvalidValue {
                            context: ctx.clone(),
                            field: "positive_control".to_owned(),
                            detail: "positive_control must be non-empty".to_owned(),
                        });
                    }
                    Some(s.to_owned())
                }
            };

            let plan_gap = match tbl.get("plan_gap") {
                None => false,
                Some(val) => val.as_bool().ok_or_else(|| RegistryError::InvalidValue {
                    context: ctx.clone(),
                    field: "plan_gap".to_owned(),
                    detail: "plan_gap must be a boolean".to_owned(),
                })?,
            };
            let gap_note = tbl
                .get("gap_note")
                .and_then(TomlValue::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned);

            let anchors = opt_str_list(tbl, "anchors");
            if anchors.is_empty() {
                return Err(RegistryError::MissingField {
                    context: ctx.clone(),
                    field: "anchors".to_owned(),
                });
            }

            if cells.contains_key(&key) {
                return Err(RegistryError::InvalidValue {
                    context: ctx,
                    field: "key".to_owned(),
                    detail: format!("duplicate lane x sink cell key {key}"),
                });
            }

            match verdict {
                CellVerdict::Allowed => {
                    if refusal.is_some() {
                        return Err(RegistryError::ForbiddenField {
                            context: ctx,
                            field: "refusal".to_owned(),
                            reason: "allowed cell must not carry a numeric refusal code".to_owned(),
                        });
                    }
                    if plan_gap {
                        return Err(RegistryError::InvalidValue {
                            context: ctx,
                            field: "verdict".to_owned(),
                            detail: "plan_gap cell must be forbidden (never default to allowed)"
                                .to_owned(),
                        });
                    }
                    if key.class.is_unconditionally_forbidden() {
                        return Err(RegistryError::InvalidValue {
                            context: ctx,
                            field: "verdict".to_owned(),
                            detail: format!("class '{}' may never have an allowed cell", key.class),
                        });
                    }
                    if key.class == LaneClass::LSup && key.encoding == DataEncoding::Raw {
                        return Err(RegistryError::InvalidValue {
                            context: ctx,
                            field: "verdict".to_owned(),
                            detail: "L-SUP raw is unconditionally forbidden (refusal 255)"
                                .to_owned(),
                        });
                    }
                    if key.class == LaneClass::LInt && key.encoding == DataEncoding::Raw {
                        return Err(RegistryError::InvalidValue {
                            context: ctx,
                            field: "verdict".to_owned(),
                            detail: "L-INT raw is unconditionally forbidden (refusal 256)"
                                .to_owned(),
                        });
                    }
                    let Some(pc_id) = positive_control.as_ref() else {
                        return Err(RegistryError::MissingField {
                            context: ctx,
                            field: "positive_control".to_owned(),
                        });
                    };
                    let Some(pc) = positive_controls.get(pc_id) else {
                        return Err(RegistryError::InvalidValue {
                            context: ctx,
                            field: "positive_control".to_owned(),
                            detail: format!("unknown positive_control fixture '{pc_id}'"),
                        });
                    };
                    if pc.key != key {
                        return Err(RegistryError::InvalidValue {
                            context: ctx,
                            field: "positive_control".to_owned(),
                            detail: format!(
                                "positive_control '{pc_id}' key {} does not match cell key {key}",
                                pc.key
                            ),
                        });
                    }
                    used_controls.insert(pc_id.clone());
                }
                CellVerdict::Forbidden => {
                    if refusal.is_none() {
                        return Err(RegistryError::MissingField {
                            context: ctx,
                            field: "refusal".to_owned(),
                        });
                    }
                    if positive_control.is_some() {
                        return Err(RegistryError::ForbiddenField {
                            context: ctx,
                            field: "positive_control".to_owned(),
                            reason: "forbidden cell must not name a positive_control fixture"
                                .to_owned(),
                        });
                    }
                    if plan_gap && gap_note.is_none() {
                        return Err(RegistryError::MissingField {
                            context: ctx,
                            field: "gap_note".to_owned(),
                        });
                    }
                }
            }

            cells.insert(
                key,
                LaneSinkCell {
                    id,
                    key,
                    verdict,
                    refusal,
                    positive_control,
                    plan_gap,
                    gap_note,
                    anchors,
                    status,
                    milestone,
                },
            );
        }

        if cells.len() != LANE_SINK_CELL_COUNT {
            let missing: Vec<String> = LaneSinkKey::all_keys()
                .into_iter()
                .filter(|k| !cells.contains_key(k))
                .take(4)
                .map(|k| k.to_string())
                .collect();
            return Err(RegistryError::InvalidValue {
                context: "lane_sink_matrix".to_owned(),
                field: "cell".to_owned(),
                detail: format!(
                    "expected exactly {LANE_SINK_CELL_COUNT} cells (7x8x2x2), found {}; first missing: {}",
                    cells.len(),
                    missing.join(", ")
                ),
            });
        }

        for pc_id in positive_controls.keys() {
            if !used_controls.contains(pc_id) {
                return Err(RegistryError::InvalidValue {
                    context: format!("positive_control[{pc_id}]"),
                    field: "id".to_owned(),
                    detail: format!(
                        "positive_control '{pc_id}' is not referenced by any allowed cell"
                    ),
                });
            }
        }

        Ok(Self {
            cells,
            positive_controls,
        })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    #[must_use]
    pub fn get(&self, key: LaneSinkKey) -> Option<&LaneSinkCell> {
        self.cells.get(&key)
    }

    /// Evaluate `(class, sink, encoding, path)` fail-closed against the matrix.
    #[must_use]
    pub fn evaluate(
        &self,
        class: LaneClass,
        sink: SinkKind,
        encoding: DataEncoding,
        path: DataPath,
    ) -> LaneSinkDecision {
        let key = LaneSinkKey::new(class, sink, encoding, path);
        match self.cells.get(&key) {
            Some(cell) => match cell.verdict {
                CellVerdict::Allowed => {
                    if let Some(pc) = &cell.positive_control {
                        LaneSinkDecision::Allowed {
                            cell_id: cell.id.clone(),
                            positive_control: pc.clone(),
                        }
                    } else {
                        LaneSinkDecision::Forbidden {
                            cell_id: cell.id.clone(),
                            refusal_code: 265,
                            plan_gap: true,
                        }
                    }
                }
                CellVerdict::Forbidden => LaneSinkDecision::Forbidden {
                    cell_id: cell.id.clone(),
                    refusal_code: cell.refusal.unwrap_or(265),
                    plan_gap: cell.plan_gap,
                },
            },
            None => LaneSinkDecision::Forbidden {
                cell_id: key.canonical_cell_id(),
                refusal_code: 265,
                plan_gap: true,
            },
        }
    }

    pub fn cells(&self) -> impl Iterator<Item = &LaneSinkCell> {
        self.cells.values()
    }

    pub fn positive_controls(&self) -> impl Iterator<Item = &PositiveControlFixture> {
        self.positive_controls.values()
    }

    #[must_use]
    pub fn positive_control(&self, id: &str) -> Option<&PositiveControlFixture> {
        self.positive_controls.get(id)
    }

    /// Return all cells where the plan did not fix a verdict and the cell defaulted to `forbidden`.
    #[must_use]
    pub fn gap_cells(&self) -> Vec<&LaneSinkCell> {
        self.cells.values().filter(|c| c.plan_gap).collect()
    }

    /// Compute the deterministic cell-count histogram across all four axes and refusal codes.
    #[must_use]
    pub fn histogram(&self) -> LaneSinkHistogram {
        let mut allowed_cells = 0usize;
        let mut forbidden_cells = 0usize;
        let mut plan_gap_cells = 0usize;
        let mut by_class = BTreeMap::new();
        let mut by_sink = BTreeMap::new();
        let mut by_encoding = BTreeMap::new();
        let mut by_path = BTreeMap::new();
        let mut by_refusal = BTreeMap::new();

        for c in LaneClass::ALL {
            by_class.insert(c, LaneSinkAxisCount::default());
        }
        for s in SinkKind::ALL {
            by_sink.insert(s, LaneSinkAxisCount::default());
        }
        for e in DataEncoding::ALL {
            by_encoding.insert(e, LaneSinkAxisCount::default());
        }
        for p in DataPath::ALL {
            by_path.insert(p, LaneSinkAxisCount::default());
        }

        for cell in self.cells.values() {
            if cell.plan_gap {
                plan_gap_cells += 1;
            }
            let cls_entry = by_class.entry(cell.key.class).or_default();
            let sink_entry = by_sink.entry(cell.key.sink).or_default();
            let enc_entry = by_encoding.entry(cell.key.encoding).or_default();
            let path_entry = by_path.entry(cell.key.path).or_default();
            match cell.verdict {
                CellVerdict::Allowed => {
                    allowed_cells += 1;
                    cls_entry.allowed += 1;
                    sink_entry.allowed += 1;
                    enc_entry.allowed += 1;
                    path_entry.allowed += 1;
                }
                CellVerdict::Forbidden => {
                    forbidden_cells += 1;
                    cls_entry.forbidden += 1;
                    sink_entry.forbidden += 1;
                    enc_entry.forbidden += 1;
                    path_entry.forbidden += 1;
                    if let Some(code) = cell.refusal {
                        *by_refusal.entry(code).or_insert(0) += 1;
                    }
                }
            }
        }

        LaneSinkHistogram {
            total_cells: self.cells.len(),
            allowed_cells,
            forbidden_cells,
            plan_gap_cells,
            positive_control_count: self.positive_controls.len(),
            by_class,
            by_sink,
            by_encoding,
            by_path,
            by_refusal,
        }
    }
}

/// Load and validate `registries/lane_sink_matrix.toml` at `active_milestone` (App. H.9).
pub fn load_lane_sink_matrix(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<LaneSinkMatrix, RegistryError> {
    LaneSinkMatrix::from_document(doc, active_milestone)
}

fn parse_lane_sink_key(
    tbl: &BTreeMap<String, TomlValue>,
    ctx: &str,
) -> Result<LaneSinkKey, RegistryError> {
    let cls_raw = req_str(tbl, ctx, "class")?;
    let class = LaneClass::parse(&cls_raw).ok_or_else(|| RegistryError::InvalidValue {
        context: ctx.to_owned(),
        field: "class".to_owned(),
        detail: format!("unknown lane class '{cls_raw}'"),
    })?;
    let sink_raw = req_str(tbl, ctx, "sink")?;
    let sink = SinkKind::parse(&sink_raw).ok_or_else(|| RegistryError::InvalidValue {
        context: ctx.to_owned(),
        field: "sink".to_owned(),
        detail: format!("unknown sink '{sink_raw}'"),
    })?;
    let enc_raw = req_str(tbl, ctx, "encoding")?;
    let encoding = DataEncoding::parse(&enc_raw).ok_or_else(|| RegistryError::InvalidValue {
        context: ctx.to_owned(),
        field: "encoding".to_owned(),
        detail: format!("unknown encoding '{enc_raw}'; expected raw|derived"),
    })?;
    let path_raw = req_str(tbl, ctx, "path")?;
    let path = DataPath::parse(&path_raw).ok_or_else(|| RegistryError::InvalidValue {
        context: ctx.to_owned(),
        field: "path".to_owned(),
        detail: format!("unknown path '{path_raw}'; expected ingest|read"),
    })?;
    Ok(LaneSinkKey::new(class, sink, encoding, path))
}

/// Load compiled active `RefusalFamilyRow`s for `active_milestone`.
pub fn load_refusal_families(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<RefusalFamilyRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("family").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("family[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        let id = req_str(tbl, &ctx, "id")?;
        let exit = tbl.get("exit").and_then(TomlValue::as_u8).ok_or_else(|| {
            RegistryError::MissingField {
                context: ctx.clone(),
                field: "exit".to_owned(),
            }
        })?;
        if !(2..=9).contains(&exit) {
            return Err(RegistryError::InvalidValue {
                context: ctx,
                field: "exit".to_owned(),
                detail: format!("exit {exit} must be in 2..=9 (never 0 or 1)"),
            });
        }
        let codes = req_u16_list(tbl, &ctx, "codes")?;
        let spares = opt_u16_list(tbl, &ctx, "spares")?;
        let recovery = req_str(tbl, &ctx, "recovery")?;
        let declared_by = req_str(tbl, &ctx, "declared_by")?;
        out.push(RefusalFamilyRow {
            id,
            exit,
            codes,
            spares,
            recovery,
            declared_by,
            status,
            milestone,
        });
    }
    Ok(out)
}

/// Load compiled active `RefusalRow`s for `active_milestone`.
///
/// Enforces H.3: a refusal row may never carry an `exit` field (exit belongs to its sub-family).
pub fn load_refusals(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<RefusalRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("refusal").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("refusal[{idx}]");
        let tbl = req_table(item, &ctx)?;
        if tbl.contains_key("exit") {
            return Err(RegistryError::ForbiddenField {
                context: ctx,
                field: "exit".to_owned(),
                reason: "H.3 forbids exit on refusal rows; exit is inherited from family"
                    .to_owned(),
            });
        }
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        let id = req_str(tbl, &ctx, "id")?;
        let code = tbl.get("code").and_then(TomlValue::as_u16).ok_or_else(|| {
            RegistryError::MissingField {
                context: ctx.clone(),
                field: "code".to_owned(),
            }
        })?;
        let name = req_str(tbl, &ctx, "name")?;
        let family = req_str(tbl, &ctx, "family")?;
        let owner = req_str(tbl, &ctx, "owner")?;
        let fix_cmd = tbl
            .get("fix_cmd")
            .and_then(TomlValue::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let fix_hint = req_str(tbl, &ctx, "fix_hint")?;
        let recovery = req_str(tbl, &ctx, "recovery")?;
        let superseded_by = tbl.get("superseded_by").and_then(TomlValue::as_u16);
        out.push(RefusalRow {
            id,
            code,
            name,
            family,
            owner,
            fix_cmd,
            fix_hint,
            recovery,
            status,
            superseded_by,
            milestone,
        });
    }
    Ok(out)
}

/// Load compiled active `NoClaimWordRow`s for `active_milestone`.
pub fn load_no_claim_words(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<NoClaimWordRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("word").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("word[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        out.push(NoClaimWordRow {
            id: req_str(tbl, &ctx, "id")?,
            phrase: req_str(tbl, &ctx, "phrase")?,
            permitted: opt_str_list(tbl, "permitted"),
            status,
            milestone,
        });
    }
    Ok(out)
}

/// Load compiled active `VerbSeedRow`s for `active_milestone`.
pub fn load_verbs(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<VerbSeedRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("verb").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("verb[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        out.push(VerbSeedRow {
            id: req_str(tbl, &ctx, "id")?,
            name: req_str(tbl, &ctx, "name")?,
            kind: req_str(tbl, &ctx, "kind")?,
            refusals: opt_u16_list(tbl, &ctx, "refusals")?,
            exits: opt_u8_list(tbl, &ctx, "exits")?,
            status,
            milestone,
        });
    }
    Ok(out)
}

/// Load compiled active `KernelRow`s for `active_milestone`.
pub fn load_kernels(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<KernelRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("kernel").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("kernel[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        out.push(KernelRow {
            id: req_str(tbl, &ctx, "id")?,
            class: req_str(tbl, &ctx, "class")?,
            target: req_str(tbl, &ctx, "target")?,
            closure: opt_str_list(tbl, "closure"),
            simd: req_str(tbl, &ctx, "simd")?,
            reduction: req_str(tbl, &ctx, "reduction")?,
            isas: opt_str_list(tbl, "isas"),
            status,
            milestone,
        });
    }
    Ok(out)
}

/// Load compiled active `LiftRow`s and `AnalogueRow`s for `active_milestone`.
pub fn load_lifts(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<(Vec<LiftRow>, Vec<AnalogueRow>), RegistryError> {
    let mut lifts = Vec::new();
    if let Some(arr) = doc.get("lift").and_then(TomlValue::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("lift[{idx}]");
            let tbl = req_table(item, &ctx)?;
            let status = parse_status(tbl, &ctx)?;
            let milestone = parse_milestone(tbl, &ctx)?;
            if !row_is_compiled(status, milestone, active_milestone) {
                continue;
            }
            let lines = tbl
                .get("lines")
                .and_then(TomlValue::as_usize)
                .ok_or_else(|| RegistryError::MissingField {
                    context: ctx.clone(),
                    field: "lines".to_owned(),
                })?;
            lifts.push(LiftRow {
                id: req_str(tbl, &ctx, "id")?,
                origin: req_str(tbl, &ctx, "origin")?,
                rev: req_str(tbl, &ctx, "rev")?,
                paths: opt_str_list(tbl, "paths"),
                lines,
                target: req_str(tbl, &ctx, "target")?,
                golden: req_str(tbl, &ctx, "golden")?,
                status,
                milestone,
            });
        }
    }

    let mut analogues = Vec::new();
    if let Some(arr) = doc.get("analogue").and_then(TomlValue::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("analogue[{idx}]");
            let tbl = req_table(item, &ctx)?;
            let status = parse_status(tbl, &ctx)?;
            let milestone = parse_milestone(tbl, &ctx)?;
            if !row_is_compiled(status, milestone, active_milestone) {
                continue;
            }
            analogues.push(AnalogueRow {
                id: req_str(tbl, &ctx, "id")?,
                origin: req_str(tbl, &ctx, "origin")?,
                target: req_str(tbl, &ctx, "target")?,
                status,
                milestone,
            });
        }
    }

    Ok((lifts, analogues))
}

/// Load compiled active `UpstreamAskRow`s for `active_milestone`.
pub fn load_upstream_asks(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<UpstreamAskRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("ask").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("ask[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        out.push(UpstreamAskRow {
            id: req_str(tbl, &ctx, "id")?,
            repo: req_str(tbl, &ctx, "repo")?,
            what: req_str(tbl, &ctx, "what")?,
            priority: req_str(tbl, &ctx, "priority")?,
            fallback: req_str(tbl, &ctx, "fallback")?,
            needed: req_str(tbl, &ctx, "needed")?,
            citation: opt_str(tbl, &ctx, "citation")?,
            consumed_by_bead: opt_str(tbl, &ctx, "consumed_by_bead")?,
            anchors: whole_str_list(tbl, &ctx, "anchors")?,
            status,
            milestone,
        });
    }
    Ok(out)
}

/// Load compiled active `SourceRow`s for `active_milestone`.
pub fn load_sources(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<SourceRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("source").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("source[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        let id = req_str(tbl, &ctx, "id")?;
        // OPEN-DATA-3 is an owner restriction. Even a re-pinned registry
        // cannot transfer it to another source or upgrade it to Confirmed.
        let valid = match tbl.get("export_terms") {
            Some(value) => id == crate::rights::THC_SOURCE_ID
                && value.as_str() == Some("Unconfirmed")
                && req_str(tbl, &ctx, "tier")? == "T1"
                && req_str(tbl, &ctx, "publisher")? == "THC"
                && req_str(tbl, &ctx, "disposition")? == "Admitted",
            None => id != crate::rights::THC_SOURCE_ID,
        };
        if !valid {
            return Err(RegistryError::InvalidValue {
                context: ctx,
                field: "export_terms".into(),
                detail: "OPEN-DATA-3 requires unconfirmed export terms on THC source 4.14".into(),
            });
        }
        out.push(SourceRow {
            id,
            name: req_str(tbl, &ctx, "name")?,
            publisher: req_str(tbl, &ctx, "publisher")?,
            tier: req_str(tbl, &ctx, "tier")?,
            disposition: req_str(tbl, &ctx, "disposition")?,
            exclusion_ground: tbl
                .get("exclusion_ground")
                .and_then(TomlValue::as_str)
                .map(str::to_owned),
            exclusion_basis: tbl
                .get("exclusion_basis")
                .and_then(TomlValue::as_str)
                .map(str::to_owned),
            access: req_str(tbl, &ctx, "access")?,
            verification: req_str(tbl, &ctx, "verification")?,
            status,
            milestone,
            anchors: opt_str_list(tbl, "anchors"),
        });
    }
    Ok(out)
}

/// Load compiled active `ExcludedSourceRow`s for `active_milestone`.
pub fn load_excluded_sources(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<ExcludedSourceRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("excluded").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("excluded[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        out.push(ExcludedSourceRow {
            id: req_str(tbl, &ctx, "id")?,
            source_id: req_str(tbl, &ctx, "source_id")?,
            name: req_str(tbl, &ctx, "name")?,
            ground: req_str(tbl, &ctx, "ground")?,
            basis: req_str(tbl, &ctx, "basis")?,
            status,
            milestone,
            anchors: opt_str_list(tbl, "anchors"),
        });
    }
    Ok(out)
}

/// Load compiled active `DistributionTargetRow`s (must be empty through M4 per ODR-07).
pub fn load_distribution_targets(
    doc: &TomlDocument,
    active_milestone: Milestone,
) -> Result<Vec<DistributionTargetRow>, RegistryError> {
    let mut out = Vec::new();
    let Some(arr) = doc.get("target").and_then(TomlValue::as_array) else {
        return Ok(out);
    };
    for (idx, item) in arr.iter().enumerate() {
        let ctx = format!("target[{idx}]");
        let tbl = req_table(item, &ctx)?;
        let status = parse_status(tbl, &ctx)?;
        let milestone = parse_milestone(tbl, &ctx)?;
        if !row_is_compiled(status, milestone, active_milestone) {
            continue;
        }
        out.push(DistributionTargetRow {
            id: req_str(tbl, &ctx, "id")?,
            name: req_str(tbl, &ctx, "name")?,
            status,
            milestone,
        });
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Canonical TOML rendering and BLAKE3 digest computation
// ---------------------------------------------------------------------------

/// Render a [`TomlDocument`] to deterministic, key-sorted canonical TOML (excluding `[meta].digest`).
///
/// Reordering keys anywhere in the input document yields identical canonical TOML, and
/// `canonicalize_toml(&parse_toml(&canonicalize_toml(&doc))?) == canonicalize_toml(&doc)`.
pub fn canonicalize_toml(doc: &TomlDocument) -> String {
    let stripped = doc.without_meta_digest();
    let mut out = String::new();
    emit_table_section(&stripped.root, &[], &mut out);
    out
}

/// Compute the deterministic canonical bytes hashed for a registry's BLAKE3 digest.
///
/// The encoding is domain-separated (`REGISTRY_DIGEST_DOMAIN`) and strictly length-prefixed
/// over the recursively key-sorted canonical AST (with `[meta].digest` excluded), so two
/// semantically distinct values can never collide and key reordering produces identical bytes.
pub fn canonical_bytes(doc: &TomlDocument) -> Vec<u8> {
    let stripped = doc.without_meta_digest();
    let mut buf = Vec::new();
    buf.extend_from_slice(REGISTRY_DIGEST_DOMAIN);
    encode_table_canonical(&stripped.root, &mut buf);
    buf
}

/// Compute the BLAKE3 [`Digest32`] of a [`TomlDocument`] over its canonical form (excluding `[meta].digest`).
pub fn canonical_digest(doc: &TomlDocument) -> Digest32 {
    Digest32::blake3(&canonical_bytes(doc))
}

/// Parse a TOML registry string and compute its canonical BLAKE3 [`Digest32`].
pub fn canonical_digest_str(input: &str) -> Result<Digest32, RegistryError> {
    let doc = parse_toml(input)?;
    Ok(canonical_digest(&doc))
}

fn encode_table_canonical(table: &BTreeMap<String, TomlValue>, out: &mut Vec<u8>) {
    out.push(b'T');
    out.extend_from_slice(&(table.len() as u64).to_le_bytes());
    for (k, v) in table {
        encode_str_canonical(k, out);
        encode_value_canonical(v, out);
    }
}

fn encode_str_canonical(s: &str, out: &mut Vec<u8>) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn encode_value_canonical(val: &TomlValue, out: &mut Vec<u8>) {
    match val {
        TomlValue::Str(s) => {
            out.push(b'S');
            encode_str_canonical(s, out);
        }
        TomlValue::Int(n) => {
            out.push(b'I');
            out.extend_from_slice(&n.to_le_bytes());
        }
        TomlValue::Float(raw) => {
            out.push(b'F');
            encode_str_canonical(raw, out);
        }
        TomlValue::Bool(b) => {
            out.push(b'B');
            out.push(u8::from(*b));
        }
        TomlValue::Array(items) => {
            out.push(b'A');
            out.extend_from_slice(&(items.len() as u64).to_le_bytes());
            for item in items {
                encode_value_canonical(item, out);
            }
        }
        TomlValue::Table(map) => encode_table_canonical(map, out),
    }
}

fn emit_table_section(table: &BTreeMap<String, TomlValue>, prefix: &[String], out: &mut String) {
    // 1. Scalar and non-table-array keys first (sorted lexicographically by BTreeMap).
    for (key, val) in table {
        if !is_section_value(val) {
            format_key(key, out);
            out.push_str(" = ");
            format_inline_value(val, out);
            out.push('\n');
        }
    }

    // 2. Sub-tables `[a.b]` and array-of-tables `[[a.b]]`.
    for (key, val) in table {
        if !is_section_value(val) {
            continue;
        }
        let mut next_path = prefix.to_vec();
        next_path.push(key.clone());
        match val {
            TomlValue::Table(sub) => {
                if !out.is_empty() && !out.ends_with("\n\n") {
                    out.push('\n');
                }
                out.push('[');
                format_key_path(&next_path, out);
                out.push_str("]\n");
                emit_table_section(sub, &next_path, out);
            }
            TomlValue::Array(items) => {
                for item in items {
                    if let TomlValue::Table(sub) = item {
                        if !out.is_empty() && !out.ends_with("\n\n") {
                            out.push('\n');
                        }
                        out.push_str("[[");
                        format_key_path(&next_path, out);
                        out.push_str("]]\n");
                        emit_table_section(sub, &next_path, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn is_section_value(val: &TomlValue) -> bool {
    match val {
        TomlValue::Table(_) => true,
        TomlValue::Array(items) => {
            !items.is_empty() && items.iter().all(|v| matches!(v, TomlValue::Table(_)))
        }
        _ => false,
    }
}

fn format_key_path(path: &[String], out: &mut String) {
    for (i, seg) in path.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        format_key(seg, out);
    }
}

fn format_key(key: &str, out: &mut String) {
    let bare_ok = !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if bare_ok {
        out.push_str(key);
    } else {
        format_toml_string(key, out);
    }
}

fn format_toml_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04X}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn format_inline_value(val: &TomlValue, out: &mut String) {
    match val {
        TomlValue::Str(s) => format_toml_string(s, out),
        TomlValue::Int(n) => out.push_str(&n.to_string()),
        TomlValue::Float(raw) => out.push_str(raw),
        TomlValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        TomlValue::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_inline_value(item, out);
            }
            out.push(']');
        }
        TomlValue::Table(map) => {
            out.push_str("{ ");
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_key(k, out);
                out.push_str(" = ");
                format_inline_value(v, out);
            }
            out.push_str(" }");
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers for typed row extraction
// ---------------------------------------------------------------------------

fn req_table<'a>(
    val: &'a TomlValue,
    context: &str,
) -> Result<&'a BTreeMap<String, TomlValue>, RegistryError> {
    val.as_table().ok_or_else(|| RegistryError::InvalidValue {
        context: context.to_owned(),
        field: "row".to_owned(),
        detail: "expected TOML table".to_owned(),
    })
}

fn req_str(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
    field: &str,
) -> Result<String, RegistryError> {
    let val =
        tbl.get(field)
            .and_then(TomlValue::as_str)
            .ok_or_else(|| RegistryError::MissingField {
                context: context.to_owned(),
                field: field.to_owned(),
            })?;
    if val.trim().is_empty() {
        return Err(RegistryError::InvalidValue {
            context: context.to_owned(),
            field: field.to_owned(),
            detail: "must be non-empty".to_owned(),
        });
    }
    Ok(val.to_owned())
}

/// A string that may be absent, but may not be anything else.
fn opt_str(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
    field: &str,
) -> Result<Option<String>, RegistryError> {
    if tbl.contains_key(field) {
        req_str(tbl, context, field).map(Some)
    } else {
        Ok(None)
    }
}

/// A list of strings that may be absent. Unlike [`opt_str_list`] it drops nothing: any other type,
/// in it or in its place, is an error.
fn whole_str_list(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
    field: &str,
) -> Result<Vec<String>, RegistryError> {
    let found = opt_str_list(tbl, field);
    let declared = tbl
        .get(field)
        .map_or(Some(0), |value| value.as_array().map(<[_]>::len));
    if declared == Some(found.len()) {
        return Ok(found);
    }
    Err(RegistryError::InvalidValue {
        context: context.to_owned(),
        field: field.to_owned(),
        detail: "must be a list of strings".to_owned(),
    })
}

fn opt_str_list(tbl: &BTreeMap<String, TomlValue>, field: &str) -> Vec<String> {
    tbl.get(field)
        .and_then(TomlValue::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(TomlValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn req_u16_list(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
    field: &str,
) -> Result<Vec<u16>, RegistryError> {
    let arr = tbl
        .get(field)
        .and_then(TomlValue::as_array)
        .ok_or_else(|| RegistryError::MissingField {
            context: context.to_owned(),
            field: field.to_owned(),
        })?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let n = item.as_u16().ok_or_else(|| RegistryError::InvalidValue {
            context: context.to_owned(),
            field: field.to_owned(),
            detail: "expected integer in u16 range".to_owned(),
        })?;
        out.push(n);
    }
    Ok(out)
}

fn opt_u16_list(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
    field: &str,
) -> Result<Vec<u16>, RegistryError> {
    let Some(arr) = tbl.get(field).and_then(TomlValue::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let n = item.as_u16().ok_or_else(|| RegistryError::InvalidValue {
            context: context.to_owned(),
            field: field.to_owned(),
            detail: "expected integer in u16 range".to_owned(),
        })?;
        out.push(n);
    }
    Ok(out)
}

fn opt_u8_list(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
    field: &str,
) -> Result<Vec<u8>, RegistryError> {
    let Some(arr) = tbl.get(field).and_then(TomlValue::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let n = item.as_u8().ok_or_else(|| RegistryError::InvalidValue {
            context: context.to_owned(),
            field: field.to_owned(),
            detail: "expected integer in u8 range".to_owned(),
        })?;
        out.push(n);
    }
    Ok(out)
}

fn parse_status(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
) -> Result<RowStatus, RegistryError> {
    let raw = req_str(tbl, context, "status")?;
    RowStatus::parse(&raw).ok_or_else(|| RegistryError::InvalidValue {
        context: context.to_owned(),
        field: "status".to_owned(),
        detail: format!("'{raw}' must be active, tombstoned, or proposed"),
    })
}

fn parse_milestone(
    tbl: &BTreeMap<String, TomlValue>,
    context: &str,
) -> Result<Milestone, RegistryError> {
    let raw = req_str(tbl, context, "milestone")?;
    Milestone::parse(&raw).ok_or_else(|| RegistryError::InvalidValue {
        context: context.to_owned(),
        field: "milestone".to_owned(),
        detail: format!("'{raw}' must be M0..M4"),
    })
}

// ---------------------------------------------------------------------------
// Std-only TOML subset parser (zero dependencies, stable-1.100 compatible)
// ---------------------------------------------------------------------------

/// Parse a TOML registry string into a [`TomlDocument`].
pub fn parse_toml(input: &str) -> Result<TomlDocument, RegistryError> {
    let mut parser = Parser::new(input);
    parser.parse_document()
}

struct Parser<'a> {
    /// The document as text, to read one character of a string; `bytes` is the same document.
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    line: usize,
}

impl<'a> Parser<'a> {
    const fn new(input: &'a str) -> Self {
        Self {
            src: input,
            bytes: input.as_bytes(),
            pos: 0,
            line: 1,
        }
    }

    fn err<T>(&self, message: impl Into<String>) -> Result<T, RegistryError> {
        Err(RegistryError::Parse {
            line: self.line,
            message: message.into(),
        })
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_next(&self) -> Option<u8> {
        self.bytes.get(self.pos + 1).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        if b == b'\n' {
            self.line += 1;
        }
        Some(b)
    }

    fn skip_inline_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\t' || b == b'\r' {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            while let Some(b) = self.peek() {
                if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
                    self.bump();
                } else {
                    break;
                }
            }
            if self.peek() == Some(b'#') {
                while let Some(b) = self.bump() {
                    if b == b'\n' {
                        break;
                    }
                }
                continue;
            }
            break;
        }
    }

    fn expect_line_end(&mut self) -> Result<(), RegistryError> {
        self.skip_inline_ws();
        match self.peek() {
            None => Ok(()),
            Some(b'\n') => {
                self.bump();
                Ok(())
            }
            Some(b'#') => {
                while let Some(b) = self.bump() {
                    if b == b'\n' {
                        break;
                    }
                }
                Ok(())
            }
            Some(other) => self.err(format!("unexpected trailing character '{}'", other as char)),
        }
    }

    fn parse_document(&mut self) -> Result<TomlDocument, RegistryError> {
        let mut root = BTreeMap::new();
        let mut active_table: Vec<String> = Vec::new();

        loop {
            self.skip_ws_and_comments();
            let Some(b) = self.peek() else {
                break;
            };
            if b == b'[' {
                if self.peek_next() == Some(b'[') {
                    self.bump();
                    self.bump();
                    let path = self.parse_key_path()?;
                    self.skip_inline_ws();
                    if self.bump() != Some(b']') || self.bump() != Some(b']') {
                        return self.err("expected ']]' to close array-of-tables header");
                    }
                    self.expect_line_end()?;
                    push_array_table(&mut root, &path, self.line)?;
                    active_table = path;
                } else {
                    self.bump();
                    let path = self.parse_key_path()?;
                    self.skip_inline_ws();
                    if self.bump() != Some(b']') {
                        return self.err("expected ']' to close table header");
                    }
                    self.expect_line_end()?;
                    ensure_table(&mut root, &path, self.line)?;
                    active_table = path;
                }
            } else {
                let key_path = self.parse_key_path()?;
                self.skip_inline_ws();
                if self.bump() != Some(b'=') {
                    return self.err("expected '=' after key");
                }
                self.skip_inline_ws();
                let val = self.parse_value()?;
                self.expect_line_end()?;

                let target = resolve_active_table_mut(&mut root, &active_table, self.line)?;
                insert_dotted_key(target, &key_path, val, self.line)?;
            }
        }

        Ok(TomlDocument { root })
    }

    fn parse_key_path(&mut self) -> Result<Vec<String>, RegistryError> {
        let mut segments = Vec::new();
        loop {
            self.skip_inline_ws();
            segments.push(self.parse_key_segment()?);
            self.skip_inline_ws();
            if self.peek() == Some(b'.') {
                self.bump();
            } else {
                break;
            }
        }
        if segments.is_empty() {
            return self.err("empty key path");
        }
        Ok(segments)
    }

    fn parse_key_segment(&mut self) -> Result<String, RegistryError> {
        match self.peek() {
            Some(b'"') => self.parse_basic_string(),
            Some(b'\'') => self.parse_literal_string(),
            Some(_) => {
                let start = self.pos;
                while let Some(b) = self.peek() {
                    if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                        self.bump();
                    } else {
                        break;
                    }
                }
                if self.pos == start {
                    return self.err("expected bare or quoted key");
                }
                let slice =
                    self.bytes
                        .get(start..self.pos)
                        .ok_or_else(|| RegistryError::Parse {
                            line: self.line,
                            message: "key slice out of bounds".to_owned(),
                        })?;
                std::str::from_utf8(slice)
                    .map(str::to_owned)
                    .map_err(|_| RegistryError::Parse {
                        line: self.line,
                        message: "invalid UTF-8 in bare key".to_owned(),
                    })
            }
            None => self.err("unexpected end of input while parsing key"),
        }
    }

    fn parse_value(&mut self) -> Result<TomlValue, RegistryError> {
        self.skip_inline_ws();
        match self.peek() {
            Some(b'"') => self.parse_basic_string().map(TomlValue::Str),
            Some(b'\'') => self.parse_literal_string().map(TomlValue::Str),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_inline_table(),
            Some(b't') | Some(b'f') => self.parse_bool(),
            Some(b) if b.is_ascii_digit() || b == b'+' || b == b'-' => self.parse_number(),
            Some(other) => self.err(format!(
                "unsupported value starting with '{}'",
                other as char
            )),
            None => self.err("unexpected end of input while parsing value"),
        }
    }

    fn parse_basic_string(&mut self) -> Result<String, RegistryError> {
        if self.bump() != Some(b'"') {
            return self.err("expected '\"'");
        }
        if self.peek() == Some(b'"') && self.peek_next() == Some(b'"') {
            self.bump();
            self.bump();
            if self.peek() == Some(b'\r') {
                self.bump();
            }
            if self.peek() == Some(b'\n') {
                self.bump();
            }
            let mut out = String::new();
            while self.pos < self.bytes.len() {
                if self.peek() == Some(b'"')
                    && self.peek_next() == Some(b'"')
                    && self.bytes.get(self.pos + 2) == Some(&b'"')
                {
                    self.bump();
                    self.bump();
                    self.bump();
                    return Ok(out);
                }
                if self.line_ending_backslash() {
                    continue;
                }
                self.read_basic_char(&mut out)?;
            }
            return self.err("unterminated multiline basic string");
        }

        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.bump();
                return Ok(out);
            }
            if b == b'\n' {
                return self.err("unterminated basic string before newline");
            }
            self.read_basic_char(&mut out)?;
        }
        self.err("unterminated basic string")
    }

    /// TOML 1.0's line-ending backslash, in a multi-line basic string only: a `\` that is the last thing on its line
    /// (spaces and tabs may follow it) drops the line break and every space, tab and line break after it. Consumes
    /// them and says so; anything else is left for [`Self::read_basic_char`].
    fn line_ending_backslash(&mut self) -> bool {
        if self.peek() != Some(b'\\') {
            return false;
        }
        let mut at = self.pos + 1;
        while matches!(self.bytes.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        if self.bytes.get(at) == Some(&b'\r') {
            at += 1;
        }
        if self.bytes.get(at) != Some(&b'\n') {
            return false;
        }
        while self.pos <= at {
            self.bump();
        }
        loop {
            match (self.peek(), self.peek_next()) {
                (Some(b' ' | b'\t' | b'\n'), _) | (Some(b'\r'), Some(b'\n')) => {
                    self.bump();
                }
                _ => return true,
            }
        }
    }

    fn read_basic_char(&mut self, out: &mut String) -> Result<(), RegistryError> {
        let Some(b) = self.bump() else {
            return self.err("unexpected EOF in string");
        };
        if b == b'\\' {
            let Some(esc) = self.bump() else {
                return self.err("unexpected EOF in string escape");
            };
            match esc {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000C}'),
                b'u' => {
                    let ch = self.parse_unicode_escape(4)?;
                    out.push(ch);
                }
                b'U' => {
                    let ch = self.parse_unicode_escape(8)?;
                    out.push(ch);
                }
                other => {
                    return self.err(format!("unsupported escape sequence '\\{}'", other as char));
                }
            }
            return Ok(());
        }
        if b < 0x80 {
            out.push(char::from(b));
            return Ok(());
        }
        // One character, read from the text where it starts. Checking all the rest of the document
        // as UTF-8 for each character made a read quadratic: 1.7 GB of checking for the 68 KB
        // time-zone table, 27 GB for the verbs golden. The document is a `str`, so `get` refuses
        // only a start inside a character, as that check did.
        let start = self.pos - 1;
        let Some(ch) = self.src.get(start..).and_then(|rest| rest.chars().next()) else {
            return self.err("invalid UTF-8 in basic string");
        };
        for _ in 0..ch.len_utf8().saturating_sub(1) {
            self.bump();
        }
        out.push(ch);
        Ok(())
    }

    fn parse_unicode_escape(&mut self, digits: usize) -> Result<char, RegistryError> {
        let mut hex = String::with_capacity(digits);
        for _ in 0..digits {
            let Some(b) = self.bump() else {
                return self.err("truncated unicode escape");
            };
            hex.push(b as char);
        }
        let code = u32::from_str_radix(&hex, 16).map_err(|_| RegistryError::Parse {
            line: self.line,
            message: format!("invalid unicode escape '{hex}'"),
        })?;
        char::from_u32(code).ok_or_else(|| RegistryError::Parse {
            line: self.line,
            message: format!("invalid unicode scalar U+{code:04X}"),
        })
    }

    fn parse_literal_string(&mut self) -> Result<String, RegistryError> {
        if self.bump() != Some(b'\'') {
            return self.err("expected '\\''");
        }
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b'\'' {
                let slice =
                    self.bytes
                        .get(start..self.pos)
                        .ok_or_else(|| RegistryError::Parse {
                            line: self.line,
                            message: "literal string slice out of bounds".to_owned(),
                        })?;
                let s = std::str::from_utf8(slice).map(str::to_owned).map_err(|_| {
                    RegistryError::Parse {
                        line: self.line,
                        message: "invalid UTF-8 in literal string".to_owned(),
                    }
                })?;
                self.bump();
                return Ok(s);
            }
            if b == b'\n' {
                return self.err("unterminated literal string before newline");
            }
            self.bump();
        }
        self.err("unterminated literal string")
    }

    fn parse_array(&mut self) -> Result<TomlValue, RegistryError> {
        if self.bump() != Some(b'[') {
            return self.err("expected '['");
        }
        let mut items = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(b']') {
                self.bump();
                return Ok(TomlValue::Array(items));
            }
            items.push(self.parse_value()?);
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b']') => {
                    self.bump();
                    return Ok(TomlValue::Array(items));
                }
                Some(other) => {
                    return self.err(format!(
                        "expected ',' or ']' in array, found '{}'",
                        other as char
                    ));
                }
                None => return self.err("unterminated array"),
            }
        }
    }

    fn parse_inline_table(&mut self) -> Result<TomlValue, RegistryError> {
        if self.bump() != Some(b'{') {
            return self.err("expected '{'");
        }
        let mut table = BTreeMap::new();
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(b'}') {
                self.bump();
                return Ok(TomlValue::Table(table));
            }
            let key_path = self.parse_key_path()?;
            self.skip_inline_ws();
            if self.bump() != Some(b'=') {
                return self.err("expected '=' inside inline table");
            }
            self.skip_inline_ws();
            let val = self.parse_value()?;
            insert_dotted_key(&mut table, &key_path, val, self.line)?;
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b',') => {
                    self.bump();
                }
                Some(b'}') => {
                    self.bump();
                    return Ok(TomlValue::Table(table));
                }
                Some(other) => {
                    return self.err(format!(
                        "expected ',' or '}}' in inline table, found '{}'",
                        other as char
                    ));
                }
                None => return self.err("unterminated inline table"),
            }
        }
    }

    fn parse_bool(&mut self) -> Result<TomlValue, RegistryError> {
        let rest = self.bytes.get(self.pos..).unwrap_or(&[]);
        if rest.starts_with(b"true") {
            self.pos += 4;
            return Ok(TomlValue::Bool(true));
        }
        if rest.starts_with(b"false") {
            self.pos += 5;
            return Ok(TomlValue::Bool(false));
        }
        self.err("invalid boolean literal")
    }

    fn parse_number(&mut self) -> Result<TomlValue, RegistryError> {
        let start = self.pos;
        if matches!(self.peek(), Some(b'+') | Some(b'-')) {
            self.bump();
        }
        let mut is_float = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || b == b'_' {
                self.bump();
            } else {
                break;
            }
        }
        if self.peek() == Some(b'.') {
            is_float = true;
            self.bump();
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            is_float = true;
            self.bump();
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.bump();
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() || b == b'_' {
                    self.bump();
                } else {
                    break;
                }
            }
        }
        let slice = self
            .bytes
            .get(start..self.pos)
            .ok_or_else(|| RegistryError::Parse {
                line: self.line,
                message: "number slice out of bounds".to_owned(),
            })?;
        let raw = std::str::from_utf8(slice).map_err(|_| RegistryError::Parse {
            line: self.line,
            message: "invalid UTF-8 in number".to_owned(),
        })?;
        if is_float {
            let cleaned = raw.replace('_', "");
            cleaned.parse::<f64>().map_err(|_| RegistryError::Parse {
                line: self.line,
                message: format!("invalid float literal '{raw}'"),
            })?;
            return Ok(TomlValue::Float(cleaned));
        }
        let cleaned = raw.replace('_', "");
        cleaned
            .parse::<i128>()
            .map(TomlValue::Int)
            .map_err(|_| RegistryError::Parse {
                line: self.line,
                message: format!("invalid integer literal '{raw}'"),
            })
    }
}

fn ensure_table(
    root: &mut BTreeMap<String, TomlValue>,
    path: &[String],
    line: usize,
) -> Result<(), RegistryError> {
    let mut cur = root;
    for seg in path {
        let entry = cur
            .entry(seg.clone())
            .or_insert_with(|| TomlValue::Table(BTreeMap::new()));
        cur = match entry {
            TomlValue::Table(map) => map,
            TomlValue::Array(items) => match items.last_mut() {
                Some(TomlValue::Table(map)) => map,
                _ => {
                    return Err(RegistryError::Parse {
                        line,
                        message: format!("segment '{seg}' is an array without a table element"),
                    });
                }
            },
            _ => {
                return Err(RegistryError::Parse {
                    line,
                    message: format!("segment '{seg}' conflicts with non-table value"),
                });
            }
        };
    }
    Ok(())
}

fn push_array_table(
    root: &mut BTreeMap<String, TomlValue>,
    path: &[String],
    line: usize,
) -> Result<(), RegistryError> {
    let Some((last, prefix)) = path.split_last() else {
        return Err(RegistryError::Parse {
            line,
            message: "empty array-of-tables path".to_owned(),
        });
    };
    let parent = resolve_active_table_mut(root, prefix, line)?;
    let entry = parent
        .entry(last.clone())
        .or_insert_with(|| TomlValue::Array(Vec::new()));
    match entry {
        TomlValue::Array(items) => {
            items.push(TomlValue::Table(BTreeMap::new()));
            Ok(())
        }
        _ => Err(RegistryError::Parse {
            line,
            message: format!("array-of-tables '{last}' conflicts with non-array value"),
        }),
    }
}

fn resolve_active_table_mut<'a>(
    root: &'a mut BTreeMap<String, TomlValue>,
    path: &[String],
    line: usize,
) -> Result<&'a mut BTreeMap<String, TomlValue>, RegistryError> {
    let mut cur = root;
    for seg in path {
        let entry = cur
            .entry(seg.clone())
            .or_insert_with(|| TomlValue::Table(BTreeMap::new()));
        cur = match entry {
            TomlValue::Table(map) => map,
            TomlValue::Array(items) => match items.last_mut() {
                Some(TomlValue::Table(map)) => map,
                _ => {
                    return Err(RegistryError::Parse {
                        line,
                        message: format!("segment '{seg}' is not a table array"),
                    });
                }
            },
            _ => {
                return Err(RegistryError::Parse {
                    line,
                    message: format!("segment '{seg}' is not a table"),
                });
            }
        };
    }
    Ok(cur)
}

fn insert_dotted_key(
    table: &mut BTreeMap<String, TomlValue>,
    key_path: &[String],
    val: TomlValue,
    line: usize,
) -> Result<(), RegistryError> {
    let Some((last, prefix)) = key_path.split_last() else {
        return Err(RegistryError::Parse {
            line,
            message: "empty key path".to_owned(),
        });
    };
    let mut cur = table;
    for seg in prefix {
        let entry = cur
            .entry(seg.clone())
            .or_insert_with(|| TomlValue::Table(BTreeMap::new()));
        cur = match entry {
            TomlValue::Table(map) => map,
            _ => {
                return Err(RegistryError::Parse {
                    line,
                    message: format!("dotted key prefix '{seg}' conflicts with non-table"),
                });
            }
        };
    }
    if cur.contains_key(last) {
        return Err(RegistryError::Parse {
            line,
            message: format!("duplicate key '{last}'"),
        });
    }
    cur.insert(last.clone(), val);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_ending_backslash_joins_the_lines_of_a_multiline_string_only() {
        let read = |text: &str| {
            parse_toml(text).map(|doc| doc.get("a").and_then(TomlValue::as_str).map(str::to_owned))
        };
        let joined = Some("one two three".to_owned());
        assert_eq!(
            read("a = \"\"\"one \\\ntwo \\\n   \n\tthree\"\"\"\n").unwrap(),
            joined
        );
        assert_eq!(
            read("a = \"\"\"one \\  \r\n  two \\\r\n\r\nthree\"\"\"\r\n").unwrap(),
            joined
        );
        // An escaped backslash at the end of a line is a backslash, and the line break stays.
        assert_eq!(
            read("a = \"\"\"one\\\\\ntwo\"\"\"\n").unwrap(),
            Some("one\\\ntwo".to_owned())
        );
        // A backslash before anything but the end of the line is still an escape, and an unknown one is refused.
        assert!(read("a = \"\"\"one \\ two\"\"\"\n").is_err());
        assert!(read("a = \"one \\\ntwo\"\n").is_err());
        let doc = parse_toml("a = \"\"\"x \\\n\n\ny\"\"\"\nb = 1\nc = \"\n").unwrap_err();
        assert!(
            matches!(doc, RegistryError::Parse { line: 6, .. }),
            "{doc:?}"
        );
    }

    #[test]
    fn a_basic_string_reads_characters_of_every_width_where_they_stand() {
        let read = |text: &str| {
            parse_toml(text).map(|doc| {
                ["a", "b"].map(|key| doc.get(key).and_then(TomlValue::as_str).map(str::to_owned))
            })
        };
        // One, two, three and four bytes, beside escapes, the widest last before the quotes; and a
        // multi-line string across two lines, so that the line numbers of what follows still count.
        let text =
            "a = \"x\u{e9}\u{20ac}\\t\u{1f56f}\"\nb = \"\"\"\u{e9}\\u00e9\n\u{1f56f}\"\"\"\n";
        assert_eq!(
            read(text).unwrap(),
            [
                Some("x\u{e9}\u{20ac}\t\u{1f56f}".to_owned()),
                Some("\u{e9}\u{e9}\n\u{1f56f}".to_owned())
            ]
        );
        let doc = parse_toml(&format!("{text}c = \"\n")).unwrap_err();
        assert!(
            matches!(doc, RegistryError::Parse { line: 4, .. }),
            "{doc:?}"
        );
    }

    #[test]
    fn key_reorder_produces_identical_blake3_digest_and_canonical_toml() {
        let a = r#"
[meta]
owner = "§11"
schema = "fdcare.test/1"
edit = "curated"
digest = "0000000000000000000000000000000000000000000000000000000000000000"

[[row]]
milestone = "M0"
status = "active"
id = "R-1"
price = { currency = "USD", minor = 12500 }
"#;
        let b = r#"
[meta]
edit = "curated"
schema = "fdcare.test/1"
owner = "§11"

[[row]]
id = "R-1"
price = { minor = 12500, currency = "USD" }
status = "active"
milestone = "M0"
"#;
        let doc_a = parse_toml(a).expect("parse a");
        let doc_b = parse_toml(b).expect("parse b");
        assert_eq!(canonical_digest(&doc_a), canonical_digest(&doc_b));
        let canon = canonicalize_toml(&doc_a);
        assert_eq!(canon, canonicalize_toml(&doc_b));
        let reparsed = parse_toml(&canon).expect("reparse canonical");
        assert_eq!(canonicalize_toml(&reparsed), canon);
        assert_eq!(canonical_digest(&reparsed), canonical_digest(&doc_a));
    }

    #[test]
    fn money_literal_accepts_i128_and_rejects_float() {
        let good = parse_toml("m = { minor = 999999999999999999999, currency = \"CAD\" }\n")
            .expect("parse good");
        let lit = MoneyLiteral::from_toml(good.get("m").expect("m"), "test").expect("valid money");
        assert_eq!(lit.minor, 999_999_999_999_999_999_999_i128);
        assert_eq!(lit.currency, CurrencyCode::Cad);

        let bad = parse_toml("m = { minor = 12.50, currency = \"USD\" }\n").expect("parse float");
        let err = MoneyLiteral::from_toml(bad.get("m").expect("m"), "test")
            .expect_err("float money must fail");
        assert!(matches!(err, RegistryError::FloatMoney { .. }));
    }

    #[test]
    fn proposed_and_future_milestone_rows_compile_to_nothing() {
        let src = r#"
[meta]
schema = "fdcare.verbs/1"
owner = "§28"
edit = "curated"

[[verb]]
id = "v-active"
name = "doctor"
kind = "read"
status = "active"
milestone = "M0"
refusals = [510]
exits = [0]

[[verb]]
id = "v-proposed"
name = "draft-only"
kind = "read"
status = "proposed"
milestone = "M0"

[[verb]]
id = "v-future"
name = "future-m2"
kind = "read"
status = "active"
milestone = "M2"
"#;
        let doc = parse_toml(src).expect("parse verbs");
        let compiled = load_verbs(&doc, Milestone::M0).expect("load verbs");
        assert_eq!(compiled.len(), 1);
        assert_eq!(compiled[0].id, "v-active");

        let compiled_m2 = load_verbs(&doc, Milestone::M2).expect("load verbs M2");
        assert_eq!(compiled_m2.len(), 2);
        assert!(compiled_m2.iter().all(|v| v.id != "v-proposed"));
    }

    #[test]
    fn refusal_loader_rejects_exit_field_on_row() {
        let src = r#"
[[refusal]]
id = "FDCARE-REF-100"
code = 100
name = "UnregisteredUnit"
family = "UNITS"
exit = 3
owner = "§8.6"
fix_hint = "check units"
recovery = "ReviseRequest"
status = "active"
milestone = "M0"
"#;
        let doc = parse_toml(src).expect("parse");
        let err = load_refusals(&doc, Milestone::M0).expect_err("exit on refusal row forbidden");
        assert!(matches!(err, RegistryError::ForbiddenField { .. }));
    }

    fn load_repo_lane_sink_raw() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../registries/lane_sink_matrix.toml");
        std::fs::read_to_string(&path).expect("read registries/lane_sink_matrix.toml")
    }

    #[test]
    fn lane_sink_matrix_loads_all_224_cells_and_verifies_invariants() {
        let raw = load_repo_lane_sink_raw();
        let doc = parse_toml(&raw).expect("parse lane_sink_matrix.toml");
        let meta = load_meta(&doc).expect("load [meta]");
        assert_eq!(meta.schema, "fdcare.lane_sink_matrix/1");
        assert_eq!(meta.edit, EditMode::Curated);
        assert_eq!(
            meta.digest,
            Some(canonical_digest(&doc)),
            "[meta].digest must match canonical BLAKE3 digest"
        );

        let matrix = load_lane_sink_matrix(&doc, Milestone::M0).expect("load 224-cell matrix");
        assert_eq!(matrix.len(), LANE_SINK_CELL_COUNT);
        assert!(!matrix.is_empty());

        // App. H.9 verbatim examples.
        assert_eq!(
            matrix.evaluate(
                LaneClass::LSup,
                SinkKind::Fixture,
                DataEncoding::Raw,
                DataPath::Read,
            ),
            LaneSinkDecision::Forbidden {
                cell_id: "cell-L-SUP-fixture-raw-read".to_owned(),
                refusal_code: 255,
                plan_gap: false,
            }
        );
        assert_eq!(
            matrix.evaluate(
                LaneClass::LCore,
                SinkKind::AgentContext,
                DataEncoding::Derived,
                DataPath::Read,
            ),
            LaneSinkDecision::Allowed {
                cell_id: "cell-L-CORE-agent_context-derived-read".to_owned(),
                positive_control: "pc-L-CORE-agent_context-derived-read".to_owned(),
            }
        );

        // Hard safety invariants across all 224 cells.
        for key in LaneSinkKey::all_keys() {
            let cell = matrix.get(key).expect("every key present");
            if key.class.is_unconditionally_forbidden() {
                assert_eq!(cell.verdict, CellVerdict::Forbidden, "key {key}");
            }
            if key.class == LaneClass::LSup && key.encoding == DataEncoding::Raw {
                assert_eq!(cell.verdict, CellVerdict::Forbidden);
                assert_eq!(cell.refusal, Some(255));
            }
            if key.sink.is_external_distribution() {
                assert_eq!(cell.verdict, CellVerdict::Forbidden, "ODR-07 key {key}");
            }
            if cell.plan_gap {
                assert_eq!(cell.verdict, CellVerdict::Forbidden, "gap cell {key}");
                assert!(cell.gap_note.is_some());
            }
        }

        // Every positive control evaluates to Allowed.
        let mut pc_count = 0usize;
        for pc in matrix.positive_controls() {
            pc_count += 1;
            assert!(!pc.synthetic_payload.is_empty());
            assert_eq!(
                matrix.evaluate(pc.key.class, pc.key.sink, pc.key.encoding, pc.key.path),
                LaneSinkDecision::Allowed {
                    cell_id: pc.key.canonical_cell_id(),
                    positive_control: pc.id.clone(),
                }
            );
            assert_eq!(matrix.positive_control(&pc.id), Some(pc));
        }

        let hist = matrix.histogram();
        assert_eq!(hist.total_cells, 224);
        assert_eq!(hist.allowed_cells, pc_count);
        assert_eq!(hist.allowed_cells + hist.forbidden_cells, 224);
        assert_eq!(hist.plan_gap_cells, matrix.gap_cells().len());
        assert_eq!(hist.by_class.len(), 7);
        assert_eq!(hist.by_sink.len(), 8);
        assert_eq!(hist.by_encoding.len(), 2);
        assert_eq!(hist.by_path.len(), 2);
        for cls in LaneClass::ALL {
            assert_eq!(hist.by_class[&cls].total(), 32);
        }
        for sink in SinkKind::ALL {
            assert_eq!(hist.by_sink[&sink].total(), 28);
        }

        // Bridge from rights::LicenceLane.
        assert_eq!(
            LaneClass::from_licence_lane(crate::rights::LicenceLane::CoreT0T1),
            LaneClass::LCore
        );
        assert_eq!(
            LaneClass::from_licence_lane(crate::rights::LicenceLane::OdblT1Sa),
            LaneClass::LOdbl
        );
        assert_eq!(
            LaneClass::from_licence_lane(crate::rights::LicenceLane::WonderSuppressed),
            LaneClass::LSup
        );
        assert_eq!(
            LaneClass::from_licence_lane(crate::rights::LicenceLane::InternalT2),
            LaneClass::LInt
        );
    }

    #[test]
    fn lane_sink_matrix_rejects_missing_duplicate_unknown_and_safety_violations() {
        let raw = load_repo_lane_sink_raw();
        let base_doc = parse_toml(&raw).expect("parse base");

        // 1. Missing cell (223 rows) -> refused.
        let mut missing_doc = base_doc.clone();
        if let Some(TomlValue::Array(cells)) = missing_doc.root.get_mut("cell") {
            cells.pop();
        }
        let err = load_lane_sink_matrix(&missing_doc, Milestone::M0)
            .expect_err("223 cells must be rejected");
        assert!(matches!(err, RegistryError::InvalidValue { ref field, .. } if field == "cell"));

        // 2. Duplicate cell -> refused.
        let mut dup_doc = base_doc.clone();
        if let Some(TomlValue::Array(cells)) = dup_doc.root.get_mut("cell") {
            let first = cells[0].clone();
            cells.push(first);
        }
        let err = load_lane_sink_matrix(&dup_doc, Milestone::M0)
            .expect_err("duplicate key must be rejected");
        assert!(matches!(err, RegistryError::InvalidValue { ref field, .. } if field == "key"));

        // 3. Unknown class/sink/verdict label -> refused.
        let mut unknown_doc = base_doc.clone();
        if let Some(TomlValue::Array(cells)) = unknown_doc.root.get_mut("cell")
            && let TomlValue::Table(tbl) = &mut cells[0]
        {
            tbl.insert("class".to_owned(), TomlValue::Str("L-UNKNOWN".to_owned()));
        }
        let err = load_lane_sink_matrix(&unknown_doc, Milestone::M0)
            .expect_err("unknown class must be rejected");
        assert!(matches!(err, RegistryError::InvalidValue { ref field, .. } if field == "class"));

        // 4. Allowed L-BAN cell -> refused.
        let mut lban_doc = base_doc.clone();
        if let Some(TomlValue::Array(cells)) = lban_doc.root.get_mut("cell") {
            for item in cells.iter_mut() {
                if let TomlValue::Table(tbl) = item
                    && tbl.get("class").and_then(TomlValue::as_str) == Some("L-BAN")
                {
                    tbl.insert("verdict".to_owned(), TomlValue::Str("allowed".to_owned()));
                    tbl.remove("refusal");
                    tbl.insert(
                        "positive_control".to_owned(),
                        TomlValue::Str("pc-L-CORE-agent_context-derived-read".to_owned()),
                    );
                    break;
                }
            }
        }
        let err = load_lane_sink_matrix(&lban_doc, Milestone::M0)
            .expect_err("allowed L-BAN must be rejected");
        assert!(matches!(err, RegistryError::InvalidValue { ref field, .. } if field == "verdict"));

        // 5. Allowed L-SUP raw cell -> refused.
        let mut lsup_doc = base_doc.clone();
        if let Some(TomlValue::Array(cells)) = lsup_doc.root.get_mut("cell") {
            for item in cells.iter_mut() {
                if let TomlValue::Table(tbl) = item
                    && tbl.get("class").and_then(TomlValue::as_str) == Some("L-SUP")
                    && tbl.get("encoding").and_then(TomlValue::as_str) == Some("raw")
                {
                    tbl.insert("verdict".to_owned(), TomlValue::Str("allowed".to_owned()));
                    tbl.remove("refusal");
                    tbl.insert(
                        "positive_control".to_owned(),
                        TomlValue::Str("pc-L-CORE-agent_context-derived-read".to_owned()),
                    );
                    break;
                }
            }
        }
        let err = load_lane_sink_matrix(&lsup_doc, Milestone::M0)
            .expect_err("allowed L-SUP raw must be rejected");
        assert!(matches!(err, RegistryError::InvalidValue { ref field, .. } if field == "verdict"));

        // 6. Plan gap defaulted to allowed -> refused.
        let mut gap_doc = base_doc;
        if let Some(TomlValue::Array(cells)) = gap_doc.root.get_mut("cell") {
            for item in cells.iter_mut() {
                if let TomlValue::Table(tbl) = item
                    && tbl.get("plan_gap").and_then(TomlValue::as_bool) == Some(true)
                {
                    tbl.insert("verdict".to_owned(), TomlValue::Str("allowed".to_owned()));
                    tbl.remove("refusal");
                    tbl.insert(
                        "positive_control".to_owned(),
                        TomlValue::Str("pc-L-CORE-agent_context-derived-read".to_owned()),
                    );
                    break;
                }
            }
        }
        let err = load_lane_sink_matrix(&gap_doc, Milestone::M0)
            .expect_err("plan_gap=true with verdict=allowed must be rejected");
        assert!(matches!(err, RegistryError::InvalidValue { ref field, .. } if field == "verdict"));
    }
}
