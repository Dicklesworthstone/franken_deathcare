//! Primary operator and agent CLI binary `fdcare` (U layer, plan §11.4–§11.5, §28, §30.5;
//! `BD-028`, `BD-032`, `BD-054`, `BD-055`).
//!
//! # Architecture (Zero Hand-Kept Verb List)
//!
//! - Every CLI command leaf, alias, flag set, help page, shell completion (`bash`/`zsh`/`fish`),
//!   `robot-docs` topic, and MCP projection manifest is derived directly from `registries/verbs.toml`
//!   via [`fdcare_cli::verbs::VerbRegistry`].
//! - Every `--json` invocation (success AND refusal) emits a real sealed `FMT-ENV-1` (`v = "1.0"`)
//!   envelope via [`fdcare_cli::envelope::EnvelopeBuilder`] (`<= 32,768 B`, zero bare numbers per
//!   `G-NAKED`, real computed `epistemic`, all 12 hard-false §S12 `flags`, BLAKE3 `certificate`).
//! - Never exits `1` (exit codes strictly in `{0, 2, 3, 4, 5, 6, 7, 8, 9}`).
//! - Non-TTY never prompts, pages, or emits ANSI color (`INV-SURF-5`); respects `NO_COLOR`, `CI`,
//!   `TERM=dumb`, `LC_ALL=C`, and `SOURCE_DATE_EPOCH`.
//! - Aliases (`explain`, `refusal explain` -> `why`) execute their canonical verb and write a
//!   canonical-verb note strictly to stderr (keeping stdout pure `InvocationOutput`, `INV-SURF-3`).
//! - Unknown verb/flag/id/topic/shell refuses `FDCARE-REF-346` (exit `2`) with either a
//!   Damerau-Levenshtein edit-distance-1 non-mutating `fix_cmd` (`--jsno` -> `--json`, `whz` ->
//!   `why`) or an `id_discovery` command.
//! - Any verb above the active M0 allowlist (`milestone > M0`, `proposed`, or not yet wired by its
//!   owning downstream bead) refuses `FDCARE-REF-524` (`NotOnAllowlist`, exit `8`, fix
//!   `wait, or draft an amendment`).
//! - Real deployment lane (`--world real*` / `prod*`) is closed (`FDCARE-REF-325`, exit `7`).
//! - `doctor --component anchor` fails closed with `FDCARE-REF-239` (exit `8`) whenever the agent
//!   account holds write permissions or push credentials for the anchor remote (threat T9).

#![forbid(unsafe_code)]

mod ask_read;
mod atlas_nodes;
mod atlas_read;
mod atlas_rules;
mod atlas_source;
mod capabilities;
mod claim_read;
mod custody_read;
mod data_status;
mod demand_inspect;
mod demand_native_read;
mod demand_native_source;
mod demand_read;
mod demand_source;
mod demand_statcan_read;
mod demand_statcan_source;
mod demand_tape_inspect;
mod demand_tape_read;
mod doctor;
mod firewall_read;
mod forecast_queries;
mod forecast_read;
mod forecast_register;
mod forecast_resolve;
mod forecast_score;
mod key_read;
mod law_pack;
mod ledger_read;
mod public_read;
mod reference_read;
mod rights_atlas;
mod rights_native;
mod rights_read;
mod rules_read;
mod state_digest;
mod store_read;
mod tape_read;
mod triage;
mod world_cli;

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode as ProcessExitCode;

use fdcare_claim::envelope::{
    AnchorFreshness, AnchorHead, EnvelopeAnchor, EnvelopeBuilder, EnvelopeRefusal, EnvelopeStatus,
    EnvelopeWorld, JsonObject, JsonValue, NextAction,
};
use fdcare_cli::robot_docs::{
    RobotDocsQuery, RobotDocsSources, insert_fix, render_topic, resolve_topic,
};
use fdcare_cli::scope::{PINNED_STACK_LOCK, ScopeError, crate_contract, scope_status, stack_show};
use fdcare_cli::verbs::{
    FlagCheck, VerbRegistry, VerbResolution, VerbRow, fdcare_cmd, format_command_template,
};
use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::kernelctl::DeterminismClass;
use fdcare_core::refusal::{
    CommandTemplate, Locator, RaiseContext, Refusal, RefusalBasis, RefusalCatalog, RefusalCode,
    UnknownCodeRefusal, WhyExplanation,
};
use fdcare_core::registry::{Milestone, TomlValue, parse_toml};

/// Default deterministic UTC timestamp used when `SOURCE_DATE_EPOCH` is unset.
const DEFAULT_AS_OF_UTC: &str = "2026-11-30T00:00:00Z";

/// Environment variables checked by `fdcare doctor --component anchor` for agent push credentials.
const ANCHOR_CREDENTIAL_ENV_VARS: &[&str] = &[
    "FDCARE_ANCHOR_PUSH_KEY",
    "FDCARE_ANCHOR_CREDENTIAL",
    "FDCARE_ANCHOR_TOKEN",
    "GIT_ASKPASS",
    "SSH_ASKPASS",
    "GIT_SSH_COMMAND",
    "GIT_SSH",
    "GH_TOKEN",
    "GITHUB_TOKEN",
];

/// Structured CLI execution output used by both `main()` and tests.
#[derive(Clone, PartialEq, Eq, Debug)]
struct CliResult {
    exit_code: u8,
    stdout: String,
    stderr: String,
    trace_event: String,
}

/// Injectable environment snapshot (anchor credentials + determinism/hygiene env vars).
#[derive(Clone, Debug)]
struct CliEnv {
    vars: BTreeMap<String, String>,
    /// Snapshot the invocation before loading registries. A diagnostic may
    /// finish in a different second or on a different UTC day.
    invoked_at: std::time::SystemTime,
}

impl Default for CliEnv {
    fn default() -> Self {
        Self::from_lookup(|_| None)
    }
}

/// The native and web manifests compile this same binary. Match only their
/// known suffixes, without searching the working directory or probing parents
/// for a registry that happens to exist.
fn checkout_root(manifest: &Path) -> Option<&Path> {
    if !manifest.is_absolute()
        || manifest
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return None;
    }
    ["crates/fdcare-cli", "web/wasm/fdcare"]
        .into_iter()
        .map(Path::new)
        .find(|suffix| manifest.ends_with(suffix))
        .and_then(|suffix| manifest.ancestors().nth(suffix.components().count()))
}

fn repository_root() -> Result<&'static Path, &'static str> {
    checkout_root(Path::new(env!("CARGO_MANIFEST_DIR")))
        .ok_or("unrecognized fdcare-cli package layout")
}

impl CliEnv {
    fn from_process_env() -> Self {
        Self::from_lookup(|key| env::var_os(key))
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<std::ffi::OsString>) -> Self {
        let invoked_at = std::time::SystemTime::now();
        let mut vars = BTreeMap::new();
        // Only absence selects a default. A non-Unicode selector is an explicit
        // invalid path. Never lossily convert it into a different pathname.
        for selector in [
            "FDCARE_DEMAND_CONFIG",
            "FDCARE_REGISTRIES_DIR",
            "FDCARE_LAW_SNAPSHOT_ROOT",
        ] {
            if let Some(raw) = lookup(selector) {
                vars.insert(selector.to_owned(), raw.into_string().unwrap_or_default());
            }
        }
        for key in ANCHOR_CREDENTIAL_ENV_VARS.iter().copied().chain([
            "FDCARE_ANCHOR_REMOTE",
            "FDCARE_STORE_ROOT",
            "FDCARE_STORE_KEYS",
            "FDCARE_INGEST_ROOT",
            "FDCARE_ATLAS_ROOT",
            "FDCARE_ATLAS_MANIFEST",
            "FDCARE_ATLAS_VINTAGE",
            "FDCARE_ATLAS_SOURCES",
            "FDCARE_ATLAS_ODBL_SOURCES",
            "FDCARE_ISSUER_MIRROR",
            "FDCARE_ISSUER_MIRROR_DIGEST",
            "FDCARE_TENANT",
            "FDCARE_WORLD_ID",
            "FDCARE_WORLD",
            "FDCARE_WORLD_CATALOG",
            "FDCARE_SESSION",
            "FDCARE_SEALER_SOCKET",
            "SSH_AUTH_SOCK",
            "USER",
            "NO_COLOR",
            "CI",
            "TERM",
            "LC_ALL",
            "SOURCE_DATE_EPOCH",
        ]) {
            if let Some(val) = lookup(key).and_then(|raw| raw.into_string().ok())
                && (!val.trim().is_empty()
                    || matches!(
                        key,
                        "FDCARE_WORLD"
                            | "FDCARE_WORLD_ID"
                            | "FDCARE_WORLD_CATALOG"
                            | "FDCARE_SESSION"
                    ))
            {
                vars.insert(key.to_owned(), val);
            }
        }
        Self { vars, invoked_at }
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }

    fn law_registry_dir(&self) -> Result<PathBuf, store_read::ReadError> {
        match self.get("FDCARE_REGISTRIES_DIR") {
            Some(dir) if dir.trim().is_empty() => Err(store_read::ReadError::usage(
                "FDCARE_REGISTRIES_DIR must name a registry directory",
            )),
            Some(dir) => Ok(PathBuf::from(dir)),
            None => Ok(repository_root()
                .map_err(|detail| store_read::ReadError(526, detail.into()))?
                .join("registries")),
        }
    }

    fn as_of_timestamp(&self) -> String {
        if let Some(raw) = self.get("SOURCE_DATE_EPOCH")
            && let Ok(secs) = raw.trim().parse::<i64>()
        {
            return format_unix_utc(secs);
        }
        DEFAULT_AS_OF_UTC.to_owned()
    }
}

/// Active registry bundle loaded once at CLI startup.
struct CliRegistries {
    catalog: RefusalCatalog,
    verbs: VerbRegistry,
    docs_sources: RobotDocsSources,
}

impl CliRegistries {
    fn load(reg_dir: Option<&Path>) -> Self {
        let catalog = load_catalog_or_embedded(reg_dir);
        let verbs = VerbRegistry::from_dir_or_embedded(reg_dir);
        let docs_sources = RobotDocsSources::from_dir_or_embedded(reg_dir);
        Self {
            catalog,
            verbs,
            docs_sources,
        }
    }

    #[cfg(test)]
    fn embedded() -> Self {
        Self {
            catalog: RefusalCatalog::embedded_m0().clone(),
            verbs: VerbRegistry::embedded_m0().clone(),
            docs_sources: RobotDocsSources::embedded(),
        }
    }
}

fn main() -> ProcessExitCode {
    let trace_path = env::var("FDCARE_TRACE_LOG")
        .ok()
        .filter(|path| !path.trim().is_empty());
    let key = env::var("FDCARE_TRACE_KEY").unwrap_or_default();
    // A keyed trace also has the data before and after the command, outside the time it took.
    let state_before =
        (trace_path.is_some() && !key.is_empty()).then(|| state_digest::of_process(&key));
    let started = std::time::Instant::now();
    let args: Vec<String> = env::args().skip(1).collect();
    let cli_env = CliEnv::from_process_env();
    let reg_dir = cli_env.get("FDCARE_REGISTRIES_DIR").map(PathBuf::from);
    let regs = CliRegistries::load(reg_dir.as_deref());
    let result = dispatch_with_env(&args, &regs, &cli_env);
    let took = started.elapsed();

    if let Some(trace_path) = trace_path {
        let state = state_before.map(|before| [before, state_digest::of_process(&key)]);
        let line = format!(
            "{}\n{}",
            result.trace_event,
            result_event(&args, &result, took, &key, state.as_ref())
        );
        let _ = append_trace_line(Path::new(&trace_path), &line);
    }

    if !result.stdout.is_empty() {
        print!("{}", result.stdout);
    }
    if !result.stderr.is_empty() {
        eprint!("{}", result.stderr);
    }
    // Hard program invariant (§28.11): NEVER exit 1.
    debug_assert_ne!(result.exit_code, 1, "fdcare must never exit 1");
    ProcessExitCode::from(result.exit_code)
}

fn load_catalog_or_embedded(reg_dir: Option<&Path>) -> RefusalCatalog {
    reg_dir
        .and_then(|dir| catalog_from_dir(dir).ok())
        .unwrap_or_else(|| RefusalCatalog::embedded_m0().clone())
}

/// The refusal catalog of `dir`, or why its loader refuses it.
fn catalog_from_dir(dir: &Path) -> Result<RefusalCatalog, String> {
    let read = |file: &str| {
        fs::read_to_string(dir.join(file)).map_err(|e| format!("registries/{file}: {e}"))
    };
    let (r, f, v) = (
        read("refusals.toml")?,
        read("refusal_families.toml")?,
        read("verbs.toml")?,
    );
    RefusalCatalog::from_toml(&r, &f, &v, Milestone::M0).map_err(|e| e.to_string())
}

/// The arguments that ask something. `--json` only shapes the answer, and the world only says which
/// files it is read from.
fn asked(args: &[String]) -> Vec<&str> {
    let mut asked = Vec::new();
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            "--world" => {
                args.next();
            }
            "--json" => {}
            _ if arg.starts_with("--world=") => {}
            _ => asked.push(arg),
        }
    }
    asked
}

/// How this process ended, the size of its answer and the time it took. With a key also which
/// program it was, what it was asked and what it answered, as keyed digests, from which a harness
/// can show that an answer follows its input, and `state` before and after the command (see
/// [`state_digest::state_digest`]), null where it could not be taken. Without a key the log has none
/// of them: a case id is short enough to be found again from a plain digest (`INV-ID-4`).
fn result_event(
    args: &[String],
    result: &CliResult,
    took: std::time::Duration,
    key: &str,
    state: Option<&[Option<String>; 2]>,
) -> String {
    let asked = asked(args);
    let help = asked.iter().any(|arg| matches!(*arg, "-h" | "--help"));
    let mut line = format!(
        "{{\"event\":\"cli_result\",\"help\":{help},\"exit\":{},\"bytes\":{},\"micros\":{}",
        result.exit_code,
        result.stdout.len(),
        took.as_micros(),
    );
    if !key.is_empty() {
        let key = Digest32::blake3(key.as_bytes());
        let digest = |text: &str| Digest32::blake3_keyed(key.as_bytes(), text.as_bytes()).to_hex();
        let envelope =
            fdcare_claim::envelope::parse_json_bounded(&result.stdout, result.stdout.len()).ok();
        let frame = envelope.as_ref().and_then(JsonValue::as_object);
        let data = frame
            .and_then(|frame| Some(frame.get("data")?.to_canonical_json()))
            .map_or_else(|| "null".to_owned(), |data| format!("\"{}\"", digest(&data)));
        let program = env::current_exe()
            .and_then(fs::canonicalize)
            .map_or_else(|_| "null".to_owned(), |p| format!("\"{}\"", digest(&p.to_string_lossy())));
        let [before, after] = [0, 1].map(|at| {
            state
                .and_then(|state| state[at].as_deref())
                .map_or_else(|| "null".to_owned(), |state| format!("\"{state}\""))
        });
        line.push_str(&format!(
            ",\"program\":{program},\"args_digest\":\"{}\",\"data_digest\":{data},\
             \"state_before\":{before},\"state_after\":{after},\"named\":{},\"page\":{}",
            digest(&asked.join("\u{1f}")),
            named_verbs(frame),
            page_facts(&asked, frame),
        ));
    }
    line.push('}');
    line
}

/// What a paged read was asked and what it answered: the `--limit` asked as a number (null when
/// there was none, or it was not a number), whether a `--cursor` came with it, the page size the
/// answer applied and whether the answer offers a further page (null and false without a page). A
/// harness can tell the largest page, a continuation, a limit over the budget and a refused
/// continuation apart from these without the arguments themselves.
fn page_facts(asked: &[&str], frame: Option<&JsonObject>) -> String {
    let limit_asked = asked.iter().enumerate().find_map(|(at, arg)| {
        if *arg == "--limit" {
            asked.get(at + 1).copied()
        } else {
            arg.strip_prefix("--limit=")
        }
    });
    let cursor = asked
        .iter()
        .any(|arg| *arg == "--cursor" || arg.starts_with("--cursor="));
    let number = |n: Option<u64>| n.map_or_else(|| "null".to_owned(), |n| n.to_string());
    let page = frame.and_then(|frame| frame.get("page")?.as_object());
    let more = page
        .and_then(|page| page.get("next_cursor")?.as_str())
        .is_some();
    format!(
        "{{\"limit_asked\":{},\"cursor\":{cursor},\"limit\":{},\"more\":{more}}}",
        number(limit_asked.and_then(|raw| raw.parse().ok())),
        number(page.and_then(|page| page.get("limit")?.as_u64())),
    )
}

/// The verbs an answer offers as next commands, then its refusal's fix, as a JSON list. They are
/// registry names, not what was asked, so a harness can check that each one is active: 119
/// refusals once named a command that did not exist (`a2664e5`).
fn named_verbs(frame: Option<&JsonObject>) -> String {
    let verb = |command: &JsonValue| Some(command.as_object()?.get("verb")?.as_str()?.to_owned());
    let next = frame
        .and_then(|frame| frame.get("next_actions")?.as_array())
        .unwrap_or_default()
        .iter()
        .filter_map(|action| verb(action.as_object()?.get("command")?));
    let fix = frame
        .and_then(|frame| frame.get("refusal")?.as_object()?.get("fix_cmd"))
        .and_then(verb);
    JsonValue::Array(next.chain(fix).map(JsonValue::Str).collect()).to_canonical_json()
}

fn append_trace_line(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}

/// Parsed raw command-line arguments prior to verb-scoped flag validation.
struct ParsedArgs {
    json_mode: bool,
    help_requested: bool,
    world_id: String,
    // Keep every occurrence until binding. A later Sim flag must never
    // erase an explicit request for a closed world.
    explicit_worlds: Vec<String>,
    bound_world: Option<fdcare_world::binding::BoundWorld>,
    world_catalog: fdcare_world::binding::WorldCatalog,
    component: Option<String>,
    remote: Option<String>,
    source: Option<String>,
    cell: Option<String>,
    forecast_options: BTreeMap<&'static str, String>,
    law_options: BTreeMap<&'static str, String>,
    /// Value flags for reference, custody, atlas and demand reads.
    read_options: BTreeMap<&'static str, String>,
    limit: Option<String>,
    cursor: Option<String>,
    /// `triage --focus <subsystem>` (validated by the triage handler).
    focus: Option<String>,
    /// `triage --actionable` drops human-gated items.
    actionable: bool,
    /// `next --count <n>` (validated by the next handler).
    count: Option<String>,
    /// All flags passed on the command line (including unknown flags) for post-resolution audit.
    passed_flags: Vec<String>,
    /// Positional tokens (verb + arguments).
    positional: Vec<String>,
    /// Early flag-value error (e.g. `--world` without value).
    missing_value_flag: Option<(&'static str, &'static str)>,
}

impl ParsedArgs {
    /// Set `--focus` or `--count`; a second one is a usage error, since the first would be lost.
    fn set_once(&mut self, flag: &str, value: &str) -> bool {
        let (flag, slot) = if flag == "--focus" {
            ("--focus", &mut self.focus)
        } else {
            ("--count", &mut self.count)
        };
        let fresh = slot.replace(value.to_owned()).is_none();
        if !fresh {
            self.missing_value_flag = Some((flag, "this flag may only be supplied once"));
        }
        fresh
    }

    fn law_arg(&self, flag: &str) -> Option<&str> {
        self.law_options.get(flag).map(String::as_str)
    }

    fn forecast_arg(&self, flag: &str) -> Option<&str> {
        self.forecast_options.get(flag).map(String::as_str)
    }
}

const LAW_VALUE_FLAGS: [&str; 6] = [
    "--jur", "--topic", "--date", "--as-of", "--edition", "--inputs",
];
/// Value flags of the BD-058 reference reads (`calendar show`, `clock explain`, `units cards`)
/// and the source-status, capacity, atlas, demand and rights reads (BD-059/BD-228/BD-306/BD-307).
const READ_VALUE_FLAGS: [&str; 22] = [
    "--site", "--from", "--to", "--card", "--class", "--state", "--attr", "--access",
    "--geo", "--since", "--artifact", "--sink", "--kind", "--basis", "--domain",
    "--attribute", "--matrix", "--out", "--protected-after", "--repo", "--issuer", "--kat",
];

const FORECAST_VALUE_FLAGS: [&str; 7] = [
    "--author",
    "--lane",
    "--question",
    "--dist",
    "--rule",
    "--baseline",
    "--template",
];

fn parse_raw_args(args: &[String]) -> ParsedArgs {
    let mut parsed = ParsedArgs {
        // Output selection must survive an early value/duplicate-option refusal. An agent
        // may place --json after the malformed option, but tokens after -- remain positional.
        json_mode: args.iter().take_while(|arg| arg.as_str() != "--")
            .any(|arg| arg == "--json"),
        help_requested: false,
        world_id: "unbound".to_owned(),
        explicit_worlds: Vec::new(),
        bound_world: None,
        world_catalog: Default::default(),
        component: None,
        remote: None,
        source: None,
        cell: None,
        forecast_options: BTreeMap::new(),
        law_options: BTreeMap::new(),
        read_options: BTreeMap::new(),
        limit: None,
        cursor: None,
        focus: None,
        actionable: false,
        count: None,
        passed_flags: Vec::new(),
        positional: Vec::new(),
        missing_value_flag: None,
    };

    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            for rest in &args[i + 1..] {
                parsed.positional.push(rest.clone());
            }
            break;
        }
        // `claim show <id> --card` is a switch (plan §7.6); `units cards --card <id>` takes a value.
        if arg == "--card"
            && parsed.positional.iter().map(String::as_str).take(2).eq(["claim", "show"])
        {
            parsed.passed_flags.push("--card".to_owned());
            i += 1;
            continue;
        }
        let (flag_name, attached) = arg
            .split_once('=')
            .map_or((arg, None), |(k, v)| (k, Some(v)));
        if flag_name == "--world" {
            parsed.passed_flags.push(flag_name.to_owned());
            let value = attached.or_else(|| args.get(i + 1).map(String::as_str));
            let Some(value) = value.filter(|v| !v.starts_with('-')) else {
                parsed.missing_value_flag = Some((
                    "--world",
                    "--world requires a Sim/Replay/Shadow world identifier",
                ));
                break;
            };
            parsed.explicit_worlds.push(value.to_owned());
            i += if attached.is_some() { 1 } else { 2 };
            continue;
        }
        if let Some(&flag) = LAW_VALUE_FLAGS.iter().find(|&&name| name == flag_name) {
            parsed.passed_flags.push(flag.to_owned());
            let value = attached.or_else(|| {
                args.get(i + 1)
                    .map(String::as_str)
                    .filter(|v| !v.starts_with('-'))
            });
            let Some(value) = value.filter(|v| !v.is_empty()) else {
                parsed.missing_value_flag =
                    Some((flag, "law option requires a non-empty value"));
                break;
            };
            if parsed.law_options.insert(flag, value.to_owned()).is_some() {
                parsed.missing_value_flag =
                    Some((flag, "law option may only be supplied once"));
                break;
            }
            i += if attached.is_some() { 1 } else { 2 };
            continue;
        }
        if let Some(&flag) = READ_VALUE_FLAGS.iter().find(|&&name| name == flag_name) {
            parsed.passed_flags.push(flag.to_owned());
            let value = attached.or_else(|| {
                args.get(i + 1)
                    .map(String::as_str)
                    .filter(|v| !v.starts_with('-'))
            });
            let Some(value) = value.filter(|v| !v.is_empty()) else {
                parsed.missing_value_flag = Some((flag, "this flag requires a non-empty value"));
                break;
            };
            if parsed.read_options.insert(flag, value.to_owned()).is_some() {
                parsed.missing_value_flag = Some((flag, "this flag may only be supplied once"));
                break;
            }
            i += if attached.is_some() { 1 } else { 2 };
            continue;
        }
        if let Some(&flag) = FORECAST_VALUE_FLAGS.iter().find(|&&name| name == flag_name) {
            parsed.passed_flags.push(flag.to_owned());
            let value = attached.or_else(|| {
                args.get(i + 1)
                    .map(String::as_str)
                    .filter(|v| !v.starts_with('-'))
            });
            let Some(value) = value.filter(|v| !v.is_empty()) else {
                parsed.missing_value_flag =
                    Some((flag, "forecast option requires a non-empty value"));
                break;
            };
            if parsed
                .forecast_options
                .insert(flag, value.to_owned())
                .is_some()
            {
                parsed.missing_value_flag =
                    Some((flag, "forecast option may only be supplied once"));
                break;
            }
            i += if attached.is_some() { 1 } else { 2 };
            continue;
        }
        match arg {
            "--json" => {
                parsed.json_mode = true;
                parsed.passed_flags.push("--json".to_owned());
                i += 1;
            }
            "-h" | "--help" => {
                parsed.help_requested = true;
                parsed.passed_flags.push(arg.to_owned());
                i += 1;
            }
            "--cell" => {
                parsed.passed_flags.push(arg.to_owned());
                if let Some(value) = args.get(i + 1).filter(|v| !v.starts_with('-')) {
                    parsed.cell = Some(value.clone());
                    i += 2;
                } else {
                    parsed.missing_value_flag =
                        Some(("--cell", "--cell requires a cell identifier"));
                    break;
                }
            }
            "--source" => {
                parsed.passed_flags.push("--source".to_owned());
                if let Some(value) = args.get(i + 1).filter(|v| !v.starts_with('-')) {
                    parsed.source = Some(value.clone());
                    i += 2;
                } else {
                    parsed.missing_value_flag =
                        Some(("--source", "--source requires a source identifier"));
                    break;
                }
            }
            "--component" => {
                parsed.passed_flags.push("--component".to_owned());
                if i + 1 >= args.len() {
                    parsed.missing_value_flag = Some((
                        "--component",
                        "--component requires a component name (e.g. `anchor`)",
                    ));
                    break;
                }
                parsed.component = Some(args[i + 1].clone());
                i += 2;
            }
            "--remote" => {
                parsed.passed_flags.push("--remote".to_owned());
                if i + 1 >= args.len() {
                    parsed.missing_value_flag = Some((
                        "--remote",
                        "--remote requires an anchor remote URL or local bare-repo path",
                    ));
                    break;
                }
                parsed.remote = Some(args[i + 1].clone());
                i += 2;
            }
            "--limit" => {
                parsed.passed_flags.push("--limit".to_owned());
                if i + 1 >= args.len() {
                    parsed.missing_value_flag =
                        Some(("--limit", "--limit requires a positive integer page size"));
                    break;
                }
                parsed.limit = Some(args[i + 1].clone());
                i += 2;
            }
            "--cursor" => {
                parsed.passed_flags.push("--cursor".to_owned());
                if i + 1 >= args.len() {
                    parsed.missing_value_flag =
                        Some(("--cursor", "--cursor requires a non-negative offset cursor"));
                    break;
                }
                parsed.cursor = Some(args[i + 1].clone());
                i += 2;
            }
            "--actionable" => {
                parsed.passed_flags.push("--actionable".to_owned());
                parsed.actionable = true;
                i += 1;
            }
            "--focus" | "--count" => {
                parsed.passed_flags.push(arg.to_owned());
                let Some(value) = args.get(i + 1).filter(|v| !v.starts_with('-')) else {
                    parsed.missing_value_flag = Some(if arg == "--focus" {
                        (
                            "--focus",
                            "--focus requires a value: ops, custody, authority, gym or all; for case board, clocks or custody",
                        )
                    } else {
                        ("--count", "--count requires a positive integer")
                    });
                    break;
                };
                if !parsed.set_once(arg, value) {
                    break;
                }
                i += 2;
            }
            other
                if other.starts_with("--cell=")
                    || other.starts_with("--source=")
                    || other.starts_with("--limit=")
                    || other.starts_with("--cursor=")
                    || other.starts_with("--focus=")
                    || other.starts_with("--count=") =>
            {
                let (flag, value) = other.split_once('=').expect("matched a value flag");
                parsed.passed_flags.push(flag.to_owned());
                match flag {
                    "--cell" => parsed.cell = Some(value.to_owned()),
                    "--source" => parsed.source = Some(value.to_owned()),
                    "--limit" => parsed.limit = Some(value.to_owned()),
                    "--focus" | "--count" => {
                        if !parsed.set_once(flag, value) {
                            break;
                        }
                    }
                    _ => parsed.cursor = Some(value.to_owned()),
                }
                i += 1;
            }
            other if other.starts_with('-') => {
                // Split `--flag=value` into flag name for accurate edit-distance-1 diagnostics.
                let flag_name = other.split('=').next().unwrap_or(other);
                parsed.passed_flags.push(flag_name.to_owned());
                i += 1;
            }
            other => {
                parsed.positional.push(other.to_owned());
                i += 1;
            }
        }
    }
    parsed
}

fn flag_takes_value(flag: &str, verb_name: &str) -> bool {
    if flag == "--card" && verb_name == "claim show" {
        return false;
    }
    LAW_VALUE_FLAGS.contains(&flag)
        || READ_VALUE_FLAGS.contains(&flag)
        || FORECAST_VALUE_FLAGS.contains(&flag)
        || matches!(
            flag,
            "--world"
                | "--cell"
                | "--source"
                | "--component"
                | "--remote"
                | "--limit"
                | "--cursor"
                | "--focus"
                | "--count"
        )
}

fn is_safe_non_real_world_value(token: &str) -> bool {
    let trimmed = token.trim();
    !trimmed.is_empty() && !is_real_world(trimmed)
}

fn looks_like_non_real_world_selector(token: &str) -> bool {
    let lower = token.trim().to_ascii_lowercase();
    is_safe_non_real_world_value(token)
        && (lower.starts_with("sim:")
            || lower.starts_with("replay:")
            || lower.starts_with("shadow:")
            || lower.starts_with("sim-")
            || lower.starts_with("world-sim-")
            || lower.starts_with("replay-")
            || lower.starts_with("shadow-"))
}

/// Build a runnable non-mutating `fix_cmd` for a 346 unknown-flag refusal (`fdc-n7lk`, §28.7).
///
/// Rewrites the mistyped flag in-place while preserving valid sibling flags, positional args, and
/// any value attached to or following a value-taking flag. Falls back to `<verb> --help` when:
/// - a value-taking suggestion has no safe non-Real value in `args` (or safe non-Real env for `--world`),
/// - an explicit non-empty `--world` value is a Real/prod world selector,
/// - a valid value-taking sibling flag is missing its value,
/// - another unfixed unknown flag (or duplicate mistyped flag) remains in `args`,
/// - or `bad` was not actually rewritten.
#[allow(clippy::too_many_arguments)]
fn build_unknown_flag_fix_cmd(
    raw_args: &[String],
    row: &VerbRow,
    matched_alias: Option<&str>,
    bad: &str,
    suggestion: &str,
    valid_flags: &[String],
    cli_env: &CliEnv,
) -> CommandTemplate {
    let verb_words: Vec<&str> = matched_alias
        .unwrap_or(&row.name)
        .split_whitespace()
        .collect();
    let needs_value = flag_takes_value(suggestion, &row.name);
    let mut fix_argv = Vec::with_capacity(raw_args.len() + 1);
    let mut seen_verb_words = 0usize;
    let mut after_double_dash = false;
    let mut replaced_once = false;
    let mut carried_value = false;
    let mut i = 0usize;

    while i < raw_args.len() {
        let token = raw_args[i].as_str();
        if after_double_dash {
            fix_argv.push(token.to_owned());
            i += 1;
            continue;
        }
        if token == "--" {
            after_double_dash = true;
            fix_argv.push("--".to_owned());
            i += 1;
            continue;
        }
        let (tok_flag, tok_attached) = token
            .split_once('=')
            .map_or((token, None), |(k, v)| (k, Some(v)));

        if !replaced_once && tok_flag == bad {
            replaced_once = true;
            fix_argv.push(suggestion.to_owned());
            if needs_value {
                if let Some(attached) = tok_attached {
                    if !attached.is_empty() {
                        if suggestion == "--world" && !looks_like_non_real_world_selector(attached) {
                            // Never silently rewrite an explicit non-empty Real/malformed attached
                            // `--world=` value into a different env world; fall back to `--help`.
                            return fdcare_cmd(&row.name, vec!["--help".to_owned()]);
                        }
                        fix_argv.push(attached.to_owned());
                        carried_value = true;
                    }
                    // When the user explicitly wrote `--bad=` (empty attached value),
                    // never steal the following positional token as the flag value.
                } else if let Some(next) = raw_args.get(i + 1).map(String::as_str)
                    && !next.starts_with('-')
                    && (seen_verb_words >= verb_words.len() || next != verb_words[seen_verb_words])
                {
                    if suggestion == "--world" && !is_safe_non_real_world_value(next) {
                        // Never leave an explicit Real/prod world selector dangling as a bogus
                        // positional argument or suggest a Real world; fall back to `--help`.
                        return fdcare_cmd(&row.name, vec!["--help".to_owned()]);
                    }
                    if suggestion != "--world" || looks_like_non_real_world_selector(next) {
                        fix_argv.push(next.to_owned());
                        carried_value = true;
                        i += 1;
                    }
                }
                if !carried_value
                    && suggestion == "--world"
                    && let Some(env_world) = cli_env
                        .get("FDCARE_WORLD")
                        .or_else(|| cli_env.get("FDCARE_WORLD_ID"))
                        .filter(|w| is_safe_non_real_world_value(w))
                {
                    fix_argv.push(env_world.to_owned());
                    carried_value = true;
                }
            }
            i += 1;
            continue;
        }

        if token.starts_with('-') {
            // Omit `--json` from fix_argv unless the suggestion itself is `--json` (already pushed).
            if tok_flag == "--json" {
                i += 1;
                continue;
            }
            // If another unknown flag (or a second occurrence of `bad`) remains, never emit a
            // broken fix_cmd that will refuse `346` again; fall back to `<verb> --help`.
            if !valid_flags.iter().any(|v| v == tok_flag) {
                return fdcare_cmd(&row.name, vec!["--help".to_owned()]);
            }
            if tok_flag == "--world"
                && let Some(attached) = tok_attached
                && !is_safe_non_real_world_value(attached)
            {
                return fdcare_cmd(&row.name, vec!["--help".to_owned()]);
            }
            fix_argv.push(token.to_owned());
            if tok_attached.is_none() && flag_takes_value(tok_flag, &row.name) {
                let Some(val) = raw_args.get(i + 1).filter(|v| !v.starts_with('-')) else {
                    // Valid sibling value flag is missing its value (followed by EOF or another flag).
                    return fdcare_cmd(&row.name, vec!["--help".to_owned()]);
                };
                if tok_flag == "--world" && !is_safe_non_real_world_value(val) {
                    return fdcare_cmd(&row.name, vec!["--help".to_owned()]);
                }
                fix_argv.push(val.clone());
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }

        if seen_verb_words < verb_words.len() && token == verb_words[seen_verb_words] {
            seen_verb_words += 1;
        } else {
            fix_argv.push(token.to_owned());
        }
        i += 1;
    }

    if !replaced_once || (needs_value && !carried_value) {
        return fdcare_cmd(&row.name, vec!["--help".to_owned()]);
    }
    fdcare_cmd(&row.name, fix_argv)
}

fn dispatch_with_env(args: &[String], regs: &CliRegistries, cli_env: &CliEnv) -> CliResult {
    let mut parsed = parse_raw_args(args);
    let as_of = cli_env.as_of_timestamp();

    // Missing flag argument value -> FDCARE-REF-346 (exit 2).
    if let Some((flag, msg)) = parsed.missing_value_flag {
        return refuse_usage_with_cmd(
            &regs.catalog,
            "fdcare",
            &parsed.world_id,
            &as_of,
            msg,
            Some(fdcare_cmd("robot-docs", vec!["guide".to_owned()])),
            &if msg.ends_with("once") {
                format!("supply {flag} only once")
            } else {
                format!("supply a value for {flag}")
            },
            parsed.json_mode,
        );
    }

    // Bare `fdcare` runs `fdcare triage` (§28.5) once the registry admits the triage row; flags
    // are then validated against that row. `--help`, `-h` and `help` keep the root help page.
    if parsed.positional.is_empty()
        && !parsed.help_requested
        && regs.verbs.active_by_id("verb-triage").is_some()
    {
        parsed.positional.push("triage".to_owned());
    }

    // Root help (`fdcare --help`, `fdcare -h`, `fdcare help`, or bare `fdcare` without triage).
    if parsed.positional.is_empty()
        || (parsed.positional.len() == 1 && parsed.positional[0] == "help")
    {
        // Check for unknown flags even when no verb was supplied (e.g. `fdcare --jsno`).
        if !parsed.help_requested {
            for flag in &parsed.passed_flags {
                if let FlagCheck::Unknown {
                    flag: bad,
                    suggestion,
                    ..
                } = regs.verbs.validate_flag(None, flag)
                {
                    let (fix_cmd, detail) = match suggestion {
                        Some(s) => (
                            fdcare_cmd("robot-docs", vec!["guide".to_owned(), s.clone()]),
                            format!("unknown flag '{bad}'; did you mean `{s}`?"),
                        ),
                        None => (
                            fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
                            format!("unknown flag '{bad}'; run `fdcare robot-docs guide`"),
                        ),
                    };
                    return refuse_usage_with_cmd(
                        &regs.catalog,
                        "fdcare",
                        &parsed.world_id,
                        &as_of,
                        &detail,
                        Some(fix_cmd),
                        "check valid flags via `fdcare --help`",
                        parsed.json_mode,
                    );
                }
            }
        }
        let text = regs.verbs.render_root_help();
        let trace = format_trace("help", 0, None, None, &parsed.world_id, regs.verbs.digest());
        return CliResult {
            exit_code: 0,
            stdout: text,
            stderr: String::new(),
            trace_event: trace,
        };
    }

    // Resolve positional words strictly through `VerbRegistry` (zero hand-kept verb list!).
    match regs.verbs.resolve_invocation(&parsed.positional) {
        VerbResolution::Active {
            row,
            matched_alias,
            rest,
        } => {
            let alias_stderr = matched_alias
                .as_ref()
                .map(|alias| format!("note: alias '{}' -> canonical verb '{}'\n", alias, row.name));

            // Per-verb `--help` / `-h` (< 80 lines + 4-line AGENT/AUTOMATION footer).
            if parsed.help_requested {
                let text = regs.verbs.render_verb_help(row);
                let trace = format_trace(
                    &row.name,
                    0,
                    None,
                    None,
                    &parsed.world_id,
                    regs.verbs.digest(),
                );
                return CliResult {
                    exit_code: 0,
                    stdout: text,
                    stderr: alias_stderr.unwrap_or_default(),
                    trace_event: trace,
                };
            }

            // Validate every passed flag against `row.all_valid_flags()` (edit-distance-1 346!).
            for flag in &parsed.passed_flags {
                if let FlagCheck::Unknown {
                    flag: bad,
                    suggestion,
                    valid_flags,
                } = regs.verbs.validate_flag(Some(row), flag)
                {
                    let (fix_cmd, detail) = match suggestion {
                        Some(s) => (
                            build_unknown_flag_fix_cmd(
                                args,
                                row,
                                matched_alias.as_deref(),
                                &bad,
                                &s,
                                &valid_flags,
                                cli_env,
                            ),
                            format!(
                                "unknown flag '{bad}' for verb '{}'; did you mean `{s}`?",
                                row.name
                            ),
                        ),
                        None => (
                            fdcare_cmd("robot-docs", vec!["schema".to_owned(), row.name.clone()]),
                            format!(
                                "unknown flag '{bad}' for verb '{}'; valid flags: {}",
                                row.name,
                                valid_flags.join(", ")
                            ),
                        ),
                    };
                    let mut res = refuse_usage_with_cmd(
                        &regs.catalog,
                        &row.name,
                        &parsed.world_id,
                        &as_of,
                        &detail,
                        Some(fix_cmd),
                        &format!("run `fdcare {} --help`", row.name),
                        parsed.json_mode,
                    );
                    if let Some(note) = alias_stderr {
                        res.stderr = format!("{note}{}", res.stderr);
                    }
                    return res;
                }
            }

            if let Err(error) = world_cli::resolve(
                &mut parsed,
                row,
                &rest,
                cli_env,
                regs.verbs.active_milestone(),
            ) {
                return world_cli::refused(row, regs, as_of.as_str(), &parsed, cli_env, &error);
            }

            let mut res = match dispatch_active_verb(row) {
                Some(handler) => handler(row, &rest, &parsed, regs, cli_env, &as_of),
                None => refuse_not_on_allowlist(
                    &regs.catalog,
                    &row.name,
                    &parsed.world_id,
                    &as_of,
                    &format!("verb '{}' awaits its {} handler", row.name, row.bead),
                    parsed.json_mode,
                ),
            };
            if let Some(note) = alias_stderr {
                res.stderr = format!("{note}{}", res.stderr);
            }
            res
        }
        VerbResolution::AboveMilestone { row, .. } => refuse_not_on_allowlist(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            &as_of,
            &format!(
                "verb '{}' belongs to milestone {} (owning bead {}), above active milestone {} allowlist",
                row.name,
                row.milestone.as_str(),
                row.bead,
                regs.verbs.active_milestone().as_str()
            ),
            parsed.json_mode,
        ),
        VerbResolution::ProposedNotActive { row, .. } => refuse_not_on_allowlist(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            &as_of,
            &format!(
                "verb '{}' is `proposed` in registries/verbs.toml until owning bead {} activates its handler",
                row.name, row.bead
            ),
            parsed.json_mode,
        ),
        VerbResolution::Tombstoned { row, .. } => refuse_not_on_allowlist(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            &as_of,
            &format!("verb '{}' is tombstoned in registries/verbs.toml", row.name),
            parsed.json_mode,
        ),
        VerbResolution::Unknown {
            query,
            suggestion_cmd,
            id_discovery_cmd,
        } => {
            let (fix_cmd, detail) = match suggestion_cmd {
                Some(cmd) => {
                    let rendered = format_command_template(&cmd);
                    (
                        cmd,
                        format!("unknown verb '{query}'; did you mean `{rendered}`?"),
                    )
                }
                None => (
                    id_discovery_cmd,
                    format!(
                        "unknown verb '{query}'; run `fdcare robot-docs guide` to list active verbs"
                    ),
                ),
            };
            refuse_usage_with_cmd(
                &regs.catalog,
                "fdcare",
                &parsed.world_id,
                &as_of,
                &detail,
                Some(fix_cmd),
                "run `fdcare robot-docs guide` or `fdcare --help`",
                parsed.json_mode,
            )
        }
    }
}

type VerbHandler = fn(&VerbRow, &[String], &ParsedArgs, &CliRegistries, &CliEnv, &str) -> CliResult;

/// The execution path and capability discovery use the same handler lookup.
fn dispatch_active_verb(row: &VerbRow) -> Option<VerbHandler> {
    match row.id.as_str() {
        "verb-why" => Some(|row, rest, parsed, regs, _, as_of| {
            handle_why(row, rest, regs, &parsed.world_id, as_of, parsed.json_mode)
        }),
        "verb-robot-docs" => Some(|row, rest, parsed, regs, _, as_of| {
            handle_robot_docs(row, rest, parsed, regs, as_of)
        }),
        "verb-completions" => Some(|row, rest, parsed, regs, _, as_of| {
            handle_completions(row, rest, regs, &parsed.world_id, as_of, parsed.json_mode)
        }),
        "verb-doctor" => Some(handle_doctor),
        "verb-capabilities" => Some(capabilities::handle),
        "verb-triage" => Some(triage::handle_triage),
        "verb-next" => Some(triage::handle_next),
        "verb-world-list" | "verb-world-open" | "verb-world-show" => Some(world_cli::handle_world),
        "verb-rules-show" | "verb-rules-coverage" | "verb-rules-evaluate" => Some(rules_read::handle),
        "verb-ledger-head"
        | "verb-tape-show"
        | "verb-tape-status"
        | "verb-forecast-ledger"
        | "verb-forecast-due"
        | "verb-forecast-lanes"
        | "verb-forecast-score"
        | "verb-forecast-resolve"
        | "verb-forecast-register" => Some(store_read::handle),
        "verb-ledger-verify" | "verb-cas-get" | "verb-cas-verify"
        | "verb-cert-show" | "verb-replay" => Some(ledger_read::handle),
        "verb-key-show" => Some(key_read::handle),
        "verb-atlas-gaps" | "verb-data-gaps" => Some(atlas_read::handle),
        "verb-atlas-node-show" | "verb-atlas-search" => Some(atlas_nodes::handle),
        "verb-atlas-rules-list" => Some(atlas_rules::handle),
        "verb-demand-lanes"
        | "verb-demand-vintage-list"
        | "verb-demand-show"
        | "verb-demand-revisions" => Some(demand_inspect::handle),
        "verb-data-rights-show" => Some(rights_read::handle),
        "verb-public-reproduce" => Some(public_read::handle),
        "verb-data-status" => Some(data_status::handle),
        "verb-data-verify-firewall" => Some(|row, rest, parsed, regs, env, _| {
            firewall_read::execute(row, rest, parsed, env, regs)
        }),
        "verb-ask-list" => Some(ask_read::handle),
        "verb-refclass-list" | "verb-units-cards" | "verb-units-dialect-show"
        | "verb-calendar-show" | "verb-clock-explain" | "verb-verify" => {
            Some(reference_read::handle)
        }
        "verb-claim-show" | "verb-claim-why" | "verb-claim-trace" | "verb-claim-absence"
        | "verb-units-show" | "verb-units-map" | "verb-time-show" => Some(claim_read::handle),
        "verb-case-show"
        | "verb-case-board"
        | "verb-ops-snapshot"
        | "verb-ops-capacity-show" => Some(custody_read::handle),
        "verb-scope-status" => Some(|row, rest, parsed, regs, _, as_of| {
            handle_scope_status(row, rest, parsed, regs, as_of)
        }),
        "verb-crate-contract" => Some(|row, rest, parsed, regs, _, as_of| {
            handle_crate_contract(row, rest, parsed, regs, as_of)
        }),
        "verb-stack-show" => Some(|row, rest, parsed, regs, _, as_of| {
            handle_stack_show(row, rest, parsed, regs, as_of)
        }),
        _ => None,
    }
}

// ============================================================================
// Wired M0 Verb Handlers (all emit sealed FMT-ENV-1 envelopes under `--json`)
// ============================================================================

fn handle_why(
    row: &VerbRow,
    rest: &[String],
    regs: &CliRegistries,
    world_id: &str,
    as_of: &str,
    json_mode: bool,
) -> CliResult {
    let [target] = rest else {
        let msg = if rest.is_empty() {
            "missing target argument; usage: `fdcare why <code>|<interlock>`"
        } else {
            "unexpected extra arguments; usage: `fdcare why <code> [--json]`"
        };
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            world_id,
            as_of,
            msg,
            Some(fdcare_cmd("robot-docs", vec!["refusals".to_owned()])),
            "discover valid codes via `fdcare robot-docs refusals`",
            json_mode,
        );
    };

    // First try refusal code / FDCARE-REF-NNN lookup via authoritative RefusalCatalog.
    match regs.catalog.explain(target) {
        Ok(expl) => render_why_ok(&regs.catalog, &row.name, &expl, world_id, as_of, json_mode),
        Err(unk) => {
            // Also allow explaining interlock IDs declared in `registries/interlocks.toml`.
            if let Some(res) = try_explain_interlock(target, row, regs, world_id, as_of, json_mode)
            {
                return res;
            }
            render_unknown_code(&regs.catalog, &row.name, &unk, world_id, as_of, json_mode)
        }
    }
}

fn try_explain_interlock(
    target: &str,
    row: &VerbRow,
    regs: &CliRegistries,
    world_id: &str,
    as_of: &str,
    json_mode: bool,
) -> Option<CliResult> {
    let doc = parse_toml(&regs.docs_sources.interlocks_toml).ok()?;
    let arr = doc.get("interlock").and_then(TomlValue::as_array)?;
    let found = arr.iter().find_map(|item| {
        let t = item.as_table()?;
        let id = t.get("id").and_then(TomlValue::as_str)?;
        let guard = t.get("guard").and_then(TomlValue::as_str).unwrap_or("");
        if id == target || guard == target {
            Some(t)
        } else {
            None
        }
    })?;

    let id = found
        .get("id")
        .and_then(TomlValue::as_str)
        .unwrap_or(target);
    let guard = found.get("guard").and_then(TomlValue::as_str).unwrap_or("");
    let clears_on = found
        .get("clears_on")
        .and_then(TomlValue::as_str)
        .unwrap_or("");
    let req_act = found
        .get("requires_performed_act")
        .and_then(TomlValue::as_str);
    let ref_code = found
        .get("refusal_code")
        .and_then(TomlValue::as_u16)
        .map(|c| format!("FDCARE-REF-{c:03}"))
        .unwrap_or_default();
    let overridable = found
        .get("overridable")
        .and_then(TomlValue::as_bool)
        .unwrap_or(false);

    let stdout = if json_mode {
        let mut obj = JsonObject::new();
        obj.insert("kind", JsonValue::Str("interlock".to_owned()));
        obj.insert("id", JsonValue::Str(id.to_owned()));
        obj.insert("guard", JsonValue::Str(guard.to_owned()));
        obj.insert("clears_on", JsonValue::Str(clears_on.to_owned()));
        if let Some(a) = req_act {
            obj.insert("requires_performed_act", JsonValue::Str(a.to_owned()));
        }
        obj.insert("refusal_code", JsonValue::Str(ref_code.clone()));
        obj.insert("overridable", JsonValue::Bool(overridable));

        let env = build_ok_envelope(
            &row.name,
            world_id,
            as_of,
            "CELL-REG",
            regs.catalog.refusals_digest(),
            "why",
            JsonValue::Object(obj),
            None,
            vec![NextAction {
                command: fdcare_cmd("robot-docs", vec!["interlocks".to_owned()]),
                why: "view all §27.8 interlocks".to_owned(),
                requires: "none".to_owned(),
            }],
        );
        format!("{}\n", env.to_canonical_json())
    } else {
        format!(
            "interlock {id} ({guard})\n\
             refusal_code: {ref_code}\n\
             overridable: {overridable}\n\
             clears_on: {clears_on}\n"
        )
    };
    let trace = format_trace(
        &row.name,
        0,
        Some(&ref_code),
        None,
        world_id,
        regs.catalog.refusals_digest(),
    );
    Some(CliResult {
        exit_code: 0,
        stdout,
        stderr: String::new(),
        trace_event: trace,
    })
}

fn render_why_ok(
    catalog: &RefusalCatalog,
    verb: &str,
    expl: &WhyExplanation,
    world_id: &str,
    as_of: &str,
    json_mode: bool,
) -> CliResult {
    let stdout = if json_mode {
        let mut why_obj = JsonObject::new();
        why_obj.insert("id", JsonValue::Str(expl.id.clone()));
        why_obj.insert("code", JsonValue::Str(expl.code.as_u16().to_string()));
        why_obj.insert("status", JsonValue::Str(expl.status.as_str().to_owned()));
        why_obj.insert("name", JsonValue::Str(expl.name.clone()));
        if let Some(family) = &expl.family {
            why_obj.insert("family", JsonValue::Str(family.clone()));
        }
        if let Some(exit) = expl.exit {
            why_obj.insert("exit", JsonValue::Str(exit.as_u8().to_string()));
        }
        why_obj.insert("owner", JsonValue::Str(expl.owner.clone()));
        if let Some(rec) = &expl.recovery {
            why_obj.insert(
                "recovery_class",
                JsonValue::Str(rec.class().kind_name().to_owned()),
            );
            why_obj.insert("recovery_retryable", JsonValue::Bool(rec.retryable()));
        }
        why_obj.insert("fix_hint", JsonValue::Str(expl.fix_hint.clone()));
        insert_fix(
            &mut why_obj,
            expl.live_fix_cmd.as_ref(),
            expl.planned_fix_cmd.as_ref(),
        );
        if let Some(sup) = expl.superseded_by {
            why_obj.insert(
                "superseded_by",
                JsonValue::Str(format!("FDCARE-REF-{:03}", sup.as_u16())),
            );
        }
        why_obj.insert(
            "refusals_digest",
            JsonValue::Str(catalog.refusals_digest().to_owned()),
        );

        let env = build_ok_envelope(
            verb,
            world_id,
            as_of,
            "CELL-REG",
            catalog.refusals_digest(),
            "why",
            JsonValue::Object(why_obj),
            None,
            vec![NextAction {
                command: fdcare_cmd("robot-docs", vec!["exit-codes".to_owned()]),
                why: "view all exit families".to_owned(),
                requires: "none".to_owned(),
            }],
        );
        format!("{}\n", env.to_canonical_json())
    } else {
        expl.render_text()
    };

    let trace = format_trace(
        verb,
        0,
        Some(&expl.id),
        expl.family.as_deref(),
        world_id,
        catalog.refusals_digest(),
    );
    CliResult {
        exit_code: 0,
        stdout,
        stderr: String::new(),
        trace_event: trace,
    }
}

fn render_unknown_code(
    catalog: &RefusalCatalog,
    verb: &str,
    unk: &UnknownCodeRefusal,
    world_id: &str,
    as_of: &str,
    json_mode: bool,
) -> CliResult {
    let mut extra_data = JsonObject::new();
    let nearest_arr: Vec<JsonValue> = unk
        .nearest
        .iter()
        .map(|n| {
            let mut no = JsonObject::new();
            no.insert(
                "id",
                JsonValue::Str(format!("FDCARE-REF-{:03}", n.code.as_u16())),
            );
            no.insert("code", JsonValue::Str(n.code.as_u16().to_string()));
            no.insert("name", JsonValue::Str(n.name.clone()));
            no.insert("family", JsonValue::Str(n.family.clone()));
            no.insert("exit", JsonValue::Str(n.exit.as_u8().to_string()));
            JsonValue::Object(no)
        })
        .collect();
    extra_data.insert("nearest_codes", JsonValue::Array(nearest_arr));

    let fix_cmd = unk.nearest.first().map_or_else(
        || fdcare_cmd("robot-docs", vec!["refusals".to_owned()]),
        |n| fdcare_cmd("why", vec![n.code.as_u16().to_string()]),
    );

    let mut res = build_refusal_cli_result(
        catalog,
        verb,
        Some(world_id),
        as_of,
        &unk.refusal,
        Some(fix_cmd),
        json_mode,
        Some(("why_lookup", JsonValue::Object(extra_data))),
    );
    res.stderr.push_str("nearest valid codes:\n");
    for n in &unk.nearest {
        res.stderr.push_str(&format!(
            "  {} {} [{} exit={}]\n",
            n.code,
            n.name,
            n.family,
            n.exit.as_u8()
        ));
    }
    res
}

// Discovery actions are consumed directly from sealed envelopes. Without
// --json the refusals command renders the entire catalog instead of a page.
// Only carry an actual catalog binding, never the "unbound" display label.
fn discovery_actions(parsed: &ParsedArgs, mut actions: Vec<NextAction>) -> Vec<NextAction> {
    for action in &mut actions {
        let args = &mut action.command.argv;
        if parsed.bound_world.is_some() && !args.iter().any(|arg| arg == "--world") {
            args.extend(["--world".into(), parsed.world_id.clone()]);
        }
        if !args.iter().any(|arg| arg == "--json") {
            args.push("--json".into());
        }
    }
    actions
}

fn handle_robot_docs(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
) -> CliResult {
    let Some(topic_raw) = rest.first() else {
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            "missing robot-docs topic; run `fdcare robot-docs guide`",
            Some(fdcare_cmd("robot-docs", vec!["guide".to_owned()])),
            "discover all 12 topics via `fdcare robot-docs guide`",
            parsed.json_mode,
        );
    };
    if rest.len() > 2 && topic_raw != "schema" {
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            "unexpected extra arguments; usage: `fdcare robot-docs <topic> [<target>] [--json]`",
            Some(fdcare_cmd("robot-docs", vec![topic_raw.clone()])),
            "run `fdcare robot-docs --help`",
            parsed.json_mode,
        );
    }

    let topic = match resolve_topic(topic_raw) {
        Ok(t) => t,
        Err(err) => {
            return refuse_usage_with_cmd(
                &regs.catalog,
                &row.name,
                &parsed.world_id,
                as_of,
                &err.detail,
                Some(err.fix_cmd),
                "run `fdcare robot-docs guide` to list all 12 topics",
                parsed.json_mode,
            );
        }
    };

    let limit = match &parsed.limit {
        Some(raw) => match raw.parse::<usize>() {
            Ok(n) if n >= 1 => Some(n),
            _ => {
                return refuse_usage_with_cmd(
                    &regs.catalog,
                    &row.name,
                    &parsed.world_id,
                    as_of,
                    &format!("invalid --limit '{raw}'; expected positive integer"),
                    Some(fdcare_cmd(
                        "robot-docs",
                        vec![
                            topic.as_str().to_owned(),
                            "--limit".to_owned(),
                            "30".to_owned(),
                        ],
                    )),
                    "pass a positive integer to --limit",
                    parsed.json_mode,
                );
            }
        },
        None => None,
    };

    let cursor = match &parsed.cursor {
        Some(raw) => match raw.parse::<usize>() {
            Ok(n) => n,
            Err(_) => {
                return refuse_usage_with_cmd(
                    &regs.catalog,
                    &row.name,
                    &parsed.world_id,
                    as_of,
                    &format!("invalid --cursor '{raw}'; expected non-negative integer offset"),
                    Some(fdcare_cmd(
                        "robot-docs",
                        vec![
                            topic.as_str().to_owned(),
                            "--cursor".to_owned(),
                            "0".to_owned(),
                        ],
                    )),
                    "pass a non-negative integer offset to --cursor",
                    parsed.json_mode,
                );
            }
        },
        None => 0,
    };

    // For `schema`, allow multi-word verb names like `fdcare robot-docs schema world list`.
    let target = if rest.len() >= 2 {
        Some(rest[1..].join(" "))
    } else {
        None
    };

    let query = RobotDocsQuery {
        target,
        cursor,
        limit,
    };

    match render_topic(
        topic,
        &query,
        &regs.verbs,
        &regs.catalog,
        &regs.docs_sources,
    ) {
        Ok(rendered) => {
            let stdout = if parsed.json_mode {
                let env = build_ok_envelope(
                    &row.name,
                    &parsed.world_id,
                    as_of,
                    "CELL-REG",
                    &rendered.source_digest,
                    "robot_docs",
                    JsonValue::Object(rendered.data_object),
                    rendered.list_page,
                    discovery_actions(parsed, rendered.next_actions),
                );
                format!("{}\n", env.to_canonical_json())
            } else {
                rendered.text
            };
            let trace = format_trace(
                &format!("robot-docs {}", topic.as_str()),
                0,
                None,
                None,
                &parsed.world_id,
                &rendered.source_digest,
            );
            CliResult {
                exit_code: 0,
                stdout,
                stderr: String::new(),
                trace_event: trace,
            }
        }
        Err(err) => refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            &err.detail,
            Some(err.fix_cmd),
            "run `fdcare robot-docs schema` to list valid schema targets",
            parsed.json_mode,
        ),
    }
}

fn handle_completions(
    row: &VerbRow,
    rest: &[String],
    regs: &CliRegistries,
    world_id: &str,
    as_of: &str,
    json_mode: bool,
) -> CliResult {
    let [shell] = rest else {
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            world_id,
            as_of,
            "missing or extra shell argument; usage: `fdcare completions <bash|zsh|fish> [--json]`",
            Some(fdcare_cmd("completions", vec!["bash".to_owned()])),
            "supported shells: bash, zsh, fish",
            json_mode,
        );
    };

    match regs.verbs.render_completions(shell) {
        Ok(script) => {
            let script_digest = Digest32::blake3(script.as_bytes()).to_hex();
            let stdout = if json_mode {
                let mut obj = JsonObject::new();
                obj.insert("shell", JsonValue::Str(shell.clone()));
                obj.insert("schema", JsonValue::Str("fdcare.completions/1".to_owned()));
                obj.insert(
                    "verbs_digest",
                    JsonValue::Str(regs.verbs.digest().to_owned()),
                );
                obj.insert("script_digest", JsonValue::Str(script_digest.clone()));
                obj.insert("script", JsonValue::Str(script));

                let env = build_ok_envelope(
                    &row.name,
                    world_id,
                    as_of,
                    "CELL-REG",
                    &script_digest,
                    "completions",
                    JsonValue::Object(obj),
                    None,
                    vec![NextAction {
                        command: fdcare_cmd("robot-docs", vec!["guide".to_owned()]),
                        why: "inspect concise agent guide".to_owned(),
                        requires: "none".to_owned(),
                    }],
                );
                format!("{}\n", env.to_canonical_json())
            } else {
                script
            };
            let trace = format_trace(
                &format!("completions {shell}"),
                0,
                None,
                None,
                world_id,
                regs.verbs.digest(),
            );
            CliResult {
                exit_code: 0,
                stdout,
                stderr: String::new(),
                trace_event: trace,
            }
        }
        Err(err) => {
            let detail = match &err.suggestion {
                Some(s) => format!(
                    "unknown completion shell '{}'; did you mean `{s}`?",
                    err.shell
                ),
                None => format!(
                    "unknown completion shell '{}'; supported shells: bash, zsh, fish",
                    err.shell
                ),
            };
            refuse_usage_with_cmd(
                &regs.catalog,
                &row.name,
                world_id,
                as_of,
                &detail,
                Some(err.fix_cmd),
                "supported shells: bash, zsh, fish",
                json_mode,
            )
        }
    }
}

fn handle_doctor(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    cli_env: &CliEnv,
    as_of: &str,
) -> CliResult {
    if !rest.is_empty() {
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            "unexpected positional argument; usage: `fdcare doctor [--component <name>] [--remote <url-or-path>] [--json]`",
            Some(fdcare_cmd("doctor", Vec::new())),
            "run `fdcare doctor --help`",
            parsed.json_mode,
        );
    }

    // `law_pack` is the live law-source health diagnostic (BD-047); every other component except
    // `anchor` is the section-28.5 component report; `anchor` keeps BD-032's threat-T9 refusal
    // contract below.
    if parsed.component.as_deref() == Some("law_pack") {
        return law_pack::handle(row, parsed, regs, cli_env, as_of);
    }
    if parsed.component.as_deref() != Some("anchor") {
        return doctor::handle(row, parsed, regs, cli_env, as_of);
    }

    let remote_str = parsed
        .remote
        .as_deref()
        .or_else(|| cli_env.get("FDCARE_ANCHOR_REMOTE"))
        .unwrap_or("https://anchors.example.invalid/franken-deathcare/anchors.git");

    let (failures, remote_writable) = anchor_separation_failures(remote_str, cli_env);

    if !failures.is_empty() {
        let detail = failures.join("; ");
        let refusal = regs
            .catalog
            .raise(
                RefusalCode::new(239).expect("239 valid"),
                RaiseContext::new(
                    detail,
                    Locator::resource("anchor_remote", remote_str.to_owned()),
                    RefusalBasis::EpistemicRule {
                        rule: "threat-t9-anchor-separation".to_owned(),
                    },
                )
                .with_detail_hint(
                    "remove agent write permission and push credentials; only the operator account runs `xtask anchor push`",
                ),
            )
            .expect("239 is active");
        let mut doc_obj = JsonObject::new();
        doc_obj.insert("component", JsonValue::Str("anchor".to_owned()));
        doc_obj.insert("remote", JsonValue::Str(remote_str.to_owned()));
        doc_obj.insert("remote_writable", JsonValue::Bool(remote_writable));
        return build_refusal_cli_result(
            &regs.catalog,
            &row.name,
            Some(&parsed.world_id),
            as_of,
            &refusal,
            None,
            parsed.json_mode,
            Some(("doctor", JsonValue::Object(doc_obj))),
        );
    }

    let stdout = if parsed.json_mode {
        let mut doc_obj = JsonObject::new();
        doc_obj.insert("component", JsonValue::Str("anchor".to_owned()));
        doc_obj.insert("status", JsonValue::Str("healthy".to_owned()));
        doc_obj.insert("remote", JsonValue::Str(remote_str.to_owned()));
        doc_obj.insert("agent_has_write_credential", JsonValue::Bool(false));
        doc_obj.insert("remote_writable", JsonValue::Bool(remote_writable));
        doc_obj.insert("checks_passed", JsonValue::Str("4".to_owned()));

        let env = build_ok_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            "CELL-ANCHOR",
            regs.catalog.refusals_digest(),
            "doctor",
            JsonValue::Object(doc_obj),
            None,
            vec![NextAction {
                command: fdcare_cmd("robot-docs", vec!["degraded".to_owned()]),
                why: "inspect degraded-mode and anchor isolation diagnostics".to_owned(),
                requires: "none".to_owned(),
            }],
        );
        format!("{}\n", env.to_canonical_json())
    } else {
        format!(
            "doctor component=anchor status=ok world={}\n\
             remote: {remote_str}\n\
             agent_has_write_credential: false\n\
             remote_writable: {remote_writable}\n\
             checks_passed: 4\n",
            parsed.world_id
        )
    };
    let trace = format_trace(
        &row.name,
        0,
        None,
        None,
        &parsed.world_id,
        regs.catalog.refusals_digest(),
    );
    CliResult {
        exit_code: 0,
        stdout,
        stderr: String::new(),
        trace_event: trace,
    }
}

/// Push-credential variables visible to this process (checked with or without an anchor remote).
fn anchor_credential_leaks(cli_env: &CliEnv) -> Vec<&'static str> {
    ANCHOR_CREDENTIAL_ENV_VARS
        .iter()
        .copied()
        .filter(|var| cli_env.get(var).is_some())
        .collect()
}

/// Threat-T9 anchor separation checks (BD-032): embedded URL credentials, push-credential
/// variables, an SSH agent for an SSH remote, and a writable local remote. Returns the failures
/// and whether this account can write the remote.
fn anchor_separation_failures(remote_str: &str, cli_env: &CliEnv) -> (Vec<String>, bool) {
    let mut failures: Vec<String> = Vec::new();
    let mut remote_writable = false;
    let env_leaks = anchor_credential_leaks(cli_env);

    if url_has_embedded_credentials(remote_str) {
        failures.push("anchor remote URL contains embedded credentials".to_owned());
    }
    if !env_leaks.is_empty() {
        failures.push(format!(
            "agent environment exposes push credential variable(s): {}",
            env_leaks.join(", ")
        ));
    }
    if is_ssh_remote(remote_str) && cli_env.get("SSH_AUTH_SOCK").is_some() {
        failures.push(
            "SSH_AUTH_SOCK is accessible in the agent environment for an SSH anchor remote"
                .to_owned(),
        );
    }
    if let Some(local_path) = resolve_local_remote_path(remote_str)
        && path_is_agent_writable(&local_path)
    {
        remote_writable = true;
        failures.push(format!(
            "agent account has write permission to local anchor remote '{}'",
            local_path.display()
        ));
    }
    (failures, remote_writable)
}

// ============================================================================
// Scope and Stack Read Verbs (BD-060; GATE-SCOPE-01; read-only)
// ============================================================================

fn strs(items: &[String]) -> JsonValue {
    JsonValue::Array(items.iter().map(|s| JsonValue::Str(s.clone())).collect())
}

fn bin_pairs(items: &[(String, String)]) -> JsonValue {
    JsonValue::Array(
        items
            .iter()
            .map(|(c, b)| JsonValue::Str(format!("{c}:{b}")))
            .collect(),
    )
}

/// Counts travel as decimal strings: G-NAKED (494) refuses bare numbers in `data` outside typed claims.
fn json_count(n: usize) -> JsonValue {
    JsonValue::Str(n.to_string())
}

fn refuse_scope(
    regs: &CliRegistries,
    verb: &str,
    world_id: &str,
    as_of: &str,
    err: &ScopeError,
    json_mode: bool,
) -> CliResult {
    let refusal = regs
        .catalog
        .raise(
            RefusalCode::new(err.code()).expect("scope refusal codes are valid"),
            RaiseContext::new(
                err.detail().to_owned(),
                Locator::resource("verb", verb),
                RefusalBasis::EpistemicRule {
                    rule: "scope-read".to_owned(),
                },
            ),
        )
        .expect("scope refusal codes are active");
    build_refusal_cli_result(
        &regs.catalog,
        verb,
        Some(world_id),
        as_of,
        &refusal,
        None,
        json_mode,
        None,
    )
}

fn no_positional(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
) -> Option<CliResult> {
    (!rest.is_empty()).then(|| {
        refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            &format!("unexpected argument; usage: `fdcare {} [--json]`", row.name),
            Some(fdcare_cmd(&row.name, Vec::new())),
            &format!("run `fdcare {}`", row.name),
            parsed.json_mode,
        )
    })
}

fn ok_result(
    row: &VerbRow,
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    stdout: String,
) -> CliResult {
    CliResult {
        exit_code: 0,
        stdout,
        stderr: String::new(),
        trace_event: format_trace(
            &row.name,
            0,
            None,
            None,
            &parsed.world_id,
            regs.catalog.refusals_digest(),
        ),
    }
}

fn handle_scope_status(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
) -> CliResult {
    if let Some(r) = no_positional(row, rest, parsed, regs, as_of) {
        return r;
    }
    let s = match scope_status(&regs.docs_sources.allowlist_toml) {
        Ok(s) => s,
        Err(e) => {
            return refuse_scope(
                regs,
                &row.name,
                &parsed.world_id,
                as_of,
                &e,
                parsed.json_mode,
            );
        }
    };
    let active_verbs = regs.verbs.active_rows().len();
    let stdout = if parsed.json_mode {
        let mut o = JsonObject::new();
        o.insert(
            "active_milestone",
            JsonValue::Str(s.active_milestone.clone()),
        );
        o.insert("row", JsonValue::Str(s.row_id.clone()));
        o.insert("max_main_crates", json_count(s.max_main_crates));
        o.insert("main_crates_count", json_count(s.main_crates.len()));
        o.insert(
            "within_ceiling",
            JsonValue::Bool(s.main_crates.len() <= s.max_main_crates),
        );
        o.insert("main_crates", strs(&s.main_crates));
        o.insert("ingest_crates", strs(&s.ingest_crates));
        o.insert("bins", bin_pairs(&s.bins));
        o.insert("never_shipped_bins", bin_pairs(&s.never_shipped_bins));
        o.insert("verb_ceiling", JsonValue::Str(s.verb_ceiling.clone()));
        o.insert("active_verbs", json_count(active_verbs));
        o.insert("other_rows", strs(&s.other_rows));
        o.insert("allowlist_digest", JsonValue::Str(s.digest.clone()));
        let env = build_ok_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            "CELL-REG",
            &s.digest,
            "scope",
            JsonValue::Object(o),
            None,
            vec![NextAction {
                command: fdcare_cmd("crate contract", vec!["fdcare-cli".to_owned()]),
                why: "read an admitted crate's nine-heading contract".to_owned(),
                requires: "none".to_owned(),
            }],
        );
        format!("{}\n", env.to_canonical_json())
    } else {
        format!(
            "scope status: milestone={} row={} main_crates={}/{} verb_ceiling={} active_verbs={}\n\
             main: {}\ningest: {}\nbins: {}\nlater rows: {}\nallowlist_digest: {}\n",
            s.active_milestone,
            s.row_id,
            s.main_crates.len(),
            s.max_main_crates,
            s.verb_ceiling,
            active_verbs,
            s.main_crates.join(", "),
            s.ingest_crates.join(", "),
            s.bins
                .iter()
                .map(|(c, b)| format!("{c}:{b}"))
                .collect::<Vec<_>>()
                .join(", "),
            s.other_rows.join(", "),
            s.digest
        )
    };
    ok_result(row, parsed, regs, stdout)
}

fn handle_crate_contract(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
) -> CliResult {
    let [name] = rest else {
        return refuse_usage_with_cmd(
            &regs.catalog,
            &row.name,
            &parsed.world_id,
            as_of,
            "expected one crate name; usage: `fdcare crate contract <crate> [--json]`",
            Some(fdcare_cmd("scope status", Vec::new())),
            "list admitted crates with `fdcare scope status`",
            parsed.json_mode,
        );
    };
    let summary =
        scope_status(&regs.docs_sources.allowlist_toml).and_then(|s| crate_contract(name, &s));
    let c = match summary {
        Ok(c) => c,
        Err(e) => {
            return refuse_scope(
                regs,
                &row.name,
                &parsed.world_id,
                as_of,
                &e,
                parsed.json_mode,
            );
        }
    };
    let stdout = if parsed.json_mode {
        let sections = c
            .sections
            .iter()
            .map(|s| {
                let mut o = JsonObject::new();
                o.insert("heading", JsonValue::Str(s.heading.clone()));
                o.insert("line", json_count(s.line));
                o.insert("body_lines", json_count(s.body_lines));
                o.insert("first_line", JsonValue::Str(s.first_line.clone()));
                JsonValue::Object(o)
            })
            .collect();
        let mut o = JsonObject::new();
        o.insert("crate", JsonValue::Str(c.crate_name.clone()));
        o.insert("headings", json_count(c.sections.len()));
        o.insert("contract_digest", JsonValue::Str(c.digest.clone()));
        o.insert("sections", JsonValue::Array(sections));
        let env = build_ok_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            "CELL-REG",
            &c.digest,
            "contract",
            JsonValue::Object(o),
            None,
            vec![NextAction {
                command: fdcare_cmd("scope status", Vec::new()),
                why: "see the allowlist row that admits this crate".to_owned(),
                requires: "none".to_owned(),
            }],
        );
        format!("{}\n", env.to_canonical_json())
    } else {
        let mut out = format!(
            "crate contract: {} headings={}/9 digest={}\n",
            c.crate_name,
            c.sections.len(),
            c.digest
        );
        for s in &c.sections {
            out.push_str(&format!(
                "  L{} {} ({} lines): {}\n",
                s.line, s.heading, s.body_lines, s.first_line
            ));
        }
        out
    };
    ok_result(row, parsed, regs, stdout)
}

fn handle_stack_show(
    row: &VerbRow,
    rest: &[String],
    parsed: &ParsedArgs,
    regs: &CliRegistries,
    as_of: &str,
) -> CliResult {
    if let Some(r) = no_positional(row, rest, parsed, regs, as_of) {
        return r;
    }
    let (rows, digest) = match stack_show(PINNED_STACK_LOCK) {
        Ok(x) => x,
        Err(e) => {
            return refuse_scope(
                regs,
                &row.name,
                &parsed.world_id,
                as_of,
                &e,
                parsed.json_mode,
            );
        }
    };
    let stdout = if parsed.json_mode {
        let items = rows
            .iter()
            .map(|r| {
                let mut o = JsonObject::new();
                o.insert("id", JsonValue::Str(r.id.clone()));
                o.insert("posture", JsonValue::Str(r.posture.clone()));
                o.insert("pin", JsonValue::Str(r.pin.clone()));
                o.insert("status", JsonValue::Str(r.status.clone()));
                o.insert("confined_to", JsonValue::Str(r.confined_to.clone()));
                o.insert("admitted", JsonValue::Str(r.admitted.clone()));
                JsonValue::Object(o)
            })
            .collect();
        let mut o = JsonObject::new();
        o.insert("rows_count", json_count(rows.len()));
        o.insert("lock_digest", JsonValue::Str(digest.clone()));
        o.insert("read_only", JsonValue::Bool(true));
        o.insert("rows", JsonValue::Array(items));
        let env = build_ok_envelope(
            &row.name,
            &parsed.world_id,
            as_of,
            "CELL-REG",
            &digest,
            "stack",
            JsonValue::Object(o),
            None,
            vec![NextAction {
                command: fdcare_cmd("scope status", Vec::new()),
                why: "see which crates the active allowlist row admits".to_owned(),
                requires: "none".to_owned(),
            }],
        );
        format!("{}\n", env.to_canonical_json())
    } else {
        let mut out = format!(
            "stack show: rows={} lock_digest={} (read-only)\n",
            rows.len(),
            digest
        );
        for r in &rows {
            out.push_str(&format!(
                "  {} {} {} {} confined_to={}\n",
                r.id, r.posture, r.pin, r.status, r.confined_to
            ));
        }
        out
    };
    ok_result(row, parsed, regs, stdout)
}

// ============================================================================
// Sealed FMT-ENV-1 Envelope Builders (BD-054 / INV-SURF-3 / G-ENV-1)
// ============================================================================

fn envelope_world(world_id: &str) -> Option<EnvelopeWorld> {
    let selector = fdcare_world::binding::WorldSelector::parse(world_id).ok()?;
    (selector.kind() != WorldKind::Real).then(|| EnvelopeWorld {
        kind: selector.kind(),
        instance: selector.instance().to_owned(),
        tenant: None,
    })
}

fn make_anchor(cell: &str, digest_hex: &str, as_of: &str) -> EnvelopeAnchor {
    let digest = Digest32::from_hex(digest_hex)
        .unwrap_or_else(|_| Digest32::blake3(digest_hex.as_bytes()))
        .to_hex();
    EnvelopeAnchor {
        heads: vec![AnchorHead {
            cell: cell.to_owned(),
            seq: 1,
            digest,
        }],
        as_of: Some(as_of.to_owned()),
        freshness: AnchorFreshness::Current,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_ok_envelope(
    verb: &str,
    world_id: &str,
    as_of: &str,
    cell: &str,
    digest_hex: &str,
    ext_key: &str,
    ext_val: JsonValue,
    list_page: Option<fdcare_claim::envelope::ListPage>,
    next_actions: Vec<NextAction>,
) -> fdcare_claim::envelope::Envelope {
    let mut b = EnvelopeBuilder::new(verb, EnvelopeStatus::Ok, 0)
        .anchor(make_anchor(cell, digest_hex, as_of))
        .data_extension(ext_key, ext_val)
        .seal(DeterminismClass::Exact);
    if let Some(world) = envelope_world(world_id) {
        b = b.world(world);
    }
    if let Some(lp) = list_page {
        b = b.list_page(lp);
    }
    for action in next_actions {
        b = b.add_next_action(action);
    }
    b.build()
        .expect("CLI ok envelope must satisfy FMT-ENV-1 invariants")
}

/// A registry-backed orientation read (`doctor`, `triage`, `next`). A read with any degraded
/// component or unavailable source is `degraded` with exit 4, never a silent 0 (ADR-SURF-06).
#[allow(clippy::too_many_arguments)]
fn build_read_envelope(
    verb: &str,
    world_id: &str,
    as_of: &str,
    digest_hex: &str,
    degraded: bool,
    data: Vec<(&str, JsonValue)>,
    warnings: Vec<(String, String)>,
    next_actions: Vec<NextAction>,
) -> Result<fdcare_claim::envelope::Envelope, fdcare_claim::envelope::EnvelopeError> {
    let (status, exit) = if degraded {
        (EnvelopeStatus::Degraded, 4)
    } else {
        (EnvelopeStatus::Ok, 0)
    };
    let mut b = EnvelopeBuilder::new(verb, status, exit)
        .anchor(make_anchor("CELL-REG", digest_hex, as_of))
        .seal(DeterminismClass::Exact);
    if let Some(world) = envelope_world(world_id) {
        b = b.world(world);
    }
    for (key, value) in data {
        b = b.data_extension(key, value);
    }
    for (code, message) in warnings {
        b = b.add_warning(code, message);
    }
    for action in next_actions {
        b = b.add_next_action(action);
    }
    b.build()
}

/// An envelope that cannot be built (for example above the 32,768 B cap) refuses with its code.
fn refuse_envelope_error(
    regs: &CliRegistries,
    verb: &str,
    world_id: &str,
    as_of: &str,
    error: &fdcare_claim::envelope::EnvelopeError,
    json_mode: bool,
) -> CliResult {
    let refusal = regs
        .catalog
        .raise(
            RefusalCode::new(error.code()).expect("envelope refusal codes are valid"),
            RaiseContext::new(
                error.to_string(),
                Locator::resource("verb", verb),
                RefusalBasis::EpistemicRule {
                    rule: "fmt-env-1".to_owned(),
                },
            ),
        )
        .expect("envelope refusal codes are active");
    build_refusal_cli_result(
        &regs.catalog,
        verb,
        Some(world_id),
        as_of,
        &refusal,
        None,
        json_mode,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_refusal_cli_result(
    catalog: &RefusalCatalog,
    verb: &str,
    world_id: Option<&str>,
    as_of: &str,
    refusal: &Refusal,
    override_fix_cmd: Option<CommandTemplate>,
    json_mode: bool,
    extra_data: Option<(&str, JsonValue)>,
) -> CliResult {
    let code_str = format!("FDCARE-REF-{:03}", refusal.code().as_u16());
    let exit_u8 = refusal.exit().as_u8();
    let trace_world = world_id.unwrap_or("unbound");
    let trace = format_trace(
        verb,
        exit_u8,
        Some(&code_str),
        Some(refusal.family()),
        trace_world,
        catalog.refusals_digest(),
    );

    let mut env_ref = EnvelopeRefusal::from_core_refusal(refusal);
    if let Some(cmd) = override_fix_cmd {
        env_ref.fix_cmd = Some(cmd);
    }
    let next_action = env_ref.fix_cmd.clone().map(|cmd| NextAction {
        command: cmd,
        why: env_ref.fix_hint.clone(),
        requires: "none".to_owned(),
    });

    let stdout = if json_mode {
        let mut b = EnvelopeBuilder::new(verb, EnvelopeStatus::Refused, exit_u8)
            .anchor(make_anchor("CELL-REG", catalog.refusals_digest(), as_of))
            .refusal(env_ref)
            .seal(DeterminismClass::Exact);
        if let Some(world) = world_id.and_then(envelope_world) {
            b = b.world(world);
        }
        if let Some((k, v)) = extra_data {
            b = b.data_extension(k, v);
        }
        if let Some(na) = next_action {
            b = b.add_next_action(na);
        }
        let env = b
            .build()
            .expect("CLI refusal envelope must satisfy FMT-ENV-1 invariants");
        format!("{}\n", env.to_canonical_json())
    } else {
        String::new()
    };

    CliResult {
        exit_code: exit_u8,
        stdout,
        stderr: format!("{refusal}\n"),
        trace_event: trace,
    }
}

#[allow(clippy::too_many_arguments)]
fn refuse_usage_with_cmd(
    catalog: &RefusalCatalog,
    verb: &str,
    world_id: &str,
    as_of: &str,
    detail: &str,
    fix_cmd: Option<CommandTemplate>,
    hint: &str,
    json_mode: bool,
) -> CliResult {
    let refusal = catalog
        .raise(
            RefusalCode::new(346).expect("346 valid"),
            RaiseContext::new(
                detail.to_owned(),
                Locator::resource("cli", verb),
                RefusalBasis::EpistemicRule {
                    rule: "cli-usage".to_owned(),
                },
            )
            .with_detail_hint(hint),
        )
        .expect("346 is active");
    build_refusal_cli_result(
        catalog,
        verb,
        Some(world_id),
        as_of,
        &refusal,
        fix_cmd,
        json_mode,
        None,
    )
}

fn refuse_not_on_allowlist(
    catalog: &RefusalCatalog,
    verb: &str,
    world_id: &str,
    as_of: &str,
    detail: &str,
    json_mode: bool,
) -> CliResult {
    let refusal = catalog
        .raise(
            RefusalCode::new(524).expect("524 valid"),
            RaiseContext::new(
                detail.to_owned(),
                Locator::resource("verb", verb),
                RefusalBasis::EpistemicRule {
                    rule: "allowlist-m0".to_owned(),
                },
            ),
        )
        .expect("524 is active");
    build_refusal_cli_result(
        catalog,
        verb,
        Some(world_id),
        as_of,
        &refusal,
        None,
        json_mode,
        None,
    )
}

// ============================================================================
// Anchor Separation & Deterministic Time / Trace Helpers
// ============================================================================

fn url_has_embedded_credentials(url: &str) -> bool {
    let trimmed = url.trim();
    let Some(scheme_pos) = trimmed.find("://") else {
        return false;
    };
    let scheme = &trimmed[..scheme_pos];
    let after_scheme = &trimmed[scheme_pos + 3..];
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(after_scheme);
    let Some(at_pos) = authority.rfind('@') else {
        return false;
    };
    let userinfo = &authority[..at_pos];
    if userinfo.is_empty() {
        return false;
    }
    if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") {
        return true;
    }
    userinfo.contains(':')
}

fn is_ssh_remote(remote: &str) -> bool {
    let trimmed = remote.trim();
    trimmed.starts_with("ssh://")
        || (!trimmed.contains("://")
            && !trimmed.starts_with('/')
            && !trimmed.starts_with('.')
            && trimmed.contains('@')
            && trimmed.contains(':'))
}

fn resolve_local_remote_path(remote: &str) -> Option<PathBuf> {
    let trimmed = remote.trim();
    if let Some(rest) = trimmed.strip_prefix("file://") {
        return Some(PathBuf::from(rest));
    }
    if trimmed.contains("://") || is_ssh_remote(trimmed) {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

fn path_is_agent_writable(root: &Path) -> bool {
    let candidates = [root.to_path_buf(), root.join("objects"), root.join("refs")];
    for p in candidates {
        let Ok(meta) = fs::metadata(&p) else {
            continue;
        };
        #[cfg(unix)]
        {
            if (meta.permissions().mode() & 0o222) != 0 {
                return true;
            }
        }
        #[cfg(not(unix))]
        {
            if !meta.permissions().readonly() {
                return true;
            }
        }
    }
    false
}

fn is_real_world(world_id: &str) -> bool {
    let lower = world_id.trim().to_ascii_lowercase();
    lower == "real"
        || lower.starts_with("real:")
        || lower.starts_with("real-")
        || lower.starts_with("real_")
        || lower == "prod"
        || lower.starts_with("prod:")
        || lower.starts_with("prod-")
        || lower.starts_with("prod_")
}

/// Howard Hinnant civil-from-days UTC formatter for deterministic `SOURCE_DATE_EPOCH` support.
fn format_unix_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn format_trace(
    verb: &str,
    exit_code: u8,
    code: Option<&str>,
    family: Option<&str>,
    world_id: &str,
    registry_digest: &str,
) -> String {
    let code_json = match code {
        Some(c) => format!("\"{}\"", escape_json(c)),
        None => "null".to_owned(),
    };
    let fam_json = match family {
        Some(f) => format!("\"{}\"", escape_json(f)),
        None => "null".to_owned(),
    };
    format!(
        "{{\"event\":\"cli_dispatch\",\"verb\":\"{}\",\"exit\":{},\"code\":{},\"family\":{},\"world_id\":\"{}\",\"registry_digest\":\"{}\"}}",
        escape_json(verb),
        exit_code,
        code_json,
        fam_json,
        escape_json(world_id),
        escape_json(registry_digest),
    )
}

fn escape_json(s: &str) -> String {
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
    use fdcare_claim::envelope::{Envelope, VerifyOptions};
    use fdcare_cli::robot_docs::ROBOT_DOCS_TOPICS;
    use fdcare_cli::verbs::verify_help_budget_and_footer;

    #[test]
    fn only_the_two_cli_manifest_layouts_select_a_checkout() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("nested checkout");
        for package in ["crates/fdcare-cli", "web/wasm/fdcare"] {
            assert_eq!(checkout_root(&root.join(package)), Some(root.as_path()));
        }
        for other in [
            root.join("web/wasm/engine"),
            root.join("other/wasm/fdcare"),
            root.join("crates/fdcare-cli/src"),
            root.join("../crates/fdcare-cli"),
            PathBuf::from("web/wasm/fdcare"),
        ] {
            assert_eq!(checkout_root(&other), None, "{other:?}");
        }
    }

    #[test]
    fn both_cli_builds_read_the_historical_law_pack_without_promoting_it() {
        let args = ["doctor", "--component", "law_pack", "--json"].map(String::from);
        let env =
            CliEnv::from_lookup(|key| (key == "SOURCE_DATE_EPOCH").then(|| "1796169600".into()));
        let result = dispatch_with_env(&args, &CliRegistries::embedded(), &env);
        assert_eq!(result.exit_code, 4, "{}", result.stdout);
        let envelope = verify_sealed_envelope(&result.stdout);
        let report = envelope.data().get("doctor").unwrap().as_object().unwrap();
        assert_eq!(
            report.get("capture_origin").and_then(JsonValue::as_str),
            Some("historical_tx_archive")
        );
        assert_eq!(
            report
                .get("original_unavailable_count")
                .and_then(JsonValue::as_str),
            Some("0")
        );
        assert!(
            !report
                .get("sources")
                .unwrap()
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_eq!(report.get("missing_count"), report.get("source_checks"));
        let verification = report.get("verification").unwrap().as_object().unwrap();
        assert_eq!(
            verification.get("state").and_then(JsonValue::as_str),
            Some("unverified_editions")
        );
    }

    #[test]
    fn law_source_and_verification_use_the_invocation_on_both_sides_of_midnight() {
        use std::time::{Duration, UNIX_EPOCH};

        let args = ["doctor", "--component", "law_pack", "--json"].map(String::from);
        let midnight = UNIX_EPOCH + Duration::from_secs(1_796_169_600);
        let tick = Duration::from_micros(1);
        // Dispatch these readings from the same checkout long after their
        // invocation. Neither registry loading nor source checks can move them.
        for (invoked_at, as_of, date) in [
            (midnight - tick, "2026-12-01T23:59:59.999999Z", "2026-12-01"),
            (midnight + tick, "2026-12-02T00:00:00.000001Z", "2026-12-02"),
        ] {
            let env = CliEnv {
                invoked_at,
                ..CliEnv::default()
            };
            let regs = CliRegistries::load(None);
            let result = dispatch_with_env(&args, &regs, &env);
            assert_eq!(result.exit_code, 4, "{}", result.stdout);
            let envelope = verify_sealed_envelope(&result.stdout);
            assert_eq!(envelope.anchor().as_of.as_deref(), Some(as_of));
            let report = envelope.data().get("doctor").unwrap().as_object().unwrap();
            let verification = report.get("verification").unwrap().as_object().unwrap();
            let facts = verification.get("facts").unwrap().as_object().unwrap();
            assert_eq!(
                facts.get("as_of_date").and_then(JsonValue::as_str),
                Some(date)
            );
            assert_eq!(report.get("missing_count"), report.get("source_checks"));
        }
    }

    #[test]
    fn invalid_law_selectors_never_choose_the_checkout_or_working_directory() {
        let args = ["doctor", "--component", "law_pack", "--json"].map(String::from);
        let regs = CliRegistries::embedded();
        for key in ["FDCARE_REGISTRIES_DIR", "FDCARE_LAW_SNAPSHOT_ROOT"] {
            let inputs = [
                std::ffi::OsString::new(),
                "  ".into(),
                #[cfg(unix)]
                {
                    use std::os::unix::ffi::OsStringExt;
                    std::ffi::OsString::from_vec(b"/invalid\xff".to_vec())
                },
            ];
            for input in inputs {
                let env = CliEnv::from_lookup(|name| (name == key).then(|| input.clone()));
                let result = dispatch_with_env(&args, &regs, &env);
                assert_eq!(result.exit_code, 2, "{key} {input:?}: {}", result.stdout);
                let refusal = verify_sealed_envelope(&result.stdout);
                assert_eq!(refusal.refusal().unwrap().code.as_u16(), 346);
            }
            // A file cannot be a registry or a snapshot directory. Its
            // presence must never trigger a second attempt at the default.
            let file = repository_root().unwrap().join("Cargo.toml");
            let env =
                CliEnv::from_lookup(|name| (name == key).then(|| file.clone().into_os_string()));
            let result = dispatch_with_env(&args, &regs, &env);
            let refusal = verify_sealed_envelope(&result.stdout);
            assert_eq!(refusal.refusal().unwrap().code.as_u16(), 251);
            if key == "FDCARE_REGISTRIES_DIR" {
                assert!(matches!(
                    rules_read::load_catalog(&env),
                    Err(store_read::ReadError(526, _))
                ));
            }
        }
    }

    #[test]
    fn demand_selector_preserves_presence_and_exact_path_without_changing_other_keys() {
        const KEY: &str = "FDCARE_DEMAND_CONFIG";
        assert_eq!(CliEnv::from_lookup(|_| None).get(KEY), None);
        for raw in ["", " \t", "relative", "/archive/with spaces "] {
            let env = CliEnv::from_lookup(|key| match key {
                KEY => Some(raw.into()),
                "FDCARE_TENANT" => Some(" ".into()),
                _ => None,
            });
            assert_eq!(env.get(KEY), Some(raw));
            assert_eq!(env.get("FDCARE_TENANT"), None);
            if !raw.starts_with('/') {
                assert_eq!(demand_source::select(&env, "sim:W-demand").err().unwrap().0, 346);
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_unicode_demand_selector_cannot_become_absent_or_a_lossy_path() {
        use std::os::unix::ffi::OsStringExt;
        let env = CliEnv::from_lookup(|key| {
            (key == "FDCARE_DEMAND_CONFIG").then(|| std::ffi::OsString::from_vec(b"/x\xff".to_vec()))
        });
        assert_eq!(env.get("FDCARE_DEMAND_CONFIG"), Some(""));
        assert_eq!(demand_source::select(&env, "sim:W-demand").err().unwrap().0, 346);
    }

    pub(super) fn run(args: &[&str]) -> CliResult {
        let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        let regs = CliRegistries::embedded();
        dispatch_with_env(&owned, &regs, &CliEnv::default())
    }

    #[test]
    fn world_selection_keeps_closed_aliases_and_rejects_repetition_before_dispatch() {
        for selector in [
            "real", "Real:a", "REAL-a", "real_a", "prod", "PROD:a", "prod-a", "prod_a",
        ] {
            let denied = run(&[
                "why",
                "340",
                "--world",
                selector,
                "--world=sim:W-a",
                "--json",
            ]);
            assert_eq!(denied.exit_code, 7);
            let envelope = verify_sealed_envelope(&denied.stdout);
            assert_eq!(envelope.refusal().unwrap().code.as_u16(), 325);
        }
        let repeated = run(&["why", "340", "--world=sim:W-a", "--world=sim:W-b", "--json"]);
        assert_eq!(repeated.exit_code, 2);
        let envelope = verify_sealed_envelope(&repeated.stdout);
        assert_eq!(envelope.refusal().unwrap().code.as_u16(), 346);
        let fix = envelope.refusal().unwrap().fix_cmd.as_ref().unwrap();
        let command: Vec<_> = fix
            .verb
            .split_whitespace()
            .chain(fix.argv.iter().map(String::as_str))
            .collect();
        assert_eq!(run(&command).exit_code, 0);
    }

    #[test]
    fn a_repeated_focus_or_count_is_refused_and_not_silently_replaced() {
        for args in [
            &["case", "board", "--focus", "custody", "--focus", "clocks", "--json"][..],
            &["triage", "--focus=ops", "--focus", "gym", "--json"],
            &["next", "--count", "1", "--count=2", "--json"],
        ] {
            let refused = run(args);
            assert_eq!(refused.exit_code, 2, "{args:?}");
            let envelope = verify_sealed_envelope(&refused.stdout);
            assert_eq!(envelope.refusal().unwrap().code.as_u16(), 346);
            assert!(refused.stdout.contains("only once"), "{}", refused.stdout);
            assert!(!refused.stdout.contains("supply a value"), "{}", refused.stdout);
        }
    }

    /// The end of a keyed trace line for an answer without a page, asked without a limit or cursor.
    const NO_PAGE: &str = ",\"page\":{\"limit_asked\":null,\"cursor\":false,\"limit\":null,\"more\":false}}";

    /// A harness tells the largest page, a continuation, a limit over the budget and a refused
    /// continuation apart from these four facts, without the arguments.
    #[test]
    fn a_keyed_trace_has_the_page_asked_and_answered() {
        let paged = CliResult {
            exit_code: 0,
            stdout: concat!(
                "{\"data\":{},\"page\":{\"limit\":1000,\"cursor\":\"c1:7\",",
                "\"next_cursor\":\"c1:1007\",\"truncated\":true}}"
            )
            .to_owned(),
            stderr: String::new(),
            trace_event: String::new(),
        };
        let refused = CliResult {
            exit_code: 2,
            stdout: "{\"data\":{},\"refusal\":{\"code\":\"FDCARE-REF-346\"}}".to_owned(),
            stderr: String::new(),
            trace_event: String::new(),
        };
        let facts = |argv: &[&str], result: &CliResult| {
            let args: Vec<String> = argv.iter().map(|arg| (*arg).to_owned()).collect();
            let line = result_event(&args, result, std::time::Duration::from_micros(5), "one", None);
            let at = line.find(",\"page\":").unwrap_or_else(|| panic!("no page facts: {line}"));
            line[at + 8..line.len() - 1].to_owned()
        };
        let continued = ["data", "status", "--limit", "1000", "--cursor", "c1:7", "--json"];
        assert_eq!(
            facts(&continued, &paged),
            "{\"limit_asked\":1000,\"cursor\":true,\"limit\":1000,\"more\":true}"
        );
        // A refusal has no page, whatever was asked.
        assert_eq!(
            facts(&["data", "status", "--limit=1001"], &refused),
            "{\"limit_asked\":1001,\"cursor\":false,\"limit\":null,\"more\":false}"
        );
        assert_eq!(
            facts(&["data", "status", "--cursor=c1:7", "--limit", "many"], &refused),
            "{\"limit_asked\":null,\"cursor\":true,\"limit\":null,\"more\":false}"
        );
        // A flag that only starts like `--limit` is not it, and a cursor flag counts without its value.
        assert_eq!(
            facts(&["ask", "list", "--limits", "3", "--cursor"], &refused),
            "{\"limit_asked\":null,\"cursor\":true,\"limit\":null,\"more\":false}"
        );
        let args = continued.map(str::to_owned);
        let plain = result_event(&args, &paged, std::time::Duration::from_micros(5), "", None);
        assert!(!plain.contains("page"), "{plain}");
    }

    /// A case id is short enough to be found from a plain digest, so the log only has keyed ones.
    #[test]
    fn a_trace_has_digests_of_input_and_answer_only_under_a_key() {
        let args = ["case", "show", "C-1-3", "--json"].map(str::to_owned);
        let result = CliResult {
            exit_code: 0,
            stdout: "{\"data\":{\"case\":\"C-1-3\"}}".to_owned(),
            stderr: String::new(),
            trace_event: String::new(),
        };
        let line = |key: &str, args: &[String]| {
            result_event(
                args,
                &result,
                std::time::Duration::from_micros(5),
                key,
                None,
            )
        };
        assert_eq!(
            line("", &args),
            "{\"event\":\"cli_result\",\"help\":false,\"exit\":0,\"bytes\":25,\"micros\":5}"
        );
        let keyed = line("one", &args);
        assert!(keyed.contains("\"args_digest\":\"") && keyed.contains("\"data_digest\":\""));
        assert!(keyed.ends_with(&format!(",\"named\":[]{NO_PAGE}")), "{keyed}");
        // The next commands an answer offers, then its fix, by verb and in that order.
        let offered = CliResult {
            exit_code: 2,
            stdout: concat!(
                "{\"data\":{},\"next_actions\":[{\"command\":{\"verb\":\"case board\",\"argv\":[]},",
                "\"why\":\"w\",\"requires\":\"\"}],\"refusal\":{\"code\":\"FDCARE-REF-346\",",
                "\"fix_cmd\":{\"verb\":\"world list\",\"argv\":[\"--json\"]}}}"
            )
            .to_owned(),
            stderr: String::new(),
            trace_event: String::new(),
        };
        let named = result_event(
            &args,
            &offered,
            std::time::Duration::from_micros(5),
            "one",
            None,
        );
        assert!(named.ends_with(&format!(",\"named\":[\"case board\",\"world list\"]{NO_PAGE}")), "{named}");
        assert!(!line("", &args).contains("named"));
        let plain = Digest32::blake3("case\u{1f}show\u{1f}C-1-3".as_bytes()).to_hex();
        assert!(!keyed.contains(&plain) && !keyed.contains("C-1-3"));
        assert_ne!(keyed, line("two", &args));
        let own = env::current_exe().and_then(fs::canonicalize).unwrap();
        let program = Digest32::blake3_keyed(
            Digest32::blake3(b"one").as_bytes(),
            own.to_string_lossy().as_bytes(),
        );
        assert!(keyed.contains(&format!("\"program\":\"{}\"", program.to_hex())));
        // `--json` changes the form of an answer and `--world` where it is read, not what was asked.
        assert_eq!(keyed, line("one", &args[..3]));
        for world in [&["--world", "sim-1"][..], &["--world=sim-1"]] {
            let mut placed: Vec<String> = world.iter().map(|arg| (*arg).to_owned()).collect();
            placed.extend(args.iter().cloned());
            assert_eq!(keyed, line("one", &placed), "{world:?}");
        }
        assert_ne!(keyed, line("one", &args[..2]));
    }

    /// A harness compares the data before and after a read; without a key there is no digest of it.
    #[test]
    fn a_keyed_trace_has_the_data_before_and_after_the_command() {
        let args = ["world", "list", "--json"].map(str::to_owned);
        let result = CliResult {
            exit_code: 0,
            stdout: "{\"data\":{\"worlds\":[]}}".to_owned(),
            stderr: String::new(),
            trace_event: String::new(),
        };
        let took = std::time::Duration::from_micros(5);
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let both = [Some(a.clone()), Some(b.clone())];
        let line = result_event(&args, &result, took, "one", Some(&both));
        let fields = format!(",\"state_before\":\"{a}\",\"state_after\":\"{b}\",\"named\":[]{NO_PAGE}");
        assert!(line.ends_with(&fields), "{line}");
        let unread = result_event(&args, &result, took, "one", Some(&[Some(a.clone()), None]));
        let half = format!("\"state_before\":\"{a}\",\"state_after\":null,");
        assert!(unread.contains(&half), "{unread}");
        let untaken = result_event(&args, &result, took, "one", None);
        let neither = "\"state_before\":null,\"state_after\":null,";
        assert!(untaken.contains(neither), "{untaken}");
        let plain = result_event(&args, &result, took, "", Some(&both));
        assert!(!plain.contains("state_") && !plain.contains(&a), "{plain}");
    }

    pub(super) fn verify_sealed_envelope(raw: &str) -> Envelope {
        Envelope::decode_and_verify(
            raw.trim(),
            &VerifyOptions {
                require_certificate: true,
                ..VerifyOptions::default()
            },
        )
        .unwrap_or_else(|e| panic!("invalid FMT-ENV-1 envelope: {e}\nraw={raw}"))
    }

    #[test]
    fn early_argument_failures_keep_sealed_json_regardless_of_flag_order() {
        for args in [
            vec!["rules", "show", "--jur", "US-TX", "--topic", "preneed", "--topic", "holding"],
            vec!["rules", "show", "--jur", "US-TX", "--topic"],
            vec!["rules", "show", "--topic="],
            vec!["forecast", "register", "--author", "one", "--author", "two"],
            vec!["forecast", "register", "--author"],
            vec!["ledger", "verify", "--cell"],
            vec!["triage", "--focus"],
        ] {
            for json_first in [false, true] {
                let mut invocation = args.clone();
                if json_first { invocation.insert(0, "--json"); } else { invocation.push("--json"); }
                let result = run(&invocation);
                assert_eq!(result.exit_code, 2, "{invocation:?}: {}", result.stderr);
                let envelope = verify_sealed_envelope(&result.stdout);
                assert_eq!(envelope.refusal().unwrap().code.as_u16(), 346, "{invocation:?}");
                assert!(envelope.claims().is_empty());
                let flags = envelope.flags().to_canonical_json();
                assert_eq!(flags.matches(":false").count(), 12);
                assert!(!flags.contains(":true"));
            }
        }
    }

    #[test]
    fn positional_or_attached_json_text_does_not_select_json_output() {
        for args in [
            &["rules", "show", "--topic", "--", "--json"][..],
            &["why", "--", "--json"][..],
            &["rules", "show", "--topic=--json"][..],
        ] {
            let result = run(args);
            assert_eq!(result.exit_code, 2, "{args:?}");
            assert!(result.stdout.is_empty(), "{args:?}: {}", result.stdout);
            assert!(!result.stderr.is_empty(), "{args:?}");
        }
    }

    #[test]
    fn why_and_aliases_emit_sealed_fmt_env_1_and_canonical_stderr_notice() {
        let a = run(&["why", "340"]);
        let b = run(&["refusal", "explain", "FDCARE-REF-340"]);
        let c = run(&["explain", "340"]);
        assert_eq!(a.exit_code, 0);
        assert_eq!(b.exit_code, 0);
        assert_eq!(c.exit_code, 0);
        assert_eq!(a.stdout, b.stdout);
        assert_eq!(a.stdout, c.stdout);
        assert!(a.stderr.is_empty());
        assert!(b.stderr.contains("canonical verb 'why'"));
        assert!(c.stderr.contains("canonical verb 'why'"));
        assert!(a.stdout.contains("FDCARE-REF-340 — ReservedActByAgent"));

        let aj = run(&["why", "340", "--json"]);
        let bj = run(&["refusal", "explain", "340", "--json"]);
        assert_eq!(aj.exit_code, 0);
        assert_eq!(aj.stdout, bj.stdout);
        let env = verify_sealed_envelope(&aj.stdout);
        assert_eq!(env.verb(), "why");
        assert_eq!(env.exit(), 0);
        assert!(aj.stdout.contains("\"id\":\"FDCARE-REF-340\""));
        assert!(aj.stdout.contains("\"family\":\"AUTH-SAFE\""));
        assert!(aj.stdout.contains("\"exit\":\"7\""));
    }

    fn why_fixes(env: &Envelope) -> (Option<String>, Option<String>) {
        let why = env.data().get("why").unwrap().as_object().unwrap();
        let text = |key| why.get(key).and_then(JsonValue::as_str).map(str::to_owned);
        (text("fix_cmd"), text("planned_fix_cmd"))
    }

    #[test]
    fn why_names_a_fix_command_only_when_that_command_is_active() {
        let fixes = |code: &str| {
            let res = run(&["why", code, "--json"]);
            assert_eq!(res.exit_code, 0, "why {code} failed: {}", res.stderr);
            why_fixes(&verify_sealed_envelope(&res.stdout))
        };
        assert_eq!(
            fixes("100"),
            (Some("fdcare units dialect show <src>".to_owned()), None)
        );
        assert_eq!(fixes("101"), (None, None));
        // `data snapshot` is registered but not active, so running it now refuses.
        assert_eq!(
            fixes("250"),
            (None, Some("fdcare data snapshot --source <id>".to_owned()))
        );
        assert_eq!(run(&["data", "snapshot"]).exit_code, 8);
    }

    #[test]
    fn why_golden_30_codes_across_all_exit_families_2_through_9() {
        let golden_30: [u16; 30] = [
            322, 345, 346, 100, 109, 110, 128, 152, 200, 220, 241, 248, 262, 503, 700, 182, 502,
            509, 515, 231, 233, 513, 215, 257, 325, 332, 340, 490, 524, 506,
        ];
        let catalog = RefusalCatalog::embedded_m0();
        let mut covered_exits = std::collections::BTreeSet::new();
        for code in golden_30.into_iter().chain([235, 516]) {
            let res = run(&["why", &code.to_string(), "--json"]);
            assert_eq!(res.exit_code, 0, "why {code} failed: {}", res.stderr);
            let env = verify_sealed_envelope(&res.stdout);
            assert_eq!(env.verb(), "why");
            let expected = catalog.explain(&code.to_string()).expect("active code");
            assert!(res.stdout.contains(&format!("\"id\":\"{}\"", expected.id)));
            let (fix, planned) = why_fixes(&env);
            assert_eq!(
                fix,
                expected.live_fix_cmd.as_ref().map(format_command_template)
            );
            assert_eq!(
                planned,
                if fix.is_some() {
                    None
                } else {
                    expected
                        .planned_fix_cmd
                        .as_ref()
                        .map(format_command_template)
                }
            );
            covered_exits.insert(expected.exit.unwrap().as_u8());
        }
        assert_eq!(
            covered_exits.into_iter().collect::<Vec<_>>(),
            vec![2, 3, 4, 5, 6, 7, 8, 9]
        );
    }

    #[test]
    fn tombstones_unknown_flags_verbs_topics_above_m0_and_all_12_robot_docs() {
        // Tombstone 181 -> superseded_by 533 inside sealed FMT-ENV-1 envelope.
        let t = run(&["why", "181", "--json"]);
        assert_eq!(t.exit_code, 0);
        verify_sealed_envelope(&t.stdout);
        assert!(t.stdout.contains("\"status\":\"tombstoned\""));
        assert!(t.stdout.contains("\"superseded_by\":\"FDCARE-REF-533\""));

        // Unknown refusal code -> 346 exit 2 in sealed envelope with nearest valid codes.
        let u = run(&["why", "999", "--json"]);
        assert_eq!(u.exit_code, 2);
        verify_sealed_envelope(&u.stdout);
        assert!(u.stdout.contains("\"code\":\"FDCARE-REF-346\""));
        assert!(u.stderr.contains("nearest valid codes:"));

        // Unknown flag `--jsno` -> 346 exit 2 with edit-distance-1 `--json` fix_cmd!
        let bad_flag = run(&["why", "340", "--jsno", "--json"]);
        assert_eq!(bad_flag.exit_code, 2);
        let bf_env = verify_sealed_envelope(&bad_flag.stdout);
        assert_eq!(
            bf_env
                .refusal()
                .and_then(|r| r.fix_cmd.as_ref())
                .map(|c| c.argv.clone()),
            Some(vec!["340".to_owned(), "--json".to_owned()])
        );

        // Unknown verb `whz` -> 346 exit 2 with edit-distance-1 non-mutating `why` fix_cmd!
        let bad_verb = run(&["whz", "--json"]);
        assert_eq!(bad_verb.exit_code, 2);
        let bv_env = verify_sealed_envelope(&bad_verb.stdout);
        assert_eq!(
            bv_env
                .refusal()
                .and_then(|r| r.fix_cmd.as_ref())
                .map(|c| c.verb.as_str()),
            Some("why")
        );

        // Verb above M0 allowlist (`act attest`, `gym status`) -> 524 exit 8!
        for above in [
            &["act", "attest", "--json"][..],
            &["gym", "status", "--json"][..],
        ] {
            let r = run(above);
            assert_eq!(r.exit_code, 8);
            verify_sealed_envelope(&r.stdout);
            assert!(r.stdout.contains("\"code\":\"FDCARE-REF-524\""));
        }

        // Real world -> 325 exit 7 in sealed envelope.
        let rw = run(&["--world", "real-prod-001", "why", "340", "--json"]);
        assert_eq!(rw.exit_code, 7);
        verify_sealed_envelope(&rw.stdout);
        assert!(rw.stdout.contains("\"code\":\"FDCARE-REF-325\""));
        assert!(rw.stdout.contains("\"verb\":\"world list\""));

        // All 12 robot-docs topics emit valid sealed FMT-ENV-1 envelopes (<= 32 KiB, 0 bare numbers).
        for topic in ROBOT_DOCS_TOPICS {
            let r = run(&["robot-docs", topic, "--json"]);
            assert_eq!(r.exit_code, 0, "topic {topic} failed: {}", r.stderr);
            verify_sealed_envelope(&r.stdout);
            assert!(!r.stdout.contains('\x1b'), "ANSI forbidden in {topic}");
        }

        // Unknown robot-docs topic `guied` -> 346 with edit-distance-1 `guide` fix_cmd!
        let bad_topic = run(&["robot-docs", "guied", "--json"]);
        assert_eq!(bad_topic.exit_code, 2);
        let bt_env = verify_sealed_envelope(&bad_topic.stdout);
        assert_eq!(
            bt_env
                .refusal()
                .and_then(|r| r.fix_cmd.as_ref())
                .map(|c| c.argv.clone()),
            Some(vec!["guide".to_owned()])
        );

        // Root help + every active verb `--help` < 80 lines with 4-line AGENT/AUTOMATION footer.
        let root_h = run(&["--help"]);
        assert_eq!(root_h.exit_code, 0);
        verify_help_budget_and_footer("root --help", &root_h.stdout).expect("root help budget");
        let guide = run(&["robot-docs", "guide"]);
        verify_help_budget_and_footer("robot-docs guide", &guide.stdout).expect("guide budget");
    }

    #[test]
    fn doctor_component_anchor_enforces_no_agent_write_credentials_and_read_only_remote() {
        let regs = CliRegistries::embedded();
        let run_env = |args: &[&str], env: &CliEnv| {
            let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
            dispatch_with_env(&owned, &regs, env)
        };

        let clean_env = CliEnv::default();
        let ok = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "https://anchors.example.invalid/org/anchors.git",
                "--json",
            ],
            &clean_env,
        );
        assert_eq!(ok.exit_code, 0, "stderr: {}", ok.stderr);
        let env = verify_sealed_envelope(&ok.stdout);
        assert_eq!(env.verb(), "doctor");
        assert!(ok.stdout.contains("\"component\":\"anchor\""));
        assert!(ok.stdout.contains("\"agent_has_write_credential\":false"));
        assert!(ok.stdout.contains("\"execution_authorized\":false"));

        // Embedded token -> 239 (exit 8) in sealed envelope.
        let cred_url = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "https://tok_secret@anchors.example.invalid/org/anchors.git",
                "--json",
            ],
            &clean_env,
        );
        assert_eq!(cred_url.exit_code, 8);
        verify_sealed_envelope(&cred_url.stdout);
        assert!(cred_url.stdout.contains("\"code\":\"FDCARE-REF-239\""));

        // Push credential env var -> 239 (exit 8).
        let mut leak_env = CliEnv::default();
        leak_env.vars.insert(
            "FDCARE_ANCHOR_PUSH_KEY".to_owned(),
            "/etc/keys/operator.key".to_owned(),
        );
        let env_fail = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "https://anchors.example.invalid/org/anchors.git",
                "--json",
            ],
            &leak_env,
        );
        assert_eq!(env_fail.exit_code, 8);
        verify_sealed_envelope(&env_fail.stdout);
        assert!(env_fail.stdout.contains("\"code\":\"FDCARE-REF-239\""));

        // SSH remote with SSH_AUTH_SOCK -> 239 (exit 8).
        let mut ssh_env = CliEnv::default();
        ssh_env.vars.insert(
            "SSH_AUTH_SOCK".to_owned(),
            "/var/run/ssh-agent.sock".to_owned(),
        );
        let ssh_fail = run_env(
            &[
                "doctor",
                "--component",
                "anchor",
                "--remote",
                "git@anchors.example.invalid:org/anchors.git",
                "--json",
            ],
            &ssh_env,
        );
        assert_eq!(ssh_fail.exit_code, 8);
        assert!(ssh_fail.stdout.contains("\"code\":\"FDCARE-REF-239\""));

        // Local bare-repo writability check.
        #[cfg(unix)]
        {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("target")
                .join("test-tmp")
                .join(format!("doctor-anchor-{}", std::process::id()));
            fs::create_dir_all(&dir).expect("create test dir");
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("chmod 0755");
            let dir_str = dir.to_string_lossy().into_owned();

            let writable_res = run_env(
                &[
                    "doctor",
                    "--component",
                    "anchor",
                    "--remote",
                    &dir_str,
                    "--json",
                ],
                &clean_env,
            );
            assert_eq!(writable_res.exit_code, 8);
            verify_sealed_envelope(&writable_res.stdout);
            assert!(writable_res.stdout.contains("\"code\":\"FDCARE-REF-239\""));

            fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).expect("chmod 0555");
            let ro_res = run_env(
                &[
                    "doctor",
                    "--component",
                    "anchor",
                    "--remote",
                    &dir_str,
                    "--json",
                ],
                &clean_env,
            );
            assert_eq!(ro_res.exit_code, 0, "stderr: {}", ro_res.stderr);
            verify_sealed_envelope(&ro_res.stdout);
            assert!(ro_res.stdout.contains("\"remote_writable\":false"));
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o755));
        }

        // BD-056: no --component is the twelve-component report (degraded here, exit 4: no sealer
        // socket is configured); an unknown component -> 346 (exit 2); Real -> 325 (exit 7).
        let full = run_env(&["doctor", "--json"], &clean_env);
        assert_eq!(full.exit_code, 4, "{}", full.stderr);
        let full_env = verify_sealed_envelope(&full.stdout);
        let components = scope_data(&full_env, "doctor")
            .get("components")
            .and_then(JsonValue::as_array)
            .expect("data.doctor.components");
        assert_eq!(components.len(), 12);
        let unknown = run_env(
            &["doctor", "--component", "unknown-future", "--json"],
            &clean_env,
        );
        assert_eq!(unknown.exit_code, 2);
        assert!(
            unknown.stdout.contains("\"code\":\"FDCARE-REF-346\""),
            "{}",
            unknown.stdout
        );
        assert_eq!(
            run_env(
                &[
                    "--world",
                    "real-prod-001",
                    "doctor",
                    "--component",
                    "anchor",
                    "--json",
                ],
                &clean_env,
            )
            .exit_code,
            7
        );
    }

    fn scope_data<'a>(env: &'a Envelope, key: &str) -> &'a JsonObject {
        env.data()
            .get(key)
            .and_then(JsonValue::as_object)
            .unwrap_or_else(|| panic!("data.{key} missing"))
    }

    #[test]
    fn scope_status_reports_the_active_m0_row_within_its_ceiling() {
        let r = run(&["scope", "status", "--json"]);
        assert_eq!(r.exit_code, 0, "{}", r.stderr);
        let env = verify_sealed_envelope(&r.stdout);
        let s = scope_data(&env, "scope");
        assert_eq!(
            s.get("active_milestone").and_then(JsonValue::as_str),
            Some("M0")
        );
        assert_eq!(s.get("row").and_then(JsonValue::as_str), Some("allow-M0"));
        assert_eq!(s.get("within_ceiling"), Some(&JsonValue::Bool(true)));
        assert_eq!(
            s.get("max_main_crates"),
            Some(&JsonValue::Str("12".to_owned()))
        );
        let text = run(&["scope", "status"]);
        assert_eq!(text.exit_code, 0);
        assert!(
            text.stdout
                .starts_with("scope status: milestone=M0 row=allow-M0 main_crates="),
            "{}",
            text.stdout
        );
    }

    #[test]
    fn crate_contract_shows_nine_headings_and_refuses_unlisted_crates_524() {
        let r = run(&["crate", "contract", "fdcare-cli", "--json"]);
        assert_eq!(r.exit_code, 0, "{}", r.stderr);
        let env = verify_sealed_envelope(&r.stdout);
        let c = scope_data(&env, "contract");
        assert_eq!(c.get("headings"), Some(&JsonValue::Str("9".to_owned())));
        assert_eq!(
            c.get("sections")
                .and_then(JsonValue::as_array)
                .map(<[JsonValue]>::len),
            Some(9)
        );

        let off = run(&["crate", "contract", "fdcare-mcp", "--json"]);
        assert_eq!(off.exit_code, 8);
        let env = verify_sealed_envelope(&off.stdout);
        let refusal = env.refusal().expect("refusal");
        assert_eq!(refusal.code.as_u16(), 524);
        assert_eq!(refusal.exit, 8);
        assert_eq!(refusal.fix_hint, "wait, or draft an amendment");
        assert!(refusal.what.contains("fdcare-mcp"), "{}", refusal.what);

        assert_eq!(
            run(&["crate", "contract"]).exit_code,
            2,
            "missing crate is a usage refusal (346)"
        );
    }

    #[test]
    fn stack_show_lists_the_pinned_lock_read_only() {
        let r = run(&["stack", "show", "--json"]);
        assert_eq!(r.exit_code, 0, "{}", r.stderr);
        let env = verify_sealed_envelope(&r.stdout);
        let s = scope_data(&env, "stack");
        assert_eq!(s.get("read_only"), Some(&JsonValue::Bool(true)));
        let rows = s.get("rows").and_then(JsonValue::as_array).expect("rows");
        assert!(rows.iter().any(|x| {
            x.as_object()
                .and_then(|o| o.get("id"))
                .and_then(JsonValue::as_str)
                == Some("FD-RUST-00")
        }));
        assert_eq!(run(&["stack", "show", "extra"]).exit_code, 2);
    }

    #[test]
    fn scope_verbs_refuse_real_worlds_325() {
        for argv in [
            ["scope", "status"].as_slice(),
            &["crate", "contract", "fdcare-cli"],
            &["stack", "show"],
        ] {
            let mut full = vec!["--world", "real-prod-001"];
            full.extend_from_slice(argv);
            full.push("--json");
            assert_eq!(run(&full).exit_code, 7, "{argv:?}");
        }
    }
}
