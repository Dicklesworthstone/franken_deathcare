//! M0 evidence bundle and claim map (FMT-EVIDBUNDLE-1; plan §29.12, §39.1, §39.2; BD-227).
//!
//! The M0 exit record (BD-064) cites one evidence bundle so the exit is checkable offline. At M0 the bundle is
//! assembled by a script over the gate records (§39.1): `xtask evidence-m0 --write` writes [`BUNDLE_PATH`] from
//! the files in the tree, and `xtask evidence-m0` verifies the filed bundle with no network access. From M1,
//! `xtask evidence bundle` (BD-250) archives exact script outputs as well.
//!
//! The bundle lists, each with its BLAKE3 digest:
//! - every M0 record in `gate_records/` (gate, audit and e2e records), except the bundle's own audit record
//!   [`AUDIT_ID`], which cites the bundle's digest;
//! - [`PLAN_PART`], which carries §39.2's gate table and exit criteria (the claim map's denominator);
//! - the registries the claim map reads and every GATE-DOCSCHEMA-01 region source (the executable schemas the
//!   plan's tables are generated from);
//! - every file of the week-1 source snapshot (`data/snapshots/week1`);
//! - the environment files (toolchain and lockfiles), folded into one `[meta].environment` digest.
//!
//! One `[[script]]` per record that names a command: the exact command bytes, their digest, the record and its
//! log path. Logs live in `target/` and are not archived at M0.
//!
//! The claim map ties each of §39.2's six exit criteria to the records and registry facts that satisfy it
//! ([`CLAIM_RULES`]). A criterion whose requirements all hold is a `[[claim]]` carrying its §32.4
//! [`VerificationStatus`], the minimum over its evidence (a filed record of a passing test command is
//! `ContractTested`; a registry arithmetic check is `SourceInspected`), and the digests of that evidence. Any
//! other criterion is an `[[open]]` entry naming each missing record or fact, so the bundle never claims an exit
//! criterion it cannot evidence. Status is evidence, never a count of reviewers who agreed.
//!
//! Partial records preserve their open clauses. §10.8 admits one explicit tape decision over its named
//! inputs. Rehashing the bundle cannot upgrade old CLI observations to the current command surface.
//!
//! Verification fails on: a malformed bundle or a `[meta].digest` mismatch; a listed file missing or with a
//! different digest; an M0 record or snapshot file the bundle does not list; a claim without evidence or citing
//! a digest the bundle does not list; criterion wording that fails the no-claim lexicon (490); and a bundle that
//! differs from the one the tree rebuilds (stale, or a hand-edited claim map).
//!
//! This module is FMT-EVIDBUNDLE-1's registered decoder (`xtask::evidence`). The plan's `fdcare verify <bundle>`
//! (BD-058) re-checks a bundle's digests offline from the CLI, which cannot link xtask; `e2e:m0-reads-core` runs it
//! on a bundle this module built.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_claim::noclaim::NoClaimLexicon;
use fdcare_core::ids::Digest32;
use fdcare_core::registry::{Milestone, TomlDocument, TomlValue, canonical_digest, parse_toml};
use fdcare_core::rights::VerificationStatus;

/// Repo-relative path of the filed M0 bundle (FMT-EVIDBUNDLE-1's live file).
pub const BUNDLE_PATH: &str = "evidence/M0.toml";
/// JSONL decision log written by every check.
pub const LOG_PATH: &str = "target/test-logs/evidence-bundle-m0.jsonl";
/// FMT-EVIDBUNDLE-1's golden fixture.
pub const GOLDEN_PATH: &str = "goldens/formats/FMT-EVIDBUNDLE-1.golden.toml";
/// The bundle's audit record (`audit:evidence-bundle-m0`). It cites the bundle, so the bundle omits it.
pub const AUDIT_ID: &str = "AUDIT-EVIDENCE-BUNDLE-M0";
/// `[meta].schema` of FMT-EVIDBUNDLE-1.
pub const SCHEMA: &str = "fdcare.evidence_bundle/1";
/// `[meta].format` of FMT-EVIDBUNDLE-1.
pub const FORMAT: &str = "FMT-EVIDBUNDLE-1";
const SCHEMA_N_MINUS_1: &str = "fdcare.evidence_bundle/0";
const FORMAT_N_MINUS_1: &str = "FMT-EVIDBUNDLE-0";
/// Plan part carrying §39.2 (the M0 gate table and exit criteria).
pub const PLAN_PART: &str = "planning/plan_parts/P7_lead.md";
const RECORDS_DIR: &str = "gate_records";
const SNAPSHOT_DIR: &str = "data/snapshots/week1";
const LEXICON_PATH: &str = "registries/no_claim_words.toml";
/// Registries the claim map reads (plus every GATE-DOCSCHEMA-01 region source).
const SCHEMA_FILES: &[&str] = &[
    "goldens/formats/manifest.toml",
    "registries/allowlist.toml",
    "registries/formats.toml",
    "registries/kernels.toml",
    LEXICON_PATH,
    "registries/verbs.toml",
];
const ENV_FILES: &[&str] = &["Cargo.lock", "franken-stack.lock", "rust-toolchain.toml"];
const FILE_KINDS: &[&str] = &["environment", "plan", "record", "schema", "source"];
/// FMT-EVIDBUNDLE-1's frozen schema signature; its BLAKE3 is the registry row's `schema_digest`.
pub const SCHEMA_SIGNATURE: &str = "FMT-EVIDBUNDLE-1|v1|text-toml-strict|schema=fdcare.evidence_bundle/1\
|meta=schema,format,milestone,plan_part,criteria,claims_met,exit_ready,environment,digest|file=path,kind,blake3\
|script=record,path,command,command_blake3,log_path|claim=id,criterion,status,evidence\
|open=id,criterion,evidence,missing";

/// One requirement of an exit criterion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Req {
    /// Every gate in §39.2's table has a satisfied M0 record.
    GateTable,
    /// An M0 record with this `[gate].id`, outcome `Passed` or `Selected` and no open clauses. `hint` names
    /// who files it.
    Record { id: &'static str, hint: &'static str },
    /// All due Appendix K decoders pass the strict format check.
    FormatsFrozen,
    /// `registries/verbs.toml` carries this verb with status `active`.
    VerbActive(&'static str),
    /// All §39.2 commands have an admitted canonical row, independently of aliases.
    M0Commands,
    /// Every kernel in `registries/kernels.toml` lists at least one ISA (OPEN-DET-2's `isas` entry).
    KernelIsas,
    /// Every default or decision that §38 makes due by M0 is answered, and the code follows it.
    DueDefaults,
    /// `registries/allowlist.toml` carries a row for this milestone.
    AllowlistRow(&'static str),
}

/// Requirements of §39.2's exit criteria (1)–(6), in order. Criterion (6)'s "the M0 evidence bundle is filed"
/// is this bundle; its other half (trace v0 replays) needs BD-226's record.
pub const CLAIM_RULES: [&[Req]; 6] = [
    &[Req::GateTable],
    &[Req::FormatsFrozen],
    &[
        Req::Record { id: "GATE-PARITY-DC-01", hint: "§28.13" },
        Req::Record { id: "GATE-ENV-DC-01", hint: "§28.13" },
        Req::VerbActive("capabilities"),
        Req::VerbActive("world open"),
        Req::M0Commands,
        Req::Record { id: "E2E-ORIENTATION-M0", hint: "e2e:orientation-m0, BD-056" },
        Req::Record { id: "E2E-WORLD-BINDING", hint: "e2e:world-binding, BD-057" },
    ],
    &[
        Req::Record { id: "GATE-LAW-VERIFIER-00", hint: "§24.8" },
        Req::KernelIsas,
        Req::Record { id: "AUDIT-OWNER-M0", hint: "audit:owner-m0, BD-018" },
        Req::DueDefaults,
    ],
    &[Req::AllowlistRow("M1"), Req::Record { id: "GATE-SCOPE-01", hint: "§30.9" }],
    &[Req::Record { id: "E2E-SKELETON-M0", hint: "e2e:skeleton-m0, BD-226" }],
];

/// One file the bundle lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleFile {
    pub path: String,
    pub kind: &'static str,
    pub blake3: String,
}

/// A record's command: the exact bytes and their digest (FMT-EVIDBUNDLE-1 `[[script]]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptRun {
    pub record: String,
    pub path: String,
    pub command: String,
    pub command_blake3: String,
    pub log_path: String,
}

/// One exit criterion: a `[[claim]]` when `status` is set (nothing missing), else an `[[open]]` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimEntry {
    pub id: String,
    pub criterion: String,
    pub status: Option<VerificationStatus>,
    pub evidence: Vec<String>,
    pub missing: Vec<String>,
}

/// An assembled bundle, before rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub milestone: String,
    pub plan_part: String,
    pub environment: String,
    /// Sorted by path, unique.
    pub files: Vec<BundleFile>,
    pub scripts: Vec<ScriptRun>,
    /// Criteria in plan order.
    pub claims: Vec<ClaimEntry>,
}

/// A build or verification failure; `path` names the file (and line where there is one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub code: &'static str,
    pub path: String,
    pub detail: String,
}

impl Violation {
    fn new(code: &'static str, path: &str, detail: impl Into<String>) -> Self {
        Self { code, path: path.to_owned(), detail: detail.into() }
    }
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}: {}", self.code, self.path, self.detail)
    }
}

fn b3(bytes: &[u8]) -> String {
    Digest32::blake3(bytes).to_hex()
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// §39.2's gate ids (table order) and exit criteria (1)…(n), parsed from the plan part's text.
pub fn parse_m0_plan(text: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let start = text.find("### 39.2 ").ok_or("plan part has no `### 39.2` heading")?;
    let rest = &text[start..];
    let end = rest[4..].find("\n### ").map_or(rest.len(), |i| i + 4);
    let section = &rest[..end];

    let marker = "**Exit criteria (machinery only).**";
    let at = section.find(marker).ok_or("§39.2 has no `**Exit criteria (machinery only).**` paragraph")?;
    let tail = &section[at + marker.len()..];
    let para = tail[..tail.find("\n\n").unwrap_or(tail.len())].split_whitespace().collect::<Vec<_>>().join(" ");
    let mut criteria = Vec::new();
    let mut cursor = 0;
    let mut n = 1;
    while let Some(pos) = para[cursor..].find(&format!("({n}) ")) {
        let body_start = cursor + pos + format!("({n}) ").len();
        let body_end = para[body_start..].find(&format!("({}) ", n + 1)).map_or(para.len(), |p| body_start + p);
        criteria.push(para[body_start..body_end].trim().to_owned());
        cursor = body_end;
        n += 1;
    }
    if criteria.is_empty() {
        return Err("§39.2 exit criteria paragraph lists no `(1) …` items".to_owned());
    }

    let header = section
        .lines()
        .position(|l| l.starts_with("| Gate | Statistic and threshold |"))
        .ok_or("§39.2 has no `| Gate | Statistic and threshold | Owner |` table")?;
    let mut gates = Vec::new();
    for line in section.lines().skip(header + 2) {
        if !line.starts_with('|') {
            break;
        }
        let cell = line.trim_start_matches('|').split('|').next().unwrap_or("").trim().trim_matches('`');
        if !cell.starts_with("GATE-") {
            return Err(format!("§39.2 gate table row does not start with a GATE id: {line:?}"));
        }
        gates.push(cell.to_owned());
    }
    if gates.is_empty() {
        return Err("§39.2 gate table has no rows".to_owned());
    }
    Ok((gates, criteria))
}

pub(crate) mod bounds;
pub(crate) mod due;
mod records;
mod tape;
use records::RecordFile;

/// Every M0 record in `gate_records/` except [`AUDIT_ID`], sorted by file name.
fn list_m0_records(repo_root: &Path, violations: &mut Vec<Violation>) -> Vec<RecordFile> {
    let mut names: Vec<String> = match fs::read_dir(repo_root.join(RECORDS_DIR)) {
        Ok(rd) => rd.filter_map(|entry| match entry {
            Ok(e) => Some(e.file_name().to_string_lossy().into_owned()),
            Err(e) => {
                violations.push(Violation::new("input.records", RECORDS_DIR, e.to_string()));
                None
            }
        }).filter(|n| n.ends_with(".toml") && !n.starts_with('.')).collect(),
        Err(e) => {
            violations.push(Violation::new("input.records", RECORDS_DIR, e.to_string()));
            return Vec::new();
        }
    };
    names.sort();
    let mut out = Vec::new();
    for name in names {
        let rel = format!("{RECORDS_DIR}/{name}");
        let text = match fs::read_to_string(repo_root.join(&rel)) {
            Ok(t) => t,
            Err(e) => {
                violations.push(Violation::new("input.record", &rel, e.to_string()));
                continue;
            }
        };
        let doc = match parse_toml(&text) {
            Ok(d) => d,
            Err(e) => {
                violations.push(Violation::new("input.record", &rel, format!("TOML parse error: {e}")));
                continue;
            }
        };
        match records::parse(&rel, &text, doc) {
            Ok(Some(record)) => out.push(record),
            Ok(None) => {}
            Err(detail) => violations.push(Violation::new("input.record", &rel, detail)),
        }
    }
    out
}

/// Every non-hidden file under `rel_dir`, recursively, as repo-relative paths.
fn walk_files(repo_root: &Path, rel_dir: &str, out: &mut Vec<String>) -> Result<(), Violation> {
    let rd = fs::read_dir(repo_root.join(rel_dir)).map_err(|e| Violation::new("input.sources", rel_dir, e.to_string()))?;
    let mut entries = Vec::new();
    for entry in rd {
        let entry = entry.map_err(|e| Violation::new("input.sources", rel_dir, e.to_string()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = entry.file_type().map_err(|e| Violation::new("input.sources", rel_dir, e.to_string()))?.is_dir();
        entries.push((name, is_dir));
    }
    entries.sort();
    for (name, is_dir) in entries {
        let child = format!("{rel_dir}/{name}");
        if is_dir {
            walk_files(repo_root, &child, out)?;
        } else {
            out.push(child);
        }
    }
    Ok(())
}

/// Hash `rel` into `files` under `kind` (the first kind wins for a path listed twice); returns its bytes.
fn put(
    repo_root: &Path,
    files: &mut BTreeMap<String, BundleFile>,
    rel: &str,
    kind: &'static str,
    violations: &mut Vec<Violation>,
) -> Option<Vec<u8>> {
    match fs::read(repo_root.join(rel)) {
        Ok(bytes) => {
            files
                .entry(rel.to_owned())
                .or_insert_with(|| BundleFile { path: rel.to_owned(), kind, blake3: b3(&bytes) });
            Some(bytes)
        }
        Err(e) => {
            violations.push(Violation::new("input.missing", rel, e.to_string()));
            None
        }
    }
}

fn rows<'a>(doc: &'a TomlDocument, key: &str) -> impl Iterator<Item = &'a BTreeMap<String, TomlValue>> {
    doc.get(key).and_then(TomlValue::as_array).into_iter().flatten().filter_map(TomlValue::as_table)
}

fn str_of<'a>(t: &'a BTreeMap<String, TomlValue>, key: &str) -> Option<&'a str> {
    t.get(key).and_then(TomlValue::as_str)
}

struct Ctx<'a> {
    format_gaps: Vec<String>,
    due_gaps: Vec<String>,
    due_inputs: BTreeSet<String>,
    files: &'a BTreeMap<String, BundleFile>,
    records: &'a [RecordFile],
    gates: &'a [String],
    docs: &'a BTreeMap<String, TomlDocument>,
}

impl Ctx<'_> {
    fn digest(&self, rel: &str) -> String {
        self.files.get(rel).map(|f| f.blake3.clone()).unwrap_or_default()
    }

    fn doc(&self, rel: &str) -> Option<&TomlDocument> {
        self.docs.get(rel)
    }

    fn record(&self, id: &str, hint: &str, evidence: &mut BTreeSet<String>, missing: &mut Vec<String>) {
        let records: Vec<_> = self.records.iter().filter(|r| r.id == id).collect();
        if records.is_empty() {
            missing.push(format!("{id}: no M0 record in gate_records/ ({hint})"));
            return;
        }
        for r in &records {
            evidence.insert(self.digest(&r.rel));
            for path in &r.inputs {
                evidence.insert(self.digest(path));
            }
            missing.extend(r.problems.iter().map(|p| format!("{id}: {} {p}", r.rel)));
        }
        if id == "GATE-TAPE-01" {
            missing.extend(tape::gaps(&records));
            return;
        }
        for r in &records {
            if !r.clauses_open.is_empty() {
                missing.push(format!("{id}: {} leaves clauses {} open", r.rel, r.clauses_open.join(", ")));
            }
        }
        if records::is_surface(id) {
            evidence.insert(self.digest("registries/verbs.toml"));
            missing.extend(records::surface_gaps(id, &records));
        }
    }

    fn requirement(&self, req: Req, evidence: &mut BTreeSet<String>, missing: &mut Vec<String>) -> VerificationStatus {
        match req {
            Req::GateTable => {
                evidence.insert(self.digest(PLAN_PART));
                for gate in self.gates {
                    self.record(gate, "§39.2 gate table", evidence, missing);
                }
                VerificationStatus::ContractTested
            }
            Req::Record { id, hint } => {
                self.record(id, hint, evidence, missing);
                VerificationStatus::ContractTested
            }
            Req::FormatsFrozen => {
                evidence.insert(self.digest("registries/formats.toml"));
                evidence.insert(self.digest("goldens/formats/manifest.toml"));
                missing.extend(self.format_gaps.iter().cloned());
                VerificationStatus::SourceInspected
            }
            Req::M0Commands => {
                evidence.insert(self.digest("registries/verbs.toml"));
                if let Some(doc) = self.doc("registries/verbs.toml") {
                    missing.extend(crate::scope::command_scope::assess(doc).blockers());
                } else {
                    missing.push("missing M0 command inventory".into());
                }
                VerificationStatus::SourceInspected
            }
            Req::VerbActive(name) => {
                evidence.insert(self.digest("registries/verbs.toml"));
                let row = self
                    .doc("registries/verbs.toml")
                    .into_iter()
                    .flat_map(|d| rows(d, "verb"))
                    .find(|r| str_of(r, "name") == Some(name));
                match row.map(|r| str_of(r, "status").unwrap_or("?")) {
                    Some("active") => {}
                    Some(status) => missing.push(format!("verb `{name}`: status {status} in registries/verbs.toml")),
                    None => missing.push(format!("verb `{name}`: no row in registries/verbs.toml")),
                }
                VerificationStatus::SourceInspected
            }
            Req::KernelIsas => {
                evidence.insert(self.digest("registries/kernels.toml"));
                let kernels: Vec<_> = self.doc("registries/kernels.toml").into_iter().flat_map(|d| rows(d, "kernel")).collect();
                if kernels.is_empty() {
                    missing.push("registries/kernels.toml lists no kernels (OPEN-DET-2 isas)".to_owned());
                }
                for k in kernels {
                    if k.get("isas").and_then(TomlValue::as_array).is_none_or(<[TomlValue]>::is_empty) {
                        missing.push(format!(
                            "kernel {}: no isas entry in registries/kernels.toml (OPEN-DET-2)",
                            str_of(k, "id").unwrap_or("?")
                        ));
                    }
                }
                VerificationStatus::SourceInspected
            }
            Req::DueDefaults => {
                evidence.extend(self.due_inputs.iter().map(|rel| self.digest(rel)));
                missing.extend(self.due_gaps.iter().cloned());
                VerificationStatus::ContractTested
            }
            Req::AllowlistRow(m) => {
                evidence.insert(self.digest("registries/allowlist.toml"));
                let present = self
                    .doc("registries/allowlist.toml")
                    .into_iter()
                    .flat_map(|d| rows(d, "milestone"))
                    .any(|r| str_of(r, "milestone") == Some(m));
                if !present {
                    missing.push(format!("registries/allowlist.toml: no {m} row"));
                }
                VerificationStatus::SourceInspected
            }
        }
    }

    fn criterion(&self, index: usize, text: &str) -> ClaimEntry {
        let mut evidence = BTreeSet::new();
        let mut missing = Vec::new();
        let mut status = VerificationStatus::OperationallyObserved;
        for req in CLAIM_RULES[index] {
            status = status.min(self.requirement(*req, &mut evidence, &mut missing));
        }
        ClaimEntry {
            id: format!("EXIT-M0-{}", index + 1),
            criterion: text.to_owned(),
            status: missing.is_empty().then_some(status),
            evidence: evidence.into_iter().filter(|d| !d.is_empty()).collect(),
            missing,
        }
    }
}

// Never award criterion 2 on the strength of registry labels alone. Reuse
// the bytes hashed into the bundle and require strict verification if all
// decoders are declared. The format reader only checks bundle syntax.
/// What keeps the M0 formats from being frozen, and the files that verdict rests on. Once nothing is pending the
/// verdict is the strict freeze check, which reads goldens, registries and crate sources beyond the schema files; they
/// are returned so that the bundle lists them and its offline rebuild reaches the same verdict.
fn format_gaps(root: &Path, bytes: &[u8]) -> (Vec<String>, BTreeSet<String>) {
    use crate::formats::{FreezeFormatsOptions, check_frozen_formats, frozen_check_inputs, inventory};
    let Ok(raw) = std::str::from_utf8(bytes) else {
        return (vec!["invalid UTF-8 in registries/formats.toml".into()], BTreeSet::new());
    };
    let (digest, declared) = match inventory::declared(raw) {
        Ok(items) => items,
        Err(e) => return (vec![e.to_string()], BTreeSet::new()),
    };
    if !declared.pending.is_empty() {
        let gaps = declared.pending.iter().map(|(id, owner)| {
            format!("{id}: freeze_status pending in registries/formats.toml (owning bead {owner})")
        }).collect();
        return (gaps, BTreeSet::new());
    }
    let opts = FreezeFormatsOptions { strict_no_pending: true, ..Default::default() };
    let gaps = match check_frozen_formats(root, &opts) {
        Ok(report) if report.registry_digest == digest => Vec::new(),
        Ok(_) => vec!["format registry changed during strict verification".into()],
        Err(e) => vec![format!("{} failed {}", e.format_id, e.rule)],
    };
    (gaps, frozen_check_inputs(root))
}

/// Assemble the M0 bundle from the tree at `repo_root`.
pub fn build(repo_root: &Path) -> Result<Bundle, Vec<Violation>> {
    let mut v = Vec::new();
    let mut files: BTreeMap<String, BundleFile> = BTreeMap::new();

    let plan = put(repo_root, &mut files, PLAN_PART, "plan", &mut v);
    let (gates, criteria) = match plan.as_deref().map(|b| parse_m0_plan(&String::from_utf8_lossy(b))) {
        Some(Ok(parsed)) => parsed,
        Some(Err(e)) => {
            v.push(Violation::new("input.plan", PLAN_PART, e));
            (Vec::new(), Vec::new())
        }
        None => (Vec::new(), Vec::new()),
    };
    if plan.is_some() && !criteria.is_empty() && criteria.len() != CLAIM_RULES.len() {
        v.push(Violation::new(
            "input.plan",
            PLAN_PART,
            format!("§39.2 lists {} exit criteria; the claim map rules cover {}", criteria.len(), CLAIM_RULES.len()),
        ));
    }

    let mut records = list_m0_records(repo_root, &mut v);
    // The claim and its file digest must describe the same read.
    for r in &records {
        files.insert(r.rel.clone(), BundleFile {
            path: r.rel.clone(), kind: "record", blake3: r.digest.clone(),
        });
    }

    let mut schema_paths: BTreeSet<&str> = SCHEMA_FILES.iter().copied().collect();
    schema_paths.extend(crate::docschema::REGIONS.iter().map(|r| r.source));
    let mut docs = BTreeMap::new();
    let mut gaps = vec!["missing registries/formats.toml".to_owned()];
    let mut format_inputs = BTreeSet::new();
    for rel in schema_paths {
        let Some(bytes) = put(repo_root, &mut files, rel, "schema", &mut v) else { continue };
        if rel == crate::formats::FORMATS_REGISTRY_RELPATH {
            (gaps, format_inputs) = format_gaps(repo_root, &bytes);
        }
        if rel.ends_with(".toml") {
            match parse_toml(&String::from_utf8_lossy(&bytes)) {
                Ok(doc) => {
                    docs.insert(rel.to_owned(), doc);
                }
                Err(e) => v.push(Violation::new("input.schema", rel, format!("TOML parse error: {e}"))),
            }
        }
    }
    let mut sources = Vec::new();
    if let Err(e) = walk_files(repo_root, SNAPSHOT_DIR, &mut sources) {
        v.push(e);
    }
    for rel in &sources {
        put(repo_root, &mut files, rel, "source", &mut v);
    }

    let due_inputs = due::inputs(repo_root);
    for rel in &due_inputs {
        put(repo_root, &mut files, rel, "source", &mut v);
    }

    let mut env = String::new();
    for rel in ENV_FILES {
        if let Some(bytes) = put(repo_root, &mut files, rel, "environment", &mut v) {
            let _ = writeln!(env, "{rel}\0{}", b3(&bytes));
        }
    }

    if !v.is_empty() {
        return Err(v);
    }

    let environment = b3(env.as_bytes());
    records::bind(repo_root, &mut records, &mut files, &docs, &environment, &mut v);
    // Last, so that a file the bundle lists already keeps its kind (an environment file, a source, a record's). The
    // bundle is laid out beside the rest by whoever verifies it, so it does not list itself.
    for rel in format_inputs.iter().filter(|rel| rel.as_str() != BUNDLE_PATH) {
        put(repo_root, &mut files, rel, "schema", &mut v);
    }
    bounds::check(&mut records);
    if !v.is_empty() {
        return Err(v);
    }
    let scripts = records.iter().map(|r| ScriptRun {
        record: r.id.clone(),
        path: r.rel.clone(),
        command: r.command.clone(),
        command_blake3: b3(r.command.as_bytes()),
        log_path: r.log_path.clone(),
    }).collect();
    let ctx = Ctx {
        format_gaps: gaps,
        due_gaps: due::gaps(repo_root),
        due_inputs,
        files: &files,
        records: &records,
        gates: &gates,
        docs: &docs,
    };
    let claims = criteria.iter().enumerate().map(|(i, text)| ctx.criterion(i, text)).collect();

    Ok(Bundle {
        milestone: "M0".to_owned(),
        plan_part: PLAN_PART.to_owned(),
        environment,
        files: files.into_values().collect(),
        scripts,
        claims,
    })
}

fn toml_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn toml_array(items: &[String]) -> String {
    if items.is_empty() {
        return "[]".to_owned();
    }
    let mut out = "[\n".to_owned();
    for item in items {
        let _ = writeln!(out, "    {},", toml_str(item));
    }
    out.push(']');
    out
}

/// Render a bundle as FMT-EVIDBUNDLE-1 text with its canonical `[meta].digest`.
#[must_use]
pub fn render(bundle: &Bundle) -> String {
    render_with(bundle, SCHEMA, FORMAT)
}

fn render_with(bundle: &Bundle, schema: &str, format: &str) -> String {
    let body = |digest: &str| -> String {
        let met = bundle.claims.iter().filter(|c| c.status.is_some()).count();
        let mut out = String::new();
        out.push_str("# M0 evidence bundle (FMT-EVIDBUNDLE-1; plan §29.12, §39.1, §39.2; BD-227).\n");
        out.push_str("# Written by `cargo run -p xtask -- evidence-m0 --write`; `cargo run -p xtask -- evidence-m0`\n");
        out.push_str("# verifies it offline and fails if it differs from the bundle the tree rebuilds. Do not hand-edit.\n\n");
        out.push_str("[meta]\n");
        let _ = writeln!(out, "schema = {}", toml_str(schema));
        let _ = writeln!(out, "format = {}", toml_str(format));
        let _ = writeln!(out, "milestone = {}", toml_str(&bundle.milestone));
        let _ = writeln!(out, "plan_part = {}", toml_str(&bundle.plan_part));
        let _ = writeln!(out, "criteria = {}", bundle.claims.len());
        let _ = writeln!(out, "claims_met = {met}");
        let _ = writeln!(out, "exit_ready = {}", met == bundle.claims.len());
        let _ = writeln!(out, "environment = {}", toml_str(&bundle.environment));
        let _ = writeln!(out, "digest = {}", toml_str(digest));
        for f in &bundle.files {
            let _ = write!(
                out,
                "\n[[file]]\npath = {}\nkind = {}\nblake3 = {}\n",
                toml_str(&f.path),
                toml_str(f.kind),
                toml_str(&f.blake3)
            );
        }
        for s in &bundle.scripts {
            let _ = write!(
                out,
                "\n[[script]]\nrecord = {}\npath = {}\ncommand = {}\ncommand_blake3 = {}\nlog_path = {}\n",
                toml_str(&s.record),
                toml_str(&s.path),
                toml_str(&s.command),
                toml_str(&s.command_blake3),
                toml_str(&s.log_path)
            );
        }
        for c in &bundle.claims {
            match c.status {
                Some(status) => {
                    let _ = write!(
                        out,
                        "\n[[claim]]\nid = {}\ncriterion = {}\nstatus = {}\nevidence = {}\n",
                        toml_str(&c.id),
                        toml_str(&c.criterion),
                        toml_str(status.as_str()),
                        toml_array(&c.evidence)
                    );
                }
                None => {
                    let _ = write!(
                        out,
                        "\n[[open]]\nid = {}\ncriterion = {}\nevidence = {}\nmissing = {}\n",
                        toml_str(&c.id),
                        toml_str(&c.criterion),
                        toml_array(&c.evidence),
                        toml_array(&c.missing)
                    );
                }
            }
        }
        out
    };
    let digest = parse_toml(&body("")).map(|doc| canonical_digest(&doc).to_hex()).unwrap_or_default();
    body(&digest)
}

fn tables<'a>(doc: &'a TomlDocument, key: &str) -> Result<Vec<&'a BTreeMap<String, TomlValue>>, String> {
    match doc.get(key) {
        None => Ok(Vec::new()),
        Some(v) => v
            .as_array()
            .ok_or_else(|| format!("`{key}` must be an array of tables"))?
            .iter()
            .map(|t| t.as_table().ok_or_else(|| format!("`{key}` entry is not a table")))
            .collect(),
    }
}

fn keys_exactly(t: &BTreeMap<String, TomlValue>, what: &str, allowed: &[&str]) -> Result<(), String> {
    if let Some(k) = t.keys().find(|k| !allowed.contains(&k.as_str())) {
        return Err(format!("{what} has unknown key `{k}`"));
    }
    if let Some(k) = allowed.iter().find(|k| !t.contains_key(**k)) {
        return Err(format!("{what} lacks `{k}`"));
    }
    Ok(())
}

fn req_str<'a>(t: &'a BTreeMap<String, TomlValue>, what: &str, key: &str) -> Result<&'a str, String> {
    str_of(t, key).ok_or_else(|| format!("{what}.{key} must be a string"))
}

fn str_array<'a>(t: &'a BTreeMap<String, TomlValue>, what: &str, key: &str) -> Result<Vec<&'a str>, String> {
    t.get(key)
        .and_then(TomlValue::as_array)
        .ok_or_else(|| format!("{what}.{key} must be an array"))?
        .iter()
        .map(|v| v.as_str().ok_or_else(|| format!("{what}.{key} entries must be strings")))
        .collect()
}

/// FMT-EVIDBUNDLE-1's strict reader over one bundle's text, without the files it lists. On failure returns
/// `(code, detail)`; on success whether it accepted the N-1 header (`fdcare.evidence_bundle/0`,
/// `FMT-EVIDBUNDLE-0`, only when `allow_n_minus_1`).
fn check_doc(doc: &TomlDocument, allow_n_minus_1: bool) -> Result<bool, (&'static str, String)> {
    let fmt = |e: String| ("bundle.format", e);
    if let Some(k) = doc.root.keys().find(|k| !["meta", "file", "script", "claim", "open"].contains(&k.as_str())) {
        return Err(fmt(format!("unknown top-level key `{k}`")));
    }
    let meta = doc.get("meta").and_then(TomlValue::as_table).ok_or_else(|| ("bundle.format", "missing [meta] table".to_owned()))?;
    keys_exactly(
        meta,
        "[meta]",
        &["schema", "format", "milestone", "plan_part", "criteria", "claims_met", "exit_ready", "environment", "digest"],
    )
    .map_err(fmt)?;
    let schema = req_str(meta, "[meta]", "schema").map_err(fmt)?;
    let format = req_str(meta, "[meta]", "format").map_err(fmt)?;
    let used_prev = if schema == SCHEMA && format == FORMAT {
        false
    } else if allow_n_minus_1 && schema == SCHEMA_N_MINUS_1 && format == FORMAT_N_MINUS_1 {
        true
    } else {
        return Err(fmt(format!("unsupported [meta] schema={schema} format={format}")));
    };
    for key in ["milestone", "plan_part"] {
        if req_str(meta, "[meta]", key).map_err(fmt)?.is_empty() {
            return Err(fmt(format!("[meta].{key} is empty")));
        }
    }
    for key in ["environment", "digest"] {
        if !is_hex64(req_str(meta, "[meta]", key).map_err(fmt)?) {
            return Err(fmt(format!("[meta].{key} must be 64 lowercase hex digits")));
        }
    }
    let recorded = req_str(meta, "[meta]", "digest").map_err(fmt)?;
    let computed = canonical_digest(doc).to_hex();
    if recorded != computed {
        return Err(("bundle.meta_digest", format!("[meta].digest mismatch: recorded={recorded} computed={computed}")));
    }
    let criteria = meta.get("criteria").and_then(TomlValue::as_usize).ok_or_else(|| ("bundle.format", "[meta].criteria must be a count".to_owned()))?;
    let claims_met = meta.get("claims_met").and_then(TomlValue::as_usize).ok_or_else(|| ("bundle.format", "[meta].claims_met must be a count".to_owned()))?;
    let exit_ready = meta.get("exit_ready").and_then(TomlValue::as_bool).ok_or_else(|| ("bundle.format", "[meta].exit_ready must be a bool".to_owned()))?;

    let mut digests = BTreeSet::new();
    let mut prev: Option<&str> = None;
    for f in tables(doc, "file").map_err(fmt)? {
        keys_exactly(f, "[[file]]", &["path", "kind", "blake3"]).map_err(fmt)?;
        let path = req_str(f, "[[file]]", "path").map_err(fmt)?;
        if path.is_empty() || path.starts_with('/') || path.split('/').any(|seg| seg == ".." || seg.is_empty()) {
            return Err(fmt(format!("[[file]].path {path:?} must be a normalized repo-relative path")));
        }
        if prev.is_some_and(|p| p >= path) {
            return Err(fmt(format!("[[file]] paths must be sorted and unique; {path:?} follows {prev:?}")));
        }
        prev = Some(path);
        let kind = req_str(f, "[[file]]", "kind").map_err(fmt)?;
        if !FILE_KINDS.contains(&kind) {
            return Err(fmt(format!("[[file]] {path}: unknown kind {kind:?}")));
        }
        let digest = req_str(f, "[[file]]", "blake3").map_err(fmt)?;
        if !is_hex64(digest) {
            return Err(fmt(format!("[[file]] {path}: blake3 must be 64 lowercase hex digits")));
        }
        digests.insert(digest);
    }
    for s in tables(doc, "script").map_err(fmt)? {
        keys_exactly(s, "[[script]]", &["record", "path", "command", "command_blake3", "log_path"]).map_err(fmt)?;
        for key in ["record", "path", "log_path"] {
            req_str(s, "[[script]]", key).map_err(fmt)?;
        }
        let command = req_str(s, "[[script]]", "command").map_err(fmt)?;
        if req_str(s, "[[script]]", "command_blake3").map_err(fmt)? != b3(command.as_bytes()) {
            return Err(fmt(format!("[[script]] {}: command_blake3 does not hash its command", str_of(s, "record").unwrap_or("?"))));
        }
    }
    let mut ids = BTreeSet::new();
    let claims = tables(doc, "claim").map_err(fmt)?;
    let open = tables(doc, "open").map_err(fmt)?;
    for c in &claims {
        keys_exactly(c, "[[claim]]", &["id", "criterion", "status", "evidence"]).map_err(fmt)?;
        let id = req_str(c, "[[claim]]", "id").map_err(fmt)?;
        req_str(c, "[[claim]]", "criterion").map_err(fmt)?;
        VerificationStatus::parse(req_str(c, "[[claim]]", "status").map_err(fmt)?)
            .map_err(|e| ("claim.status", format!("claim {id}: {e}")))?;
        let evidence = str_array(c, "[[claim]]", "evidence").map_err(fmt)?;
        if evidence.is_empty() {
            return Err(("claim.no_evidence", format!("claim {id} has no evidence")));
        }
        if let Some(d) = evidence.iter().find(|d| !digests.contains(**d)) {
            return Err(("claim.dangling_evidence", format!("claim {id} cites {d}, which no [[file]] lists")));
        }
        if !ids.insert(id) {
            return Err(fmt(format!("criterion id {id} appears twice")));
        }
    }
    for o in &open {
        keys_exactly(o, "[[open]]", &["id", "criterion", "evidence", "missing"]).map_err(fmt)?;
        let id = req_str(o, "[[open]]", "id").map_err(fmt)?;
        req_str(o, "[[open]]", "criterion").map_err(fmt)?;
        if let Some(d) = str_array(o, "[[open]]", "evidence").map_err(fmt)?.iter().find(|d| !digests.contains(**d)) {
            return Err(("claim.dangling_evidence", format!("open {id} cites {d}, which no [[file]] lists")));
        }
        if str_array(o, "[[open]]", "missing").map_err(fmt)?.is_empty() {
            return Err(fmt(format!("open {id} names nothing missing; it belongs in [[claim]]")));
        }
        if !ids.insert(id) {
            return Err(fmt(format!("criterion id {id} appears twice")));
        }
    }
    if claims.len() != claims_met || claims.len() + open.len() != criteria || exit_ready != open.is_empty() {
        return Err((
            "claim.count",
            format!(
                "[meta] criteria={criteria} claims_met={claims_met} exit_ready={exit_ready} disagree with {} claims and {} open",
                claims.len(),
                open.len()
            ),
        ));
    }
    Ok(used_prev)
}

/// FMT-EVIDBUNDLE-1 frozen reader (`xtask freeze-formats`): `Ok(true)` when it read the N-1 header.
pub fn validate_payload(payload: &str, allow_n_minus_1: bool) -> Result<bool, String> {
    let doc = parse_toml(payload).map_err(|e| format!("TOML parse error: {e}"))?;
    check_doc(&doc, allow_n_minus_1).map_err(|(code, detail)| format!("{code}: {detail}"))
}

/// Refuse a filed bundle that is damaged, closes another milestone or leaves a criterion open. The
/// tree it was built from may have moved on; [`verify`] compares the two while it has not.
pub(crate) fn exit_ready(payload: &str, milestone: &str) -> Result<(), String> {
    validate_payload(payload, false)?;
    let doc = parse_toml(payload).map_err(|e| e.to_string())?;
    let meta = |key: &str| doc.get_path(&["meta", key]);
    if meta("milestone").and_then(TomlValue::as_str) != Some(milestone) {
        return Err(format!("the evidence bundle is not one of {milestone}"));
    }
    if meta("exit_ready").and_then(TomlValue::as_bool) != Some(true) {
        return Err("the evidence bundle leaves exit criteria open".to_owned());
    }
    Ok(())
}

/// One criterion as the verifier read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CriterionSummary {
    pub id: String,
    pub status: Option<String>,
    pub evidence: usize,
    pub missing: Vec<String>,
}

/// Result of verifying a filed bundle.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub violations: Vec<Violation>,
    pub digest: String,
    /// `(path, kind, recorded blake3, present and equal)`.
    pub files: Vec<(String, String, String, bool)>,
    pub scripts: usize,
    pub criteria: Vec<CriterionSummary>,
}

impl Report {
    fn count(&self, kind: &str) -> usize {
        self.files.iter().filter(|f| f.1 == kind).count()
    }
}

fn first_difference(filed: &str, rebuilt: &str) -> (usize, String, String) {
    let (mut a, mut b) = (filed.lines(), rebuilt.lines());
    let mut line = 1;
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => line += 1,
            (x, y) => return (line, x.unwrap_or("<end>").to_owned(), y.unwrap_or("<end>").to_owned()),
        }
    }
}

/// Verify the bundle at `bundle_rel` against the tree at `repo_root`, offline.
pub fn verify(repo_root: &Path, bundle_rel: &str) -> Report {
    let mut r = Report::default();
    let text = match fs::read_to_string(repo_root.join(bundle_rel)) {
        Ok(t) => t,
        Err(e) => {
            r.violations.push(Violation::new(
                "bundle.missing",
                bundle_rel,
                format!("{e}; write it with `cargo run -p xtask -- evidence-m0 --write`"),
            ));
            return r;
        }
    };
    verify_text(repo_root, bundle_rel, &text)
}

fn verify_text(repo_root: &Path, bundle_rel: &str, text: &str) -> Report {
    let mut r = Report::default();
    let doc = match parse_toml(text) {
        Ok(d) => d,
        Err(e) => {
            r.violations.push(Violation::new("bundle.parse", bundle_rel, format!("TOML parse error: {e}")));
            return r;
        }
    };
    if let Err((code, detail)) = check_doc(&doc, false) {
        r.violations.push(Violation::new(code, bundle_rel, detail));
    }
    r.digest = doc.get_path(&["meta", "digest"]).and_then(TomlValue::as_str).unwrap_or("").to_owned();
    r.scripts = tables(&doc, "script").map_or(0, |t| t.len());

    let mut listed = BTreeSet::new();
    for f in tables(&doc, "file").unwrap_or_default() {
        let (Some(path), Some(kind), Some(recorded)) = (str_of(f, "path"), str_of(f, "kind"), str_of(f, "blake3")) else {
            continue;
        };
        listed.insert(path.to_owned());
        let ok = match fs::read(repo_root.join(path)) {
            Err(e) => {
                r.violations.push(Violation::new("evidence.missing_file", path, format!("listed in {bundle_rel} but unreadable: {e}")));
                false
            }
            Ok(bytes) if b3(&bytes) != recorded => {
                r.violations.push(Violation::new(
                    "evidence.digest_mismatch",
                    path,
                    format!("{bundle_rel} records blake3 {recorded}; the file hashes to {}", b3(&bytes)),
                ));
                false
            }
            Ok(_) => true,
        };
        r.files.push((path.to_owned(), kind.to_owned(), recorded.to_owned(), ok));
    }

    let mut tree = Vec::new();
    let records = list_m0_records(repo_root, &mut tree);
    let mut sources = Vec::new();
    if let Err(e) = walk_files(repo_root, SNAPSHOT_DIR, &mut sources) {
        tree.push(e);
    }
    for rel in records.iter().map(|x| x.rel.as_str()).chain(sources.iter().map(String::as_str)) {
        if !listed.contains(rel) {
            r.violations.push(Violation::new(
                "evidence.unreferenced",
                rel,
                format!("M0 evidence file not listed in {bundle_rel}"),
            ));
        }
    }
    r.violations.extend(tree);

    let lexicon = fs::read_to_string(repo_root.join(LEXICON_PATH))
        .map_err(|e| e.to_string())
        .and_then(|raw| NoClaimLexicon::from_registry_toml(&raw, Milestone::M0).map_err(|e| e.to_string()));
    if let Err(e) = &lexicon {
        r.violations.push(Violation::new("claim.lexicon", LEXICON_PATH, e.clone()));
    }
    let entries: Vec<_> = tables(&doc, "claim")
        .unwrap_or_default()
        .into_iter()
        .map(|t| (t, true))
        .chain(tables(&doc, "open").unwrap_or_default().into_iter().map(|t| (t, false)))
        .collect();
    for (t, met) in &entries {
        let id = str_of(t, "id").unwrap_or("?");
        let criterion = str_of(t, "criterion").unwrap_or("");
        if let Ok(lex) = &lexicon {
            for hit in lex.check_text_all(criterion) {
                r.violations.push(Violation::new(
                    "claim.wording",
                    bundle_rel,
                    format!(
                        "FDCARE-REF-490 NoClaimWording: {id} uses {:?} ({}); permitted forms: {}",
                        hit.matched_text,
                        hit.word_id,
                        hit.permitted.join(", ")
                    ),
                ));
            }
        }
        r.criteria.push(CriterionSummary {
            id: id.to_owned(),
            status: if *met { str_of(t, "status").map(str::to_owned) } else { None },
            evidence: t.get("evidence").and_then(TomlValue::as_array).map_or(0, <[TomlValue]>::len),
            missing: str_array(t, "", "missing").unwrap_or_default().into_iter().map(str::to_owned).collect(),
        });
    }
    r.criteria.sort_by(|a, b| a.id.cmp(&b.id));

    match build(repo_root) {
        Ok(bundle) => {
            let rebuilt = render(&bundle);
            if rebuilt != text {
                let (line, filed, fresh) = first_difference(text, &rebuilt);
                r.violations.push(Violation::new(
                    "bundle.stale",
                    &format!("{bundle_rel}:{line}"),
                    format!(
                        "filed bundle differs from the tree's rebuild (filed {filed:?}, rebuilt {fresh:?}); \
                         rewrite it with `cargo run -p xtask -- evidence-m0 --write`"
                    ),
                ));
            }
        }
        Err(vs) => r.violations.extend(vs),
    }
    r
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn log_report(repo_root: &Path, report: &Report) -> Result<PathBuf, String> {
    let path = repo_root.join(LOG_PATH);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut out = String::new();
    for (p, kind, digest, ok) in &report.files {
        let _ = writeln!(
            out,
            "{{\"gate\":\"{AUDIT_ID}\",\"event\":\"file\",\"path\":\"{}\",\"kind\":\"{kind}\",\"blake3\":\"{digest}\",\"ok\":{ok}}}",
            json_escape(p)
        );
    }
    for c in &report.criteria {
        let missing: Vec<String> = c.missing.iter().map(|m| format!("\"{}\"", json_escape(m))).collect();
        let _ = writeln!(
            out,
            "{{\"gate\":\"{AUDIT_ID}\",\"event\":\"criterion\",\"id\":\"{}\",\"met\":{},\"status\":\"{}\",\"evidence\":{},\"missing\":[{}]}}",
            c.id,
            c.status.is_some(),
            c.status.as_deref().unwrap_or(""),
            c.evidence,
            missing.join(",")
        );
    }
    for v in &report.violations {
        let _ = writeln!(
            out,
            "{{\"gate\":\"{AUDIT_ID}\",\"event\":\"violation\",\"code\":\"{}\",\"path\":\"{}\",\"detail\":\"{}\"}}",
            v.code,
            json_escape(&v.path),
            json_escape(&v.detail)
        );
    }
    let met = report.criteria.iter().filter(|c| c.status.is_some()).count();
    let _ = writeln!(
        out,
        "{{\"gate\":\"{AUDIT_ID}\",\"event\":\"summary\",\"ok\":{},\"bundle\":\"{BUNDLE_PATH}\",\"digest\":\"{}\",\"files\":{},\"records\":{},\"sources\":{},\"schemas\":{},\"environment\":{},\"scripts\":{},\"criteria\":{},\"claims_met\":{met},\"exit_ready\":{},\"violations\":{}}}",
        report.violations.is_empty(),
        report.digest,
        report.files.len(),
        report.count("record"),
        report.count("source"),
        report.count("schema"),
        report.count("environment"),
        report.scripts,
        report.criteria.len(),
        !report.criteria.is_empty() && met == report.criteria.len(),
        report.violations.len()
    );
    fs::write(&path, out).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn synthetic_file(path: &str, kind: &'static str) -> BundleFile {
    BundleFile { path: path.to_owned(), kind, blake3: b3(path.as_bytes()) }
}

fn sorted(mut files: Vec<BundleFile>) -> Vec<BundleFile> {
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files
}

fn script(record: &str, command: &str, log_path: &str) -> ScriptRun {
    ScriptRun {
        record: record.to_owned(),
        path: format!("gate_records/{record}.toml"),
        command: command.to_owned(),
        command_blake3: b3(command.as_bytes()),
        log_path: log_path.to_owned(),
    }
}

/// The fixed synthetic bundles FMT-EVIDBUNDLE-1's golden vectors are rendered from:
/// `(name, kind, expect_ok, payload, note)`.
#[must_use]
pub fn golden_vectors() -> Vec<(&'static str, &'static str, bool, String, &'static str)> {
    let plan = synthetic_file(PLAN_PART, "plan");
    let minimal = Bundle {
        milestone: "M0".to_owned(),
        plan_part: PLAN_PART.to_owned(),
        environment: b3(b"environment"),
        files: vec![plan.clone()],
        scripts: Vec::new(),
        claims: vec![ClaimEntry {
            id: "EXIT-M0-1".to_owned(),
            criterion: "Every gate in the table passes with a record.".to_owned(),
            status: Some(VerificationStatus::ContractTested),
            evidence: vec![plan.blake3.clone()],
            missing: Vec::new(),
        }],
    };
    let scope = synthetic_file("gate_records/GATE-SCOPE-01.toml", "record");
    let tape = synthetic_file("gate_records/GATE-TAPE-01.toml", "record");
    let formats = synthetic_file("registries/formats.toml", "schema");
    let typical = Bundle {
        files: sorted(vec![
            plan.clone(),
            scope.clone(),
            tape.clone(),
            formats.clone(),
            synthetic_file("data/snapshots/week1/week1_manifest.jsonl", "source"),
            synthetic_file("Cargo.lock", "environment"),
        ]),
        scripts: vec![
            script("GATE-SCOPE-01", "cargo run -p xtask -- check-allowlist && cargo run -p xtask -- e2e scope-checks", "target/test-logs/scope-checks.jsonl"),
            script("GATE-TAPE-01", "cargo test -j 1 -p fdcare-ledger", "target/test-logs/tape-register.jsonl"),
        ],
        claims: vec![
            ClaimEntry {
                id: "EXIT-M0-1".to_owned(),
                criterion: "Every gate in the table passes with a record.".to_owned(),
                status: None,
                evidence: {
                    let mut e = vec![plan.blake3.clone(), scope.blake3.clone(), tape.blake3.clone()];
                    e.sort();
                    e
                },
                missing: vec![
                    "GATE-TAPE-01: gate_records/GATE-TAPE-01.toml leaves clauses b, c, g open".to_owned(),
                    "GATE-TOOLCHAIN-01: no M0 record in gate_records/ (§39.2 gate table)".to_owned(),
                ],
            },
            ClaimEntry {
                id: "EXIT-M0-2".to_owned(),
                criterion: "The §12.4 formats are frozen with golden vectors (ADR-LEDGER-03).".to_owned(),
                status: Some(VerificationStatus::SourceInspected),
                evidence: vec![formats.blake3.clone()],
                missing: Vec::new(),
            },
        ],
        ..minimal.clone()
    };
    let odd = synthetic_file("data/snapshots/week1/manifests/1.01/r\u{e9}sum\u{e9} \"q\".jsonl", "source");
    let boundary = Bundle {
        files: sorted(vec![plan.clone(), odd.clone()]),
        scripts: vec![script("GATE-ODD-01", "printf '%s\\t\"§\"\\n' \\x && echo done", "")],
        claims: vec![
            ClaimEntry {
                id: "EXIT-M0-1".to_owned(),
                criterion: "Gate wording with \"quotes\", a backslash \\ and §.".to_owned(),
                status: Some(VerificationStatus::OperationallyObserved),
                evidence: vec![odd.blake3.clone()],
                missing: Vec::new(),
            },
            ClaimEntry {
                id: "EXIT-M0-2".to_owned(),
                criterion: "A criterion with no evidence yet.".to_owned(),
                status: None,
                evidence: Vec::new(),
                missing: vec!["E2E-SKELETON-M0: no M0 record in gate_records/ (e2e:skeleton-m0, BD-226)".to_owned()],
            },
        ],
        ..minimal.clone()
    };
    let mut no_evidence = minimal.clone();
    no_evidence.claims[0].evidence.clear();
    vec![
        ("minimal", "minimal", true, render(&minimal), "one plan file and one met criterion"),
        ("typical", "typical", true, render(&typical), "records, schema, source and environment files; two scripts; one open and one met criterion"),
        ("boundary", "boundary", true, render(&boundary), "escaped quotes, backslashes and non-ASCII; top status; an open criterion with no evidence"),
        ("n_minus_1", "n_minus_1", true, render_with(&minimal, SCHEMA_N_MINUS_1, FORMAT_N_MINUS_1), "N-1 FMT-EVIDBUNDLE-0 header"),
        ("malformed_claim_without_evidence", "malformed", false, render(&no_evidence), "a met claim with no evidence refused"),
        ("malformed_unknown_version", "malformed", false, render_with(&minimal, "fdcare.evidence_bundle/2", "FMT-EVIDBUNDLE-2"), "N+1 version refused"),
    ]
}

/// FMT-EVIDBUNDLE-1's golden fixture text (the file at [`GOLDEN_PATH`] must equal it).
#[must_use]
pub fn golden_toml() -> String {
    let vectors = golden_vectors();
    let source_digest = vectors.iter().find(|v| v.1 == "typical").map(|v| b3(v.3.as_bytes())).unwrap_or_default();
    let mut out = String::new();
    out.push_str("# Frozen text-toml-strict format golden fixture (`golden:formats-m0`, ADR-LEDGER-03, BD-227).\n");
    out.push_str("# Generated by `cargo run -p xtask -- evidence-m0 --golden` from fixed synthetic bundles and real L-01 BLAKE3 digests.\n\n");
    out.push_str("[format]\n");
    let _ = writeln!(out, "id = \"{FORMAT}\"");
    out.push_str("owner_section = \"§29.12\"\nowning_bead = \"BD-227\"\nversion = 1\nn_minus_1_version = 0\n");
    out.push_str("kind = \"text_toml\"\ndecoder_crate = \"xtask\"\ndecoder_module = \"xtask::evidence\"\n");
    let _ = writeln!(out, "live_source_path = \"{BUNDLE_PATH}\"");
    let _ = writeln!(out, "schema_signature = \"{SCHEMA_SIGNATURE}\"");
    let _ = writeln!(out, "schema_digest = \"{}\"", b3(SCHEMA_SIGNATURE.as_bytes()));
    let _ = writeln!(out, "source_digest = \"{source_digest}\"");
    let _ = writeln!(out, "vector_count = {}", vectors.len());
    for (name, kind, expect_ok, payload, note) in &vectors {
        let bytes = payload.as_bytes();
        let _ = write!(
            out,
            "\n[[vector]]\nname = \"{name}\"\nkind = \"{kind}\"\nexpect_ok = {expect_ok}\nbyte_len = {}\nblake3 = \"{}\"\nhex = \"{}\"\nnote = \"{note}\"\n",
            bytes.len(),
            b3(bytes),
            encode_hex_lower(bytes)
        );
    }
    out
}

const USAGE: &str = "usage: xtask evidence-m0 [--check|--write|--golden|--inspect|--local-logs|--bounds|--due [case]]\n";

fn write_file(repo_root: &Path, rel: &str, text: &str) -> Result<(), String> {
    let path = repo_root.join(rel);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// `xtask evidence-m0 [--check|--write|--golden]`: exit 0 pass, 1 violations, 2 usage or I/O.
///
/// `--write` rebuilds [`BUNDLE_PATH`] and then checks it; `--golden` writes [`GOLDEN_PATH`]; the default
/// `--check` verifies the filed bundle offline and logs every decision to [`LOG_PATH`].
pub fn execute_evidence_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    if matches!(args, [mode] if mode == "--bounds") {
        return match bounds::examples() {
            Ok(report) => (0, report, String::new()),
            Err(reason) => (1, String::new(), format!("{reason}\n")),
        };
    }
    if let [flag, case @ ..] = args
        && flag == "--due"
        && case.len() < 2
    {
        return due::execute(repo_root, case.first().map(String::as_str));
    }
    if let [one] = args && matches!(one.as_str(), "--inspect" | "--local-logs") {
        return match records::inspect(repo_root, one == "--local-logs") {
            Ok(report) => (0, report, String::new()),
            Err(e) => (1, String::new(), format!("{e}\n")),
        };
    }
    let mode = match args {
        [] => "--check",
        [one] if matches!(one.as_str(), "--check" | "--write" | "--golden") => one.as_str(),
        _ => return (2, String::new(), USAGE.to_owned()),
    };
    let mut stdout = String::new();
    if mode == "--golden" {
        let text = golden_toml();
        return match write_file(repo_root, GOLDEN_PATH, &text) {
            Ok(()) => (
                0,
                format!(
                    "evidence-m0: wrote {GOLDEN_PATH} (blake3={}, schema_digest={})\n",
                    b3(text.as_bytes()),
                    b3(SCHEMA_SIGNATURE.as_bytes())
                ),
                String::new(),
            ),
            Err(e) => (2, String::new(), format!("evidence-m0: {e}\n")),
        };
    }
    if mode == "--write" {
        match build(repo_root) {
            Ok(bundle) => {
                if let Err(e) = write_file(repo_root, BUNDLE_PATH, &render(&bundle)) {
                    return (2, String::new(), format!("evidence-m0: {e}\n"));
                }
                let _ = writeln!(stdout, "evidence-m0: wrote {BUNDLE_PATH}");
            }
            Err(vs) => {
                let mut stderr = String::new();
                for v in &vs {
                    let _ = writeln!(stderr, "FAIL {AUDIT_ID}: {v}");
                }
                return (1, stdout, stderr);
            }
        }
    }
    let report = verify(repo_root, BUNDLE_PATH);
    let log = match log_report(repo_root, &report) {
        Ok(p) => p,
        Err(e) => return (2, stdout, format!("evidence-m0: cannot write log: {e}\n")),
    };
    if report.violations.is_empty() {
        let met = report.criteria.iter().filter(|c| c.status.is_some()).count();
        let _ = writeln!(
            stdout,
            "ok: evidence-m0 ({AUDIT_ID}: bundle={BUNDLE_PATH} files={} (records={}, sources={}, schemas={}, plan={}, environment={}), scripts={}, criteria={}, claims_met={met}, open={}, exit_ready={}, unreferenced=0, digest={}, log={})",
            report.files.len(),
            report.count("record"),
            report.count("source"),
            report.count("schema"),
            report.count("plan"),
            report.count("environment"),
            report.scripts,
            report.criteria.len(),
            report.criteria.len() - met,
            met == report.criteria.len(),
            report.digest,
            log.display()
        );
        for c in &report.criteria {
            match &c.status {
                Some(status) => {
                    let _ = writeln!(stdout, "  {} met: {status}, evidence={}", c.id, c.evidence);
                }
                None => {
                    let _ = writeln!(stdout, "  {} open: {} missing, first: {}", c.id, c.missing.len(), c.missing.first().map_or("", String::as_str));
                }
            }
        }
        (0, stdout, String::new())
    } else {
        let mut stderr = String::new();
        for v in &report.violations {
            let _ = writeln!(stderr, "FAIL {AUDIT_ID}: {v}");
        }
        let _ = writeln!(stderr, "evidence-m0: {} violation(s); log {}", report.violations.len(), log.display());
        (1, stdout, stderr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn real_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf()
    }

    fn copy_tree(src: &Path, dst: &Path) {
        fs::create_dir_all(dst).expect("mkdir");
        for entry in fs::read_dir(src).expect("read_dir") {
            let entry = entry.expect("entry");
            let to = dst.join(entry.file_name());
            if entry.file_type().expect("type").is_dir() {
                copy_tree(&entry.path(), &to);
            } else {
                fs::copy(entry.path(), &to).expect("copy");
            }
        }
    }

    /// A scratch repo holding copies of every file the bundle reads, with a freshly written bundle.
    pub(super) fn scratch(label: &str) -> PathBuf {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "fdcare-evidence-{label}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let real = real_root();
        copy_tree(&real.join(RECORDS_DIR), &root.join(RECORDS_DIR));
        copy_tree(&real.join(SNAPSHOT_DIR), &root.join(SNAPSHOT_DIR));
        copy_tree(&real.join(crate::verifier_route::EDITIONS_DIR), &root.join(crate::verifier_route::EDITIONS_DIR));
        copy_tree(&real.join("planning/audits"), &root.join("planning/audits"));
        let mut files: BTreeSet<&str> = SCHEMA_FILES.iter().chain(ENV_FILES).copied().collect();
        files.insert(PLAN_PART);
        let due = due::inputs(&real);
        files.extend(due.iter().map(String::as_str));
        files.extend(crate::docschema::REGIONS.iter().map(|r| r.source));
        for rel in files {
            let dst = root.join(rel);
            fs::create_dir_all(dst.parent().expect("parent")).expect("mkdir");
            fs::copy(real.join(rel), &dst).expect("copy");
        }
        let registry = fs::read_to_string(root.join(crate::formats::FORMATS_REGISTRY_RELPATH)).unwrap();
        if crate::formats::inventory::declared(&registry).unwrap().1.pending.is_empty() {
            for rel in ["goldens/formats", "registries", "crates/fdcare-cli/tests/goldens/envelopes"] {
                copy_tree(&real.join(rel), &root.join(rel));
            }
            for name in crate::formats::BINARY_FORMAT_CRATES {
                let rel = format!("crates/{name}");
                copy_tree(&real.join(&rel).join("src"), &root.join(&rel).join("src"));
                fs::copy(real.join(&rel).join("Cargo.toml"), root.join(&rel).join("Cargo.toml")).unwrap();
            }
            fs::create_dir_all(root.join("evidence")).unwrap();
            fs::copy(real.join(BUNDLE_PATH), root.join(BUNDLE_PATH)).unwrap();
        }
        let bundle = build(&root).unwrap_or_else(|v| panic!("scratch build failed: {v:?}"));
        write_file(&root, BUNDLE_PATH, &render(&bundle)).expect("write bundle");
        root
    }

    fn codes(r: &Report) -> Vec<&'static str> {
        r.violations.iter().map(|v| v.code).collect()
    }

    fn assert_clean(root: &Path) -> Report {
        let r = verify(root, BUNDLE_PATH);
        let log = log_report(root, &r).expect("log");
        assert!(r.violations.is_empty(), "violations {:?}; log {}", r.violations, log.display());
        r
    }

    fn assert_flags(root: &Path, code: &str, path_part: &str) -> Report {
        let r = verify(root, BUNDLE_PATH);
        let log = log_report(root, &r).expect("log");
        assert!(
            r.violations.iter().any(|v| v.code == code && v.path.contains(path_part)),
            "expected {code} naming {path_part}; got {:?}; log {}",
            r.violations,
            log.display()
        );
        r
    }

    #[test]
    fn plan_section_parses_to_the_gate_table_and_six_exit_criteria() {
        let text = fs::read_to_string(real_root().join(PLAN_PART)).expect("plan part");
        let (gates, criteria) = parse_m0_plan(&text).expect("parse §39.2");
        assert_eq!(gates.len(), 31, "{gates:?}");
        assert_eq!(gates.first().map(String::as_str), Some("GATE-TOOLCHAIN-01"));
        assert_eq!(gates.last().map(String::as_str), Some("GATE-ENV-DC-01"));
        assert_eq!(criteria.len(), CLAIM_RULES.len());
        assert_eq!(criteria[0], "Every gate in the table passes with a record.");
        assert!(criteria[5].starts_with("Trace v0 replays"), "{}", criteria[5]);
        assert!(criteria[5].ends_with("is filed (§39.1)."), "{}", criteria[5]);
    }

    #[test]
    fn plan_parser_refuses_a_section_without_criteria_or_table() {
        assert!(parse_m0_plan("### 39.2 M0\n\nno criteria\n").is_err());
        let no_table = "### 39.2 M0\n\n**Exit criteria (machinery only).** (1) One.\n\n";
        assert!(parse_m0_plan(no_table).unwrap_err().contains("table"));
        let ok = "### 39.2 M0\n\n**Exit criteria (machinery only).** (1) One. (2) Two.\n\n| Gate | Statistic and threshold | Owner |\n|---|---|---|\n| GATE-A-01 | x | y |\n\n### 39.3\n";
        assert_eq!(parse_m0_plan(ok).expect("ok"), (vec!["GATE-A-01".to_owned()], vec!["One.".to_owned(), "Two.".to_owned()]));
    }

    #[test]
    fn filed_bundle_reads_under_the_frozen_reader() {
        let filed = fs::read_to_string(real_root().join(BUNDLE_PATH)).expect("filed bundle");
        assert_eq!(validate_payload(&filed, false), Ok(false));
    }

    #[test]
    fn exit_three_names_every_unadmitted_command() {
        let root = real_root();
        let doc = parse_toml(&fs::read_to_string(root.join("registries/verbs.toml")).unwrap()).unwrap();
        let inventory = crate::scope::command_scope::assess(&doc);
        let bundle = build(&root).unwrap();
        let claim = bundle.claims.iter().find(|c| c.id == "EXIT-M0-3").unwrap();
        assert!(claim.status.is_none());
        assert!(inventory.proposed.contains(&("ledger anchor", "BD-058")));
        assert!(inventory.proposed.contains(&("demand vintage import", "BD-306")));
        for gap in inventory.blockers() {
            assert!(claim.missing.contains(&gap), "{gap}");
        }
    }

    #[test]
    fn rehashed_format_relabels_never_earn_exit_criterion_two() {
        let root = scratch("format-exit");
        let path = root.join(crate::formats::FORMATS_REGISTRY_RELPATH);
        let original = fs::read_to_string(&path).unwrap();
        for &(case, id, rule) in crate::formats::EXIT_DEFECTS {
            let altered = crate::formats::inventory::plant(&original, case).unwrap();
            fs::write(&path, altered).unwrap();
            let bundle = build(&root).unwrap();
            let criterion = bundle.claims.iter().find(|c| c.id == "EXIT-M0-2").unwrap();
            assert!(criterion.status.is_none(), "{case}");
            assert!(criterion.missing.iter().any(|m| m.contains(id) && m.contains(rule)), "{case}: {criterion:?}");
            write_file(&root, BUNDLE_PATH, &render(&bundle)).unwrap();
            let verified = assert_clean(&root);
            assert!(verified.criteria.iter().any(|c| c.id == "EXIT-M0-2" && c.status.is_none()));
        }
    }

    #[test]
    fn fresh_bundle_verifies_offline_and_lists_every_m0_record() {
        let root = scratch("clean");
        let r = assert_clean(&root);
        assert_eq!(r.criteria.len(), 6);
        assert!(r.count("record") >= 20, "records {}", r.count("record"));
        assert_eq!(r.count("plan"), 1);
        assert_eq!(r.count("environment"), ENV_FILES.len());
        assert!(r.count("source") >= 1);
        assert!(r.files.iter().all(|f| f.3));
        assert!(!r.files.iter().any(|f| f.0.contains(AUDIT_ID)), "the audit record cites the bundle and is not in it");
    }

    #[test]
    fn manifest_ordering_and_digests_are_deterministic_and_path_independent() {
        let real = build(&real_root()).expect("build");
        let again = build(&real_root()).expect("build");
        assert_eq!(render(&real), render(&again));
        let root = scratch("determinism");
        let copy = build(&root).expect("build copy");
        assert_eq!(render(&real), render(&copy), "the bundle must not depend on where the tree lives");
        let paths: Vec<&str> = real.files.iter().map(|f| f.path.as_str()).collect();
        let mut want = paths.clone();
        want.sort_unstable();
        want.dedup();
        assert_eq!(paths, want, "files sorted and unique");
        assert_eq!(validate_payload(&render(&real), false), Ok(false));
    }

    #[test]
    fn every_criterion_is_a_claim_with_evidence_or_names_what_is_missing() {
        let bundle = build(&real_root()).expect("build");
        let digests: BTreeSet<&str> = bundle.files.iter().map(|f| f.blake3.as_str()).collect();
        for c in &bundle.claims {
            assert!(c.evidence.iter().all(|d| digests.contains(d.as_str())), "{} cites an unlisted digest", c.id);
            match c.status {
                Some(_) => {
                    assert!(c.missing.is_empty());
                    assert!(!c.evidence.is_empty(), "{} claimed without evidence", c.id);
                }
                None => assert!(!c.missing.is_empty(), "{} open without a reason", c.id),
            }
        }
    }

    #[test]
    fn absent_failed_or_partial_gate_records_keep_criterion_one_open() {
        let root = scratch("partial");
        fs::remove_file(root.join("gate_records/GATE-SCORE-01.toml")).expect("remove");
        let edit = |rel: &str, from: &str, to: &str| {
            let p = root.join(rel);
            let text = fs::read_to_string(&p).expect("read");
            assert!(text.contains(from), "{rel} lacks {from:?}");
            fs::write(&p, text.replacen(from, to, 1)).expect("write");
        };
        edit("gate_records/GATE-LAYER-01.toml", "[gate]\n", "[gate]\nclauses_open = [\"b\", \"c\"]\n");
        edit("gate_records/GATE-TIME-01.toml", "outcome = \"Passed\"", "outcome = \"Failed\"");
        let c1 = build(&root).expect("build").claims[0].clone();
        assert_eq!(c1.status, None);
        for want in [
            "GATE-SCORE-01: no M0 record in gate_records/ (§39.2 gate table)",
            "GATE-LAYER-01: gate_records/GATE-LAYER-01.toml leaves clauses b, c open",
            "GATE-TIME-01: gate_records/GATE-TIME-01.toml records outcome \"Failed\"",
        ] {
            assert!(c1.missing.iter().any(|m| m == want), "missing {want:?} in {:?}", c1.missing);
        }
    }

    #[test]
    fn claim_status_is_the_minimum_over_its_evidence() {
        let root = scratch("status");
        let bundle = build(&root).expect("build");
        // (5): allowlist row (SourceInspected) + GATE-SCOPE-01 (ContractTested) -> SourceInspected when met.
        let c5 = &bundle.claims[4];
        assert_eq!(c5.status, Some(VerificationStatus::SourceInspected), "{c5:?}");
        // Filing BD-226's record meets (6), whose only evidence is a record -> ContractTested.
        fs::write(
            root.join("gate_records/E2E-SKELETON-M0.toml"),
            "[gate]\nid = \"E2E-SKELETON-M0\"\nversion = 1\nmilestone = \"M0\"\nowner = \"§39.2\"\nbead = \"BD-226\"\neffect = \"Blocks\"\noutcome = \"Passed\"\narithmetic = \"e2e_skeleton_m0_steps=21/21\"\ncommand = \"cargo run -p xtask -- e2e skeleton-m0\"\nlog_path = \"target/test-logs/skeleton-m0.jsonl\"\n",
        )
        .expect("plant record");
        let c6 = build(&root).expect("build").claims[5].clone();
        assert_eq!(c6.status, Some(VerificationStatus::ContractTested), "{c6:?}");
        assert_eq!(c6.evidence.len(), 1);
    }

    #[test]
    fn missing_gate_record_fails() {
        let root = scratch("missing");
        fs::remove_file(root.join("gate_records/GATE-SCOPE-01.toml")).expect("remove");
        let r = assert_flags(&root, "evidence.missing_file", "gate_records/GATE-SCOPE-01.toml");
        assert!(codes(&r).contains(&"bundle.stale"));
    }

    #[test]
    fn digest_mismatch_fails() {
        let root = scratch("mismatch");
        let p = root.join("gate_records/GATE-LAYER-01.toml");
        let text = fs::read_to_string(&p).expect("read");
        fs::write(&p, text.replace("outcome = \"Passed\"", "outcome = \"Failed\"")).expect("write");
        assert_flags(&root, "evidence.digest_mismatch", "gate_records/GATE-LAYER-01.toml");
        let snap = root.join("data/snapshots/week1/week1_manifest.jsonl");
        let mut bytes = fs::read(&snap).expect("read");
        bytes.push(b'\n');
        fs::write(&snap, bytes).expect("write");
        assert_flags(&root, "evidence.digest_mismatch", "week1_manifest.jsonl");
    }

    #[test]
    fn planted_extra_unreferenced_file_is_flagged() {
        let root = scratch("extra");
        fs::copy(root.join("gate_records/GATE-SUB-01.toml"), root.join("gate_records/GATE-ZZ-PLANTED.toml")).expect("plant");
        assert_flags(&root, "evidence.unreferenced", "gate_records/GATE-ZZ-PLANTED.toml");
        let root = scratch("extra-source");
        fs::write(root.join("data/snapshots/week1/planted.jsonl"), "{}\n").expect("plant");
        assert_flags(&root, "evidence.unreferenced", "data/snapshots/week1/planted.jsonl");
    }

    #[test]
    fn non_m0_records_are_outside_the_m0_bundle() {
        let root = scratch("m1");
        fs::write(root.join("gate_records/GATE-M1-ONLY.toml"), "[gate]\nid = \"GATE-M1-ONLY\"\nmilestone = \"M1\"\noutcome = \"Passed\"\n").expect("plant");
        assert_clean(&root);
    }

    #[test]
    fn hand_promoted_claim_fails_even_with_a_restamped_digest() {
        let root = scratch("promote");
        fs::remove_file(root.join("gate_records/GATE-SCORE-01.toml")).expect("remove");
        let p = root.join(BUNDLE_PATH);
        let mut bundle = build(&root).expect("build");
        fs::write(&p, render(&bundle)).expect("write fresh");
        assert_clean(&root);
        let c1 = &mut bundle.claims[0];
        assert!(c1.status.is_none());
        c1.status = Some(VerificationStatus::ContractTested);
        c1.missing.clear();
        fs::write(&p, render(&bundle)).expect("write");
        let r = verify(&root, BUNDLE_PATH);
        assert!(!codes(&r).contains(&"bundle.meta_digest"), "restamped digest is valid: {:?}", r.violations);
        assert!(codes(&r).contains(&"bundle.stale"), "{:?}", r.violations);
    }

    #[test]
    fn claim_without_evidence_or_with_dangling_evidence_fails() {
        let root = scratch("noevidence");
        let p = root.join(BUNDLE_PATH);
        let mut bundle = build(&root).expect("build");
        let met = bundle.claims.iter().position(|c| c.status.is_some()).expect("a met criterion");
        bundle.claims[met].evidence.clear();
        fs::write(&p, render(&bundle)).expect("write");
        assert_flags(&root, "claim.no_evidence", BUNDLE_PATH);
        bundle.claims[met].evidence = vec!["0".repeat(64)];
        fs::write(&p, render(&bundle)).expect("write");
        assert_flags(&root, "claim.dangling_evidence", BUNDLE_PATH);
    }

    #[test]
    fn banned_wording_in_a_criterion_fails_490() {
        let root = scratch("wording");
        let mut bundle = build(&root).expect("build");
        bundle.claims[1].criterion = "The formats are compliant and audited.".to_owned();
        fs::write(root.join(BUNDLE_PATH), render(&bundle)).expect("write");
        let r = assert_flags(&root, "claim.wording", BUNDLE_PATH);
        let hits = r.violations.iter().filter(|v| v.code == "claim.wording").count();
        assert_eq!(hits, 2, "{:?}", r.violations);
        assert!(r.violations.iter().any(|v| v.detail.contains("FDCARE-REF-490")));
    }

    #[test]
    fn edited_bundle_without_restamp_fails_meta_digest() {
        let root = scratch("digest");
        let p = root.join(BUNDLE_PATH);
        let text = fs::read_to_string(&p).expect("read");
        let first = text.lines().find(|l| l.starts_with("blake3 = ")).expect("a file digest");
        fs::write(&p, text.replacen(first, &format!("blake3 = \"{}\"", "1".repeat(64)), 1)).expect("write");
        let r = assert_flags(&root, "bundle.meta_digest", BUNDLE_PATH);
        assert!(codes(&r).contains(&"evidence.digest_mismatch"));
    }

    #[test]
    fn absent_bundle_fails_with_the_write_command() {
        let root = scratch("absent");
        fs::remove_file(root.join(BUNDLE_PATH)).expect("remove");
        let r = assert_flags(&root, "bundle.missing", BUNDLE_PATH);
        assert!(r.violations[0].detail.contains("evidence-m0 --write"));
    }

    #[test]
    fn frozen_reader_accepts_golden_vectors_and_refuses_malformed_ones() {
        for (name, kind, expect_ok, payload, _) in golden_vectors() {
            let res = validate_payload(&payload, true);
            assert_eq!(res.is_ok(), expect_ok, "{name}: {res:?}");
            if kind == "n_minus_1" {
                assert_eq!(res, Ok(true), "{name} must use the N-1 reader");
                assert!(validate_payload(&payload, false).is_err(), "{name} refused without N-1");
            }
        }
        let typical = golden_vectors().into_iter().find(|v| v.0 == "typical").expect("typical").3;
        let unknown = typical.replacen("milestone = \"M0\"", "milestone = \"M0\"\nextra = 1", 1);
        assert!(validate_payload(&unknown, true).unwrap_err().contains("unknown key"));
    }

    #[test]
    fn golden_file_equals_its_generator() {
        let filed = fs::read_to_string(real_root().join(GOLDEN_PATH)).expect("golden file");
        assert_eq!(filed, golden_toml(), "regenerate with `cargo run -p xtask -- evidence-m0 --golden`");
    }

    #[test]
    fn subcommand_usage_and_exit_codes() {
        let root = scratch("cli");
        let (code, _, err) = execute_evidence_subcommand(&["--bogus".to_owned()], &root);
        assert_eq!((code, err.as_str()), (2, USAGE));
        let (code, out, err) = execute_evidence_subcommand(&[], &root);
        assert_eq!(code, 0, "{err}");
        assert!(out.starts_with("ok: evidence-m0 ("), "{out}");
        assert!(out.contains("criteria=6"), "{out}");
        let log = fs::read_to_string(root.join(LOG_PATH)).expect("log");
        assert!(log.lines().last().expect("summary").contains("\"event\":\"summary\",\"ok\":true"));
        fs::remove_file(root.join("gate_records/GATE-SUB-01.toml")).expect("remove");
        let (code, _, err) = execute_evidence_subcommand(&[], &root);
        assert_eq!(code, 1);
        assert!(err.contains("evidence.missing_file") && err.contains(LOG_PATH), "{err}");
    }
}
