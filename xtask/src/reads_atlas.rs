//! `e2e:m0-reads-atlas` (bead 1.75, BD-306): what the atlas and demand reads print, over 10,000
//! rendered values.
//!
//! A render here is one value that the compiled `fdcare` printed or declined to print: an attribute
//! of a site, the jurisdiction beside a search result, or a demand cell. A fixed seed draws the
//! reads, and each answer goes to `reads.tsv` as it came. The audit opens that file alone. It decodes
//! every envelope and holds each value to the tables that the two seeds wrote before any claim or
//! capture existed. Altered copies of the file show that each finding can be made.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use fdcare_claim::envelope::{Envelope, VerifyOptions};
use fdcare_core::refusal::RefusalCatalog;

use crate::atlas::{
    self, OBSERVED, Reader, STATES, Truth, TruthTable, answer, at, read_sites, read_truth, table,
    text, verdict,
};
use crate::demand::{self, Random};
use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step, parse_json};
use crate::wp09::list;

type Output = (i32, String, String);

const SEED: u64 = 75;
/// Readers side by side, each with its own draws, so the reads do not depend on who is faster.
const LANES: u64 = 4;
const RENDERS: u64 = 10_000;
/// More reads than any lane needs. One that reaches it is getting answers without values.
const MAX_DRAWS: u64 = 5_000;
const FILE: &str = "reads.tsv";
const HEADER: &str = "lane\tdraw\tpage\tarchive\targv\texit\tanswer";
/// A year after the seeds, when every validity window of the atlas has closed.
const LATER: &str = "1731539600";

/// What the reads must have met, for the sample to say anything about it.
const CLASSES: [&str; 11] = [
    "Absent",
    "Estimated",
    "Known",
    "Missing",
    "NotObservable",
    "Observed",
    "Protected",
    "Stale",
    "Suppressed",
    "Unknown",
    "Zero",
];
const FINDINGS: [&str; 8] = [
    "cells_1_to_9",
    "naked_numbers",
    "undecodable",
    "unsupported",
    "wrong_exits",
    "wrong_pages",
    "wrong_states",
    "wrong_values",
];

/// The archive with a suppressed cell. It protects its whole lane in every release, so of its counts
/// only the state is ever shown: `(region, state in the first release, state in the second)`.
const PROTECTED: [(&str, [&str; 2]); 2] = [
    ("US-NV", ["Suppressed", "Protected"]),
    ("US-OK", ["Protected", "Protected"]),
];
const SLOT: &str = "2026-08";

const USAGE: &str = "Usage: xtask reads-atlas-fixture <renders|continued-later|neg-empty|neg-missing-class|neg-naked-number|neg-small-cell|neg-page-dropped|neg-other-query|neg-import>\n";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn pick(random: &mut Random, from: &[&'static str]) -> &'static str {
    from[random.below(from.len() as u64) as usize]
}

/// One read: the demand archive it asks (`-` for the atlas) and its words. An empty choice leaves
/// the flag out.
fn draw(random: &mut Random, sites: u64) -> (&'static str, Vec<String>) {
    let (archive, mut words, flags) = match random.below(10) {
        0..=4 => {
            let state = pick(
                random,
                &["", "", "", "", "US-TX", "CA-ON", "US-NY", "Unknown"],
            );
            let kind = pick(
                random,
                &[
                    "",
                    "",
                    "",
                    "",
                    "Cemetery",
                    "FuneralEstablishment",
                    "Crematory",
                    "Combination",
                ],
            );
            (
                "-",
                vec!["atlas".to_owned(), "search".to_owned()],
                vec![("--state", state.to_owned()), ("--kind", kind.to_owned())],
            )
        }
        5 | 6 => {
            let site = format!("S-{}", 1 + random.below(sites));
            let attribute = pick(random, &["", "capacity"]);
            (
                "-",
                ["atlas", "node", "show", &site].map(str::to_owned).to_vec(),
                vec![("--attr", attribute.to_owned())],
            )
        }
        _ => {
            let archive = pick(random, &["exact", "exact", "protected"]);
            let region = if archive == "exact" {
                pick(random, &["US-TX", "US-OK", "US-NM", "US-NV", "US-WY"])
            } else {
                pick(random, &["US-OK", "US-NV"])
            };
            let release = random.below(4);
            let as_of = if release == 3 {
                String::new()
            } else {
                // Halfway to the next release.
                (demand::RELEASE + release as i64 * demand::WEEK + demand::WEEK / 2).to_string()
            };
            (
                archive,
                vec!["demand".to_owned(), "show".to_owned()],
                vec![
                    ("--geo", region.to_owned()),
                    ("--basis", "Residence".to_owned()),
                    ("--as-of", as_of),
                ],
            )
        }
    };
    let limit = if random.below(8) == 0 {
        1 + random.below(3)
    } else {
        20 + random.below(40)
    };
    for (flag, value) in flags {
        if !value.is_empty() {
            words.extend([flag.to_owned(), value]);
        }
    }
    words.extend(["--limit".to_owned(), limit.to_string()]);
    (archive, words)
}

fn next_cursor(answer: &JsonValue) -> Option<&str> {
    at(answer, &["page", "next_cursor"]).and_then(JsonValue::as_str)
}

fn rows<'a>(answer: &'a JsonValue, argv: &[&str]) -> Result<&'a [JsonValue], String> {
    let topic = if argv[0] == "atlas" {
        "atlas"
    } else {
        "demand"
    };
    list(answer, &["data", topic, "rows"])
}

/// The reads of one lane, until its answers hold its share of the values.
fn collect(lane: u64, reader: &Reader<'_>, sites: u64) -> Result<String, String> {
    let mut random = Random::new(SEED + lane);
    let mut lines = String::new();
    let mut values = 0;
    for number in 0..MAX_DRAWS {
        if values >= RENDERS / LANES {
            return Ok(lines);
        }
        let (archive, words) = draw(&mut random, sites);
        let mut cursor: Option<String> = None;
        for page in 0..=random.below(4) {
            let mut argv: Vec<&str> = words.iter().map(String::as_str).collect();
            if let Some(cursor) = &cursor {
                argv.extend(["--cursor", cursor]);
            }
            let mut command = if archive == "-" {
                reader.command(&argv, OBSERVED)?
            } else {
                demand::command(reader.root, Some(reader.binary), archive, &argv[1..])?
            };
            // Readers side by side would mix their lines in one trace. The answers are the record.
            let (exit, raw, stderr) = answer(command.env_remove("FDCARE_TRACE_LOG"))?;
            let raw = raw.trim_end();
            let named = || format!("lane {lane}, draw {number}, page {page}: exit {exit}");
            if raw.contains(['\t', '\n']) {
                return Err(format!("{}: not one line of canonical JSON", named()));
            }
            let printed = parse_json(raw).map_err(|e| format!("{}: {e}: {stderr}", named()))?;
            values += rows(&printed, &argv)
                .map_err(|e| format!("{}: {e}", named()))?
                .len() as u64;
            lines.push_str(&format!(
                "{lane}\t{number}\t{page}\t{archive}\t{}\t{exit}\t{raw}\n",
                argv.join(" ")
            ));
            cursor = next_cursor(&printed).map(str::to_owned);
            if cursor.is_none() {
                break;
            }
        }
    }
    Err(format!(
        "lane {lane} has {values} values after {MAX_DRAWS} reads"
    ))
}

/// What the seeds wrote down before they made a claim or a capture.
struct Tables {
    attributes: TruthTable,
    /// Site number, kind and known jurisdiction.
    sites: Vec<(u64, String, Option<String>)>,
    /// Region and release to the slots published there and their counts.
    cells: BTreeMap<(String, String), BTreeMap<String, f64>>,
}

impl Tables {
    fn read(root: &Path) -> Result<Self, String> {
        let dir = root.join(atlas::DIR);
        let mut sites = Vec::new();
        for (site, (kind, code)) in read_sites(&dir)? {
            let number = site
                .strip_prefix("S-")
                .and_then(|digits| digits.parse().ok())
                .ok_or("a site without a number")?;
            sites.push((number, kind, (code != "-").then_some(code)));
        }
        sites.sort();
        let mut cells = BTreeMap::<_, BTreeMap<String, f64>>::new();
        let file = fs::read_to_string(root.join("demand/truth.tsv")).map_err(err)?;
        for [release, slot, region, count] in table::<4>(&file, "vintage\tslot\tregion\tcount")? {
            if count != "-" {
                cells
                    .entry((region, release))
                    .or_default()
                    .insert(slot, count.parse().map_err(err)?);
            }
        }
        Ok(Self {
            attributes: read_truth(&dir)?,
            sites,
            cells,
        })
    }

    /// Every row the read has to list, before it is cut into pages.
    fn wanted(&self, archive: &str, argv: &[&str]) -> Vec<String> {
        match (archive, argv[1]) {
            ("-", "search") => self
                .sites
                .iter()
                .filter(|(_, kind, code)| {
                    flag(argv, "--kind").is_none_or(|wanted| wanted == kind)
                        && match flag(argv, "--state") {
                            None => true,
                            Some("Unknown") => code.is_none(),
                            wanted => code.as_deref() == wanted,
                        }
                })
                .map(|(number, ..)| format!("S-{number}"))
                .collect(),
            ("-", _) => self
                .attributes
                .keys()
                .filter(|(site, name)| {
                    site == argv[3] && flag(argv, "--attr").is_none_or(|wanted| wanted == name)
                })
                .map(|(_, name)| name.clone())
                .collect(),
            ("exact", _) => self
                .published(argv)
                .into_iter()
                .flat_map(|slots| slots.keys().cloned())
                .collect(),
            _ => PROTECTED
                .iter()
                .filter(|(region, _)| flag(argv, "--geo") == Some(region))
                .map(|_| SLOT.to_owned())
                .collect(),
        }
    }

    fn published(&self, argv: &[&str]) -> Option<&BTreeMap<String, f64>> {
        let region = flag(argv, "--geo")?.to_owned();
        self.cells
            .get(&(region, format!("v{}", release(argv, 3) + 1)))
    }
}

fn flag<'a>(argv: &[&'a str], name: &str) -> Option<&'a str> {
    let place = argv.iter().position(|word| *word == name)?;
    argv.get(place + 1).copied()
}

/// Which of `count` releases is the latest one out at `--as-of`, from 0.
fn release(argv: &[&str], count: usize) -> usize {
    let out = |cut: i64| ((cut - demand::RELEASE) / demand::WEEK) as usize;
    flag(argv, "--as-of")
        .and_then(|cut| cut.parse().ok())
        .map_or(count - 1, out)
        .min(count - 1)
}

/// One line of the file, taken apart.
struct Record<'a> {
    draw: (&'a str, &'a str),
    page: &'a str,
    archive: &'a str,
    argv: Vec<&'a str>,
    exit: &'a str,
    raw: &'a str,
}

impl<'a> Record<'a> {
    fn parse(line: &'a str) -> Result<Self, String> {
        let fields: Vec<&str> = line.splitn(7, '\t').collect();
        let [lane, draw, page, archive, argv, exit, raw] = fields[..] else {
            return Err("a read does not have seven columns".into());
        };
        let argv: Vec<&str> = argv.split(' ').collect();
        if argv.len() < 4 {
            return Err("a read without its words".into());
        }
        Ok(Self {
            draw: (lane, draw),
            page,
            archive,
            argv,
            exit,
            raw,
        })
    }
}

fn value(claim: &JsonValue, side: &str) -> Option<f64> {
    match at(claim, &["repr", side])? {
        number @ (JsonValue::Int(_) | JsonValue::Float(_)) => {
            number.to_canonical_json().parse().ok()
        }
        _ => None,
    }
}

/// Exact findings over the recorded reads. All but the first three have to be empty.
#[derive(Debug, Default)]
struct Audit {
    envelopes: u64,
    renders: u64,
    classes: BTreeSet<&'static str>,
    findings: BTreeMap<&'static str, u64>,
    /// Where the first finding is, without the value.
    first: Option<String>,
    /// Rows already listed by the earlier pages of a read.
    listed: BTreeMap<(String, String), usize>,
}

impl Audit {
    fn hold(&mut self, held: bool, finding: &'static str, field: &str, record: &Record<'_>) {
        if held {
            return;
        }
        *self.findings.entry(finding).or_default() += 1;
        if self.first.is_none() {
            self.first = Some(format!(
                "{{\"finding\":\"{finding}\",\"field\":\"{field}\",\"lane\":{},\"draw\":{},\"page\":{}}}",
                record.draw.0, record.draw.1, record.page
            ));
        }
    }

    fn read(&mut self, tables: &Tables, record: &Record<'_>) -> Result<(), String> {
        self.envelopes += 1;
        let options = VerifyOptions {
            catalog: Some(RefusalCatalog::embedded_m0()),
            require_certificate: true,
            ..VerifyOptions::default()
        };
        let decoded = Envelope::decode_and_verify(record.raw, &options).is_ok();
        self.hold(decoded, "undecodable", "envelope", record);
        // Read again by the harness's own parser, which shares nothing with the program.
        let answer = parse_json(record.raw).map_err(err)?;
        let argv = &record.argv[..];
        let rows = rows(&answer, argv)?;
        let key: &[&str] = match (argv[0], argv[1]) {
            ("atlas", "search") => &["node", "site_id"],
            ("atlas", _) => &["attribute"],
            _ => &["support", "slot"],
        };
        let keys: Vec<String> = rows
            .iter()
            .map(|row| text(row, key))
            .collect::<Result<_, _>>()?;
        self.page(tables, record, &answer, &keys)?;

        let mut withheld = false;
        for (row, key) in rows.iter().zip(&keys) {
            self.renders += 1;
            withheld |= match (argv[0], argv[1]) {
                ("atlas", "search") => self.found(tables, record, &answer, row, key)?,
                ("atlas", _) => self.attribute(tables, record, &answer, row, key)?,
                _ => self.cell(tables, record, &answer, row, key)?,
            };
        }
        if argv[0] == "demand" {
            withheld |= rows.is_empty();
            // The rule for a WONDER cell, over whatever the envelope carries.
            for claim in claims(&answer) {
                let small = ["lo", "hi"]
                    .iter()
                    .filter_map(|side| value(claim, side))
                    .any(|count| (1.0..=9.0).contains(&count));
                self.hold(!small, "cells_1_to_9", "claim", record);
            }
        }
        // 4 says that something on the page is out of date or withheld, and 0 that nothing is.
        let exit = if withheld { "4" } else { "0" };
        self.hold(record.exit == exit, "wrong_exits", "exit", record);
        Ok(())
    }

    /// The rows of a page are the next ones of the whole list, and it offers more if there are more.
    fn page(
        &mut self,
        tables: &Tables,
        record: &Record<'_>,
        answer: &JsonValue,
        keys: &[String],
    ) -> Result<(), String> {
        let wanted = tables.wanted(record.archive, &record.argv);
        let draw = (record.draw.0.to_owned(), record.draw.1.to_owned());
        let start = self.listed.get(&draw).copied().unwrap_or(0);
        let end = start + keys.len();
        self.listed.insert(draw, end);
        let topic = record.argv[0];
        let held = wanted.get(start..end) == Some(keys)
            && text(answer, &["data", topic, "matching_rows"])? == wanted.len().to_string()
            && next_cursor(answer).is_some() == (end < wanted.len())
            && (start == 0) == (record.page == "0");
        self.hold(held, "wrong_pages", "rows", record);
        if wanted.is_empty() && topic == "demand" {
            self.classes.insert("Absent");
            let state = text(answer, &["data", "demand", "selection_state"])?;
            self.hold(state == "Absent", "wrong_states", "selection_state", record);
        }
        Ok(())
    }

    /// A search result: its kind, and its jurisdiction with the claim behind it.
    fn found(
        &mut self,
        tables: &Tables,
        record: &Record<'_>,
        answer: &JsonValue,
        row: &JsonValue,
        site: &str,
    ) -> Result<bool, String> {
        let truth = tables
            .attributes
            .get(&(site.to_owned(), "jurisdiction".to_owned()));
        let state = text(row, &["jurisdiction_state"])?;
        let claim = claimed(answer, row, "jurisdiction_claim_ref")?;
        let stale = self.shown(record, "jurisdiction", truth, &state, claim);
        let (_, kind, code) = tables
            .sites
            .iter()
            .find(|(number, ..)| format!("S-{number}") == site)
            .ok_or("a search lists a site nobody seeded")?;
        let printed = at(row, &["jurisdiction"]).and_then(JsonValue::as_str);
        let same = printed == code.as_deref() && text(row, &["node", "kind"])? == *kind;
        self.hold(same, "wrong_values", "site", record);
        Ok(stale)
    }

    /// An attribute of one site, with its access, its source and the basis it refers to.
    fn attribute(
        &mut self,
        tables: &Tables,
        record: &Record<'_>,
        answer: &JsonValue,
        row: &JsonValue,
        name: &str,
    ) -> Result<bool, String> {
        let truth = tables
            .attributes
            .get(&(record.argv[3].to_owned(), name.to_owned()));
        let state = text(row, &["state"])?;
        let claim = claimed(answer, row, "claim_ref")?;
        let stale = self.shown(record, name, truth, &state, claim);
        let basis = text(row, &["basis_ref"])?;
        let supported = truth.is_some_and(|truth| {
            text(row, &["access"]).as_ref() == Ok(&truth.access)
                && text(row, &["source_id"]).as_ref() == Ok(&truth.source)
        }) && basis
            .strip_prefix("x-fdcare-untrusted/")
            .and_then(|key| at(answer, &["x-fdcare-untrusted", key]))
            .is_some();
        self.hold(supported, "unsupported", name, record);
        Ok(stale)
    }

    /// One atlas value against the generating rule. A number stands only where the rule has one, and
    /// whatever is printed names its support, its unit and its time. Answers whether it is stale.
    fn shown(
        &mut self,
        record: &Record<'_>,
        field: &str,
        truth: Option<&Truth>,
        state: &str,
        claim: Option<&JsonValue>,
    ) -> bool {
        let Some(truth) = truth else {
            self.classes.insert("Missing");
            let held = state == "unknown" && claim.is_none();
            self.hold(held, "wrong_states", field, record);
            return false;
        };
        let (label, class) = STATES
            .iter()
            .find(|(_, name)| *name == truth.state)
            .copied()
            .unwrap_or_default();
        self.classes.insert(class);
        self.hold(state == label, "wrong_states", field, record);
        let supported = claim.is_some_and(|claim| {
            ["support", "unit", "as_of"]
                .iter()
                .all(|part| text(claim, &[part]).is_ok_and(|part| !part.is_empty()))
        });
        self.hold(supported, "unsupported", field, record);
        let Some(claim) = claim else {
            return class == "Stale";
        };
        let part = |name: &str| text(claim, &["repr", name]).unwrap_or_default();
        let (lo, hi) = (value(claim, "lo"), value(claim, "hi"));
        match truth.state.as_str() {
            "Known" if truth.planted.contains(':') => {
                let printed = format!("{}:{}", part("code_class"), part("value"));
                self.hold(printed == truth.planted, "wrong_values", field, record);
            }
            "Known" => {
                let planted = truth.planted.parse().ok();
                let held = planted.is_some() && lo == planted && hi == planted;
                self.hold(held, "wrong_values", field, record);
            }
            "Estimated" => {
                self.hold(lo != hi, "naked_numbers", field, record);
                let planted = truth.planted.split_once("..");
                let held = planted.is_some_and(|(from, to)| {
                    lo.is_some() && lo == from.parse().ok() && hi == to.parse().ok()
                });
                self.hold(held, "wrong_values", field, record);
            }
            _ => {
                let held = part("repr_kind") == "state_only"
                    && part("state") == label
                    && lo.or(hi).is_none();
                self.hold(held, "naked_numbers", field, record);
            }
        }
        class == "Stale"
    }

    /// A demand cell. Answers whether its count is withheld.
    fn cell(
        &mut self,
        tables: &Tables,
        record: &Record<'_>,
        answer: &JsonValue,
        row: &JsonValue,
        slot: &str,
    ) -> Result<bool, String> {
        let state = text(row, &["state"])?;
        let claim = claimed(answer, row, "claim_ref")?;
        if record.archive == "exact" {
            let count = tables
                .published(&record.argv)
                .and_then(|slots| slots.get(slot).copied());
            self.classes.insert(if count == Some(0.0) {
                "Zero"
            } else {
                "Observed"
            });
            self.hold(state == "Observed", "wrong_states", "cell", record);
            let printed = claim.and_then(|claim| Some((value(claim, "lo")?, value(claim, "hi")?)));
            let held = count.is_some() && printed == count.zip(count);
            self.hold(held, "wrong_values", "cell", record);
            return Ok(false);
        }
        let region = flag(&record.argv, "--geo").unwrap_or_default();
        let expected = PROTECTED
            .iter()
            .find(|(place, _)| *place == region)
            .map(|(_, states)| states[release(&record.argv, 2)])
            .ok_or("a protected region nobody seeded")?;
        self.classes.insert(expected);
        self.hold(state == expected, "wrong_states", "cell", record);
        self.hold(claim.is_none(), "naked_numbers", "cell", record);
        Ok(true)
    }

    fn report(&self) -> (bool, String) {
        let missing: Vec<String> = CLASSES
            .iter()
            .filter(|class| !self.classes.contains(*class))
            .map(|class| format!("\"{class}\""))
            .collect();
        let enough = self.renders >= RENDERS;
        let ok = enough && missing.is_empty() && self.findings.is_empty();
        let findings: String = FINDINGS
            .iter()
            .map(|name| {
                let count = self.findings.get(name).copied().unwrap_or(0);
                format!("\"{name}\":{count},")
            })
            .collect();
        (
            ok,
            format!(
                "{{\"ok\":{ok},\"envelopes\":{},\"renders\":{},\"enough_renders\":{enough},\"classes_missing\":[{}],{findings}\"first\":{}}}\n",
                self.envelopes,
                self.renders,
                missing.join(","),
                self.first.as_deref().unwrap_or("null"),
            ),
        )
    }
}

/// An envelope that carries no claim has no list of them.
fn claims(answer: &JsonValue) -> &[JsonValue] {
    at(answer, &["data", "claims"])
        .and_then(JsonValue::as_array)
        .unwrap_or(&[])
}

/// The claim of the envelope that `row` names under `field`, if it names one.
fn claimed<'a>(
    answer: &'a JsonValue,
    row: &JsonValue,
    field: &str,
) -> Result<Option<&'a JsonValue>, String> {
    let Some(id) = at(row, &[field]).and_then(JsonValue::as_str) else {
        return Ok(None);
    };
    claims(answer)
        .iter()
        .find(|claim| text(claim, &["id"]).is_ok_and(|own| own == id))
        .map(Some)
        .ok_or_else(|| format!("{field} names a claim that is not in the envelope"))
}

fn lines(file: &str) -> Result<Vec<&str>, String> {
    let mut lines = file.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("expected the columns {HEADER:?}"));
    }
    Ok(lines.collect())
}

fn audit(tables: &Tables, file: &str) -> Result<Audit, String> {
    let mut audit = Audit::default();
    for line in lines(file)? {
        audit.read(tables, &Record::parse(line)?)?;
    }
    Ok(audit)
}

/// Whether this one read shows a value of `class`.
fn meets(tables: &Tables, line: &str, class: &str) -> Result<bool, String> {
    let mut one = Audit::default();
    one.read(tables, &Record::parse(line)?)?;
    Ok(one.classes.contains(class))
}

/// `file` with `from` made `to`, once.
fn changed(file: &str, from: &str, to: &str) -> Result<String, String> {
    let out = file.replacen(from, to, 1);
    if out == file {
        return Err(format!("no read prints {from}"));
    }
    Ok(out)
}

/// The recorded reads with one thing wrong.
fn altered(tables: &Tables, case: &str, file: &str) -> Result<String, String> {
    let of = |line: &str| Record::parse(line).map(|r| (r.draw.0.to_owned(), r.draw.1.to_owned()));
    let without = |gone: &BTreeSet<(String, String)>, pages: &str| -> Result<String, String> {
        let mut out = format!("{HEADER}\n");
        for line in lines(file)? {
            let record = Record::parse(line)?;
            if gone.contains(&of(line)?) && (pages.is_empty() || record.page == pages) {
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        Ok(out)
    };
    match case {
        "neg-empty" => Ok(format!("{HEADER}\n")),
        // Every read that shows an expired value, left out whole.
        "neg-missing-class" => {
            let mut gone = BTreeSet::new();
            for line in lines(file)? {
                if meets(tables, line, "Stale")? {
                    gone.insert(of(line)?);
                }
            }
            without(&gone, "")
        }
        "neg-naked-number" => changed(
            file,
            "\"repr\":{\"repr_kind\":\"state_only\",\"state\":\"unknown\"}",
            "\"repr\":{\"hi\":11.0,\"interval_kind\":\"Enclosure\",\"lo\":11.0,\"repr_kind\":\"interval\"}",
        ),
        // The count of 14 that one release publishes for Oklahoma, printed as 4.
        "neg-small-cell" => changed(file, ":14.0", ":4.0"),
        // A read of exactly two pages, without its first.
        "neg-page-dropped" => {
            let mut pages = BTreeMap::<_, u32>::new();
            for line in lines(file)? {
                *pages.entry(of(line)?).or_default() += 1;
            }
            let read = pages
                .into_iter()
                .find(|(_, count)| *count == 2)
                .map(|(read, _)| read)
                .ok_or("no read has two pages")?;
            without(&BTreeSet::from([read]), "0")
        }
        _ => Err(format!("unknown alteration '{case}'")),
    }
}

/// The second page of a search, asked for at once and again a year later: the read keeps the time it
/// began, so nothing in it may have expired between its pages.
fn continued_later(reader: &Reader<'_>) -> Result<Output, String> {
    let search = ["atlas", "search", "--limit", "7"];
    let first = reader.read(&search, OBSERVED)?;
    let first = parse_json(first.1.trim()).map_err(err)?;
    let cursor = next_cursor(&first).ok_or("the search has one page")?;
    let next = [&search[..], &["--cursor", cursor]].concat();
    let (now, later) = (reader.read(&next, OBSERVED)?, reader.read(&next, LATER)?);
    let same = now.0 == 0 && now == later;
    Ok(verdict((
        same,
        format!("{{\"ok\":{same},\"byte_identical\":{same}}}\n"),
    )))
}

fn run(phase: &str, root: &Path, binary: Option<&Path>) -> Result<Output, String> {
    let binary = binary.ok_or("the compiled fdcare binary is required (FDCARE_BIN)")?;
    let reader = Reader {
        root,
        dir: root.join(atlas::DIR),
        binary,
    };
    match phase {
        "renders" => {
            let tables = Tables::read(root)?;
            let sites = tables.sites.len() as u64;
            let mut file = format!("{HEADER}\n");
            for lane in thread::scope(|scope| {
                let lanes: Vec<_> = (0..LANES)
                    .map(|lane| {
                        let reader = &reader;
                        scope.spawn(move || collect(lane, reader, sites))
                    })
                    .collect();
                lanes
                    .into_iter()
                    .map(|lane| lane.join().map_err(|_| "a reader panicked".to_owned())?)
                    .collect::<Result<Vec<String>, String>>()
            })? {
                file.push_str(&lane);
            }
            fs::write(root.join(FILE), &file).map_err(err)?;
            Ok(verdict(audit(&tables, &file)?.report()))
        }
        "neg-empty" | "neg-missing-class" | "neg-naked-number" | "neg-small-cell"
        | "neg-page-dropped" => {
            let tables = Tables::read(root)?;
            let file = fs::read_to_string(root.join(FILE)).map_err(err)?;
            let file = altered(&tables, phase, &file)?;
            Ok(verdict(audit(&tables, &file)?.report()))
        }
        "continued-later" => continued_later(&reader),
        "neg-other-query" => {
            let first = reader.read(&["atlas", "search", "--limit", "1"], OBSERVED)?;
            let first = parse_json(first.1.trim()).map_err(err)?;
            let cursor = next_cursor(&first).ok_or("the search has one page")?;
            reader.read(
                &["atlas", "search", "--kind", "Crematory", "--cursor", cursor],
                OBSERVED,
            )
        }
        // Filing a release is the operator's act. The name exists, and no read verb leads to it.
        "neg-import" => demand::read(
            root,
            Some(binary),
            "exact",
            &[
                "vintage",
                "import",
                "--source",
                "wonder-provisional",
                "--file",
                "export.tsv",
            ],
        ),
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
    _repo_root: &Path,
    fdcare_bin: Option<&Path>,
) -> Output {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, fdcare_bin))
        .unwrap_or_else(|e| {
            (
                5,
                String::new(),
                format!("reads-atlas fixture failed: {e}\n"),
            )
        })
}

/// CLI entry point for `xtask reads-atlas-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/test-logs/reads-atlas-standalone"));
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("reads-atlas sandbox: {e}\n"));
    }
    let fdcare = std::env::var_os("FDCARE_BIN")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    execute_in_sandbox(args, &world_dir, repo_root, fdcare.as_deref())
}

/// `e2e:m0-reads-atlas`.
#[must_use]
pub fn e2e_script() -> Script {
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    let int = |value: i128| JsonValue::Int(value);
    let s = |value: &str| JsonValue::str(value);
    let step =
        |name: &str, expect: Expect, [fixture, phase]: [&str; 2], facts: &[(&str, JsonValue)]| {
            let expect = facts
                .iter()
                .try_fold(expect, |expect, (path, value)| {
                    expect.with_json_path(path, value.clone())
                })
                .expect("reads-atlas expectation");
            let argv = ["xtask", fixture, phase].map(str::to_owned);
            Step::new(name, argv.to_vec(), expect)
        };
    let passes = |name: &str, from: [&str; 2], facts: &[(&str, JsonValue)]| {
        step(name, Expect::ok(), from, facts)
    };
    // The audit of an altered copy fails, for the reason named and no other that is listed.
    let finds = |phase: &'static str, facts: &[(&str, JsonValue)]| {
        let facts = [&[("/ok", no())][..], facts].concat();
        let expect = Expect::ok().with_exit(8);
        step(phase, expect, ["reads-atlas-fixture", phase], &facts)
    };
    let refuses = |from: [&'static str; 2], code: u16| {
        let exit = RefusalCatalog::embedded_m0()
            .exit_for_code(code)
            .expect("a registered refusal")
            .as_i32();
        let expect = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        step(from[1], expect, from, &[("/status", s("refused"))])
    };
    Script {
        name: "m0-reads-atlas".to_owned(),
        description: "10,000 values that the compiled atlas and demand reads print or withhold, drawn by a fixed seed and audited from the recorded envelopes alone: no cell from 1 to 9, no number where the generating rule has none, every page the next stretch of the whole list; altered copies of the record are each found out; a continuation keeps the time its read began, and one from another query or an archive without the newest release is refused; the importer stays the operator's; nothing read has changed".to_owned(),
        world_id: "sim-m0-reads-atlas-001".to_owned(),
        seed: SEED,
        steps: vec![
            passes("seed-atlas", ["atlas-fixture", "seed-reads"], &[("/provenance", s("Sim")), ("/sites", int(56))]),
            passes("seed-demand", ["demand-fixture", "seed"], &[("/provenance", s("Sim")), ("/wonder_vintages", int(5))]),
            passes(
                "renders",
                ["reads-atlas-fixture", "renders"],
                &[
                    ("/ok", yes()),
                    ("/enough_renders", yes()),
                    ("/cells_1_to_9", int(0)),
                    ("/naked_numbers", int(0)),
                    ("/wrong_pages", int(0)),
                    ("/first", JsonValue::Null),
                ],
            ),
            finds("neg-empty", &[("/envelopes", int(0)), ("/classes_missing/0", s("Absent"))]),
            finds("neg-missing-class", &[("/classes_missing/0", s("Stale")), ("/wrong_pages", int(0)), ("/wrong_values", int(0))]),
            finds("neg-naked-number", &[("/naked_numbers", int(1)), ("/enough_renders", yes()), ("/cells_1_to_9", int(0))]),
            finds("neg-small-cell", &[("/cells_1_to_9", int(1)), ("/enough_renders", yes()), ("/naked_numbers", int(0))]),
            finds("neg-page-dropped", &[("/wrong_pages", int(1)), ("/undecodable", int(0)), ("/wrong_values", int(0))]),
            passes("continued-later", ["reads-atlas-fixture", "continued-later"], &[("/byte_identical", yes())]),
            refuses(["reads-atlas-fixture", "neg-other-query"], 346),
            refuses(["demand-fixture", "neg-new-release"], 346),
            refuses(["reads-atlas-fixture", "neg-import"], 524),
            passes("census", ["atlas-fixture", "gaps"], &[("/ok", yes()), ("/differing_cells", int(0))]),
            passes("ignorance-map", ["atlas-fixture", "data-gaps"], &[("/ok", yes()), ("/differing_cells", int(0))]),
            passes(
                "atlas-unchanged",
                ["atlas-fixture", "unchanged"],
                &[("/ledger_unchanged", yes()), ("/artifacts_unchanged", yes())],
            ),
            passes("demand-unchanged", ["demand-fixture", "unchanged"], &[("/captures_unchanged", yes())]),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> Tables {
        let truth = |state: &str, planted: &str| Truth {
            jurisdiction: None,
            state: state.into(),
            access: "BulkDownload".into(),
            source: "1.01".into(),
            planted: planted.into(),
        };
        let attribute = |site: &str, name: &str| (site.to_owned(), name.to_owned());
        Tables {
            attributes: BTreeMap::from([
                (attribute("S-1", "capacity"), truth("Known", "40")),
                (attribute("S-2", "capacity"), truth("Unknown", "3..9")),
                (attribute("S-10", "capacity"), truth("Estimated", "35..45")),
            ]),
            sites: vec![
                (1, "Cemetery".into(), Some("US-TX".into())),
                (2, "Crematory".into(), None),
                (10, "Crematory".into(), Some("US-TX".into())),
            ],
            cells: BTreeMap::from([(
                ("US-OK".to_owned(), "v3".to_owned()),
                BTreeMap::from([(SLOT.to_owned(), 14.0)]),
            )]),
        }
    }

    fn found(site: &str, state: &str, repr: &str) -> BTreeMap<&'static str, u64> {
        let tables = tables();
        let claim = parse_json(&format!(
            "{{\"support\":\"s\",\"unit\":\"count\",\"as_of\":\"t\",\"repr\":{repr}}}"
        ))
        .unwrap();
        let record = Record::parse("0\t1\t0\t-\tatlas node show S-1\t0\t{}").unwrap();
        let mut audit = Audit::default();
        let truth = tables.attributes.get(&(site.into(), "capacity".into()));
        audit.shown(&record, "capacity", truth, state, Some(&claim));
        audit.findings
    }

    #[test]
    fn a_number_stands_only_where_the_rule_has_one() {
        let interval =
            |lo: &str, hi: &str| format!("{{\"repr_kind\":\"interval\",\"lo\":{lo},\"hi\":{hi}}}");
        let only = "{\"repr_kind\":\"state_only\",\"state\":\"unknown\"}";
        assert!(found("S-1", "known", &interval("40.0", "40.0")).is_empty());
        assert!(found("S-10", "estimated", &interval("35.0", "45.0")).is_empty());
        assert!(found("S-2", "unknown", only).is_empty());
        assert_eq!(
            found("S-1", "known", &interval("41.0", "41.0")),
            BTreeMap::from([("wrong_values", 1)])
        );
        assert_eq!(
            found("S-2", "unknown", &interval("3.0", "9.0")),
            BTreeMap::from([("naked_numbers", 1)])
        );
        assert_eq!(
            found("S-10", "estimated", &interval("40.0", "40.0")),
            BTreeMap::from([("naked_numbers", 1), ("wrong_values", 1)])
        );
        assert_eq!(
            found("S-2", "known", only),
            BTreeMap::from([("wrong_states", 1)])
        );
    }

    #[test]
    fn a_query_lists_what_the_tables_say_in_site_order() {
        let tables = tables();
        let wanted = |archive: &str, argv: &str| {
            tables.wanted(archive, &argv.split(' ').collect::<Vec<_>>())
        };
        assert_eq!(
            wanted("-", "atlas search --limit 5"),
            ["S-1", "S-2", "S-10"]
        );
        assert_eq!(
            wanted("-", "atlas search --state US-TX --kind Crematory"),
            ["S-10"]
        );
        assert_eq!(wanted("-", "atlas search --state Unknown"), ["S-2"]);
        assert_eq!(wanted("-", "atlas node show S-2"), ["capacity"]);
        assert!(wanted("-", "atlas node show S-2 --attr acreage").is_empty());
        assert_eq!(wanted("exact", "demand show --geo US-OK"), [SLOT]);
        assert!(wanted("exact", "demand show --geo US-WY").is_empty());
        assert_eq!(wanted("protected", "demand show --geo US-NV"), [SLOT]);
    }

    #[test]
    fn the_latest_release_is_the_one_out_at_the_cutoff() {
        let at = |cut: i64| {
            let cut = (demand::RELEASE + cut).to_string();
            release(&["demand", "show", "--as-of", &cut], 3)
        };
        assert_eq!([at(1), at(demand::WEEK), at(9 * demand::WEEK)], [0, 1, 2]);
        assert_eq!(release(&["demand", "show"], 2), 1);
    }

    #[test]
    fn an_empty_or_one_sided_sample_never_passes() {
        let (ok, line) = Audit::default().report();
        assert!(!ok);
        let report = parse_json(line.trim()).unwrap();
        assert_eq!(
            list(&report, &["classes_missing"]).unwrap().len(),
            CLASSES.len()
        );
        let mut whole = Audit {
            renders: RENDERS,
            classes: BTreeSet::from(CLASSES),
            ..Audit::default()
        };
        assert!(whole.report().0);
        whole.classes.remove("Zero");
        assert!(!whole.report().0);
    }

    #[test]
    fn the_draws_repeat_and_use_every_kind_of_read() {
        let take = |seed: u64| -> Vec<(&'static str, Vec<String>)> {
            let mut random = Random::new(seed);
            (0..200).map(|_| draw(&mut random, 56)).collect()
        };
        assert_eq!(take(75), take(75));
        assert_ne!(take(75), take(76));
        let kinds: BTreeSet<(&str, String)> = take(75)
            .into_iter()
            .map(|(archive, words)| (archive, words[1].clone()))
            .collect();
        assert_eq!(kinds.len(), 4);
    }

    #[test]
    fn the_scenario_expects_each_alteration_to_be_found() {
        let script = e2e_script();
        assert_eq!(script.name, "m0-reads-atlas");
        assert_eq!(
            script
                .steps
                .iter()
                .filter(|step| step.name.starts_with("neg-"))
                .count(),
            8
        );
    }
}
