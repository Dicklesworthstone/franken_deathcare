//! Finds the figures of a filing by table, row label and column heading, and writes the reproduction
//! recipe that pins them (BD-040, `edgar-locate`).
//!
//! A template names what to look for and never an amount, so it can be written and pinned before the
//! filing exists. A blind extraction (`DECIDE-PUB-01`) depends on that. Nothing is guessed: a cell that
//! is missing, or that more than one place could be, is reported as such with the reason. Every cell of
//! the template is reported, found or not, so a share of cells found always has the template under it.
//!
//! # Template `fdcare.edgar-cell-template/1`
//!
//! ```text
//! {"schema":"fdcare.edgar-cell-template/1","id":"sci-9m-2026","form":"8-K",
//!  "columns":[{"id":"current","headings":["Nine Months Ended September 30,","2026"],
//!              "period_start":"2026-01-01","period_end":"2026-09-30"}],
//!  "cells":[{"id":"funeral","table":["(In millions)"],"under":"Revenue","row":"Funeral",
//!            "column":"current","unit":"USD_millions","support":"consolidated",
//!            "comparable_base_year":null}],
//!  "identities":[],"residuals":[]}
//! ```
//!
//! `table` lists texts that all have to appear in one table or in the text since the last table with
//! figures. `row` is the row's first text and `under` the last row above it that holds one text and
//! nothing else, or `null`. `headings` are read downwards: the nearest cell above the figure with the last
//! heading's text, and directly over it the ones before. Text is compared whole, after joining its
//! white space, and a footnote mark such as `(1)` at the end of a row label does not count.
//! `identities` and `residuals` are those of the recipe. One that needs a missing cell is left out.
//!
//! The recipe is an input to `edgar-retain`, which reads every figure again from its byte range.

use std::collections::{BTreeMap, BTreeSet};

use fdcare_core::ids::Digest32;
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json};
use fdcare_core::time::CivilDate;

use crate::snapshot::{SnapshotRefusal, SourceManifest};

use super::reproduce::{
    ExactDecimal, MAX_CELL_BYTES, MAX_CELLS, MAX_CHECKS, MAX_FILING_BYTES, Part, Table, array,
    attribute, cell_text, digest_mismatch, figure, html_tag, identifier, invalid, keys,
    readable_number, tables, unit_scale,
};
use super::{accession_valid, canonical_json, date, manifest_profile, object, string};

pub const MAX_TEMPLATE_BYTES: usize = 1024 * 1024;
const MAX_COLUMNS: usize = 4096;

/// Why a cell was not found, from the least to the most of it that was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    NoTable,
    NoRow,
    NoColumn,
    /// More than one place answers the description.
    Ambiguous,
    /// The cell is there, but the reader does not take it: a dash, another scale, or unusual markup.
    Unreadable,
    /// Another cell of the template is already that figure.
    Repeated,
}

impl Reason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoTable => "no_table",
            Self::NoRow => "no_row",
            Self::NoColumn => "no_column",
            Self::Ambiguous => "ambiguous",
            Self::Unreadable => "unreadable",
            Self::Repeated => "repeated",
        }
    }
}

/// The amount and its unit, or why there is none.
pub type Found = Result<(ExactDecimal, String), Reason>;

/// What was found of a template in one filing.
#[derive(Clone, Debug)]
pub struct Located {
    /// `None` when none of the cells was found.
    pub recipe: Option<String>,
    /// Every cell of the template in its order.
    pub cells: Vec<(String, Found)>,
    /// Identities and residuals that need a missing cell.
    pub left_out: Vec<String>,
}

impl Located {
    /// `0` when every cell was found and `4` when only some were.
    pub fn exit_code(&self) -> i32 {
        if self.cells.iter().all(|(_, found)| found.is_ok()) {
            0
        } else {
            4
        }
    }

    /// One JSON line for every cell of the template, then one for each check that was left out.
    pub fn to_jsonl(&self) -> String {
        let cells = self.cells.iter().map(|(id, found)| match found {
            Ok((value, unit)) => format!(
                "{{\"record\":\"cell\",\"id\":\"{id}\",\"status\":\"found\",\"value\":\"{}\",\"unit\":\"{unit}\"}}\n",
                value.decimal_string()
            ),
            Err(reason) => format!(
                "{{\"record\":\"cell\",\"id\":\"{id}\",\"status\":\"{}\"}}\n",
                reason.as_str()
            ),
        });
        let checks = self.left_out.iter().map(|id| {
            format!("{{\"record\":\"check\",\"id\":\"{id}\",\"status\":\"left_out\"}}\n")
        });
        cells.chain(checks).collect()
    }
}

struct Cell {
    start: usize,
    end: usize,
    column: usize,
    width: usize,
    text: String,
}

struct Grid {
    /// What is printed in the table and between it and the last table with figures.
    words: String,
    rows: Vec<Vec<Cell>>,
}

/// Text as a person would compare it: tags gone, blocks and breaks as spaces, white space joined.
fn plain(input: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    while let Some(open) = input[at..].find('<') {
        unescape(&input[at..at + open], &mut out);
        at += open;
        if input[at..].starts_with("<!--") {
            match input[at..].find("-->") {
                Some(end) => {
                    at += end + 3;
                    continue;
                }
                None => return join(&out),
            }
        }
        let Ok(tag) = html_tag(input, at) else {
            out.push('<');
            at += 1;
            continue;
        };
        at = tag.end;
        if !matches!(
            tag.name.as_str(),
            "span" | "font" | "b" | "strong" | "i" | "em" | "u" | "a" | "sup" | "sub"
        ) && !tag.name.starts_with("ix:")
        {
            out.push(' ');
        }
        if !tag.closing
            && matches!(
                tag.name.as_str(),
                "script" | "style" | "noscript" | "title" | "textarea"
            )
        {
            let ending = format!("</{}", tag.name);
            let bytes = &input.as_bytes()[at..];
            match bytes
                .windows(ending.len())
                .position(|part| part.eq_ignore_ascii_case(ending.as_bytes()))
            {
                Some(end) => at += end,
                None => return join(&out),
            }
        }
    }
    unescape(&input[at..], &mut out);
    join(&out)
}

fn join(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Entities by number and the few common names. An unknown one stays as it is written.
fn unescape(input: &str, out: &mut String) {
    let mut rest = input;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest
            .find(';')
            .filter(|end| (2..=12).contains(end))
            .map(|end| &rest[1..end]);
        let ch = entity.and_then(|name| match name {
            "nbsp" => Some(' '),
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => {
                let digits = name.strip_prefix('#')?;
                let number = match digits.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => digits.parse(),
                };
                number.ok().and_then(char::from_u32)
            }
        });
        let used = match (ch, entity) {
            (Some(ch), Some(name)) => {
                out.push(ch);
                name.len() + 2
            }
            _ => {
                out.push('&');
                1
            }
        };
        rest = &rest[used..];
    }
    out.push_str(rest);
}

/// A row label without the footnote marks at its end.
fn bare(label: &str) -> &str {
    let mut text = label.trim_end();
    while let Some((before, mark)) = text
        .strip_suffix(')')
        .and_then(|inner| inner.rsplit_once('('))
        && (1..=2).contains(&mark.len())
        && mark.bytes().all(|b| b.is_ascii_alphanumeric())
        && !before.trim_end().is_empty()
    {
        text = before.trim_end();
    }
    text
}

/// Lay a table out on the columns a browser would use. A table too wide to be one is left out.
fn grid(filing: &str, table: &Table, words: String) -> Option<Grid> {
    // Columns that a cell from above still covers, and for how many more rows.
    let mut covered: BTreeMap<usize, usize> = BTreeMap::new();
    let mut rows = Vec::with_capacity(table.rows.len());
    let mut words = words;
    for cells in &table.rows {
        let mut row = Vec::with_capacity(cells.len());
        let mut below = Vec::new();
        let mut column = 0;
        for &(start, end) in cells {
            let tag = html_tag(filing, start).ok()?;
            let span = |name| {
                attribute(tag.attributes, name)
                    .and_then(|value| value.trim().parse::<usize>().ok())
                    .filter(|span| (1..=1000).contains(span))
                    .unwrap_or(1)
            };
            while covered.contains_key(&column) {
                column += 1;
            }
            let (width, height) = (span("colspan"), span("rowspan"));
            if column + width > MAX_COLUMNS {
                return None;
            }
            if height > 1 {
                below.extend((column..column + width).map(|column| (column, height - 1)));
            }
            let text = plain(&filing[start..end]);
            if !text.is_empty() {
                words.push(' ');
                words.push_str(&text);
            }
            row.push(Cell {
                start,
                end,
                column,
                width,
                text,
            });
            column += width;
        }
        covered.retain(|_, left| {
            *left -= 1;
            *left > 0
        });
        covered.extend(below);
        rows.push(row);
    }
    Some(Grid { words, rows })
}

fn grids(filing: &str) -> Result<Vec<Grid>, SnapshotRefusal> {
    let mut out = Vec::new();
    let mut from = 0;
    for table in tables(filing)? {
        let words = filing.get(from..table.start).map(plain).unwrap_or_default();
        let Some(grid) = grid(filing, &table, words) else {
            continue;
        };
        if grid
            .rows
            .iter()
            .flatten()
            .any(|cell| readable_number(&cell.text))
        {
            from = table.end;
        }
        out.push(grid);
    }
    Ok(out)
}

fn label(row: &[Cell]) -> Option<&Cell> {
    row.iter().find(|cell| !cell.text.is_empty())
}

/// The heading a row stands under: the last row above it with a single text.
fn section(rows: &[Vec<Cell>]) -> Option<&str> {
    rows.iter()
        .rev()
        .find(|row| row.iter().filter(|cell| !cell.text.is_empty()).count() == 1)
        .and_then(|row| label(row))
        .map(|cell| bare(&cell.text))
}

fn under_headings(above: &[Vec<Cell>], column: usize, headings: &[String]) -> bool {
    let mut wanted = headings.iter().rev().peekable();
    let mut started = false;
    for row in above.iter().rev() {
        let Some(cell) = row
            .iter()
            .find(|cell| (cell.column..cell.column + cell.width).contains(&column))
            .filter(|cell| !cell.text.is_empty())
        else {
            continue;
        };
        match wanted.peek() {
            None => return true,
            Some(heading) if cell.text == **heading => {
                wanted.next();
                started = true;
            }
            Some(_) if started => return false,
            Some(_) => {}
        }
    }
    wanted.peek().is_none()
}

struct Column {
    headings: Vec<String>,
    start: JsonValue,
    end: JsonValue,
}

struct Wanted {
    id: String,
    table: Vec<String>,
    under: Option<String>,
    row: String,
    column: String,
    unit: String,
    support: String,
    base: JsonValue,
}

fn find<'a>(
    grids: &'a [Grid],
    want: &Wanted,
    headings: &[String],
) -> Result<(&'a Cell, &'a Cell), Reason> {
    let mut closest = Reason::NoTable;
    let mut found = None;
    for grid in grids.iter().filter(|grid| {
        want.table
            .iter()
            .all(|text| grid.words.contains(text.as_str()))
    }) {
        closest = closest.max(Reason::NoRow);
        for (at, row) in grid.rows.iter().enumerate() {
            let above = &grid.rows[..at];
            let Some(label) = label(row).filter(|label| bare(&label.text) == bare(&want.row))
            else {
                continue;
            };
            if want
                .under
                .as_deref()
                .is_some_and(|under| section(above) != Some(bare(under)))
            {
                continue;
            }
            let mut figures = row.iter().filter(|cell| {
                cell.start != label.start
                    && !matches!(cell.text.as_str(), "" | "$" | "%" | ")")
                    && under_headings(above, cell.column, headings)
            });
            match (figures.next(), figures.next()) {
                (None, _) => closest = closest.max(Reason::NoColumn),
                (Some(figure), None) if found.is_none() => found = Some((label, figure)),
                _ => return Err(Reason::Ambiguous),
            }
        }
    }
    found.ok_or(closest)
}

/// Texts of a template, compared the way the filing's are.
fn texts(fields: &BTreeMap<String, JsonValue>, name: &str) -> Result<Vec<String>, SnapshotRefusal> {
    let texts = array(fields, name)?
        .iter()
        .map(|value| phrase(value.as_str()))
        .collect::<Result<Vec<_>, _>>()?;
    if texts.is_empty() || texts.len() > 16 {
        return Err(invalid("a template needs one to sixteen texts here"));
    }
    Ok(texts)
}

fn phrase(text: Option<&str>) -> Result<String, SnapshotRefusal> {
    text.map(join)
        .filter(|text| !text.is_empty() && text.len() <= 512)
        .ok_or_else(|| invalid("a template text is absent, empty or too long"))
}

fn columns(
    root: &BTreeMap<String, JsonValue>,
) -> Result<BTreeMap<String, Column>, SnapshotRefusal> {
    let mut columns = BTreeMap::new();
    for value in array(root, "columns")? {
        let fields = object(value)?;
        keys(fields, &["id", "headings", "period_start", "period_end"])?;
        let end = date(string(fields, "period_end")?)?;
        match &fields["period_start"] {
            JsonValue::Null => {}
            JsonValue::Str(start) if date(start)? <= end => {}
            _ => return Err(invalid("invalid template period")),
        }
        let column = Column {
            headings: texts(fields, "headings")?,
            start: fields["period_start"].clone(),
            end: fields["period_end"].clone(),
        };
        if columns.insert(identifier(fields, "id")?, column).is_some() {
            return Err(invalid("a template column is defined twice"));
        }
    }
    Ok(columns)
}

fn wanted(root: &BTreeMap<String, JsonValue>) -> Result<Vec<Wanted>, SnapshotRefusal> {
    let cells = array(root, "cells")?;
    if cells.is_empty() || cells.len() > MAX_CELLS {
        return Err(invalid("invalid template cell count"));
    }
    let mut ids = BTreeSet::new();
    cells
        .iter()
        .map(|value| {
            let fields = object(value)?;
            keys(
                fields,
                &[
                    "id",
                    "table",
                    "under",
                    "row",
                    "column",
                    "unit",
                    "support",
                    "comparable_base_year",
                ],
            )?;
            let want = Wanted {
                id: identifier(fields, "id")?,
                table: texts(fields, "table")?,
                under: match &fields["under"] {
                    JsonValue::Null => None,
                    under => Some(phrase(under.as_str())?),
                },
                row: phrase(fields["row"].as_str())?,
                column: identifier(fields, "column")?,
                unit: string(fields, "unit")?.to_owned(),
                support: identifier(fields, "support")?,
                base: fields["comparable_base_year"].clone(),
            };
            if unit_scale(&want.unit).is_none()
                || !matches!(&want.base, JsonValue::Null | JsonValue::Int(1..=9999))
                || !ids.insert(want.id.clone())
            {
                return Err(invalid(
                    "a template cell repeats an id or has an unknown unit or base year",
                ));
            }
            Ok(want)
        })
        .collect()
}

/// The checks whose cells were all found, and the names of the others.
fn checks(
    root: &BTreeMap<String, JsonValue>,
    name: &str,
    wanted: &[Wanted],
    found: &BTreeSet<&str>,
    left_out: &mut Vec<String>,
) -> Result<JsonValue, SnapshotRefusal> {
    let all = array(root, name)?;
    if all.len() > MAX_CHECKS {
        return Err(invalid("too many template checks"));
    }
    let mut kept = Vec::new();
    for value in all {
        let fields = object(value)?;
        let mut cells = vec![string(fields, "total")?];
        for term in array(fields, "terms")? {
            cells.push(string(object(term)?, "cell")?);
        }
        if cells
            .iter()
            .any(|cell| !wanted.iter().any(|want| want.id == *cell))
        {
            return Err(invalid(
                "a template check names a cell the template does not",
            ));
        }
        if cells.iter().all(|cell| found.contains(cell)) {
            kept.push(value.clone());
        } else {
            left_out.push(identifier(fields, "id")?);
        }
    }
    Ok(JsonValue::Array(kept))
}

/// `0000089089-26-000094` from `https://www.sec.gov/Archives/edgar/data/89089/000008908926000094/x.htm`.
fn accession(url: &str) -> Result<String, SnapshotRefusal> {
    url.rsplit('/')
        .nth(1)
        .filter(|digits| digits.len() == 18 && digits.bytes().all(|b| b.is_ascii_digit()))
        .map(|digits| format!("{}-{}-{}", &digits[..10], &digits[10..12], &digits[12..]))
        .filter(|accession| accession_valid(accession))
        .ok_or_else(|| invalid("the page's address does not name a filing"))
}

/// Find the template's cells in one filing. There is a recipe as soon as one cell is there.
/// `document_url` is the address of a page whose manifest has none, because nobody downloaded it.
pub fn locate_cells(
    manifest_bytes: &[u8],
    filing_bytes: &[u8],
    template_bytes: &[u8],
    expected_template_digest: Digest32,
    filed: CivilDate,
    as_of: CivilDate,
    document_url: Option<&str>,
) -> Result<Located, SnapshotRefusal> {
    if filing_bytes.is_empty()
        || filing_bytes.len() > MAX_FILING_BYTES
        || template_bytes.len() > MAX_TEMPLATE_BYTES
    {
        return Err(invalid("a filing or template is empty or too long"));
    }
    if Digest32::blake3(template_bytes) != expected_template_digest {
        return Err(digest_mismatch());
    }
    let template = std::str::from_utf8(template_bytes)
        .ok()
        .and_then(|text| parse_json(text).ok())
        .ok_or_else(|| invalid("the template is malformed"))?;
    let root = object(&template)?;
    keys(
        root,
        &[
            "schema",
            "id",
            "form",
            "columns",
            "cells",
            "identities",
            "residuals",
        ],
    )?;
    if string(root, "schema")? != "fdcare.edgar-cell-template/1" {
        return Err(invalid("unsupported template schema"));
    }
    identifier(root, "id")?;
    let columns = columns(root)?;
    let wanted = wanted(root)?;

    let manifest =
        std::str::from_utf8(manifest_bytes).map_err(|_| invalid("the manifest is not UTF-8"))?;
    let manifest = SourceManifest::from_json_line(manifest)?;
    if Digest32::blake3(filing_bytes) != manifest.cas_blake3 {
        return Err(digest_mismatch());
    }
    let (cik, _, downloaded_from) = manifest_profile(&manifest, filing_bytes, as_of)?;
    let url = match (downloaded_from, document_url) {
        (Some(url), None) | (None, Some(url)) => url,
        (Some(url), Some(given)) if url == given => url,
        (Some(_), Some(_)) => return Err(invalid("the page was downloaded from another address")),
        (None, None) => return Err(invalid("a page that was not downloaded needs its address")),
    };
    let filing =
        std::str::from_utf8(filing_bytes).map_err(|_| invalid("the filing is not UTF-8 HTML"))?;
    let accession = accession(url)?;
    let grids = grids(filing)?;

    let mut rows = Vec::new();
    let mut cells = Vec::new();
    let mut found = BTreeSet::new();
    let mut used = BTreeSet::new();
    for want in &wanted {
        let column = columns
            .get(&want.column)
            .ok_or_else(|| invalid("a template cell names no column"))?;
        let place = find(&grids, want, &column.headings).and_then(|(label, cell)| {
            let readable = |cell: &Cell| cell.end - cell.start <= MAX_CELL_BYTES;
            let named =
                readable(label) && cell_text(&filing[label.start..label.end], Part::Label).is_ok();
            if !named || !readable(cell) {
                return Err(Reason::Unreadable);
            }
            let (_, value) = figure(&filing[cell.start..cell.end], &want.unit)
                .map_err(|_| Reason::Unreadable)?;
            if !used.insert(cell.start) {
                return Err(Reason::Repeated);
            }
            rows.push(row(filing_bytes, want, column, label, cell));
            Ok((value, want.unit.clone()))
        });
        if place.is_ok() {
            found.insert(want.id.as_str());
        }
        cells.push((want.id.clone(), place));
    }
    let mut left_out = Vec::new();
    let identities = checks(root, "identities", &wanted, &found, &mut left_out)?;
    let residuals = checks(root, "residuals", &wanted, &found, &mut left_out)?;
    if rows.is_empty() {
        return Ok(Located {
            recipe: None,
            cells,
            left_out,
        });
    }
    let recipe = JsonValue::Object(BTreeMap::from([
        ("schema".to_owned(), text("fdcare.edgar-reproduction/1")),
        (
            "manifest_digest".to_owned(),
            text(&manifest.canonical_digest().to_hex()),
        ),
        (
            "document_blake3".to_owned(),
            text(&manifest.cas_blake3.to_hex()),
        ),
        (
            "document_sha256".to_owned(),
            text(&manifest.content_sha256.to_hex()),
        ),
        ("issuer_cik".to_owned(), JsonValue::Int(i64::from(cik))),
        ("accession".to_owned(), text(&accession)),
        ("filed".to_owned(), text(&filed.to_string())),
        ("form".to_owned(), text(string(root, "form")?)),
        ("document_url".to_owned(), text(url)),
        ("cells".to_owned(), JsonValue::Array(rows)),
        ("identities".to_owned(), identities),
        ("residuals".to_owned(), residuals),
    ]));
    let mut out = String::new();
    canonical_json(&recipe, &mut out);
    Ok(Located {
        recipe: Some(out),
        cells,
        left_out,
    })
}

fn text(value: &str) -> JsonValue {
    JsonValue::Str(value.to_owned())
}

/// One recipe cell. The label is its context.
fn row(filing: &[u8], want: &Wanted, column: &Column, label: &Cell, cell: &Cell) -> JsonValue {
    // A filing has at most 16 MiB, so an offset always fits.
    let place = |at: usize| JsonValue::Int(at as i64);
    let digest = |cell: &Cell| text(&Digest32::blake3(&filing[cell.start..cell.end]).to_hex());
    JsonValue::Object(BTreeMap::from([
        ("id".to_owned(), text(&want.id)),
        ("start".to_owned(), place(cell.start)),
        ("end".to_owned(), place(cell.end)),
        ("cell_blake3".to_owned(), digest(cell)),
        ("context_start".to_owned(), place(label.start)),
        ("context_end".to_owned(), place(label.end)),
        ("context_blake3".to_owned(), digest(label)),
        ("unit".to_owned(), text(&want.unit)),
        ("support".to_owned(), text(&want.support)),
        ("period_start".to_owned(), column.start.clone()),
        ("period_end".to_owned(), column.end.clone()),
        ("comparable_base_year".to_owned(), want.base.clone()),
    ]))
}
