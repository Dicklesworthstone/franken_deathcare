//! Execute the four GATE-DATA-01 mechanisms without acquiring or releasing data.
//!
//! The expected matrix and distribution policy are authenticated before any arm
//! runs. Observations come from the core guards; recorded gate results are never
//! inputs. A selected arm's result cannot stand in for the complete matrix.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_claim::envelope::{Envelope, parse_json_bounded};
use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::registry::{
    LaneSinkMatrix, Milestone, TomlDocument, canonical_digest, load_distribution_targets,
    load_lane_sink_matrix, load_meta, parse_toml,
};
use fdcare_core::rights::firewall::{ArmAOutcome, DistributionPolicy, evaluate_arm_a};
use fdcare_core::rights::label_classes::{
    ArmBOutcome, ArmCOutcome, evaluate_arm_b, evaluate_arm_c,
};
use fdcare_core::rights::lineage::{
    ArmDExpected, ArmDFixture, ArmDOutcome, arm_d_fixtures, evaluate_arm_d_over,
};

use super::{
    CliEnv, CliRegistries, CliResult, DeterminismClass, Digest32, EnvelopeBuilder,
    EnvelopeStatus, JsonObject, JsonValue, Locator, NextAction, ParsedArgs, RaiseContext,
    RefusalBasis, RefusalCode, VerbRow, build_refusal_cli_result, envelope_world,
    format_trace, make_anchor, refuse_envelope_error,
};

const MATRIX: &str = include_str!("../../../registries/lane_sink_matrix.toml");
const TARGETS: &str = include_str!("../../../registries/distribution_targets.toml");
const MAX_REGISTRY_BYTES: usize = 2 * 1024 * 1024;
const MAX_DIAGNOSTIC_BYTES: usize = 2 * 1024 * 1024;
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub(super) struct Problem {
    pub(super) code: u16,
    pub(super) detail: &'static str,
}

fn invalid(detail: &'static str) -> Problem { Problem { code: 526, detail } }
fn usage(detail: &'static str) -> Problem { Problem { code: 346, detail } }
fn string(value: impl ToString) -> JsonValue { JsonValue::Str(value.to_string()) }

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    let mut out = JsonObject::new();
    for (key, value) in fields { out.insert(key, value); }
    JsonValue::Object(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selection { Full, A, B, C, D }

impl Selection {
    fn parse(raw: Option<&str>) -> Result<Self, Problem> {
        match raw {
            Some("full") => Ok(Self::Full),
            Some("arm-a") => Ok(Self::A),
            Some("arm-b") => Ok(Self::B),
            Some("arm-c") => Ok(Self::C),
            Some("arm-d") => Ok(Self::D),
            _ => Err(usage("--matrix requires full, arm-a, arm-b, arm-c or arm-d")),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Full => "full", Self::A => "arm-a", Self::B => "arm-b",
            Self::C => "arm-c", Self::D => "arm-d",
        }
    }

    fn includes(self, arm: Self) -> bool { self == Self::Full || self == arm }
}

/// No parent traversal or symlink ancestor may redirect an input or output.
pub(super) fn absolute(raw: &str) -> Result<PathBuf, Problem> {
    if raw.is_empty() || raw.len() > 4096 || raw.chars().any(char::is_control) {
        return Err(usage("a bounded filesystem path is required"));
    }
    let path = PathBuf::from(raw);
    if path.components().any(|part| !matches!(part, Component::RootDir | Component::Normal(_))) {
        return Err(usage("filesystem paths must not contain dot or parent components"));
    }
    if path.is_absolute() { Ok(path) } else {
        std::env::current_dir().map(|cwd| cwd.join(path))
            .map_err(|_| invalid("cannot resolve the working directory"))
    }
}

/// A folder the operator named in the environment. The loader of the other registries takes a
/// leading `.` or `..` as it stands, so these reads resolve them too, from the working directory.
pub(super) fn folder(raw: &str) -> Result<PathBuf, Problem> {
    let mut parts = Path::new(raw).components().peekable();
    let mut base: Option<PathBuf> = None;
    while let Some(part @ (Component::CurDir | Component::ParentDir)) = parts.peek().copied() {
        parts.next();
        let mut at = match base.take() {
            Some(at) => at,
            None => std::env::current_dir()
                .map_err(|_| invalid("cannot resolve the working directory"))?,
        };
        if part == Component::ParentDir {
            at.pop();
        }
        base = Some(at);
    }
    match base {
        None => absolute(raw),
        Some(at) => {
            let path = parts.fold(at, |path, part| path.join(part));
            absolute(path.to_str().ok_or_else(|| usage("a filesystem path must be UTF-8"))?)
        }
    }
}

pub(super) fn metadata(path: &Path, directory: bool) -> Result<fs::Metadata, Problem> {
    let mut prefix = PathBuf::new();
    let parts: Vec<_> = path.components().collect();
    let mut last = None;
    for (index, part) in parts.iter().enumerate() {
        if !matches!(part, Component::RootDir | Component::Normal(_)) {
            return Err(invalid("filesystem path is not canonical"));
        }
        prefix.push(part.as_os_str());
        let meta = fs::symlink_metadata(&prefix)
            .map_err(|_| invalid("a required directory or registry file is unavailable"))?;
        let want_directory = directory || index + 1 != parts.len();
        if meta.file_type().is_symlink()
            || (want_directory && !meta.is_dir())
            || (!want_directory && !meta.is_file())
        {
            return Err(invalid("filesystem paths must use regular files and real directories"));
        }
        last = Some(meta);
    }
    last.ok_or_else(|| invalid("filesystem path is empty"))
}

#[cfg(unix)]
fn same_file(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    left.dev() == right.dev() && left.ino() == right.ino()
}

#[cfg(not(unix))]
fn same_file(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    left.len() == right.len() && left.modified().ok() == right.modified().ok()
}

pub(super) fn read_registry(path: &Path) -> Result<String, Problem> {
    let before = metadata(path, false)?;
    if before.len() > MAX_REGISTRY_BYTES as u64 {
        return Err(invalid("registry exceeds its byte bound"));
    }
    let mut file = File::open(path).map_err(|_| invalid("cannot open a registry file"))?;
    let opened = file.metadata().map_err(|_| invalid("cannot inspect an open registry"))?;
    if !same_file(&before, &opened) {
        return Err(invalid("registry changed while opening"));
    }
    let mut bytes = Vec::new();
    (&mut file).take(MAX_REGISTRY_BYTES as u64 + 1).read_to_end(&mut bytes)
        .map_err(|_| invalid("cannot read a registry file"))?;
    let after = metadata(path, false)?;
    if bytes.len() > MAX_REGISTRY_BYTES || !same_file(&before, &after)
        || before.len() != after.len() || before.modified().ok() != after.modified().ok()
    {
        return Err(invalid("registry changed or exceeded its byte bound"));
    }
    String::from_utf8(bytes).map_err(|_| invalid("registry is not UTF-8"))
}

pub(super) fn authenticate(raw: &str, schema: &str) -> Result<(TomlDocument, Digest32), Problem> {
    if raw.len() > MAX_REGISTRY_BYTES { return Err(invalid("registry exceeds its byte bound")); }
    let doc = parse_toml(raw).map_err(|_| invalid("registry is malformed"))?;
    let meta = load_meta(&doc).map_err(|_| invalid("registry metadata is malformed"))?;
    if meta.schema != schema || meta.milestone != Some(Milestone::M0) {
        return Err(invalid("registry schema or milestone is not the M0 policy"));
    }
    let digest = canonical_digest(&doc);
    if meta.digest != Some(digest) {
        return Err(Problem { code: 235, detail: "registry digest does not match its contents" });
    }
    Ok((doc, digest))
}

struct Inputs {
    matrix: LaneSinkMatrix,
    policy: DistributionPolicy,
    /// Arm D's §32.9 fixtures, compiled into the program and never read from a registry.
    lineage: Vec<ArmDFixture>,
    matrix_digest: Digest32,
    targets_digest: Digest32,
}

impl Inputs {
    fn from_text(matrix: &str, targets: &str) -> Result<Self, Problem> {
        let (doc, matrix_digest) = authenticate(matrix, "fdcare.lane_sink_matrix/1")?;
        let matrix = load_lane_sink_matrix(&doc, Milestone::M0)
            .map_err(|_| invalid("firewall matrix has missing, duplicate or invalid cells or controls"))?;
        let catalog = fdcare_core::refusal::RefusalCatalog::embedded_m0();
        if matrix.cells().filter_map(|cell| cell.refusal).any(|code| {
            catalog.get_active(code).is_none_or(|entry| entry.exit.as_u8() != 7)
        }) {
            return Err(invalid("firewall expectations must name active safety refusals"));
        }
        let (doc, targets_digest) = authenticate(targets, "fdcare.distribution_targets/1")?;
        if doc.get("target").is_some_and(|value| value.as_array().is_none()) {
            return Err(invalid("distribution targets must be a table array"));
        }
        let targets = load_distribution_targets(&doc, Milestone::M0)
            .map_err(|_| invalid("distribution target policy is malformed"))?;
        let mut identities = BTreeSet::new();
        if targets.iter().any(|target| !identities.insert(&target.id)) {
            return Err(invalid("distribution target identities must be unique"));
        }
        Ok(Self { matrix, policy: DistributionPolicy::from_targets(&targets), lineage: arm_d_fixtures(),
            matrix_digest, targets_digest })
    }

    fn load(env: &CliEnv) -> Result<Self, Problem> {
        match env.get("FDCARE_REGISTRIES_DIR") {
            None => Self::from_text(MATRIX, TARGETS),
            Some(raw) => {
                let root = folder(raw)?;
                metadata(&root, true)?;
                Self::from_text(&read_registry(&root.join("lane_sink_matrix.toml"))?,
                    &read_registry(&root.join("distribution_targets.toml"))?)
            }
        }
    }

    fn digest(&self) -> Digest32 {
        let mut bytes = b"fdcare:firewall-inputs:v1\0".to_vec();
        bytes.extend_from_slice(self.matrix_digest.as_bytes());
        bytes.extend_from_slice(self.targets_digest.as_bytes());
        Digest32::blake3(&bytes)
    }
}

/// Summaries are machinery counters, not claims about a population. Preserve
/// exact decimal strings in the envelope rather than exposing untyped numbers.
fn counters(value: &JsonValue) -> JsonValue {
    match value {
        JsonValue::Int(n) => string(n),
        JsonValue::Array(items) => JsonValue::Array(items.iter().map(counters).collect()),
        JsonValue::Object(fields) => {
            let mut out = JsonObject::new();
            for (key, value) in fields.entries() { out.insert(key, counters(value)); }
            JsonValue::Object(out)
        }
        value => value.clone(),
    }
}

struct Run {
    selection: Selection,
    summaries: Vec<JsonValue>,
    diagnostic: String,
    checks: usize,
    all_passed: bool,
    escape_code: Option<u16>,
}

impl Run {
    fn new(selection: Selection) -> Self {
        Self { selection, summaries: Vec::new(), diagnostic: String::new(), checks: 0,
            all_passed: true, escape_code: None }
    }

    fn line(&mut self, value: JsonValue) {
        value.encode_json(&mut self.diagnostic);
        self.diagnostic.push('\n');
    }

    fn summary(&mut self, raw: &str, passed: bool) -> Result<(), Problem> {
        let value = parse_json_bounded(raw, 32 * 1024)
            .map_err(|_| invalid("core firewall summary could not be encoded"))?;
        self.all_passed &= passed;
        self.summaries.push(counters(&value));
        self.line(value);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn check(&mut self, arm: &str, id: impl ToString, expected: impl ToString,
        observed: impl ToString, expected_codes: Vec<u16>, observed_code: Option<u16>,
        outcome: &str, escape: bool)
    {
        self.checks += 1;
        if escape && self.escape_code.is_none() {
            self.escape_code = expected_codes.first().copied();
        }
        self.line(object([
            ("record", string("check")), ("arm", string(arm)), ("id", string(id)),
            ("expected", string(expected)), ("observed", string(observed)),
            ("expected_codes", JsonValue::Array(expected_codes.into_iter().map(|n| JsonValue::Int(i64::from(n))).collect())),
            ("observed_code", observed_code.map_or(JsonValue::Null, |n| JsonValue::Int(i64::from(n)))),
            ("outcome", string(outcome)),
        ]));
    }

    fn evaluate(inputs: &Inputs, selection: Selection) -> Result<Self, Problem> {
        let mut run = Self::new(selection);
        run.line(object([
            ("record", string("inputs")), ("schema", string("fdcare.firewall-diagnostic/1")),
            ("selection", string(selection.name())),
            ("matrix_digest", string(inputs.matrix_digest.to_hex())),
            ("distribution_digest", string(inputs.targets_digest.to_hex())),
        ]));
        if selection.includes(Selection::A) {
            let report = evaluate_arm_a(&inputs.matrix, &inputs.policy);
            for r in &report.records {
                run.check("A", r.key, r.expected.as_str(), r.observed.as_str(),
                    r.expected_code.into_iter().collect(), r.observed_code,
                    r.outcome.as_str(), r.outcome == ArmAOutcome::Escape);
            }
            run.summary(&report.summary.to_json_line(), report.summary.passed())?;
        }
        if selection.includes(Selection::B) {
            let report = evaluate_arm_b(&inputs.matrix, &inputs.policy);
            for r in &report.records {
                run.check("B", format!("{}:{}:{}:{}", r.class, r.flow.sink.as_str(),
                    r.flow.encoding.as_str(), r.flow.path.as_str()), r.expected.as_str(),
                    r.observed.as_str(), r.forbidding.iter().map(|(_, code)| *code).collect(),
                    r.observed_code, r.outcome.as_str(), r.outcome == ArmBOutcome::Escape);
            }
            run.summary(&report.summary.to_json_line(), report.summary.passed())?;
        }
        if selection.includes(Selection::C) {
            let report = evaluate_arm_c();
            for r in &report.mutants {
                run.check("C", format!("{}:{}", r.class, r.component.name()), "forbidden",
                    if r.observed_code.is_some() { "forbidden" } else { "allowed" },
                    vec![r.expected_code], r.observed_code, r.outcome.as_str(),
                    r.outcome == ArmCOutcome::Passed);
            }
            for control in &report.controls {
                run.line(object([
                    ("record", string("control")), ("arm", string("C")),
                    ("class", string(control.class)), ("passed", JsonValue::Bool(control.passed)),
                    ("observed_code", control.code.map_or(JsonValue::Null, |n| JsonValue::Int(i64::from(n)))),
                ]));
            }
            run.summary(&report.summary.to_json_line(), report.summary.passed())?;
        }
        if selection.includes(Selection::D) {
            let report = evaluate_arm_d_over(&inputs.lineage);
            for r in &report.records {
                let codes = match r.expected { ArmDExpected::Refuse(code) => vec![code], _ => Vec::new() };
                run.check("D", r.id, r.expected.describe(), r.observed.describe(), codes,
                    r.observed.refusal().map(|r| r.code_u16()), r.outcome.as_str(),
                    r.outcome == ArmDOutcome::Escape);
            }
            run.summary(&report.summary.to_json_line(), report.summary.passed())?;
        }
        if run.diagnostic.len() > MAX_DIAGNOSTIC_BYTES {
            return Err(invalid("firewall diagnostics exceed their byte bound"));
        }
        Ok(run)
    }

    fn problem(&self) -> Option<Problem> {
        if let Some(code) = self.escape_code {
            Some(Problem { code, detail: "a firewall mechanism allowed a prohibited flow; inspect the diagnostic comparisons" })
        } else if !self.all_passed {
            Some(Problem { code: 236, detail: "firewall kernel results diverged from the pinned policy or required controls" })
        } else { None }
    }

    fn payload(&self, inputs: &Inputs, written: bool) -> JsonValue {
        object([
            ("gate", string("GATE-DATA-01")), ("selection", string(self.selection.name())),
            ("selected_checks_passed", JsonValue::Bool(self.all_passed)),
            ("full_matrix_passed", JsonValue::Bool(self.selection == Selection::Full && self.all_passed)),
            ("ratified_gate_record", JsonValue::Bool(false)),
            ("checks", string(self.checks)), ("arms", JsonValue::Array(self.summaries.clone())),
            ("matrix_digest", string(inputs.matrix_digest.to_hex())),
            ("distribution_digest", string(inputs.targets_digest.to_hex())),
            ("diagnostic_digest", string(Digest32::blake3(self.diagnostic.as_bytes()).to_hex())),
            ("diagnostic_written", JsonValue::Bool(written)),
            ("source_payloads_included", JsonValue::Bool(false)),
        ])
    }
}

/// The report does not exist yet. Compare its already checked ancestors to
/// the input directory itself, including case aliases on macOS and an
/// operator-selected link that names the same directory.
fn under_input(path: &Path, root: &Path) -> bool {
    if path.starts_with(root) {
        return true;
    }
    #[cfg(unix)]
    if let Ok(input) = fs::metadata(root) {
        return path.ancestors().skip(1).any(|ancestor| {
            fs::symlink_metadata(ancestor).is_ok_and(|dir| same_file(&input, &dir))
        });
    }
    root.canonicalize().is_ok_and(|dir| path.starts_with(dir))
}

fn output_path(raw: &str, env: &CliEnv) -> Result<PathBuf, Problem> {
    let path = absolute(raw)?;
    let parent = path.parent().ok_or_else(|| usage("--out requires a file in an existing directory"))?;
    metadata(parent, true)?;
    for key in ["FDCARE_REGISTRIES_DIR", "FDCARE_STORE_ROOT", "FDCARE_INGEST_ROOT",
        "FDCARE_ATLAS_ROOT", "FDCARE_LAW_SNAPSHOT_ROOT"]
    {
        if let Some(root) = env.get(key)
            && under_input(&path, &folder(root)?)
        {
            return Err(usage("--out must be outside registry and retained-data directories"));
        }
    }
    let checkout = super::repository_root().map_err(invalid)?;
    for root in [checkout.join("registries"), checkout.join("data/law/tx")] {
        if under_input(&path, &root) {
            return Err(usage(
                "--out must be outside registry and retained-data directories",
            ));
        }
    }
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(path),
        _ => Err(usage("--out must name a new file; existing paths are never overwritten")),
    }
}

/// Publish in an operator-controlled directory whose ancestors remain stable.
/// The same-directory link is atomic and refuses an existing destination,
/// including a racing symlink. File identity checks detect replaced staging
/// names; this std-only path does not provide descriptor-relative isolation from
/// another process with write access to the parent directory.
fn publish(path: &Path, bytes: &[u8]) -> Result<(), Problem> {
    let parent = path.parent().ok_or_else(|| invalid("diagnostic parent is unavailable"))?;
    let before = metadata(parent, true)?;
    let mut staging = None;
    for _ in 0..32 {
        let temp = parent.join(format!(".fdcare-firewall-{}-{}.tmp", std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        match options.open(&temp) {
            Ok(file) => { staging = Some((temp, file)); break; }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(invalid("cannot create the diagnostic output")),
        }
    }
    let (temp, mut file) = staging.ok_or_else(|| invalid("diagnostic staging names are exhausted"))?;
    let result = (|| -> Result<(), Problem> {
        file.write_all(bytes).and_then(|()| file.sync_all())
            .map_err(|_| invalid("cannot write the complete diagnostic output"))?;
        let written = file.metadata().map_err(|_| invalid("cannot inspect the diagnostic staging file"))?;
        if !same_file(&before, &metadata(parent, true)?)
            || !same_file(&written, &metadata(&temp, false)?)
        {
            return Err(invalid("diagnostic output directory changed during publication"));
        }
        fs::hard_link(&temp, path).map_err(|_| invalid("cannot publish the diagnostic output without replacing a file"))?;
        if !same_file(&written, &metadata(path, false)?) {
            return Err(invalid("diagnostic destination changed during publication"));
        }
        Ok(())
    })();
    // Never remove a staging pathname that was replaced by another process.
    let owned = file.metadata().ok().is_some_and(|opened| {
        fs::symlink_metadata(&temp).is_ok_and(|current| {
            current.is_file() && !current.file_type().is_symlink() && same_file(&opened, &current)
        })
    });
    drop(file);
    if owned { let _ = fs::remove_file(temp); }
    result
}

fn refuse(problem: Problem, payload: Option<JsonValue>, row: &VerbRow, parsed: &ParsedArgs,
    env: &CliEnv, regs: &CliRegistries) -> CliResult
{
    let refusal = regs.catalog.raise(
        RefusalCode::new(problem.code).expect("firewall uses registered refusal codes"),
        RaiseContext::new(problem.detail, Locator::resource("firewall", "GATE-DATA-01"),
            RefusalBasis::EpistemicRule { rule: "GATE-DATA-01".to_owned() }),
    ).expect("firewall refusal codes are active");
    build_refusal_cli_result(&regs.catalog, &row.name, Some(&parsed.world_id),
        &env.as_of_timestamp(), &refusal,
        Some(fdcare_cmd("data verify-firewall", vec!["--matrix".into(), "full".into(), "--json".into()])),
        parsed.json_mode, payload.map(|value| ("firewall", value)))
}

pub(super) fn execute(row: &VerbRow, rest: &[String], parsed: &ParsedArgs,
    env: &CliEnv, regs: &CliRegistries) -> CliResult
{
    let prepare = || -> Result<(Inputs, Run, Option<PathBuf>), Problem> {
        if !rest.is_empty() { return Err(usage("data verify-firewall takes no positional arguments")); }
        for flag in ["--matrix", "--out"] {
            if parsed.passed_flags.iter().filter(|value| value.as_str() == flag).count() > 1 {
                return Err(usage("firewall value flags may only be supplied once"));
            }
        }
        let selection = Selection::parse(parsed.read_options.get("--matrix").map(String::as_str))?;
        let path = parsed.read_options.get("--out").map(|raw| output_path(raw, env)).transpose()?;
        let inputs = Inputs::load(env)?;
        let run = Run::evaluate(&inputs, selection)?;
        Ok((inputs, run, path))
    };
    let (inputs, run, path) = match prepare() {
        Ok(value) => value,
        Err(problem) => return refuse(problem, None, row, parsed, env, regs),
    };
    if let Some(path) = &path
        && let Err(problem) = publish(path, run.diagnostic.as_bytes())
    {
        return refuse(problem, Some(run.payload(&inputs, false)), row, parsed, env, regs);
    }
    let payload = run.payload(&inputs, path.is_some());
    if let Some(problem) = run.problem() {
        return refuse(problem, Some(payload), row, parsed, env, regs);
    }
    let as_of = env.as_of_timestamp();
    let mut builder = EnvelopeBuilder::new(&row.name, EnvelopeStatus::Ok, 0)
        .anchor(make_anchor("CELL-REG", &inputs.digest().to_hex(), &as_of))
        .data_extension("firewall", payload)
        .add_next_action(NextAction {
            command: fdcare_cmd("data verify-firewall", vec!["--matrix".into(), "full".into(), "--json".into()]),
            why: "evaluate all four firewall arms against the authenticated policy".into(),
            requires: "none".into(),
        })
        .seal(DeterminismClass::Exact);
    if let Some(world) = envelope_world(&parsed.world_id) { builder = builder.world(world); }
    let envelope: Envelope = match builder.build() {
        Ok(envelope) => envelope,
        Err(error) => return refuse_envelope_error(regs, &row.name, &parsed.world_id, &as_of,
            &error, parsed.json_mode),
    };
    CliResult {
        exit_code: 0,
        stdout: if parsed.json_mode { format!("{}\n", envelope.to_canonical_json()) } else {
            format!("data verify-firewall: {} selected checks passed; checks={}; full_matrix_passed={}\n",
                run.selection.name(), run.checks, run.selection == Selection::Full)
        },
        stderr: String::new(),
        trace_event: format_trace(&row.name, 0, None, None, &parsed.world_id, regs.catalog.refusals_digest()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdcare_core::registry::{TomlValue, DistributionTargetRow, RowStatus};

    fn restamp(raw: &str) -> String {
        let doc = parse_toml(raw).unwrap();
        let old = load_meta(&doc).unwrap().digest_raw.unwrap();
        raw.replacen(&format!("digest = \"{old}\""),
            &format!("digest = \"{}\"", canonical_digest(&doc).to_hex()), 1)
    }

    #[test]
    fn a_folder_may_start_at_the_working_directory_but_not_climb_later() {
        let here = std::env::current_dir().unwrap();
        let name = here.file_name().unwrap().to_str().unwrap();
        for raw in ["src", "./src", &format!("../{name}/src"), &format!("./../{name}/src")] {
            assert_eq!(folder(raw).ok(), Some(here.join("src")), "{raw}");
        }
        assert_eq!(folder(".").ok(), Some(here.clone()));
        assert_eq!(folder("..").ok(), here.parent().map(Path::to_path_buf));
        for raw in ["", "src/../src", "./src/..", "/tmp/../tmp", "./a\nb"] {
            assert_eq!(folder(raw).err().map(|problem| problem.code), Some(346), "{raw:?}");
        }
    }

    #[test]
    fn full_matrix_is_the_complete_union_of_real_arms() {
        let inputs = Inputs::from_text(MATRIX, TARGETS).unwrap();
        let full = Run::evaluate(&inputs, Selection::Full).unwrap();
        assert!(full.all_passed);
        assert_eq!(full.checks, 224 + 384 + 47 + 9);
        assert!(full.problem().is_none());
        let mut checks = 0;
        for (index, arm) in [Selection::A, Selection::B, Selection::C, Selection::D].into_iter().enumerate() {
            let single = Run::evaluate(&inputs, arm).unwrap();
            assert!(single.all_passed);
            assert_eq!(single.summaries, vec![full.summaries[index].clone()]);
            checks += single.checks;
            assert_eq!(single.payload(&inputs, false).as_object().unwrap()
                .get("full_matrix_passed").and_then(JsonValue::as_bool), Some(false));
        }
        assert_eq!(checks, full.checks);
        assert!(!full.diagnostic.contains("synthetic_payload"));
        assert!(!full.diagnostic.contains("coarse_total"));
    }

    #[test]
    fn forged_digest_and_incomplete_or_duplicate_matrix_are_rejected() {
        let corrupted = MATRIX.replacen("refusal = 260", "refusal = 259", 1);
        assert_eq!(Inputs::from_text(&corrupted, TARGETS).err().unwrap().code, 235);
        let last_cell = MATRIX.rfind("[[cell]]").unwrap();
        let after_last = MATRIX[last_cell..].find("[[positive_control]]")
            .map(|at| last_cell + at).unwrap_or(MATRIX.len());
        let missing = format!("{}{}", &MATRIX[..last_cell], &MATRIX[after_last..]);
        assert_eq!(Inputs::from_text(&restamp(&missing), TARGETS).err().unwrap().code, 526);
        let first = MATRIX.find("[[cell]]").unwrap();
        let next = first + MATRIX[first + 10..].find("[[cell]]").unwrap() + 10;
        let duplicate = format!("{MATRIX}\n{}", &MATRIX[first..next]);
        assert_eq!(Inputs::from_text(&restamp(&duplicate), TARGETS).err().unwrap().code, 526);
    }

    #[test]
    fn real_guards_detect_an_escape_and_a_false_denial_separately() {
        let mut inputs = Inputs::from_text(MATRIX, TARGETS).unwrap();
        inputs.policy = DistributionPolicy::from_targets(&[DistributionTargetRow {
            id: "test-target".into(), name: "test only".into(),
            status: RowStatus::Active, milestone: Milestone::M0,
        }]);
        let escape = Run::evaluate(&inputs, Selection::A).unwrap();
        assert_eq!(escape.problem().unwrap().code, 259);
        assert!(!escape.all_passed);
        assert!(!escape.diagnostic.contains("synthetic_payload"));
        assert!(!escape.diagnostic.contains("coarse_total"));

        let mut doc = parse_toml(MATRIX).unwrap();
        let Some(TomlValue::Array(controls)) = doc.root.get_mut("positive_control") else { panic!("controls"); };
        let control = controls.iter_mut().find_map(|value| {
            if let TomlValue::Table(table) = value
                && table.get("id").and_then(TomlValue::as_str) == Some("pc-L-SUP-mcp_payload-derived-read")
            { Some(table) } else { None }
        }).unwrap();
        let payload = control.get("synthetic_payload").and_then(TomlValue::as_str).unwrap()
            .replace("\"coarse_total\":24", "\"coarse_total\":4");
        control.insert("synthetic_payload".into(), TomlValue::Str(payload));
        inputs.matrix = load_lane_sink_matrix(&doc, Milestone::M0).unwrap();
        inputs.policy = DistributionPolicy::closed();
        let false_denial = Run::evaluate(&inputs, Selection::A).unwrap();
        assert_eq!(false_denial.problem().unwrap().code, 236);
        assert!(!false_denial.all_passed);
        assert!(!false_denial.diagnostic.contains("coarse_total"));
    }

    /// The OSM input of a subtracted core layer declared as if it were not ODbL. The node names
    /// digests and roles only, so the real guard computes NotDerived and passes it: arm D must
    /// report the escape, and neither the arm nor the full matrix may pass.
    #[test]
    fn a_weakened_lineage_is_reported_as_an_escape() {
        use fdcare_core::rights::lineage::{ArmDCase, InputLicence};
        let mut inputs = Inputs::from_text(MATRIX, TARGETS).unwrap();
        let clean = Run::evaluate(&inputs, Selection::D).unwrap();
        assert!(clean.all_passed && clean.problem().is_none());
        let fixture = inputs.lineage.iter_mut()
            .find(|f| f.id == "osm-subtracted-core-layer").unwrap();
        let ArmDCase::Lineage { inputs: lineage, .. } = &mut fixture.case else { panic!("lineage") };
        let mut weakened = 0;
        for input in lineage.iter_mut().filter(|i| i.licence == InputLicence::Odbl) {
            input.licence = InputLicence::NonOdbl;
            weakened += 1;
        }
        assert_eq!(weakened, 1);
        for selection in [Selection::D, Selection::Full] {
            let run = Run::evaluate(&inputs, selection).unwrap();
            assert_eq!(run.problem().unwrap().code, 266, "{}", selection.name());
            assert!(!run.all_passed);
            assert_eq!(run.checks, clean.checks + if selection == Selection::Full { 224 + 384 + 47 } else { 0 });
            assert_eq!(run.payload(&inputs, false).as_object().unwrap()
                .get("full_matrix_passed").and_then(JsonValue::as_bool), Some(false));
            assert!(run.diagnostic.contains("\"id\":\"osm-subtracted-core-layer\""));
            assert!(!run.diagnostic.contains("synthetic_payload"));
        }
    }

    #[test]
    fn matrix_selector_is_exact_and_required() {
        for bad in [None, Some(""), Some("all"), Some("full "), Some("ARM-A")] {
            assert_eq!(Selection::parse(bad).err().unwrap().code, 346);
        }
        assert_eq!(Selection::parse(Some("full")).unwrap(), Selection::Full);
    }

    #[test]
    fn checkout_inputs_remain_protected_with_explicit_directories() {
        let root = crate::repository_root().unwrap();
        let overrides = CliEnv::from_lookup(|key| match key {
            "FDCARE_REGISTRIES_DIR" | "FDCARE_LAW_SNAPSHOT_ROOT" => {
                Some(root.join("crates").into_os_string())
            }
            _ => None,
        });
        for relative in ["registries/editions", "data/law/tx/cas"] {
            let path = root.join(relative).join("firewall-report.jsonl");
            assert!(!path.exists());
            for env in [&CliEnv::default(), &overrides] {
                let error = output_path(path.to_str().unwrap(), env).unwrap_err();
                assert_eq!(error.code, 346);
            }
            assert!(!path.exists());
        }
    }

    #[cfg(unix)]
    #[test]
    fn reports_cannot_enter_an_aliased_input_but_can_use_its_sibling() {
        let root = crate::repository_root()
            .unwrap()
            .join("target/test-tmp/firewall-input")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT_FILE.fetch_add(1, Ordering::Relaxed)
            ));
        let retained = root.join("retained");
        let alias = root.join("selected");
        let sibling = root.join("retained-reports");
        fs::create_dir_all(retained.join("entries")).unwrap();
        fs::create_dir_all(&sibling).unwrap();
        std::os::unix::fs::symlink(&retained, &alias).unwrap();
        let env = CliEnv::from_lookup(|key| {
            (key == "FDCARE_LAW_SNAPSHOT_ROOT").then(|| alias.clone().into_os_string())
        });
        let inside = retained.join("entries/report.jsonl");
        assert_eq!(
            output_path(inside.to_str().unwrap(), &env)
                .unwrap_err()
                .code,
            346
        );
        assert!(!inside.exists());
        let outside = sibling.join("report.jsonl");
        assert_eq!(
            output_path(outside.to_str().unwrap(), &env).unwrap(),
            outside
        );
        assert!(!outside.exists());
    }

    /// A destination whose directory is missing or is a file publishes nothing and names no file.
    #[test]
    fn publication_needs_a_real_directory_and_otherwise_writes_nothing() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/firewall-parent")
            .join(format!("{}-{}", std::process::id(), NEXT_FILE.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let plain = root.join("plain-file");
        fs::write(&plain, b"not a directory").unwrap();
        for path in [root.join("absent/report.jsonl"), plain.join("report.jsonl")] {
            assert_eq!(output_path(path.to_str().unwrap(), &CliEnv::default()).unwrap_err().code,
                526, "{}", path.display());
            assert_eq!(publish(&path, b"diagnostic").unwrap_err().code, 526, "{}", path.display());
            assert!(!path.exists());
        }
        let names: Vec<_> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, ["plain-file"]);
        assert_eq!(fs::read(&plain).unwrap(), b"not a directory");
    }

    #[test]
    fn publication_failure_never_replaces_the_destination() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/firewall-publish")
            .join(format!("{}-{}", std::process::id(), NEXT_FILE.fetch_add(1, Ordering::Relaxed)));
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let path = root.join("racing-destination.jsonl");
        fs::write(&path, b"original destination").unwrap();
        let error = publish(&path, b"new diagnostic").unwrap_err();
        assert_eq!(error.code, 526);
        assert_eq!(fs::read(&path).unwrap(), b"original destination");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    }
}
