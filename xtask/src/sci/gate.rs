//! `e2e:gate-pub-01` (BD-040): the clauses of `GATE-PUB-01` through the compiled `fdcare-ingest`.
//!
//! Three synthetic documents carry figures SCI has published, as recorded in `planning/research` R4
//! and R7: the FY2025 amounts of `KAT-DC-19` with the restated 2024 comparable services, the FY2024
//! revenue with the first ones, and twenty figures for nine months of 2026. The last one is laid out like
//! a filed exhibit, and the binary finds its figures by label from a template without amounts. The binary
//! retains all three, counts its own extraction and writes one `FMT-ISSUER-MIRROR-1` file. That file is then read here by
//! the codec in `fdcare-core`, and compared with the tables below figure by figure.
//!
//! The filings themselves are not in this repository, so this does not pass the gate. It shows that the
//! gate's arithmetic, its refusals and its coverage count work, and what is left is the documents.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use fdcare_core::ids::Digest32;
use fdcare_core::rights::issuer_mirror::{IssuerMirror, Rounding, Unit};

use super::{
    AS_OF, Document, FLOWS, Filing, Ingest, JsonValue, KAT, Output, Printed, RESIDUALS, TERMS,
    annual, as_published, capture, carrier, err, int, object, release, s, text, tree, verdict,
};
use crate::e2e::{Expect, PathPat, RefusalCode, Script, Step, parse_json};

const DETAIL: &str = "target/test-logs/gate-pub-01-figures.jsonl";
pub(super) const PHASES: [&str; 11] = [
    "pub-locate",
    "pub-retain",
    "pub-coverage",
    "pub-mirror",
    "pub-bases",
    "pub-replay",
    "pub-neg-splice",
    "pub-neg-left-out",
    "pub-neg-footing",
    "pub-neg-unit",
    "pub-neg-issuer",
];

const Y2024: &str = "2024-01-01/2024-12-31";
const Y2025: &str = "2025-01-01/2025-12-31";
const NINE: &str = "2026-01-01/2026-09-30";
const MILLIONS: &str = "USD_millions";
const BILLIONS: &str = "USD_billions";
const WHOLE: &str = "consolidated";
const TRUST: &str = "trust-investments-total";

/// `(cell, measure, support, unit, period, comparable base, value)`.
type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Option<i64>,
    &'static str,
);

/// Comparable services in the FY2025 report, where the 2024 figure is restated on the 2025 base. The
/// report already has a cell `services` (a flow of its contract liability), and a recipe's cells are
/// one per id.
#[rustfmt::skip]
const RESTATED: [Row; 2] = [
    ("comparable-services", "comparable-services", WHOLE, "count", Y2025, Some(2025), "347,696"),
    ("comparable-services-restated", "comparable-services", WHOLE, "count", Y2024, Some(2025), "350,607"),
];

#[rustfmt::skip]
const PRIOR: [Row; 4] = [
    ("revenue", "revenue", WHOLE, MILLIONS, Y2024, None, "4,186.4"),
    ("funeral", "funeral-revenue", WHOLE, MILLIONS, Y2024, None, "2,324.2"),
    ("cemetery", "cemetery-revenue", WHOLE, MILLIONS, Y2024, None, "1,862.2"),
    ("services", "comparable-services", WHOLE, "count", Y2024, Some(2024), "347,894"),
];

#[rustfmt::skip]
pub(super) const NINE_MONTHS: [Row; 20] = [
    ("revenue", "revenue", WHOLE, MILLIONS, NINE, None, "3,307.0"),
    ("funeral", "funeral-revenue", WHOLE, MILLIONS, NINE, None, "1,838.0"),
    ("cemetery", "cemetery-revenue", WHOLE, MILLIONS, NINE, None, "1,469.0"),
    ("atneed-property", "atneed-property-revenue", WHOLE, MILLIONS, NINE, None, "109.8"),
    ("atneed-goods", "atneed-goods-revenue", WHOLE, MILLIONS, NINE, None, "216.5"),
    ("preneed-property", "preneed-property-revenue", WHOLE, MILLIONS, NINE, None, "666.8"),
    ("preneed-goods", "preneed-goods-revenue", WHOLE, MILLIONS, NINE, None, "343.5"),
    ("cemetery-other", "cemetery-other-revenue", WHOLE, MILLIONS, NINE, None, "132.4"),
    ("services", "services", WHOLE, "count", NINE, None, "267,311"),
    ("services-prior", "services", WHOLE, "count", "2025-01-01/2025-09-30", None, "269,504"),
    ("operating-cash", "operating-cash-flow", WHOLE, MILLIONS, NINE, None, "869.3"),
    ("capex", "capital-spending", WHOLE, MILLIONS, NINE, None, "275.0"),
    ("capex-field", "capital-spending-field", WHOLE, MILLIONS, NINE, None, "80.5"),
    ("capex-cemetery", "capital-spending-cemetery", WHOLE, MILLIONS, NINE, None, "127.6"),
    ("capex-digital", "capital-spending-digital", WHOLE, MILLIONS, NINE, None, "18.0"),
    ("preneed-income", "preneed-trust-income", WHOLE, MILLIONS, NINE, None, "181.6"),
    ("care-income", "care-trust-income", WHOLE, MILLIONS, NINE, None, "99.1"),
    ("trust", "trust-total", TRUST, BILLIONS, "2026-09-30", None, "8.52"),
    ("trust-preneed", "trust-preneed", TRUST, BILLIONS, "2026-09-30", None, "6.06"),
    ("trust-care", "trust-care", TRUST, BILLIONS, "2026-09-30", None, "2.47"),
];

pub(super) const PRIOR_REPORT: Document = Document {
    name: "fy2024",
    accession: "0000089089-25-000001",
    form: "10-K",
    filed: "2025-02-13",
    issuer: 89_089,
    sums: &[("revenue-sum", "revenue", &[("funeral", 1), ("cemetery", 1)])],
    rounded: &[],
    gaps: &[],
};

/// The two trust figures add up to 8.53, and SCI prints 8.52.
pub(super) const NINE_MONTH_RELEASE: Document = Document {
    name: "9m-2026",
    accession: "0000089089-26-000002",
    form: "8-K",
    filed: "2026-10-28",
    issuer: 89_089,
    sums: &[
        ("revenue-sum", "revenue", &[("funeral", 1), ("cemetery", 1)]),
        (
            "cemetery-sum",
            "cemetery",
            &[
                ("atneed-property", 1),
                ("atneed-goods", 1),
                ("preneed-property", 1),
                ("preneed-goods", 1),
                ("cemetery-other", 1),
            ],
        ),
        (
            "trust-sum",
            "trust",
            &[("trust-preneed", 1), ("trust-care", 1)],
        ),
    ],
    rounded: &["trust-sum"],
    gaps: &[],
};

/// The eight identities of `KAT-DC-19` and the published sums each one is made of.
#[rustfmt::skip]
pub(super) const EIGHT: [(&str, &[&str]); 8] = [
    ("roll-forward", &["closing-balance"]),
    ("trust-investments", &["trust-gross-sum", "trust-net-sum", "trust-total-sum"]),
    ("fair-value", &["fair-value-sum"]),
    ("deferred-revenue", &["deferred-revenue"]),
    ("funeral-revenue", &["funeral-core-sum", "funeral-total-sum"]),
    ("cemetery-revenue", &["cemetery-core-sum", "cemetery-total-sum"]),
    ("total-revenue", &["total-revenue-sum"]),
    ("backlog", &["backlog-trust-sum", "backlog"]),
];

pub(super) fn printed(rows: &[Row]) -> Vec<Printed> {
    rows.iter()
        .map(|&(id, measure, support, unit, period, base, value)| {
            let (start, end) = match period.split_once('/') {
                Some((start, end)) => (Some(start), end),
                None => (None, period),
            };
            Printed {
                id,
                measure,
                support,
                unit,
                start,
                end,
                base,
                value: value.to_owned(),
            }
        })
        .collect()
}

/// The three documents in the order the scenario keeps their bundles.
pub(super) fn library() -> Result<Vec<(&'static Document, Vec<Printed>)>, String> {
    let mut report = annual(as_published)?;
    report.extend(printed(&RESTATED));
    Ok(vec![
        (&KAT, report),
        (&PRIOR_REPORT, printed(&PRIOR)),
        (&NINE_MONTH_RELEASE, printed(&NINE_MONTHS)),
    ])
}

pub(super) fn plain(value: &str) -> String {
    value.replace(',', "")
}

/// Cells with one measure, support, unit and base form one series, whichever filing they are in.
pub(super) fn series_id(cell: &Printed) -> String {
    let base = cell.base.map_or(String::new(), |year| format!(".{year}"));
    format!("{}.{}.{}{base}", cell.measure, cell.support, cell.unit)
}

/// By series: its measure, and the bundle and id of each of its cells.
pub(super) type Members = BTreeMap<String, (String, Vec<(String, &'static str)>)>;

fn members(bundles: &[String]) -> Result<Members, String> {
    let library = library()?;
    let cells = library.iter().map(|(_, cells)| cells.as_slice());
    Ok(members_of(bundles, cells))
}

/// The series of `documents`, each retained under the bundle in the same place.
pub(super) fn members_of<'a>(
    bundles: &[String],
    documents: impl Iterator<Item = &'a [Printed]>,
) -> Members {
    let mut all = Members::new();
    for (bundle, cells) in bundles.iter().zip(documents) {
        for cell in cells {
            all.entry(series_id(cell))
                .or_insert_with(|| (cell.measure.to_owned(), Vec::new()))
                .1
                .push((bundle.clone(), cell.id));
        }
    }
    all
}

pub(super) fn mirror(ingest: &Ingest, members: &Members) -> Result<Output, String> {
    let series = members
        .iter()
        .map(|(id, (measure, cells))| {
            let cells = cells
                .iter()
                .map(|(bundle, cell)| object([("bundle", s(bundle)), ("cell", s(cell))]))
                .collect();
            object([
                ("id", s(id)),
                ("measure", s(measure)),
                ("cells", JsonValue::Array(cells)),
            ])
        })
        .collect();
    let recipe = object([
        ("schema", s("fdcare.issuer-mirror-recipe/1")),
        ("series", JsonValue::Array(series)),
    ])
    .to_canonical_json()
    .into_bytes();
    ingest.call(&[
        "edgar-mirror",
        "--root",
        &ingest.path("archive"),
        "--recipe",
        &ingest.put("mirror-recipe.json", &recipe)?,
        "--recipe-digest",
        &Digest32::blake3(&recipe).to_hex(),
    ])
}

/// Have the binary find the release's figures, optionally with the line of one cell renamed.
pub(super) fn locate(
    ingest: &Ingest,
    repo_root: &Path,
    renamed: Option<&str>,
) -> Result<(Filing, Output), String> {
    let cells = printed(&NINE_MONTHS);
    let document = release::page(&cells, renamed)?.into_bytes();
    let manifest = capture(repo_root, &NINE_MONTH_RELEASE, &document)?
        .to_canonical_json()
        .into_bytes();
    let template = release::template(&NINE_MONTH_RELEASE, &cells)?;
    let out = ingest.locate(&NINE_MONTH_RELEASE, &manifest, &document, &template, AS_OF)?;
    let filing = Filing {
        manifest,
        document,
        terms: TERMS.to_vec(),
        recipe: out.1.clone().into_bytes(),
    };
    Ok((filing, out))
}

/// What the binary says it read for each cell, and the checks it left out.
pub(super) fn reported(stderr: &str) -> Result<(BTreeMap<String, String>, Vec<String>), String> {
    let mut cells = BTreeMap::new();
    let mut left_out = Vec::new();
    for line in stderr.lines() {
        let line = parse_json(line).map_err(err)?;
        let id = text(&line, "id")?;
        if text(&line, "record")? == "check" {
            left_out.push(id);
        } else {
            let said = text(&line, "value").or_else(|_| text(&line, "status"))?;
            cells.insert(id, said);
        }
    }
    Ok((cells, left_out))
}

/// Every figure is found by its label, and a line that was renamed is reported and not guessed at.
fn check_locate(
    ingest: &Ingest,
    altered: &Ingest,
    repo_root: &Path,
) -> Result<(bool, String), String> {
    let cells = printed(&NINE_MONTHS);
    let template = release::template(&NINE_MONTH_RELEASE, &cells)?;
    let template = String::from_utf8(template).map_err(err)?;
    let amounts = cells
        .iter()
        .filter(|cell| template.contains(&cell.value))
        .count();
    let as_printed = |said: &BTreeMap<String, String>| {
        let same = |cell: &&Printed| said.get(cell.id) == Some(&plain(&cell.value));
        cells.iter().filter(same).count()
    };
    let (_, (exit, _, stderr)) = locate(ingest, repo_root, None)?;
    let (said, left_out) = reported(&stderr)?;
    let found = as_printed(&said);
    let (_, (renamed_exit, _, stderr)) = locate(altered, repo_root, Some("preneed-property"))?;
    let (said, without) = reported(&stderr)?;
    let renamed = as_printed(&said);
    let reason = said.get("preneed-property").map_or("", String::as_str);
    let ok = (exit, found, amounts) == (0, NINE_MONTHS.len(), 0)
        && left_out.is_empty()
        && (renamed_exit, renamed + 1, reason) == (4, found, "no_row")
        && without == ["cemetery-sum"];
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"found\":{found},\"amounts_in_template\":{amounts},\"one_line_renamed\":{{\"found\":{renamed},\"missing\":\"{reason}\",\"sums_left_out\":{},\"exit\":{renamed_exit}}}}}\n",
            without.len()
        ),
    ))
}

/// The nine-month release's pinned cells. The amounts, units, supports and periods are the table's;
/// only places and digests come from the binary.
fn pinned(ingest: &Ingest, bundle: &str) -> Result<Vec<BTreeMap<String, JsonValue>>, String> {
    let root = ingest.path("archive");
    let (_, stdout, stderr) =
        ingest.call(&["edgar-replay", "--root", &root, "--bundle", bundle])?;
    let mut lines = stdout.lines().map(|line| parse_json(line).map_err(err));
    let header = lines.next().ok_or(stderr)??;
    let document = text(&header, "document_blake3")?;
    let mut read = BTreeMap::new();
    for line in lines {
        let line = line?;
        if text(&line, "record")? == "cell" {
            read.insert(text(&line, "id")?, line);
        }
    }
    printed(&NINE_MONTHS)
        .into_iter()
        .map(|cell| {
            let found = read
                .get(cell.id)
                .and_then(JsonValue::as_object)
                .ok_or_else(|| format!("{} was not extracted", cell.id))?;
            let mut row = BTreeMap::from(
                [
                    ("id", s(cell.id)),
                    ("cell_id", s(cell.id)),
                    ("bundle_digest", s(bundle)),
                    ("document_blake3", s(&document)),
                    ("value", s(&plain(&cell.value))),
                    ("unit", s(cell.unit)),
                    ("support", s(cell.support)),
                    ("period_start", cell.start.map_or(JsonValue::Null, s)),
                    ("period_end", s(cell.end)),
                    ("comparable_base_year", JsonValue::Null),
                ]
                .map(|(key, value)| (key.to_owned(), value)),
            );
            for key in [
                "start",
                "end",
                "cell_digest",
                "context_digest",
                "extraction_digest",
            ] {
                let value = found
                    .get(key)
                    .ok_or_else(|| format!("a cell has no {key}"))?;
                row.insert(key.to_owned(), value.clone());
            }
            Ok(row)
        })
        .collect()
}

/// Matched cells, listed mismatches, whether 95% was reached and the exit code.
fn coverage(
    ingest: &Ingest,
    bundle: &str,
    expected: &[BTreeMap<String, JsonValue>],
) -> Result<(i128, Vec<String>, bool, i32), String> {
    let rows = expected.iter().cloned().map(JsonValue::Object).collect();
    let recipe = object([
        ("schema", s("fdcare.edgar-corpus/1")),
        ("id", s("synthetic-9m-2026")),
        ("bundles", JsonValue::Array(vec![s(bundle)])),
        ("expected", JsonValue::Array(rows)),
    ])
    .to_canonical_json()
    .into_bytes();
    let (exit, stdout, stderr) = ingest.call(&[
        "edgar-corpus",
        "--root",
        &ingest.path("archive"),
        "--recipe",
        &ingest.put("corpus.json", &recipe)?,
        "--recipe-digest",
        &Digest32::blake3(&recipe).to_hex(),
    ])?;
    let mut found = None;
    let mut wrong = Vec::new();
    for line in stdout.lines() {
        let line = parse_json(line).map_err(err)?;
        match text(&line, "record")?.as_str() {
            "corpus" => {
                let of = |key: &str| line.as_object().and_then(|row| row.get(key));
                found = of("matched_cells")
                    .and_then(JsonValue::as_i128)
                    .zip(of("threshold_met").and_then(JsonValue::as_bool));
            }
            "corpus_cell" if text(&line, "status")? != "Matched" => {
                wrong.push(text(&line, "id")?);
            }
            _ => {}
        }
    }
    let (matched, met) = found.ok_or_else(|| format!("edgar-corpus exited {exit}: {stderr}"))?;
    Ok((matched, wrong, met, exit))
}

fn check_coverage(ingest: &Ingest, bundle: &str) -> Result<(bool, String), String> {
    let mut expected = pinned(ingest, bundle)?;
    let all = coverage(ingest, bundle, &expected)?;
    expected[4].insert("value".to_owned(), s("216.6"));
    let one = coverage(ingest, bundle, &expected)?;
    expected[8].insert("unit".to_owned(), s("USD"));
    let two = coverage(ingest, bundle, &expected)?;
    let (first, second) = ("atneed-goods".to_owned(), "services".to_owned());
    let ok = all == (20, Vec::new(), true, 0)
        && one == (19, vec![first.clone()], true, 4)
        && two == (18, vec![first, second], false, 4);
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"pinned\":{},\"extracted\":{},\"one_wrong\":{},\"one_wrong_reaches_95\":{},\"two_wrong\":{},\"two_wrong_reaches_95\":{}}}\n",
            expected.len(),
            all.0,
            one.0,
            one.2,
            two.0,
            two.2
        ),
    ))
}

fn open(ingest: &Ingest) -> Result<(Vec<u8>, IssuerMirror), String> {
    let bytes = fs::read(ingest.dir.join("mirror.csv")).map_err(err)?;
    let mirror = IssuerMirror::open(&bytes, Digest32::blake3(&bytes)).map_err(err)?;
    Ok((bytes, mirror))
}

/// Read the mirror with the core codec and hold every figure and sum against the tables above.
fn check_mirror(ingest: &Ingest, exit: i32, repo_root: &Path) -> Result<(bool, String), String> {
    let (_, mirror) = open(ingest)?;
    let parts = mirror.parts();
    let mut detail = String::new();
    let mut record = |fields: JsonValue| {
        detail.push_str(&fields.to_canonical_json());
        detail.push('\n');
    };
    let held: BTreeMap<_, _> = parts
        .cells
        .iter()
        .map(|cell| ((cell.accession.as_str(), cell.cell.as_str()), cell))
        .collect();
    let mut listed = 0;
    let mut equal = 0;
    for (document, cells) in library()? {
        for cell in cells {
            let found = held.get(&(document.accession, cell.id));
            let same = found.is_some_and(|found| {
                found.series == series_id(&cell)
                    && found.value.to_string() == plain(&cell.value)
                    && found.period_start.map(|day| day.to_string()).as_deref() == cell.start
                    && found.period_end.to_string() == cell.end
                    && found.comparable_base_year.map(i64::from) == cell.base
            });
            listed += 1;
            equal += usize::from(same);
            record(object([
                ("record", s("figure")),
                ("filing", s(document.name)),
                ("cell", s(cell.id)),
                ("expected", s(&plain(&cell.value))),
                (
                    "extracted",
                    found.map_or(JsonValue::Null, |cell| s(&cell.value.to_string())),
                ),
                ("equal", JsonValue::Bool(same)),
            ]));
        }
    }
    let identity = |document: &Document, id: &str| {
        parts
            .identities
            .iter()
            .find(|row| row.accession == document.accession && row.id == id)
    };
    let exact = |document: &Document, id: &str| {
        identity(document, id)
            .is_some_and(|row| row.rounding == Rounding::Exact && row.residual.is_zero())
    };
    // The roll-forward spans two balances and a year, and total revenue two segments. No published
    // table adds these up in one place, so they are added up here from the mirror's own figures.
    let thousands = |cell: &str| -> Result<i128, String> {
        held.get(&(KAT.accession, cell))
            .filter(|cell| cell.value.places() == 0)
            .map(|cell| cell.value.coefficient())
            .ok_or_else(|| format!("the mirror has no whole {cell}"))
    };
    let flows = FLOWS
        .iter()
        .try_fold(thousands("opening")?, |sum, (cell, sign)| {
            Ok::<_, String>(sum + i128::from(*sign) * thousands(cell)?)
        })?;
    let segments = thousands("funeral-total")? + thousands("cemetery-total")?;
    let mut eight = 0;
    for (name, sums) in EIGHT {
        let across = match name {
            "roll-forward" => flows == 7_563_664 && thousands("closing")? == flows,
            "total-revenue" => segments == 4_309_234 && thousands("total-revenue")? == segments,
            _ => true,
        };
        let holds = across && sums.iter().all(|id| exact(&KAT, id));
        eight += usize::from(holds);
        record(object([
            ("record", s("kat-dc-19")),
            ("identity", s(name)),
            ("published_sums", int(sums.len())),
            ("exact", JsonValue::Bool(holds)),
        ]));
    }
    let gap = |id: &str| {
        identity(&KAT, id)
            .filter(|row| row.rounding == Rounding::Conflicted)
            .map_or(0, |row| row.residual.coefficient())
    };
    let gaps = RESIDUALS
        .iter()
        .all(|(id, .., gap_is)| gap(id) == i128::from(*gap_is));
    let nine =
        exact(&NINE_MONTH_RELEASE, "revenue-sum") && exact(&NINE_MONTH_RELEASE, "cemetery-sum");
    let rounded = identity(&NINE_MONTH_RELEASE, "trust-sum")
        .map_or(String::new(), |row| row.residual.to_string());
    let path = repo_root.join(DETAIL);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(err)?;
    }
    fs::write(path, detail).map_err(err)?;
    let ok = equal == listed
        && parts.cells.len() == listed
        && eight == EIGHT.len()
        && gaps
        && nine
        && rounded == "-0.01"
        && mirror.degraded()
        && exit == 4;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"filings\":{},\"figures\":{listed},\"as_published\":{equal},\"kat_dc_19\":{eight},\"of\":{},\"preneed_gap\":{},\"care_gap\":{},\"nine_months_foot\":{nine},\"rounding_residual\":\"{rounded}\",\"ingest_exit\":{exit}}}\n",
            parts.filings.len(),
            EIGHT.len(),
            gap("preneed-gap"),
            gap("care-gap"),
        ),
    ))
}

/// `KAT-DC-33`: each base has its own history, and there is none without a base.
fn check_bases(ingest: &Ingest) -> Result<(bool, String), String> {
    let (mut bytes, mirror) = open(ingest)?;
    let on = |base| {
        mirror
            .history(89_089, "comparable-services", WHOLE, Unit::Count, base)
            .map(|cells| {
                let values: Vec<String> = cells.iter().map(|cell| cell.value.to_string()).collect();
                values.join(",")
            })
            .map_err(|refusal| refusal.code_num)
    };
    let (first, second, none) = (on(Some(2024)), on(Some(2025)), on(None));
    // The pin of the file that was written, and one figure changed since.
    let pin = Digest32::blake3(&bytes);
    let text = String::from_utf8(bytes.clone()).map_err(err)?;
    let at = text.find(",347894,").ok_or("the mirror has no 347894")? + 1;
    bytes[at] = b'9';
    let altered = IssuerMirror::open(&bytes, pin)
        .err()
        .map_or(0, |refusal| refusal.code_num);
    let ok = first.as_deref() == Ok("347894")
        && second.as_deref() == Ok("350607,347696")
        && none == Err(261)
        && altered == 235;
    let shown = |found: Result<String, u16>| found.unwrap_or_else(|code| code.to_string());
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"base_2024\":\"{}\",\"base_2025\":\"{}\",\"no_base_named\":\"{}\",\"altered_file\":{altered}}}\n",
            shown(first),
            shown(second),
            shown(none)
        ),
    ))
}

/// The nine-month release with one cell changed, offered to `edgar-retain`.
fn altered_release(
    ingest: &Ingest,
    repo_root: &Path,
    edit: impl FnOnce(&mut Document, &mut [Printed]),
) -> Result<Output, String> {
    let mut document = NINE_MONTH_RELEASE;
    let mut cells = printed(&NINE_MONTHS);
    edit(&mut document, &mut cells);
    ingest.retain(&carrier(repo_root, &document, &cells)?)
}

pub(super) fn run(phase: &str, main: &Ingest, repo_root: &Path) -> Result<Output, String> {
    let ingest = Ingest {
        binary: main.binary.clone(),
        dir: main.dir.join("gate"),
    };
    let scratch = Ingest {
        binary: main.binary.clone(),
        dir: main.dir.join("altered").join(phase),
    };
    let recorded =
        |name: &str| fs::read_to_string(ingest.dir.join(name)).map_err(|e| format!("{name}: {e}"));
    let bundles = || -> Result<Vec<String>, String> {
        Ok(recorded("bundles.txt")?
            .lines()
            .map(str::to_owned)
            .collect())
    };
    match phase {
        "pub-locate" => check_locate(&ingest, &scratch, repo_root).map(verdict),
        "pub-retain" => {
            let mut digests = String::new();
            let mut exits = Vec::new();
            for (document, cells) in library()? {
                let filing = if document.name == NINE_MONTH_RELEASE.name {
                    locate(&ingest, repo_root, None)?.0
                } else {
                    carrier(repo_root, document, &cells)?
                };
                let out = ingest.retain(&filing)?;
                if !matches!(out.0, 0 | 4) {
                    return Ok(out);
                }
                digests += &text(&parse_json(out.1.trim()).map_err(err)?, "bundle_digest")?;
                digests.push('\n');
                exits.push(out.0);
            }
            ingest.put("bundles.txt", digests.as_bytes())?;
            ingest.put("archive.txt", tree(&ingest.dir.join("archive"))?.as_bytes())?;
            // Only the annual report carries figures that disagree with each other.
            let ok = exits == [4, 0, 0];
            Ok(verdict((
                ok,
                format!(
                    "{{\"ok\":{ok},\"filings\":{},\"exits\":{exits:?}}}\n",
                    exits.len()
                ),
            )))
        }
        "pub-coverage" => {
            let bundles = bundles()?;
            let release = bundles.last().ok_or("no bundle was retained")?;
            check_coverage(&ingest, release).map(verdict)
        }
        "pub-mirror" => {
            let (exit, stdout, stderr) = mirror(&ingest, &members(&bundles()?)?)?;
            if !matches!(exit, 0 | 4) {
                return Ok((exit, stdout, stderr));
            }
            ingest.put("mirror.csv", stdout.as_bytes())?;
            check_mirror(&ingest, exit, repo_root).map(verdict)
        }
        "pub-bases" => check_bases(&ingest).map(verdict),
        "pub-replay" => {
            let (_, again, _) = mirror(&ingest, &members(&bundles()?)?)?;
            let same = again == recorded("mirror.csv")?;
            let kept = recorded("archive.txt")? == tree(&ingest.dir.join("archive"))?;
            let ok = same && kept;
            Ok(verdict((
                ok,
                format!("{{\"ok\":{ok},\"byte_identical\":{same},\"archive_unchanged\":{kept}}}\n"),
            )))
        }
        "pub-neg-splice" | "pub-neg-left-out" => {
            let mut members = members(&bundles()?)?;
            let on = |year: i64| format!("comparable-services.{WHOLE}.count.{year}");
            let (_, first) = members.remove(&on(2024)).ok_or("no 2024 base")?;
            if phase == "pub-neg-splice" {
                members
                    .get_mut(&on(2025))
                    .ok_or("no 2025 base")?
                    .1
                    .extend(first);
            }
            mirror(&ingest, &members)
        }
        "pub-neg-footing" => altered_release(&scratch, repo_root, |_, cells| {
            cells[0].value = "3,307.1".to_owned();
        }),
        "pub-neg-unit" => altered_release(&scratch, repo_root, |_, cells| {
            cells[1].unit = "USD_thousands";
        }),
        "pub-neg-issuer" => altered_release(&scratch, repo_root, |document, _| {
            // Hillenbrand, which sold its casket business in 2023.
            document.issuer = 47_518;
        }),
        other => Err(format!("phase '{other}' is listed but does nothing")),
    }
}

/// `e2e:gate-pub-01`.
#[must_use]
pub fn e2e_script() -> Script {
    let step = |phase: &str, paths: &[(&str, JsonValue)]| {
        let expect = paths
            .iter()
            .try_fold(Expect::ok(), |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("GATE-PUB-01 expectation");
        Step::new(
            phase,
            vec!["xtask".into(), "sci-fixture".into(), phase.into()],
            expect,
        )
    };
    let refuse = |phase: &str, exit: i32, code: u16| {
        let mut step = step(phase, &[]);
        step.expect = Expect::ok()
            .with_exit(exit)
            .with_refusal(RefusalCode::from_u16(code));
        step
    };
    let yes = || JsonValue::Bool(true);
    let mut read = step(
        "pub-mirror",
        &[
            ("/ok", yes()),
            ("/filings", int(3)),
            ("/figures", int(79)),
            ("/as_published", int(79)),
            ("/kat_dc_19", int(8)),
            ("/preneed_gap", int(14_559)),
            ("/care_gap", int(17_106)),
            ("/nine_months_foot", yes()),
            ("/rounding_residual", s("-0.01")),
            ("/ingest_exit", int(4)),
        ],
    );
    read.expect = read.expect.with_evidence(PathPat::Exact(DETAIL.to_owned()));
    Script {
        name: "gate-pub-01".to_owned(),
        description: "The clauses of GATE-PUB-01 through fdcare-ingest, over synthetic documents that carry 79 figures SCI has published: the eight KAT-DC-19 identities and nine months of 2026 foot, the nine-month figures are found by label, two gaps stay conflicted, comparable services stay on their own base year, and 95% coverage is counted. The real filings are not here, so the gate stays open".to_owned(),
        world_id: "sim-gate-pub-01-001".to_owned(),
        seed: 40,
        steps: vec![
            step(
                "pub-locate",
                &[
                    ("/ok", yes()),
                    ("/found", int(20)),
                    ("/amounts_in_template", int(0)),
                    ("/one_line_renamed/found", int(19)),
                    ("/one_line_renamed/missing", s("no_row")),
                    ("/one_line_renamed/sums_left_out", int(1)),
                    ("/one_line_renamed/exit", int(4)),
                ],
            ),
            step("pub-retain", &[("/ok", yes()), ("/filings", int(3))]),
            step(
                "pub-coverage",
                &[
                    ("/ok", yes()),
                    ("/pinned", int(20)),
                    ("/extracted", int(20)),
                    ("/one_wrong", int(19)),
                    ("/one_wrong_reaches_95", yes()),
                    ("/two_wrong", int(18)),
                    ("/two_wrong_reaches_95", JsonValue::Bool(false)),
                ],
            ),
            read,
            step(
                "pub-bases",
                &[
                    ("/ok", yes()),
                    ("/base_2024", s("347894")),
                    ("/base_2025", s("350607,347696")),
                    ("/no_base_named", s("261")),
                    ("/altered_file", int(235)),
                ],
            ),
            step(
                "pub-replay",
                &[("/byte_identical", yes()), ("/archive_unchanged", yes())],
            ),
            refuse("pub-neg-splice", 3, 261),
            refuse("pub-neg-left-out", 8, 251),
            refuse("pub-neg-footing", 3, 144),
            refuse("pub-neg-unit", 8, 251),
            refuse("pub-neg-issuer", 8, 251),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fdcare_core::rights::issuer_mirror::Published;

    use super::super::{IDENTITIES, units};
    use super::*;

    #[test]
    fn the_nine_month_table_foots_before_any_binary_reads_it() {
        let value = |id: &str| {
            let row = NINE_MONTHS.iter().find(|row| row.0 == id).expect(id);
            units(row.6).expect("amount")
        };
        for (id, total, terms) in NINE_MONTH_RELEASE.sums {
            let sum: i64 = terms.iter().map(|(cell, sign)| sign * value(cell)).sum();
            let left = if *id == "trust-sum" { -1 } else { 0 };
            assert_eq!(value(total) - sum, left, "{id}");
        }
    }

    #[test]
    fn the_release_prints_each_figure_once_and_its_template_none() {
        let cells = printed(&NINE_MONTHS);
        let page = release::page(&cells, None).expect("page");
        let template = release::template(&NINE_MONTH_RELEASE, &cells).expect("template");
        let template = String::from_utf8(template).expect("text");
        for cell in &cells {
            let shown = |end| page.matches(&format!(">{}{end}", cell.value)).count();
            assert_eq!(shown('<') + shown('&'), 1, "{}", cell.id);
            assert!(!template.contains(&cell.value), "{}", cell.id);
        }
        let renamed = release::page(&cells, Some("preneed-property")).expect("page");
        assert!(!renamed.contains("Recognized preneed property"));
        assert!(renamed.contains("666.8"));
    }

    #[test]
    fn the_eight_identities_use_every_published_sum_once() {
        let used: Vec<&str> = EIGHT
            .iter()
            .flat_map(|(_, sums)| sums.iter().copied())
            .collect();
        let named: BTreeSet<&str> = used.iter().copied().collect();
        assert_eq!(used.len(), named.len());
        assert_eq!(named, IDENTITIES.iter().map(|row| row.0).collect());
    }

    #[test]
    fn every_figure_is_an_exact_decimal_of_one_series_and_period() {
        let mut figures = 0;
        let mut places = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (document, cells) in library().expect("library") {
            for cell in cells {
                Published::parse(&plain(&cell.value)).expect("decimal");
                Unit::parse(cell.unit).expect("unit");
                assert!(places.insert((document.accession, series_id(&cell), cell.end)));
                // The reader takes one cell for each id of a recipe and refuses a second (251).
                assert!(ids.insert((document.name, cell.id)), "{} {}", document.name, cell.id);
                figures += 1;
            }
        }
        assert_eq!(figures, 79);
    }

    #[test]
    fn every_phase_is_a_step_of_the_scenario() {
        let steps: Vec<String> = e2e_script()
            .steps
            .into_iter()
            .map(|step| step.name)
            .collect();
        assert_eq!(steps, PHASES);
    }
}
