//! All 12 §28.5 `fdcare robot-docs` topics generated strictly from authoritative registries
//! (`fdcare-cli::robot_docs`, layer `U`; plan §28.5, §28.13; `BD-055`, `GATE-PARITY-DC-01`).
//!
//! # Hard Program Rules
//!
//! - Zero hand-kept verb list: `guide`, `schema`, `degraded`, and `examples` derive every verb
//!   entry directly from [`VerbRegistry`].
//! - `guide` stays `< 80` lines and ends with the exact 4-line `AGENT/AUTOMATION` footer.
//! - `reserved-acts` lists all 41 rows from `registries/reserved_acts.toml` as
//!   `"agent prepares, human performs"` with `authorizer`, `performer`, and `observer` roles named.
//! - Every JSON payload obeys `G-NAKED` (zero bare JSON integers/floats inside `data.robot_docs`;
//!   counts, exit numbers, and codes are rendered as strings) and stays `<= 32,768 B` inside a
//!   sealed `FMT-ENV-1` envelope (paginating `refusals` deterministically with `PageInfo`).
//! - Unknown topic or unknown `schema <target>` refuses `FDCARE-REF-346` (exit `2`) with either
//!   a Damerau-Levenshtein edit-distance-1 `fix_cmd` or an `id_discovery` command.
//! - `#![forbid(unsafe_code)]`, deterministic output, zero ANSI escapes.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use fdcare_claim::envelope::{JsonObject, JsonValue, ListPage, NextAction};
use fdcare_claim::noclaim::NO_CLAIM_FLAG_KEYS;
use fdcare_core::refusal::{CommandTemplate, RefusalCatalog};
use fdcare_core::registry::{TomlValue, canonical_digest, parse_toml};

use crate::verbs::{
    AGENT_AUTOMATION_FOOTER_LINES, HELP_MAX_LINES, PINNED_ALLOWLIST_TOML, PINNED_FORMATS_TOML,
    PINNED_INTERLOCKS_TOML, PINNED_NO_CLAIM_WORDS_TOML, PINNED_RESERVED_ACTS_TOML, VerbListing,
    VerbRegistry, VerbRow, fdcare_cmd, format_command_template, suggest_edit_distance_1,
};

/// Canonical ordered list of all 12 §28.5 `fdcare robot-docs` topics.
pub const ROBOT_DOCS_TOPICS: [&str; 12] = [
    "guide",
    "schema",
    "exit-codes",
    "refusals",
    "lexicon",
    "interlocks",
    "flags",
    "autonomy",
    "reserved-acts",
    "worlds",
    "degraded",
    "examples",
];

/// Default page size for `fdcare robot-docs refusals --json` so every sealed `FMT-ENV-1` page
/// fits cleanly inside `MAX_ENVELOPE_BYTES` (32,768 B).
pub const DEFAULT_REFUSALS_PAGE_LIMIT: usize = 30;

/// Maximum permitted page size for `fdcare robot-docs refusals --json` (keeps every envelope
/// strictly `<= 32,768 B`).
pub const MAX_REFUSALS_PAGE_LIMIT: usize = 45;

/// Typed enumeration of the 12 §28.5 `robot-docs` topics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RobotDocsTopic {
    Guide,
    Schema,
    ExitCodes,
    Refusals,
    Lexicon,
    Interlocks,
    Flags,
    Autonomy,
    ReservedActs,
    Worlds,
    Degraded,
    Examples,
}

impl RobotDocsTopic {
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "guide" => Some(Self::Guide),
            "schema" => Some(Self::Schema),
            "exit-codes" => Some(Self::ExitCodes),
            "refusals" => Some(Self::Refusals),
            "lexicon" => Some(Self::Lexicon),
            "interlocks" => Some(Self::Interlocks),
            "flags" => Some(Self::Flags),
            "autonomy" => Some(Self::Autonomy),
            "reserved-acts" => Some(Self::ReservedActs),
            "worlds" => Some(Self::Worlds),
            "degraded" => Some(Self::Degraded),
            "examples" => Some(Self::Examples),
            _ => None,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Guide => "guide",
            Self::Schema => "schema",
            Self::ExitCodes => "exit-codes",
            Self::Refusals => "refusals",
            Self::Lexicon => "lexicon",
            Self::Interlocks => "interlocks",
            Self::Flags => "flags",
            Self::Autonomy => "autonomy",
            Self::ReservedActs => "reserved-acts",
            Self::Worlds => "worlds",
            Self::Degraded => "degraded",
            Self::Examples => "examples",
        }
    }

    #[must_use]
    pub const fn schema_id(self) -> &'static str {
        match self {
            Self::Guide => "fdcare.robot_docs.guide/1",
            Self::Schema => "fdcare.robot_docs.schema/1",
            Self::ExitCodes => "fdcare.robot_docs.exit_codes/1",
            Self::Refusals => "fdcare.robot_docs.refusals/1",
            Self::Lexicon => "fdcare.robot_docs.lexicon/1",
            Self::Interlocks => "fdcare.robot_docs.interlocks/1",
            Self::Flags => "fdcare.robot_docs.flags/1",
            Self::Autonomy => "fdcare.robot_docs.autonomy/1",
            Self::ReservedActs => "fdcare.robot_docs.reserved_acts/1",
            Self::Worlds => "fdcare.robot_docs.worlds/1",
            Self::Degraded => "fdcare.robot_docs.degraded/1",
            Self::Examples => "fdcare.robot_docs.examples/1",
        }
    }
}

/// Authoritative registry snapshots loaded for rendering the 12 `robot-docs` topics.
#[derive(Debug, Clone)]
pub struct RobotDocsSources {
    pub no_claim_words_toml: String,
    pub interlocks_toml: String,
    pub reserved_acts_toml: String,
    pub allowlist_toml: String,
    pub formats_toml: String,
}

impl Default for RobotDocsSources {
    fn default() -> Self {
        Self::embedded()
    }
}

impl RobotDocsSources {
    #[must_use]
    pub fn embedded() -> Self {
        Self {
            no_claim_words_toml: PINNED_NO_CLAIM_WORDS_TOML.to_owned(),
            interlocks_toml: PINNED_INTERLOCKS_TOML.to_owned(),
            reserved_acts_toml: PINNED_RESERVED_ACTS_TOML.to_owned(),
            allowlist_toml: PINNED_ALLOWLIST_TOML.to_owned(),
            formats_toml: PINNED_FORMATS_TOML.to_owned(),
        }
    }

    #[must_use]
    pub fn from_dir_or_embedded(dir: Option<&Path>) -> Self {
        let Some(d) = dir else {
            return Self::embedded();
        };
        let load = |file: &str, fallback: &str| -> String {
            fs::read_to_string(d.join(file)).unwrap_or_else(|_| fallback.to_owned())
        };
        Self {
            no_claim_words_toml: load("no_claim_words.toml", PINNED_NO_CLAIM_WORDS_TOML),
            interlocks_toml: load("interlocks.toml", PINNED_INTERLOCKS_TOML),
            reserved_acts_toml: load("reserved_acts.toml", PINNED_RESERVED_ACTS_TOML),
            allowlist_toml: load("allowlist.toml", PINNED_ALLOWLIST_TOML),
            formats_toml: load("formats.toml", PINNED_FORMATS_TOML),
        }
    }
}

/// Pagination and optional target selector for `fdcare robot-docs <topic> [<target>]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RobotDocsQuery {
    pub target: Option<String>,
    pub cursor: usize,
    pub limit: Option<usize>,
}

/// Rendered output for a single `robot-docs` topic (both human plain text and `G-NAKED`-safe JSON
/// object ready to mount inside `FMT-ENV-1` `data.robot_docs`).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedRobotDoc {
    pub topic: RobotDocsTopic,
    pub text: String,
    pub data_object: JsonObject,
    pub list_page: Option<ListPage>,
    pub next_actions: Vec<NextAction>,
    pub source_digest: String,
}

/// Error returned on unknown `robot-docs` topic or unknown `schema <target>` (`FDCARE-REF-346`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RobotDocsError {
    pub detail: String,
    pub suggestion: Option<String>,
    pub fix_cmd: CommandTemplate,
}

/// Resolve a topic name, returning a `346` error with edit-distance-1 or `id_discovery` command
/// when the topic is not one of the 12 §28.5 topics.
pub fn resolve_topic(raw: &str) -> Result<RobotDocsTopic, RobotDocsError> {
    if let Some(t) = RobotDocsTopic::parse(raw) {
        return Ok(t);
    }
    let suggestion =
        suggest_edit_distance_1(raw, ROBOT_DOCS_TOPICS.iter().copied()).map(str::to_owned);
    let fix_cmd = match &suggestion {
        Some(s) => fdcare_cmd("robot-docs", vec![s.clone()]),
        None => fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
    };
    let hint_note = match &suggestion {
        Some(s) => format!("did you mean `fdcare robot-docs {s}`?"),
        None => format!(
            "valid topics: {}; run `fdcare robot-docs guide`",
            ROBOT_DOCS_TOPICS.join(", ")
        ),
    };
    Err(RobotDocsError {
        detail: format!("unknown robot-docs topic '{raw}'; {hint_note}"),
        suggestion,
        fix_cmd,
    })
}

/// Render any of the 12 §28.5 `robot-docs` topics deterministically from authoritative registries.
pub fn render_topic(
    topic: RobotDocsTopic,
    query: &RobotDocsQuery,
    verbs: &VerbRegistry,
    catalog: &RefusalCatalog,
    sources: &RobotDocsSources,
) -> Result<RenderedRobotDoc, RobotDocsError> {
    if topic != RobotDocsTopic::Schema
        && let Some(extra) = &query.target
    {
        return Err(RobotDocsError {
            detail: format!(
                "topic '{}' does not accept target argument '{extra}'; only `robot-docs schema [<FMT|verb>]` accepts a target",
                topic.as_str()
            ),
            suggestion: None,
            fix_cmd: fdcare_cmd("robot-docs", vec![topic.as_str().to_owned()]),
        });
    }

    match topic {
        RobotDocsTopic::Guide => Ok(render_guide(verbs, catalog)),
        RobotDocsTopic::Schema => render_schema(query.target.as_deref(), verbs, sources),
        RobotDocsTopic::ExitCodes => Ok(render_exit_codes(catalog)),
        RobotDocsTopic::Refusals => Ok(render_refusals(query, catalog)),
        RobotDocsTopic::Lexicon => Ok(render_lexicon(sources)),
        RobotDocsTopic::Interlocks => Ok(render_interlocks(sources)),
        RobotDocsTopic::Flags => Ok(render_flags()),
        RobotDocsTopic::Autonomy => Ok(render_autonomy(verbs, sources)),
        RobotDocsTopic::ReservedActs => Ok(render_reserved_acts(sources)),
        RobotDocsTopic::Worlds => Ok(render_worlds(verbs, sources)),
        RobotDocsTopic::Degraded => Ok(render_degraded(verbs)),
        RobotDocsTopic::Examples => Ok(render_examples(verbs)),
    }
}

// ============================================================================
// Topic 1: guide (< 80 lines, exact 4-line AGENT/AUTOMATION footer)
// ============================================================================

fn render_guide(verbs: &VerbRegistry, catalog: &RefusalCatalog) -> RenderedRobotDoc {
    let active = verbs.active_rows();
    let short_v = &verbs.digest()[..verbs.digest().len().min(12)];
    let short_r = &catalog.refusals_digest()[..catalog.refusals_digest().len().min(12)];

    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs guide (milestone={} verbs={} refusals={})",
        verbs.active_milestone().as_str(),
        short_v,
        short_r
    ));
    lines.push(String::new());
    lines.push("HARD RULES:".to_owned());
    lines.push(
        "  - Reserved human acts (41): agent prepares, human performs (INV-P8; 340).".to_owned(),
    );
    lines.push(
        "  - Real deployment lane closed through M4 (Sim/Replay/Shadow only; 325).".to_owned(),
    );
    lines.push(
        "  - Every --json output is a sealed FMT-ENV-1 envelope (12 §S12 flags false).".to_owned(),
    );
    lines.push("  - Never exit 1; non-TTY never prompts, pages, or emits ANSI color.".to_owned());
    lines.push(String::new());

    let mut tail = vec![
        String::new(),
        format!("ROBOT-DOCS TOPICS (12): {}", ROBOT_DOCS_TOPICS.join(", ")),
        "EXIT CODES: 0 ok | 2 usage (346) | 3 input | 4 partial | 5 temp | 6 stale | 7 policy/safety | 8 verify/allowlist | 9 unknown-effect (reconcile)"
            .to_owned(),
        String::new(),
    ];
    tail.extend(AGENT_AUTOMATION_FOOTER_LINES.map(str::to_owned));

    // The listing gets what the header line, the lines above it and the tail leave.
    let budget = HELP_MAX_LINES.saturating_sub(lines.len() + 1 + tail.len());
    let (layout, listing) = verbs.active_verb_listing(budget);
    lines.push(match layout {
        VerbListing::PerVerb => format!(
            "ACTIVE VERBS ({}, generated from registries/verbs.toml):",
            active.len()
        ),
        VerbListing::ByCluster => format!(
            "ACTIVE VERBS ({}) BY CLUSTER (generated from registries/verbs.toml; `fdcare <verb> \
             --help` describes each):",
            active.len()
        ),
    });
    lines.extend(listing);
    lines.extend(tail);
    let text = format!("{}\n", lines.join("\n"));

    let mut data = JsonObject::new();
    data.insert("topic", JsonValue::Str("guide".to_owned()));
    data.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Guide.schema_id().to_owned()),
    );
    data.insert(
        "milestone",
        JsonValue::Str(verbs.active_milestone().as_str().to_owned()),
    );
    data.insert("verbs_digest", JsonValue::Str(verbs.digest().to_owned()));
    data.insert(
        "refusals_digest",
        JsonValue::Str(catalog.refusals_digest().to_owned()),
    );
    data.insert(
        "active_verb_count",
        JsonValue::Str(active.len().to_string()),
    );
    data.insert(
        "active_verbs",
        JsonValue::Array(
            active
                .iter()
                .map(|r| JsonValue::Str(r.name.clone()))
                .collect(),
        ),
    );
    data.insert(
        "topics",
        JsonValue::Array(
            ROBOT_DOCS_TOPICS
                .iter()
                .map(|t| JsonValue::Str((*t).to_owned()))
                .collect(),
        ),
    );
    data.insert("line_count", JsonValue::Str(lines.len().to_string()));
    data.insert("guide_text", JsonValue::Str(text.clone()));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Guide,
        text,
        data_object: data,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["examples".to_owned()]),
            why: "inspect canonical active M0 verb examples".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: verbs.digest().to_owned(),
    }
}

// ============================================================================
// Topic 2: schema [<FMT|verb>]
// ============================================================================

struct FormatEntry {
    id: String,
    owner_section: String,
    owning_bead: String,
    version: String,
    n_minus_1_version: String,
    codec: String,
    freeze_status: String,
    status: String,
    milestone: String,
    decoder_crate: String,
    decoder_module: String,
    fuzz_target: String,
}

fn parse_formats_entries(raw: &str) -> (String, Vec<FormatEntry>) {
    let Ok(doc) = parse_toml(raw) else {
        return (String::new(), Vec::new());
    };
    let digest = canonical_digest(&doc).to_hex();
    let mut out = Vec::new();
    if let Some(arr) = doc.get("format").and_then(TomlValue::as_array) {
        for item in arr {
            let Some(t) = item.as_table() else { continue };
            let s = |k: &str| {
                t.get(k)
                    .and_then(TomlValue::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            let id = s("id");
            if id.is_empty() {
                continue;
            }
            out.push(FormatEntry {
                id,
                owner_section: s("owner_section"),
                owning_bead: s("owning_bead"),
                version: s("version"),
                n_minus_1_version: s("n_minus_1_version"),
                codec: s("codec"),
                freeze_status: s("freeze_status"),
                status: s("status"),
                milestone: s("milestone"),
                decoder_crate: s("decoder_crate"),
                decoder_module: s("decoder_module"),
                fuzz_target: s("fuzz_target"),
            });
        }
    }
    (digest, out)
}

fn render_schema(
    target: Option<&str>,
    verbs: &VerbRegistry,
    sources: &RobotDocsSources,
) -> Result<RenderedRobotDoc, RobotDocsError> {
    let (formats_digest, formats) = parse_formats_entries(&sources.formats_toml);

    if let Some(raw_target) = target {
        let q = raw_target.trim();
        // 1. Exact FMT-* match in registries/formats.toml.
        if let Some(fmt_row) = formats.iter().find(|f| f.id == q) {
            let text = format!(
                "schema format: {}\n\
                 owner_section: {}\n\
                 owning_bead: {}\n\
                 version: {} (n_minus_1={})\n\
                 codec: {}\n\
                 freeze_status: {} (status={} milestone={})\n\
                 decoder: {}::{}\n\
                 fuzz_target: {}\n",
                fmt_row.id,
                fmt_row.owner_section,
                fmt_row.owning_bead,
                fmt_row.version,
                fmt_row.n_minus_1_version,
                fmt_row.codec,
                fmt_row.freeze_status,
                fmt_row.status,
                fmt_row.milestone,
                fmt_row.decoder_crate,
                fmt_row.decoder_module,
                if fmt_row.fuzz_target.is_empty() {
                    "none"
                } else {
                    &fmt_row.fuzz_target
                }
            );
            let mut obj = JsonObject::new();
            obj.insert("topic", JsonValue::Str("schema".to_owned()));
            obj.insert(
                "schema",
                JsonValue::Str(RobotDocsTopic::Schema.schema_id().to_owned()),
            );
            obj.insert("target_kind", JsonValue::Str("format".to_owned()));
            obj.insert("id", JsonValue::Str(fmt_row.id.clone()));
            obj.insert(
                "owner_section",
                JsonValue::Str(fmt_row.owner_section.clone()),
            );
            obj.insert("owning_bead", JsonValue::Str(fmt_row.owning_bead.clone()));
            obj.insert("version", JsonValue::Str(fmt_row.version.clone()));
            obj.insert(
                "n_minus_1_version",
                JsonValue::Str(fmt_row.n_minus_1_version.clone()),
            );
            obj.insert("codec", JsonValue::Str(fmt_row.codec.clone()));
            obj.insert(
                "freeze_status",
                JsonValue::Str(fmt_row.freeze_status.clone()),
            );
            obj.insert("status", JsonValue::Str(fmt_row.status.clone()));
            obj.insert("milestone", JsonValue::Str(fmt_row.milestone.clone()));
            obj.insert(
                "decoder_crate",
                JsonValue::Str(fmt_row.decoder_crate.clone()),
            );
            obj.insert(
                "decoder_module",
                JsonValue::Str(fmt_row.decoder_module.clone()),
            );
            obj.insert("fuzz_target", JsonValue::Str(fmt_row.fuzz_target.clone()));
            obj.insert("formats_digest", JsonValue::Str(formats_digest.clone()));

            return Ok(RenderedRobotDoc {
                topic: RobotDocsTopic::Schema,
                text,
                data_object: obj,
                list_page: None,
                next_actions: vec![NextAction {
                    command: fdcare_cmd("robot-docs", vec!["schema".to_owned()]),
                    why: "list all format and active verb schemas".to_owned(),
                    requires: "none".to_owned(),
                }],
                source_digest: formats_digest,
            });
        }

        // 2. Match a verb name or alias in registries/verbs.toml.
        if let Some(row) = verbs.by_name(q) {
            return Ok(render_verb_schema_doc(row, verbs.digest()));
        }

        // 3. Unknown schema target -> 346 with edit-distance-1 suggestion or id_discovery.
        let mut candidates: Vec<&str> = formats.iter().map(|f| f.id.as_str()).collect();
        for row in verbs.all_rows() {
            candidates.push(row.name.as_str());
        }
        let suggestion = suggest_edit_distance_1(q, candidates).map(str::to_owned);
        let fix_cmd = match &suggestion {
            Some(s) => fdcare_cmd("robot-docs", vec!["schema".to_owned(), s.clone()]),
            None => fdcare_cmd("robot-docs", vec!["schema".to_owned()]),
        };
        let detail = match &suggestion {
            Some(s) => {
                format!("unknown schema target '{q}'; did you mean `fdcare robot-docs schema {s}`?")
            }
            None => format!(
                "unknown schema target '{q}'; run `fdcare robot-docs schema` to list valid FMT-* and verb targets"
            ),
        };
        return Err(RobotDocsError {
            detail,
            suggestion,
            fix_cmd,
        });
    }

    // Index mode: list frozen/active M0 formats + all active M0 verb schemas from verbs.toml.
    let active_verbs = verbs.active_rows();
    let frozen_formats: Vec<&FormatEntry> = formats
        .iter()
        .filter(|f| f.freeze_status == "frozen" || f.id == "FMT-VERBS-1")
        .collect();

    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs schema (formats_total={} active_verbs={})",
        formats.len(),
        active_verbs.len()
    ));
    lines.push("Use `fdcare robot-docs schema <FMT-ID|verb>` for full details.".to_owned());
    lines.push(String::new());
    lines.push("FROZEN/KEY M0 FORMATS:".to_owned());
    for f in &frozen_formats {
        lines.push(format!(
            "  {:<18} v={} codec={} freeze={} bead={}",
            f.id, f.version, f.codec, f.freeze_status, f.owning_bead
        ));
    }
    lines.push(String::new());
    lines.push("ACTIVE M0 VERB SCHEMAS (from registries/verbs.toml):".to_owned());
    for r in &active_verbs {
        lines.push(format!(
            "  {:<16} in={} out={} kind={} bead={}",
            r.name,
            r.input_schema,
            r.output_schema,
            r.kind.as_str(),
            r.bead
        ));
    }
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("schema".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Schema.schema_id().to_owned()),
    );
    obj.insert("target_kind", JsonValue::Str("index".to_owned()));
    obj.insert("formats_digest", JsonValue::Str(formats_digest));
    obj.insert("verbs_digest", JsonValue::Str(verbs.digest().to_owned()));
    obj.insert("formats_total", JsonValue::Str(formats.len().to_string()));
    obj.insert(
        "key_formats",
        JsonValue::Array(
            frozen_formats
                .iter()
                .map(|f| {
                    let mut fo = JsonObject::new();
                    fo.insert("id", JsonValue::Str(f.id.clone()));
                    fo.insert("version", JsonValue::Str(f.version.clone()));
                    fo.insert("codec", JsonValue::Str(f.codec.clone()));
                    fo.insert("freeze_status", JsonValue::Str(f.freeze_status.clone()));
                    JsonValue::Object(fo)
                })
                .collect(),
        ),
    );
    obj.insert(
        "active_verbs",
        JsonValue::Array(
            active_verbs
                .iter()
                .map(|r| {
                    let mut vo = JsonObject::new();
                    vo.insert("name", JsonValue::Str(r.name.clone()));
                    vo.insert("input_schema", JsonValue::Str(r.input_schema.clone()));
                    vo.insert("output_schema", JsonValue::Str(r.output_schema.clone()));
                    vo.insert("kind", JsonValue::Str(r.kind.as_str().to_owned()));
                    JsonValue::Object(vo)
                })
                .collect(),
        ),
    );

    Ok(RenderedRobotDoc {
        topic: RobotDocsTopic::Schema,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd(
                "robot-docs",
                vec!["schema".to_owned(), "FMT-VERBS-1".to_owned()],
            ),
            why: "inspect the frozen FMT-VERBS-1 verb registry format".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: verbs.digest().to_owned(),
    })
}

fn render_verb_schema_doc(row: &VerbRow, verbs_digest: &str) -> RenderedRobotDoc {
    let text = format!(
        "schema verb: {} (id={})\n\
         cluster: {} | kind: {} | milestone: {} | status: {} | bead: {}\n\
         action_class: {}\n\
         worlds: {}\n\
         input_schema: {}\n\
         output_schema: {}\n\
         args: {}\n\
         flags: {}\n\
         exits: {}\n\
         refusals: {}\n\
         idempotency: {} | dry_run: {} | latency: {} | timeout_s: {}\n\
         summary: {}\n",
        row.name,
        row.id,
        row.cluster,
        row.kind.as_str(),
        row.milestone.as_str(),
        row.status.as_str(),
        row.bead,
        row.action_class,
        row.worlds.join(", "),
        row.input_schema,
        row.output_schema,
        if row.args.is_empty() {
            "none".to_owned()
        } else {
            row.args.join(" ")
        },
        row.flags.join(" "),
        row.exits
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        row.refusals
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        row.idempotency.as_str(),
        row.dry_run.as_str(),
        row.latency.as_str(),
        row.default_timeout_s,
        row.summary,
    );

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("schema".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Schema.schema_id().to_owned()),
    );
    obj.insert("target_kind", JsonValue::Str("verb".to_owned()));
    obj.insert("id", JsonValue::Str(row.id.clone()));
    obj.insert("name", JsonValue::Str(row.name.clone()));
    obj.insert(
        "aliases",
        JsonValue::Array(row.aliases.iter().cloned().map(JsonValue::Str).collect()),
    );
    obj.insert("cluster", JsonValue::Str(row.cluster.clone()));
    obj.insert(
        "milestone",
        JsonValue::Str(row.milestone.as_str().to_owned()),
    );
    obj.insert("status", JsonValue::Str(row.status.as_str().to_owned()));
    obj.insert("kind", JsonValue::Str(row.kind.as_str().to_owned()));
    obj.insert("action_class", JsonValue::Str(row.action_class.clone()));
    obj.insert(
        "worlds",
        JsonValue::Array(row.worlds.iter().cloned().map(JsonValue::Str).collect()),
    );
    obj.insert("input_schema", JsonValue::Str(row.input_schema.clone()));
    obj.insert("output_schema", JsonValue::Str(row.output_schema.clone()));
    obj.insert(
        "args",
        JsonValue::Array(row.args.iter().cloned().map(JsonValue::Str).collect()),
    );
    obj.insert(
        "flags",
        JsonValue::Array(row.flags.iter().cloned().map(JsonValue::Str).collect()),
    );
    obj.insert(
        "exits",
        JsonValue::Array(
            row.exits
                .iter()
                .map(|e| JsonValue::Str(e.to_string()))
                .collect(),
        ),
    );
    obj.insert(
        "refusals",
        JsonValue::Array(
            row.refusals
                .iter()
                .map(|c| JsonValue::Str(c.to_string()))
                .collect(),
        ),
    );
    obj.insert(
        "idempotency",
        JsonValue::Str(row.idempotency.as_str().to_owned()),
    );
    obj.insert("dry_run", JsonValue::Str(row.dry_run.as_str().to_owned()));
    obj.insert("latency", JsonValue::Str(row.latency.as_str().to_owned()));
    obj.insert(
        "default_timeout_s",
        JsonValue::Str(row.default_timeout_s.to_string()),
    );
    obj.insert("bead", JsonValue::Str(row.bead.clone()));
    obj.insert("summary", JsonValue::Str(row.summary.clone()));
    obj.insert("verbs_digest", JsonValue::Str(verbs_digest.to_owned()));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Schema,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
            why: "return to concise robot-docs guide".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: verbs_digest.to_owned(),
    }
}

// ============================================================================
// Topic 3: exit-codes (71 declared refusal families, exit 0/4 + 2..=9, never 1)
// ============================================================================

fn render_exit_codes(catalog: &RefusalCatalog) -> RenderedRobotDoc {
    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs exit-codes (families={} families_digest={})",
        catalog.families().len(),
        catalog.families_digest()
    ));
    lines.push("NOTE: exit 1 is NEVER used; exit 0 = ok, exit 4 = partial/degraded, exits 2..=9 = refusal families.".to_owned());
    lines.push(String::new());
    lines.push("EXIT CLASSES:".to_owned());
    let exit_descriptions = [
        ("0", "ok", "Command completed with zero refusal."),
        (
            "2",
            "AUTH-USAGE",
            "Usage, unknown flag/verb/topic/id (346) or unbound world (345).",
        ),
        (
            "3",
            "INPUT/STATE",
            "Invalid input, missing precondition, or custody/domain state refusal.",
        ),
        (
            "4",
            "PARTIAL/DEGRADED",
            "Partial or degraded result (e.g. non-fatal component warning or batch mix).",
        ),
        (
            "5",
            "TRANSIENT/IO",
            "Temporary resource, lease, or transport failure (retryable).",
        ),
        (
            "6",
            "STALE",
            "Stale snapshot, anchor, or edition (refresh snapshot and retry).",
        ),
        (
            "7",
            "POLICY/SAFETY",
            "Hard program rule, Real closed (325), reserved act (340), no-claim (490), naked number (494).",
        ),
        (
            "8",
            "VERIFY/ALLOWLIST",
            "Digest/witness/flag tamper (235/237/239), off-allowlist verb/crate (524), contract defect (526).",
        ),
        (
            "9",
            "UNKNOWN-EFFECT",
            "Unknown external effect (506/516): MUST reconcile via occurrence_key, never blind retry.",
        ),
    ];
    for (ex, label, desc) in exit_descriptions {
        lines.push(format!("  exit {ex} [{label}]: {desc}"));
    }
    lines.push(String::new());
    lines.push(format!(
        "DECLARED REFUSAL SUB-FAMILIES ({}):",
        catalog.families().len()
    ));
    let mut families_json = Vec::with_capacity(catalog.families().len());
    for fam in catalog.families().values() {
        lines.push(format!(
            "  {:<24} exit={} default_recovery={} codes={}",
            fam.id,
            fam.exit,
            fam.recovery,
            fam.codes.len()
        ));
        let mut fo = JsonObject::new();
        fo.insert("name", JsonValue::Str(fam.id.clone()));
        fo.insert("exit", JsonValue::Str(fam.exit.to_string()));
        fo.insert("default_recovery", JsonValue::Str(fam.recovery.clone()));
        fo.insert("code_count", JsonValue::Str(fam.codes.len().to_string()));
        families_json.push(JsonValue::Object(fo));
    }
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("exit-codes".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::ExitCodes.schema_id().to_owned()),
    );
    obj.insert(
        "families_digest",
        JsonValue::Str(catalog.families_digest().to_owned()),
    );
    obj.insert(
        "family_count",
        JsonValue::Str(catalog.families().len().to_string()),
    );
    obj.insert("never_exits_one", JsonValue::Bool(true));
    obj.insert("families", JsonValue::Array(families_json));

    RenderedRobotDoc {
        topic: RobotDocsTopic::ExitCodes,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["refusals".to_owned()]),
            why: "browse all active refusal codes with recovery and fix_cmd".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: catalog.families_digest().to_owned(),
    }
}

// ============================================================================
// Topic 4: refusals (all 360 active + 4 tombstones; paginated in JSON <=32KiB)
// ============================================================================

/// Add a refusal's registered fix under the name that says whether it can run.
///
/// `fix_cmd` holds only a command the active verb set admits. A registered
/// command that is not active yet goes to `planned_fix_cmd`, because running it
/// now would only earn a second refusal.
pub fn insert_fix(
    obj: &mut JsonObject,
    live: Option<&CommandTemplate>,
    planned: Option<&CommandTemplate>,
) {
    let (key, cmd) = match (live, planned) {
        (Some(cmd), _) => ("fix_cmd", cmd),
        (None, Some(cmd)) => ("planned_fix_cmd", cmd),
        (None, None) => return,
    };
    obj.insert(key, JsonValue::Str(format_command_template(cmd)));
}

fn render_refusals(query: &RobotDocsQuery, catalog: &RefusalCatalog) -> RenderedRobotDoc {
    let active_entries: Vec<_> = catalog.active_entries().values().collect();
    let total = active_entries.len();
    let tombstones: Vec<_> = catalog.tombstoned_entries().values().collect();

    // Human text mode renders the full catalog compactly (1 line per code).
    let mut lines = Vec::with_capacity(total + tombstones.len() + 6);
    lines.push(format!(
        "fdcare robot-docs refusals (active={} tombstoned={} refusals_digest={})",
        total,
        tombstones.len(),
        catalog.refusals_digest()
    ));
    for e in &active_entries {
        lines.push(format!(
            "  {} {} [{} exit={} recovery={}] fix: {}{}",
            e.id,
            e.name,
            e.family,
            e.exit.as_u8(),
            e.recovery.kind_name(),
            e.fix_hint,
            if e.live_fix_cmd.is_none() && e.planned_fix_cmd.is_some() {
                " (not available yet)"
            } else {
                ""
            }
        ));
    }
    lines.push(format!("TOMBSTONES ({}):", tombstones.len()));
    for t in &tombstones {
        lines.push(format!(
            "  {} (superseded_by=FDCARE-REF-{:03}): {}",
            t.id,
            t.superseded_by.as_u16(),
            t.fix_hint
        ));
    }
    let text = format!("{}\n", lines.join("\n"));

    // JSON mode paginates strictly within MAX_ENVELOPE_BYTES (32,768 B) with zero bare numbers.
    let limit = query
        .limit
        .unwrap_or(DEFAULT_REFUSALS_PAGE_LIMIT)
        .clamp(1, MAX_REFUSALS_PAGE_LIMIT);
    let offset = query.cursor.min(total);
    let end = offset.saturating_add(limit).min(total);
    let slice = &active_entries[offset..end];

    let mut items_json = Vec::with_capacity(slice.len());
    for e in slice {
        let mut eo = JsonObject::new();
        eo.insert("id", JsonValue::Str(e.id.clone()));
        eo.insert("code", JsonValue::Str(e.code.as_u16().to_string()));
        eo.insert("name", JsonValue::Str(e.name.clone()));
        eo.insert("family", JsonValue::Str(e.family.clone()));
        eo.insert("exit", JsonValue::Str(e.exit.as_u8().to_string()));
        eo.insert(
            "recovery",
            JsonValue::Str(e.recovery.kind_name().to_owned()),
        );
        eo.insert("fix_hint", JsonValue::Str(e.fix_hint.clone()));
        insert_fix(&mut eo, e.live_fix_cmd.as_ref(), e.planned_fix_cmd.as_ref());
        items_json.push(JsonValue::Object(eo));
    }

    let tombstones_json: Vec<JsonValue> = tombstones
        .iter()
        .map(|t| {
            let mut to = JsonObject::new();
            to.insert("id", JsonValue::Str(t.id.clone()));
            to.insert("code", JsonValue::Str(t.code.as_u16().to_string()));
            to.insert(
                "superseded_by",
                JsonValue::Str(format!("FDCARE-REF-{:03}", t.superseded_by.as_u16())),
            );
            JsonValue::Object(to)
        })
        .collect();

    let next_cursor = if end < total {
        Some(end.to_string())
    } else {
        None
    };

    let list_page = ListPage::new(
        u32::try_from(limit).unwrap_or(30),
        Some(offset.to_string()),
        next_cursor.clone(),
        end < total,
    )
    .expect("valid refusals page limit");

    let mut next_actions = Vec::new();
    if let Some(nc) = next_cursor {
        next_actions.push(NextAction {
            command: fdcare_cmd(
                "robot-docs",
                vec![
                    "refusals".to_owned(),
                    "--cursor".to_owned(),
                    nc,
                    "--limit".to_owned(),
                    limit.to_string(),
                ],
            ),
            why: format!("fetch next refusal page ({end}..{total})"),
            requires: "none".to_owned(),
        });
    } else {
        next_actions.push(NextAction {
            command: fdcare_cmd("why", vec!["340".to_owned()]),
            why: "inspect ReservedActByAgent refusal details".to_owned(),
            requires: "none".to_owned(),
        });
    }

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("refusals".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Refusals.schema_id().to_owned()),
    );
    obj.insert(
        "refusals_digest",
        JsonValue::Str(catalog.refusals_digest().to_owned()),
    );
    obj.insert(
        "families_digest",
        JsonValue::Str(catalog.families_digest().to_owned()),
    );
    obj.insert("active_count", JsonValue::Str(total.to_string()));
    obj.insert(
        "tombstoned_count",
        JsonValue::Str(tombstones.len().to_string()),
    );
    obj.insert("page_offset", JsonValue::Str(offset.to_string()));
    obj.insert("page_count", JsonValue::Str(slice.len().to_string()));
    obj.insert("items", JsonValue::Array(items_json));
    obj.insert("tombstones", JsonValue::Array(tombstones_json));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Refusals,
        text,
        data_object: obj,
        list_page: Some(list_page),
        next_actions,
        source_digest: catalog.refusals_digest().to_owned(),
    }
}

// ============================================================================
// Topic 5: lexicon (§11.5 no_claim_words.toml permitted forms)
// ============================================================================

fn render_lexicon(sources: &RobotDocsSources) -> RenderedRobotDoc {
    let doc = parse_toml(&sources.no_claim_words_toml).expect("no_claim_words.toml parses");
    let digest = canonical_digest(&doc).to_hex();
    let arr = doc
        .get("word")
        .and_then(TomlValue::as_array)
        .map_or(&[][..], |a| a);

    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs lexicon (§11.5 G-NOCLAIM-DC; refusal=FDCARE-REF-490 exit=7 words={} digest={})",
        arr.len(),
        digest
    ));
    lines.push("Replace every banned claim phrase with its permitted factual form:".to_owned());

    let mut words_json = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(t) = item.as_table() else { continue };
        let id = t.get("id").and_then(TomlValue::as_str).unwrap_or("");
        let phrase = t.get("phrase").and_then(TomlValue::as_str).unwrap_or("");
        let permitted: Vec<String> = t
            .get("permitted")
            .and_then(TomlValue::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(TomlValue::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        lines.push(format!(
            "  [{id}] banned=\"{phrase}\" -> permitted: {}",
            permitted.join(" | ")
        ));
        let mut wo = JsonObject::new();
        wo.insert("id", JsonValue::Str(id.to_owned()));
        wo.insert("banned_phrase", JsonValue::Str(phrase.to_owned()));
        wo.insert(
            "permitted_forms",
            JsonValue::Array(permitted.into_iter().map(JsonValue::Str).collect()),
        );
        words_json.push(JsonValue::Object(wo));
    }
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("lexicon".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Lexicon.schema_id().to_owned()),
    );
    obj.insert("guard", JsonValue::Str("G-NOCLAIM-DC".to_owned()));
    obj.insert("refusal_code", JsonValue::Str("FDCARE-REF-490".to_owned()));
    obj.insert("lexicon_digest", JsonValue::Str(digest.clone()));
    obj.insert("word_count", JsonValue::Str(words_json.len().to_string()));
    obj.insert("words", JsonValue::Array(words_json));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Lexicon,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["flags".to_owned()]),
            why: "inspect all 12 hard-false §S12 no-claim flags".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: digest,
    }
}

// ============================================================================
// Topic 6: interlocks (§27.8 interlocks.toml predicates & clearing)
// ============================================================================

fn render_interlocks(sources: &RobotDocsSources) -> RenderedRobotDoc {
    let doc = parse_toml(&sources.interlocks_toml).expect("interlocks.toml parses");
    let digest = canonical_digest(&doc).to_hex();
    let arr = doc
        .get("interlock")
        .and_then(TomlValue::as_array)
        .map_or(&[][..], |a| a);

    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs interlocks (§27.8; count={} digest={})",
        arr.len(),
        digest
    ));
    lines.push(
        "All interlocks are non-overridable (overridable=false). D5 `objection` (G-OBJECTION) NEVER expires and clears only on performed ObjectionResolved backed by performed ResolutionVerified."
            .to_owned(),
    );

    let mut items_json = Vec::with_capacity(arr.len());
    for item in arr {
        let Some(t) = item.as_table() else { continue };
        let id = t.get("id").and_then(TomlValue::as_str).unwrap_or("");
        let guard = t.get("guard").and_then(TomlValue::as_str).unwrap_or("");
        let clears_on = t.get("clears_on").and_then(TomlValue::as_str).unwrap_or("");
        let req_act = t.get("requires_performed_act").and_then(TomlValue::as_str);
        let overridable = t
            .get("overridable")
            .and_then(TomlValue::as_bool)
            .unwrap_or(false);
        let refusal_code = t
            .get("refusal_code")
            .and_then(TomlValue::as_u16)
            .map(|c| format!("FDCARE-REF-{c:03}"))
            .unwrap_or_default();
        let blocks: Vec<String> = t
            .get("blocks")
            .and_then(TomlValue::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(TomlValue::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        let req_note = req_act
            .map(|a| format!(" requires_performed_act={a}"))
            .unwrap_or_default();
        lines.push(format!(
            "  {id} ({guard}) refusal={refusal_code} overridable={overridable} clears_on={clears_on}{req_note} blocks=[{}]",
            blocks.join(", ")
        ));

        let mut io = JsonObject::new();
        io.insert("id", JsonValue::Str(id.to_owned()));
        io.insert("guard", JsonValue::Str(guard.to_owned()));
        io.insert("refusal_code", JsonValue::Str(refusal_code));
        io.insert("clears_on", JsonValue::Str(clears_on.to_owned()));
        if let Some(a) = req_act {
            io.insert("requires_performed_act", JsonValue::Str(a.to_owned()));
        }
        io.insert("overridable", JsonValue::Bool(overridable));
        io.insert(
            "blocks",
            JsonValue::Array(blocks.into_iter().map(JsonValue::Str).collect()),
        );
        items_json.push(JsonValue::Object(io));
    }
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("interlocks".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Interlocks.schema_id().to_owned()),
    );
    obj.insert("interlocks_digest", JsonValue::Str(digest.clone()));
    obj.insert(
        "interlock_count",
        JsonValue::Str(items_json.len().to_string()),
    );
    obj.insert("interlocks", JsonValue::Array(items_json));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Interlocks,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["reserved-acts".to_owned()]),
            why: "inspect all 41 reserved human acts guarded by these interlocks".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: digest,
    }
}

// ============================================================================
// Topic 7: flags (§S12 12 hard-false no-claim flags)
// ============================================================================

fn render_flags() -> RenderedRobotDoc {
    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs flags (§S12 hard-false no-claim flags; count={} guard=G-ENV-1 refusal=FDCARE-REF-237 exit=8)",
        NO_CLAIM_FLAG_KEYS.len()
    ));
    lines.push(
        "Every FMT-ENV-1 envelope carries all 12 flags unconditionally set to false. Any missing, extra, or non-false flag quarantines output with FDCARE-REF-237 (exit 8)."
            .to_owned(),
    );

    let mut flags_json = Vec::with_capacity(NO_CLAIM_FLAG_KEYS.len());
    for key in NO_CLAIM_FLAG_KEYS {
        lines.push(format!("  {key} = false (constant-false; G-ENV-1)"));
        let mut fo = JsonObject::new();
        fo.insert("name", JsonValue::Str((*key).to_owned()));
        fo.insert("required_value", JsonValue::Bool(false));
        fo.insert("guard", JsonValue::Str("G-ENV-1".to_owned()));
        flags_json.push(JsonValue::Object(fo));
    }
    let text = format!("{}\n", lines.join("\n"));

    let digest =
        fdcare_core::ids::Digest32::blake3(NO_CLAIM_FLAG_KEYS.join(",").as_bytes()).to_hex();
    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("flags".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Flags.schema_id().to_owned()),
    );
    obj.insert("guard", JsonValue::Str("G-ENV-1".to_owned()));
    obj.insert("refusal_code", JsonValue::Str("FDCARE-REF-237".to_owned()));
    obj.insert(
        "flag_count",
        JsonValue::Str(NO_CLAIM_FLAG_KEYS.len().to_string()),
    );
    obj.insert("flags", JsonValue::Array(flags_json));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Flags,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["lexicon".to_owned()]),
            why: "inspect G-NOCLAIM-DC banned wording and permitted factual forms".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: digest,
    }
}

// ============================================================================
// Topic 8: autonomy (levels, allowlist bounds, non-delegable reserved acts)
// ============================================================================

fn render_autonomy(verbs: &VerbRegistry, sources: &RobotDocsSources) -> RenderedRobotDoc {
    let allow_doc = parse_toml(&sources.allowlist_toml).expect("allowlist.toml parses");
    let allow_digest = canonical_digest(&allow_doc).to_hex();
    let active_ms = allow_doc
        .get("meta")
        .and_then(|m| m.get("active_milestone"))
        .and_then(TomlValue::as_str)
        .unwrap_or("M0");

    let lines = [
        format!(
            "fdcare robot-docs autonomy (active_milestone={active_ms} allowlist_digest={allow_digest})"
        ),
        "BOUNDARY: Agents read, explain, plan, and prepare human packets; humans perform all 41 reserved acts (INV-P8).".to_owned(),
        "AUTONOMY LEVELS:".to_owned(),
        "  A0 Observe    : read-only / explain verbs in Sim, Replay, Shadow (active at M0).".to_owned(),
        "  A1 Prepare    : assemble non-binding human packets (`act packet`) for human review & signature.".to_owned(),
        "  A2 Delegated  : bounded internal non-reserved operations under explicit mandate & grant flags (post-M0).".to_owned(),
        "  A-FORBIDDEN   : custody acceptance, ID verification, consent, disposition/cremains release, trust movement, price-list publication, consumer disclosures (NEVER agent-executable; FDCARE-REF-340).".to_owned(),
        "SCOPE GATE: Any verb, bin, or crate above the active milestone allowlist refuses FDCARE-REF-524 (exit 8).".to_owned(),
        format!(
            "ACTIVE VERB KINDS AT {active_ms}: {}",
            verbs
                .active_rows()
                .iter()
                .map(|r| r.kind.as_str())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
                .join(", ")
        ),
    ];
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("autonomy".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Autonomy.schema_id().to_owned()),
    );
    obj.insert("active_milestone", JsonValue::Str(active_ms.to_owned()));
    obj.insert("allowlist_digest", JsonValue::Str(allow_digest.clone()));
    obj.insert("real_lane_closed", JsonValue::Bool(true));
    obj.insert(
        "reserved_acts_rule",
        JsonValue::Str("agent prepares, human performs".to_owned()),
    );
    obj.insert(
        "levels",
        JsonValue::Array(vec![
            JsonValue::Str("A0-Observe".to_owned()),
            JsonValue::Str("A1-Prepare".to_owned()),
            JsonValue::Str("A2-Delegated-NonReserved".to_owned()),
        ]),
    );

    RenderedRobotDoc {
        topic: RobotDocsTopic::Autonomy,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["reserved-acts".to_owned()]),
            why: "list all 41 human-performed reserved acts and roles".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: allow_digest,
    }
}

// ============================================================================
// Topic 9: reserved-acts (ALL 41 rows as "agent prepares, human performs")
// ============================================================================

struct ReservedActSummary {
    row_number: u16,
    id: String,
    jurisdictions: BTreeSet<String>,
    stages: BTreeSet<String>,
    authorizers: BTreeSet<String>,
    performers: BTreeSet<String>,
    observers: BTreeSet<String>,
    interlocks: BTreeSet<String>,
    prepare_verbs: BTreeSet<String>,
    irreversible: bool,
    world_ceiling: String,
}

fn render_reserved_acts(sources: &RobotDocsSources) -> RenderedRobotDoc {
    let doc = parse_toml(&sources.reserved_acts_toml).expect("reserved_acts.toml parses");
    let digest = canonical_digest(&doc).to_hex();
    let arr = doc
        .get("act")
        .and_then(TomlValue::as_array)
        .map_or(&[][..], |a| a);

    let mut grouped: BTreeMap<(u16, String), ReservedActSummary> = BTreeMap::new();
    let mut raw_row_count = 0usize;

    for item in arr {
        let Some(t) = item.as_table() else { continue };
        let Some(id) = t.get("id").and_then(TomlValue::as_str) else {
            continue;
        };
        raw_row_count += 1;
        let row_number = t.get("row_number").and_then(TomlValue::as_u16).unwrap_or(0);
        let entry = grouped
            .entry((row_number, id.to_owned()))
            .or_insert_with(|| ReservedActSummary {
                row_number,
                id: id.to_owned(),
                jurisdictions: BTreeSet::new(),
                stages: BTreeSet::new(),
                authorizers: BTreeSet::new(),
                performers: BTreeSet::new(),
                observers: BTreeSet::new(),
                interlocks: BTreeSet::new(),
                prepare_verbs: BTreeSet::new(),
                irreversible: false,
                world_ceiling: "Sim".to_owned(),
            });

        if let Some(j) = t.get("jurisdiction").and_then(TomlValue::as_str) {
            entry.jurisdictions.insert(j.to_owned());
        }
        if let Some(w) = t.get("world_ceiling").and_then(TomlValue::as_str) {
            entry.world_ceiling = w.to_owned();
        }
        if t.get("irreversible")
            .and_then(TomlValue::as_bool)
            .unwrap_or(false)
        {
            entry.irreversible = true;
        }
        for (field, dest) in [
            ("stages", &mut entry.stages),
            ("authorizer", &mut entry.authorizers),
            ("performer", &mut entry.performers),
            ("observer", &mut entry.observers),
            ("interlocks", &mut entry.interlocks),
            ("prepare_verbs", &mut entry.prepare_verbs),
        ] {
            if let Some(list) = t.get(field).and_then(TomlValue::as_array) {
                for v in list {
                    if let Some(s) = v.as_str() {
                        dest.insert(s.to_owned());
                    }
                }
            }
        }
    }

    let unique_count = grouped.len();
    let mut lines = Vec::with_capacity(unique_count + 5);
    lines.push(format!(
        "fdcare robot-docs reserved-acts (unique_acts={unique_count} total_rows={raw_row_count} digest={digest})"
    ));
    lines.push(
        "HARD RULE (INV-P8 / FDCARE-REF-340): Every reserved act is `agent prepares, human performs`."
            .to_owned(),
    );

    let mut acts_json = Vec::with_capacity(unique_count);
    for act in grouped.values() {
        let auth = join_or_none(&act.authorizers);
        let perf = join_or_none(&act.performers);
        let obs = join_or_none(&act.observers);
        let prep = join_or_none(&act.prepare_verbs);
        lines.push(format!(
            "  {:02}. {} — agent prepares, human performs | authorizer=[{auth}] performer=[{perf}] observer=[{obs}] prepare=[{prep}] irreversible={}",
            act.row_number, act.id, act.irreversible
        ));

        let mut ao = JsonObject::new();
        ao.insert("row", JsonValue::Str(act.row_number.to_string()));
        ao.insert("id", JsonValue::Str(act.id.clone()));
        ao.insert(
            "rule",
            JsonValue::Str("agent prepares, human performs".to_owned()),
        );
        ao.insert("authorizer", JsonValue::Str(auth));
        ao.insert("performer", JsonValue::Str(perf));
        ao.insert("observer", JsonValue::Str(obs));
        ao.insert("prepare_verbs", JsonValue::Str(prep));
        ao.insert("irreversible", JsonValue::Bool(act.irreversible));
        ao.insert("world_ceiling", JsonValue::Str(act.world_ceiling.clone()));
        acts_json.push(JsonValue::Object(ao));
    }
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("reserved-acts".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::ReservedActs.schema_id().to_owned()),
    );
    obj.insert("reserved_acts_digest", JsonValue::Str(digest.clone()));
    obj.insert("unique_act_count", JsonValue::Str(unique_count.to_string()));
    obj.insert(
        "registry_row_count",
        JsonValue::Str(raw_row_count.to_string()),
    );
    obj.insert(
        "rule",
        JsonValue::Str("agent prepares, human performs".to_owned()),
    );
    obj.insert("acts", JsonValue::Array(acts_json));

    RenderedRobotDoc {
        topic: RobotDocsTopic::ReservedActs,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("why", vec!["340".to_owned()]),
            why: "inspect FDCARE-REF-340 ReservedActByAgent refusal".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: digest,
    }
}

fn join_or_none(set: &BTreeSet<String>) -> String {
    if set.is_empty() {
        "none".to_owned()
    } else {
        set.iter().cloned().collect::<Vec<_>>().join(",")
    }
}

// ============================================================================
// Topic 10: worlds (Sim / Replay / Shadow; Real closed 325)
// ============================================================================

fn render_worlds(verbs: &VerbRegistry, sources: &RobotDocsSources) -> RenderedRobotDoc {
    let allow_doc = parse_toml(&sources.allowlist_toml).expect("allowlist.toml parses");
    let allow_digest = canonical_digest(&allow_doc).to_hex();
    let lines = [
        format!(
            "fdcare robot-docs worlds (active_milestone={} allowlist_digest={allow_digest})",
            verbs.active_milestone().as_str()
        ),
        "WORLD LANES:".to_owned(),
        "  sim     : Synthetic bottom-up simulation world (open at M0; never decision-grade for real operations).".to_owned(),
        "  replay  : Deterministic ledger/tape replay world (open at M0).".to_owned(),
        "  shadow  : Read-only shadow evaluation world (open at M0; zero external effects).".to_owned(),
        "  real    : CLOSED through M4 (INV-P3 / ODR-02). Any `--world real*` or `--world prod*` refuses FDCARE-REF-325 (exit 7; fix: `fdcare world list`).".to_owned(),
        "UNBOUND WORLD: Missing or unbound world identifier refuses FDCARE-REF-345 (exit 2).".to_owned(),
    ];
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("worlds".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Worlds.schema_id().to_owned()),
    );
    obj.insert(
        "open_worlds",
        JsonValue::Array(vec![
            JsonValue::Str("sim".to_owned()),
            JsonValue::Str("replay".to_owned()),
            JsonValue::Str("shadow".to_owned()),
        ]),
    );
    obj.insert("real_lane_closed", JsonValue::Bool(true));
    obj.insert(
        "real_refusal_code",
        JsonValue::Str("FDCARE-REF-325".to_owned()),
    );
    obj.insert("allowlist_digest", JsonValue::Str(allow_digest.clone()));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Worlds,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("why", vec!["325".to_owned()]),
            why: "inspect FDCARE-REF-325 RealClosed refusal".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: allow_digest,
    }
}

// ============================================================================
// Topic 11: degraded (degraded exit 4, unknown-effect exit 9, doctor checks)
// ============================================================================

fn render_degraded(verbs: &VerbRegistry) -> RenderedRobotDoc {
    let diag_verbs: Vec<&VerbRow> = verbs
        .active_rows()
        .into_iter()
        .filter(|r| r.exits.contains(&4) || r.cluster == "ops" || r.cluster == "ledger")
        .collect();

    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs degraded (verbs_digest={})",
        verbs.digest()
    ));
    lines.push("DEGRADED & RECOVERY MODES:".to_owned());
    lines.push("  exit 4 (Partial/Degraded): Non-fatal component warning or partial batch completion; inspect envelope warnings/holds.".to_owned());
    lines.push(
        "  exit 6 (Stale): Anchor/snapshot/edition drifted (233); refresh anchor before retrying."
            .to_owned(),
    );
    lines.push("  exit 8 (Verify/Isolation): Threat T9 agent write permission on anchor remote refuses FDCARE-REF-239.".to_owned());
    lines.push("  exit 9 (UnknownEffect): External effect uncertain (506/516); MUST reconcile with occurrence_key, NEVER blindly retry.".to_owned());
    lines.push("ACTIVE DIAGNOSTIC VERBS (from registries/verbs.toml):".to_owned());
    for r in &diag_verbs {
        lines.push(format!("  {:<16} {}", r.name, r.summary));
    }
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("degraded".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Degraded.schema_id().to_owned()),
    );
    obj.insert("verbs_digest", JsonValue::Str(verbs.digest().to_owned()));
    obj.insert("partial_exit", JsonValue::Str("4".to_owned()));
    obj.insert("unknown_effect_exit", JsonValue::Str("9".to_owned()));
    obj.insert(
        "diagnostic_verbs",
        JsonValue::Array(
            diag_verbs
                .iter()
                .map(|r| JsonValue::Str(r.name.clone()))
                .collect(),
        ),
    );

    RenderedRobotDoc {
        topic: RobotDocsTopic::Degraded,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd(
                "doctor",
                vec!["--component".to_owned(), "anchor".to_owned()],
            ),
            why: "verify threat-T9 anchor remote write-credential separation".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: verbs.digest().to_owned(),
    }
}

// ============================================================================
// Topic 12: examples (generated strictly from active rows in verbs.toml)
// ============================================================================

fn render_examples(verbs: &VerbRegistry) -> RenderedRobotDoc {
    let active = verbs.active_rows();
    let mut lines = Vec::new();
    lines.push(format!(
        "fdcare robot-docs examples (active_verbs={} verbs_digest={})",
        active.len(),
        verbs.digest()
    ));

    let mut entries_json = Vec::with_capacity(active.len());
    for row in &active {
        lines.push(format!("[{}] {}", row.name, row.summary));
        for ex in &row.examples {
            lines.push(format!("  $ {ex}"));
        }
        if !row.mistakes.is_empty() {
            lines.push(format!("  avoid: {}", row.mistakes.join("; ")));
        }
        let mut vo = JsonObject::new();
        vo.insert("verb", JsonValue::Str(row.name.clone()));
        vo.insert("summary", JsonValue::Str(row.summary.clone()));
        vo.insert(
            "examples",
            JsonValue::Array(row.examples.iter().cloned().map(JsonValue::Str).collect()),
        );
        vo.insert(
            "mistakes",
            JsonValue::Array(row.mistakes.iter().cloned().map(JsonValue::Str).collect()),
        );
        entries_json.push(JsonValue::Object(vo));
    }
    let text = format!("{}\n", lines.join("\n"));

    let mut obj = JsonObject::new();
    obj.insert("topic", JsonValue::Str("examples".to_owned()));
    obj.insert(
        "schema",
        JsonValue::Str(RobotDocsTopic::Examples.schema_id().to_owned()),
    );
    obj.insert("verbs_digest", JsonValue::Str(verbs.digest().to_owned()));
    obj.insert(
        "active_verb_count",
        JsonValue::Str(active.len().to_string()),
    );
    obj.insert("entries", JsonValue::Array(entries_json));

    RenderedRobotDoc {
        topic: RobotDocsTopic::Examples,
        text,
        data_object: obj,
        list_page: None,
        next_actions: vec![NextAction {
            command: fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
            why: "return to concise robot-docs guide".to_owned(),
            requires: "none".to_owned(),
        }],
        source_digest: verbs.digest().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verbs::verify_help_budget_and_footer;

    #[test]
    fn guide_stays_under_80_lines_with_the_whole_m0_allowlist_active() {
        let all = VerbRegistry::embedded_m0().with_proposed_rows_active();
        let guide = render_guide(&all, RefusalCatalog::embedded_m0()).text;
        verify_help_budget_and_footer("robot-docs guide", &guide).expect("guide < 80 + footer");
        // One line per verb does not fit beside the fixed sections, so this is the other layout.
        assert!(guide.contains(") BY CLUSTER (generated"), "{guide}");
        for row in all.active_rows() {
            assert!(guide.contains(&row.name), "guide missing {}", row.name);
            for alias in &row.aliases {
                assert!(guide.contains(alias.as_str()), "guide missing {alias}");
            }
        }
    }
}
