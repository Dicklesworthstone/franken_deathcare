//! Which active M0 verbs have been seen to answer, from what the compiled `fdcare` wrote about its
//! own dispatches (`e2e:m0-verb-behavior`, plan §28.11, BD-055).
//!
//! `check-parity` finds handler names in source text, and a refusal golden needs no handler at all.
//! Here the command scenarios run again with one binary, and [`reduce`] credits a verb only when
//!
//! - a dispatch of it left with an exit its registry row allows, without a refusal, and carried data;
//! - the harness step that ran it passed and compared values in its output; and
//! - for a verb that takes input, two different inputs gave two different answers in one scenario,
//!   where both read the same files. The world is no input: it selects those files.
//!
//! A verb without arguments has nothing to vary, so those are listed apart as `fixed_input`.
//!
//! A credited verb is one whose answer follows its input and was checked by its scenario. How much
//! of the answer the scenario compares is the scenario's business and is not measured here.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use fdcare_core::ids::Digest32;
use fdcare_core::registry::{Milestone, RowStatus, TomlValue, parse_toml, row_is_compiled};

use crate::e2e::run::TRACE_KEY;
use crate::e2e::{
    Expect, JsonValue, RunOptions, Script, Step, StepRecord, StepResult, find_script, parse_json,
    run_script,
};

type Output = (i32, String, String);

/// The scenarios that drive `fdcare` over known inputs.
const SCENARIOS: [&str; 18] = [
    "atlas-gaps",
    "atlas-skeleton",
    "demand-importer",
    "demand-source-selection",
    "doctor-law",
    "forecast-register",
    "m0-ask-list",
    "m0-firewall-cli",
    "m0-linked-reads",
    "m0-reads-core",
    "m0-reads-custody",
    "m0-reads-law",
    "orientation-m0",
    "public-reproduce",
    "scope-status",
    "skeleton-m0",
    "statcan-stale",
    "world-binding",
];

/// Fields every envelope or step report carries whatever a verb answered. A step whose comparisons
/// touch only these has not checked an answer, so its dispatches earn no credit.
const ENVELOPE_ROOTS: [&str; 24] = [
    "advisories",
    "anchor",
    "certificate",
    "deadlines",
    "effect_state",
    "epistemic",
    "exit",
    "flags",
    "holds",
    "mandate",
    "next_actions",
    "ok",
    "page",
    "provenance",
    "receipts",
    "refusal",
    "refusal_code",
    "refusal_fix",
    "status",
    "v",
    "verb",
    "warnings",
    "world",
    "x-fdcare-untrusted",
];

/// Whether one of a step's comparisons reaches what was answered, not only the envelope around it.
fn checks_an_answer(expect: &Expect) -> bool {
    expect.json_paths.iter().any(|(pointer, _)| {
        let root = pointer.as_str().split('/').nth(1).unwrap_or_default();
        !root.is_empty() && !ENVELOPE_ROOTS.contains(&root)
    })
}

/// Verbs whose permitted path starts from files that root has provisioned, which no agent may do.
/// Here they can only be seen to refuse. The permitted path is taken by `fdcare-cli`'s ignored test
/// `forecast_resolve_operator` on the operator's own host, so these stay open and are listed apart.
const OPERATOR_ONLY: [&str; 1] = ["forecast resolve"];

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// One admitted row of `registries/verbs.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveVerb {
    pub name: String,
    /// Exits with which this verb may answer: `0`, and `4` where degraded data is an answer.
    pub exits: Vec<i32>,
    /// The refusal codes the row declares, which robot-docs lists as the ones the verb may give.
    pub refusals: Vec<u16>,
    /// It has an argument or a flag other than `--json` and `--world`.
    pub takes_input: bool,
    /// The row's `default_timeout_s`.
    pub limit_s: u8,
    /// The row's `kind`. A `read` leaves the data as it found it, and a `prepare` asked again over
    /// the data it left answers the same and changes nothing.
    pub kind: String,
}

/// The rows compiled at M0. A name that occurs twice is an error, since it would be counted once.
pub fn active_verbs(raw: &str) -> Result<Vec<ActiveVerb>, String> {
    let doc = parse_toml(raw).map_err(err)?;
    let rows = doc
        .root
        .get("verb")
        .and_then(TomlValue::as_array)
        .ok_or("the verb registry has no rows")?;
    let mut out: Vec<ActiveVerb> = Vec::new();
    for row in rows {
        let text = |key: &str| {
            row.as_table()
                .and_then(|row| row.get(key))
                .and_then(TomlValue::as_str)
                .ok_or_else(|| format!("a verb row has no {key}"))
        };
        let list = |key: &str| {
            row.as_table()
                .and_then(|row| row.get(key))
                .and_then(TomlValue::as_array)
                .ok_or_else(|| format!("a verb row has no {key}"))
        };
        let name = text("name")?.to_owned();
        let status = RowStatus::parse(text("status")?).ok_or("a verb row has an unknown status")?;
        let milestone =
            Milestone::parse(text("milestone")?).ok_or("a verb row has an unknown milestone")?;
        if !row_is_compiled(status, milestone, Milestone::M0) {
            continue;
        }
        if out.iter().any(|verb| verb.name == name) {
            return Err(format!("`{name}` has two active rows"));
        }
        out.push(ActiveVerb {
            exits: list("exits")?
                .iter()
                .filter_map(TomlValue::as_u8)
                .map(i32::from)
                .collect(),
            refusals: list("refusals")?
                .iter()
                .map(|code| code.as_u16().ok_or("a verb row has a refusal that is not a code"))
                .collect::<Result<_, _>>()?,
            takes_input: !list("args")?.is_empty()
                || list("flags")?
                    .iter()
                    .filter_map(TomlValue::as_str)
                    .any(|flag| !matches!(flag, "--json" | "--world")),
            limit_s: row
                .as_table()
                .and_then(|row| row.get("default_timeout_s"))
                .and_then(TomlValue::as_u8)
                .ok_or("a verb row has no default_timeout_s")?,
            kind: text("kind")?.to_owned(),
            name,
        });
    }
    Ok(out)
}

/// One finished `fdcare` process, as it recorded itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatch {
    pub verb: String,
    pub exit: i32,
    pub refusal: Option<String>,
    pub help: bool,
    pub input: String,
    /// Digest of the envelope's `data`, when it had any.
    pub answer: Option<String>,
    /// The harness step that ran it passed and compared at least one value.
    pub checked: bool,
    /// The program that ran, as it named itself: see [`program`].
    pub program: String,
    /// `scenario/step`.
    pub step: String,
    /// Bytes on standard output, and microseconds from the start of the process to its answer.
    pub bytes: u64,
    pub micros: u64,
    /// The verbs its answer offered as next commands, then its refusal's fix.
    pub named: Vec<String>,
    /// Digests of `fdcare`'s data before and after it ran, where it could take them.
    pub state: [Option<String>; 2],
    /// The page it was asked for and answered, when its trace line says.
    pub page: Option<Page>,
}

/// What a paged read was asked and answered, from its trace line: the `--limit` asked, whether a
/// cursor came with it, the size of the page it answered and whether it offered another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Page {
    pub limit_asked: Option<u64>,
    pub cursor: bool,
    pub limit: Option<u64>,
    pub more: bool,
}

/// The paging controls a run has to include (pages of 1 to `MAX_PAGE_LIMIT` rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PageControl {
    /// A page of the largest size a read supports, answered.
    Largest,
    /// A page asked for with a cursor, answered.
    Continuation,
    /// A limit over the largest page, refused as a usage error with no page.
    OverBudget,
    /// A cursor carried where it does not belong (moved, another partition, another filter),
    /// refused as a usage error with no page.
    RefusedContinuation,
}

impl PageControl {
    pub const ALL: [Self; 4] = [
        Self::Largest,
        Self::Continuation,
        Self::OverBudget,
        Self::RefusedContinuation,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Largest => "largest_page",
            Self::Continuation => "continuation",
            Self::OverBudget => "over_budget",
            Self::RefusedContinuation => "refused_continuation",
        }
    }
}

/// Which paging control a dispatch was, if any. A help page is none, and so is a degraded answer.
#[must_use]
pub fn page_control(run: &Dispatch) -> Option<PageControl> {
    let page = run.page.filter(|_| !run.help)?;
    let largest = u64::from(fdcare_claim::envelope::MAX_PAGE_LIMIT);
    let usage = run.refusal.as_deref() == Some("FDCARE-REF-346") && page.limit.is_none();
    match (run.exit, page.limit) {
        (0, Some(limit)) if limit == largest => Some(PageControl::Largest),
        (0, Some(_)) if page.cursor => Some(PageControl::Continuation),
        _ if usage && page.limit_asked.is_some_and(|asked| asked > largest) => {
            Some(PageControl::OverBudget)
        }
        _ if usage && page.cursor => Some(PageControl::RefusedContinuation),
        _ => None,
    }
}

/// Each paging control with the dispatches that were it, in run order; a control no dispatch was
/// has an empty list.
#[must_use]
pub fn paging(seen: &[Dispatch]) -> BTreeMap<PageControl, Vec<&Dispatch>> {
    let mut out: BTreeMap<PageControl, Vec<&Dispatch>> = PageControl::ALL
        .into_iter()
        .map(|control| (control, Vec::new()))
        .collect();
    for run in seen {
        if let Some(control) = page_control(run) {
            out.entry(control).or_default().push(run);
        }
    }
    out
}

/// Pair each `cli_result` line with the `cli_dispatch` line of the same process. Lines of other
/// events are skipped; a result without a dispatch before it is an error.
pub fn dispatches(lines: &[String], checked: bool, step: &str) -> Result<Vec<Dispatch>, String> {
    let mut out = Vec::new();
    let mut open: Option<(String, Option<String>)> = None;
    for line in lines {
        let event = parse_json(line).map_err(|e| format!("{step}: trace line: {e}"))?;
        let field = |key: &str| event.as_object().and_then(|event| event.get(key));
        let text = |key: &str| field(key).and_then(JsonValue::as_str).map(str::to_owned);
        let number = |key: &str| {
            field(key)
                .and_then(JsonValue::as_i128)
                .and_then(|n| u64::try_from(n).ok())
                .ok_or_else(|| format!("{step}: a result has no {key}"))
        };
        match text("event").as_deref() {
            Some("cli_dispatch") => {
                let verb = text("verb").ok_or("a dispatch names no verb")?;
                open = Some((verb, text("code")));
            }
            Some("cli_result") => {
                let (verb, refusal) = open
                    .take()
                    .ok_or_else(|| format!("{step}: a result without a dispatch"))?;
                let exit = field("exit")
                    .and_then(JsonValue::as_i128)
                    .and_then(|exit| i32::try_from(exit).ok())
                    .ok_or("a result has no exit")?;
                out.push(Dispatch {
                    verb,
                    // Every refusal family leaves with its own exit, and none of them is 0. The
                    // code beside exit 0 is the one that `why` explained.
                    refusal: refusal.filter(|_| exit != 0),
                    exit,
                    help: field("help").and_then(JsonValue::as_bool).unwrap_or(true),
                    input: text("args_digest").ok_or("a result has no input digest")?,
                    answer: text("data_digest"),
                    checked,
                    program: text("program").ok_or("a result names no program")?,
                    step: step.to_owned(),
                    bytes: number("bytes")?,
                    micros: number("micros")?,
                    named: field("named")
                        .and_then(JsonValue::as_array)
                        .and_then(|named| {
                            named
                                .iter()
                                .map(|verb| verb.as_str().map(str::to_owned))
                                .collect::<Option<Vec<_>>>()
                        })
                        .ok_or_else(|| format!("{step}: a result has no list of named verbs"))?,
                    state: [text("state_before"), text("state_after")],
                    page: field("page").and_then(JsonValue::as_object).map(|page| {
                        let number = |key: &str| {
                            page.get(key)
                                .and_then(JsonValue::as_i128)
                                .and_then(|n| u64::try_from(n).ok())
                        };
                        let flag =
                            |key: &str| page.get(key).and_then(JsonValue::as_bool) == Some(true);
                        Page {
                            limit_asked: number("limit_asked"),
                            cursor: flag("cursor"),
                            limit: number("limit"),
                            more: flag("more"),
                        }
                    }),
                });
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Why a verb is or is not credited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    Proven,
    /// No process with this verb ran.
    Unseen,
    /// Only its help page was printed.
    HelpOnly,
    /// It refused every time.
    RefusalOnly,
    /// It answered, in no step that passed and compared values.
    Unchecked,
    /// It takes input, and no scenario has its answer to more than one.
    OneInput,
    /// It gave the same answer to different inputs.
    Constant,
}

impl Verdict {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proven => "proven",
            Self::Unseen => "unseen",
            Self::HelpOnly => "help-only",
            Self::RefusalOnly => "refusal-only",
            Self::Unchecked => "unchecked",
            Self::OneInput => "one-input",
            Self::Constant => "constant-answer",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerbResult {
    pub verb: String,
    pub verdict: Verdict,
    pub runs: usize,
    pub refusals: usize,
    /// Different inputs and different answers among its checked answers.
    pub inputs: usize,
    pub answers: usize,
    /// The step of its first checked answer.
    pub step: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    pub verbs: Vec<VerbResult>,
    /// Names that dispatches recorded and no active row has: refused spellings, for example.
    pub unmatched: BTreeSet<String>,
    /// `verb -> named` for each next command or fix an answer named that no active row has.
    pub dangling: BTreeSet<String>,
    /// `verb -> FDCARE-REF-…` for each refusal its registry row does not declare, and
    /// `verb -> exit N without a refusal` for an exit that is neither an answer nor a refusal.
    pub strays: BTreeSet<String>,
    /// Runs of `read` rows whose data was compared before and after.
    pub reads: usize,
    /// `verb in scenario/step` for each of them that changed it,
    pub writes: BTreeSet<String>,
    /// and for each run of a `read` row whose data `fdcare` could not digest.
    pub unmeasured: BTreeSet<String>,
    /// Answers of a `prepare` row to the input of an earlier answer, over the data that one left.
    pub retries: usize,
    /// `verb in scenario/step` for each that answered otherwise, exited otherwise or changed the data.
    pub retry_breaks: BTreeSet<String>,
}

impl Coverage {
    #[must_use]
    pub fn proven(&self) -> usize {
        self.verbs
            .iter()
            .filter(|verb| verb.verdict == Verdict::Proven)
            .count()
    }

    /// The verbs without credit: first those this run should have shown to answer, then those that
    /// refused as they must here and wait for the operator's host.
    #[must_use]
    pub fn open(&self) -> (Vec<&str>, Vec<&str>) {
        let (mut unproven, mut operator) = (Vec::new(), Vec::new());
        for result in &self.verbs {
            let name = result.verb.as_str();
            match result.verdict {
                Verdict::Proven => {}
                Verdict::RefusalOnly if OPERATOR_ONLY.contains(&name) => operator.push(name),
                _ => unproven.push(name),
            }
        }
        (unproven, operator)
    }
}

/// The active verb that a recorded name belongs to. `robot-docs` and `completions` record their
/// first argument with their name, so what follows a verb that takes input is left off.
fn row_name<'a>(active: &'a [ActiveVerb], recorded: &'a str) -> &'a str {
    let exact = active.iter().find(|verb| verb.name == recorded);
    exact
        .or_else(|| {
            active.iter().find(|verb| {
                verb.takes_input
                    && recorded
                        .strip_prefix(verb.name.as_str())
                        .is_some_and(|rest| rest.starts_with(' '))
            })
        })
        .map_or(recorded, |verb| verb.name.as_str())
}

fn scenario(step: &str) -> &str {
    step.split('/').next().unwrap_or_default()
}

/// One result for each active row, in registry order. Every dispatch must come from `program`.
pub fn reduce(active: &[ActiveVerb], seen: &[Dispatch], program: &str) -> Result<Coverage, String> {
    if let Some(other) = seen.iter().find(|run| run.program != program) {
        return Err(format!(
            "{} ran another fdcare than the one under test",
            other.step
        ));
    }
    let mut by_verb: BTreeMap<&str, Vec<&Dispatch>> = BTreeMap::new();
    for run in seen {
        by_verb
            .entry(row_name(active, &run.verb))
            .or_default()
            .push(run);
    }
    let mut names = BTreeSet::new();
    let mut verbs = Vec::with_capacity(active.len());
    let mut strays = BTreeSet::new();
    let mut data = DataChecks::default();
    for verb in active {
        if !names.insert(verb.name.as_str()) {
            return Err(format!("`{}` is listed twice", verb.name));
        }
        let runs = by_verb.remove(verb.name.as_str()).unwrap_or_default();
        data.add(verb, &runs);
        // An agent reads a verb's refusals from robot-docs, which lists the row's: any other is a surprise.
        for run in runs.iter().filter(|run| !run.help) {
            match &run.refusal {
                Some(code) => {
                    let declared = code
                        .strip_prefix("FDCARE-REF-")
                        .and_then(|n| n.parse::<u16>().ok())
                        .is_some_and(|n| verb.refusals.contains(&n));
                    if !declared {
                        strays.insert(format!("{} -> {code}", verb.name));
                    }
                }
                None if !verb.exits.contains(&run.exit) => {
                    strays.insert(format!("{} -> exit {} without a refusal", verb.name, run.exit));
                }
                None => {}
            }
        }
        let answered: Vec<_> = runs
            .iter()
            .filter(|run| !run.help && run.refusal.is_none() && verb.exits.contains(&run.exit))
            .filter_map(|run| run.answer.as_deref().map(|answer| (*run, answer)))
            .collect();
        let checked: Vec<_> = answered.iter().filter(|(run, _)| run.checked).collect();
        let inputs = checked
            .iter()
            .map(|(run, _)| run.input.as_str())
            .collect::<BTreeSet<_>>()
            .len();
        let answers = checked
            .iter()
            .map(|(_, answer)| *answer)
            .collect::<BTreeSet<_>>()
            .len();
        // Two scenarios read different files, so their answers differ whatever was asked.
        let mut each: BTreeMap<&str, [BTreeSet<&str>; 2]> = BTreeMap::new();
        for (run, answer) in &checked {
            let [inputs, answers] = each.entry(scenario(&run.step)).or_default();
            inputs.insert(run.input.as_str());
            answers.insert(answer);
        }
        let varied = each.values().filter(|[inputs, _]| inputs.len() > 1);
        let answers_varied = varied.clone().any(|[_, answers]| answers.len() > 1);
        let verdict = if runs.is_empty() {
            Verdict::Unseen
        } else if runs.iter().all(|run| run.help) {
            Verdict::HelpOnly
        } else if answered.is_empty() {
            Verdict::RefusalOnly
        } else if checked.is_empty() {
            Verdict::Unchecked
        } else if verb.takes_input && varied.count() == 0 {
            Verdict::OneInput
        } else if verb.takes_input && !answers_varied {
            Verdict::Constant
        } else {
            Verdict::Proven
        };
        verbs.push(VerbResult {
            verb: verb.name.clone(),
            verdict,
            runs: runs.len(),
            refusals: runs.iter().filter(|run| run.refusal.is_some()).count(),
            inputs,
            answers,
            step: checked.first().map(|(run, _)| run.step.clone()),
        });
    }
    // A command that is not active yet would only be refused again (a2664e5 found 119 of them).
    let dangling = seen
        .iter()
        .flat_map(|run| run.named.iter().map(move |named| (run, named)))
        .filter(|(_, named)| !names.contains(row_name(active, named)))
        .map(|(run, named)| format!("{} -> {named}", run.verb))
        .collect();
    Ok(Coverage {
        verbs,
        unmatched: by_verb.into_keys().map(str::to_owned).collect(),
        dangling,
        strays,
        reads: data.reads,
        writes: data.writes,
        unmeasured: data.unmeasured,
        retries: data.retries,
        retry_breaks: data.retry_breaks,
    })
}

/// What the data digests in a row's runs show, by its kind.
#[derive(Default)]
struct DataChecks {
    reads: usize,
    writes: BTreeSet<String>,
    unmeasured: BTreeSet<String>,
    retries: usize,
    retry_breaks: BTreeSet<String>,
}

impl DataChecks {
    fn add(&mut self, verb: &ActiveVerb, runs: &[&Dispatch]) {
        let at = |run: &Dispatch| format!("{} in {}", verb.name, run.step);
        match verb.kind.as_str() {
            // Help and refusals included: no answer of a read changes anything.
            "read" => {
                for &run in runs {
                    match &run.state {
                        [Some(before), Some(after)] => {
                            self.reads += 1;
                            if before != after {
                                self.writes.insert(at(run));
                            }
                        }
                        _ => {
                            self.unmeasured.insert(at(run));
                        }
                    }
                }
            }
            "prepare" => {
                let answered: Vec<&Dispatch> = runs
                    .iter()
                    .copied()
                    .filter(|run| !run.help && run.refusal.is_none())
                    .collect();
                for (index, run) in answered.iter().copied().enumerate() {
                    let [Some(before), Some(after)] = &run.state else {
                        continue;
                    };
                    // Another command may have changed the data in between; then it is no retry.
                    let earlier = answered[..index].iter().find(|prior| {
                        scenario(&prior.step) == scenario(&run.step)
                            && prior.input == run.input
                            && prior.state[1].as_ref() == Some(before)
                    });
                    if let Some(prior) = earlier {
                        self.retries += 1;
                        if prior.answer != run.answer || prior.exit != run.exit || before != after {
                            self.retry_breaks.insert(at(run));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// What `fdcare` writes as `program` in its trace: a digest, under the harness's key, of the path it
/// was started from. Reading so large a file in every process would take longer than most answers.
fn program(path: &Path) -> Result<String, String> {
    let path = fs::canonicalize(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let key = Digest32::blake3(TRACE_KEY.1.as_bytes());
    let text = path.to_string_lossy();
    Ok(Digest32::blake3_keyed(key.as_bytes(), text.as_bytes()).to_hex())
}

fn digest_file(path: &Path) -> Result<String, String> {
    fs::read(path)
        .map(|bytes| Digest32::blake3(&bytes).to_hex())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// What a run measured, as one digest: the verb registry's bytes, the documents whose commands it
/// checked, the `fdcare` it ran and the scenarios it ran in their order. The report prints it as
/// `inputs_digest`, and `e2e:m0-verb-behavior` records it in its log with the build of `xtask` that
/// printed it.
fn inputs_digest(verbs: &str, docs: &str, fdcare: &str, scenarios: &[&str]) -> String {
    Digest32::blake3(
        format!(
            "fdcare:verb-behavior-inputs:v2:{verbs}:{docs}:{fdcare}:{}",
            scenarios.join(",")
        )
        .as_bytes(),
    )
    .to_hex()
}

/// The documents whose quoted `fdcare` commands must use the verb registry's spelling.
const DOCS: [&str; 2] = ["README.md", "crates/fdcare-cli/CONTRACT.md"];

/// Every verb name in the registry, whatever its status or milestone.
fn registered_names(raw: &str) -> Result<BTreeSet<String>, String> {
    parse_toml(raw)
        .map_err(err)?
        .root
        .get("verb")
        .and_then(TomlValue::as_array)
        .ok_or("the verb registry has no rows")?
        .iter()
        .map(|row| {
            row.as_table()
                .and_then(|row| row.get("name"))
                .and_then(TomlValue::as_str)
                .map(str::to_owned)
                .ok_or_else(|| "a verb row has no name".to_owned())
        })
        .collect()
}

/// The `fdcare` commands quoted in Markdown `text`, in code spans and in fenced blocks (after an
/// optional `$ ` prompt), each with the line it starts on. A span may wrap onto the next line, but
/// not past a blank line.
fn quoted_commands(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut fenced = false;
    let mut span: Option<(usize, String)> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.is_empty() {
            fenced ^= trimmed.starts_with("```");
            span = None;
            continue;
        }
        if fenced {
            let command = trimmed.strip_prefix("$ ").unwrap_or(trimmed);
            if command.starts_with("fdcare ") {
                found.push((number, command.trim_end().to_owned()));
            }
            continue;
        }
        for (at, piece) in line.split('`').enumerate() {
            // Every backtick after the first piece opens or closes a span.
            if at > 0 {
                match span.take() {
                    Some((start, code)) if code.starts_with("fdcare ") => {
                        found.push((start, code.trim_end().to_owned()));
                    }
                    Some(_) => {}
                    None => span = Some((number, String::new())),
                }
            }
            if let Some((_, code)) = span.as_mut() {
                code.push_str(piece);
            }
        }
        if let Some((_, code)) = span.as_mut() {
            code.push(' ');
        }
    }
    found
}

/// How many commands `text` quotes, and those whose leading words neither start with a registered
/// verb name nor are the start of one (a family, as in "the `fdcare atlas` commands"), each as
/// ``file:line `command` ``. Arguments start at the first word that is not lowercase letters,
/// digits and hyphens.
fn unregistered(file: &str, text: &str, names: &BTreeSet<String>) -> (usize, Vec<String>) {
    let commands = quoted_commands(text);
    let wrong = commands
        .iter()
        .filter(|(_, command)| {
            let words: Vec<&str> = command
                .split_whitespace()
                .skip(1)
                .take_while(|word| {
                    word.starts_with(|c: char| c.is_ascii_lowercase())
                        && word
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                })
                .collect();
            let named = (1..=words.len()).any(|k| names.contains(&words[..k].join(" ")));
            let family = format!("{} ", words.join(" "));
            !(words.is_empty() || named || names.iter().any(|name| name.starts_with(&family)))
        })
        .map(|(line, command)| format!("{file}:{line} `{command}`"))
        .collect();
    (commands.len(), wrong)
}

fn texts<'a>(items: impl Iterator<Item = &'a str>) -> JsonValue {
    JsonValue::Array(items.map(JsonValue::str).collect())
}

fn count(n: usize) -> JsonValue {
    JsonValue::Int(i128::try_from(n).unwrap_or(i128::MAX))
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// How long a verb took over what its scenarios asked, and its largest answer. The first run of an
/// input in a scenario is kept apart from the later ones. These are a few runs of an unoptimized
/// build: enough to hold against the row's own limit, and no measure of throughput.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timing {
    pub verb: String,
    pub limit_s: u8,
    pub first: Vec<u64>,
    pub again: Vec<u64>,
    pub largest: u64,
}

impl Timing {
    #[must_use]
    pub fn over_limit(&self) -> bool {
        let limit = u64::from(self.limit_s) * 1_000_000;
        self.first.iter().chain(&self.again).any(|run| *run > limit)
    }
}

/// One entry for each active row that ran, in registry order. Help pages are left out.
#[must_use]
pub fn timings(active: &[ActiveVerb], seen: &[Dispatch]) -> Vec<Timing> {
    let mut out = Vec::new();
    for verb in active {
        let mut timing = Timing {
            verb: verb.name.clone(),
            limit_s: verb.limit_s,
            first: Vec::new(),
            again: Vec::new(),
            largest: 0,
        };
        let mut asked = BTreeSet::new();
        for run in seen
            .iter()
            .filter(|run| !run.help && row_name(active, &run.verb) == verb.name)
        {
            if asked.insert((scenario(&run.step), run.input.as_str())) {
                timing.first.push(run.micros);
            } else {
                timing.again.push(run.micros);
            }
            timing.largest = timing.largest.max(run.bytes);
        }
        if !timing.first.is_empty() {
            out.push(timing);
        }
    }
    out
}

/// How many dispatches were each paging control, and of which verbs.
fn paging_report(paged: &BTreeMap<PageControl, Vec<&Dispatch>>) -> JsonValue {
    JsonValue::Object(
        paged
            .iter()
            .map(|(control, runs)| {
                let verbs: BTreeSet<&str> = runs.iter().map(|run| run.verb.as_str()).collect();
                (
                    control.as_str().to_owned(),
                    object([
                        ("runs", count(runs.len())),
                        ("verbs", texts(verbs.into_iter())),
                    ]),
                )
            })
            .collect(),
    )
}

/// The machine the timings come from: its name as `uname -n` gives it and how many threads it can run.
fn machine() -> JsonValue {
    let name = std::process::Command::new("uname")
        .arg("-n")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|name| !name.is_empty());
    let threads = thread::available_parallelism().map_or(0, std::num::NonZero::get);
    object([
        ("name", name.map_or(JsonValue::Null, JsonValue::Str)),
        ("threads", count(threads)),
    ])
}

fn timing_report(
    timings: &[Timing],
    paged: &BTreeMap<PageControl, Vec<&Dispatch>>,
    machine: &JsonValue,
) -> JsonValue {
    let runs = |micros: &[u64]| {
        let slowest = micros.iter().max();
        object([
            ("runs", count(micros.len())),
            (
                "slowest_us",
                slowest.map_or(JsonValue::Null, |us| JsonValue::Int(i128::from(*us))),
            ),
        ])
    };
    let rows = timings.iter().map(|timing| {
        object([
            ("verb", JsonValue::str(&timing.verb)),
            ("limit_s", JsonValue::Int(i128::from(timing.limit_s))),
            ("first", runs(&timing.first)),
            ("again", runs(&timing.again)),
            ("largest_bytes", JsonValue::Int(i128::from(timing.largest))),
        ])
    });
    // The paging controls, timed and sized the same way: the largest page and a continuation
    // answered, and the over-budget limit and a refused continuation, which have to be refused fast.
    let controls = paged.iter().map(|(control, dispatched)| {
        let micros: Vec<u64> = dispatched.iter().map(|run| run.micros).collect();
        let largest = dispatched.iter().map(|run| run.bytes).max().unwrap_or(0);
        (
            control.as_str().to_owned(),
            object([
                ("measured", runs(&micros)),
                ("largest_bytes", JsonValue::Int(i128::from(largest))),
            ]),
        )
    });
    object([
        ("build", JsonValue::str("unoptimized")),
        ("machine", machine.clone()),
        (
            "over_limit",
            texts(
                timings
                    .iter()
                    .filter(|timing| timing.over_limit())
                    .map(|timing| timing.verb.as_str()),
            ),
        ),
        ("timing", JsonValue::Array(rows.collect())),
        ("paging", JsonValue::Object(controls.collect())),
    ])
}

/// What went wrong in a scenario, nothing when it passed, and what its steps dispatched.
/// What a scenario missed, what it dispatched, and the harness's reason with each failed step's
/// last words, for standard error.
type Scenario = Result<(Vec<String>, Vec<Dispatch>, Option<String>), String>;

/// The first comparison a failed step missed, short enough for one line.
fn miss(step: &StepRecord) -> String {
    let text = step.assertions.iter().find(|check| !check.ok).map_or_else(
        || "no comparison was recorded".to_owned(),
        |check| {
            format!(
                "expected {}, observed {}",
                check.expect.to_canonical_json(),
                check.observed.to_canonical_json()
            )
        },
    );
    text.chars().take(600).collect()
}

fn run_scenario(repo_root: &Path, name: &str, opts: &RunOptions) -> Scenario {
    let script = find_script(name).map_err(|e| e.fix)?;
    let outcome = run_script(repo_root, &script, opts).map_err(err)?;
    let mut seen = Vec::new();
    for ((step, record), trace) in script.steps.iter().zip(&outcome.steps).zip(&outcome.traces) {
        let checked = record.result == StepResult::Pass && checks_an_answer(&step.expect);
        let at = format!("{name}/{}", step.name);
        seen.extend(dispatches(trace, checked, &at)?);
    }
    let mut missed: Vec<_> = outcome
        .steps
        .iter()
        .filter(|step| step.result == StepResult::Fail)
        .map(|step| format!("{name}/{}: {}", step.step, miss(step)))
        .collect();
    let said = (outcome.effective_exit_code != 0)
        .then(|| outcome.failure_message.clone().unwrap_or_default());
    if outcome.effective_exit_code == 0 {
        missed.clear();
    } else if missed.is_empty() {
        missed.push(format!(
            "{name}: {}",
            outcome.failure_message.unwrap_or_default()
        ));
    }
    Ok((missed, seen, said))
}

/// Every scenario, four at a time, in the order of [`SCENARIOS`]. Each has its own sandbox.
fn run_scenarios(repo_root: &Path, opts: &RunOptions) -> Vec<Scenario> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let Some(name) = SCENARIOS.get(index) else {
                return done;
            };
            done.push((index, run_scenario(repo_root, name, opts)));
        }
    };
    let mut done: Vec<(usize, Scenario)> = thread::scope(|scope| {
        let workers = [(); 4].map(|()| scope.spawn(work));
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a scenario thread panicked"))
            .collect()
    });
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, scenario)| scenario).collect()
}

/// This run's own name for the program under test. The scenarios take most of an hour, and a build
/// or a clean-up beside them must not replace or remove what they are running.
fn held(fdcare: &Path, log_dir: &Path) -> Result<PathBuf, String> {
    let dir = log_dir.join(format!("program-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(err)?;
    let own = dir.join(fdcare.file_name().ok_or("the program has no name")?);
    if own.exists() {
        return Err(format!("{} already exists", own.display()));
    }
    fs::hard_link(fdcare, &own)
        .or_else(|_| fs::copy(fdcare, &own).map(drop))
        .map_err(|e| format!("{}: {e}", own.display()))?;
    Ok(own)
}

/// Run the scenarios with one `fdcare` and reduce what it recorded.
fn run(repo_root: &Path, log_dir: &Path, fdcare: &Path, timed: bool) -> Result<Output, String> {
    let raw = fs::read_to_string(repo_root.join("registries/verbs.toml")).map_err(err)?;
    let active = active_verbs(&raw)?;
    let names = registered_names(&raw)?;
    let (mut documented, mut misnamed, mut docs) = (0, Vec::new(), Vec::new());
    for file in DOCS {
        let text = fs::read_to_string(repo_root.join(file)).map_err(err)?;
        let (count, wrong) = unregistered(file, &text, &names);
        documented += count;
        misnamed.extend(wrong);
        docs.extend_from_slice(Digest32::blake3(text.as_bytes()).as_bytes());
    }
    let docs_digest = Digest32::blake3(&docs).to_hex();
    let build = digest_file(fdcare)?;
    let opts = RunOptions {
        log_dir: Some(log_dir.to_path_buf()),
        fdcare_bin: Some(fdcare.to_path_buf()),
        ..RunOptions::standard()
    };
    let mut seen = Vec::new();
    let mut failed = Vec::new();
    let mut failures = Vec::new();
    let mut said = String::new();
    for (name, outcome) in SCENARIOS.iter().zip(run_scenarios(repo_root, &opts)) {
        let (missed, dispatches, why) = outcome?;
        if !missed.is_empty() {
            failed.push(*name);
        }
        if let Some(why) = why {
            said.push_str(&format!("{why}\n"));
        }
        failures.extend(missed);
        seen.extend(dispatches);
    }
    if digest_file(fdcare)? != build {
        return Err("fdcare was rebuilt while its scenarios ran".into());
    }
    let coverage = reduce(&active, &seen, &program(fdcare)?)?;
    let (unproven, operator_open) = coverage.open();
    let paged = paging(&seen);
    let unpaged: Vec<&str> = paged
        .iter()
        .filter(|(_, runs)| runs.is_empty())
        .map(|(control, _)| control.as_str())
        .collect();
    let ok = failed.is_empty()
        && unproven.is_empty()
        && coverage.dangling.is_empty()
        && coverage.strays.is_empty()
        && coverage.writes.is_empty()
        && coverage.unmeasured.is_empty()
        && coverage.retry_breaks.is_empty()
        && misnamed.is_empty()
        && unpaged.is_empty();
    let rows = coverage.verbs.iter().map(|verb| {
        object([
            ("verb", JsonValue::str(&verb.verb)),
            ("verdict", JsonValue::str(verb.verdict.as_str())),
            ("runs", count(verb.runs)),
            ("refusals", count(verb.refusals)),
            ("inputs", count(verb.inputs)),
            ("answers", count(verb.answers)),
            (
                "step",
                verb.step.as_ref().map_or(JsonValue::Null, JsonValue::str),
            ),
        ])
    });
    let verbs_digest = Digest32::blake3(raw.as_bytes()).to_hex();
    let report = object([
        ("ok", JsonValue::Bool(ok)),
        ("provenance", JsonValue::str("Sim")),
        ("verbs_digest", JsonValue::str(&verbs_digest)),
        ("fdcare_blake3", JsonValue::str(&build)),
        (
            "inputs_digest",
            JsonValue::str(inputs_digest(
                &verbs_digest,
                &docs_digest,
                &build,
                &SCENARIOS,
            )),
        ),
        ("active", count(active.len())),
        ("proven", count(coverage.proven())),
        ("runs", count(seen.len())),
        ("failed_scenarios", texts(failed.iter().copied())),
        ("failures", texts(failures.iter().map(String::as_str))),
        ("unproven", texts(unproven.into_iter())),
        ("operator_open", texts(operator_open.into_iter())),
        (
            "fixed_input",
            texts(
                active
                    .iter()
                    .filter(|verb| !verb.takes_input)
                    .map(|verb| verb.name.as_str()),
            ),
        ),
        (
            "unmatched",
            texts(coverage.unmatched.iter().map(String::as_str)),
        ),
        (
            "dangling",
            texts(coverage.dangling.iter().map(String::as_str)),
        ),
        ("strays", texts(coverage.strays.iter().map(String::as_str))),
        ("read_runs", count(coverage.reads)),
        (
            "reads_that_wrote",
            texts(coverage.writes.iter().map(String::as_str)),
        ),
        (
            "reads_unmeasured",
            texts(coverage.unmeasured.iter().map(String::as_str)),
        ),
        ("prepare_retries", count(coverage.retries)),
        (
            "retries_that_differed",
            texts(coverage.retry_breaks.iter().map(String::as_str)),
        ),
        ("doc_commands", count(documented)),
        (
            "doc_commands_unregistered",
            texts(misnamed.iter().map(String::as_str)),
        ),
        ("paging", paging_report(&paged)),
        ("paging_missing", texts(unpaged.iter().copied())),
        ("verbs", JsonValue::Array(rows.collect())),
    ]);
    let mut stdout = format!("{}\n", report.to_canonical_json());
    let mut slow = false;
    if timed {
        let timings = timings(&active, &seen);
        slow = timings.iter().any(Timing::over_limit);
        let report = timing_report(&timings, &paged, &machine());
        stdout = format!("{stdout}{}\n", report.to_canonical_json());
    }
    // The binary differs between machines, and the replay runs the same one: its digest is in the report.
    Ok((
        i32::from(!ok || slow) * 8,
        stdout,
        format!("fdcare blake3 {build}\n{said}"),
    ))
}

/// CLI entry point for `xtask m0-verb-behavior`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let timed = match args {
        [] => false,
        [flag] if flag == "--timing" => true,
        _ => {
            return (
                2,
                String::new(),
                "Usage: xtask m0-verb-behavior [--timing]\n".to_owned(),
            );
        }
    };
    let log_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|dir| !dir.is_empty())
        .map_or_else(|| repo_root.join("target/test-logs"), PathBuf::from)
        .join("verb-behavior");
    crate::refusals::resolve_or_build_fdcare_bin(repo_root)
        .and_then(|fdcare| held(&fdcare, &log_dir))
        .and_then(|fdcare| run(repo_root, &log_dir, &fdcare, timed))
        .unwrap_or_else(|e| (5, String::new(), format!("m0-verb-behavior: {e}\n")))
}

/// `e2e:m0-verb-behavior`.
///
/// # Panics
/// Never: the JSON pointers are literals.
#[must_use]
pub fn e2e_script() -> Script {
    let expect = Expect::ok()
        .with_json_path("/unproven", JsonValue::Array(Vec::new()))
        .and_then(|expect| {
            expect.with_json_path("/operator_open", texts(OPERATOR_ONLY.into_iter()))
        })
        .and_then(|expect| expect.with_json_path("/failed_scenarios", JsonValue::Array(Vec::new())))
        .and_then(|expect| expect.with_json_path("/dangling", JsonValue::Array(Vec::new())))
        .and_then(|expect| expect.with_json_path("/strays", JsonValue::Array(Vec::new())))
        .and_then(|expect| {
            expect.with_json_path("/doc_commands_unregistered", JsonValue::Array(Vec::new()))
        })
        .and_then(|expect| expect.with_json_path("/paging_missing", JsonValue::Array(Vec::new())))
        .and_then(|expect| expect.with_json_path("/ok", JsonValue::Bool(true)))
        .expect("verb behavior expectation");
    Script {
        name: "m0-verb-behavior".to_owned(),
        description: "Every active M0 verb answers through the compiled fdcare: the command scenarios run with one binary, and each verb needs a checked, unrefused answer that changes with its input; a verb whose permitted path is the operator's must refuse and is listed as open; every next command or fix an answer names is an active verb; and every refusal is one its row declares".to_owned(),
        world_id: "sim-m0-verb-behavior-001".to_owned(),
        seed: 1105,
        // The log records the build of xtask that ran and the inputs it measured (`compiled_xtask_and_inputs`).
        steps: vec![
            Step::new(
                "every-active-verb-answers",
                vec!["xtask".into(), "m0-verb-behavior".into()],
                expect,
            )
            .with_provenance(),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = "p1";

    fn verb(name: &str, takes_input: bool) -> ActiveVerb {
        ActiveVerb {
            name: name.to_owned(),
            exits: vec![0, 4],
            refusals: vec![325, 346, 524],
            takes_input,
            limit_s: 5,
            kind: "read".to_owned(),
        }
    }

    fn answer(name: &str, input: &str, answer: &str) -> Dispatch {
        Dispatch {
            verb: name.to_owned(),
            exit: 0,
            refusal: None,
            help: false,
            input: input.to_owned(),
            answer: Some(answer.to_owned()),
            checked: true,
            program: PROGRAM.to_owned(),
            step: "s/one".to_owned(),
            bytes: 10,
            micros: 20,
            named: Vec::new(),
            state: [None, None],
            page: None,
        }
    }

    fn verdict(takes_input: bool, seen: &[Dispatch]) -> Verdict {
        reduce(&[verb("units show", takes_input)], seen, PROGRAM)
            .unwrap()
            .verbs[0]
            .verdict
    }

    #[test]
    fn only_a_comparison_beyond_the_envelope_checks_an_answer() {
        let expect = |pointers: &[&str]| {
            pointers
                .iter()
                .try_fold(Expect::ok(), |expect, pointer| {
                    expect.with_json_path(pointer, JsonValue::Bool(true))
                })
                .unwrap()
        };
        assert!(!checks_an_answer(&expect(&[])));
        assert!(!checks_an_answer(&expect(&[
            "/ok",
            "/provenance",
            "/status",
            "/exit",
            "/verb",
            "/next_actions/0/verb",
            "/refusal/code",
            "/epistemic/decision_grade",
            "/page/list/next_cursor",
        ])));
        assert!(checks_an_answer(&expect(&["/ok", "/data/firewall/checks"])));
        assert!(checks_an_answer(&expect(&["/ok", "/same_ids_in_order"])));
    }

    #[test]
    fn a_checked_answer_that_follows_its_input_is_counted_once() {
        let mut seen = vec![
            answer("units show", "a", "1"),
            answer("units show", "b", "2"),
        ];
        assert_eq!(verdict(true, &seen), Verdict::Proven);
        // Repeating both runs adds runs and no credit.
        seen.extend(seen.clone());
        let coverage = reduce(&[verb("units show", true)], &seen, PROGRAM).unwrap();
        assert_eq!(coverage.proven(), 1);
        let row = &coverage.verbs[0];
        assert_eq!((row.runs, row.inputs, row.answers), (4, 2, 2));
        assert_eq!(row.step.as_deref(), Some("s/one"));
        // A degraded answer is one where the row allows its exit.
        seen[0].exit = 4;
        assert_eq!(verdict(true, &seen), Verdict::Proven);
    }

    #[test]
    fn the_held_program_outlives_the_built_one() {
        let dir = std::env::temp_dir().join(format!("fdcare-held-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let built = dir.join("fdcare");
        fs::write(&built, "first build").unwrap();
        let own = held(&built, &dir).unwrap();
        // Cargo removes a program before it writes the next one.
        fs::remove_file(&built).unwrap();
        fs::write(&built, "second build").unwrap();
        assert_eq!(own.file_name(), built.file_name());
        assert_eq!(fs::read_to_string(&own).unwrap(), "first build");
        assert!(held(&built, &dir).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_is_not_an_answer_gives_no_credit() {
        let seen = [
            answer("units show", "a", "1"),
            answer("units show", "b", "2"),
        ];
        let changed = |change: fn(&mut Dispatch)| {
            let mut seen = seen.clone();
            seen.iter_mut().for_each(change);
            verdict(true, &seen)
        };
        assert_eq!(verdict(true, &[]), Verdict::Unseen);
        assert_eq!(changed(|run| run.help = true), Verdict::HelpOnly);
        assert_eq!(
            changed(|run| run.refusal = Some("FDCARE-REF-346".into())),
            Verdict::RefusalOnly
        );
        assert_eq!(changed(|run| run.exit = 8), Verdict::RefusalOnly);
        assert_eq!(changed(|run| run.answer = None), Verdict::RefusalOnly);
        // A step whose expectation failed, a wrong value for example, proves nothing.
        assert_eq!(changed(|run| run.checked = false), Verdict::Unchecked);
        assert_eq!(
            changed(|run| run.answer = Some("canned".into())),
            Verdict::Constant
        );
        assert_eq!(changed(|run| run.input = "a".into()), Verdict::OneInput);
        assert_eq!(verdict(false, &seen[..1]), Verdict::Proven);
        // One good answer beside refusals still leaves the changed input unproven.
        let mut half = seen.clone();
        half[1].refusal = Some("FDCARE-REF-237".into());
        assert_eq!(verdict(true, &half), Verdict::OneInput);
        // One input each in two scenarios: their files differ, so the answers would anyway.
        let mut apart = seen.to_vec();
        apart[1].step = "t/one".into();
        assert_eq!(verdict(true, &apart), Verdict::OneInput);
        // Nor does a scenario that got one answer to two inputs borrow the other's.
        apart.push(answer("units show", "c", "1"));
        assert_eq!(verdict(true, &apart), Verdict::Constant);
        apart.push(answer("units show", "d", "3"));
        assert_eq!(verdict(true, &apart), Verdict::Proven);
    }

    #[test]
    fn an_operator_verb_stays_open_and_has_to_refuse() {
        let active = [verb("forecast resolve", true), verb("units show", true)];
        let refused = |name: &str| Dispatch {
            exit: 7,
            refusal: Some("FDCARE-REF-318".to_owned()),
            answer: None,
            ..answer(name, "a", "")
        };
        let open = |seen: &[Dispatch]| {
            let coverage = reduce(&active, seen, PROGRAM).unwrap();
            let (unproven, operator) = coverage.open();
            let owned = |names: Vec<&str>| names.into_iter().map(str::to_owned).collect::<Vec<_>>();
            (coverage.proven(), owned(unproven), owned(operator))
        };
        let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        // A refusal opens nothing for an ordinary verb, and an operator verb has to be seen refusing.
        assert_eq!(
            open(&[refused("forecast resolve"), refused("units show")]),
            (0, names(&["units show"]), names(&["forecast resolve"]))
        );
        assert_eq!(
            open(&[]),
            (0, names(&["forecast resolve", "units show"]), vec![])
        );
        // Once it answers it is counted like any other, and the script's expectation has to change.
        let answered = ["1", "2"].map(|n| answer("forecast resolve", n, n));
        assert_eq!(open(&answered), (1, names(&["units show"]), vec![]));
    }

    #[test]
    fn another_program_or_a_repeated_row_stops_the_count() {
        let mut other = answer("units show", "a", "1");
        other.program = "p0".to_owned();
        assert!(reduce(&[verb("units show", true)], &[other], PROGRAM).is_err());
        let twice = [verb("units show", true), verb("units show", true)];
        assert!(reduce(&twice, &[], PROGRAM).is_err());
    }

    #[test]
    fn a_verb_without_a_row_and_a_row_without_a_run_are_both_named() {
        let seen = [answer("units shwo", "a", "1")];
        let coverage = reduce(&[verb("units show", true)], &seen, PROGRAM).unwrap();
        assert_eq!(coverage.verbs[0].verdict, Verdict::Unseen);
        assert_eq!(
            coverage.unmatched,
            BTreeSet::from(["units shwo".to_owned()])
        );
        assert_eq!(coverage.proven(), 0);
    }

    #[test]
    fn first_and_repeated_runs_are_timed_apart_and_held_to_the_row() {
        let run = |step: &str, input: &str, micros, bytes| Dispatch {
            step: step.to_owned(),
            bytes,
            micros,
            ..answer("units show", input, "1")
        };
        let mut seen = vec![
            run("s/one", "a", 900, 40),
            run("s/two", "a", 300, 40),
            run("s/three", "b", 800, 70),
            // Another scenario has its own store, so the same words are a new question there.
            run("t/one", "a", 700, 50),
        ];
        let rows = [verb("units show", true), verb("units list", true)];
        let timing = timings(&rows, &seen);
        assert_eq!(timing.len(), 1);
        assert_eq!(timing[0].first, [900, 800, 700]);
        assert_eq!(timing[0].again, [300]);
        assert_eq!(timing[0].largest, 70);
        assert!(!timing[0].over_limit());
        seen[1].micros = 5_000_001;
        assert!(timings(&rows, &seen)[0].over_limit());
        seen.iter_mut().for_each(|run| run.help = true);
        assert!(timings(&rows, &seen).is_empty());
    }

    #[test]
    fn a_topic_counts_for_the_verb_that_took_it() {
        let rows = [verb("units", true), verb("scope", false)];
        let seen = [
            answer("units guide", "a", "1"),
            answer("units list", "b", "2"),
            answer("unitsx", "c", "3"),
            answer("scope guide", "d", "4"),
        ];
        let coverage = reduce(&rows, &seen, PROGRAM).unwrap();
        assert_eq!(coverage.verbs[0].verdict, Verdict::Proven);
        assert_eq!(coverage.verbs[0].runs, 2);
        // `scope` takes no argument, so a longer name is another command.
        assert_eq!(coverage.verbs[1].verdict, Verdict::Unseen);
        assert_eq!(
            coverage.unmatched,
            BTreeSet::from(["unitsx".to_owned(), "scope guide".to_owned()])
        );
    }

    #[test]
    fn a_trace_pairs_each_result_with_its_own_dispatch() {
        let line = |raw: &str| raw.to_owned();
        let trace = [
            line(r#"{"event":"cli_dispatch","verb":"units show","exit":0,"code":null}"#),
            line(r#"{"event":"something_else","verb":"time show","code":"FDCARE-REF-346"}"#),
            line(
                r#"{"event":"cli_result","help":false,"program":"p1","args_digest":"a","exit":0,"data_digest":"1","bytes":10,"micros":20,"named":[]}"#,
            ),
            line(
                r#"{"event":"cli_dispatch","verb":"units show","exit":2,"code":"FDCARE-REF-346"}"#,
            ),
            line(
                r#"{"event":"cli_result","help":false,"program":"p1","args_digest":"b","exit":2,"data_digest":null,"bytes":7,"micros":8,"named":[]}"#,
            ),
        ];
        let seen = dispatches(&trace, true, "s/one").unwrap();
        assert_eq!(seen[0], answer("units show", "a", "1"));
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[1].refusal.as_deref(), Some("FDCARE-REF-346"));
        assert_eq!(seen[1].answer, None);
        // `why 346` answers with the code it was asked about.
        let why = [
            line(r#"{"event":"cli_dispatch","verb":"why","exit":0,"code":"FDCARE-REF-346"}"#),
            trace[2].clone(),
        ];
        let seen = dispatches(&why, true, "s/one").unwrap();
        assert_eq!(seen[0].refusal, None);
        assert!(dispatches(&trace[2..3], true, "s/one").is_err());
        assert!(dispatches(&["{".to_owned()], true, "s/one").is_err());
    }

    /// A next command or fix is held to the active rows, a topic after a verb that takes one included.
    #[test]
    fn a_named_command_that_is_not_active_is_reported() {
        let active = [verb("units show", true), verb("robot-docs", true), verb("world list", false)];
        let naming = |input: &str, named: &[&str]| Dispatch {
            named: named.iter().map(|verb| (*verb).to_owned()).collect(),
            ..answer("units show", input, input)
        };
        let dangling = |seen: &[Dispatch]| reduce(&active, seen, PROGRAM).unwrap().dangling;
        let live = [naming("a", &["world list", "robot-docs verbs"]), naming("b", &[])];
        assert!(dangling(&live).is_empty());
        let stale = [naming("a", &["world list", "demand vintages"]), naming("b", &["ledger anchor"])];
        assert_eq!(
            dangling(&stale),
            BTreeSet::from(["units show -> demand vintages".to_owned(), "units show -> ledger anchor".to_owned()])
        );
        // Naming a stale command takes nothing from the verb's own verdict, and the run still fails.
        assert_eq!(reduce(&active, &stale, PROGRAM).unwrap().proven(), 1);
        let trace = [
            r#"{"event":"cli_dispatch","verb":"units show","exit":0,"code":null}"#.to_owned(),
            r#"{"event":"cli_result","help":false,"program":"p1","args_digest":"a","exit":0,"data_digest":"1","bytes":1,"micros":1,"named":["world list"]}"#.to_owned(),
        ];
        assert_eq!(dispatches(&trace, true, "s/one").unwrap()[0].named, ["world list"]);
        // An fdcare that stopped saying what it names would let every stale command through.
        let silent = [trace[0].clone(), trace[1].replace(r#","named":["world list"]"#, "")];
        assert!(dispatches(&silent, true, "s/one").is_err());
        let odd = [trace[0].clone(), trace[1].replace(r#"["world list"]"#, "[1]")];
        assert!(dispatches(&odd, true, "s/one").is_err());
    }

    /// The trace's page facts name the four paging controls a run has to include, and nothing else.
    #[test]
    fn page_facts_name_the_four_paging_controls() {
        let paged = |exit: i32, refusal: Option<&str>, page: Page| Dispatch {
            exit,
            refusal: refusal.map(str::to_owned),
            page: Some(page),
            ..answer("data status", "a", "1")
        };
        let asked = |limit_asked, cursor, limit| Page {
            limit_asked,
            cursor,
            limit,
            more: false,
        };
        let usage = Some("FDCARE-REF-346");
        let cases = [
            (
                paged(0, None, asked(Some(1000), false, Some(1000))),
                Some(PageControl::Largest),
            ),
            // The largest page asked for with a cursor is still the largest page.
            (
                paged(0, None, asked(Some(1000), true, Some(1000))),
                Some(PageControl::Largest),
            ),
            (
                paged(0, None, asked(Some(2), true, Some(2))),
                Some(PageControl::Continuation),
            ),
            (paged(0, None, asked(None, false, Some(50))), None),
            (
                paged(2, usage, asked(Some(1001), false, None)),
                Some(PageControl::OverBudget),
            ),
            (paged(2, usage, asked(Some(0), false, None)), None),
            (
                paged(2, usage, asked(Some(2), true, None)),
                Some(PageControl::RefusedContinuation),
            ),
            // Another refusal of a continuation is not the cursor's.
            (
                paged(5, Some("FDCARE-REF-248"), asked(Some(2), true, None)),
                None,
            ),
            // A degraded answer of the largest size is no control, and neither is a help page or
            // a line without page facts.
            (paged(4, None, asked(Some(1000), false, Some(1000))), None),
            (
                Dispatch {
                    help: true,
                    ..paged(0, None, asked(Some(1000), false, Some(1000)))
                },
                None,
            ),
            (answer("data status", "a", "1"), None),
        ];
        for (run, want) in &cases {
            assert_eq!(page_control(run), *want, "{run:?}");
        }
        let seen: Vec<Dispatch> = cases.iter().map(|(run, _)| run.clone()).collect();
        assert_eq!(
            paging(&seen).values().map(Vec::len).collect::<Vec<_>>(),
            [2, 1, 1, 1]
        );
        // A run without an over-budget limit misses that control, and only that one.
        let without: Vec<Dispatch> = seen
            .into_iter()
            .filter(|run| page_control(run) != Some(PageControl::OverBudget))
            .collect();
        let missing = |seen: &[Dispatch]| -> Vec<&'static str> {
            paging(seen)
                .iter()
                .filter(|(_, runs)| runs.is_empty())
                .map(|(control, _)| control.as_str())
                .collect()
        };
        assert_eq!(missing(&without), ["over_budget"]);
        // The trace line carries the facts. A line without them has none, and a run of such lines
        // misses every control.
        let facts = r#","page":{"limit_asked":1000,"cursor":true,"limit":1000,"more":true}"#;
        let trace = [
            r#"{"event":"cli_dispatch","verb":"data status","exit":0,"code":null}"#.to_owned(),
            format!(
                r#"{{"event":"cli_result","help":false,"program":"p1","args_digest":"a","exit":0,"data_digest":"1","bytes":1,"micros":1,"named":[]{facts}}}"#
            ),
        ];
        let read = dispatches(&trace, true, "s/one").unwrap();
        let page = Page {
            limit_asked: Some(1000),
            cursor: true,
            limit: Some(1000),
            more: true,
        };
        assert_eq!(read[0].page, Some(page));
        let bare = [trace[0].clone(), trace[1].replace(facts, "")];
        let read = dispatches(&bare, true, "s/one").unwrap();
        assert_eq!(read[0].page, None);
        assert_eq!(missing(&read).len(), 4);
    }

    /// A refusal is held to the codes its row declares, the list robot-docs gives an agent, and an
    /// exit that is neither one of the row's answers nor a refusal is reported too.
    #[test]
    fn a_refusal_its_row_does_not_declare_is_reported() {
        let active = [verb("units show", true)];
        let refusing = |input: &str, exit: i32, code: Option<&str>| Dispatch {
            exit,
            refusal: code.map(str::to_owned),
            answer: None,
            ..answer("units show", input, input)
        };
        let strays = |seen: &[Dispatch]| reduce(&active, seen, PROGRAM).unwrap().strays;
        let degraded = Dispatch { exit: 4, ..answer("units show", "e", "3") };
        let help = Dispatch { help: true, exit: 1, ..answer("units show", "f", "4") };
        let declared = [
            answer("units show", "a", "1"),
            answer("units show", "b", "2"),
            refusing("c", 2, Some("FDCARE-REF-346")),
            refusing("d", 7, Some("FDCARE-REF-325")),
            degraded,
            help,
        ];
        assert!(strays(&declared).is_empty());
        let off = [
            answer("units show", "a", "1"),
            answer("units show", "b", "2"),
            refusing("c", 5, Some("FDCARE-REF-310")),
            refusing("d", 5, Some("FDCARE-REF-310")),
            refusing("e", 1, None),
            refusing("f", 2, Some("REF-346")),
        ];
        assert_eq!(
            strays(&off),
            BTreeSet::from([
                "units show -> FDCARE-REF-310".to_owned(),
                "units show -> REF-346".to_owned(),
                "units show -> exit 1 without a refusal".to_owned(),
            ])
        );
        // A stray takes nothing from the verb's own verdict, and the run still fails on it.
        assert_eq!(reduce(&active, &off, PROGRAM).unwrap().proven(), 1);
        // The code comes from the dispatch line, beside an exit other than 0.
        let trace = [
            r#"{"event":"cli_dispatch","verb":"units show","exit":5,"code":"FDCARE-REF-310"}"#.to_owned(),
            r#"{"event":"cli_result","help":false,"program":"p1","args_digest":"a","exit":5,"data_digest":null,"bytes":1,"micros":1,"named":[]}"#.to_owned(),
        ];
        let seen = dispatches(&trace, true, "s/one").unwrap();
        assert_eq!(strays(&seen), BTreeSet::from(["units show -> FDCARE-REF-310".to_owned()]));
    }

    /// A read is held to leave the data as it found it, help and refusals included, and a read whose
    /// data `fdcare` could not digest is not taken to have left it. Other kinds may change it.
    #[test]
    fn a_read_that_changed_the_data_or_could_not_digest_it_is_reported() {
        let execute = ActiveVerb {
            kind: "execute".to_owned(),
            ..verb("demand vintage import", true)
        };
        let active = [verb("units show", true), execute];
        let with = |name: &str, step: &str, before: Option<&str>, after: Option<&str>| Dispatch {
            step: step.to_owned(),
            state: [before.map(str::to_owned), after.map(str::to_owned)],
            ..answer(name, step, step)
        };
        let still = with("units show", "s/one", Some("d1"), Some("d1"));
        let refused = Dispatch {
            exit: 2,
            refusal: Some("FDCARE-REF-346".to_owned()),
            answer: None,
            ..with("units show", "s/two", Some("d1"), Some("d1"))
        };
        let imported = with("demand vintage import", "s/three", Some("d1"), Some("d2"));
        let clean = [still, refused, imported];
        let coverage = reduce(&active, &clean, PROGRAM).unwrap();
        assert_eq!(coverage.reads, 2);
        assert!(coverage.writes.is_empty() && coverage.unmeasured.is_empty());
        let wrote = Dispatch {
            help: true,
            ..with("units show", "s/four", Some("d2"), Some("d3"))
        };
        let blind = with("units show", "s/five", Some("d3"), None);
        let mut seen = clean.to_vec();
        seen.extend([wrote, blind]);
        let coverage = reduce(&active, &seen, PROGRAM).unwrap();
        assert_eq!(coverage.reads, 3);
        let one = |at: &str| BTreeSet::from([format!("units show in {at}")]);
        assert_eq!(coverage.writes, one("s/four"));
        assert_eq!(coverage.unmeasured, one("s/five"));
    }

    /// A prepare asked again with the same input over the data it left answers the same and changes
    /// nothing. When something else changed the data in between, it is not a retry.
    #[test]
    fn a_prepare_asked_again_over_its_own_data_answers_the_same_and_changes_nothing() {
        let active = [ActiveVerb {
            kind: "prepare".to_owned(),
            ..verb("forecast register", true)
        }];
        let ask = |step: &str, input: &str, answered: &str, before: &str, after: &str| Dispatch {
            step: step.to_owned(),
            state: [Some(before.to_owned()), Some(after.to_owned())],
            ..answer("forecast register", input, answered)
        };
        let check = |seen: &[Dispatch]| {
            let coverage = reduce(&active, seen, PROGRAM).unwrap();
            let breaks: Vec<String> = coverage.retry_breaks.into_iter().collect();
            (coverage.retries, breaks)
        };
        let first = ask("s/first", "a", "r1", "d0", "d1");
        let after = |then: Dispatch| check(&[first.clone(), then]);
        let broken = || (1, vec!["forecast register in s/again".to_owned()]);
        assert_eq!(after(ask("s/again", "a", "r1", "d1", "d1")), (1, vec![]));
        assert_eq!(after(ask("s/again", "a", "r1", "d1", "d2")), broken());
        assert_eq!(after(ask("s/again", "a", "r2", "d1", "d1")), broken());
        let degraded = Dispatch {
            exit: 4,
            ..ask("s/again", "a", "r1", "d1", "d1")
        };
        assert_eq!(after(degraded), broken());
        // Another input, other data, another scenario: no retry.
        assert_eq!(after(ask("s/again", "b", "r2", "d1", "d2")), (0, vec![]));
        assert_eq!(after(ask("s/again", "a", "r2", "d5", "d6")), (0, vec![]));
        assert_eq!(after(ask("t/again", "a", "r2", "d1", "d2")), (0, vec![]));
        // A refusal is not an answer that a retry repeats.
        let refused = Dispatch {
            exit: 2,
            refusal: Some("FDCARE-REF-346".to_owned()),
            answer: None,
            ..first.clone()
        };
        let again = ask("s/again", "a", "r1", "d1", "d1");
        assert_eq!(check(&[refused, again]), (0, vec![]));
        // Two retries of one answer are each held to it.
        let again = ask("s/again", "a", "r1", "d1", "d1");
        assert_eq!(check(&[first, again.clone(), again]), (2, vec![]));
    }

    #[test]
    fn a_trace_carries_the_data_before_and_after_where_fdcare_took_it() {
        let dispatch =
            r#"{"event":"cli_dispatch","verb":"world list","exit":0,"code":null}"#.to_owned();
        let parse = |state: &str| {
            let result = format!(
                r#"{{"event":"cli_result","help":false,"program":"p1","args_digest":"a","exit":0,"data_digest":"1","bytes":1,"micros":1,{state}"named":[]}}"#
            );
            dispatches(&[dispatch.clone(), result], true, "s/one").unwrap()[0]
                .state
                .clone()
        };
        let digest = |text: &str| Some(text.to_owned());
        let both = r#""state_before":"d1","state_after":"d2","#;
        assert_eq!(parse(both), [digest("d1"), digest("d2")]);
        let half = r#""state_before":"d1","state_after":null,"#;
        assert_eq!(parse(half), [digest("d1"), None]);
        assert_eq!(parse(""), [None, None]);
    }

    /// The denominator is the registry's own; `check-scope` compares it with the scope tables.
    #[test]
    fn the_registry_gives_every_active_row_once() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../registries/verbs.toml");
        let raw = fs::read_to_string(path).unwrap();
        let active = active_verbs(&raw).unwrap();
        let names: BTreeSet<_> = active.iter().map(|verb| verb.name.as_str()).collect();
        assert_eq!(names.len(), active.len());
        assert!(active.iter().all(|verb| verb.exits.contains(&0)));
        // Every row declares the refusals any verb can meet: Real closed, a usage error, a refused binary.
        assert!(active.iter().all(|verb| [325, 346, 524].iter().all(|code| verb.refusals.contains(code))));
        let of = |name: &str| active.iter().find(|verb| verb.name == name).unwrap();
        assert!(of("units show").takes_input);
        assert!(!of("scope status").takes_input);
        assert_eq!(of("world list").kind, "read");
        assert_eq!(of("forecast register").kind, "prepare");
        assert!(OPERATOR_ONLY.iter().all(|name| names.contains(name)));
        let row = raw.split("[[verb]]").nth(1).unwrap();
        assert!(active_verbs(&format!("{raw}\n[[verb]]{row}")).is_err());
        // A refusal that is not a code is an error, not a row that declares nothing.
        let odd = raw.replacen("refusals = [", "refusals = [\"346\", ", 1);
        assert_ne!(odd, raw);
        assert!(active_verbs(&odd).is_err());
    }

    #[test]
    fn every_scenario_is_registered() {
        for name in SCENARIOS {
            assert!(find_script(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn the_inputs_digest_follows_the_registry_the_program_and_the_scenarios() {
        let (verbs, docs, fdcare) = ("a".repeat(64), "d".repeat(64), "b".repeat(64));
        let base = inputs_digest(&verbs, &docs, &fdcare, &SCENARIOS);
        assert!(base.len() == 64 && base.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(base, inputs_digest(&verbs, &docs, &fdcare, &SCENARIOS));
        let other = "c".repeat(64);
        assert_ne!(base, inputs_digest(&other, &docs, &fdcare, &SCENARIOS));
        assert_ne!(base, inputs_digest(&verbs, &other, &fdcare, &SCENARIOS));
        assert_ne!(base, inputs_digest(&verbs, &docs, &other, &SCENARIOS));
        // One scenario fewer, or the same ones in another order, is another run.
        assert_ne!(base, inputs_digest(&verbs, &docs, &fdcare, &SCENARIOS[1..]));
        let mut turned = SCENARIOS;
        turned.swap(0, 1);
        assert_ne!(base, inputs_digest(&verbs, &docs, &fdcare, &turned));
    }

    #[test]
    fn quoted_commands_come_from_spans_wrapped_spans_and_fenced_blocks() {
        let text = "Run `fdcare world list --json`, then `ls` and\n\
                    `fdcare demand\nvintage list --json`.\n\
                    An open ` backtick\n\nstops at a blank line, and `fdcare world open sim:W` counts.\n\
                    ```sh\n$ fdcare forecast lanes --json\nfdcare doctor\necho `fdcare x`\n```\n";
        assert_eq!(
            quoted_commands(text),
            [
                (1, "fdcare world list --json".to_owned()),
                (2, "fdcare demand vintage list --json".to_owned()),
                (6, "fdcare world open sim:W".to_owned()),
                (8, "fdcare forecast lanes --json".to_owned()),
                (9, "fdcare doctor".to_owned()),
            ]
        );
    }

    #[test]
    fn a_command_the_registry_does_not_spell_is_reported_with_its_line() {
        let names: BTreeSet<String> = ["demand vintage list", "world open", "data rights show"]
            .map(str::to_owned)
            .into();
        let text = "`fdcare demand vintage list --json` and `fdcare world open sim:W-1`;\n\
                    the `fdcare demand` commands; `fdcare --help`;\n\
                    `fdcare data rights show 0123abcd`.\n\
                    `fdcare demand vintages --json` is the old spelling.\n\
                    ```\n$ fdcare wrld open sim:W\n```\n";
        let (count, wrong) = unregistered("README.md", text, &names);
        assert_eq!(count, 7);
        assert_eq!(
            wrong,
            [
                "README.md:4 `fdcare demand vintages --json`",
                "README.md:6 `fdcare wrld open sim:W`",
            ]
        );
    }

    /// The documents as committed pass, and a copy with the misspelling they once had does not.
    #[test]
    fn the_documents_use_the_registry_spelling_and_a_planted_misspelling_fails() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let raw = fs::read_to_string(root.join("registries/verbs.toml")).unwrap();
        let names = registered_names(&raw).unwrap();
        assert!(names.contains("demand vintage list"));
        let mut planted_in = 0;
        for file in DOCS {
            let text = fs::read_to_string(root.join(file)).unwrap();
            let (count, wrong) = unregistered(file, &text, &names);
            assert!(count > 0, "{file}");
            assert_eq!(wrong, Vec::<String>::new(), "{file}");
            let planted = text.replacen("fdcare demand vintage list", "fdcare demand vintages", 1);
            if planted != text {
                let line = text[..text.find("fdcare demand vintage list").unwrap()]
                    .matches('\n')
                    .count()
                    + 1;
                let (_, wrong) = unregistered(file, &planted, &names);
                assert_eq!(wrong.len(), 1, "{file}: {wrong:?}");
                assert!(wrong[0].starts_with(&format!("{file}:{line} `fdcare demand vintages")));
                planted_in += 1;
            }
        }
        assert!(planted_in > 0, "no document quotes the vintage list");
    }

    #[test]
    fn the_e2e_step_records_its_build_and_inputs() {
        let script = e2e_script();
        assert_eq!(script.steps.len(), 1);
        assert!(script.steps[0].provenance);
    }
}
