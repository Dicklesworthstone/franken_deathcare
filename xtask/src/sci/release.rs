//! Releases set out the way filing agents set one out, and the template that finds their figures by
//! table, row label and column heading. The tables below are those of the nine-month release of
//! `e2e:gate-pub-01`.
//!
//! The line names follow `planning/research` R7. The pages are not SCI's: the markup copies exhibits other
//! companies filed in 2025 and 2026, and every number that is not in the list of cells is filler.

use super::{Document, JsonValue, Printed, checks, object, s};

const QUARTER: &str = "Three Months Ended September 30,";
const NINE: &str = "Nine Months Ended September 30,";
const FONT: &str = "color:#000000;font-family:'Times New Roman',sans-serif;font-size:10pt;font-weight:400;line-height:100%";
/// Filing agents leave cells like this one behind. A browser gives it no column.
const HIDDEN: &str = "<td colspan=\"3\" style=\"display:none\"></td>";

pub(super) struct Column {
    pub id: &'static str,
    /// From the top down. Neighbours under one heading print it once.
    pub headings: &'static [&'static str],
    pub start: Option<&'static str>,
    pub end: &'static str,
}

const PERIODS: [Column; 4] = [
    Column {
        id: "quarter",
        headings: &[QUARTER, "2026"],
        start: Some("2026-07-01"),
        end: "2026-09-30",
    },
    Column {
        id: "quarter-prior",
        headings: &[QUARTER, "2025"],
        start: Some("2025-07-01"),
        end: "2025-09-30",
    },
    Column {
        id: "nine-months",
        headings: &[NINE, "2026"],
        start: Some("2026-01-01"),
        end: "2026-09-30",
    },
    Column {
        id: "nine-months-prior",
        headings: &[NINE, "2025"],
        start: Some("2025-01-01"),
        end: "2025-09-30",
    },
];

const BALANCES: [Column; 2] = [
    Column {
        id: "balance",
        headings: &["September 30, 2026"],
        start: None,
        end: "2026-09-30",
    },
    Column {
        id: "balance-prior",
        headings: &["December 31, 2025"],
        start: None,
        end: "2025-12-31",
    },
];

/// A line of a table and the published cells in it, by column. A name ending in a colon is a heading.
pub(super) type Line = (&'static str, &'static [(usize, &'static str)]);

pub(super) struct Table {
    pub title: &'static str,
    pub note: &'static str,
    pub columns: &'static [Column],
    pub lines: &'static [Line],
}

const TABLES: [Table; 6] = [
    Table {
        title: "Consolidated Segment Results",
        note: "(Dollars in millions)",
        columns: &PERIODS,
        lines: &[
            ("Revenue:", &[]),
            ("Funeral", &[(2, "funeral")]),
            ("Cemetery", &[(2, "cemetery")]),
            ("Total revenue", &[(2, "revenue")]),
            ("Gross profit:", &[]),
            ("Funeral", &[]),
            ("Cemetery", &[]),
        ],
    },
    Table {
        title: "Consolidated Funeral Results",
        note: "",
        columns: &PERIODS,
        lines: &[(
            "Funeral services performed (1)",
            &[(2, "services"), (3, "services-prior")],
        )],
    },
    Table {
        title: "Consolidated Cemetery Revenue",
        note: "(Dollars in millions)",
        columns: &PERIODS,
        lines: &[
            ("Atneed property", &[(2, "atneed-property")]),
            ("Atneed merchandise and service", &[(2, "atneed-goods")]),
            ("Recognized preneed property", &[(2, "preneed-property")]),
            (
                "Recognized preneed merchandise and service",
                &[(2, "preneed-goods")],
            ),
            ("Other", &[(2, "cemetery-other")]),
        ],
    },
    Table {
        title: "Cash Flow and Capital Spending",
        note: "(Dollars in millions)",
        columns: &PERIODS,
        lines: &[
            ("Operating cash flow", &[(2, "operating-cash")]),
            ("Capital spending:", &[]),
            ("Field improvements", &[(2, "capex-field")]),
            ("Cemetery development", &[(2, "capex-cemetery")]),
            ("Digital and corporate", &[(2, "capex-digital")]),
            ("Total", &[(2, "capex")]),
        ],
    },
    Table {
        title: "Recognized Trust Income",
        note: "(Dollars in millions)",
        columns: &PERIODS,
        lines: &[
            ("Preneed", &[(2, "preneed-income")]),
            ("Perpetual care", &[(2, "care-income")]),
        ],
    },
    Table {
        title: "Trust Investments at Market",
        note: "(Dollars in billions)",
        columns: &BALANCES,
        lines: &[
            ("Preneed", &[(0, "trust-preneed")]),
            ("Perpetual care", &[(0, "trust-care")]),
            ("Total trust investments", &[(0, "trust")]),
        ],
    },
];

fn td(span: usize, side: &str, text: &str) -> String {
    let text = if text.is_empty() {
        String::new()
    } else {
        format!(
            "<div style=\"margin-bottom:0.08pt;text-align:{side}\"><font style=\"{FONT}\">{text}</font></div>"
        )
    };
    format!(
        "<td colspan=\"{span}\" style=\"background-color:#cceeff;padding:2px 1pt;text-align:{side};vertical-align:bottom\">{text}</td>"
    )
}

fn heading_rows(columns: &[Column]) -> String {
    let depth = columns.first().map_or(0, |column| column.headings.len());
    let mut out = String::new();
    for level in 0..depth {
        out += &format!("<tr>{}", td(3, "left", ""));
        let mut at = 0;
        while let Some(first) = columns.get(at) {
            let alike = columns[at..]
                .iter()
                .take_while(|column| column.headings[..=level] == first.headings[..=level])
                .count();
            out += HIDDEN;
            out += &td(3 * alike, "center", first.headings[level]);
            at += alike;
        }
        out += "</tr>";
    }
    out
}

/// The nine-month release.
pub(super) fn page(cells: &[Printed], renamed: Option<&str>) -> Result<String, String> {
    page_of(&TABLES, cells, renamed)
}

/// A release as sec.gov would serve it. `renamed` prints the line of that cell under another name.
pub(super) fn page_of(
    tables: &[Table],
    cells: &[Printed],
    renamed: Option<&str>,
) -> Result<String, String> {
    let mut out = String::from(
        "<DOCUMENT>\n<TYPE>EX-99.1\n<TEXT>\n<html><head><title>Document</title><script type=\"text/javascript\" src=\"/akam/13/0\"></script></head><body>",
    );
    for table in tables {
        out += &format!(
            "<div><font style=\"{FONT}\">{}</font></div><div>{}</div><table style=\"border-collapse:collapse;display:inline-table;width:100.000%\"><tr><td style=\"width:1.0%\"></td></tr>{}",
            table.title,
            table.note,
            heading_rows(table.columns)
        );
        let mut dollar = !table.note.is_empty();
        for (at, (name, published)) in table.lines.iter().enumerate() {
            let other = published.iter().any(|(_, id)| Some(*id) == renamed);
            out += &format!(
                "<tr>{}",
                td(3, "left", if other { "Another line" } else { name })
            );
            for column in 0..table.columns.len() {
                if name.ends_with(':') {
                    out += &td(3, "right", "");
                    continue;
                }
                let value = match published.iter().find(|(place, _)| *place == column) {
                    None => format!("0.{at}{column}"),
                    Some((_, id)) => cells
                        .iter()
                        .find(|cell| cell.id == *id)
                        .map(|cell| cell.value.clone())
                        .ok_or_else(|| format!("the release has no {id}"))?,
                };
                out += &if dollar {
                    td(1, "left", "$") + &td(1, "right", &format!("{value}&#160;"))
                } else {
                    td(2, "right", &value)
                };
                out += &td(1, "left", "");
            }
            dollar &= name.ends_with(':');
            out += "</tr>";
        }
        out += "</table>";
    }
    Ok(
        out + "<noscript><img src=\"/akam/13/pixel\" style=\"visibility: hidden\"/></noscript></body></html>\n</TEXT>\n</DOCUMENT>\n"
    )
}

/// Where a release prints one cell.
struct Place<'a> {
    table: &'a Table,
    under: Option<&'static str>,
    line: &'static str,
    column: &'static Column,
}

fn place<'a>(tables: &'a [Table], id: &str) -> Option<Place<'a>> {
    tables.iter().find_map(|table| {
        let mut under = None;
        table.lines.iter().find_map(|(line, published)| {
            if line.ends_with(':') {
                under = Some(*line);
            }
            let (column, _) = published.iter().find(|(_, cell)| *cell == id)?;
            Some(Place {
                table,
                under,
                line,
                column: &table.columns[*column],
            })
        })
    })
}

/// The template of the nine-month release.
pub(super) fn template(of: &Document, cells: &[Printed]) -> Result<Vec<u8>, String> {
    template_of("synthetic-nine-months", &TABLES, of, cells)
}

/// What `edgar-locate` is to look for: names, periods and units, and no amount.
pub(super) fn template_of(
    id: &str,
    tables: &[Table],
    of: &Document,
    cells: &[Printed],
) -> Result<Vec<u8>, String> {
    let texts = |all: &[&str]| JsonValue::Array(all.iter().map(|text| s(text)).collect());
    let mut distinct: Vec<&Column> = Vec::new();
    for column in tables.iter().flat_map(|table| table.columns) {
        if !distinct.iter().any(|known| known.id == column.id) {
            distinct.push(column);
        }
    }
    let columns = distinct
        .into_iter()
        .map(|column| {
            object([
                ("id", s(column.id)),
                ("headings", texts(column.headings)),
                ("period_start", column.start.map_or(JsonValue::Null, s)),
                ("period_end", s(column.end)),
            ])
        })
        .collect();
    let wanted = cells
        .iter()
        .map(|cell| {
            let place = place(tables, cell.id)
                .filter(|place| (place.column.start, place.column.end) == (cell.start, cell.end))
                .ok_or_else(|| format!("the release does not print {} for its period", cell.id))?;
            Ok(object([
                ("id", s(cell.id)),
                ("table", texts(&[place.table.title])),
                ("under", place.under.map_or(JsonValue::Null, s)),
                ("row", s(place.line)),
                ("column", s(place.column.id)),
                ("unit", s(cell.unit)),
                ("support", s(cell.support)),
                (
                    "comparable_base_year",
                    cell.base
                        .map_or(JsonValue::Null, |year| JsonValue::Int(year.into())),
                ),
            ]))
        })
        .collect::<Result<_, String>>()?;
    let (identities, residuals) = checks(of);
    Ok(object([
        ("schema", s("fdcare.edgar-cell-template/1")),
        ("id", s(id)),
        ("form", s(of.form)),
        ("columns", JsonValue::Array(columns)),
        ("cells", JsonValue::Array(wanted)),
        ("identities", identities),
        ("residuals", residuals),
    ])
    .to_canonical_json()
    .into_bytes())
}
