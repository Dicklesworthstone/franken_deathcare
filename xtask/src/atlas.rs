//! `GATE-ATLAS-00` (plan §13.8): `e2e:atlas-skeleton` (BD-043) and `e2e:atlas-gaps` (BD-044).
//!
//! `fdcare-lab --atlas-seed` writes `truth.tsv` from its generating rule before any claim exists,
//! then provisions the synthetic sites in a real Sim ledger and core crossing: 1,000 for the
//! skeleton, and for the census the 168 after which that rule repeats (`e2e:wp-09-m0` takes seven
//! written out by hand instead). This module never asks the
//! atlas code what the answer should be. It checks 10,000 recorded renders and every census row of
//! the compiled `fdcare atlas` verbs against that file, and proves on altered copies that the render
//! check, the OSM lint and the manifest pin each refuse what they are there to refuse.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::rights::assetbase::lint_core_artifact;

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step, parse_json};

pub(crate) const DIR: &str = "atlas";
const WORLD: &str = "sim:W-atlas-skeleton";
const TENANT: &str = "operator-atlas";
const VINTAGE: &str = "synthetic-skeleton-v1";
/// One hour after capture: the short validities of the `Stale` rows have expired.
pub(crate) const OBSERVED: &str = "1700003600";
/// Sites after which the generating rule repeats.
const CYCLE: u64 = 168;
/// Enough sites for every state and jurisdiction of the rule, and a third of the time to read.
const READS: u64 = 56;
/// The size of the gate's skeleton (BD-043).
const NATIONAL: u64 = 1_000;
const RENDERS: u64 = 10_000;
const RENDER_SEED: &str = "43";
const USAGE: &str = "Usage: xtask atlas-fixture <seed|seed-national|seed-places|seed-reads|renders|lint|node-known|node-unknown|neg-naked-number|neg-planted-scenario|neg-osm-id|neg-odbl-value|neg-manifest-byte|gaps|gaps-replay|gaps-state|gaps-access|gaps-every-access|gaps-expired|data-gaps|data-gaps-geo|neg-gaps-row|neg-gaps-cursor|search-state|search-kind|rules|unchanged>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// One declared attribute as the generating rule defined it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Truth {
    pub(crate) jurisdiction: Option<String>,
    pub(crate) state: String,
    pub(crate) access: String,
    pub(crate) source: String,
    pub(crate) planted: String,
}

pub(crate) type TruthTable = BTreeMap<(String, String), Truth>;

pub(crate) fn table<const N: usize>(text: &str, header: &str) -> Result<Vec<[String; N]>, String> {
    let mut lines = text.lines();
    if lines.next() != Some(header) {
        return Err(format!("expected the columns {header:?}"));
    }
    lines
        .enumerate()
        .map(|(index, line)| {
            let fields: Vec<String> = line.split('\t').map(str::to_owned).collect();
            fields
                .try_into()
                .map_err(|_| format!("row {} does not have {N} columns", index + 1))
        })
        .collect()
}

pub(crate) fn read_truth(dir: &Path) -> Result<TruthTable, String> {
    let text = fs::read_to_string(dir.join("truth.tsv")).map_err(|e| format!("truth.tsv: {e}"))?;
    let mut out = BTreeMap::new();
    for [
        site,
        _,
        jurisdiction,
        attribute,
        state,
        access,
        source,
        planted,
    ] in table::<8>(
        &text,
        "site\tkind\tjurisdiction\tattribute\tstate\taccess\tsource\tplanted",
    )? {
        let row = Truth {
            jurisdiction: (jurisdiction != "-").then_some(jurisdiction),
            state,
            access,
            source,
            planted,
        };
        if out.insert((site, attribute), row).is_some() {
            return Err("truth.tsv declares an attribute twice".into());
        }
    }
    if out.is_empty() {
        return Err("truth.tsv declares nothing".into());
    }
    Ok(out)
}

/// Site to kind and jurisdiction, as the generating rule defined them.
pub(crate) fn read_sites(dir: &Path) -> Result<BTreeMap<String, (String, String)>, String> {
    let text = fs::read_to_string(dir.join("truth.tsv")).map_err(|e| format!("truth.tsv: {e}"))?;
    let rows = table::<8>(
        &text,
        "site\tkind\tjurisdiction\tattribute\tstate\taccess\tsource\tplanted",
    )?;
    Ok(rows
        .into_iter()
        .map(|[site, kind, jurisdiction, ..]| (site, (kind, jurisdiction)))
        .collect())
}

/// Exact findings over a set of recorded renders. Every counter except the first four and
/// `scenario_renders` must be zero.
#[derive(Debug, Default, PartialEq, Eq)]
struct RenderAudit {
    renders: u64,
    known: u64,
    non_known: u64,
    states: BTreeSet<String>,
    /// A number on an attribute whose state supports none, or a point where only an interval holds.
    naked: u64,
    /// A known value that differs from the generating rule.
    wrong_value: u64,
    wrong_state: u64,
    wrong_access: u64,
    /// A scalar read that answered where it must refuse 700, or refused where a value exists.
    wrong_scalar: u64,
    undeclared: u64,
    /// Renders of an attribute that carries a planted scenario value: the leak check's exposure.
    scenario_renders: u64,
    /// A planted scenario value shown where neither a known nor an estimated value stands.
    scenario_leaks: u64,
    /// One `{render, site, attribute, state, form, verdict}` per render, in render order.
    verdicts: Vec<JsonValue>,
}

impl RenderAudit {
    fn defects(&self) -> u64 {
        self.naked
            + self.wrong_value
            + self.wrong_state
            + self.wrong_access
            + self.wrong_scalar
            + self.undeclared
    }
}

fn fault(failed: bool, counter: &mut u64, faults: &mut Vec<&'static str>, name: &'static str) {
    if failed {
        *counter += 1;
        faults.push(name);
    }
}

/// `planted` names the sites whose capacity carries a scenario overlay.
fn audit_renders(
    truth: &TruthTable,
    text: &str,
    planted: &BTreeSet<String>,
) -> Result<RenderAudit, String> {
    let digits = |text: &str| text.bytes().any(|byte| byte.is_ascii_digit());
    let mut audit = RenderAudit::default();
    for (
        index,
        [
            render,
            site,
            attribute,
            state,
            access,
            form,
            rendered,
            scalar,
        ],
    ) in table::<8>(
        text,
        "render\tsite\tattribute\tstate\taccess\tform\trendered\tscalar",
    )?
    .into_iter()
    .enumerate()
    {
        if render != index.to_string() {
            return Err(format!("render {index} is missing or out of order"));
        }
        audit.renders += 1;
        audit.states.insert(state.clone());
        let mut faults = Vec::new();
        if attribute == "capacity" && planted.contains(&site) {
            audit.scenario_renders += 1;
        }
        // Planted scenario values start at 777,000; only a known or estimated value may show them.
        fault(
            state != "Known"
                && state != "Estimated"
                && [&form, &rendered, &scalar]
                    .iter()
                    .any(|field| field.contains("777")),
            &mut audit.scenario_leaks,
            &mut faults,
            "scenario_leak",
        );
        if let Some(row) = truth.get(&(site.clone(), attribute.clone())) {
            fault(state != row.state, &mut audit.wrong_state, &mut faults, "wrong_state");
            fault(access != row.access, &mut audit.wrong_access, &mut faults, "wrong_access");
            let category = row.planted.contains(':');
            if row.state == "Known" {
                audit.known += 1;
                let expected_form = if category { "category" } else { "point" };
                fault(
                    form != expected_form || rendered != row.planted,
                    &mut audit.wrong_value,
                    &mut faults,
                    "wrong_value",
                );
                let expected = if category {
                    "refused:700"
                } else {
                    row.planted.as_str()
                };
                fault(scalar != expected, &mut audit.wrong_scalar, &mut faults, "wrong_scalar");
            } else {
                audit.non_known += 1;
                fault(
                    scalar != "refused:700",
                    &mut audit.wrong_scalar,
                    &mut faults,
                    "wrong_scalar",
                );
                let naked = if row.state == "Estimated" {
                    // An estimate may show its interval, never a point inside it.
                    form != "interval" || rendered != row.planted
                } else {
                    form != "state" || digits(&rendered)
                };
                fault(
                    naked || digits(&scalar.replace("refused:700", "")),
                    &mut audit.naked,
                    &mut faults,
                    "naked",
                );
            }
        } else {
            fault(true, &mut audit.undeclared, &mut faults, "undeclared");
        }
        let verdict = if faults.is_empty() {
            "pass".to_owned()
        } else {
            faults.join("+")
        };
        audit.verdicts.push(JsonValue::Object(BTreeMap::from([
            ("render".to_owned(), JsonValue::Int(index as i128)),
            ("site".to_owned(), JsonValue::Str(site)),
            ("attribute".to_owned(), JsonValue::Str(attribute)),
            ("state".to_owned(), JsonValue::Str(state)),
            ("form".to_owned(), JsonValue::Str(form)),
            ("verdict".to_owned(), JsonValue::Str(verdict)),
        ])));
    }
    Ok(audit)
}

/// The sites whose capacity carries a planted overlay, and the paired views whose factual half
/// showed anything but the factual state.
fn audit_scenarios(
    truth: &TruthTable,
    scenarios: &str,
) -> Result<(BTreeSet<String>, u64), String> {
    let mut leaks = 0;
    let mut sites = BTreeSet::new();
    let rows = table::<5>(
        scenarios,
        "site\tfactual_form\tfactual\tscenario_form\tscenario",
    )?;
    for (position, [site, factual_form, factual, form, scenario]) in rows.into_iter().enumerate() {
        let planted = 777_000 + position;
        let row = truth
            .get(&(site.clone(), "capacity".to_owned()))
            .ok_or("a scenario names an undeclared attribute")?;
        if row.state != "Unknown"
            || form != "interval"
            || scenario != format!("{planted}..{planted}.5")
        {
            return Err(format!(
                "scenario {position} is not the value that was planted"
            ));
        }
        leaks += u64::from(factual_form != "state" || factual != "Unknown");
        sites.insert(site);
    }
    Ok((sites, leaks))
}

/// `all` prints every render's verdict, not only the failed ones: the gate's own step does, so its
/// log names each of the 10,000.
fn render_report(
    truth: &TruthTable,
    scenarios: &str,
    renders: &str,
    all: bool,
) -> Result<(bool, String), String> {
    let (planted, paired_leaks) = audit_scenarios(truth, scenarios)?;
    let audit = audit_renders(truth, renders, &planted)?;
    let leaks = paired_leaks + audit.scenario_leaks;
    // An empty or one-sided sample proves nothing, so coverage is part of the verdict: every
    // state, the full count, and renders of the attributes that carry a planted value.
    let covered = audit.renders == RENDERS
        && audit.states.len() == 5
        && !planted.is_empty()
        && audit.scenario_renders > 0;
    let ok = covered && audit.defects() == 0 && leaks == 0;
    let failed: Vec<JsonValue> = audit
        .verdicts
        .iter()
        .filter(|verdict| {
            !matches!(verdict, JsonValue::Object(fields)
                if fields.get("verdict") == Some(&JsonValue::str("pass")))
        })
        .cloned()
        .collect();
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"gate\":\"GATE-ATLAS-00\",\"renders\":{},\"known\":{},\"non_known\":{},\"states_seen\":{},\"naked_numbers\":{},\"wrong_values\":{},\"wrong_states\":{},\"wrong_access\":{},\"wrong_scalars\":{},\"undeclared\":{},\"scenarios\":{},\"scenario_renders\":{},\"scenario_leaks\":{leaks},\"failed\":{},\"verdicts\":{}}}\n",
            audit.renders,
            audit.known,
            audit.non_known,
            audit.states.len(),
            audit.naked,
            audit.wrong_value,
            audit.wrong_state,
            audit.wrong_access,
            audit.wrong_scalar,
            audit.undeclared,
            planted.len(),
            audit.scenario_renders,
            JsonValue::Array(failed).to_canonical_json(),
            JsonValue::Array(if all { audit.verdicts } else { Vec::new() }).to_canonical_json(),
        ),
    ))
}

fn files_under(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut pending = vec![root.to_path_buf()];
    let mut files = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(err)?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// `INV-ATLAS-4` over every published core artifact, and a positive control for each refusal. The
/// third file of an artifact, its lineage node, is digests and roles in binary.
fn lint(dir: &Path) -> Result<String, String> {
    let mut files = files_under(&dir.join("artifacts/core/manifests"))?;
    files.extend(files_under(&dir.join("artifacts/core/csv"))?);
    let mut bytes = 0;
    for path in &files {
        let content = fs::read(path).map_err(err)?;
        lint_core_artifact(&content).map_err(|e| format!("{}: {e}", path.display()))?;
        bytes += content.len();
    }
    if files.len() != 2 {
        return Err(format!(
            "expected one core manifest and one CSV, found {}",
            files.len()
        ));
    }
    let refusal = |text: &str| {
        lint_core_artifact(text.as_bytes())
            .err()
            .map_or(0, |e| e.code())
    };
    Ok(format!(
        "{{\"ok\":true,\"invariant\":\"INV-ATLAS-4\",\"artifacts\":{},\"bytes\":{bytes},\"violations\":0,\"control_osm_id\":{},\"control_osm_path\":{},\"control_odbl\":{}}}\n",
        files.len(),
        refusal("attribute,SiteId:1,,,,osm_id"),
        refusal("node/42"),
        refusal("source,OpenStreetMap"),
    ))
}

fn tree_digest(root: &Path) -> Result<String, String> {
    let mut preimage = Vec::new();
    for path in files_under(root)? {
        let bytes = fs::read(&path).map_err(err)?;
        preimage.extend_from_slice(
            path.strip_prefix(root)
                .map_err(err)?
                .to_string_lossy()
                .as_bytes(),
        );
        preimage.push(0);
        preimage.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        preimage.extend_from_slice(&bytes);
    }
    Ok(Digest32::blake3(&preimage).to_hex())
}

fn lab(repo_root: &Path, args: &[&std::ffi::OsStr]) -> Result<(i32, String, String), String> {
    let out = Command::new(crate::m0_reads::lab_binary(repo_root)?)
        .env_clear()
        .args(args)
        .output()
        .map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

/// What the program printed, and its exit status.
pub(crate) fn answer(command: &mut Command) -> Result<(i32, String, String), String> {
    let out = command.output().map_err(err)?;
    Ok((
        out.status.code().unwrap_or(5),
        String::from_utf8(out.stdout).map_err(err)?,
        String::from_utf8(out.stderr).map_err(err)?,
    ))
}

pub(crate) struct Reader<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir: PathBuf,
    pub(crate) binary: &'a Path,
}

impl Reader<'_> {
    /// The compiled program over the seeded partition and atlas. A caller sets a variable again to
    /// have it read something else.
    pub(crate) fn command(&self, args: &[&str], epoch: &str) -> Result<Command, String> {
        let manifest = fs::read_to_string(self.dir.join("manifest.txt")).map_err(err)?;
        let binary = self.binary.canonicalize().map_err(err)?;
        if binary.file_stem().and_then(|stem| stem.to_str()) != Some("fdcare") {
            return Err("refusing to invoke a binary other than fdcare".into());
        }
        let mut command = Command::new(binary);
        command
            .env_clear()
            .current_dir(self.root)
            .args(args)
            .arg("--json")
            .env("FDCARE_WORLD", WORLD)
            .env("FDCARE_WORLD_CATALOG", self.dir.join("catalog.toml"))
            .env("FDCARE_STORE_ROOT", self.dir.join("ledger"))
            .env("FDCARE_STORE_KEYS", self.dir.join("keys.toml"))
            .env("FDCARE_TENANT", TENANT)
            .env("FDCARE_TRACE_LOG", self.dir.join("fdcare-trace.jsonl"))
            .envs([crate::e2e::run::TRACE_KEY])
            .env("FDCARE_ATLAS_ROOT", self.dir.join("artifacts"))
            .env("FDCARE_ATLAS_MANIFEST", manifest.trim())
            .env("FDCARE_ATLAS_VINTAGE", VINTAGE)
            .env("FDCARE_ATLAS_SOURCES", self.dir.join("sources.jsonl"))
            .env(
                "FDCARE_ATLAS_ODBL_SOURCES",
                self.dir.join("odbl-sources.jsonl"),
            )
            .env("SOURCE_DATE_EPOCH", epoch);
        Ok(command)
    }

    pub(crate) fn call(
        &self,
        args: &[&str],
        epoch: &str,
        artifacts: &Path,
        manifest: &str,
    ) -> Result<(i32, String, String), String> {
        let mut command = self.command(args, epoch)?;
        command
            .env("FDCARE_ATLAS_ROOT", artifacts)
            .env("FDCARE_ATLAS_MANIFEST", manifest);
        answer(&mut command)
    }

    pub(crate) fn read(&self, args: &[&str], epoch: &str) -> Result<(i32, String, String), String> {
        answer(&mut self.command(args, epoch)?)
    }

    /// Follow every page of one census query and return its raw pages, rows and census digest.
    fn census(&self, filter: &[&str], epoch: &str) -> Result<Census, String> {
        self.pages(&["atlas", "gaps"], &["data", "atlas"], filter, epoch)
    }

    /// `data gaps` reads the same census under its own names.
    fn data_gaps(&self, filter: &[&str]) -> Result<Census, String> {
        let within = ["data", "sources", "knowledge_coverage"];
        self.pages(&["data", "gaps"], &within, filter, OBSERVED)
    }

    /// Follow every page of `verb`, which keeps its census under `within`.
    fn pages(
        &self,
        verb: &[&str],
        within: &[&str],
        filter: &[&str],
        epoch: &str,
    ) -> Result<Census, String> {
        let mut out = Census::default();
        let mut cursor: Option<String> = None;
        loop {
            let mut args = verb.to_vec();
            args.extend(["--limit", "7"]);
            args.extend_from_slice(filter);
            if let Some(cursor) = &cursor {
                args.extend_from_slice(&["--cursor", cursor]);
            }
            let (exit, stdout, stderr) = self.read(&args, epoch)?;
            if exit != 0 {
                return Err(format!("{args:?} exited {exit}: {stdout}{stderr}"));
            }
            let page = parse_json(stdout.trim()).map_err(err)?;
            let census = at(&page, within).ok_or("a page has no census")?;
            let digest = text(census, &["census_digest"])?;
            if out.pages.is_empty() {
                out.digest = digest;
            } else if out.digest != digest {
                return Err("the census changed between two pages of one read".into());
            }
            out.rows.extend(
                at(census, &["rows"])
                    .and_then(JsonValue::as_array)
                    .ok_or("a census page has no rows")?
                    .iter()
                    .cloned(),
            );
            out.pages.push(stdout);
            if out.pages.len() > 100 {
                return Err("the census never ends".into());
            }
            cursor = at(&page, &["page", "next_cursor"])
                .and_then(JsonValue::as_str)
                .map(str::to_owned);
            if cursor.is_none() {
                return Ok(out);
            }
        }
    }
}

impl Reader<'_> {
    /// Every site that `atlas search` lists for `filter`, page by page, against the sites `wanted`
    /// of the generating rule.
    fn search(
        &self,
        filter: [&str; 2],
        wanted: impl Fn(&(String, String)) -> bool,
    ) -> Result<(bool, String), String> {
        let expected: Vec<String> = read_sites(&self.dir)?
            .into_iter()
            .filter(|(_, site)| wanted(site))
            .map(|(id, _)| id)
            .collect();
        let mut listed = Vec::new();
        let mut pages = 0;
        let mut cursor: Option<String> = None;
        loop {
            let mut args = vec!["atlas", "search", "--limit", "7"];
            args.extend(filter);
            if let Some(cursor) = &cursor {
                args.extend(["--cursor", cursor]);
            }
            let (exit, stdout, stderr) = self.read(&args, OBSERVED)?;
            if exit != 0 {
                return Err(format!("{args:?} exited {exit}: {stdout}{stderr}"));
            }
            let page = parse_json(stdout.trim()).map_err(err)?;
            for row in at(&page, &["data", "atlas", "rows"])
                .and_then(JsonValue::as_array)
                .ok_or("a search page has no rows")?
            {
                listed.push(text(row, &["node", "site_id"])?);
            }
            pages += 1;
            cursor = at(&page, &["page", "next_cursor"])
                .and_then(JsonValue::as_str)
                .map(str::to_owned);
            if cursor.is_none() {
                break;
            }
            if pages > 100 {
                return Err("the search never ends".into());
            }
        }
        let count = listed.len();
        listed.sort();
        let same = !expected.is_empty() && listed == expected;
        Ok((
            same,
            format!(
                "{{\"ok\":{same},\"expected\":{},\"listed\":{count},\"pages\":{pages},\"same_sites\":{same}}}\n",
                expected.len()
            ),
        ))
    }
}

#[derive(Default)]
struct Census {
    pages: Vec<String>,
    rows: Vec<JsonValue>,
    digest: String,
}

pub(crate) fn at<'a>(value: &'a JsonValue, path: &[&str]) -> Option<&'a JsonValue> {
    path.iter().try_fold(value, |value, key| {
        value.as_object().and_then(|object| object.get(*key))
    })
}

pub(crate) fn text(value: &JsonValue, path: &[&str]) -> Result<String, String> {
    at(value, path)
        .and_then(JsonValue::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("missing {}", path.join(".")))
}

pub(crate) fn number(value: &JsonValue, path: &[&str]) -> Result<u64, String> {
    text(value, path)?
        .parse()
        .map_err(|_| format!("{} is not a count", path.join(".")))
}

/// Counts of one jurisdiction and attribute, keyed by state and by catalog access.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Cell {
    states: BTreeMap<String, u64>,
    access: BTreeMap<String, u64>,
}

type Cells = BTreeMap<(Option<String>, String), Cell>;

pub(crate) const STATES: [(&str, &str); 9] = [
    ("known", "Known"),
    ("estimated", "Estimated"),
    ("unknown", "Unknown"),
    ("conflicted", "Conflicted"),
    ("stale", "Stale"),
    ("not_observable", "NotObservable"),
    ("redacted", "Redacted"),
    ("indeterminate", "Indeterminate"),
    ("not_applicable", "NotApplicable"),
];

/// Every value `--access` takes. A forbidden source is asked for by its policy.
const ACCESS: [&str; 9] = [
    "BulkDownload",
    "PublicIndividualDocument",
    "PublicOnRequest",
    "OperatorControlled",
    "Licensed",
    "RestrictedPartner",
    "NotCollected",
    "UnknownAvailability",
    "Forbidden:synthetic-policy",
];

/// The second census: count the generating rule's rows directly.
/// `expired` means the observation instant lies past every validity window.
fn expected_census(truth: &TruthTable, expired: bool) -> Cells {
    let mut cells = Cells::new();
    for ((_, attribute), row) in truth {
        let state = match row.state.as_str() {
            "Known" | "Estimated" if expired => "Stale",
            state => state,
        };
        let jurisdiction = row.jurisdiction.clone().filter(|_| !expired);
        let cell = cells.entry((jurisdiction, attribute.clone())).or_default();
        *cell.states.entry(state.to_owned()).or_default() += 1;
        if state != "Known" {
            *cell.access.entry(row.access.clone()).or_default() += 1;
        }
    }
    cells
}

fn printed_census(rows: &[JsonValue]) -> Result<Cells, String> {
    let mut cells = Cells::new();
    for row in rows {
        let jurisdiction = at(row, &["jurisdiction"])
            .and_then(JsonValue::as_str)
            .map(str::to_owned);
        let mut cell = Cell::default();
        for (field, state) in STATES {
            let count = number(row, &["counts", field])?;
            if count != 0 {
                cell.states.insert(state.to_owned(), count);
            }
        }
        let total: u64 = cell.states.values().sum();
        let known = cell.states.get("Known").copied().unwrap_or(0);
        for access in at(row, &["by_access"])
            .and_then(JsonValue::as_array)
            .ok_or("no by_access")?
        {
            cell.access
                .insert(text(access, &["access"])?, number(access, &["count"])?);
        }
        if number(row, &["total"])? != total
            || cell.access.values().sum::<u64>() != total - known
            || number(row, &["unknown_fraction", "denominator"])? != total
            || number(row, &["unknown_fraction", "numerator"])?
                != cell.states.get("Unknown").copied().unwrap_or(0)
            || number(row, &["decision_linked"])? != 0
        {
            return Err("a census row does not conserve its own counts".into());
        }
        if cells
            .insert((jurisdiction, text(row, &["attribute"])?), cell)
            .is_some()
        {
            return Err("the census prints a cell twice".into());
        }
    }
    Ok(cells)
}

fn differing_cells(expected: &Cells, printed: &Cells) -> usize {
    expected
        .keys()
        .chain(printed.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|key| expected.get(*key) != printed.get(*key))
        .count()
}

fn census_report(expected: &Cells, census: &Census) -> Result<(bool, String), String> {
    let printed = printed_census(&census.rows)?;
    let differing = differing_cells(expected, &printed);
    let count = |cells: &Cells| {
        cells
            .values()
            .flat_map(|cell| cell.states.values())
            .sum::<u64>()
    };
    let ok = differing == 0 && !printed.is_empty();
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"cells\":{},\"expected_cells\":{},\"attributes_counted\":{},\"expected_attributes\":{},\"differing_cells\":{differing},\"pages\":{},\"census_digest\":\"{}\"}}\n",
            printed.len(),
            expected.len(),
            count(&printed),
            count(expected),
            census.pages.len(),
            census.digest,
        ),
    ))
}

/// `atlas gaps --access` for every state there is, against the generating rule. A state no source of
/// the skeleton has lists nothing, and `Forbidden` is one of them: no such source enters an atlas.
fn every_access(reader: &Reader<'_>) -> Result<(bool, String), String> {
    let expected = expected_census(&read_truth(&reader.dir)?, false);
    let (mut differing, mut listed, mut empty) = (0, 0, Vec::new());
    for state in ACCESS {
        let printed = printed_census(&reader.census(&["--access", state], OBSERVED)?.rows)?;
        let mut wanted = expected.clone();
        wanted.retain(|_, cell| cell.access.contains_key(state));
        differing += differing_cells(&wanted, &printed);
        listed += printed.len();
        if printed.is_empty() {
            empty.push(format!("\"{state}\""));
        }
    }
    let ok = differing == 0 && listed != 0;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"states\":{},\"rows_listed\":{listed},\"differing_cells\":{differing},\"without_rows\":[{}]}}\n",
            ACCESS.len(),
            empty.join(","),
        ),
    ))
}

/// A copy of the published crossing with one CSV token replaced and every digest rehashed, so only
/// the content rules can refuse it. The original tree is not touched.
fn forge(dir: &Path, case: &str, token: &str) -> Result<(PathBuf, String), String> {
    let manifest = fs::read_to_string(dir.join("manifest.txt")).map_err(err)?;
    let source = dir
        .join("artifacts/core/manifests")
        .join(format!("{}.json", manifest.trim()));
    let manifest_text = fs::read_to_string(source).map_err(err)?;
    let content = text(
        &parse_json(manifest_text.trim()).map_err(err)?,
        &["content_blake3"],
    )?;
    let csv = fs::read_to_string(
        dir.join("artifacts/core/csv")
            .join(format!("{content}.csv")),
    )
    .map_err(err)?;
    let forged_csv = csv.replacen(",synthetic-atlas-2-01-v1\n", &format!(",{token}\n"), 1);
    if forged_csv == csv {
        return Err("the crossing has no token to replace".into());
    }
    let forged_content = Digest32::blake3(forged_csv.as_bytes()).to_hex();
    let forged_manifest = manifest_text.replace(&content, &forged_content);
    let forged_pin = Digest32::blake3(forged_manifest.as_bytes()).to_hex();
    let root = dir.join("forged").join(case);
    fs::create_dir_all(root.join("core/manifests")).map_err(err)?;
    fs::create_dir_all(root.join("core/csv")).map_err(err)?;
    fs::write(
        root.join("core/manifests")
            .join(format!("{forged_pin}.json")),
        forged_manifest,
    )
    .map_err(err)?;
    fs::write(
        root.join("core/csv").join(format!("{forged_content}.csv")),
        forged_csv,
    )
    .map_err(err)?;
    Ok((root, forged_pin))
}

pub(crate) fn verdict(result: (bool, String)) -> (i32, String, String) {
    (i32::from(!result.0) * 8, result.1, String::new())
}

/// The first render of a given state, with its form and value replaced by `value`.
fn changed_render(renders: &str, state: &str, value: &str) -> Result<String, String> {
    let mut planted = false;
    let mut out = String::new();
    for line in renders.lines() {
        let mut fields: Vec<&str> = line.split('\t').collect();
        if !planted && fields.len() == 8 && fields[3] == state {
            fields[5] = "point";
            fields[6] = value;
            planted = true;
        }
        out.push_str(&fields.join("\t"));
        out.push('\n');
    }
    planted
        .then_some(out)
        .ok_or_else(|| format!("no {state} render to alter"))
}

fn run(
    phase: &str,
    root: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Result<(i32, String, String), String> {
    let dir = root.join(DIR);
    let registries = repo_root.join("registries");
    let file = |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"));
    match phase {
        "seed" | "seed-national" | "seed-places" | "seed-reads" => {
            let sites = match phase {
                "seed" => CYCLE.to_string(),
                "seed-national" => NATIONAL.to_string(),
                "seed-reads" => READS.to_string(),
                _ => "places".to_owned(),
            };
            let out = lab(
                repo_root,
                &[
                    "--atlas-seed".as_ref(),
                    dir.as_os_str(),
                    registries.as_os_str(),
                    sites.as_ref(),
                ],
            )?;
            if out.0 == 0 {
                fs::write(
                    dir.join("ledger-digest.txt"),
                    tree_digest(&dir.join("ledger"))?,
                )
                .map_err(err)?;
                fs::write(
                    dir.join("artifact-digest.txt"),
                    tree_digest(&dir.join("artifacts"))?,
                )
                .map_err(err)?;
            }
            return Ok(out);
        }
        "renders" => {
            let count = RENDERS.to_string();
            let out = lab(
                repo_root,
                &[
                    "--atlas-renders".as_ref(),
                    dir.as_os_str(),
                    registries.as_os_str(),
                    count.as_ref(),
                    RENDER_SEED.as_ref(),
                ],
            )?;
            if out.0 != 0 {
                return Ok(out);
            }
            return render_report(
                &read_truth(&dir)?,
                &file("scenarios.tsv")?,
                &file("renders.tsv")?,
                true,
            )
            .map(verdict);
        }
        "lint" => return lint(&dir).map(|out| (0, out, String::new())),
        "neg-naked-number" => {
            // The auditor must notice one leaked number among 10,000 renders.
            let altered = changed_render(&file("renders.tsv")?, "NotObservable", "7000003")?;
            return render_report(&read_truth(&dir)?, &file("scenarios.tsv")?, &altered, false)
                .map(verdict);
        }
        "neg-planted-scenario" => {
            let altered = changed_render(&file("renders.tsv")?, "Unknown", "777000")?;
            return render_report(&read_truth(&dir)?, &file("scenarios.tsv")?, &altered, false)
                .map(verdict);
        }
        "unchanged" => {
            let same = |name: &str, tree: &str| -> Result<bool, String> {
                Ok(file(name)? == tree_digest(&dir.join(tree))?)
            };
            let ledger = same("ledger-digest.txt", "ledger")?;
            let artifacts = same("artifact-digest.txt", "artifacts")?;
            let ok = ledger && artifacts;
            return Ok(verdict((
                ok,
                format!(
                    "{{\"ok\":{ok},\"ledger_unchanged\":{ledger},\"artifacts_unchanged\":{artifacts}}}\n"
                ),
            )));
        }
        _ => {}
    }
    let reader = Reader {
        root,
        dir: dir.clone(),
        binary: fdcare_bin.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?,
    };
    // A day past the one-year validity, every known and estimated value has expired.
    let expired = "1731622400";
    match phase {
        "node-known" => reader.read(
            &["atlas", "node", "show", "S-1", "--attr", "capacity"],
            OBSERVED,
        ),
        "node-unknown" => {
            let out = reader.read(
                &["atlas", "node", "show", "S-2", "--attr", "capacity"],
                OBSERVED,
            )?;
            if ["3000001", "9000001"]
                .iter()
                .any(|number| out.1.contains(number))
            {
                return Err("an unknown capacity printed its unsupported bounds".into());
            }
            Ok(out)
        }
        "neg-osm-id" | "neg-odbl-value" => {
            let token = if phase == "neg-osm-id" {
                "osm_id-42"
            } else {
                "openstreetmap-v1"
            };
            let (artifacts, pin) = forge(&dir, phase, token)?;
            reader.call(&["atlas", "gaps"], OBSERVED, &artifacts, &pin)
        }
        "neg-manifest-byte" => {
            let manifest = file("manifest.txt")?;
            let (artifacts, _) = forge(&dir, phase, "synthetic-atlas-2-01-v2")?;
            let path = dir
                .join("artifacts/core/manifests")
                .join(format!("{}.json", manifest.trim()));
            let altered = fs::read_to_string(path).map_err(err)?.replacen(
                "\"version\":1",
                "\"version\":2",
                1,
            );
            fs::write(
                artifacts
                    .join("core/manifests")
                    .join(format!("{}.json", manifest.trim())),
                altered,
            )
            .map_err(err)?;
            reader.call(&["atlas", "gaps"], OBSERVED, &artifacts, manifest.trim())
        }
        "gaps" => {
            let census = reader.census(&[], OBSERVED)?;
            fs::write(dir.join("census.jsonl"), census.pages.concat()).map_err(err)?;
            census_report(&expected_census(&read_truth(&dir)?, false), &census).map(verdict)
        }
        "gaps-replay" => {
            let before = file("census.jsonl")?;
            let census = reader.census(&[], OBSERVED)?;
            let same = before == census.pages.concat();
            Ok(verdict((
                same,
                format!(
                    "{{\"ok\":{same},\"byte_identical\":{same},\"bytes\":{},\"census_digest\":\"{}\"}}\n",
                    before.len(),
                    census.digest
                ),
            )))
        }
        "gaps-state" => {
            let mut expected = expected_census(&read_truth(&dir)?, false);
            expected.retain(|(jurisdiction, attribute), _| {
                jurisdiction.as_deref() == Some("US-TX") && attribute == "capacity"
            });
            let census = reader.census(&["--state", "US-TX", "--attr", "capacity"], OBSERVED)?;
            census_report(&expected, &census).map(verdict)
        }
        "data-gaps" => {
            let census = reader.data_gaps(&[])?;
            census_report(&expected_census(&read_truth(&dir)?, false), &census).map(verdict)
        }
        "data-gaps-geo" => {
            let mut expected = expected_census(&read_truth(&dir)?, false);
            expected.retain(|(jurisdiction, _), _| jurisdiction.as_deref() == Some("CA-ON"));
            let census = reader.data_gaps(&["--geo", "CA-ON"])?;
            census_report(&expected, &census).map(verdict)
        }
        "gaps-access" => {
            let mut expected = expected_census(&read_truth(&dir)?, false);
            expected.retain(|_, cell| cell.access.contains_key("PublicOnRequest"));
            let census = reader.census(&["--access", "PublicOnRequest"], OBSERVED)?;
            census_report(&expected, &census).map(verdict)
        }
        "gaps-every-access" => every_access(&reader).map(verdict),
        "gaps-expired" => {
            let census = reader.census(&[], expired)?;
            if file("census.jsonl")?.contains(&census.digest) {
                return Err("expiry did not change the census digest".into());
            }
            census_report(&expected_census(&read_truth(&dir)?, true), &census).map(verdict)
        }
        "neg-gaps-row" => {
            // One attribute moved between states: the comparison must name exactly one cell.
            let mut truth = read_truth(&dir)?;
            let row = truth
                .values_mut()
                .find(|row| row.state == "Unknown")
                .ok_or("the skeleton has no unknown attribute")?;
            row.state = "NotObservable".into();
            census_report(
                &expected_census(&truth, false),
                &reader.census(&[], OBSERVED)?,
            )
            .map(verdict)
        }
        "neg-gaps-cursor" => {
            let first = reader.read(&["atlas", "gaps", "--limit", "1"], OBSERVED)?;
            let page = parse_json(first.1.trim()).map_err(err)?;
            let cursor = text(&page, &["page", "next_cursor"])?;
            reader.read(
                &["atlas", "gaps", "--state", "US-TX", "--cursor", &cursor],
                OBSERVED,
            )
        }
        "search-state" => reader
            .search(["--state", "US-TX"], |(_, jurisdiction)| {
                jurisdiction == "US-TX"
            })
            .map(verdict),
        "search-kind" => reader
            .search(["--kind", "Crematory"], |(kind, _)| kind == "Crematory")
            .map(verdict),
        "rules" => reader.read(&["atlas", "rules", "list"], OBSERVED),
        _ => Ok((
            2,
            String::new(),
            format!("FDCARE-REF-346: unknown phase '{phase}'\n{USAGE}"),
        )),
    }
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> (i32, String, String) {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root, fdcare_bin))
        .unwrap_or_else(|e| (5, String::new(), format!("atlas fixture failed: {e}\n")))
}

/// CLI entry point for `xtask atlas-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> (i32, String, String) {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/atlas-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("atlas fixture sandbox: {e}\n"));
    }
    let fdcare = std::env::var_os("FDCARE_BIN")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

fn step(phase: &str, expect: Expect, paths: &[(&str, JsonValue)]) -> Step {
    let expect = paths
        .iter()
        .try_fold(expect, |expect, (path, value)| {
            expect.with_json_path(path, value.clone())
        })
        .expect("atlas expectation");
    Step::new(
        phase,
        vec!["xtask".into(), "atlas-fixture".into(), phase.into()],
        expect,
    )
}

fn refuse(phase: &str, exit: i32, code: u16) -> Step {
    step(
        phase,
        Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code)),
        &[("/status", JsonValue::str("refused"))],
    )
}

fn seed_step(phase: &str, sites: u64) -> Step {
    step(
        phase,
        Expect::ok(),
        &[
            ("/ok", JsonValue::Bool(true)),
            ("/provenance", JsonValue::str("Sim")),
            ("/world", JsonValue::str(WORLD)),
            ("/sites", JsonValue::Int(sites.into())),
            ("/sources", JsonValue::Int(3)),
            ("/lane", JsonValue::str("CoreT0T1")),
        ],
    )
}

fn unchanged_step() -> Step {
    step(
        "unchanged",
        Expect::ok(),
        &[
            ("/ledger_unchanged", JsonValue::Bool(true)),
            ("/artifacts_unchanged", JsonValue::Bool(true)),
        ],
    )
}

/// `e2e:atlas-skeleton`: the skeleton clauses of `GATE-ATLAS-00`.
#[must_use]
pub fn skeleton_script() -> Script {
    let zero = || JsonValue::Int(0);
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    Script {
        name: "atlas-skeleton".to_owned(),
        description: "GATE-ATLAS-00 skeleton: 1,000 synthetic sites load through the shipped reader; 10,000 seeded renders are checked against the generating rule for naked numbers, access states and scenario leaks; INV-ATLAS-4 holds on every core artifact and refuses planted OSM identifiers, ODbL values and a changed manifest".to_owned(),
        world_id: "sim-atlas-skeleton-001".to_owned(),
        seed: 43,
        steps: vec![
            seed_step("seed-national", NATIONAL),
            step(
                "renders",
                Expect::ok(),
                &[
                    ("/ok", yes()),
                    ("/renders", JsonValue::Int(RENDERS.into())),
                    ("/states_seen", JsonValue::Int(5)),
                    ("/naked_numbers", zero()),
                    ("/wrong_values", zero()),
                    ("/wrong_states", zero()),
                    ("/wrong_access", zero()),
                    ("/wrong_scalars", zero()),
                    ("/undeclared", zero()),
                    ("/scenarios", JsonValue::Int(40)),
                    ("/scenario_leaks", zero()),
                    ("/failed", JsonValue::Array(Vec::new())),
                    ("/verdicts/9999/verdict", JsonValue::str("pass")),
                ],
            ),
            step(
                "neg-naked-number",
                Expect::ok().with_exit(8),
                &[
                    ("/ok", no()),
                    ("/naked_numbers", JsonValue::Int(1)),
                    ("/scenario_leaks", zero()),
                    ("/failed/0/state", JsonValue::str("NotObservable")),
                    ("/failed/0/verdict", JsonValue::str("naked")),
                ],
            ),
            step(
                "neg-planted-scenario",
                Expect::ok().with_exit(8),
                &[
                    ("/ok", no()),
                    ("/naked_numbers", JsonValue::Int(1)),
                    ("/scenario_leaks", JsonValue::Int(1)),
                    ("/failed/0/state", JsonValue::str("Unknown")),
                    ("/failed/0/verdict", JsonValue::str("scenario_leak+naked")),
                ],
            ),
            step(
                "lint",
                Expect::ok(),
                &[
                    ("/ok", yes()),
                    ("/artifacts", JsonValue::Int(2)),
                    ("/violations", zero()),
                    ("/control_osm_id", JsonValue::Int(254)),
                    ("/control_osm_path", JsonValue::Int(254)),
                    ("/control_odbl", JsonValue::Int(253)),
                ],
            ),
            step(
                "node-known",
                Expect::ok(),
                &[
                    ("/verb", JsonValue::str("atlas node show")),
                    ("/data/atlas/rows/0/attribute", JsonValue::str("capacity")),
                    ("/data/atlas/rows/0/state", JsonValue::str("known")),
                    ("/data/atlas/rows/0/access", JsonValue::str("BulkDownload")),
                ],
            ),
            step(
                "node-unknown",
                Expect::ok(),
                &[
                    ("/verb", JsonValue::str("atlas node show")),
                    ("/data/atlas/rows/0/state", JsonValue::str("unknown")),
                    ("/data/atlas/rows/0/access", JsonValue::str("PublicOnRequest")),
                    ("/data/atlas/rows/0/exact_value", JsonValue::Null),
                ],
            ),
            refuse("neg-osm-id", 7, 254),
            refuse("neg-odbl-value", 7, 253),
            refuse("neg-manifest-byte", 8, 235),
            unchanged_step(),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

/// `e2e:atlas-gaps`: the census clause of `GATE-ATLAS-00`.
#[must_use]
pub fn gaps_script() -> Script {
    let matches = |phase: &str| {
        step(
            phase,
            Expect::ok(),
            &[
                ("/ok", JsonValue::Bool(true)),
                ("/differing_cells", JsonValue::Int(0)),
            ],
        )
    };
    Script {
        name: "atlas-gaps".to_owned(),
        description: "GATE-ATLAS-00 census: `fdcare atlas gaps`, read page by page, equals a second count of the generating rule for every jurisdiction and attribute, unfiltered, by state and attribute, by access state and after expiry; `fdcare data gaps` shows the same census, whole and by place; it regenerates byte for byte, and one altered row or a foreign cursor is caught; `atlas search` by state and by kind lists exactly the sites of the rule".to_owned(),
        world_id: "sim-atlas-gaps-001".to_owned(),
        seed: 44,
        steps: vec![
            seed_step("seed", CYCLE),
            matches("gaps"),
            step("gaps-replay", Expect::ok(), &[("/byte_identical", JsonValue::Bool(true))]),
            matches("gaps-state"),
            matches("gaps-access"),
            matches("gaps-expired"),
            matches("data-gaps"),
            matches("data-gaps-geo"),
            step(
                "neg-gaps-row",
                Expect::ok().with_exit(8),
                &[("/ok", JsonValue::Bool(false)), ("/differing_cells", JsonValue::Int(1))],
            ),
            refuse("neg-gaps-cursor", 2, 346),
            step("search-state", Expect::ok(), &[("/ok", JsonValue::Bool(true)), ("/same_sites", JsonValue::Bool(true))]),
            step("search-kind", Expect::ok(), &[("/ok", JsonValue::Bool(true)), ("/same_sites", JsonValue::Bool(true))]),
            step(
                "rules",
                Expect::ok(),
                &[
                    ("/verb", JsonValue::str("atlas rules list")),
                    ("/data/atlas_rules/rules/1/id", JsonValue::str("jurisdiction")),
                    ("/data/atlas_rules/undecided/0/id", JsonValue::str("major-cemetery")),
                ],
            ),
            unchanged_step(),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truth() -> TruthTable {
        let row = |state: &str, access: &str, planted: &str| Truth {
            jurisdiction: Some("US-TX".into()),
            state: state.into(),
            access: access.into(),
            source: "2.01".into(),
            planted: planted.into(),
        };
        let key = |site: &str| (site.to_owned(), "capacity".to_owned());
        BTreeMap::from([
            (key("S-1"), row("Known", "BulkDownload", "40")),
            (
                key("S-2"),
                row("Unknown", "PublicOnRequest", "3000001..9000001"),
            ),
            (key("S-3"), row("Estimated", "OperatorControlled", "37..47")),
        ])
    }

    fn renders(rows: &[&str]) -> String {
        let mut out = "render\tsite\tattribute\tstate\taccess\tform\trendered\tscalar\n".to_owned();
        for (index, row) in rows.iter().enumerate() {
            out.push_str(&format!("{index}\t{}\n", row.replace(' ', "\t")));
        }
        out
    }

    const GOOD: [&str; 3] = [
        "S-1 capacity Known BulkDownload point 40 40",
        "S-2 capacity Unknown PublicOnRequest state Unknown refused:700",
        "S-3 capacity Estimated OperatorControlled interval 37..47 refused:700",
    ];

    #[test]
    fn the_auditor_accepts_true_renders_and_catches_each_kind_of_false_one() {
        let none = BTreeSet::new();
        let clean = audit_renders(&truth(), &renders(&GOOD), &none).unwrap();
        assert_eq!((clean.renders, clean.known, clean.non_known), (3, 1, 2));
        assert_eq!(clean.defects(), 0);
        let verdict = |audit: &RenderAudit, index: usize| match &audit.verdicts[index] {
            JsonValue::Object(fields) => fields["verdict"].clone(),
            other => panic!("{other:?}"),
        };
        assert!((0..3).all(|index| verdict(&clean, index) == JsonValue::str("pass")));
        let one = |row: &str| audit_renders(&truth(), &renders(&[row]), &none).unwrap();
        // A hidden bound, a point estimate and an answered scalar are all naked numbers.
        assert_eq!(
            one("S-2 capacity Unknown PublicOnRequest interval 3000001..9000001 refused:700").naked,
            1
        );
        assert_eq!(
            one("S-3 capacity Estimated OperatorControlled point 42 refused:700").naked,
            1
        );
        assert_eq!(
            one("S-2 capacity Unknown PublicOnRequest state Unknown 0").naked,
            1
        );
        assert_eq!(
            one("S-1 capacity Known BulkDownload point 41 41").wrong_value,
            1
        );
        assert_eq!(
            one("S-2 capacity NotObservable PublicOnRequest state NotObservable refused:700")
                .wrong_state,
            1
        );
        assert_eq!(
            one("S-2 capacity Unknown BulkDownload state Unknown refused:700").wrong_access,
            1
        );
        assert_eq!(
            one("S-9 capacity Unknown BulkDownload state Unknown refused:700").undeclared,
            1
        );
        assert!(
            audit_renders(&truth(), &renders(&GOOD).replace("\n1\t", "\n7\t"), &none).is_err()
        );
        let both = one("S-2 capacity Unknown BulkDownload interval 3000001..9000001 refused:700");
        assert_eq!(verdict(&both, 0), JsonValue::str("wrong_access+naked"));
    }

    #[test]
    fn a_planted_value_is_exposed_and_a_leak_of_it_is_named() {
        let planted = BTreeSet::from(["S-2".to_owned()]);
        let clean = audit_renders(&truth(), &renders(&GOOD), &planted).unwrap();
        assert_eq!((clean.scenario_renders, clean.scenario_leaks), (1, 0));
        let leaked = renders(&[
            GOOD[0],
            "S-2 capacity Unknown PublicOnRequest point 777000 refused:700",
            GOOD[2],
        ]);
        let audit = audit_renders(&truth(), &leaked, &planted).unwrap();
        assert_eq!((audit.scenario_leaks, audit.naked), (1, 1));
        assert_eq!(
            audit.verdicts[1],
            JsonValue::Object(BTreeMap::from([
                ("render".to_owned(), JsonValue::Int(1)),
                ("site".to_owned(), JsonValue::str("S-2")),
                ("attribute".to_owned(), JsonValue::str("capacity")),
                ("state".to_owned(), JsonValue::str("Unknown")),
                ("form".to_owned(), JsonValue::str("point")),
                ("verdict".to_owned(), JsonValue::str("scenario_leak+naked")),
            ]))
        );
        // A known value may carry the same digits.
        let known = renders(&["S-1 capacity Known BulkDownload point 40 40"])
            .replace("\t40\t40", "\t1777\t1777");
        assert_eq!(audit_renders(&truth(), &known, &planted).unwrap().scenario_leaks, 0);
    }

    #[test]
    fn a_short_or_one_sided_sample_never_passes_the_gate() {
        let scenarios = "site\tfactual_form\tfactual\tscenario_form\tscenario\nS-2\tstate\tUnknown\tinterval\t777000..777000.5\n";
        let (ok, report) = render_report(&truth(), scenarios, &renders(&GOOD), true).unwrap();
        assert!(!ok, "three renders are not ten thousand: {report}");
        assert!(report.contains("\"naked_numbers\":0,"));
        let leaked = scenarios.replace("state\tUnknown", "point\t777000");
        assert_eq!(
            audit_scenarios(&truth(), &leaked).unwrap(),
            (BTreeSet::from(["S-2".to_owned()]), 1)
        );
        assert!(audit_scenarios(&truth(), &scenarios.replace("777000..", "1..")).is_err());
        assert!(report.contains("\"scenario_renders\":1,"));
        assert!(report.contains("\"failed\":[],"));
    }

    #[test]
    fn the_second_census_counts_states_access_and_expiry() {
        let cells = expected_census(&truth(), false);
        let cell = &cells[&(Some("US-TX".to_owned()), "capacity".to_owned())];
        assert_eq!(cell.states.values().sum::<u64>(), 3);
        assert_eq!(
            cell.access.values().sum::<u64>(),
            2,
            "a known value needs no access route"
        );
        let cells = expected_census(&truth(), true);
        let cell = &cells[&(None, "capacity".to_owned())];
        assert_eq!(
            cell.states,
            BTreeMap::from([("Stale".to_owned(), 2), ("Unknown".to_owned(), 1)])
        );
        assert_eq!(cell.access.values().sum::<u64>(), 3);
    }

    #[test]
    fn unknown_phases_and_missing_inputs_are_usage_or_run_errors() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(execute_in_sandbox(&[], root, root, None).0, 2);
        assert_eq!(execute_in_sandbox(&["gaps".into()], root, root, None).0, 5);
        let scripts = [skeleton_script(), gaps_script()];
        assert!(
            scripts
                .iter()
                .all(|script| script.steps.last().unwrap().name == "unchanged")
        );
    }
}
