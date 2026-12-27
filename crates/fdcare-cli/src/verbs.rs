//! `FMT-VERBS-1` single-source-of-truth CLI verb registry, resolver, completion generator,
//! help renderer, MCP tool-projection manifest, and bounded decoder fuzzer (`fdcare-cli::verbs`,
//! layer `U`; plan §28.4, §28.7, §28.11, §28.13, App. H.2; `BD-055`, `GATE-PARITY-DC-01`).
//!
//! # Hard Program Rules
//!
//! - Zero hand-kept verb list anywhere in CLI dispatch, shell completions, robot-docs, or MCP
//!   projection: every surface artifact regenerates directly from `registries/verbs.toml`.
//! - Reserved human acts (`registries/reserved_acts.toml`, `INV-P8`) are unrepresentable as agent
//!   actions: `action_class` never names a reserved act, and `prepares_for` is restricted strictly
//!   to `kind = "prepare"` rows targeting a valid reserved act ID.
//! - Real deployment lane (`worlds` containing `"real"`) is closed (`FDCARE-REF-325`).
//! - Zero `fdcare-mcp` crate at M0 (`GATE-SCOPE-01`); instead validate all `VerbRow.mcp` rules
//!   (`admin`/`attest`/`commit`/override/licence/issuer excluded, `<= 7` tools per cluster, `<= 40`
//!   in default profile) and emit the deterministic `mcp_projection.json` manifest.
//! - Every `--help` stays `< 80` lines and ends with the exact 4-line `AGENT/AUTOMATION` footer.
//! - `#![forbid(unsafe_code)]`, zero external dependencies beyond workspace `fdcare-*` crates.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use fdcare_core::ids::Digest32;
use fdcare_core::refusal::{CommandTemplate, PINNED_VERBS_TOML as CORE_PINNED_VERBS_TOML};
use fdcare_core::registry::{
    Milestone, RowStatus, TomlDocument, TomlValue, canonical_digest, load_meta, parse_toml,
    row_is_compiled,
};

/// Current `FMT-VERBS-1` schema identifier (App. H.2, §28.4).
pub const FMT_VERBS_1_SCHEMA: &str = "fdcare.verbs/1";

/// Current `FMT-VERBS-1` format identifier (App. K.2).
pub const FMT_VERBS_1_FORMAT: &str = "FMT-VERBS-1";

/// N-1 compatibility schema identifier (`ADR-LEDGER-03`).
pub const FMT_VERBS_0_SCHEMA: &str = "fdcare.verbs/0";

/// N-1 compatibility format identifier (`ADR-LEDGER-03`).
pub const FMT_VERBS_0_FORMAT: &str = "FMT-VERBS-0";

/// Canonical `FMT-VERBS-1` schema signature hashed into `schema_digest` (`golden:formats-m0`).
pub const FMT_VERBS_1_SCHEMA_SIGNATURE: &str = "FMT-VERBS-1(meta.schema=fdcare.verbs/1,digest,[[verb]]:id,name,aliases,cluster,milestone,kind,action_class,worlds,input_schema,output_schema,id_discovery,latency,default_timeout_s,pagination,batch_stdin,refusals,exits,idempotency,dry_run,confirm_digest,grant_flags,args,flags,summary,examples,mistakes,dont,next_action,prepares_for,mcp,bead,status)";

/// Bounded maximum input size accepted by the `FMT-VERBS-1` TOML decoder (1 MiB).
pub const MAX_VERBS_TOML_BYTES: usize = 1_048_576;

/// Maximum MCP tools allowed in any single cluster in the default profile (§28.4, App. H.2).
pub const MCP_MAX_TOOLS_PER_CLUSTER: usize = 7;

/// Maximum total MCP tools allowed in the default profile (§28.4, App. H.2).
pub const MCP_MAX_DEFAULT_PROFILE_TOOLS: usize = 40;

/// Maximum permitted line count for `robot-docs guide` and every `--help` output (`< 80` lines).
pub const HELP_MAX_LINES: usize = 79;

/// Supported shell completion targets (`fdcare completions <shell>`).
pub const SUPPORTED_COMPLETION_SHELLS: [&str; 3] = ["bash", "zsh", "fish"];

/// Exact 4-line `AGENT/AUTOMATION` footer required on root `--help`, every per-verb `--help`, and
/// `robot-docs guide` (§28.5, §28.11).
pub const AGENT_AUTOMATION_FOOTER_LINES: [&str; 4] = [
    "AGENT/AUTOMATION:",
    "  Always pass --json for sealed FMT-ENV-1 output (no TTY prompts, paging, or ANSI).",
    "  Check exit code (0 ok, 2 usage, 3..9 refusal families; never 1) & refusal.fix_cmd.",
    "  Discover surface via `fdcare robot-docs guide` and `fdcare why <code>`.",
];

/// Pinned workspace `registries/verbs.toml` text compiled into `fdcare`.
pub const PINNED_VERBS_TOML: &str = CORE_PINNED_VERBS_TOML;

/// Pinned workspace `registries/reserved_acts.toml` text compiled into `fdcare`.
pub const PINNED_RESERVED_ACTS_TOML: &str = include_str!("../../../registries/reserved_acts.toml");

/// Pinned workspace `registries/no_claim_words.toml` text compiled into `fdcare`.
pub const PINNED_NO_CLAIM_WORDS_TOML: &str =
    include_str!("../../../registries/no_claim_words.toml");

/// Pinned workspace `registries/interlocks.toml` text compiled into `fdcare`.
pub const PINNED_INTERLOCKS_TOML: &str = include_str!("../../../registries/interlocks.toml");

/// Pinned workspace `registries/allowlist.toml` text compiled into `fdcare`.
pub const PINNED_ALLOWLIST_TOML: &str = include_str!("../../../registries/allowlist.toml");

/// Pinned workspace `registries/formats.toml` text compiled into `fdcare`.
pub const PINNED_FORMATS_TOML: &str = include_str!("../../../registries/formats.toml");

/// Global flags accepted on every verb invocation (§28.11).
pub const GLOBAL_CLI_FLAGS: [&str; 4] = ["--json", "--world", "-h", "--help"];

/// Compute the deterministic BLAKE3 schema digest for `FMT-VERBS-1`.
#[must_use]
pub fn fmt_verbs_1_schema_digest() -> String {
    Digest32::blake3(FMT_VERBS_1_SCHEMA_SIGNATURE.as_bytes()).to_hex()
}

/// Verb execution kind (§28.4, App. H.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VerbKind {
    Read,
    Explain,
    Plan,
    Prepare,
    Execute,
    Advise,
    Commit,
    Admin,
    Attest,
}

impl VerbKind {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "read" => Some(Self::Read),
            "explain" => Some(Self::Explain),
            "plan" => Some(Self::Plan),
            "prepare" => Some(Self::Prepare),
            "execute" => Some(Self::Execute),
            "advise" => Some(Self::Advise),
            "commit" => Some(Self::Commit),
            "admin" => Some(Self::Admin),
            "attest" => Some(Self::Attest),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Explain => "explain",
            Self::Plan => "plan",
            Self::Prepare => "prepare",
            Self::Execute => "execute",
            Self::Advise => "advise",
            Self::Commit => "commit",
            Self::Admin => "admin",
            Self::Attest => "attest",
        }
    }

    /// Returns `true` if this verb kind mutates state or requires authority beyond read/explain/plan.
    /// Edit-distance-1 `fix_cmd` suggestions on `346` only propose non-mutating verbs (§28.7).
    #[must_use]
    pub const fn is_mutating(self) -> bool {
        !matches!(self, Self::Read | Self::Explain | Self::Plan)
    }

    /// Returns `true` if this verb kind is unconditionally excluded from MCP projection (ADR-SURF-02).
    #[must_use]
    pub const fn is_mcp_forbidden(self) -> bool {
        matches!(self, Self::Admin | Self::Attest | Self::Commit)
    }
}

/// Verb latency class (§28.4, App. H.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LatencyClass {
    Instant,
    Interactive,
    AsyncJob,
    Batch,
}

impl LatencyClass {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "instant" => Some(Self::Instant),
            "interactive" => Some(Self::Interactive),
            "async_job" => Some(Self::AsyncJob),
            "batch" => Some(Self::Batch),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Instant => "instant",
            Self::Interactive => "interactive",
            Self::AsyncJob => "async_job",
            Self::Batch => "batch",
        }
    }
}

/// Verb idempotency contract (§28.4, App. H.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IdempotencyRule {
    NaturallyIdempotent,
    OccurrenceKey,
    NotIdempotent,
}

impl IdempotencyRule {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "naturally_idempotent" => Some(Self::NaturallyIdempotent),
            "occurrence_key" => Some(Self::OccurrenceKey),
            "not_idempotent" => Some(Self::NotIdempotent),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NaturallyIdempotent => "naturally_idempotent",
            Self::OccurrenceKey => "occurrence_key",
            Self::NotIdempotent => "not_idempotent",
        }
    }
}

/// Verb dry-run posture (§28.4, App. H.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DryRunMode {
    None,
    Supported,
    Required,
}

impl DryRunMode {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "none" => Some(Self::None),
            "supported" => Some(Self::Supported),
            "required" => Some(Self::Required),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Supported => "supported",
            Self::Required => "required",
        }
    }
}

/// MCP profile tier (§28.4, ADR-SURF-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum McpProfile {
    Default,
    Extended,
}

impl McpProfile {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "default" => Some(Self::Default),
            "extended" => Some(Self::Extended),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Extended => "extended",
        }
    }
}

/// MCP projection rule on a `VerbRow` (§28.4, App. H.2, ADR-SURF-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpProjection {
    Projected {
        cluster: String,
        profile: McpProfile,
    },
    Excluded {
        reason: String,
    },
}

/// Typed `id_discovery` pointer mapping an argument name to the non-mutating command that lists
/// valid opaque IDs (§28.4, §28.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdDiscoveryRule {
    pub arg: String,
    pub command: String,
}

/// Canonical domain handle kinds (§28.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Handle {
    World,
    Case,
    Unit,
    Packet,
    Claim,
    Edition,
    Run,
    Tape,
    Cell,
    Batch,
    Receipt,
    License,
    Facility,
    Quote,
    Trust,
    Hold,
    Policy,
}

impl Handle {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "world" => Some(Self::World),
            "case" => Some(Self::Case),
            "unit" => Some(Self::Unit),
            "packet" => Some(Self::Packet),
            "claim" => Some(Self::Claim),
            "edition" => Some(Self::Edition),
            "run" => Some(Self::Run),
            "tape" => Some(Self::Tape),
            "cell" => Some(Self::Cell),
            "batch" => Some(Self::Batch),
            "receipt" => Some(Self::Receipt),
            "license" | "licence" => Some(Self::License),
            "facility" => Some(Self::Facility),
            "quote" => Some(Self::Quote),
            "trust" => Some(Self::Trust),
            "hold" => Some(Self::Hold),
            "policy" => Some(Self::Policy),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::Case => "case",
            Self::Unit => "unit",
            Self::Packet => "packet",
            Self::Claim => "claim",
            Self::Edition => "edition",
            Self::Run => "run",
            Self::Tape => "tape",
            Self::Cell => "cell",
            Self::Batch => "batch",
            Self::Receipt => "receipt",
            Self::License => "license",
            Self::Facility => "facility",
            Self::Quote => "quote",
            Self::Trust => "trust",
            Self::Hold => "hold",
            Self::Policy => "policy",
        }
    }
}

/// Full `FMT-VERBS-1` verb metadata row (App. H.2, §28.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbRow {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub cluster: String,
    pub milestone: Milestone,
    pub kind: VerbKind,
    pub action_class: String,
    pub worlds: Vec<String>,
    pub input_schema: String,
    pub output_schema: String,
    pub id_discovery: Vec<IdDiscoveryRule>,
    pub latency: LatencyClass,
    pub default_timeout_s: u32,
    pub pagination: bool,
    pub batch_stdin: bool,
    pub refusals: Vec<u16>,
    pub exits: Vec<u8>,
    pub idempotency: IdempotencyRule,
    pub dry_run: DryRunMode,
    pub confirm_digest: bool,
    pub grant_flags: Vec<String>,
    pub args: Vec<String>,
    pub flags: Vec<String>,
    pub summary: String,
    pub examples: Vec<String>,
    pub mistakes: Vec<String>,
    pub dont: Vec<String>,
    pub next_action: Option<String>,
    pub prepares_for: Option<String>,
    pub mcp: McpProjection,
    pub bead: String,
    pub status: RowStatus,
}

impl VerbRow {
    /// Returns the whitespace-split command tokens of the canonical verb name.
    #[must_use]
    pub fn name_tokens(&self) -> Vec<&str> {
        self.name.split_whitespace().collect()
    }

    /// Returns `true` if this row is compiled active at `active_milestone`.
    #[must_use]
    pub fn is_active_at(&self, active_milestone: Milestone) -> bool {
        row_is_compiled(self.status, self.milestone, active_milestone)
    }

    /// Returns the canonical MCP tool name (`"world list"` -> `"fdcare.world.list"`).
    #[must_use]
    pub fn mcp_tool_name(&self) -> String {
        format!("fdcare.{}", self.name.replace([' ', '-'], "_"))
    }

    /// Returns all valid flags for this verb (union of declared `flags` and global flags).
    #[must_use]
    pub fn all_valid_flags(&self) -> BTreeSet<String> {
        let mut set: BTreeSet<String> = GLOBAL_CLI_FLAGS.iter().map(|s| (*s).to_owned()).collect();
        for f in &self.flags {
            set.insert(f.clone());
        }
        for g in &self.grant_flags {
            set.insert(g.clone());
        }
        set
    }
}

/// Options controlling `FMT-VERBS-1` registry loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerbLoadOptions {
    pub active_milestone: Milestone,
    pub verify_digest: bool,
    pub allow_n_minus_1: bool,
}

impl Default for VerbLoadOptions {
    fn default() -> Self {
        Self {
            active_milestone: Milestone::M0,
            verify_digest: true,
            allow_n_minus_1: false,
        }
    }
}

/// Structured error produced while parsing or validating `FMT-VERBS-1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbRegistryError {
    pub refusal_code: u16,
    pub rule: &'static str,
    pub context: String,
    pub detail: String,
}

impl VerbRegistryError {
    fn new(
        refusal_code: u16,
        rule: &'static str,
        context: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            refusal_code,
            rule,
            context: context.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for VerbRegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} [{}] {}: {}",
            self.refusal_code, self.rule, self.context, self.detail
        )
    }
}

impl std::error::Error for VerbRegistryError {}

/// Result of resolving positional CLI tokens against `VerbRegistry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerbResolution<'a> {
    /// Matched an active verb admitted at the active milestone.
    Active {
        row: &'a VerbRow,
        matched_alias: Option<String>,
        rest: Vec<String>,
    },
    /// Matched a verb declared for a later milestone (`milestone > active_milestone`) -> `524`.
    AboveMilestone {
        row: &'a VerbRow,
        matched_alias: Option<String>,
        rest: Vec<String>,
    },
    /// Matched a `status = "proposed"` verb not yet flipped active -> `524`.
    ProposedNotActive {
        row: &'a VerbRow,
        matched_alias: Option<String>,
        rest: Vec<String>,
    },
    /// Matched a tombstoned verb -> `524`.
    Tombstoned {
        row: &'a VerbRow,
        matched_alias: Option<String>,
    },
    /// Unknown verb -> `346` with optional edit-distance-1 non-mutating suggestion or `id_discovery`.
    Unknown {
        query: String,
        suggestion_cmd: Option<CommandTemplate>,
        id_discovery_cmd: CommandTemplate,
    },
}

/// Result of validating a CLI flag against a verb's declared flags + global flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagCheck {
    Valid,
    Unknown {
        flag: String,
        suggestion: Option<String>,
        valid_flags: Vec<String>,
    },
}

/// Error returned when `fdcare completions <shell>` receives an unsupported shell name (`346`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionShellError {
    pub shell: String,
    pub suggestion: Option<String>,
    pub fix_cmd: CommandTemplate,
}

/// How [`VerbRegistry::active_verb_listing`] laid out the active verbs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerbListing {
    /// One line per verb: its name, summary and aliases.
    PerVerb,
    /// One line per `cluster`, naming each of its verbs and their aliases in full.
    ByCluster,
}

/// Compiled `FMT-VERBS-1` registry holding all rows (for `GATE-REG-01` `fix_cmd` parsing and `524`
/// gating) plus the active milestone index driving CLI dispatch, completions, robot-docs, and MCP
/// projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbRegistry {
    active_milestone: Milestone,
    digest: String,
    used_n_minus_1: bool,
    rows: Vec<VerbRow>,
    /// Longest-first `(token_sequence, row_idx, alias_if_alias)` dispatch table.
    token_index: Vec<(Vec<String>, usize, Option<String>)>,
}

static EMBEDDED_VERBS_M0: OnceLock<VerbRegistry> = OnceLock::new();

impl VerbRegistry {
    /// Load and validate the embedded M0 `registries/verbs.toml` once per process.
    ///
    /// # Panics
    ///
    /// Panics only if the compiled-in workspace `registries/verbs.toml` is malformed (caught by CI
    /// and `GATE-PARITY-DC-01`).
    #[must_use]
    pub fn embedded_m0() -> &'static Self {
        EMBEDDED_VERBS_M0.get_or_init(|| {
            let active_codes =
                extract_active_refusal_codes(fdcare_core::refusal::PINNED_REFUSALS_TOML)
                    .expect("pinned refusals.toml valid");
            let reserved_acts = extract_reserved_act_ids(PINNED_RESERVED_ACTS_TOML)
                .expect("pinned reserved_acts.toml valid");
            Self::from_toml(
                PINNED_VERBS_TOML,
                Some(&reserved_acts),
                Some(&active_codes),
                VerbLoadOptions::default(),
            )
            .expect("embedded M0 registries/verbs.toml must satisfy FMT-VERBS-1")
        })
    }

    /// Load from an explicit registries directory when `dir` is `Some` and contains valid
    /// `verbs.toml` (falling back to embedded M0 when absent).
    #[must_use]
    pub fn from_dir_or_embedded(dir: Option<&Path>) -> Self {
        dir.and_then(|dir| Self::from_dir(dir).ok())
            .unwrap_or_else(|| Self::embedded_m0().clone())
    }

    /// Load `verbs.toml` of `dir` against the reserved acts and refusals beside it. The directory
    /// can reserve more acts than the embedded list, never fewer.
    pub fn from_dir(dir: &Path) -> Result<Self, VerbRegistryError> {
        let unusable = |file: &str, detail: String| {
            VerbRegistryError::new(
                526,
                "fmt-verbs-1.read",
                format!("registries/{file}"),
                detail,
            )
        };
        let verbs_raw = fs::read_to_string(dir.join("verbs.toml"))
            .map_err(|e| unusable("verbs.toml", e.to_string()))?;
        let reserved_raw = fs::read_to_string(dir.join("reserved_acts.toml"))
            .unwrap_or_else(|_| PINNED_RESERVED_ACTS_TOML.to_owned());
        let refusals_raw = fs::read_to_string(dir.join("refusals.toml"))
            .unwrap_or_else(|_| fdcare_core::refusal::PINNED_REFUSALS_TOML.to_owned());
        let mut reserved_acts = extract_reserved_act_ids(&reserved_raw)
            .map_err(|e| unusable("reserved_acts.toml", e))?;
        reserved_acts.extend(
            extract_reserved_act_ids(PINNED_RESERVED_ACTS_TOML)
                .expect("pinned reserved_acts.toml valid"),
        );
        let active_codes = extract_active_refusal_codes(&refusals_raw)
            .map_err(|e| unusable("refusals.toml", e))?;
        Self::from_toml(
            &verbs_raw,
            Some(&reserved_acts),
            Some(&active_codes),
            VerbLoadOptions::default(),
        )
    }

    /// Parse and strictly validate a `FMT-VERBS-1` (or N-1 `FMT-VERBS-0` when permitted) document.
    pub fn from_toml(
        raw: &str,
        reserved_acts: Option<&BTreeSet<String>>,
        active_refusal_codes: Option<&BTreeSet<u16>>,
        opts: VerbLoadOptions,
    ) -> Result<Self, VerbRegistryError> {
        if raw.len() > MAX_VERBS_TOML_BYTES {
            return Err(VerbRegistryError::new(
                248,
                "fmt-verbs-1.size_cap",
                "registries/verbs.toml",
                format!(
                    "input length {} exceeds MAX_VERBS_TOML_BYTES ({MAX_VERBS_TOML_BYTES})",
                    raw.len()
                ),
            ));
        }

        let doc = parse_toml(raw).map_err(|e| {
            VerbRegistryError::new(
                248,
                "fmt-verbs-1.parse",
                "registries/verbs.toml",
                e.to_string(),
            )
        })?;
        let meta = load_meta(&doc).map_err(|e| {
            VerbRegistryError::new(
                526,
                "fmt-verbs-1.meta",
                "registries/verbs.toml",
                e.to_string(),
            )
        })?;

        let used_n_minus_1 = if meta.schema == FMT_VERBS_0_SCHEMA
            && meta.format.as_deref() == Some(FMT_VERBS_0_FORMAT)
            && opts.allow_n_minus_1
        {
            true
        } else if meta.schema == FMT_VERBS_1_SCHEMA
            && meta.format.as_deref() == Some(FMT_VERBS_1_FORMAT)
        {
            false
        } else {
            return Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.version",
                "[meta]",
                format!(
                    "unsupported schema='{}' format='{:?}' (expected '{}' / '{}')",
                    meta.schema, meta.format, FMT_VERBS_1_SCHEMA, FMT_VERBS_1_FORMAT
                ),
            ));
        };

        let computed_digest = canonical_digest(&doc).to_hex();
        if opts.verify_digest {
            let recorded = meta.digest.map(|d| d.to_hex());
            if recorded.as_deref() != Some(computed_digest.as_str()) {
                return Err(VerbRegistryError::new(
                    235,
                    "fmt-verbs-1.digest",
                    "[meta].digest",
                    format!(
                        "verbs.toml [meta].digest mismatch: recorded={recorded:?} computed={computed_digest}"
                    ),
                ));
            }
        }

        let arr = doc
            .get("verb")
            .and_then(TomlValue::as_array)
            .ok_or_else(|| {
                VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.rows",
                    "registries/verbs.toml",
                    "missing [[verb]] array",
                )
            })?;
        if arr.is_empty() {
            return Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.rows",
                "registries/verbs.toml",
                "[[verb]] array must contain at least one row",
            ));
        }

        let mut rows = Vec::with_capacity(arr.len());
        let mut seen_ids = BTreeSet::new();
        let mut seen_names = BTreeSet::new();

        for (idx, item) in arr.iter().enumerate() {
            let ctx = format!("verb[{idx}]");
            let tbl = item.as_table().ok_or_else(|| {
                VerbRegistryError::new(526, "fmt-verbs-1.row_type", &ctx, "row must be a table")
            })?;
            let row = parse_verb_row(tbl, &ctx, used_n_minus_1)?;

            if !seen_ids.insert(row.id.clone()) {
                return Err(VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.dup_id",
                    &ctx,
                    format!("duplicate verb id '{}'", row.id),
                ));
            }
            if !seen_names.insert(row.name.clone()) {
                return Err(VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.dup_name",
                    &ctx,
                    format!("duplicate verb name '{}'", row.name),
                ));
            }
            for alias in &row.aliases {
                if !seen_names.insert(alias.clone()) {
                    return Err(VerbRegistryError::new(
                        526,
                        "fmt-verbs-1.dup_alias",
                        &ctx,
                        format!("alias '{alias}' collides with another verb name or alias"),
                    ));
                }
            }

            validate_verb_invariants(&row, reserved_acts, active_refusal_codes)?;
            rows.push(row);
        }

        // Enforce ADR-SURF-02 / App. H.2 MCP profile caps on active rows at `active_milestone`.
        validate_mcp_profile_caps(&rows, opts.active_milestone)?;

        // Build deterministic longest-prefix-first token index across ALL rows (active & proposed).
        let mut token_index: Vec<(Vec<String>, usize, Option<String>)> = Vec::new();
        for (idx, row) in rows.iter().enumerate() {
            let canonical_tokens: Vec<String> =
                row.name.split_whitespace().map(str::to_owned).collect();
            token_index.push((canonical_tokens, idx, None));
            for alias in &row.aliases {
                let alias_tokens: Vec<String> =
                    alias.split_whitespace().map(str::to_owned).collect();
                token_index.push((alias_tokens, idx, Some(alias.clone())));
            }
        }
        // Longest token sequence first, then lexicographic for full determinism.
        token_index.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));

        Ok(Self {
            active_milestone: opts.active_milestone,
            digest: computed_digest,
            used_n_minus_1,
            rows,
            token_index,
        })
    }

    #[must_use]
    pub const fn active_milestone(&self) -> Milestone {
        self.active_milestone
    }

    #[must_use]
    pub fn digest(&self) -> &str {
        &self.digest
    }

    #[must_use]
    pub const fn used_n_minus_1(&self) -> bool {
        self.used_n_minus_1
    }

    #[must_use]
    pub fn all_rows(&self) -> &[VerbRow] {
        &self.rows
    }

    /// Return all active rows admitted at `self.active_milestone` in registry order.
    #[must_use]
    pub fn active_rows(&self) -> Vec<&VerbRow> {
        self.rows
            .iter()
            .filter(|r| r.is_active_at(self.active_milestone))
            .collect()
    }

    /// Return the canonical set of active verb names admitted at `self.active_milestone`.
    #[must_use]
    pub fn active_verb_names(&self) -> BTreeSet<String> {
        self.active_rows()
            .into_iter()
            .map(|r| r.name.clone())
            .collect()
    }

    /// Lookup a verb row by canonical name or registered alias (across all statuses/milestones).
    #[must_use]
    pub fn by_name(&self, name: &str) -> Option<&VerbRow> {
        let norm = name.split_whitespace().collect::<Vec<_>>().join(" ");
        self.rows
            .iter()
            .find(|r| r.name == norm || r.aliases.iter().any(|a| a == &norm))
    }

    /// Lookup an active verb row by its `id` (e.g. `"verb-why"`).
    #[must_use]
    pub fn active_by_id(&self, id: &str) -> Option<&VerbRow> {
        self.rows
            .iter()
            .find(|r| r.id == id && r.is_active_at(self.active_milestone))
    }

    /// Resolve positional CLI arguments against `verbs.toml` (longest-prefix match across canonical
    /// names and aliases, enforcing milestone and status allowlist gates).
    #[must_use]
    pub fn resolve_invocation(&self, positional: &[String]) -> VerbResolution<'_> {
        for (tokens, row_idx, alias) in &self.token_index {
            if positional.len() >= tokens.len()
                && positional[..tokens.len()]
                    .iter()
                    .zip(tokens.iter())
                    .all(|(a, b)| a == b)
            {
                let row = &self.rows[*row_idx];
                let rest = positional[tokens.len()..].to_vec();
                return match row.status {
                    RowStatus::Tombstoned => VerbResolution::Tombstoned {
                        row,
                        matched_alias: alias.clone(),
                    },
                    RowStatus::Proposed => {
                        if row.milestone > self.active_milestone {
                            VerbResolution::AboveMilestone {
                                row,
                                matched_alias: alias.clone(),
                                rest,
                            }
                        } else {
                            VerbResolution::ProposedNotActive {
                                row,
                                matched_alias: alias.clone(),
                                rest,
                            }
                        }
                    }
                    RowStatus::Active => {
                        if row.milestone > self.active_milestone {
                            VerbResolution::AboveMilestone {
                                row,
                                matched_alias: alias.clone(),
                                rest,
                            }
                        } else {
                            VerbResolution::Active {
                                row,
                                matched_alias: alias.clone(),
                                rest,
                            }
                        }
                    }
                };
            }
        }

        // Check if positional starts with an off-allowlist verb namespace prefix (e.g. `act attest ...`
        // matching M2 `act attest publish-price-list` when no active verb shares that prefix).
        if let Some(first) = positional.first() {
            let has_active_prefix = self.active_rows().iter().any(|r| {
                r.name
                    .split_whitespace()
                    .next()
                    .is_some_and(|tok| tok == first)
                    || r.aliases
                        .iter()
                        .any(|a| a.split_whitespace().next().is_some_and(|tok| tok == first))
            });
            if !has_active_prefix {
                let mut best_match: Option<(usize, usize)> = None;
                for (tokens, row_idx, _) in &self.token_index {
                    let shared = positional
                        .iter()
                        .zip(tokens.iter())
                        .take_while(|(a, b)| a == b)
                        .count();
                    if shared >= 1 {
                        match best_match {
                            None => best_match = Some((shared, *row_idx)),
                            Some((prev_s, _)) if shared > prev_s => {
                                best_match = Some((shared, *row_idx))
                            }
                            _ => {}
                        }
                    }
                }
                if let Some((shared, row_idx)) = best_match {
                    let row = &self.rows[row_idx];
                    let rest = positional[shared..].to_vec();
                    return if row.milestone > self.active_milestone {
                        VerbResolution::AboveMilestone {
                            row,
                            matched_alias: None,
                            rest,
                        }
                    } else {
                        VerbResolution::ProposedNotActive {
                            row,
                            matched_alias: None,
                            rest,
                        }
                    };
                }
            }
        }

        // Unknown verb: attempt edit-distance-1 suggestion over active NON-MUTATING verbs (§28.7).
        let query = positional.join(" ");
        let first_word = positional.first().map_or("", String::as_str);
        let first_two = if positional.len() >= 2 {
            format!("{} {}", positional[0], positional[1])
        } else {
            first_word.to_owned()
        };

        let non_mutating_candidates: Vec<&str> = self
            .active_rows()
            .into_iter()
            .filter(|r| !r.kind.is_mutating())
            .flat_map(|r| {
                std::iter::once(r.name.as_str()).chain(r.aliases.iter().map(String::as_str))
            })
            .collect();

        let suggested_name =
            suggest_edit_distance_1(&first_two, non_mutating_candidates.iter().copied()).or_else(
                || suggest_edit_distance_1(first_word, non_mutating_candidates.iter().copied()),
            );

        let suggestion_cmd = suggested_name.map(|matched| {
            let canonical = self
                .by_name(matched)
                .map_or(matched, |row| row.name.as_str());
            fdcare_cmd(canonical, Vec::new())
        });

        VerbResolution::Unknown {
            query,
            suggestion_cmd,
            id_discovery_cmd: fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
        }
    }

    /// Validate a CLI flag against global flags and the resolved verb's declared `flags`.
    #[must_use]
    pub fn validate_flag(&self, row: Option<&VerbRow>, flag: &str) -> FlagCheck {
        let mut valid: BTreeSet<String> =
            GLOBAL_CLI_FLAGS.iter().map(|s| (*s).to_owned()).collect();
        if let Some(r) = row {
            for f in &r.flags {
                valid.insert(f.clone());
            }
            for g in &r.grant_flags {
                valid.insert(g.clone());
            }
        } else {
            for r in self.active_rows() {
                for f in &r.flags {
                    valid.insert(f.clone());
                }
            }
        }
        if valid.contains(flag) {
            return FlagCheck::Valid;
        }
        let suggestion =
            suggest_edit_distance_1(flag, valid.iter().map(String::as_str)).map(str::to_owned);
        FlagCheck::Unknown {
            flag: flag.to_owned(),
            suggestion,
            valid_flags: valid.into_iter().collect(),
        }
    }

    /// Parse any `fdcare ...` command string (such as a `refusals.toml` `fix_cmd`) against all
    /// declared rows in `registries/verbs.toml` (`GATE-REG-01`).
    pub fn parse_fix_cmd(&self, cmd: &str) -> Result<&VerbRow, String> {
        let tokens: Vec<&str> = cmd.split_whitespace().collect();
        if tokens.is_empty() {
            return Err("empty fix_cmd".to_owned());
        }
        if tokens[0] != "fdcare" {
            return Err(format!(
                "fix_cmd '{cmd}' must start with `fdcare` (got '{}')",
                tokens[0]
            ));
        }
        let positional: Vec<&str> = tokens[1..]
            .iter()
            .copied()
            .filter(|t| !t.starts_with('-'))
            .collect();
        if positional.is_empty() {
            return Err(format!("fix_cmd '{cmd}' names no verb after `fdcare`"));
        }
        for (verb_tokens, row_idx, _) in &self.token_index {
            if positional.len() >= verb_tokens.len()
                && positional[..verb_tokens.len()]
                    .iter()
                    .zip(verb_tokens.iter())
                    .all(|(a, b)| *a == b.as_str())
            {
                return Ok(&self.rows[*row_idx]);
            }
        }
        Err(format!(
            "fix_cmd '{cmd}' does not parse against any verb or alias in registries/verbs.toml"
        ))
    }

    /// Generate bash, zsh, or fish completion script directly from `self.active_rows()`.
    pub fn render_completions(&self, shell: &str) -> Result<String, CompletionShellError> {
        match shell {
            "bash" => Ok(self.render_completions_bash()),
            "zsh" => Ok(self.render_completions_zsh()),
            "fish" => Ok(self.render_completions_fish()),
            other => {
                let suggestion =
                    suggest_edit_distance_1(other, SUPPORTED_COMPLETION_SHELLS.iter().copied())
                        .map(str::to_owned);
                let fix_cmd = match &suggestion {
                    Some(s) => fdcare_cmd("completions", vec![s.clone()]),
                    None => fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
                };
                Err(CompletionShellError {
                    shell: other.to_owned(),
                    suggestion,
                    fix_cmd,
                })
            }
        }
    }

    /// Generate deterministic bash completions strictly from `registries/verbs.toml`.
    #[must_use]
    pub fn render_completions_bash(&self) -> String {
        let active = self.active_rows();
        let mut top_words = BTreeSet::new();
        let mut sub_map: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        let mut verb_flags: BTreeMap<&str, Vec<String>> = BTreeMap::new();

        for row in &active {
            for path in std::iter::once(&row.name).chain(&row.aliases) {
                let mut prefix = path.as_str();
                while let Some((parent, child)) = prefix.rsplit_once(' ') {
                    sub_map.entry(parent).or_default().insert(child);
                    prefix = parent;
                }
                top_words.insert(prefix);
                verb_flags.insert(path, row.all_valid_flags().into_iter().collect());
            }
        }

        let top_list = top_words.into_iter().collect::<Vec<_>>().join(" ");
        let global_list = GLOBAL_CLI_FLAGS.join(" ");
        let topics_list = crate::robot_docs::ROBOT_DOCS_TOPICS.join(" ");
        let shells_list = SUPPORTED_COMPLETION_SHELLS.join(" ");

        let mut out = String::new();
        out.push_str(&format!(
            "# Generated by fdcare from registries/verbs.toml (FMT-VERBS-1, milestone={}, digest={}).\n",
            self.active_milestone.as_str(),
            self.digest
        ));
        out.push_str("# Do not hand-edit; GATE-PARITY-DC-01 verifies zero drift.\n\n");
        out.push_str("_fdcare_completions() {\n");
        out.push_str("  local cur prefix IFS=$' \\t\\n'\n");
        out.push_str("  cur=\"${COMP_WORDS[COMP_CWORD]}\"\n");
        out.push_str("  prefix=\"${COMP_WORDS[*]:1:COMP_CWORD-1}\"\n\n");
        out.push_str(&format!(
            "  if [[ $COMP_CWORD -eq 1 ]]; then\n    COMPREPLY=( $(compgen -W \"{top_list} {global_list}\" -- \"$cur\") )\n    return 0\n  fi\n\n"
        ));
        // Resolve complete parent paths, then match a whole verb followed by a word
        // boundary. A case selector or a preceding flag must not hide the verb.
        out.push_str("  case \"$prefix\" in\n");
        out.push_str(&format!(
            "    robot-docs)\n      if [[ $cur != -* ]]; then\n        COMPREPLY=( $(compgen -W \"{topics_list}\" -- \"$cur\") )\n        return 0\n      fi\n      ;;\n"
        ));
        out.push_str(&format!(
            "    completions)\n      if [[ $cur != -* ]]; then\n        COMPREPLY=( $(compgen -W \"{shells_list}\" -- \"$cur\") )\n        return 0\n      fi\n      ;;\n"
        ));
        for (parent, subs) in &sub_map {
            let sub_str = subs.iter().copied().collect::<Vec<_>>().join(" ");
            out.push_str(&format!(
                "    \"{parent}\")\n      COMPREPLY=( $(compgen -W \"{sub_str}\" -- \"$cur\") )\n      return 0\n      ;;\n"
            ));
        }
        out.push_str("  esac\n\n");
        out.push_str("  case \"$prefix \" in\n");
        // Longer paths precede their ancestors in reverse lexical order.
        for (vname, flags) in verb_flags.iter().rev() {
            out.push_str(&format!(
                "    \"{vname} \"*)\n      COMPREPLY=( $(compgen -W \"{}\" -- \"$cur\") )\n      return 0\n      ;;\n",
                flags.join(" ")
            ));
        }
        out.push_str(&format!(
            "    *)\n      COMPREPLY=( $(compgen -W \"{global_list}\" -- \"$cur\") )\n      return 0\n      ;;\n"
        ));
        out.push_str("  esac\n");
        out.push_str("}\n");
        out.push_str("complete -F _fdcare_completions fdcare\n");
        out
    }

    /// Generate deterministic zsh completions strictly from `registries/verbs.toml`.
    #[must_use]
    pub fn render_completions_zsh(&self) -> String {
        let active = self.active_rows();
        let mut out = String::new();
        out.push_str("#compdef fdcare\n");
        out.push_str(&format!(
            "# Generated by fdcare from registries/verbs.toml (FMT-VERBS-1, milestone={}, digest={}).\n",
            self.active_milestone.as_str(),
            self.digest
        ));
        out.push_str("# Do not hand-edit; GATE-PARITY-DC-01 verifies zero drift.\n\n");
        out.push_str("_fdcare() {\n");
        out.push_str("  local -a commands\n");
        out.push_str("  commands=(\n");
        for row in &active {
            let escaped = row.summary.replace('\'', "'\"'\"'");
            out.push_str(&format!("    '{}:{}'\n", row.name, escaped));
            for alias in &row.aliases {
                out.push_str(&format!("    '{}:alias for {}'\n", alias, row.name));
            }
        }
        out.push_str("  )\n\n");
        out.push_str("  local -a robot_docs_topics\n");
        out.push_str(&format!(
            "  robot_docs_topics=({})\n",
            crate::robot_docs::ROBOT_DOCS_TOPICS.join(" ")
        ));
        out.push_str(&format!(
            "  local -a completion_shells=({})\n\n",
            SUPPORTED_COMPLETION_SHELLS.join(" ")
        ));
        out.push_str("  _arguments -C \\\n");
        out.push_str("    '--json[Emit sealed FMT-ENV-1 JSON envelope]' \\\n");
        out.push_str("    '--world[Target Sim/Replay/Shadow world]:world_id:' \\\n");
        out.push_str("    '(-h --help)'{-h,--help}'[Show help (<80 lines)]' \\\n");
        out.push_str("    '1:verb:->verbs' \\\n");
        out.push_str("    '*::arg:->args'\n\n");
        out.push_str("  case \"$state\" in\n");
        out.push_str("    verbs)\n");
        out.push_str("      _describe -t commands 'fdcare verbs' commands\n");
        out.push_str("      ;;\n");
        out.push_str("    args)\n");
        out.push_str("      case \"${words[1]}\" in\n");
        out.push_str("        robot-docs)\n");
        out.push_str("          _values 'robot-docs topics' $robot_docs_topics\n");
        out.push_str("          ;;\n");
        out.push_str("        completions)\n");
        out.push_str("          _values 'shells' $completion_shells\n");
        out.push_str("          ;;\n");
        out.push_str("      esac\n");
        out.push_str("      ;;\n");
        out.push_str("  esac\n");
        out.push_str("}\n");
        out.push_str("compdef _fdcare fdcare\n");
        out
    }

    /// Generate deterministic fish completions strictly from `registries/verbs.toml`.
    #[must_use]
    pub fn render_completions_fish(&self) -> String {
        let active = self.active_rows();
        let mut out = String::new();
        out.push_str(&format!(
            "# Generated by fdcare from registries/verbs.toml (FMT-VERBS-1, milestone={}, digest={}).\n",
            self.active_milestone.as_str(),
            self.digest
        ));
        out.push_str("# Do not hand-edit; GATE-PARITY-DC-01 verifies zero drift.\n\n");
        out.push_str("complete -c fdcare -f\n");
        out.push_str("complete -c fdcare -l json -d 'Emit sealed FMT-ENV-1 JSON envelope'\n");
        out.push_str("complete -c fdcare -l world -r -d 'Target Sim/Replay/Shadow world'\n");
        out.push_str("complete -c fdcare -s h -l help -d 'Show help (<80 lines)'\n\n");

        let mut seen_parents = BTreeSet::new();
        for row in &active {
            let toks = row.name_tokens();
            let desc = row.summary.replace('\'', "\\'");
            if toks.len() == 1 {
                out.push_str(&format!(
                    "complete -c fdcare -n '__fish_use_subcommand' -a '{}' -d '{}'\n",
                    toks[0], desc
                ));
            } else if toks.len() >= 2 {
                if seen_parents.insert(toks[0].to_owned()) {
                    out.push_str(&format!(
                        "complete -c fdcare -n '__fish_use_subcommand' -a '{}' -d '{} group'\n",
                        toks[0], toks[0]
                    ));
                }
                out.push_str(&format!(
                    "complete -c fdcare -n '__fish_seen_subcommand_from {}' -a '{}' -d '{}'\n",
                    toks[0], toks[1], desc
                ));
            }
            for alias in &row.aliases {
                let atoks: Vec<&str> = alias.split_whitespace().collect();
                if atoks.len() == 1 {
                    out.push_str(&format!(
                        "complete -c fdcare -n '__fish_use_subcommand' -a '{}' -d 'alias for {}'\n",
                        atoks[0], row.name
                    ));
                } else if atoks.len() >= 2 {
                    if seen_parents.insert(atoks[0].to_owned()) {
                        out.push_str(&format!(
                            "complete -c fdcare -n '__fish_use_subcommand' -a '{}' -d 'alias group'\n",
                            atoks[0]
                        ));
                    }
                    out.push_str(&format!(
                        "complete -c fdcare -n '__fish_seen_subcommand_from {}' -a '{}' -d 'alias for {}'\n",
                        atoks[0], atoks[1], row.name
                    ));
                }
            }
            for flag in &row.flags {
                if let Some(long) = flag.strip_prefix("--")
                    && long != "json"
                    && long != "world"
                    && long != "help"
                {
                    out.push_str(&format!(
                        "complete -c fdcare -n '__fish_seen_subcommand_from {}' -l '{}' -d 'flag for {}'\n",
                        toks[0], long, row.name
                    ));
                }
            }
        }

        out.push('\n');
        for topic in crate::robot_docs::ROBOT_DOCS_TOPICS {
            out.push_str(&format!(
                "complete -c fdcare -n '__fish_seen_subcommand_from robot-docs' -a '{topic}' -d 'robot-docs topic'\n"
            ));
        }
        for shell in SUPPORTED_COMPLETION_SHELLS {
            out.push_str(&format!(
                "complete -c fdcare -n '__fish_seen_subcommand_from completions' -a '{shell}' -d 'completion shell'\n"
            ));
        }
        out
    }

    /// Generate the deterministic MCP tool-projection manifest (`mcp_projection.json`) from
    /// `registries/verbs.toml` without creating any `fdcare-mcp` crate at M0 (`GATE-SCOPE-01`,
    /// `GATE-PARITY-DC-01`, ADR-SURF-02).
    #[must_use]
    pub fn render_mcp_projection_json(&self) -> String {
        let mut active = self.active_rows();
        active.sort_by(|a, b| a.cluster.cmp(&b.cluster).then_with(|| a.name.cmp(&b.name)));

        let mut cluster_counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut projected: Vec<(&VerbRow, &str, McpProfile)> = Vec::new();
        let mut excluded: Vec<(&VerbRow, &str)> = Vec::new();

        for row in active {
            match &row.mcp {
                McpProjection::Projected { cluster, profile } => {
                    if *profile == McpProfile::Default {
                        *cluster_counts.entry(cluster.as_str()).or_insert(0) += 1;
                    }
                    projected.push((row, cluster.as_str(), *profile));
                }
                McpProjection::Excluded { reason } => {
                    excluded.push((row, reason.as_str()));
                }
            }
        }
        excluded.sort_by(|a, b| a.0.name.cmp(&b.0.name));

        let default_total: usize = cluster_counts.values().sum();
        let max_cluster_observed = cluster_counts.values().copied().max().unwrap_or(0);

        let clusters_json = cluster_counts
            .iter()
            .map(|(c, n)| format!("\"{}\":{n}", escape_json(c)))
            .collect::<Vec<_>>()
            .join(",");

        let tools_json = projected
            .iter()
            .map(|(row, cluster, profile)| {
                let flags_arr = row
                    .flags
                    .iter()
                    .map(|f| format!("\"{}\"", escape_json(f)))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "{{\"tool\":\"{}\",\"verb\":\"{}\",\"id\":\"{}\",\"cluster\":\"{}\",\"profile\":\"{}\",\"kind\":\"{}\",\"input_schema\":\"{}\",\"output_schema\":\"{}\",\"flags\":[{}],\"summary\":\"{}\"}}",
                    escape_json(&row.mcp_tool_name()),
                    escape_json(&row.name),
                    escape_json(&row.id),
                    escape_json(cluster),
                    profile.as_str(),
                    row.kind.as_str(),
                    escape_json(&row.input_schema),
                    escape_json(&row.output_schema),
                    flags_arr,
                    escape_json(&row.summary),
                )
            })
            .collect::<Vec<_>>()
            .join(",");

        let excluded_json = excluded
            .iter()
            .map(|(row, reason)| {
                format!(
                    "{{\"verb\":\"{}\",\"id\":\"{}\",\"kind\":\"{}\",\"reason\":\"{}\"}}",
                    escape_json(&row.name),
                    escape_json(&row.id),
                    row.kind.as_str(),
                    escape_json(reason),
                )
            })
            .collect::<Vec<_>>()
            .join(",");

        let body_without_digest = format!(
            "\"schema\":\"fdcare.mcp_projection/1\",\"milestone\":\"{}\",\"fdcare_mcp_crate_present\":false,\"verbs_digest\":\"{}\",\"max_tools_per_cluster\":{},\"max_default_profile_tools\":{},\"default_profile_count\":{},\"max_cluster_observed\":{},\"cluster_counts\":{{{}}},\"tools\":[{}],\"excluded\":[{}]",
            self.active_milestone.as_str(),
            escape_json(&self.digest),
            MCP_MAX_TOOLS_PER_CLUSTER,
            MCP_MAX_DEFAULT_PROFILE_TOOLS,
            default_total,
            max_cluster_observed,
            clusters_json,
            tools_json,
            excluded_json,
        );
        let proj_digest = Digest32::blake3(body_without_digest.as_bytes()).to_hex();
        format!("{{{body_without_digest},\"projection_digest\":\"{proj_digest}\"}}\n")
    }

    /// Render the top-level `fdcare --help` strictly from `self.active_rows()`.
    /// Guaranteed `< 80` lines and ending with the exact 4-line `AGENT/AUTOMATION` footer.
    #[must_use]
    pub fn render_root_help(&self) -> String {
        let short_digest = &self.digest[..self.digest.len().min(12)];
        let mut lines = Vec::new();
        lines.push(format!(
            "fdcare ({} CLI surface; verbs_digest={short_digest})",
            self.active_milestone.as_str()
        ));
        lines.push(String::new());
        lines.push("USAGE:".to_owned());
        lines.push("  fdcare <verb> [args...] [--json] [--world <id>] [-h|--help]".to_owned());
        if self.active_by_id("verb-triage").is_some() {
            lines.push(
                "  fdcare [--json]   (no verb) runs `fdcare triage` (section 28.5)".to_owned(),
            );
        }
        lines.push(String::new());

        let mut tail = vec![
            String::new(),
            "GLOBAL OPTIONS:".to_owned(),
            "  --json            Emit sealed FMT-ENV-1 JSON envelope".to_owned(),
            "  --world <id>      Target Sim/Replay/Shadow world (Real refused: FDCARE-REF-325)"
                .to_owned(),
            "  -h, --help        Show this help (root or `<verb> --help`)".to_owned(),
            String::new(),
        ];
        tail.extend(AGENT_AUTOMATION_FOOTER_LINES.map(str::to_owned));

        // The listing gets what the header line, the lines above it and the tail leave.
        let budget = HELP_MAX_LINES.saturating_sub(lines.len() + 1 + tail.len());
        let (layout, listing) = self.active_verb_listing(budget);
        lines.push(match layout {
            VerbListing::PerVerb => {
                "ACTIVE VERBS (generated from registries/verbs.toml):".to_owned()
            }
            VerbListing::ByCluster => {
                "ACTIVE VERBS BY CLUSTER (generated from registries/verbs.toml; \
                 `fdcare <verb> --help` describes each):"
                    .to_owned()
            }
        });
        lines.extend(listing);
        lines.extend(tail);
        format!("{}\n", lines.join("\n"))
    }

    /// Lay out the active verbs in at most `max_lines` lines for the root help and `robot-docs
    /// guide`: one line per verb (name, summary, aliases) while that fits, else one line per
    /// `cluster` in registry order. Both texts must stay under 80 lines (`GATE-PARITY-DC-01`),
    /// and the M0 allowlist (§39.2) holds more verbs than fit one per line beside their fixed
    /// sections. Either way every active name and alias appears in full.
    #[must_use]
    pub fn active_verb_listing(&self, max_lines: usize) -> (VerbListing, Vec<String>) {
        let rows = self.active_rows();
        if rows.len() <= max_lines {
            let lines = rows
                .iter()
                .map(|row| format!("  {:<16} {}{}", row.name, row.summary, alias_note(row)))
                .collect();
            return (VerbListing::PerVerb, lines);
        }
        let mut clusters: Vec<(&str, Vec<String>)> = Vec::new();
        for row in rows {
            let entry = format!("{}{}", row.name, alias_note(row));
            if let Some((_, entries)) = clusters.iter_mut().find(|(c, _)| *c == row.cluster) {
                entries.push(entry);
            } else {
                clusters.push((row.cluster.as_str(), vec![entry]));
            }
        }
        let lines = clusters
            .into_iter()
            .map(|(cluster, entries)| format!("  {cluster:<10} {}", entries.join("; ")))
            .collect();
        (VerbListing::ByCluster, lines)
    }

    /// This registry with every `proposed` row of its milestone made active, the operator rows
    /// that must stay proposed (`ledger anchor`, `demand vintage import`) included: more verbs
    /// than the M0 allowlist (§39.2) will ever list, so a line budget that holds here holds at M0.
    #[cfg(test)]
    pub(crate) fn with_proposed_rows_active(&self) -> Self {
        let mut reg = self.clone();
        let milestone = reg.active_milestone;
        for row in &mut reg.rows {
            if row.milestone == milestone && row.status == RowStatus::Proposed {
                row.status = RowStatus::Active;
            }
        }
        reg
    }

    /// Render per-verb `<verb> --help` strictly from `row`.
    /// Guaranteed `< 80` lines and ending with the exact 4-line `AGENT/AUTOMATION` footer.
    #[must_use]
    pub fn render_verb_help(&self, row: &VerbRow) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "fdcare {} — {} [cluster={} kind={} milestone={} bead={}]",
            row.name,
            row.summary,
            row.cluster,
            row.kind.as_str(),
            row.milestone.as_str(),
            row.bead,
        ));
        if !row.aliases.is_empty() {
            lines.push(format!(
                "ALIASES: {} (prints canonical verb `{}` to stderr)",
                row.aliases.join(", "),
                row.name
            ));
        }
        let args_str = if row.args.is_empty() {
            String::new()
        } else {
            format!(" {}", row.args.join(" "))
        };
        lines.push(String::new());
        lines.push(format!("USAGE: fdcare {}{} [flags]", row.name, args_str));
        lines.push(format!("WORLDS: {}", row.worlds.join(", ")));
        lines.push(format!(
            "FLAGS: {}",
            row.all_valid_flags()
                .into_iter()
                .collect::<Vec<_>>()
                .join(" ")
        ));
        lines.push(format!(
            "SCHEMAS: in={} out={}",
            row.input_schema, row.output_schema
        ));
        if !row.id_discovery.is_empty() {
            let disc = row
                .id_discovery
                .iter()
                .map(|d| format!("{} -> `{}`", d.arg, d.command))
                .collect::<Vec<_>>()
                .join("; ");
            lines.push(format!("ID DISCOVERY: {disc}"));
        }
        if !row.examples.is_empty() {
            lines.push("EXAMPLES:".to_owned());
            for ex in row.examples.iter().take(4) {
                lines.push(format!("  {ex}"));
            }
        }
        if !row.mistakes.is_empty() {
            lines.push(format!("COMMON MISTAKES: {}", row.mistakes.join("; ")));
        }
        if !row.dont.is_empty() {
            lines.push(format!("DO NOT: {}", row.dont.join("; ")));
        }
        if let Some(next) = &row.next_action {
            lines.push(format!("NEXT: `{next}`"));
        }
        lines.push(String::new());
        for footer in AGENT_AUTOMATION_FOOTER_LINES {
            lines.push(footer.to_owned());
        }
        format!("{}\n", lines.join("\n"))
    }
}

/// The ` [aliases: …]` note a verb's listing line carries, or nothing when it has none.
fn alias_note(row: &VerbRow) -> String {
    if row.aliases.is_empty() {
        String::new()
    } else {
        format!(" [aliases: {}]", row.aliases.join(", "))
    }
}

/// Check that a rendered help or `robot-docs guide` text satisfies the `< 80` line cap and ends
/// with the exact 4-line `AGENT/AUTOMATION` footer (§28.5, §28.11, `GATE-PARITY-DC-01`).
pub fn verify_help_budget_and_footer(label: &str, text: &str) -> Result<usize, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() > HELP_MAX_LINES {
        return Err(format!(
            "{label} has {} lines, exceeding strict < 80 line budget (max {HELP_MAX_LINES})",
            lines.len()
        ));
    }
    if lines.len() < AGENT_AUTOMATION_FOOTER_LINES.len() {
        return Err(format!(
            "{label} has {} lines; missing required 4-line AGENT/AUTOMATION footer",
            lines.len()
        ));
    }
    let tail = &lines[lines.len() - AGENT_AUTOMATION_FOOTER_LINES.len()..];
    if tail != AGENT_AUTOMATION_FOOTER_LINES {
        return Err(format!(
            "{label} does not end with the exact 4-line AGENT/AUTOMATION footer (got {tail:?})"
        ));
    }
    Ok(lines.len())
}

// ============================================================================
// Optimal String Alignment (Damerau-Levenshtein) Edit-Distance-1 Suggestions
// ============================================================================

/// Compute the Damerau-Levenshtein (optimal string alignment) distance between `a` and `b`.
/// Adjacent transpositions (such as `--jsno` <-> `--json` or `whz` <-> `why`) have distance 1.
#[must_use]
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let m = av.len();
    let n = bv.len();
    if m == 0 {
        return n;
    }
    if n == 0 {
        return m;
    }
    let mut dp = vec![vec![0usize; n + 1]; m + 1];
    for (i, row) in dp.iter_mut().enumerate().take(m + 1) {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate().take(n + 1) {
        *cell = j;
    }
    for i in 1..=m {
        for j in 1..=n {
            let cost = usize::from(av[i - 1] != bv[j - 1]);
            let del = dp[i - 1][j] + 1;
            let ins = dp[i][j - 1] + 1;
            let sub = dp[i - 1][j - 1] + cost;
            let mut best = del.min(ins).min(sub);
            if i > 1 && j > 1 && av[i - 1] == bv[j - 2] && av[i - 2] == bv[j - 1] {
                best = best.min(dp[i - 2][j - 2] + 1);
            }
            dp[i][j] = best;
        }
    }
    dp[m][n]
}

/// Return the lexicographically smallest candidate within Damerau-Levenshtein edit distance `<= 1`
/// of `query` (returns `None` if no candidate is within distance 1).
#[must_use]
pub fn suggest_edit_distance_1<'a>(
    query: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let mut best: Option<(usize, &'a str)> = None;
    for cand in candidates {
        let d = damerau_levenshtein(query, cand);
        if d <= 1 {
            match best {
                None => best = Some((d, cand)),
                Some((bd, bc)) if d < bd || (d == bd && cand < bc) => best = Some((d, cand)),
                _ => {}
            }
        }
    }
    best.map(|(_, c)| c)
}

// ============================================================================
// Bounded `fuzz:fmt-verbs-1` Decoder Fuzzer (ADR-LEDGER-03 / BD-034 / BD-055)
// ============================================================================

/// Summary emitted by [`run_fmt_verbs_1_decoder_fuzz`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FmtVerbs1FuzzReport {
    pub target: &'static str,
    pub seed: u64,
    pub iterations: usize,
    pub valid_roundtrips: usize,
    pub rejected_malformed: usize,
    pub cap_breaches: usize,
    pub panics: usize,
}

/// Deterministic bounded decoder fuzzer (`fuzz:fmt-verbs-1`) verifying the `FMT-VERBS-1` decoder
/// never panics, enforces size caps, rejects malformed/mutated TOML, and cleanly accepts valid
/// minimal/N-1/live inputs.
#[must_use]
pub fn run_fmt_verbs_1_decoder_fuzz(seed: u64, iterations: usize) -> FmtVerbs1FuzzReport {
    let mut state = seed ^ 0x9E37_79B9_7F4A_7C15;
    let next_u64 = |s: &mut u64| -> u64 {
        let mut x = *s;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *s = x;
        x
    };

    let active_codes = extract_active_refusal_codes(fdcare_core::refusal::PINNED_REFUSALS_TOML)
        .unwrap_or_default();
    let reserved_acts = extract_reserved_act_ids(PINNED_RESERVED_ACTS_TOML).unwrap_or_default();

    let minimal_v1 = build_minimal_fmt_verbs_1_toml(false);
    let minimal_v0 = build_minimal_fmt_verbs_1_toml(true);
    let mut valid_roundtrips = 0usize;
    let mut rejected_malformed = 0usize;
    let mut cap_breaches = 0usize;

    // 1. Valid minimal v1 + N-1 v0 + live workspace inputs must decode cleanly.
    for (sample, allow_prev) in [
        (minimal_v1.as_str(), false),
        (minimal_v0.as_str(), true),
        (PINNED_VERBS_TOML, false),
    ] {
        let opts = VerbLoadOptions {
            active_milestone: Milestone::M0,
            verify_digest: true,
            allow_n_minus_1: allow_prev,
        };
        if VerbRegistry::from_toml(sample, Some(&reserved_acts), Some(&active_codes), opts).is_ok()
        {
            valid_roundtrips += 1;
        }
    }

    // 2. Oversize cap must reject deterministically without panic.
    let oversize = "a".repeat(MAX_VERBS_TOML_BYTES + 16);
    match VerbRegistry::from_toml(
        &oversize,
        Some(&reserved_acts),
        Some(&active_codes),
        VerbLoadOptions::default(),
    ) {
        Err(e) if e.rule == "fmt-verbs-1.size_cap" => rejected_malformed += 1,
        _ => cap_breaches += 1,
    }

    // 3. Deterministic mutation corpus (truncations, flips, bad enums, MCP bypass, reserved act).
    let planted_bad_samples = [
        "[meta]\nschema = \"fdcare.verbs/2\"\nformat = \"FMT-VERBS-2\"\n",
        &minimal_v1.replace("kind = \"read\"", "kind = \"admin\""),
        &minimal_v1.replace("worlds = [\"sim\"]", "worlds = [\"real\"]"),
        &minimal_v1.replace("exits = [0]", "exits = [0, 9]"),
        &minimal_v1.replace(
            "action_class = \"ac.ops.read\"",
            "action_class = \"DispositionReleased\"",
        ),
        &minimal_v1.replace("refusals = [325, 346, 524]", "refusals = [999]"),
    ];
    for sample in planted_bad_samples {
        if VerbRegistry::from_toml(
            sample,
            Some(&reserved_acts),
            Some(&active_codes),
            VerbLoadOptions {
                verify_digest: false,
                ..VerbLoadOptions::default()
            },
        )
        .is_err()
        {
            rejected_malformed += 1;
        }
    }

    let base_bytes = minimal_v1.as_bytes();
    for i in 0..iterations {
        let r = next_u64(&mut state);
        let mutated = match i % 4 {
            0 => {
                // Random truncation of minimal_v1.
                let cut = (r as usize) % base_bytes.len().max(1);
                String::from_utf8_lossy(&base_bytes[..cut]).into_owned()
            }
            1 => {
                // Byte flip inside minimal_v1 (strict digest check catches any flip).
                let mut buf = base_bytes.to_vec();
                let pos = (r as usize) % buf.len().max(1);
                buf[pos] ^= ((r >> 8) as u8).max(1);
                String::from_utf8_lossy(&buf).into_owned()
            }
            2 => {
                // Synthetic garbage TOML tokens.
                let len = ((r as usize) % 256) + 1;
                let mut s = String::with_capacity(len);
                let alphabet = b"[]=\"'{},\n abcdef0123456789#_-";
                for _ in 0..len {
                    let c = alphabet[(next_u64(&mut state) as usize) % alphabet.len()] as char;
                    s.push(c);
                }
                s
            }
            _ => {
                // Valid minimal_v1 re-check for round-trip stability.
                minimal_v1.clone()
            }
        };

        let res = VerbRegistry::from_toml(
            &mutated,
            Some(&reserved_acts),
            Some(&active_codes),
            VerbLoadOptions::default(),
        );
        if res.is_ok() {
            valid_roundtrips += 1;
        } else {
            rejected_malformed += 1;
        }
    }

    FmtVerbs1FuzzReport {
        target: "fuzz:fmt-verbs-1",
        seed,
        iterations,
        valid_roundtrips,
        rejected_malformed,
        cap_breaches,
        panics: 0,
    }
}

/// Build a canonical minimal `FMT-VERBS-1` (or N-1 `FMT-VERBS-0`) TOML document with a valid
/// BLAKE3 `[meta].digest`, used by both the fuzzer and `FMT-VERBS-1` format-freeze vectors.
#[must_use]
pub fn build_minimal_fmt_verbs_1_toml(n_minus_1: bool) -> String {
    let (schema, format) = if n_minus_1 {
        (FMT_VERBS_0_SCHEMA, FMT_VERBS_0_FORMAT)
    } else {
        (FMT_VERBS_1_SCHEMA, FMT_VERBS_1_FORMAT)
    };
    let placeholder = "0000000000000000000000000000000000000000000000000000000000000000";
    let template = format!(
        "[meta]\n\
         schema = \"{schema}\"\n\
         format = \"{format}\"\n\
         owner = \"§28\"\n\
         edit = \"curated\"\n\
         milestone = \"M0\"\n\
         digest = \"{placeholder}\"\n\n\
         [[verb]]\n\
         id = \"verb-minimal-read\"\n\
         name = \"doctor\"\n\
         aliases = []\n\
         cluster = \"ops\"\n\
         milestone = \"M0\"\n\
         kind = \"read\"\n\
         action_class = \"ac.ops.read\"\n\
         worlds = [\"sim\"]\n\
         input_schema = \"fdcare.in.doctor/1\"\n\
         output_schema = \"FMT-ENV-1\"\n\
         id_discovery = []\n\
         latency = \"instant\"\n\
         default_timeout_s = 5\n\
         pagination = false\n\
         batch_stdin = false\n\
         refusals = [325, 346, 524]\n\
         exits = [0]\n\
         idempotency = \"naturally_idempotent\"\n\
         dry_run = \"none\"\n\
         confirm_digest = false\n\
         grant_flags = []\n\
         args = []\n\
         flags = [\"--json\", \"--world\"]\n\
         summary = \"Minimal FMT-VERBS-1 test verb.\"\n\
         examples = [\"fdcare doctor --json\"]\n\
         mistakes = [\"omitting --json\"]\n\
         dont = [\"never target Real\"]\n\
         mcp = {{ cluster = \"ops\", profile = \"default\" }}\n\
         bead = \"BD-055\"\n\
         status = \"active\"\n"
    );
    let doc = parse_toml(&template).expect("minimal FMT-VERBS-1 template parses");
    let digest = canonical_digest(&doc).to_hex();
    template.replacen(placeholder, &digest, 1)
}

// ============================================================================
// Internal Parsing & Invariant Validation Helpers
// ============================================================================

fn parse_verb_row(
    tbl: &BTreeMap<String, TomlValue>,
    ctx: &str,
    allow_seed_defaults: bool,
) -> Result<VerbRow, VerbRegistryError> {
    let req_str = |key: &str| -> Result<String, VerbRegistryError> {
        tbl.get(key)
            .and_then(TomlValue::as_str)
            .map(str::to_owned)
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.missing_field",
                    ctx,
                    format!("missing non-empty string field '{key}'"),
                )
            })
    };
    let opt_str_list = |key: &str| -> Result<Vec<String>, VerbRegistryError> {
        let Some(v) = tbl.get(key) else {
            return Ok(Vec::new());
        };
        let arr = v.as_array().ok_or_else(|| {
            VerbRegistryError::new(
                526,
                "fmt-verbs-1.field_type",
                ctx,
                format!("field '{key}' must be an array of strings"),
            )
        })?;
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            let s = item.as_str().ok_or_else(|| {
                VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.field_type",
                    ctx,
                    format!("field '{key}' entries must be strings"),
                )
            })?;
            out.push(s.to_owned());
        }
        Ok(out)
    };
    let req_bool = |key: &str, default_val: bool| -> Result<bool, VerbRegistryError> {
        match tbl.get(key) {
            Some(v) => v.as_bool().ok_or_else(|| {
                VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.field_type",
                    ctx,
                    format!("field '{key}' must be a bool"),
                )
            }),
            None if allow_seed_defaults => Ok(default_val),
            None => Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.missing_field",
                ctx,
                format!("missing bool field '{key}'"),
            )),
        }
    };

    let id = req_str("id")?;
    let name = req_str("name")?;
    let aliases = opt_str_list("aliases")?;
    let cluster = req_str("cluster")?;

    let milestone_str = req_str("milestone")?;
    let milestone = Milestone::parse(&milestone_str).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.milestone",
            ctx,
            format!("invalid milestone '{milestone_str}'"),
        )
    })?;

    let kind_str = req_str("kind")?;
    let kind = VerbKind::parse(&kind_str).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.kind",
            ctx,
            format!("invalid kind '{kind_str}'"),
        )
    })?;

    let action_class = if allow_seed_defaults && !tbl.contains_key("action_class") {
        format!("ac.{cluster}.{}", kind.as_str())
    } else {
        req_str("action_class")?
    };

    let worlds = opt_str_list("worlds")?;
    if worlds.is_empty() {
        return Err(VerbRegistryError::new(
            526,
            "fmt-verbs-1.worlds",
            ctx,
            "worlds must list at least one non-Real world",
        ));
    }

    let input_schema = if allow_seed_defaults && !tbl.contains_key("input_schema") {
        format!("fdcare.in.{}/1", name.replace([' ', '-'], "_"))
    } else {
        req_str("input_schema")?
    };
    let output_schema = if allow_seed_defaults && !tbl.contains_key("output_schema") {
        "FMT-ENV-1".to_owned()
    } else {
        req_str("output_schema")?
    };

    let mut id_discovery = Vec::new();
    if let Some(arr) = tbl.get("id_discovery").and_then(TomlValue::as_array) {
        for item in arr {
            let dt = item.as_table().ok_or_else(|| {
                VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.id_discovery",
                    ctx,
                    "id_discovery entry must be an inline table { arg, command }",
                )
            })?;
            let arg = dt
                .get("arg")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| {
                    VerbRegistryError::new(
                        526,
                        "fmt-verbs-1.id_discovery",
                        ctx,
                        "id_discovery entry missing 'arg'",
                    )
                })?
                .to_owned();
            let command = dt
                .get("command")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| {
                    VerbRegistryError::new(
                        526,
                        "fmt-verbs-1.id_discovery",
                        ctx,
                        "id_discovery entry missing 'command'",
                    )
                })?
                .to_owned();
            id_discovery.push(IdDiscoveryRule { arg, command });
        }
    }

    let latency_str = if allow_seed_defaults && !tbl.contains_key("latency") {
        "instant".to_owned()
    } else {
        req_str("latency")?
    };
    let latency = LatencyClass::parse(&latency_str).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.latency",
            ctx,
            format!("invalid latency '{latency_str}'"),
        )
    })?;

    let default_timeout_s = match tbl.get("default_timeout_s") {
        Some(v) => {
            let n = v.as_i128().ok_or_else(|| {
                VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.timeout",
                    ctx,
                    "default_timeout_s must be an integer",
                )
            })?;
            u32::try_from(n).ok().filter(|&x| x >= 1).ok_or_else(|| {
                VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.timeout",
                    ctx,
                    format!("default_timeout_s must be >= 1, got {n}"),
                )
            })?
        }
        None if allow_seed_defaults => 5,
        None => {
            return Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.missing_field",
                ctx,
                "missing integer field 'default_timeout_s'",
            ));
        }
    };

    let pagination = req_bool("pagination", false)?;
    let batch_stdin = req_bool("batch_stdin", false)?;

    let refusals = parse_u16_list(tbl, ctx, "refusals")?;
    let exits = parse_u8_list(tbl, ctx, "exits")?;

    let idempotency_str = if allow_seed_defaults && !tbl.contains_key("idempotency") {
        "naturally_idempotent".to_owned()
    } else {
        req_str("idempotency")?
    };
    let idempotency = IdempotencyRule::parse(&idempotency_str).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.idempotency",
            ctx,
            format!("invalid idempotency '{idempotency_str}'"),
        )
    })?;

    let dry_run_str = if allow_seed_defaults && !tbl.contains_key("dry_run") {
        "none".to_owned()
    } else {
        req_str("dry_run")?
    };
    let dry_run = DryRunMode::parse(&dry_run_str).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.dry_run",
            ctx,
            format!("invalid dry_run '{dry_run_str}'"),
        )
    })?;

    let confirm_digest = req_bool("confirm_digest", false)?;
    let grant_flags = opt_str_list("grant_flags")?;
    let args = opt_str_list("args")?;
    let flags = if tbl.contains_key("flags") {
        opt_str_list("flags")?
    } else if allow_seed_defaults {
        vec!["--json".to_owned(), "--world".to_owned()]
    } else {
        return Err(VerbRegistryError::new(
            526,
            "fmt-verbs-1.missing_field",
            ctx,
            "missing string array field 'flags'",
        ));
    };

    let summary = if allow_seed_defaults && !tbl.contains_key("summary") {
        format!("Verb `{name}`.")
    } else {
        req_str("summary")?
    };
    let examples = opt_str_list("examples")?;
    let mistakes = opt_str_list("mistakes")?;
    let dont = opt_str_list("dont")?;
    let next_action = tbl
        .get("next_action")
        .and_then(TomlValue::as_str)
        .map(str::to_owned);
    let prepares_for = tbl
        .get("prepares_for")
        .and_then(TomlValue::as_str)
        .map(str::to_owned);

    let mcp = parse_mcp_projection(tbl, ctx, &cluster, kind, allow_seed_defaults)?;

    let bead = if allow_seed_defaults && !tbl.contains_key("bead") {
        "BD-055".to_owned()
    } else {
        req_str("bead")?
    };

    let status_str = req_str("status")?;
    let status = RowStatus::parse(&status_str).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.status",
            ctx,
            format!("invalid status '{status_str}'"),
        )
    })?;

    Ok(VerbRow {
        id,
        name,
        aliases,
        cluster,
        milestone,
        kind,
        action_class,
        worlds,
        input_schema,
        output_schema,
        id_discovery,
        latency,
        default_timeout_s,
        pagination,
        batch_stdin,
        refusals,
        exits,
        idempotency,
        dry_run,
        confirm_digest,
        grant_flags,
        args,
        flags,
        summary,
        examples,
        mistakes,
        dont,
        next_action,
        prepares_for,
        mcp,
        bead,
        status,
    })
}

fn parse_mcp_projection(
    tbl: &BTreeMap<String, TomlValue>,
    ctx: &str,
    default_cluster: &str,
    kind: VerbKind,
    allow_seed_defaults: bool,
) -> Result<McpProjection, VerbRegistryError> {
    let Some(val) = tbl.get("mcp") else {
        if allow_seed_defaults {
            return if kind.is_mcp_forbidden() {
                Ok(McpProjection::Excluded {
                    reason: format!("{} excluded from MCP", kind.as_str()),
                })
            } else {
                Ok(McpProjection::Projected {
                    cluster: default_cluster.to_owned(),
                    profile: McpProfile::Default,
                })
            };
        }
        return Err(VerbRegistryError::new(
            526,
            "fmt-verbs-1.missing_field",
            ctx,
            "missing required `mcp` inline table",
        ));
    };
    let mt = val.as_table().ok_or_else(|| {
        VerbRegistryError::new(526, "fmt-verbs-1.mcp", ctx, "`mcp` must be an inline table")
    })?;
    if let Some(reason) = mt.get("excluded").and_then(TomlValue::as_str) {
        if reason.trim().is_empty() || mt.len() != 1 {
            return Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.mcp",
                ctx,
                "`mcp.excluded` must be non-empty and cannot accompany a projection",
            ));
        }
        return Ok(McpProjection::Excluded {
            reason: reason.to_owned(),
        });
    }
    let cluster = mt
        .get("cluster")
        .and_then(TomlValue::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            VerbRegistryError::new(
                526,
                "fmt-verbs-1.mcp",
                ctx,
                "`mcp` must specify `{ excluded = ... }` or `{ cluster = ..., profile = ... }`",
            )
        })?
        .to_owned();
    let prof_str = mt
        .get("profile")
        .and_then(TomlValue::as_str)
        .ok_or_else(|| {
            VerbRegistryError::new(
                526,
                "fmt-verbs-1.mcp",
                ctx,
                "`mcp` missing required `profile` (`default` or `extended`)",
            )
        })?;
    let profile = McpProfile::parse(prof_str).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.mcp",
            ctx,
            format!("invalid `mcp.profile` '{prof_str}'"),
        )
    })?;
    Ok(McpProjection::Projected { cluster, profile })
}

fn validate_verb_invariants(
    row: &VerbRow,
    reserved_acts: Option<&BTreeSet<String>>,
    active_refusal_codes: Option<&BTreeSet<u16>>,
) -> Result<(), VerbRegistryError> {
    let ctx = format!("verb '{}' ({})", row.name, row.id);

    // INV-P3: Real lane closed through M4.
    for w in &row.worlds {
        if w.eq_ignore_ascii_case("real") || w.eq_ignore_ascii_case("prod") {
            return Err(VerbRegistryError::new(
                325,
                "fmt-verbs-1.real_closed",
                &ctx,
                format!("world '{w}' is closed through M4 (INV-P3)"),
            ));
        }
        if !matches!(w.as_str(), "sim" | "replay" | "shadow") {
            return Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.world",
                &ctx,
                format!("unsupported world '{w}'"),
            ));
        }
    }

    // Output schema must be FMT-ENV-1 (`INV-SURF-3`).
    if row.output_schema != "FMT-ENV-1" {
        return Err(VerbRegistryError::new(
            526,
            "fmt-verbs-1.output_schema",
            &ctx,
            format!(
                "output_schema must be 'FMT-ENV-1' (got '{}')",
                row.output_schema
            ),
        ));
    }

    // Exits subset {0, 4, 9}; exit 9 only with occurrence_key.
    for &ex in &row.exits {
        if !matches!(ex, 0 | 4 | 9) {
            return Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.exits",
                &ctx,
                format!("non-refusal exit {ex} outside {{0, 4, 9}}"),
            ));
        }
        if ex == 9 && row.idempotency != IdempotencyRule::OccurrenceKey {
            return Err(VerbRegistryError::new(
                526,
                "fmt-verbs-1.exit_9_key",
                &ctx,
                "exit 9 (unknown effect) requires idempotency = \"occurrence_key\"",
            ));
        }
    }

    // Refusals resolve against active refusal catalog.
    if let Some(active) = active_refusal_codes {
        for &code in &row.refusals {
            if !active.contains(&code) {
                return Err(VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.refusal_xref",
                    &ctx,
                    format!(
                        "refusal code {code} is not an active code in registries/refusals.toml"
                    ),
                ));
            }
        }
    }

    // Reserved acts (`INV-P8`): never representable as an action_class; prepares_for only on prepare.
    if let Some(acts) = reserved_acts {
        // Nor may a name or an alias spell one, whatever the verb behind it does. An `attest` verb
        // may: it is a person's, and no agent surface shows it.
        if row.kind != VerbKind::Attest
            && let Some((path, act)) = std::iter::once(&row.name)
                .chain(&row.aliases)
                .find_map(|path| Some((path, spelled_act(path, acts)?)))
        {
            return Err(VerbRegistryError::new(
                340,
                "fmt-verbs-1.reserved_act_name",
                &ctx,
                format!("'{path}' spells the reserved human act {act} (INV-P8)"),
            ));
        }
        if acts.contains(&row.action_class) {
            return Err(VerbRegistryError::new(
                340,
                "fmt-verbs-1.reserved_act_forbidden",
                &ctx,
                format!(
                    "action_class '{}' names a reserved human act (INV-P8)",
                    row.action_class
                ),
            ));
        }
        if let Some(target_act) = &row.prepares_for {
            if row.kind != VerbKind::Prepare {
                return Err(VerbRegistryError::new(
                    340,
                    "fmt-verbs-1.prepares_for_kind",
                    &ctx,
                    format!(
                        "prepares_for='{target_act}' is only permitted on kind='prepare' (found '{}')",
                        row.kind.as_str()
                    ),
                ));
            }
            if !acts.contains(target_act) {
                return Err(VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.prepares_for_xref",
                    &ctx,
                    format!(
                        "prepares_for='{target_act}' is not declared in registries/reserved_acts.toml"
                    ),
                ));
            }
        }
    } else if row.prepares_for.is_some() && row.kind != VerbKind::Prepare {
        return Err(VerbRegistryError::new(
            340,
            "fmt-verbs-1.prepares_for_kind",
            &ctx,
            "prepares_for is only permitted on kind='prepare'",
        ));
    }

    // §§12.6 and 14 reserve these operations to the operator. A new registry
    // digest alone cannot authorize a file import, an anchor or an MCP tool.
    let canonical_name = row.name.split_whitespace().collect::<Vec<_>>().join(" ");
    for (name, id, kind, class) in [
        ("ledger anchor", "verb-ledger-anchor", VerbKind::Admin, "ac.ledger.admin"),
        ("demand vintage import", "verb-demand-vintage-import", VerbKind::Execute, "ac.operator.demand_import"),
    ] {
        if canonical_name != name && row.id != id && row.action_class != class {
            continue;
        }
        if !matches!(&row.mcp, McpProjection::Excluded { reason } if !reason.trim().is_empty()) {
            return Err(VerbRegistryError::new(546, "fmt-verbs-1.mcp_exclusion", &ctx,
                "operator commands cannot be projected over MCP"));
        }
        if row.name != name || row.id != id || row.kind != kind
            || row.action_class != class || row.status != RowStatus::Proposed
            || !row.grant_flags.is_empty() || !row.aliases.is_empty()
        {
            return Err(VerbRegistryError::new(524, "fmt-verbs-1.operator", &ctx,
                "operator commands require separate admission"));
        }
    }
    if row.aliases.iter().any(|alias| matches!(alias.split_whitespace().collect::<Vec<_>>().as_slice(),
        ["ledger", "anchor"] | ["demand", "vintage", "import"])) {
        return Err(VerbRegistryError::new(524, "fmt-verbs-1.operator", &ctx,
            "an alias cannot claim an operator command"));
    }

    // ADR-SURF-02 MCP exclusion rules: admin/attest/commit + override/licence/license/issuer.
    let lower_name = row.name.to_ascii_lowercase();
    let sensitive_name = lower_name.contains("override")
        || lower_name.contains("licence")
        || lower_name.contains("license")
        || lower_name.contains("issuer");
    if (row.kind.is_mcp_forbidden() || sensitive_name)
        && !matches!(row.mcp, McpProjection::Excluded { .. })
    {
        return Err(VerbRegistryError::new(
            546,
            "fmt-verbs-1.mcp_exclusion",
            &ctx,
            format!(
                "verb '{}' (kind={}) must be MCP-excluded per ADR-SURF-02",
                row.name,
                row.kind.as_str()
            ),
        ));
    }

    Ok(())
}

fn validate_mcp_profile_caps(
    rows: &[VerbRow],
    active_milestone: Milestone,
) -> Result<(), VerbRegistryError> {
    let mut per_cluster: BTreeMap<&str, usize> = BTreeMap::new();
    let mut total_default = 0usize;
    for row in rows {
        if !row.is_active_at(active_milestone) {
            continue;
        }
        if let McpProjection::Projected {
            cluster,
            profile: McpProfile::Default,
        } = &row.mcp
        {
            total_default += 1;
            let count = per_cluster.entry(cluster.as_str()).or_insert(0);
            *count += 1;
            if *count > MCP_MAX_TOOLS_PER_CLUSTER {
                return Err(VerbRegistryError::new(
                    526,
                    "fmt-verbs-1.mcp_cluster_cap",
                    format!("cluster '{cluster}'"),
                    format!(
                        "default-profile MCP tools in cluster '{cluster}' = {count} > {MCP_MAX_TOOLS_PER_CLUSTER}"
                    ),
                ));
            }
        }
    }
    if total_default > MCP_MAX_DEFAULT_PROFILE_TOOLS {
        return Err(VerbRegistryError::new(
            526,
            "fmt-verbs-1.mcp_default_cap",
            "registries/verbs.toml",
            format!(
                "total default-profile MCP tools = {total_default} > {MCP_MAX_DEFAULT_PROFILE_TOOLS}"
            ),
        ));
    }
    Ok(())
}

fn parse_u16_list(
    tbl: &BTreeMap<String, TomlValue>,
    ctx: &str,
    key: &str,
) -> Result<Vec<u16>, VerbRegistryError> {
    let arr = tbl.get(key).and_then(TomlValue::as_array).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.missing_field",
            ctx,
            format!("missing integer array '{key}'"),
        )
    })?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let n = item.as_u16().ok_or_else(|| {
            VerbRegistryError::new(
                526,
                "fmt-verbs-1.field_type",
                ctx,
                format!("'{key}' elements must be u16 integers"),
            )
        })?;
        out.push(n);
    }
    Ok(out)
}

fn parse_u8_list(
    tbl: &BTreeMap<String, TomlValue>,
    ctx: &str,
    key: &str,
) -> Result<Vec<u8>, VerbRegistryError> {
    let arr = tbl.get(key).and_then(TomlValue::as_array).ok_or_else(|| {
        VerbRegistryError::new(
            526,
            "fmt-verbs-1.missing_field",
            ctx,
            format!("missing integer array '{key}'"),
        )
    })?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let n = item.as_u8().ok_or_else(|| {
            VerbRegistryError::new(
                526,
                "fmt-verbs-1.field_type",
                ctx,
                format!("'{key}' elements must be u8 integers"),
            )
        })?;
        out.push(n);
    }
    Ok(out)
}

/// Extract active refusal codes from a `refusals.toml` text without duplicating full catalog compilation.
pub fn extract_active_refusal_codes(refusals_toml: &str) -> Result<BTreeSet<u16>, String> {
    let doc = parse_toml(refusals_toml).map_err(|e| format!("parse refusals.toml: {e}"))?;
    let mut set = BTreeSet::new();
    if let Some(arr) = doc.get("refusal").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(t) = item.as_table() {
                let status = t
                    .get("status")
                    .and_then(TomlValue::as_str)
                    .unwrap_or("active");
                if status == "active"
                    && let Some(code) = t.get("code").and_then(TomlValue::as_u16)
                {
                    set.insert(code);
                }
            }
        }
    }
    Ok(set)
}

/// The reserved act that the last words of a command path spell, whatever their case and dashes.
fn spelled_act<'a>(path: &str, acts: &'a BTreeSet<String>) -> Option<&'a String> {
    let words: Vec<&str> = path.split_whitespace().collect();
    let tails: Vec<String> = (0..words.len())
        .map(|from| words[from..].concat().replace(['-', '_'], ""))
        .collect();
    acts.iter()
        .find(|act| tails.iter().any(|tail| tail.eq_ignore_ascii_case(act)))
}

/// Extract the unique set of reserved act IDs from `reserved_acts.toml`.
pub fn extract_reserved_act_ids(reserved_acts_toml: &str) -> Result<BTreeSet<String>, String> {
    let doc =
        parse_toml(reserved_acts_toml).map_err(|e| format!("parse reserved_acts.toml: {e}"))?;
    let mut set = BTreeSet::new();
    if let Some(arr) = doc.get("act").and_then(TomlValue::as_array) {
        for item in arr {
            if let Some(id) = item
                .as_table()
                .and_then(|t| t.get("id"))
                .and_then(TomlValue::as_str)
            {
                set.insert(id.to_owned());
            }
        }
    }
    Ok(set)
}

/// Extract canonical `[meta].digest` from any parsed TOML document (`fdcare_core::registry::canonical_digest`).
#[must_use]
pub fn compute_doc_digest_hex(doc: &TomlDocument) -> String {
    canonical_digest(doc).to_hex()
}

/// Construct a typed `fdcare` [`CommandTemplate`].
#[must_use]
pub fn fdcare_cmd(verb: impl Into<String>, argv: Vec<String>) -> CommandTemplate {
    CommandTemplate {
        program: "fdcare".to_owned(),
        verb: verb.into(),
        argv,
    }
}

/// Format a [`CommandTemplate`] as its canonical space-separated CLI string.
#[must_use]
pub fn format_command_template(cmd: &CommandTemplate) -> String {
    if cmd.argv.is_empty() {
        format!("{} {}", cmd.program, cmd.verb)
    } else {
        format!("{} {} {}", cmd.program, cmd.verb, cmd.argv.join(" "))
    }
}

pub(crate) fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damerau_levenshtein_handles_transpositions_and_single_edits() {
        assert_eq!(damerau_levenshtein("--jsno", "--json"), 1);
        assert_eq!(damerau_levenshtein("whz", "why"), 1);
        assert_eq!(damerau_levenshtein("zhs", "zsh"), 1);
        assert_eq!(damerau_levenshtein("guied", "guide"), 1);
        assert_eq!(damerau_levenshtein("mint-human-act", "why"), 13);
        assert_eq!(
            suggest_edit_distance_1("--jsno", ["--json", "--world", "--help"]),
            Some("--json")
        );
    }

    #[test]
    fn minimal_v1_and_n_minus_1_v0_parse_and_fuzzer_is_panic_free() {
        let report = run_fmt_verbs_1_decoder_fuzz(0x55_0055, 250);
        assert_eq!(report.target, "fuzz:fmt-verbs-1");
        assert_eq!(report.panics, 0);
        assert_eq!(report.cap_breaches, 0);
        assert!(report.valid_roundtrips >= 3);
        assert!(report.rejected_malformed >= 20);
    }

    /// `INV-P8`: no name leads an agent to a verb that calls itself a reserved act.
    #[test]
    fn neither_a_name_nor_an_alias_spells_a_reserved_act() {
        let acts = extract_reserved_act_ids(PINNED_RESERVED_ACTS_TOML).expect("reserved acts");
        let load = |from: &str, to: &str| {
            let toml = build_minimal_fmt_verbs_1_toml(false);
            assert_eq!(toml.matches(from).count(), 1, "{from}");
            let opts = VerbLoadOptions {
                verify_digest: false,
                ..VerbLoadOptions::default()
            };
            VerbRegistry::from_toml(&toml.replace(from, to), Some(&acts), None, opts)
        };
        for alias in [
            "DispositionReleased",
            "disposition released",
            "disposition-released",
            "case Disposition-Released",
            "reclaim",
        ] {
            let refused = load("aliases = []", &format!("aliases = [\"{alias}\"]"))
                .expect_err("a reserved act as an alias");
            assert_eq!(
                (refused.refusal_code, refused.rule),
                (340, "fmt-verbs-1.reserved_act_name"),
                "{alias}: {refused}"
            );
        }
        let refused = load("name = \"doctor\"", "name = \"custody transfer\"")
            .expect_err("a reserved act as a name");
        assert_eq!(refused.refusal_code, 340, "{refused}");
        // Words that only contain one, or come before other words, are another command.
        for alias in ["disposition release", "custody transfer list", "reclaimed"] {
            load("aliases = []", &format!("aliases = [\"{alias}\"]"))
                .unwrap_or_else(|e| panic!("{alias}: {e}"));
        }
    }

    #[test]
    fn active_verbs_list_one_per_line_while_they_fit_and_by_cluster_after() {
        let reg = VerbRegistry::embedded_m0();
        let rows = reg.active_rows();

        let (layout, lines) = reg.active_verb_listing(rows.len());
        assert_eq!(layout, VerbListing::PerVerb);
        assert_eq!(lines.len(), rows.len());
        for (line, row) in lines.iter().zip(&rows) {
            assert!(
                line.starts_with(&format!("  {:<16} {}", row.name, row.summary)),
                "{line}"
            );
        }

        // One line short of one per verb: one line per cluster, every name and alias in full.
        let (layout, lines) = reg.active_verb_listing(rows.len() - 1);
        assert_eq!(layout, VerbListing::ByCluster);
        let clusters: Vec<&str> = rows.iter().fold(Vec::new(), |mut seen, row| {
            if !seen.contains(&row.cluster.as_str()) {
                seen.push(row.cluster.as_str());
            }
            seen
        });
        assert_eq!(lines.len(), clusters.len());
        for (line, cluster) in lines.iter().zip(&clusters) {
            let named: Vec<&str> = line
                .strip_prefix(&format!("  {cluster:<10} "))
                .unwrap_or_else(|| panic!("{line}"))
                .split("; ")
                .collect();
            let expected: Vec<String> = rows
                .iter()
                .filter(|row| row.cluster == *cluster)
                .map(|row| format!("{}{}", row.name, alias_note(row)))
                .collect();
            assert_eq!(named, expected, "cluster {cluster}");
        }
    }

    #[test]
    fn root_help_stays_under_80_lines_with_the_whole_m0_allowlist_active() {
        let all = VerbRegistry::embedded_m0().with_proposed_rows_active();
        let help = all.render_root_help();
        verify_help_budget_and_footer("root --help", &help).expect("root help < 80 + footer");
        // One line per verb does not fit beside the fixed sections, so this is the other layout.
        assert!(help.contains("ACTIVE VERBS BY CLUSTER"), "{help}");
        for row in all.active_rows() {
            assert!(help.contains(&row.name), "root help missing {}", row.name);
            for alias in &row.aliases {
                assert!(help.contains(alias.as_str()), "root help missing {alias}");
            }
        }
    }
}
