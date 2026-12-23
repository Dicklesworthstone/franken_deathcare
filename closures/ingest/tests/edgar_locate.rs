//! Finding a filing's figures by label, run as the real binary, up to a retained reproduction.
//!
//! The page is made up, and so are the figures SCI has not published. Its markup is not: styles, split
//! `$` columns, hidden cells and the script sec.gov adds are as in exhibits filed in 2024 to 2026.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::TermsStatus;
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json};
use fdcare_ingest::issuer_mirror::{Capture, IssuerMirror};
use fdcare_ingest::snapshot::{CaptureStatus, SourceManifest};

const MANIFEST: &str = include_str!(
    "../../../data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"
);
const TERMS: &str = "Synthetic public-domain terms.";
const URL: &str =
    "https://www.sec.gov/Archives/edgar/data/89089/000008908926000002/synthetic-ex991.htm";
const FONT: &str =
    "color:#000000;font-family:'Arial',sans-serif;font-size:9pt;font-weight:400;line-height:100%";
const SPACER: &str = "<td colspan=\"3\" style=\"background-color:#cceeff;padding:0 1pt\"></td>";
const THREE: &str = "Three Months Ended September 30,";
const NINE: &str = "Nine Months Ended September 30,";
static NEXT: AtomicU64 = AtomicU64::new(1);

/// A row label and its four figures: three months of 2026 and 2025, then nine.
type Row = (&'static str, [&'static str; 4]);

const REVENUE: [Row; 9] = [
    ("Revenue:", [""; 4]),
    ("Funeral", ["$600.1", "$580.2", "$1,838.0", "$1,790.3"]),
    ("Cemetery (1)", ["480.4", "470.5", "1,469.0", "1,420.6"]),
    (
        "Total revenue",
        ["1,080.5", "1,050.7", "3,307.0", "3,210.9"],
    ),
    ("Gross profit:", [""; 4]),
    ("Funeral", ["120.1", "110.2", "370.3", "350.4"]),
    ("Cemetery (1)", ["160.4", "150.5", "490.6", "470.7"]),
    ("Other, net", ["(1.5)", "—", "(4.5)", "2.5"]),
    (
        "Funeral services performed",
        ["86,000", "87,000", "267,311", "269,504"],
    ),
];

fn figure(shown: &str) -> String {
    let cell = |span: &str, side: &str, text: &str| {
        let text = if text.is_empty() {
            String::new()
        } else {
            format!(
                "<div style=\"margin-bottom:0.08pt;text-align:{side}\"><font style=\"{FONT}\">{text}</font></div>"
            )
        };
        format!(
            "<td{span} style=\"background-color:#cceeff;border-top:1pt solid #000000;padding:2px 0 2px 1pt;text-align:{side};vertical-align:bottom\">{text}</td>"
        )
    };
    match shown.strip_prefix('$') {
        Some(rest) => {
            cell("", "left", "$")
                + &cell("", "right", &format!("{rest}&#160;"))
                + &cell("", "right", "")
        }
        None if shown.is_empty() => SPACER.to_owned(),
        None => cell(" colspan=\"2\"", "right", shown) + &cell("", "right", ""),
    }
}

/// Two groups of columns, each with 2026 and 2025, and the rows under them.
fn block(groups: [&str; 2], rows: &[Row]) -> String {
    let heading = |span: u8, text: &str| {
        format!(
            "<td colspan=\"{span}\" style=\"border-bottom:1pt solid #000000;padding:2px 1pt;text-align:center;vertical-align:bottom\"><font style=\"{FONT}\">{text}</font></td>"
        )
    };
    let gap = "<td colspan=\"3\" style=\"display:none\"></td><td colspan=\"3\" style=\"padding:0 1pt\"></td>";
    let mut out = format!(
        "<tr>{gap}{}{gap}{}</tr><tr>{gap}",
        heading(9, groups[0]),
        heading(9, groups[1])
    );
    let years: Vec<String> = ["2026", "2025", "2026", "2025"]
        .iter()
        .map(|year| heading(3, year))
        .collect();
    out += &format!("{}</tr>", years.join(gap));
    // A row nobody sees, with a label the template asks for.
    out += "<tr style=\"display: none\"><td colspan=\"3\">Total revenue</td><td colspan=\"3\">1.0</td></tr>";
    for (label, figures) in rows {
        let figures: Vec<String> = figures.iter().map(|shown| figure(shown)).collect();
        out += &format!(
            "<tr><td colspan=\"3\" style=\"background-color:#cceeff;padding:2px 1pt 2px 13pt;text-align:left;text-indent:-9pt;vertical-align:bottom\"><font style=\"{FONT}\">{label}</font></td>{}</tr>",
            figures.join(SPACER)
        );
    }
    out
}

fn table(blocks: &str) -> String {
    format!(
        "<table style=\"border-collapse:collapse;display:inline-table;width:100.000%\"><tr><td style=\"width:1.0%\"></td></tr>{blocks}</table>"
    )
}

fn ordinary() -> String {
    page(&table(&block([THREE, NINE], &REVENUE)))
}

/// A page as sec.gov serves it.
fn page(tables: &str) -> String {
    format!(
        "<DOCUMENT>\n<TYPE>EX-99.1\n<SEQUENCE>2\n<FILENAME>synthetic-ex991.htm\n<DESCRIPTION>EX-99.1\n<TEXT>\n<html><head><title>Document</title>\n<script type=\"text/javascript\"  src=\"/Ywbw0/x-/TjZ\"></script></head><body>\
         <div><font style=\"{FONT}\">Synthetic page. Total revenue was &#8220;$3,307.0 million&#8221; &#38; more.</font></div>\
         <div><font style=\"{FONT}\">Consolidated Statement of Operations</font></div><div>(In millions, except services)</div>{tables}\
         <noscript><img src=\"https://www.sec.gov/akam/13/pixel\" style=\"visibility: hidden; position:absolute\"/></noscript></body></html>\n</TEXT>\n</DOCUMENT>\n"
    )
}

struct Bench {
    root: PathBuf,
}

impl Bench {
    fn new(page: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp/edgar-locate")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        fs::create_dir_all(&root).unwrap();
        let mut manifest = SourceManifest::from_json_line(MANIFEST).unwrap();
        manifest.data_vintage = "synthetic-locate".into();
        manifest.cas_blake3 = Digest32::blake3(page.as_bytes());
        manifest.content_sha256 = Sha256::digest(page.as_bytes());
        manifest.terms_sha256 = Sha256::digest(TERMS.as_bytes());
        manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(TERMS.as_bytes()));
        manifest.capture_status = CaptureStatus::Fixture {
            fixture_id: "synthetic-locate".into(),
            byte_len: page.len() as u64,
        };
        let bench = Self {
            root: root.canonicalize().unwrap(),
        };
        bench.put("manifest", &manifest.to_canonical_json());
        bench.put("page", page);
        bench.put("terms", TERMS);
        bench
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.root.join(name), text).unwrap();
    }

    fn run(&self, verb: &str, flags: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
        command.current_dir(&self.root).arg(verb);
        for (flag, value) in flags {
            command.args([*flag, *value]);
        }
        command.output().unwrap()
    }

    fn locate(&self, template: &str) -> Output {
        self.locate_pinned(template, Digest32::blake3(template.as_bytes()))
    }

    fn locate_pinned(&self, template: &str, pin: Digest32) -> Output {
        self.locate_at(template, pin, "2026-11-30", Some(URL))
    }

    fn locate_at(&self, template: &str, pin: Digest32, as_of: &str, url: Option<&str>) -> Output {
        self.put("template", template);
        let pin = pin.to_hex();
        let mut flags = vec![
            ("--manifest", "manifest"),
            ("--data", "page"),
            ("--template", "template"),
            ("--template-digest", pin.as_str()),
            ("--filed", "2026-10-28"),
            ("--as-of", as_of),
        ];
        flags.extend(url.map(|url| ("--document-url", url)));
        self.run("edgar-locate", &flags)
    }

    /// Retain what was located and read the figures back from the archive.
    fn figures(&self, recipe: &[u8]) -> Vec<(String, String)> {
        self.kept(recipe, "2026-11-30")
            .1
            .lines()
            .filter(|line| field(line, "record").as_deref() == Some("cell"))
            .map(|line| (field(line, "id").unwrap(), field(line, "value").unwrap()))
            .collect()
    }

    /// The bundle of a retained recipe, and what its replay says.
    fn kept(&self, recipe: &[u8], as_of: &str) -> (String, String) {
        self.put("recipe", std::str::from_utf8(recipe).unwrap());
        let archive = self.root.join("archive").to_string_lossy().into_owned();
        let kept = self.run(
            "edgar-retain",
            &[
                ("--root", &archive),
                ("--manifest", "manifest"),
                ("--data", "page"),
                ("--terms", "terms"),
                ("--recipe", "recipe"),
                ("--recipe-digest", &Digest32::blake3(recipe).to_hex()),
                ("--as-of", as_of),
            ],
        );
        assert_eq!(
            kept.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&kept.stderr)
        );
        let receipt = String::from_utf8(kept.stdout).unwrap();
        let bundle = field(&receipt, "bundle_digest").unwrap();
        let replay = self.run(
            "edgar-replay",
            &[("--root", &archive), ("--bundle", &bundle)],
        );
        assert_eq!(replay.status.code(), Some(0));
        (bundle, String::from_utf8(replay.stdout).unwrap())
    }
}

fn field(line: &str, name: &str) -> Option<String> {
    parse_json(line.trim())
        .ok()?
        .as_object()?
        .get(name)?
        .as_str()
        .map(str::to_owned)
}

/// `(id, table text, heading above, row label, column, unit)`.
type Want = (
    &'static str,
    &'static str,
    Option<&'static str>,
    &'static str,
    &'static str,
    &'static str,
);

const M: &str = "USD_millions";
const TITLE: &str = "Consolidated Statement of Operations";
const WANTED: [Want; 6] = [
    ("total", TITLE, None, "Total revenue", "nine", M),
    ("funeral", TITLE, Some("Revenue:"), "Funeral", "nine", M),
    ("cemetery", TITLE, Some("Revenue:"), "Cemetery", "nine", M),
    (
        "funeral-quarter",
        TITLE,
        Some("Revenue:"),
        "Funeral",
        "three",
        M,
    ),
    ("other", "(In millions,", None, "Other, net", "nine", M),
    (
        "services",
        TITLE,
        None,
        "Funeral services performed",
        "nine",
        "count",
    ),
];
const SUM: &str = "{\"id\":\"revenue-sum\",\"total\":\"total\",\"rounding\":\"exact\",\"terms\":[{\"cell\":\"funeral\",\"sign\":1},{\"cell\":\"cemetery\",\"sign\":1}]}";

fn template(wanted: &[Want], checks: &str) -> String {
    let column = |id: &str, heading: &str, start: &str| {
        format!(
            "{{\"id\":\"{id}\",\"headings\":[\"{heading}\",\"2026\"],\"period_start\":\"{start}\",\"period_end\":\"2026-09-30\"}}"
        )
    };
    let cells: Vec<String> = wanted.iter().map(|(id, table, under, row, column, unit)| format!(
        "{{\"id\":\"{id}\",\"table\":[\"{table}\"],\"under\":{},\"row\":\"{row}\",\"column\":\"{column}\",\"unit\":\"{unit}\",\"support\":\"consolidated-{unit}\",\"comparable_base_year\":null}}",
        under.map_or("null".to_owned(), |under| format!("\"{under}\"")),
    )).collect();
    format!(
        "{{\"schema\":\"fdcare.edgar-cell-template/1\",\"id\":\"synthetic\",\"form\":\"8-K\",\"columns\":[{},{}],\"cells\":[{}],\"identities\":[{checks}],\"residuals\":[]}}",
        column("three", THREE, "2026-07-01"),
        column("nine", NINE, "2026-01-01"),
        cells.join(",")
    )
}

fn refusal(output: &Output) -> (Option<i32>, String) {
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    (
        output.status.code(),
        field(last, "refusal_code").unwrap_or_default(),
    )
}

/// What the command says about each cell and check: its name, and the amount or the reason.
fn reported(output: &Output) -> Vec<(String, String)> {
    std::str::from_utf8(&output.stderr)
        .unwrap()
        .lines()
        .map(|line| {
            let said = field(line, "value").or_else(|| field(line, "status"));
            (field(line, "id").unwrap(), said.unwrap())
        })
        .collect()
}

#[test]
fn figures_named_by_label_come_back_from_the_archive() {
    let bench = Bench::new(&ordinary());
    let template = template(&WANTED, SUM);
    let found = bench.locate(&template);
    assert_eq!(
        found.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    assert_eq!(bench.locate(&template).stdout, found.stdout);
    let mut expected = [
        ("total", "3307.0"),
        ("funeral", "1838.0"),
        ("cemetery", "1469.0"),
        ("funeral-quarter", "600.1"),
        ("other", "-4.5"),
        ("services", "267311"),
    ];
    let said = reported(&found);
    let said: Vec<(&str, &str)> = said
        .iter()
        .map(|(id, value)| (id.as_str(), value.as_str()))
        .collect();
    assert_eq!(said, expected);
    expected.sort_unstable();
    let read = bench.figures(&found.stdout);
    let read: Vec<(&str, &str)> = read
        .iter()
        .map(|(id, value)| (id.as_str(), value.as_str()))
        .collect();
    assert_eq!(read, expected);
}

#[test]
fn what_is_not_found_is_named_with_the_reason() {
    let bench = Bench::new(&ordinary());
    let mut wanted = WANTED.to_vec();
    wanted[2].3 = "Cemetary";
    wanted.extend([
        (
            "wrong-table",
            "Balance Sheet",
            None,
            "Total revenue",
            "nine",
            M,
        ),
        ("two-rows", TITLE, None, "Funeral", "nine", M),
        ("no-figure", TITLE, None, "Revenue:", "nine", M),
        (
            "fraction",
            TITLE,
            Some("Gross profit:"),
            "Funeral",
            "nine",
            "count",
        ),
        ("again", TITLE, None, "Total revenue", "nine", M),
    ]);
    let found = bench.locate(&template(&wanted, SUM));
    assert_eq!(found.status.code(), Some(4));
    let said = reported(&found);
    let said: Vec<(&str, &str)> = said
        .iter()
        .map(|(id, what)| (id.as_str(), what.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            ("total", "3307.0"),
            ("funeral", "1838.0"),
            ("cemetery", "no_row"),
            ("funeral-quarter", "600.1"),
            ("other", "-4.5"),
            ("services", "267311"),
            ("wrong-table", "no_table"),
            ("two-rows", "ambiguous"),
            ("no-figure", "no_column"),
            ("fraction", "unreadable"),
            ("again", "repeated"),
            ("revenue-sum", "left_out"),
        ]
    );
    // What was found is still there, and the sum that lost a term is not.
    let recipe = parse_json(std::str::from_utf8(&found.stdout).unwrap()).unwrap();
    let recipe = recipe.as_object().unwrap();
    assert_eq!(recipe["cells"].as_array().unwrap().len(), 5);
    assert_eq!(recipe["identities"], JsonValue::Array(Vec::new()));
}

#[test]
fn a_column_is_the_one_under_all_its_headings() {
    // The headings again half way down, the other way round. The lower rows belong to the nearer ones.
    let both = block([THREE, NINE], &REVENUE[..4]) + &block([NINE, THREE], &REVENUE[7..8]);
    let bench = Bench::new(&page(&table(&both)));
    let found = bench.locate(&template(
        &[WANTED[0], WANTED[1], WANTED[2], WANTED[4]],
        SUM,
    ));
    assert_eq!(
        found.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    let read = bench.figures(&found.stdout);
    assert!(
        read.contains(&("total".into(), "3307.0".into())),
        "{read:?}"
    );
    assert!(read.contains(&("other".into(), "-1.5".into())), "{read:?}");
}

#[test]
fn a_tagged_figure_has_to_agree_with_its_unit() {
    let tagged = |scale: &str| {
        let figure = format!(
            "<ix:nonFraction unitRef=\"usd\" contextRef=\"c-1\" decimals=\"-5\" name=\"us-gaap:Revenues\" format=\"ixt:num-dot-decimal\" scale=\"{scale}\" id=\"f-1\">3,307.0</ix:nonFraction>"
        );
        let page = ordinary().replace(
            "3,307.0</font></div></td>",
            &format!("{figure}</font></div></td>"),
        );
        assert!(page.contains("ix:nonFraction"));
        Bench::new(&format!(
            "<?xml version='1.0' encoding='ASCII'?>\n<!--Synthetic-->\n{page}"
        ))
    };
    let template = template(&WANTED, SUM);
    let bench = tagged("6");
    let found = bench.locate(&template);
    assert_eq!(
        found.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    assert!(
        bench
            .figures(&found.stdout)
            .contains(&("total".into(), "3307.0".into()))
    );
    let found = tagged("3").locate(&template);
    assert_eq!(found.status.code(), Some(4));
    assert!(reported(&found).contains(&("total".into(), "unreadable".into())));
}

#[test]
fn a_template_is_held_to_its_pin_and_its_shape() {
    let bench = Bench::new(&ordinary());
    let good = template(&WANTED, SUM);
    let other = bench.locate_pinned(&good, Digest32::blake3(b"another template"));
    assert_eq!(refusal(&other), (Some(8), "FDCARE-REF-235".into()));
    let mut absent = [WANTED[0]];
    absent[0].1 = "Balance Sheet";
    let mut twice = WANTED;
    twice[1].0 = "total";
    for bad in [
        template(&absent, ""),
        template(&twice, SUM),
        template(&WANTED[..1], SUM),
        good.replace("\"column\":\"three\"", "\"column\":\"five\""),
        good.replace("\"unit\":\"count\"", "\"unit\":\"people\""),
        good.replace("cell-template/1", "cell-template/2"),
        good.replace(
            "\"headings\":[\"Nine Months Ended September 30,\",\"2026\"]",
            "\"headings\":[]",
        ),
        good.replacen(
            "\"residuals\":[]",
            "\"residuals\":[],\"value\":\"3,307.0\"",
            1,
        ),
        good.replacen("{", "", 1),
    ] {
        assert_eq!(
            refusal(&bench.locate(&bad)),
            (Some(8), "FDCARE-REF-251".into()),
            "{bad}"
        );
    }
    assert_eq!(
        bench
            .run("edgar-locate", &[("--data", "page")])
            .status
            .code(),
        Some(2)
    );
}

impl Bench {
    /// Have the binary write the manifest of the page, as for one an operator saved.
    fn snapshot(&self, source: &str, more: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
            .current_dir(&self.root)
            .args(["edgar-snapshot", "--source", source])
            .args(["--data", "page", "--terms", "terms"])
            .args(more)
            .output()
            .unwrap()
    }
}

#[test]
fn a_page_saved_by_hand_goes_all_the_way_to_the_mirror() {
    let bench = Bench::new(&ordinary());
    let saved = bench.snapshot("7.02", &["--terms-confirmed"]);
    let line = String::from_utf8(saved.stdout).unwrap();
    assert_eq!(
        saved.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&saved.stderr)
    );
    let manifest = SourceManifest::from_json_line(&line).unwrap();
    assert_eq!(
        manifest.capture_status,
        CaptureStatus::OperatorProvided {
            byte_len: ordinary().len() as u64
        }
    );
    assert_eq!(manifest.cas_blake3, Digest32::blake3(ordinary().as_bytes()));
    bench.put("manifest", &line);

    let template = template(&WANTED, SUM);
    let pin = Digest32::blake3(template.as_bytes());
    let today = manifest.pull_date_utc.to_string();
    // The manifest claims no address, so the reader has to be told one.
    let untold = bench.locate_at(&template, pin, &today, None);
    assert_eq!(refusal(&untold), (Some(8), "FDCARE-REF-251".into()));
    let found = bench.locate_at(&template, pin, &today, Some(URL));
    assert_eq!(
        found.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&found.stderr)
    );
    let (bundle, replay) = bench.kept(&found.stdout, &today);
    let header = replay.lines().next().unwrap();
    assert_eq!(
        field(header, "capture_status").as_deref(),
        Some("OperatorProvided")
    );
    assert_eq!(field(header, "document_url").as_deref(), Some(URL));

    let series: Vec<String> = WANTED
        .iter()
        .map(|(id, ..)| {
            format!(
                "{{\"id\":\"{id}\",\"measure\":\"{id}\",\"cells\":[{{\"bundle\":\"{bundle}\",\"cell\":\"{id}\"}}]}}"
            )
        })
        .collect();
    let recipe = format!(
        "{{\"schema\":\"fdcare.issuer-mirror-recipe/1\",\"series\":[{}]}}",
        series.join(",")
    );
    bench.put("series", &recipe);
    let mirror = bench.run(
        "edgar-mirror",
        &[
            ("--root", &bench.root.join("archive").to_string_lossy()),
            ("--recipe", "series"),
            (
                "--recipe-digest",
                &Digest32::blake3(recipe.as_bytes()).to_hex(),
            ),
        ],
    );
    assert_eq!(
        mirror.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&mirror.stderr)
    );
    let mirror = IssuerMirror::open(&mirror.stdout, Digest32::blake3(&mirror.stdout)).unwrap();
    assert_eq!(mirror.parts().cells.len(), WANTED.len());
    assert_eq!(mirror.parts().filings[0].capture, Capture::OperatorProvided);
    assert!(!mirror.holds_fixtures());
}

#[test]
fn a_downloaded_page_brings_its_own_address() {
    let bench = Bench::new(&ordinary());
    let kept = fs::read_to_string(bench.root.join("manifest")).unwrap();
    let mut manifest = SourceManifest::from_json_line(&kept).unwrap();
    let mut downloaded = |http_status| {
        manifest.capture_status = CaptureStatus::Captured {
            url: URL.into(),
            http_status,
            byte_len: ordinary().len() as u64,
        };
        bench.put("manifest", &manifest.to_canonical_json());
    };
    let template = template(&WANTED, SUM);
    let pin = Digest32::blake3(template.as_bytes());
    let at = |url| bench.locate_at(&template, pin, "2026-11-30", url);

    downloaded(200);
    let found = at(None);
    assert_eq!(found.status.code(), Some(0));
    assert_eq!(at(Some(URL)).stdout, found.stdout);
    let other = URL.replace("26000002", "26000003");
    assert_eq!(
        refusal(&at(Some(&other))),
        (Some(8), "FDCARE-REF-251".into())
    );
    // An error page is no filing, whatever address is given for it.
    downloaded(404);
    assert_eq!(refusal(&at(Some(URL))), (Some(8), "FDCARE-REF-251".into()));
}

#[test]
fn a_saved_page_needs_its_issuer_and_its_terms() {
    let bench = Bench::new(&ordinary());
    let confirmed = "--terms-confirmed";
    let none: &[&str] = &[];
    for unconfirmed in [none, &[confirmed, confirmed]] {
        let out = bench.snapshot("7.02", unconfirmed);
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
    let refused = |source: &str| refusal(&bench.snapshot(source, &[confirmed]));
    assert_eq!(refused("7.04"), (Some(3), "FDCARE-REF-250".into()));
    bench.put("page", &format!("{} 000-00-0000", ordinary()));
    assert_eq!(refused("7.02"), (Some(7), "FDCARE-REF-258".into()));
    bench.put("page", &ordinary());
    bench.put("terms", "");
    assert_eq!(refused("7.02"), (Some(8), "FDCARE-REF-251".into()));
}
