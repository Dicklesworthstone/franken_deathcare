//! `e2e:sci-rollforward` (BD-006): `KAT-DC-19` through the compiled `fdcare-ingest` binary.
//!
//! The figures are Service Corporation International's published FY2025 amounts as recorded in
//! `planning/research/R4_franken_accounting_and_deathcare_pack.md`. The document that carries them
//! here is synthetic: the 10-K itself is not filed in this repository, so nothing below is a
//! reproduction of an SEC capture and nothing passes `GATE-PUB-01`. What runs is the real path:
//! `edgar-retain` authenticates and files the document, and `edgar-rollforward` replays it.
//!
//! Each expected sum is added up here from the table below, apart from the binary's arithmetic.

#![forbid(unsafe_code)]

pub mod blind;
pub mod gate;
pub mod kpi;
pub mod public;
mod release;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::TermsStatus;
use fdcare_core::rights::source_manifest::{CaptureStatus, SourceManifest};

use crate::e2e::{Expect, JsonValue, RefusalCode, Script, Step, parse_json};

const DIR: &str = "sci";
/// A filed SEC manifest supplies the source identity, rights and adapter fields.
const MANIFEST: &str = "data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl";
const AS_OF: &str = "2026-11-30";
const TERMS: &[u8] = b"Synthetic public filing terms for the offline KAT-DC-19 scenario";
const PHASES: [&str; 9] = [
    "retain",
    "rollforward",
    "replay",
    "neg-one-unit",
    "neg-mismatch",
    "neg-plug",
    "neg-missing-cell",
    "neg-dollars",
    "unchanged",
];
const USAGE: &str = "Usage: xtask sci-fixture <retain|rollforward|replay|neg-one-unit|neg-mismatch|neg-plug|neg-missing-cell|neg-dollars|unchanged>\n";

#[derive(Clone, Copy, PartialEq, Eq)]
enum When {
    Opening,
    Year,
    Closing,
}

/// `(cell, basis, period, value)`. Thousands of dollars, except the backlog in billions.
const CELLS: [(&str, &str, When, &str); 52] = [
    ("opening", "contract-liability", When::Opening, "6,917,695"),
    ("sales", "contract-liability", When::Year, "1,321,645"),
    ("income", "contract-liability", When::Year, "10,614"),
    ("acquired", "contract-liability", When::Year, "562,045"),
    ("services", "contract-liability", When::Year, "565,688"),
    ("contracts", "contract-liability", When::Year, "671,862"),
    ("refunds", "contract-liability", When::Year, "19,609"),
    ("fx", "contract-liability", When::Year, "975"),
    ("other", "contract-liability", When::Year, "7,849"),
    ("closing", "contract-liability", When::Closing, "7,563,664"),
    (
        "deferred-net",
        "contract-liability",
        When::Closing,
        "1,779,266",
    ),
    (
        "held-in-trust",
        "contract-liability",
        When::Closing,
        "5,784,398",
    ),
    (
        "trust-gross",
        "trust-investments",
        When::Closing,
        "8,197,570",
    ),
    (
        "trust-fair",
        "trust-investments",
        When::Closing,
        "7,965,010",
    ),
    ("trust-other", "trust-investments", When::Closing, "232,560"),
    (
        "trust-care",
        "trust-investments",
        When::Closing,
        "2,398,613",
    ),
    ("trust-net", "trust-investments", When::Closing, "5,798,957"),
    (
        "trust-receivable",
        "trust-investments",
        When::Closing,
        "1,561,836",
    ),
    (
        "trust-total",
        "trust-investments",
        When::Closing,
        "7,360,793",
    ),
    ("fair-value", "fair-value", When::Closing, "7,965,010"),
    ("fair-cost", "fair-value", When::Closing, "6,672,828"),
    ("fair-gains", "fair-value", When::Closing, "1,488,133"),
    ("fair-losses", "fair-value", When::Closing, "195,951"),
    (
        "revenue-net",
        "deferred-revenue",
        When::Closing,
        "1,779,266",
    ),
    (
        "revenue-gross",
        "deferred-revenue",
        When::Closing,
        "2,790,149",
    ),
    (
        "revenue-cancelable",
        "deferred-revenue",
        When::Closing,
        "1,010,883",
    ),
    ("funeral-atneed", "funeral-revenue", When::Year, "1,209,585"),
    ("funeral-preneed", "funeral-revenue", When::Year, "769,136"),
    ("funeral-core", "funeral-revenue", When::Year, "1,978,721"),
    // The research pack prints the next three amounts, and the three cemetery parts, without
    // naming their lines.
    ("funeral-other-1", "funeral-revenue", When::Year, "107,630"),
    ("funeral-other-2", "funeral-revenue", When::Year, "93,195"),
    ("funeral-other-3", "funeral-revenue", When::Year, "225,984"),
    ("funeral-total", "funeral-revenue", When::Year, "2,405,530"),
    ("cemetery-part-1", "cemetery-revenue", When::Year, "435,682"),
    ("cemetery-part-2", "cemetery-revenue", When::Year, "896,166"),
    ("cemetery-part-3", "cemetery-revenue", When::Year, "421,696"),
    ("cemetery-core", "cemetery-revenue", When::Year, "1,753,544"),
    ("cemetery-other", "cemetery-revenue", When::Year, "150,160"),
    (
        "cemetery-total",
        "cemetery-revenue",
        When::Year,
        "1,903,704",
    ),
    ("total-revenue", "total-revenue", When::Year, "4,309,234"),
    ("total-us", "total-revenue", When::Year, "4,095,100"),
    ("total-canada", "total-revenue", When::Year, "214,134"),
    ("backlog-deferred", "backlog", When::Closing, "1.78"),
    ("backlog-cancelable", "backlog", When::Closing, "1.01"),
    ("backlog-receipts", "backlog", When::Closing, "5.78"),
    ("backlog-allowance", "backlog", When::Closing, "0.29"),
    ("backlog-trust", "backlog", When::Closing, "8.28"),
    ("backlog-insurance", "backlog", When::Closing, "8.73"),
    ("backlog-total", "backlog", When::Closing, "17.01"),
    ("care-investments", "care-basis", When::Closing, "2,398,613"),
    ("care-corpus", "care-basis", When::Closing, "2,381,507"),
    (
        "preneed-investments",
        "preneed-basis",
        When::Closing,
        "5,798,957",
    ),
];
/// The preneed corpus is the same published amount as `held-in-trust`, read on its own basis.
const PRENEED_CORPUS: (&str, &str, When, &str) = (
    "preneed-corpus",
    "preneed-basis",
    When::Closing,
    "5,784,398",
);

/// Signed changes from opening to closing.
const FLOWS: [(&str, i64); 8] = [
    ("sales", 1),
    ("income", 1),
    ("acquired", 1),
    ("services", -1),
    ("contracts", -1),
    ("refunds", -1),
    ("fx", 1),
    ("other", 1),
];

type Sum = (&'static str, &'static str, &'static [(&'static str, i64)]);

/// Published identities that must hold exactly. The reader refuses a check named after a cell.
const IDENTITIES: [Sum; 13] = [
    (
        "closing-balance",
        "closing",
        &[("deferred-net", 1), ("held-in-trust", 1)],
    ),
    (
        "trust-gross-sum",
        "trust-gross",
        &[("trust-fair", 1), ("trust-other", 1)],
    ),
    (
        "trust-net-sum",
        "trust-net",
        &[("trust-gross", 1), ("trust-care", -1)],
    ),
    (
        "trust-total-sum",
        "trust-total",
        &[("trust-net", 1), ("trust-receivable", 1)],
    ),
    (
        "fair-value-sum",
        "fair-value",
        &[("fair-cost", 1), ("fair-gains", 1), ("fair-losses", -1)],
    ),
    (
        "deferred-revenue",
        "revenue-net",
        &[("revenue-gross", 1), ("revenue-cancelable", -1)],
    ),
    (
        "funeral-core-sum",
        "funeral-core",
        &[("funeral-atneed", 1), ("funeral-preneed", 1)],
    ),
    (
        "funeral-total-sum",
        "funeral-total",
        &[
            ("funeral-core", 1),
            ("funeral-other-1", 1),
            ("funeral-other-2", 1),
            ("funeral-other-3", 1),
        ],
    ),
    (
        "cemetery-core-sum",
        "cemetery-core",
        &[
            ("cemetery-part-1", 1),
            ("cemetery-part-2", 1),
            ("cemetery-part-3", 1),
        ],
    ),
    (
        "cemetery-total-sum",
        "cemetery-total",
        &[("cemetery-core", 1), ("cemetery-other", 1)],
    ),
    (
        "total-revenue-sum",
        "total-revenue",
        &[("total-us", 1), ("total-canada", 1)],
    ),
    (
        "backlog-trust-sum",
        "backlog-trust",
        &[
            ("backlog-deferred", 1),
            ("backlog-cancelable", 1),
            ("backlog-receipts", 1),
            ("backlog-allowance", -1),
        ],
    ),
    (
        "backlog",
        "backlog-total",
        &[("backlog-trust", 1), ("backlog-insurance", 1)],
    ),
];

type Gap = (&'static str, &'static str, &'static str, i64);

/// Published gaps nobody has explained. They are carried as `Conflicted`, never closed.
const RESIDUALS: [Gap; 2] = [
    ("care-gap", "care-investments", "care-corpus", 17_106),
    (
        "preneed-gap",
        "preneed-investments",
        "preneed-corpus",
        14_559,
    ),
];

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn s(value: &str) -> JsonValue {
    JsonValue::str(value)
}

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn int(value: usize) -> JsonValue {
    JsonValue::Int(value as i128)
}

fn cells() -> impl Iterator<Item = (&'static str, &'static str, When, &'static str)> {
    CELLS.into_iter().chain([PRENEED_CORPUS])
}

/// A printed amount as an integer number of its last digit.
fn units(value: &str) -> Result<i64, String> {
    value
        .replace([',', '.'], "")
        .parse()
        .map_err(|_| format!("{value} is not an amount"))
}

/// The same amount one unit of its last digit higher.
fn one_more(value: &str) -> Result<String, String> {
    let raised = units(value)? + 1;
    Ok(match value.split_once('.') {
        Some((_, decimals)) => {
            let digits = format!("{raised:0>width$}", width = decimals.len() + 1);
            let (whole, rest) = digits.split_at(digits.len() - decimals.len());
            format!("{whole}.{rest}")
        }
        None => raised.to_string(),
    })
}

fn sum(terms: &[(&str, i64)]) -> Result<i64, String> {
    let table: BTreeMap<_, _> = cells().map(|(id, _, _, value)| (id, value)).collect();
    terms.iter().try_fold(0, |total, (id, sign)| {
        Ok(total + sign * units(table.get(id).ok_or_else(|| format!("no cell {id}"))?)?)
    })
}

/// One filing and the recipe that selects its cells by byte range.
struct Filing {
    manifest: Vec<u8>,
    document: Vec<u8>,
    terms: Vec<u8>,
    recipe: Vec<u8>,
}

/// One figure as a document prints it, and what the recipe says it measures.
struct Printed {
    id: &'static str,
    measure: &'static str,
    support: &'static str,
    unit: &'static str,
    /// `None` for a balance at `end`.
    start: Option<&'static str>,
    end: &'static str,
    /// Base year of a comparable-location figure.
    base: Option<i64>,
    value: String,
}

/// A synthetic filing and the checks its recipe makes.
#[derive(Clone, Copy)]
struct Document {
    name: &'static str,
    accession: &'static str,
    form: &'static str,
    filed: &'static str,
    issuer: i128,
    sums: &'static [Sum],
    /// The sums whose total is printed rounded.
    rounded: &'static [&'static str],
    gaps: &'static [Gap],
}

const KAT: Document = Document {
    name: "kat-dc-19",
    accession: "0000089089-26-000001",
    form: "10-K",
    filed: "2026-02-12",
    issuer: 89_089,
    sums: &IDENTITIES,
    rounded: &[],
    gaps: &RESIDUALS,
};

/// The published FY2025 table. `edit(cell, value)` gives the printed amount and its declared unit.
fn annual(
    edit: impl Fn(&str, &str) -> Result<(String, &'static str), String>,
) -> Result<Vec<Printed>, String> {
    cells()
        .map(|(id, support, when, value)| {
            let (value, unit) = edit(id, value)?;
            Ok(Printed {
                id,
                measure: id,
                support,
                unit,
                start: (when == When::Year).then_some("2025-01-01"),
                end: if when == When::Opening {
                    "2024-12-31"
                } else {
                    "2025-12-31"
                },
                base: None,
                value,
            })
        })
        .collect()
}

fn filing(
    repo_root: &Path,
    edit: impl Fn(&str, &str) -> Result<(String, &'static str), String>,
) -> Result<Filing, String> {
    carrier(repo_root, &KAT, &annual(edit)?)
}

/// Lay the figures out as an HTML table and write the recipe that finds them again.
fn carrier(repo_root: &Path, of: &Document, cells: &[Printed]) -> Result<Filing, String> {
    let mut document = String::from("<!DOCTYPE html><html><body><table>");
    let mut selected = Vec::new();
    for cell in cells {
        document.push_str("<tr>");
        let context_start = document.len();
        document.push_str(&format!(
            "<th>Synthetic carrier of a published amount: {}</th>",
            cell.id
        ));
        let context_end = document.len();
        document.push_str(&format!("<td>{}</td>", cell.value));
        let end = document.len();
        document.push_str("</tr>");
        let digest =
            |from: usize, to: usize| s(&Digest32::blake3(&document.as_bytes()[from..to]).to_hex());
        selected.push(object([
            ("id", s(cell.id)),
            ("start", int(context_end)),
            ("end", int(end)),
            ("cell_blake3", digest(context_end, end)),
            ("context_start", int(context_start)),
            ("context_end", int(context_end)),
            ("context_blake3", digest(context_start, context_end)),
            ("unit", s(cell.unit)),
            ("support", s(cell.support)),
            ("period_start", cell.start.map_or(JsonValue::Null, s)),
            ("period_end", s(cell.end)),
            (
                "comparable_base_year",
                cell.base
                    .map_or(JsonValue::Null, |year| JsonValue::Int(year.into())),
            ),
        ]));
    }
    document.push_str("</table></body></html>");
    let document = document.into_bytes();
    let manifest = capture(repo_root, of, &document)?;
    let (identities, residuals) = checks(of);
    let recipe = object([
        ("schema", s("fdcare.edgar-reproduction/1")),
        ("manifest_digest", s(&manifest.canonical_digest().to_hex())),
        ("document_blake3", s(&manifest.cas_blake3.to_hex())),
        ("document_sha256", s(&manifest.content_sha256.to_hex())),
        ("issuer_cik", JsonValue::Int(of.issuer)),
        ("accession", s(of.accession)),
        ("filed", s(of.filed)),
        ("form", s(of.form)),
        ("document_url", s(&url(of))),
        ("cells", JsonValue::Array(selected)),
        ("identities", identities),
        ("residuals", residuals),
    ]);
    Ok(Filing {
        manifest: manifest.to_canonical_json().into_bytes(),
        document,
        terms: TERMS.to_vec(),
        recipe: recipe.to_canonical_json().into_bytes(),
    })
}

fn url(of: &Document) -> String {
    format!(
        "https://www.sec.gov/Archives/edgar/data/89089/{}/synthetic-{}.htm",
        of.accession.replace('-', ""),
        of.name
    )
}

/// The manifest of a synthetic filing.
fn capture(repo_root: &Path, of: &Document, document: &[u8]) -> Result<SourceManifest, String> {
    let line =
        fs::read_to_string(repo_root.join(MANIFEST)).map_err(|e| format!("{MANIFEST}: {e}"))?;
    let mut manifest = SourceManifest::from_json_line(line.trim_end()).map_err(err)?;
    manifest.data_vintage = format!("synthetic-{}", of.name);
    manifest.cas_blake3 = Digest32::blake3(document);
    manifest.content_sha256 = Sha256::digest(document);
    manifest.terms_sha256 = Sha256::digest(TERMS);
    manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(TERMS));
    manifest.capture_status = CaptureStatus::Fixture {
        fixture_id: format!("synthetic-{}", of.name),
        byte_len: document.len() as u64,
    };
    Ok(manifest)
}

/// The sums and gaps of a filing as its recipe states them.
fn checks(of: &Document) -> (JsonValue, JsonValue) {
    let term = |(cell, sign): &(&str, i64)| {
        object([
            ("cell", s(cell)),
            ("sign", JsonValue::Int(i128::from(*sign))),
        ])
    };
    let identities = of
        .sums
        .iter()
        .map(|(id, total, terms)| {
            let rounded = of.rounded.contains(id);
            object([
                ("id", s(id)),
                ("total", s(total)),
                ("terms", JsonValue::Array(terms.iter().map(term).collect())),
                ("rounding", s(if rounded { "last_digit" } else { "exact" })),
            ])
        })
        .collect();
    let residuals = of
        .gaps
        .iter()
        .map(|(id, total, part, _)| {
            object([
                ("id", s(id)),
                ("total", s(total)),
                ("terms", JsonValue::Array(vec![term(&(part, 1))])),
            ])
        })
        .collect();
    (JsonValue::Array(identities), JsonValue::Array(residuals))
}

fn unit_of(cell: &str) -> &'static str {
    if cell.starts_with("backlog") {
        "USD_billions"
    } else {
        "USD_thousands"
    }
}

fn as_published(cell: &str, value: &str) -> Result<(String, &'static str), String> {
    Ok((value.to_owned(), unit_of(cell)))
}

type Output = (i32, String, String);

struct Ingest {
    binary: PathBuf,
    dir: PathBuf,
}

impl Ingest {
    fn call(&self, args: &[&str]) -> Result<Output, String> {
        let out = Command::new(&self.binary)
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

    fn path(&self, name: &str) -> String {
        self.dir.join(name).to_string_lossy().into_owned()
    }

    fn put(&self, name: &str, bytes: &[u8]) -> Result<String, String> {
        fs::create_dir_all(&self.dir).map_err(err)?;
        fs::write(self.dir.join(name), bytes).map_err(err)?;
        Ok(self.path(name))
    }

    fn retain(&self, filing: &Filing) -> Result<Output, String> {
        self.retain_on(filing, AS_OF)
    }

    /// File a document as somebody would who saw it on that day.
    fn retain_on(&self, filing: &Filing, as_of: &str) -> Result<Output, String> {
        self.call(&[
            "edgar-retain",
            "--root",
            &self.path("archive"),
            "--manifest",
            &self.put("manifest.jsonl", &filing.manifest)?,
            "--data",
            &self.put("filing.htm", &filing.document)?,
            "--terms",
            &self.put("terms.txt", &filing.terms)?,
            "--recipe",
            &self.put("recipe.json", &filing.recipe)?,
            "--recipe-digest",
            &Digest32::blake3(&filing.recipe).to_hex(),
            "--as-of",
            as_of,
        ])
    }

    /// Have the binary find the cells of a template in a release.
    fn locate(
        &self,
        of: &Document,
        manifest: &[u8],
        document: &[u8],
        template: &[u8],
        as_of: &str,
    ) -> Result<Output, String> {
        self.call(&[
            "edgar-locate",
            "--manifest",
            &self.put("release-manifest.jsonl", manifest)?,
            "--data",
            &self.put("release.htm", document)?,
            "--template",
            &self.put("release-template.json", template)?,
            "--template-digest",
            &Digest32::blake3(template).to_hex(),
            "--filed",
            of.filed,
            "--as-of",
            as_of,
            "--document-url",
            &url(of),
        ])
    }

    fn rollforward(&self, recipe: &JsonValue) -> Result<Output, String> {
        let recipe = recipe.to_canonical_json().into_bytes();
        self.call(&[
            "edgar-rollforward",
            "--root",
            &self.path("archive"),
            "--recipe",
            &self.put("rollforward.json", &recipe)?,
            "--recipe-digest",
            &Digest32::blake3(&recipe).to_hex(),
        ])
    }

    /// Retain a filing that must be admitted, then return its bundle digest.
    fn bundle(&self, filing: &Filing) -> Result<String, String> {
        let (exit, stdout, stderr) = self.retain(filing)?;
        if !matches!(exit, 0 | 4) {
            return Err(format!("edgar-retain exited {exit}: {stderr}"));
        }
        text(&parse_json(stdout.trim()).map_err(err)?, "bundle_digest")
    }
}

fn text(value: &JsonValue, key: &str) -> Result<String, String> {
    value
        .as_object()
        .and_then(|fields| fields.get(key))
        .and_then(JsonValue::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("the output has no {key}"))
}

/// Opening plus signed flows, each a reference to a retained cell and never an amount.
fn rollforward_recipe(bundle: &str) -> BTreeMap<String, JsonValue> {
    let cell = |id: &str| object([("bundle", s("annual")), ("cell", s(id))]);
    let flows = FLOWS
        .iter()
        .map(|(id, sign)| {
            object([
                ("id", s(id)),
                ("bundle", s("annual")),
                ("cell", s(id)),
                ("sign", JsonValue::Int(i128::from(*sign))),
            ])
        })
        .collect();
    BTreeMap::from(
        [
            ("schema", s("fdcare.edgar-rollforward/1")),
            ("issuer_cik", JsonValue::Int(89_089)),
            ("period_start", s("2025-01-01")),
            ("period_end", s("2025-12-31")),
            ("unit", s("USD_thousands")),
            ("support", s("contract-liability")),
            ("comparable_base_year", JsonValue::Null),
            (
                "bundles",
                JsonValue::Array(vec![object([("id", s("annual")), ("digest", s(bundle))])]),
            ),
            ("opening", cell("opening")),
            ("flows", JsonValue::Array(flows)),
            ("closing", cell("closing")),
            ("rounding", s("exact")),
        ]
        .map(|(key, value)| (key.to_owned(), value)),
    )
}

/// The binary's table against sums computed here from the published cells.
fn summary(exit: i32, stdout: &str) -> Result<(bool, String), String> {
    let mut result = None;
    let mut exact = BTreeSet::new();
    let mut conflicted = BTreeMap::new();
    let mut claims_gate = true;
    for line in stdout.lines() {
        let row = parse_json(line).map_err(err)?;
        let source = || {
            row.as_object()
                .and_then(|fields| fields.get("source"))
                .cloned()
                .ok_or("a record has no source")
        };
        match text(&row, "record")?.as_str() {
            "rollforward" => {
                claims_gate = row
                    .as_object()
                    .and_then(|fields| fields.get("public_gate_passed"))
                    .and_then(JsonValue::as_bool)
                    .ok_or("the header does not state its gate status")?;
            }
            "retained_identity" => {
                let source = source()?;
                let id = text(&source, "id")?;
                let (_, _, terms) = IDENTITIES
                    .iter()
                    .find(|row| row.0 == id)
                    .ok_or("an undeclared identity")?;
                if text(&source, "status")? == "Exact"
                    && units(&text(&source, "sum")?)? == sum(terms)?
                {
                    exact.insert(id);
                }
            }
            "retained_conflicted_residual" => {
                let source = source()?;
                if text(&source, "status")? == "Conflicted" {
                    conflicted.insert(text(&source, "id")?, units(&text(&source, "residual")?)?);
                }
            }
            "rollforward_result" => result = Some(row),
            _ => {}
        }
    }
    let result = result.ok_or("the roll-forward printed no result")?;
    let changes = sum(&FLOWS)?;
    let closing = sum(&[("opening", 1)])? + changes;
    let foots = text(&result, "status")? == "Exact"
        && units(&text(&result, "signed_changes")?)? == changes
        && units(&text(&result, "computed_closing")?)? == closing
        && units(&text(&result, "published_closing")?)? == closing
        && closing == sum(&[("deferred-net", 1), ("held-in-trust", 1)])?;
    let gaps: BTreeMap<_, _> = RESIDUALS
        .iter()
        .map(|(id, _, _, gap)| ((*id).to_owned(), *gap))
        .collect();
    let ok =
        foots && exact.len() == IDENTITIES.len() && conflicted == gaps && !claims_gate && exit == 4;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"known_answer\":\"KAT-DC-19\",\"foots\":{foots},\"opening\":\"{}\",\"signed_changes\":\"{}\",\"closing\":\"{}\",\"exact_identities\":{},\"preneed_gap\":{},\"care_gap\":{},\"gaps_conflicted\":{},\"public_gate_passed\":{claims_gate},\"ingest_exit\":{exit}}}\n",
            text(&result, "opening")?,
            text(&result, "signed_changes")?,
            text(&result, "computed_closing")?,
            exact.len(),
            conflicted.get("preneed-gap").copied().unwrap_or(0),
            conflicted.get("care-gap").copied().unwrap_or(0),
            conflicted == gaps,
        ),
    ))
}

fn tree(root: &Path) -> Result<String, String> {
    let mut pending = vec![root.to_path_buf()];
    let mut files = BTreeMap::new();
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).map_err(err)? {
            let path = entry.map_err(err)?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path
                    .strip_prefix(root)
                    .map_err(err)?
                    .to_string_lossy()
                    .into_owned();
                files.insert(
                    name,
                    Digest32::blake3(&fs::read(&path).map_err(err)?).to_hex(),
                );
            }
        }
    }
    Ok(files
        .into_iter()
        .map(|(name, digest)| format!("{digest}  {name}\n"))
        .collect())
}

/// Raise each cell of every identity and of the roll-forward by one unit, one at a time. The four
/// cells of the two unexplained gaps take part in no exact sum, so they are left alone.
fn one_unit(ingest: &Ingest, repo_root: &Path) -> Result<(bool, String), String> {
    let gaps: BTreeSet<&str> = RESIDUALS
        .iter()
        .flat_map(|(_, total, part, _)| [*total, *part])
        .collect();
    let mut tried = 0;
    let mut refused = 0;
    let mut fixes = BTreeSet::new();
    for target in cells().map(|(id, ..)| id).filter(|id| !gaps.contains(id)) {
        let altered = filing(repo_root, |cell, value| {
            let value = if cell == target {
                one_more(value)?
            } else {
                value.to_owned()
            };
            Ok((value, unit_of(cell)))
        })?;
        tried += 1;
        let (mut exit, stdout, mut stderr) = ingest.retain(&altered)?;
        if exit == 4 {
            let bundle = text(&parse_json(stdout.trim()).map_err(err)?, "bundle_digest")?;
            (exit, _, stderr) =
                ingest.rollforward(&JsonValue::Object(rollforward_recipe(&bundle)))?;
        }
        let refusal = parse_json(stderr.trim())
            .map_err(|_| format!("{target} was accepted (exit {exit})"))?;
        if exit == 3 && text(&refusal, "refusal_code")? == "FDCARE-REF-144" {
            refused += 1;
            fixes.insert(text(&refusal, "refusal_fix")?);
        }
    }
    let ok = tried == refused && fixes.len() == 1;
    Ok((
        ok,
        format!(
            "{{\"ok\":{ok},\"cells_raised\":{tried},\"refused_144\":{refused},\"advice\":\"{}\"}}\n",
            fixes.into_iter().collect::<Vec<_>>().join(" | ")
        ),
    ))
}

/// `--name value` pairs: every required name, no other but the optional ones, and none twice.
fn options<'a>(
    args: &'a [String],
    required: &[&str],
    optional: &[&str],
) -> Option<BTreeMap<&'a str, &'a str>> {
    let (pairs, rest) = args.as_chunks::<2>();
    let options: BTreeMap<&str, &str> = pairs
        .iter()
        .map(|[name, value]| (name.as_str(), value.as_str()))
        .collect();
    let known = |name: &&str| required.contains(name) || optional.contains(name);
    (rest.is_empty()
        && options.len() == pairs.len()
        && required.iter().all(|name| options.contains_key(name))
        && options.keys().all(known))
    .then_some(options)
}

fn verdict((ok, out): (bool, String)) -> Output {
    (i32::from(!ok) * 8, out, String::new())
}

fn run(phase: &str, root: &Path, repo_root: &Path) -> Result<Output, String> {
    if !PHASES.contains(&phase)
        && !gate::PHASES.contains(&phase)
        && !blind::PHASES.contains(&phase)
        && !kpi::PHASES.contains(&phase)
    {
        return Ok((
            2,
            String::new(),
            format!(
                "FDCARE-REF-346: unknown phase '{phase}'\n{USAGE}       or one of: {} {} {}\n",
                gate::PHASES.join(" "),
                blind::PHASES.join(" "),
                kpi::PHASES.join(" ")
            ),
        ));
    }
    let dir = root.join(DIR);
    let main = Ingest {
        binary: crate::e2e::run::resolve_or_build_fdcare_ingest_bin(repo_root)?
            .canonicalize()
            .map_err(err)?,
        dir: dir.clone(),
    };
    if gate::PHASES.contains(&phase) {
        return gate::run(phase, &main, repo_root);
    }
    if blind::PHASES.contains(&phase) {
        return blind::run(phase, &main, repo_root);
    }
    if kpi::PHASES.contains(&phase) {
        return kpi::run(phase, &main, repo_root);
    }
    // Altered filings never share an archive with the known answer.
    let scratch = |name: &str| Ingest {
        binary: main.binary.clone(),
        dir: dir.join("altered").join(name),
    };
    let recorded =
        |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| format!("{name}: {e}"));
    match phase {
        "retain" => {
            let out = main.retain(&filing(repo_root, as_published)?)?;
            if out.0 == 4 {
                main.put(
                    "bundle.txt",
                    text(&parse_json(out.1.trim()).map_err(err)?, "bundle_digest")?.as_bytes(),
                )?;
                main.put("archive.txt", tree(&dir.join("archive"))?.as_bytes())?;
            }
            Ok(out)
        }
        "rollforward" => {
            let recipe = JsonValue::Object(rollforward_recipe(&recorded("bundle.txt")?));
            let (exit, stdout, stderr) = main.rollforward(&recipe)?;
            if !matches!(exit, 0 | 4) {
                return Ok((exit, stdout, stderr));
            }
            main.put("rollforward.jsonl", stdout.as_bytes())?;
            summary(exit, &stdout).map(verdict)
        }
        "replay" => {
            let bundle = recorded("bundle.txt")?;
            let (_, again, _) =
                main.rollforward(&JsonValue::Object(rollforward_recipe(&bundle)))?;
            let same = again == recorded("rollforward.jsonl")?;
            let source = main.call(&[
                "edgar-replay",
                "--root",
                &main.path("archive"),
                "--bundle",
                &bundle,
            ])?;
            let ok = same && source.0 == 4;
            Ok(verdict((
                ok,
                format!(
                    "{{\"ok\":{ok},\"byte_identical\":{same},\"bytes\":{},\"source_replay_exit\":{}}}\n",
                    again.len(),
                    source.0
                ),
            )))
        }
        "neg-one-unit" => one_unit(&scratch("one-unit"), repo_root).map(verdict),
        "neg-mismatch" | "neg-plug" => {
            // `other` is one thousand dollars too high, so the balance does not foot.
            let altered = scratch(phase);
            let bundle = altered.bundle(&filing(repo_root, |cell, value| {
                let value = if cell == "other" {
                    one_more(value)?
                } else {
                    value.to_owned()
                };
                Ok((value, unit_of(cell)))
            })?)?;
            let mut recipe = rollforward_recipe(&bundle);
            if phase == "neg-plug"
                && let Some(JsonValue::Array(flows)) = recipe.get_mut("flows")
            {
                flows.push(object([
                    ("id", s("plug")),
                    ("amount", s("1")),
                    ("sign", JsonValue::Int(-1)),
                ]));
            }
            altered.rollforward(&JsonValue::Object(recipe))
        }
        "neg-missing-cell" => {
            let mut recipe = rollforward_recipe(&recorded("bundle.txt")?);
            recipe.insert(
                "opening".into(),
                object([("bundle", s("annual")), ("cell", s("absent-cell"))]),
            );
            let altered = Ingest {
                binary: main.binary.clone(),
                dir: dir.clone(),
            };
            altered.rollforward(&JsonValue::Object(recipe))
        }
        "neg-dollars" => {
            // The same digits declared in dollars instead of thousands of dollars.
            let altered = scratch(phase);
            let bundle = altered.bundle(&filing(repo_root, |cell, value| {
                Ok((
                    value.to_owned(),
                    if cell == "sales" {
                        "USD"
                    } else {
                        unit_of(cell)
                    },
                ))
            })?)?;
            altered.rollforward(&JsonValue::Object(rollforward_recipe(&bundle)))
        }
        "unchanged" => {
            let ok = recorded("archive.txt")? == tree(&dir.join("archive"))?;
            Ok(verdict((
                ok,
                format!("{{\"ok\":{ok},\"archive_unchanged\":{ok}}}\n"),
            )))
        }
        other => Err(format!("phase '{other}' is listed but does nothing")),
    }
}

/// Phase entry point used by the shared harness.
#[must_use]
pub fn execute_in_sandbox(args: &[String], world_dir: &Path, repo_root: &Path) -> Output {
    let [phase] = args else {
        return (2, String::new(), USAGE.to_owned());
    };
    world_dir
        .canonicalize()
        .map_err(err)
        .and_then(|root| run(phase, &root, repo_root))
        .unwrap_or_else(|e| (5, String::new(), format!("SCI fixture failed: {e}\n")))
}

/// CLI entry point for `xtask sci-fixture <phase>`.
#[must_use]
pub fn execute_subcommand(args: &[String], repo_root: &Path) -> Output {
    let world_dir = std::env::var_os("FDCARE_WORLD_DIR")
        .filter(|value| !value.is_empty())
        .map_or_else(
            || repo_root.join("target/test-logs/sci-standalone"),
            PathBuf::from,
        );
    if let Err(e) = fs::create_dir_all(&world_dir) {
        return (5, String::new(), format!("SCI fixture sandbox: {e}\n"));
    }
    execute_in_sandbox(args, &world_dir, repo_root)
}

/// `e2e:sci-rollforward`.
#[must_use]
pub fn e2e_script() -> Script {
    let step = |phase: &str, expect: Expect, paths: &[(&str, JsonValue)]| {
        let expect = paths
            .iter()
            .try_fold(expect, |expect, (path, value)| {
                expect.with_json_path(path, value.clone())
            })
            .expect("SCI expectation");
        Step::new(
            phase,
            vec!["xtask".into(), "sci-fixture".into(), phase.into()],
            expect,
        )
    };
    let refuse = |phase: &str, exit: i32, code: u16| {
        step(
            phase,
            Expect::ok()
                .with_exit(exit)
                .with_refusal(RefusalCode::from_u16(code)),
            &[],
        )
    };
    let yes = || JsonValue::Bool(true);
    let no = || JsonValue::Bool(false);
    Script {
        name: "sci-rollforward".to_owned(),
        description: "KAT-DC-19 through fdcare-ingest: SCI's published FY2025 roll-forward and thirteen balance identities foot exactly from retained cells of a synthetic carrier document, both unexplained gaps stay Conflicted, and one unit more on any of the 49 cells those sums use refuses 144".to_owned(),
        world_id: "sim-sci-rollforward-001".to_owned(),
        seed: 6,
        steps: vec![
            step(
                "retain",
                Expect::ok().with_exit(4),
                &[("/record", s("edgar_retention")), ("/new_source_capture", no()), ("/public_gate_passed", no())],
            ),
            step(
                "rollforward",
                Expect::ok(),
                &[
                    ("/ok", yes()),
                    ("/foots", yes()),
                    ("/opening", s("6917695")),
                    ("/signed_changes", s("645969")),
                    ("/closing", s("7563664")),
                    ("/exact_identities", int(IDENTITIES.len())),
                    ("/preneed_gap", int(14_559)),
                    ("/care_gap", int(17_106)),
                    ("/gaps_conflicted", yes()),
                    ("/public_gate_passed", no()),
                ],
            ),
            step("replay", Expect::ok(), &[("/byte_identical", yes()), ("/source_replay_exit", int(4))]),
            step(
                "neg-one-unit",
                Expect::ok(),
                &[
                    ("/ok", yes()),
                    ("/cells_raised", int(49)),
                    ("/refused_144", int(49)),
                    ("/advice", s("Record the residual as `conflicted`")),
                ],
            ),
            refuse("neg-mismatch", 3, 144),
            refuse("neg-plug", 8, 251),
            refuse("neg-missing-cell", 8, 251),
            refuse("neg-dollars", 8, 251),
            step("unchanged", Expect::ok(), &[("/archive_unchanged", yes())]),
        ],
        expected_failed_steps: 0,
        golden_log_relpath: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_table_foots_before_any_binary_reads_it() {
        assert_eq!(
            sum(&[("opening", 1)]).unwrap() + sum(&FLOWS).unwrap(),
            7_563_664
        );
        for (id, total, terms) in IDENTITIES {
            assert_eq!(sum(&[(total, 1)]).unwrap(), sum(terms).unwrap(), "{id}");
        }
        for (id, total, part, gap) in RESIDUALS {
            assert_eq!(sum(&[(total, 1), (part, -1)]).unwrap(), gap, "{id}");
        }
        let names: BTreeSet<_> = cells().map(|(id, ..)| id).collect();
        assert_eq!(names.len(), 53, "cell names are unique");
        let used: BTreeSet<&str> = IDENTITIES
            .iter()
            .flat_map(|(_, total, terms)| terms.iter().map(|(id, _)| *id).chain([*total]))
            .chain(FLOWS.iter().map(|(id, _)| *id))
            .chain(["opening", "closing"])
            .collect();
        // Every raised cell belongs to some exact check, so none can be raised unnoticed.
        assert_eq!(used.len(), 49);
        // The reader refuses a recipe whose checks reuse a cell name or each other's.
        let checks: BTreeSet<&str> = IDENTITIES
            .iter()
            .map(|row| row.0)
            .chain(RESIDUALS.iter().map(|row| row.0))
            .collect();
        assert_eq!(checks.len(), IDENTITIES.len() + RESIDUALS.len());
        assert!(checks.is_disjoint(&names));
    }

    #[test]
    fn one_more_unit_keeps_the_printed_precision() {
        assert_eq!(one_more("7,563,664").unwrap(), "7563665");
        assert_eq!(one_more("8.28").unwrap(), "8.29");
        assert_eq!(one_more("17.99").unwrap(), "18.00");
        assert_eq!(one_more("0.29").unwrap(), "0.30");
    }

    #[test]
    fn unknown_phases_are_usage_errors() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for phase in ["bogus", "", "neg-one-uni", "retain|rollforward"] {
            assert_eq!(
                execute_in_sandbox(&[phase.into()], root, root).0,
                2,
                "{phase}"
            );
        }
        assert_eq!(execute_in_sandbox(&[], root, root).0, 2);
        for step in e2e_script().steps {
            assert!(PHASES.contains(&step.name.as_str()) && USAGE.contains(&step.name));
        }
    }
}
