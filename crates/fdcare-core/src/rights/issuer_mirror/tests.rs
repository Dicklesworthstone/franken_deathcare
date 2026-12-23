use super::*;

const TEN_K_2024: &str = "0000089089-25-000001";
const TEN_K_2025: &str = "0000089089-26-000001";

fn day(text: &str) -> CivilDate {
    parse_civil_date_iso(text, None).expect("date")
}

fn digest(label: &str) -> Digest32 {
    Digest32::blake3(label.as_bytes())
}

fn filing(accession: &str, filed: &str) -> Filing {
    Filing {
        accession: accession.to_owned(),
        issuer_cik: 89_089,
        form: "10-K".to_owned(),
        filed: day(filed),
        as_of: day("2026-11-30"),
        stale: false,
        capture: Capture::Captured,
        bundle: digest(&format!("bundle:{accession}")),
        manifest: digest(&format!("manifest:{accession}")),
        document: digest(&format!("document:{accession}")),
        document_sha256: Sha256::digest(accession.as_bytes()),
    }
}

fn series(id: &str, measure: &str, unit: Unit, base: Option<i16>) -> Series {
    Series {
        id: id.to_owned(),
        issuer_cik: 89_089,
        measure: measure.to_owned(),
        support: "consolidated".to_owned(),
        unit,
        comparable_base_year: base,
    }
}

/// One figure for a calendar year, at byte `start` of its filing.
fn cell(
    accession: &str,
    name: &str,
    series: &str,
    year: i16,
    value: &str,
    base: Option<i16>,
    start: u64,
) -> Cell {
    Cell {
        accession: accession.to_owned(),
        cell: name.to_owned(),
        series: series.to_owned(),
        period_start: Some(day(&format!("{year}-01-01"))),
        period_end: day(&format!("{year}-12-31")),
        comparable_base_year: base,
        value: Published::parse(value).expect("value"),
        start,
        end: start + 40,
        cell_digest: digest(&format!("cell:{accession}:{name}")),
        context_digest: digest(&format!("context:{accession}:{name}")),
        extraction_digest: digest(&format!("extraction:{accession}:{name}")),
    }
}

/// SCI's FY2025 revenue in thousands, its rounded FY2024 revenue in millions, and its 2024 comparable
/// services on both of the bases it has published them on.
fn parts() -> Parts {
    let identity = |accession: &str, id: &str, rounding, total: &str, terms: [&str; 2]| Identity {
        accession: accession.to_owned(),
        id: id.to_owned(),
        rounding,
        total: total.to_owned(),
        residual: Published::parse("0").expect("zero"),
        terms: terms.map(|name| (name.to_owned(), 1)).to_vec(),
    };
    let mut rounded = identity(
        TEN_K_2024,
        "revenue",
        Rounding::LastDigit,
        "total",
        ["funeral", "cemetery"],
    );
    rounded.residual = Published::parse("0.0").expect("zero");
    Parts {
        recipe: digest("recipe"),
        rights: SourceRights::public_core(digest("replaced"), digest("terms")),
        filings: vec![
            filing(TEN_K_2025, "2026-02-12"),
            filing(TEN_K_2024, "2025-02-13"),
        ],
        series: vec![
            series("total-k", "revenue", Unit::UsdThousands, None),
            series("funeral-k", "funeral-revenue", Unit::UsdThousands, None),
            series("cemetery-k", "cemetery-revenue", Unit::UsdThousands, None),
            series("total-m", "revenue", Unit::UsdMillions, None),
            series("funeral-m", "funeral-revenue", Unit::UsdMillions, None),
            series("cemetery-m", "cemetery-revenue", Unit::UsdMillions, None),
            series(
                "services-2024",
                "comparable-services",
                Unit::Count,
                Some(2024),
            ),
            series(
                "services-2025",
                "comparable-services",
                Unit::Count,
                Some(2025),
            ),
        ],
        cells: vec![
            cell(TEN_K_2025, "total", "total-k", 2025, "4309234", None, 100),
            cell(
                TEN_K_2025,
                "funeral",
                "funeral-k",
                2025,
                "2405530",
                None,
                200,
            ),
            cell(
                TEN_K_2025,
                "cemetery",
                "cemetery-k",
                2025,
                "1903704",
                None,
                300,
            ),
            cell(
                TEN_K_2025,
                "services",
                "services-2025",
                2025,
                "347696",
                Some(2025),
                400,
            ),
            cell(
                TEN_K_2025,
                "services-prior",
                "services-2025",
                2024,
                "350607",
                Some(2025),
                500,
            ),
            cell(TEN_K_2024, "total", "total-m", 2024, "4186.4", None, 100),
            cell(
                TEN_K_2024,
                "funeral",
                "funeral-m",
                2024,
                "2324.2",
                None,
                200,
            ),
            cell(
                TEN_K_2024,
                "cemetery",
                "cemetery-m",
                2024,
                "1862.2",
                None,
                300,
            ),
            cell(
                TEN_K_2024,
                "services",
                "services-2024",
                2024,
                "347894",
                Some(2024),
                400,
            ),
        ],
        identities: vec![
            identity(
                TEN_K_2025,
                "revenue",
                Rounding::Exact,
                "total",
                ["funeral", "cemetery"],
            ),
            rounded,
        ],
    }
}

fn mirror() -> IssuerMirror {
    IssuerMirror::build(parts(), digest("producer")).expect("mirror")
}

fn refusal(edit: impl FnOnce(&mut Parts)) -> SnapshotRefusal {
    let mut parts = parts();
    edit(&mut parts);
    IssuerMirror::build(parts, digest("producer")).expect_err("refused")
}

fn refused(edit: impl FnOnce(&mut Parts)) -> u16 {
    refusal(edit).code_num
}

fn named<'a>(parts: &'a mut Parts, accession: &str, name: &str) -> &'a mut Cell {
    parts
        .cells
        .iter_mut()
        .find(|cell| cell.accession == accession && cell.cell == name)
        .expect("cell")
}

/// The file with one edit, and its rows sealed again so that the digest is not what refuses it.
fn resealed(from: &str, to: &str) -> u16 {
    let text = String::from_utf8(mirror().encode()).expect("text");
    let edited = text.replacen(from, to, 1);
    assert_ne!(edited, text, "{from}");
    let (header, rows) = edited.split_once('\n').expect("header");
    let (_, old) = text.split_once('\n').expect("header");
    let header = header.replace(&digest(old).to_hex(), &digest(rows).to_hex());
    let file = format!("{header}\n{rows}");
    IssuerMirror::open(file.as_bytes(), digest(&file))
        .expect_err("refused")
        .code_num
}

#[test]
fn a_mirror_reads_back_as_it_was_built() {
    let built = mirror();
    let bytes = built.encode();
    let read = IssuerMirror::open(&bytes, built.digest()).expect("reads");
    assert_eq!(read, built);
    assert_eq!(read.encode(), bytes);
    assert!(!read.degraded());
    assert_eq!(read.contract().manifests.len(), 2);
    let text = String::from_utf8(bytes).expect("text");
    assert_eq!(text.lines().count(), 2 + 9);
    assert!(text.lines().nth(1).is_some_and(|line| line == CELL_HEADER));
}

#[test]
fn the_order_the_parts_come_in_does_not_change_a_byte() {
    let mut turned = parts();
    turned.filings.reverse();
    turned.series.reverse();
    turned.cells.reverse();
    turned.identities.reverse();
    for identity in &mut turned.identities {
        identity.terms.reverse();
    }
    let turned = IssuerMirror::build(turned, digest("producer")).expect("mirror");
    assert_eq!(turned.encode(), mirror().encode());
}

/// `KAT-DC-33`. SCI's 2024 comparable services are 347,894 on the 2024 base and 350,607 on the 2025 one.
#[test]
fn figures_on_two_comparable_bases_never_make_one_series() {
    let mirror = mirror();
    let services = |base| {
        mirror.history(
            89_089,
            "comparable-services",
            "consolidated",
            Unit::Count,
            base,
        )
    };
    let values = |base| -> Vec<String> {
        services(base)
            .expect("history")
            .iter()
            .map(|cell| cell.value.to_string())
            .collect()
    };
    assert_eq!(values(Some(2024)), ["347894"]);
    assert_eq!(values(Some(2025)), ["350607", "347696"]);
    assert_eq!(services(None).expect_err("no base named").code_num, 261);
    assert_eq!(
        services(Some(2023)).expect_err("no such base").code_num,
        250
    );

    // The older figure moved into the newer series, with and without its own base year.
    assert_eq!(
        refused(|parts| named(parts, TEN_K_2024, "services").series = "services-2025".into()),
        261
    );
    let relabelled = |parts: &mut Parts| {
        let cell = named(parts, TEN_K_2024, "services");
        cell.series = "services-2025".into();
        cell.comparable_base_year = None;
    };
    assert_eq!(refused(relabelled), 261);
    // A base year dropped from the measure would let every base in.
    assert_eq!(
        refused(|parts| {
            parts.series[7].comparable_base_year = None;
            for cell in &mut parts.cells {
                if cell.series == "services-2025" {
                    cell.comparable_base_year = None;
                }
            }
        }),
        261
    );
    assert_eq!(resealed(",2024,347894,", ",2025,347894,"), 261);
}

#[test]
fn an_identity_adds_figures_of_one_base_only() {
    let across = |parts: &mut Parts| {
        for name in ["services", "services-prior"] {
            named(parts, TEN_K_2025, name).period_start = Some(day("2024-01-01"));
            named(parts, TEN_K_2025, name).period_end = day("2024-12-31");
        }
        named(parts, TEN_K_2025, "services").series = "services-2024".into();
        named(parts, TEN_K_2025, "services").comparable_base_year = Some(2024);
        parts.identities[0].total = "services".into();
        parts.identities[0].terms = vec![("services-prior".into(), 1)];
    };
    assert_eq!(refused(across), 261);
}

#[test]
fn published_identities_are_added_up_again_from_the_rows() {
    let mirror = mirror();
    assert!(
        mirror
            .parts()
            .identities
            .iter()
            .all(|identity| identity.residual.is_zero())
    );
    // An identity that does not foot, and a residual that is not the one the figures leave.
    assert_eq!(
        refused(
            |parts| named(parts, TEN_K_2025, "total").value = Published::parse("4309235").unwrap()
        ),
        144
    );
    assert_eq!(
        refused(|parts| parts.identities[0].residual = Published::parse("1").unwrap()),
        144
    );
    assert_eq!(resealed(",4309234,", ",4309235,"), 144);
}

#[test]
fn a_rounded_total_may_miss_by_one_unit_of_its_last_digit() {
    let with = |total: &str, residual: &str| {
        let mut parts = parts();
        named(&mut parts, TEN_K_2024, "total").value = Published::parse(total).unwrap();
        parts.identities[1].residual = Published::parse(residual).unwrap();
        IssuerMirror::build(parts, digest("producer"))
            .map(|_| ())
            .map_err(|e| e.code_num)
    };
    assert_eq!(with("4186.5", "0.1"), Ok(()));
    assert_eq!(with("4186.3", "-0.1"), Ok(()));
    assert_eq!(with("4186.6", "0.2"), Err(144));
    assert_eq!(
        with("4186.5", "0.0"),
        Err(144),
        "the miss is recorded, never absorbed"
    );
    // A total printed to the million may miss by a whole million.
    assert_eq!(with("4187", "0.6"), Ok(()));
    assert_eq!(with("4188", "1.6"), Err(144));
}

#[test]
fn a_conflict_is_carried_and_marks_the_mirror_degraded() {
    let mut parts = parts();
    named(&mut parts, TEN_K_2025, "total").value = Published::parse("4323793").unwrap();
    parts.identities[0].rounding = Rounding::Conflicted;
    parts.identities[0].residual = Published::parse("14559").unwrap();
    let mirror = IssuerMirror::build(parts.clone(), digest("producer")).expect("mirror");
    assert!(mirror.degraded());
    parts.identities[0].residual = Published::parse("0").unwrap();
    let hidden = IssuerMirror::build(parts, digest("producer")).expect_err("a hidden gap");
    assert_eq!(hidden.code_num, 144);

    let mut stale = self::parts();
    stale.filings[0].stale = true;
    assert!(
        IssuerMirror::build(stale, digest("producer"))
            .expect("mirror")
            .degraded()
    );
}

#[test]
fn an_identity_adds_like_to_like() {
    type Edit = fn(&mut Parts);
    let edits: [(&str, Edit); 8] = [
        ("an absent cell", |parts| {
            parts.identities[0].terms[0].0 = "absent".into()
        }),
        ("a filing it is not in", |parts| {
            parts.identities[0].accession = "absent".into()
        }),
        ("its own total", |parts| {
            parts.identities[0].terms[0].0 = "total".into()
        }),
        ("a term twice", |parts| {
            parts.identities[0].terms[0].0 = "cemetery".into()
        }),
        ("a sign of two", |parts| parts.identities[0].terms[0].1 = 2),
        ("another period", |parts| {
            named(parts, TEN_K_2025, "funeral").period_start = Some(day("2025-04-01"));
        }),
        ("another unit", |parts| {
            named(parts, TEN_K_2025, "funeral").series = "funeral-m".into();
            parts.series.retain(|series| series.id != "funeral-k");
        }),
        ("nothing", |parts| parts.identities[0].terms.clear()),
    ];
    for (what, edit) in edits {
        let refusal = refusal(edit);
        assert_eq!(refusal.code_num, 251, "{what}");
        assert!(
            refusal.detail.starts_with("`revenue` "),
            "{what}: {}",
            refusal.detail
        );
    }
}

#[test]
fn only_public_core_filings_of_the_two_issuers_are_held() {
    assert_eq!(
        refused(|parts| parts.filings[0].issuer_cik = 47_518),
        251,
        "Hillenbrand"
    );
    assert_eq!(
        refused(|parts| parts.rights = parts.rights.clone().for_source("4.14")),
        265
    );
    assert_eq!(
        refused(|parts| parts.rights.terms = TermsStatus::Unconfirmed),
        265
    );
    assert_eq!(
        refused(|parts| parts.rights.export = BTreeSet::from([ExportForm::Moments])),
        265
    );
    assert_eq!(
        resealed("\"lane\":\"CoreT0T1\"", "\"lane\":\"InternalT2\""),
        265
    );
}

#[test]
fn rows_that_do_not_fit_their_filing_are_refused() {
    type Edit = fn(&mut Parts);
    let edits: [(&str, Edit); 12] = [
        ("a filing twice", |parts| {
            parts.filings.push(parts.filings[0].clone())
        }),
        ("a filing without cells", |parts| {
            parts.cells.retain(|cell| cell.accession == TEN_K_2025);
            parts.identities.pop();
            parts
                .series
                .retain(|s| !s.id.ends_with("-m") && s.id != "services-2024");
        }),
        ("a filing read before it was filed", |parts| {
            parts.filings[0].as_of = day("2026-02-11")
        }),
        ("a series without cells", |parts| {
            parts.series.push(series("empty", "empty", Unit::Usd, None));
        }),
        ("a series twice", |parts| {
            let mut again = parts.series[0].clone();
            again.id = "again".into();
            parts.series.push(again);
        }),
        ("a cell twice", |parts| {
            parts.cells.push(parts.cells[0].clone())
        }),
        ("one place read twice", |parts| parts.cells[1].start = 100),
        ("a cell of no filing", |parts| {
            parts.cells[0].accession = "0000089089-26-000009".into()
        }),
        ("a cell of no series", |parts| {
            parts.cells[0].series = "absent".into()
        }),
        ("a period after the filing", |parts| {
            named(parts, TEN_K_2025, "services").period_end = day("2026-12-31");
        }),
        ("a period that ends before it starts", |parts| {
            named(parts, TEN_K_2025, "services").period_start = Some(day("2026-01-01"));
        }),
        ("half a service", |parts| {
            named(parts, TEN_K_2025, "services").value = Published::parse("347696.5").unwrap();
        }),
    ];
    for (what, edit) in edits {
        assert_eq!(refused(edit), 251, "{what}");
    }
}

#[test]
fn a_file_is_pinned_sealed_and_written_one_way() {
    let bytes = mirror().encode();
    let text = String::from_utf8(bytes.clone()).expect("text");
    let open = |file: &str| {
        IssuerMirror::open(file.as_bytes(), digest(file))
            .map(|_| ())
            .map_err(|e| e.code_num)
    };
    assert_eq!(
        IssuerMirror::open(&bytes, digest("other"))
            .expect_err("pin")
            .code_num,
        235
    );
    assert_eq!(open(&text), Ok(()));
    // A row changed under the header that was written for the old rows.
    assert_eq!(open(&text.replacen(",4309234,", ",4309235,", 1)), Err(235));
    for (from, to) in [
        ("\"version\":1", "\"version\":2"),
        ("\"version\":1", "\"version\":0"),
        ("\"version\":1", "\"version\": 1"),
        ("\"version\":1,", "\"version\":1,\"version\":1,"),
        ("\"version\":1,", "\"version\":1,\"note\":\"x\","),
        ("\"row_count\":9", "\"row_count\":8"),
        ("\"producer\":\"", "\"producer\":\"0"),
        ("\"freshness\":\"Unknown\"", "\"freshness\":\"Fresh\""),
        ("\"capture\":\"Captured\"", "\"capture\":\"Missing\""),
        ("\"capture\":\"Captured\",", ""),
        ("\"unit\":\"count\"", "\"unit\":\"USD_trillions\""),
        ("\"rounding\":\"exact\"", "\"rounding\":\"about\""),
        ("\"sign\":1", "\"sign\":300"),
        ("accession,cell,", "cell,accession,"),
        (",4309234,", ",4309234.,"),
        (",4309234,", ",04309234,"),
        (",4309234,", ",4,309,234,"),
        (",100,140,", ",0100,140,"),
        (",2025-01-01,", ",2025-1-1,"),
    ] {
        assert_eq!(resealed(from, to), 251, "{from} -> {to}");
    }
    assert_eq!(open(""), Err(251));
    assert_eq!(open("{}"), Err(251));
    assert_eq!(open(&text[..text.len() - 1]), Err(235));
    assert_eq!(open(&text.replace('\n', "\r\n")), Err(235));
}

#[test]
fn a_mirror_says_how_each_filing_was_obtained() {
    let statuses = [
        CaptureStatus::Captured {
            url: "https://www.sec.gov/x.htm".to_owned(),
            http_status: 200,
            byte_len: 1,
        },
        CaptureStatus::OperatorProvided { byte_len: 1 },
        CaptureStatus::Fixture {
            fixture_id: "x".to_owned(),
            byte_len: 1,
        },
    ];
    for status in &statuses {
        let capture = Capture::of(status).expect("a capture");
        // The word is the one the filing's own manifest uses.
        assert_eq!(capture.as_str(), status.kind_str());
        let mut one = parts();
        one.filings[1].capture = capture;
        let built = IssuerMirror::build(one, digest("producer")).expect("mirror");
        let bytes = built.encode();
        let read = IssuerMirror::open(&bytes, Digest32::blake3(&bytes)).expect("mirror");
        let kept = |accession: &str| {
            let of = |filing: &&Filing| filing.accession == accession;
            read.parts().filings.iter().find(of).map(|f| f.capture)
        };
        assert_eq!(kept(TEN_K_2024), Some(capture));
        assert_eq!(kept(TEN_K_2025), Some(Capture::Captured));
        // One made-up filing is enough.
        assert_eq!(read.holds_fixtures(), capture == Capture::Fixture);
    }
    let missing = CaptureStatus::Missing {
        reason: "x".to_owned(),
        operator_bead: None,
    };
    assert_eq!(Capture::of(&missing), None);
}

#[test]
fn the_lineage_and_the_contract_are_derived_not_declared() {
    let built = mirror();
    let from = built.parts().rights.lineage.to_hex();
    assert_eq!(resealed(&from, &digest("forged").to_hex()), 251);
    let mut other = parts();
    other.recipe = digest("another recipe");
    let other = IssuerMirror::build(other, digest("producer")).expect("mirror");
    assert_ne!(other.contract().lineage, built.contract().lineage);
    assert_eq!(other.contract().schema, built.contract().schema);
}

#[test]
fn decimals_keep_the_places_their_filing_prints() {
    for text in [
        "0",
        "0.0",
        "-0.29",
        "17.01",
        "1838.0",
        "4309234",
        "-1.000000000000000001",
    ] {
        assert_eq!(Published::parse(text).expect(text).to_string(), text);
    }
    assert_ne!(
        Published::parse("1838").unwrap(),
        Published::parse("1838.0").unwrap()
    );
    let long = "9".repeat(40);
    for text in [
        "",
        "-",
        ".5",
        "5.",
        "-0",
        "-0.0",
        "01",
        "+1",
        "1,838.0",
        "$5",
        "(5)",
        " 5",
        "1e3",
        "1.2.3",
        "0.0000000000000000001",
        &long,
    ] {
        assert!(Published::parse(text).is_err(), "{text:?}");
    }
}

#[test]
fn decimals_add_exactly_or_not_at_all() {
    let published = |text: &str| Published::parse(text).expect(text);
    for (left, right, sign, sum) in [
        ("8.52", "8.53", -1, "-0.01"),
        ("3307.0", "3307", -1, "0.0"),
        ("0", "17.01", 1, "17.01"),
        ("-0.29", "0.3", 1, "0.01"),
    ] {
        let total = published(left).plus(published(right), sign);
        assert_eq!(total.expect(sum).to_string(), sum);
    }
    let most = published(&i128::MAX.to_string());
    assert_eq!(most.plus(published("1"), 1), None);
    assert_eq!(most.plus(published("0.1"), 1), None);
    assert_eq!(most.plus(published("0"), 1), Some(most));
}
