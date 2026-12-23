use std::collections::BTreeMap;

use fdcare_core::ids::Sha256;
use fdcare_core::rights::SourceRights;
use fdcare_core::rights::issuer_mirror::{Identity, Parts};
use fdcare_core::rights::source_manifest::wire::parse_civil_date_iso;
use fdcare_core::time::CivilDate;

use super::*;

const REPORT: &str = "0000089089-26-000001";
const PRIOR: &str = "0000089089-25-000001";
const YEAR: &str = "2025-01-01/2025-12-31";
const LAST_YEAR: &str = "2024-01-01/2024-12-31";

/// The parts of the published FY2025 sums. Their totals are the known answers under test.
#[rustfmt::skip]
const PARTS: [(&str, &str); 33] = [
    ("sales", "1321645"), ("income", "10614"), ("acquired", "562045"), ("services", "565688"),
    ("contracts", "671862"), ("refunds", "19609"), ("fx", "975"), ("other", "7849"),
    ("held-in-trust", "5784398"), ("trust-other", "232560"), ("trust-care", "2398613"),
    ("trust-receivable", "1561836"), ("fair-cost", "6672828"), ("fair-gains", "1488133"),
    ("fair-losses", "195951"), ("revenue-gross", "2790149"), ("revenue-cancelable", "1010883"),
    ("funeral-atneed", "1209585"), ("funeral-preneed", "769136"), ("funeral-other-1", "107630"),
    ("funeral-other-2", "93195"), ("funeral-other-3", "225984"), ("cemetery-part-1", "435682"),
    ("cemetery-part-2", "896166"), ("cemetery-part-3", "421696"), ("cemetery-other", "150160"),
    ("total-us", "4095100"), ("total-canada", "214134"), ("backlog-deferred", "1.78"),
    ("backlog-cancelable", "1.01"), ("backlog-receipts", "5.78"), ("backlog-allowance", "0.29"),
    ("backlog-insurance", "8.73"),
];
/// Cells that are both a part of one sum and named again by another table.
const AGAIN: [(&str, &str); 5] = [
    ("deferred-net", "1779266"),
    ("trust-fair", "7965010"),
    ("care-investments", "2398613"),
    ("care-corpus", "2381507"),
    ("preneed-investments", "5798957"),
];
const CORPUS: (&str, &str) = ("preneed-corpus", "5784398");

fn day(text: &str) -> CivilDate {
    parse_civil_date_iso(text, None).unwrap()
}

fn digest(label: &str) -> Digest32 {
    Digest32::blake3(label.as_bytes())
}

fn number(text: &str) -> Published {
    Published::parse(text).unwrap()
}

/// A draft of a mirror, with one series for every name, unit and base.
struct Draft(Parts);

impl Draft {
    fn new() -> Self {
        Self(Parts {
            recipe: digest("recipe"),
            rights: SourceRights::public_core(digest("replaced"), digest("terms")),
            filings: Vec::new(),
            series: Vec::new(),
            cells: Vec::new(),
            identities: Vec::new(),
        })
    }

    fn filing(&mut self, accession: &str, filed: &str) {
        self.0.filings.push(Filing {
            accession: accession.to_owned(),
            issuer_cik: SCI,
            form: "10-K".to_owned(),
            filed: day(filed),
            as_of: day("2026-11-30"),
            stale: false,
            capture: Capture::Captured,
            bundle: digest(&format!("bundle:{accession}")),
            manifest: digest(&format!("manifest:{accession}")),
            document: digest(&format!("document:{accession}")),
            document_sha256: Sha256::digest(accession.as_bytes()),
        });
    }

    fn cell(
        &mut self,
        accession: &str,
        (name, value): (&str, &str),
        unit: Unit,
        when: &str,
        base: Option<i16>,
    ) {
        let (measure, support) = match base {
            Some(_) => (MEASURE, SUPPORT),
            None => (name, "consolidated"),
        };
        let id = base.map_or(name.to_owned(), |year| format!("{measure}.{year}"));
        if !self.0.series.iter().any(|series| series.id == id) {
            self.0.series.push(Series {
                id: id.clone(),
                issuer_cik: SCI,
                measure: measure.to_owned(),
                support: support.to_owned(),
                unit,
                comparable_base_year: base,
            });
        }
        let (start, end) = when
            .split_once('/')
            .map_or((None, when), |(start, end)| (Some(day(start)), end));
        let at = 100 * (self.0.cells.len() as u64 + 1);
        self.0.cells.push(Cell {
            accession: accession.to_owned(),
            cell: name.to_owned(),
            series: id,
            period_start: start,
            period_end: day(end),
            comparable_base_year: base,
            value: number(value),
            start: at,
            end: at + 40,
            cell_digest: digest(&format!("cell:{accession}:{name}")),
            context_digest: digest(&format!("context:{accession}:{name}")),
            extraction_digest: digest(&format!("extraction:{accession}:{name}")),
        });
    }

    fn identity(&mut self, id: &str, rounding: Rounding, total: &str, term: &str, residual: &str) {
        self.0.identities.push(Identity {
            accession: REPORT.to_owned(),
            id: id.to_owned(),
            rounding,
            total: total.to_owned(),
            residual: number(residual),
            terms: vec![(term.to_owned(), 1)],
        });
    }

    fn mirror(self) -> IssuerMirror {
        IssuerMirror::build(self.0, digest("producer")).unwrap()
    }
}

/// The FY2025 report and the comparable services of two reports, with some amounts replaced.
fn draft(changed: &[(&str, &str)]) -> Draft {
    let mut amounts: BTreeMap<&str, &str> = PARTS
        .into_iter()
        .chain(AGAIN)
        .chain([CORPUS, ("opening", "6917695")])
        .collect();
    for sum in EIGHT.iter().flat_map(|known| known.sums) {
        amounts.insert(sum.total, sum.amount);
    }
    let mut services = COMPARABLE.map(|(_, _, amount)| amount);
    for (name, amount) in changed {
        match name.strip_prefix("services-") {
            Some(at) => services[at.parse::<usize>().unwrap()] = amount,
            None => *amounts.get_mut(name).unwrap() = amount,
        }
    }
    let mut draft = Draft::new();
    draft.filing(REPORT, "2026-02-12");
    draft.filing(PRIOR, "2025-02-13");
    for (name, amount) in amounts {
        let unit = if name.starts_with("backlog") {
            Unit::UsdBillions
        } else {
            Unit::UsdThousands
        };
        let when = if name == "opening" {
            "2024-12-31"
        } else {
            YEAR_END
        };
        draft.cell(REPORT, (name, amount), unit, when, None);
    }
    let [first, restated, second] = services;
    draft.cell(
        PRIOR,
        ("services", first),
        Unit::Count,
        LAST_YEAR,
        Some(2024),
    );
    draft.cell(
        REPORT,
        ("services-restated", restated),
        Unit::Count,
        LAST_YEAR,
        Some(2025),
    );
    draft.cell(
        REPORT,
        ("services-compared", second),
        Unit::Count,
        YEAR,
        Some(2025),
    );
    draft
}

fn with_gaps(changed: &[(&str, &str)]) -> IssuerMirror {
    let mut draft = draft(changed);
    let open = Rounding::Conflicted;
    draft.identity("care-gap", open, "care-investments", "care-corpus", "17106");
    draft.identity(
        "preneed-gap",
        open,
        "preneed-investments",
        "preneed-corpus",
        "14559",
    );
    draft.mirror()
}

fn book(mirror: &IssuerMirror) -> Book<'_> {
    Book {
        mirror,
        pin: mirror.digest(),
        issuer: SCI,
        name: "SCI",
        synthetic: false,
    }
}

fn code<T>(outcome: Result<T, ReadError>) -> Option<u16> {
    outcome.err().map(|error| error.0)
}

#[test]
fn the_eight_known_identities_foot_and_the_two_gaps_stay_open() {
    let mirror = with_gaps(&[]);
    let (rows, exact) = book(&mirror).known_annual().unwrap();
    assert_eq!((rows.len(), exact), (17, 8));
    let open: Vec<_> = rows
        .iter()
        .filter(|row| row.verdict == Verdict::Conflicted)
        .map(|row| (row.id.as_str(), row.residual.to_string()))
        .collect();
    assert_eq!(
        open,
        [
            ("care-gap", "17106".to_owned()),
            ("preneed-gap", "14559".to_owned())
        ]
    );
    for row in rows.iter().take(15) {
        assert_eq!(row.verdict, Verdict::Exact, "{}", row.id);
        assert!(row.residual.is_zero(), "{}", row.id);
        assert_eq!(Some(row.observed), row.known, "{}", row.id);
    }
}

#[test]
fn a_total_may_miss_by_one_unit_of_its_last_digit_and_no_more() {
    let known = |changed: &[(&str, &str)]| {
        let mirror = with_gaps(changed);
        book(&mirror).known_annual().map(|(rows, exact)| {
            let off: Vec<_> = rows
                .iter()
                .filter(|row| row.verdict == Verdict::RoundingResidual)
                .map(|row| (row.id.clone(), row.residual.to_string()))
                .collect();
            (exact, off)
        })
    };
    let backlog = |residual: &str| (7, vec![("backlog".to_owned(), residual.to_owned())]);
    assert_eq!(
        known(&[("backlog-total", "17.02")]).unwrap(),
        backlog("0.01")
    );
    assert_eq!(
        known(&[("backlog-insurance", "8.74")]).unwrap(),
        backlog("-0.01")
    );
    for changed in [
        &[("backlog-total", "17.03")][..],
        &[("backlog-insurance", "8.71")],
        &[("closing", "7563666")],
        // Total and part moved together: the sum foots, on an amount nobody published.
        &[("backlog-total", "17.02"), ("backlog-insurance", "8.74")],
    ] {
        assert_eq!(code(known(changed)), Some(144), "{changed:?}");
    }
}

#[test]
fn an_open_gap_is_neither_closed_nor_resized() {
    let mut closed = draft(&[("care-corpus", "2398613")]);
    closed.identity(
        "care-gap",
        Rounding::Exact,
        "care-investments",
        "care-corpus",
        "0",
    );
    let mut resized = draft(&[("care-corpus", "2381508")]);
    resized.identity(
        "care-gap",
        Rounding::Conflicted,
        "care-investments",
        "care-corpus",
        "17105",
    );
    for draft in [closed, resized] {
        let mirror = draft.mirror();
        assert_eq!(code(book(&mirror).known_annual()), Some(144));
    }
    let mut left_out = draft(&[]);
    left_out.identity(
        "another",
        Rounding::Conflicted,
        "care-investments",
        "care-corpus",
        "17106",
    );
    let mirror = left_out.mirror();
    assert_eq!(code(book(&mirror).known_annual()), Some(250));
}

#[test]
fn a_known_answer_is_read_from_the_one_report_and_in_its_own_unit() {
    let mut none = Draft::new();
    none.filing(PRIOR, "2025-02-13");
    none.cell(
        PRIOR,
        ("closing", "7563664"),
        Unit::UsdThousands,
        "2024-12-31",
        None,
    );
    let mirror = none.mirror();
    assert_eq!(code(book(&mirror).known_annual()), Some(250));

    let mut two = draft(&[]);
    two.cell(
        PRIOR,
        ("closing", "7563664"),
        Unit::UsdThousands,
        YEAR_END,
        None,
    );
    two.0.filings[1].filed = day("2026-02-13");
    let mirror = two.mirror();
    assert_eq!(code(book(&mirror).known_annual()), Some(251));

    let mut millions = draft(&[]);
    for series in &mut millions.0.series {
        if series.id == "opening" {
            series.unit = Unit::UsdMillions;
        }
    }
    let mirror = millions.mirror();
    assert_eq!(code(book(&mirror).known_annual()), Some(251));
}

#[test]
fn comparable_figures_keep_the_base_they_were_published_on() {
    let mirror = with_gaps(&[]);
    let rows = book(&mirror).known_bases().unwrap();
    let said: Vec<_> = rows
        .iter()
        .map(|row| (row.id.as_str(), row.cell.value.to_string()))
        .collect();
    assert_eq!(
        said,
        [
            ("comparable-services.2024", "347894".to_owned()),
            ("comparable-services.2025", "350607".to_owned()),
            ("comparable-services.2025", "347696".to_owned()),
        ]
    );
    // The restated 2024 figure under the old base is the splice this check is for.
    let mirror = with_gaps(&[("services-0", "350607")]);
    assert_eq!(code(book(&mirror).known_bases()), Some(261));
    let mut one_base = draft(&[]);
    one_base
        .0
        .cells
        .retain(|cell| cell.comparable_base_year != Some(2024));
    one_base
        .0
        .series
        .retain(|series| series.comparable_base_year != Some(2024));
    one_base
        .0
        .filings
        .retain(|filing| filing.accession == REPORT);
    let mirror = one_base.mirror();
    assert_eq!(code(book(&mirror).known_bases()), Some(250));
}

#[test]
fn the_pages_hold_every_row_once_with_its_claim() {
    let mirror = with_gaps(&[]);
    let book = book(&mirror);
    let (rows, _) = book.known_annual().unwrap();
    let whole = page(&book, &rows, 0, 50).unwrap();
    assert_eq!((whole.rows.len(), whole.more), (17, false));
    // `closing` and `total-revenue` are each the total of two sums, and are claimed once.
    assert_eq!((whole.claims.len(), whole.filings.len()), (15, 1));
    let mut walked = Vec::new();
    loop {
        let next = page(&book, &rows, walked.len(), 5).unwrap();
        for row in &next.rows {
            let named = |claim: &String| row.to_canonical_json().contains(claim.as_str());
            assert!(next.claims.keys().any(named));
        }
        let more = next.more;
        walked.extend(next.rows);
        if !more {
            break;
        }
    }
    assert_eq!(walked, whole.rows);
}

#[test]
fn made_up_and_later_filings_are_kept_out_of_the_wrong_world_and_time() {
    let at = |text: &str| DcInstant::from_secs(day(text).to_unix_days() * 86_400).unwrap();
    let real = with_gaps(&[]);
    let mut made_up = draft(&[]);
    made_up.0.filings[0].capture = Capture::Fixture;
    let made_up = made_up.mirror();
    for (world, refusal) in [
        (WorldKind::Sim, None),
        (WorldKind::Replay, None),
        (WorldKind::Shadow, Some(308)),
    ] {
        assert_eq!(code(fits(&made_up, world, at("2026-11-30"))), refusal);
        assert_eq!(code(fits(&real, world, at("2026-11-30"))), None);
        assert_eq!(code(fits(&real, world, at("2026-11-29"))), Some(108));
    }
}

#[test]
fn a_claim_encloses_the_printed_decimal() {
    for text in ["17.01", "-0.29", "1838.0", "4309234", "0"] {
        let (lo, hi) = enclosure(number(text)).unwrap();
        assert_eq!(lo, hi, "{text}");
        assert_eq!(lo, text.parse::<f64>().unwrap());
    }
    let (lo, hi) = enclosure(number("9007199254740993")).unwrap();
    let whole = 9_007_199_254_740_993_i64;
    assert!((lo as i64) < whole && (hi as i64) > whole);
}
