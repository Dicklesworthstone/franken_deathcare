//! `e2e:public-reproduce` (BD-059): GATE-PUB-01's identities through `fdcare public reproduce`.
//!
//! The three synthetic documents of `e2e:gate-pub-01` go through the compiled `fdcare-ingest` into one
//! mirror, and the compiled `fdcare` reads it. What an answer should say is worked out here from the
//! tables the documents were made from, never from the mirror.
//!
//! `fdcare` admits a mirror only from the ingest closure pinned in `registries/airlocks.toml`. The
//! closure of a tree under change has another digest until it is measured again (bead 1.108), so the
//! mirror is sealed a second time here under the pinned digest. That stands in for the admission, and
//! the refusal of any other producer is a step of its own.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::Digest32;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::registry::parse_toml;
use fdcare_core::rights::issuer_mirror::IssuerMirror;
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

use super::gate::{self, EIGHT, PRIOR_REPORT, members_of, mirror, plain};
use super::{
    Document, FLOWS, IDENTITIES, Ingest, KAT, Output, Printed, RESIDUALS, carrier, err, s, tree,
    units, verdict,
};
use crate::atlas::{answer, at, text};
use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step};
use crate::reads_access::report;
use crate::wp09::{answered, list, stated};

const DIR: &str = "public";
const SIM: &str = "sim:W-public-reads";
const SHADOW: &str = "shadow:W-public-reads";
/// A week after the filings were read, and a month before.
const OBSERVED: &str = "1796601600";
const TOO_EARLY: &str = "1793491200";
const PHASES: [&str; 15] = [
    "seed",
    "kat-19",
    "kat-33",
    "every-identity",
    "replay",
    "off-by-one",
    "neg-wrong-total",
    "neg-gap-resized",
    "neg-swapped-base",
    "neg-altered-file",
    "neg-other-producer",
    "neg-shadow",
    "neg-early",
    "neg-other-issuer",
    "unchanged",
];

/// What one row of an answer says: identity, cell, printed total, sum of the parts, residual, verdict.
type Said = [String; 6];

/// The three documents of the gate's scenario, for a phase to change.
fn library() -> Result<Vec<(Document, Vec<Printed>)>, String> {
    let documents = gate::library()?;
    Ok(documents
        .into_iter()
        .map(|(of, cells)| (*of, cells))
        .collect())
}

/// The mirrors of this scenario, one folder for each.
struct Mirrors<'a> {
    dir: PathBuf,
    ingest: &'a Ingest,
    repo_root: &'a Path,
}

impl Mirrors<'_> {
    fn path(&self, case: &str, name: &str) -> PathBuf {
        self.dir.join(case).join(name)
    }

    /// Retain the documents, have the binary write their mirror and seal it for `producer`.
    fn make(
        &self,
        case: &str,
        documents: &[(Document, Vec<Printed>)],
        producer: Digest32,
    ) -> Result<usize, String> {
        let ingest = Ingest {
            binary: self.ingest.binary.clone(),
            dir: self.dir.join(case),
        };
        let bundles = documents
            .iter()
            .map(|(of, cells)| ingest.bundle(&carrier(self.repo_root, of, cells)?))
            .collect::<Result<Vec<_>, String>>()?;
        let members = members_of(
            &bundles,
            documents.iter().map(|(_, cells)| cells.as_slice()),
        );
        let (exit, written, stderr) = mirror(&ingest, &members)?;
        if !matches!(exit, 0 | 4) {
            return Err(format!("edgar-mirror exited {exit}: {stderr}"));
        }
        let written = written.into_bytes();
        let written = IssuerMirror::open(&written, Digest32::blake3(&written)).map_err(err)?;
        let sealed = IssuerMirror::build(written.parts().clone(), producer).map_err(err)?;
        self.keep(case, &sealed.encode(), sealed.digest())?;
        Ok(sealed.parts().cells.len())
    }

    fn keep(&self, case: &str, bytes: &[u8], pin: Digest32) -> Result<(), String> {
        fs::create_dir_all(self.dir.join(case)).map_err(err)?;
        fs::write(self.path(case, "issuer.csv"), bytes).map_err(err)?;
        fs::write(self.path(case, "pin.txt"), pin.to_hex()).map_err(err)
    }

    fn admitted(&self) -> Result<Digest32, String> {
        let raw = fs::read_to_string(self.repo_root.join("registries/airlocks.toml"));
        let rows = parse_toml(&raw.map_err(err)?).map_err(err)?;
        let rows = rows.get("airlock").and_then(|rows| rows.as_array());
        rows.unwrap_or_default()
            .iter()
            .find(|row| row.get("id").and_then(|id| id.as_str()) == Some("airlock-fdcare-ingest"))
            .and_then(|row| row.get("producer")?.as_str())
            .and_then(|pin| Digest32::from_hex(pin).ok())
            .ok_or_else(|| "no admitted ingest closure is pinned".to_owned())
    }

    /// The published documents, with `edit` made to them first.
    fn altered(
        &self,
        case: &str,
        edit: impl FnOnce(&mut [(Document, Vec<Printed>)]) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut documents = library()?;
        edit(&mut documents)?;
        self.make(case, &documents, self.admitted()?).map(|_| ())
    }
}

/// Print `value` for one cell of one document.
fn reprint(
    documents: &mut [(Document, Vec<Printed>)],
    of: &Document,
    cell: &str,
    value: &str,
) -> Result<(), String> {
    documents
        .iter_mut()
        .filter(|(document, _)| document.name == of.name)
        .flat_map(|(_, cells)| cells)
        .find(|printed| printed.id == cell)
        .map(|printed| value.clone_into(&mut printed.value))
        .ok_or_else(|| format!("{} has no cell {cell}", of.name))
}

struct Reads<'a> {
    mirrors: Mirrors<'a>,
    root: &'a Path,
    binary: &'a Path,
}

impl Reads<'_> {
    fn ask(&self, case: &str, world: &str, epoch: &str, args: &[&str]) -> Result<Output, String> {
        let binary = self.binary.canonicalize().map_err(err)?;
        if binary.file_stem().and_then(|stem| stem.to_str()) != Some("fdcare") {
            return Err("refusing to invoke a binary other than fdcare".into());
        }
        let pin = fs::read_to_string(self.mirrors.path(case, "pin.txt")).map_err(err)?;
        let dir = &self.mirrors.dir;
        answer(
            Command::new(binary)
                .env_clear()
                .current_dir(self.root)
                .args(["public", "reproduce", "--json"])
                .args(args)
                .env("FDCARE_WORLD", world)
                .env("FDCARE_WORLD_CATALOG", dir.join("worlds.toml"))
                .env(
                    "FDCARE_ISSUER_MIRROR",
                    self.mirrors.path(case, "issuer.csv"),
                )
                .env("FDCARE_ISSUER_MIRROR_DIGEST", pin)
                .env("FDCARE_TRACE_LOG", dir.join("fdcare-trace.jsonl"))
                .envs([crate::e2e::run::TRACE_KEY])
                .env("SOURCE_DATE_EPOCH", epoch),
        )
    }

    fn sci(&self, case: &str, kat: &str) -> Result<Output, String> {
        self.ask(case, SIM, OBSERVED, &["--issuer", "SCI", "--kat", kat])
    }

    /// The answer to `args` and every page after it, by the command each page prints.
    fn walk(&self, case: &str, args: &[&str]) -> Result<Walk, String> {
        let mut walk = Walk::default();
        let mut words: Vec<String> = args.iter().map(|word| (*word).to_owned()).collect();
        while walk.pages.len() < 10 {
            let args: Vec<&str> = words.iter().map(String::as_str).collect();
            let (exit, stdout, stderr) = self.ask(case, SIM, OBSERVED, &args)?;
            walk.exits.insert(exit);
            if walk.pages.is_empty() {
                walk.first.clone_from(&stdout);
            }
            let shown = answered((exit, stdout, stderr))?;
            walk.rows.extend(said(&shown)?);
            let next = following(&shown)?;
            walk.pages.push(shown);
            let Some(next) = next else {
                walk.rows.sort();
                return Ok(walk);
            };
            words = next;
        }
        Err("the pages do not end".into())
    }
}

/// All pages of one read.
#[derive(Default)]
struct Walk {
    pages: Vec<JsonValue>,
    rows: Vec<Said>,
    exits: BTreeSet<i32>,
    /// The first page as it was printed.
    first: String,
}

impl Walk {
    fn known(&self, name: &str) -> Result<String, String> {
        text(
            &self.pages[0],
            &["data", "reproduction", "known_identities", name],
        )
    }

    fn exits_with(&self, exit: i32) -> bool {
        self.exits == BTreeSet::from([exit])
    }
}

/// The arguments of the command that a page with more after it prints, less the ones `ask` adds.
fn following(answer: &JsonValue) -> Result<Option<Vec<String>>, String> {
    let Some(cursor) = at(answer, &["page", "next_cursor"]).and_then(JsonValue::as_str) else {
        return Ok(None);
    };
    for action in list(answer, &["next_actions"])? {
        let words = list(action, &["command", "argv"])?;
        if words.iter().any(|word| word.as_str() == Some(cursor)) {
            return words
                .iter()
                .filter(|word| word.as_str() != Some("--json"))
                .map(|word| word.as_str().map(str::to_owned))
                .collect::<Option<_>>()
                .ok_or_else(|| "an argument is not text".to_owned())
                .map(Some);
        }
    }
    Err("no printed command continues the list".into())
}

/// `total` less its parts, printed with as many decimals as the total.
fn left(total: i64, parts: i64, like: &str) -> String {
    let places = like
        .split_once('.')
        .map_or(0, |(_, decimals)| decimals.len());
    let left = total - parts;
    let sign = if left < 0 { "-" } else { "" };
    let digits = format!("{:0>width$}", left.unsigned_abs(), width = places + 1);
    let (whole, decimals) = digits.split_at(digits.len() - places);
    let point = if places == 0 { "" } else { "." };
    format!("{sign}{whole}{point}{decimals}")
}

/// What a sum over printed amounts should be reported as.
fn row(
    amounts: &BTreeMap<&str, String>,
    id: &str,
    total: &str,
    terms: &[(&str, i64)],
    open: bool,
) -> Result<Said, String> {
    let printed = |cell: &str| {
        amounts
            .get(cell)
            .map(|value| plain(value))
            .ok_or_else(|| format!("no cell {cell}"))
    };
    let expected = printed(total)?;
    let parts = terms.iter().try_fold(0, |sum, (cell, sign)| {
        Ok::<_, String>(sum + sign * units(&printed(cell)?)?)
    })?;
    let whole = units(&expected)?;
    let said = match (open, whole == parts) {
        (true, _) => "Conflicted",
        (false, true) => "Exact",
        (false, false) => "RoundingResidual",
    };
    Ok([
        id.to_owned(),
        total.to_owned(),
        expected.clone(),
        left(parts, 0, &expected),
        left(whole, parts, &expected),
        said.to_owned(),
    ])
}

fn amounts(cells: &[Printed]) -> BTreeMap<&str, String> {
    cells
        .iter()
        .map(|cell| (cell.id, cell.value.clone()))
        .collect()
}

/// `KAT-DC-19` as the FY2025 table has it. Two sums span two tables of the report, so they are no
/// identity of the filing's own recipe.
fn annual_rows(cells: &[Printed]) -> Result<Vec<Said>, String> {
    let amounts = amounts(cells);
    let flows: Vec<_> = [("opening", 1)].into_iter().chain(FLOWS).collect();
    let segments = [("funeral-total", 1), ("cemetery-total", 1)];
    let mut rows = vec![
        row(&amounts, "roll-forward", "closing", &flows, false)?,
        row(&amounts, "total-revenue", "total-revenue", &segments, false)?,
    ];
    for (name, sums) in EIGHT {
        for id in sums {
            let (_, total, terms) = IDENTITIES
                .iter()
                .find(|(own, ..)| own == id)
                .ok_or_else(|| format!("no identity {id}"))?;
            rows.push(row(&amounts, name, total, terms, false)?);
        }
    }
    for (id, total, part, _) in RESIDUALS {
        rows.push(row(&amounts, id, total, &[(part, 1)], true)?);
    }
    rows.sort();
    Ok(rows)
}

/// Every check the three documents' own recipes make.
fn recipe_rows() -> Result<Vec<Said>, String> {
    let mut rows = Vec::new();
    for (document, cells) in library()? {
        let amounts = amounts(&cells);
        for (id, total, terms) in document.sums {
            rows.push(row(&amounts, id, total, terms, false)?);
        }
        for (id, total, part, _) in document.gaps {
            rows.push(row(&amounts, id, total, &[(part, 1)], true)?);
        }
    }
    rows.sort();
    Ok(rows)
}

/// The rows of an answer. Each must name a claim in it that states the printed total, and list parts
/// that add up to what it says they do.
fn said(answer: &JsonValue) -> Result<Vec<Said>, String> {
    let mut rows = Vec::new();
    for shown in list(answer, &["data", "reproduction", "rows"])? {
        let field = |name: &str| text(shown, &[name]);
        let claimed = stated(answer, &field("claim_ref")?)?;
        if claimed.parse::<f64>().ok() != field("expected")?.parse::<f64>().ok() {
            return Err(format!("{} claims {claimed}", field("identity")?));
        }
        let terms = list(shown, &["terms"])?;
        let parts = terms.iter().try_fold(0, |sum, term| {
            let sign = if text(term, &["sign"])? == "-" { -1 } else { 1 };
            Ok::<_, String>(sum + sign * units(&text(term, &["value"])?)?)
        })?;
        if !terms.is_empty() && parts != units(&field("observed")?)? {
            return Err(format!("{}: the parts do not add up", field("identity")?));
        }
        rows.push([
            field("identity")?,
            field("cell")?,
            field("expected")?,
            field("observed")?,
            field("residual")?,
            field("verdict")?,
        ]);
    }
    rows.sort();
    Ok(rows)
}

fn known_report(reads: &Reads<'_>) -> Result<Output, String> {
    let walk = reads.walk("published", &["--issuer", "SCI", "--kat", "19"])?;
    fs::write(reads.mirrors.dir.join("kat-19.json"), &walk.first).map_err(err)?;
    let report_cells = library()?.swap_remove(0).1;
    let sources = |name| ["data", "sources", name];
    let open = walk.rows.iter().filter(|row| row[5] == "Conflicted");
    let filings = list(&walk.pages[0], &sources("filings"))?;
    Ok(verdict(report(&[
        (
            "every_row_as_published",
            walk.rows == annual_rows(&report_cells)?,
        ),
        ("seventeen_rows", walk.rows.len() == 17),
        (
            "eight_of_eight",
            (walk.known("exact")?, walk.known("of")?) == ("8".into(), "8".into()),
        ),
        (
            "two_gaps_stay_open",
            open.count() == 2 && walk.exits_with(4),
        ),
        (
            "says_it_was_made_up",
            filings.len() == 1 && text(&filings[0], &["capture"])? == "Fixture",
        ),
        (
            "carries_its_rights",
            text(&walk.pages[0], &sources("lane"))? == "CoreT0T1"
                && at(&walk.pages[0], &sources("rights")).is_some(),
        ),
    ])))
}

fn known_bases(reads: &Reads<'_>) -> Result<Output, String> {
    let walk = reads.walk("published", &["--issuer", "SCI", "--kat", "33"])?;
    let mut expected = Vec::new();
    for (_, cells) in library()? {
        for cell in cells {
            if let Some(base) = cell.base {
                let value = plain(&cell.value);
                expected.push([
                    format!("{}.{base}", cell.measure),
                    cell.id.to_owned(),
                    value.clone(),
                    value,
                    "0".to_owned(),
                    "Exact".to_owned(),
                ]);
            }
        }
    }
    expected.sort();
    let without = ["data", "reproduction", "without_a_base_year"];
    Ok(verdict(report(&[
        ("every_row_as_published", walk.rows == expected),
        ("three_figures", walk.rows.len() == 3),
        (
            "none_without_a_base",
            text(&walk.pages[0], &without)? == "FDCARE-REF-261",
        ),
        ("nothing_left_open", walk.exits_with(0)),
    ])))
}

/// Without a list of known answers: every check of every filing, page after page.
fn every_identity(reads: &Reads<'_>) -> Result<Output, String> {
    let walk = reads.walk("published", &["--issuer", "SCI", "--limit", "7"])?;
    let rows = &walk.rows;
    let trust = rows.iter().find(|row| row[0] == "trust-sum");
    Ok(verdict(report(&[
        ("every_row_as_published", *rows == recipe_rows()?),
        (
            "nineteen_rows_on_three_pages",
            (rows.len(), walk.pages.len()) == (19, 3),
        ),
        (
            "nine_months_of_2026_foot",
            rows.iter()
                .any(|row| row[0] == "revenue-sum" && row[2] == "3307.0" && row[5] == "Exact"),
        ),
        (
            "a_rounded_total_is_recorded",
            trust.is_some_and(|row| row[4] == "-0.01" && row[5] == "RoundingResidual"),
        ),
    ])))
}

/// The backlog printed one unit of its last digit too high.
fn off_by_one(reads: &Reads<'_>) -> Result<Output, String> {
    reads.mirrors.altered("off-by-one", |documents| {
        documents[0].0.rounded = &["backlog"];
        reprint(documents, &KAT, "backlog-total", "17.02")
    })?;
    let walk = reads.walk("off-by-one", &["--issuer", "SCI", "--kat", "19"])?;
    let off: Vec<_> = walk
        .rows
        .iter()
        .filter(|row| row[5] == "RoundingResidual")
        .collect();
    let backlog = ["backlog", "backlog-total", "17.02", "17.01", "0.01"];
    Ok(verdict(report(&[
        (
            "recorded_as_a_residual",
            off.len() == 1 && off[0][..5] == backlog.map(str::to_owned),
        ),
        ("seven_of_eight", walk.known("exact")? == "7"),
        ("not_a_clean_pass", walk.exits_with(4)),
    ])))
}

fn run(
    phase: &str,
    root: &Path,
    repo_root: &Path,
    binary: Option<&Path>,
) -> Result<Output, String> {
    if !PHASES.contains(&phase) {
        let known = PHASES.join("|");
        return Ok((
            2,
            String::new(),
            format!(
                "FDCARE-REF-346: unknown phase '{phase}'\nUsage: xtask public-fixture <{known}>\n"
            ),
        ));
    }
    let ingest = Ingest {
        binary: crate::e2e::run::resolve_or_build_fdcare_ingest_bin(repo_root)?
            .canonicalize()
            .map_err(err)?,
        dir: root.join(DIR),
    };
    let reads = Reads {
        mirrors: Mirrors {
            dir: root.join(DIR),
            ingest: &ingest,
            repo_root,
        },
        root,
        binary: binary.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?,
    };
    let mirrors = &reads.mirrors;
    let published = || tree(&mirrors.dir.join("published"));
    match phase {
        "seed" => {
            let worlds = [SIM, SHADOW]
                .into_iter()
                .map(|world| {
                    let world = WorldSelector::parse(world).map_err(err)?;
                    WorldDescriptor::new(world, Digest32::blake3(b"synthetic public reads"))
                        .map_err(err)
                })
                .collect::<Result<Vec<_>, String>>()?;
            let worlds = WorldCatalog::new(worlds).map_err(err)?.to_toml();
            fs::create_dir_all(&mirrors.dir).map_err(err)?;
            fs::write(mirrors.dir.join("worlds.toml"), worlds).map_err(err)?;
            let figures = mirrors.make("published", &library()?, mirrors.admitted()?)?;
            fs::write(mirrors.dir.join("published.txt"), published()?).map_err(err)?;
            Ok((
                0,
                format!(
                    "{{\"ok\":true,\"provenance\":\"Sim\",\"filings\":3,\"figures\":{figures},\"producer\":\"stands in for the measured closure\"}}\n"
                ),
                String::new(),
            ))
        }
        "kat-19" => known_report(&reads),
        "kat-33" => known_bases(&reads),
        "every-identity" => every_identity(&reads),
        "replay" => {
            let first = fs::read_to_string(mirrors.dir.join("kat-19.json")).map_err(err)?;
            let (exit, again, _) = reads.sci("published", "19")?;
            Ok(verdict(report(&[(
                "byte_identical",
                exit == 4 && again == first,
            )])))
        }
        "off-by-one" => off_by_one(&reads),
        // The total is three hundredths off and the filing's recipe leaves the sum out. The mirror
        // agrees with itself, and the known answer does not agree with it.
        "neg-wrong-total" => {
            mirrors.altered(phase, |documents| {
                let (last, others) = KAT.sums.split_last().ok_or("no identities")?;
                if last.0 != "backlog" {
                    return Err("the last identity is not the backlog".into());
                }
                documents[0].0.sums = others;
                reprint(documents, &KAT, "backlog-total", "17.04")
            })?;
            reads.sci(phase, "19")
        }
        "neg-gap-resized" => {
            mirrors.altered(phase, |documents| {
                reprint(documents, &KAT, "care-corpus", "2,381,508")
            })?;
            reads.sci(phase, "19")
        }
        // The restated 2024 figure under the year it was first published for.
        "neg-swapped-base" => {
            mirrors.altered(phase, |documents| {
                reprint(documents, &PRIOR_REPORT, "services", "350,607")
            })?;
            reads.sci(phase, "33")
        }
        "neg-altered-file" => {
            let mut bytes = fs::read(mirrors.path("published", "issuer.csv")).map_err(err)?;
            let pin = Digest32::blake3(&bytes);
            *bytes.last_mut().ok_or("an empty mirror")? = b' ';
            mirrors.keep(phase, &bytes, pin)?;
            reads.sci(phase, "19")
        }
        "neg-other-producer" => {
            mirrors.make(phase, &library()?, Digest32::blake3(b"another closure"))?;
            reads.sci(phase, "19")
        }
        // Before M2 a Shadow world is not admitted at all, so the binding refuses it (524) before the mirror is read;
        // the read's own refusal of made-up filings outside Sim and Replay (308) is held by its unit test.
        "neg-shadow" => {
            let args = ["--issuer", "SCI", "--kat", "19"];
            reads.ask("published", SHADOW, OBSERVED, &args)
        }
        "neg-early" => {
            let args = ["--issuer", "SCI", "--kat", "19"];
            reads.ask("published", SIM, TOO_EARLY, &args)
        }
        "neg-other-issuer" => reads.ask("published", SIM, OBSERVED, &["--issuer", "CSV"]),
        "unchanged" => {
            let first = fs::read_to_string(mirrors.dir.join("published.txt")).map_err(err)?;
            Ok(verdict(report(&[(
                "mirror_unchanged",
                published()? == first,
            )])))
        }
        other => Err(format!("phase '{other}' is listed but does nothing")),
    }
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(
    args: &[String],
    world_dir: &Path,
    repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Output {
    let phase = args.first().map_or("", String::as_str);
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root, fdcare_bin))
        .unwrap_or_else(|e| {
            (
                5,
                String::new(),
                format!("public-fixture {phase} failed: {e}\n"),
            )
        })
}

/// CLI entry point for `xtask public-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let path = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let world_dir = path("FDCARE_WORLD_DIR")
        .unwrap_or_else(|| repo_root.join("target/test-logs/public-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("public-fixture sandbox: {e}\n"));
    }
    execute_in_sandbox(args, &world_dir, repo_root, path("FDCARE_BIN").as_deref())
}

/// `e2e:public-reproduce`.
#[must_use]
pub fn e2e_script() -> Script {
    let step = |phase: &str, expect: Expect, facts: &[(&str, JsonValue)]| {
        let expect = facts
            .iter()
            .try_fold(expect, |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("public reproduction expectation");
        let argv = ["xtask", "public-fixture", phase].map(str::to_owned);
        Step::new(phase, argv.to_vec(), expect)
    };
    let holds = |phase: &str| step(phase, Expect::ok(), &[("/ok", JsonValue::Bool(true))]);
    // Each read names the comparison of the command's answer that it rests on.
    let answers = |phase: &str, facts: &[&str]| {
        let facts: Vec<_> = std::iter::once("/ok")
            .chain(facts.iter().copied())
            .map(|fact| (fact, JsonValue::Bool(true)))
            .collect();
        step(phase, Expect::ok(), &facts)
    };
    let refuses = |phase: &str, code: u16| {
        let exit = RefusalCatalog::embedded_m0()
            .exit_for_code(code)
            .expect("a registered refusal")
            .as_i32();
        let expect = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        let named = s(&format!("FDCARE-REF-{code:03}"));
        let facts = [
            ("/verb", s("public reproduce")),
            ("/status", s("refused")),
            ("/refusal/code", named),
        ];
        step(phase, expect, &facts)
    };
    Script {
        name: "public-reproduce".to_owned(),
        description: "The identities of GATE-PUB-01 through the compiled `fdcare public reproduce`, over a mirror the compiled `fdcare-ingest` wrote from three synthetic documents: all eight KAT-DC-19 identities foot and two gaps stay open, comparable services keep their base year, every check of every filing is listed page by page, a total one unit off is a recorded residual, and a wrong total, a resized gap, a figure on the wrong base, an altered file, another producer, a Shadow world and an early clock are refused. The figures are SCI's, the documents are not, so the gate stays open".to_owned(),
        world_id: "sim-public-reproduce-001".to_owned(),
        seed: 61,
        steps: vec![
            step(
                "seed",
                Expect::ok(),
                &[("/ok", JsonValue::Bool(true)), ("/provenance", s("Sim")), ("/figures", JsonValue::Int(79))],
            ),
            answers("kat-19", &["/every_row_as_published", "/eight_of_eight", "/two_gaps_stay_open"]),
            answers("kat-33", &["/every_row_as_published", "/none_without_a_base"]),
            answers("every-identity", &["/every_row_as_published", "/a_rounded_total_is_recorded"]),
            answers("replay", &["/byte_identical"]),
            answers("off-by-one", &["/recorded_as_a_residual", "/seven_of_eight"]),
            refuses("neg-wrong-total", 144),
            refuses("neg-gap-resized", 144),
            refuses("neg-swapped-base", 261),
            refuses("neg-altered-file", 235),
            refuses("neg-other-producer", 514),
            refuses("neg-shadow", 524),
            refuses("neg-early", 108),
            refuses("neg-other-issuer", 250),
            holds("unchanged"),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::gate::NINE_MONTH_RELEASE;
    use super::*;

    #[test]
    fn every_phase_is_a_step_of_the_scenario() {
        let steps: Vec<String> = e2e_script()
            .steps
            .into_iter()
            .map(|step| step.name)
            .collect();
        assert_eq!(steps, PHASES);
        let root = std::env::temp_dir();
        let args = ["no-such-phase".to_owned()];
        assert_eq!(execute_in_sandbox(&args, &root, &root, None).0, 2);
    }

    #[test]
    fn the_expected_rows_come_out_of_the_printed_tables() {
        let library = library().unwrap();
        let known = annual_rows(&library[0].1).unwrap();
        let count =
            |rows: &[Said], verdict: &str| rows.iter().filter(|row| row[5] == verdict).count();
        assert_eq!(
            (count(&known, "Exact"), count(&known, "Conflicted")),
            (15, 2)
        );
        let gaps: Vec<_> = known
            .iter()
            .filter(|row| row[5] == "Conflicted")
            .map(|row| row[4].as_str())
            .collect();
        assert_eq!(gaps, ["17106", "14559"]);
        let every = recipe_rows().unwrap();
        assert_eq!(every.len(), 19);
        assert_eq!(count(&every, "RoundingResidual"), 1);
        let figures: usize = library.iter().map(|(_, cells)| cells.len()).sum();
        assert_eq!(figures, 79);
        assert_eq!(library[2].0.name, NINE_MONTH_RELEASE.name);
    }

    #[test]
    fn a_residual_keeps_the_places_of_its_total() {
        for (total, parts, like, expected) in [
            (852, 853, "8.52", "-0.01"),
            (1702, 1701, "17.02", "0.01"),
            (33_070, 33_070, "3307.0", "0.0"),
            (2_398_613, 2_381_507, "2398613", "17106"),
        ] {
            assert_eq!(left(total, parts, like), expected);
        }
    }
}
