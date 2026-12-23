//! The issuer mirror command, run as the real binary over retained synthetic filings.
//!
//! The figures are ones SCI has published. The filings around them are made up, so nothing here shows
//! that the real filings were captured or that a public gate has passed.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::TermsStatus;
use fdcare_core::rights::source_manifest::wire::parse_civil_date_iso;
use fdcare_ingest::edgar::archive::{ReproductionInputs, retain_reproduction};
use fdcare_ingest::issuer_mirror::{Capture, IssuerMirror, Unit};
use fdcare_ingest::snapshot::{CaptureStatus, SourceManifest};

const MANIFEST: &str = include_str!(
    "../../../data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"
);
const TERMS: &str = "Synthetic public-domain terms.";
static NEXT: AtomicU64 = AtomicU64::new(1);

/// One published figure: name, unit, calendar year, comparable base and the text of its table cell.
type Figure = (&'static str, &'static str, i16, Option<i16>, &'static str);

const FY2025: [Figure; 5] = [
    ("total", "USD_thousands", 2025, None, "$ 4,309,234"),
    ("funeral", "USD_thousands", 2025, None, "2,405,530"),
    ("cemetery", "USD_thousands", 2025, None, "1,903,704"),
    ("services", "count", 2025, Some(2025), "347,696"),
    ("services-prior", "count", 2024, Some(2025), "350,607"),
];
const FY2024: [Figure; 4] = [
    ("total", "USD_millions", 2024, None, "4,186.4"),
    ("funeral", "USD_millions", 2024, None, "2,324.2"),
    ("cemetery", "USD_millions", 2024, None, "1,862.2"),
    ("services", "count", 2024, Some(2024), "347,894"),
];

fn scratch() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-tmp/edgar-mirror")
        .join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
    fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, out);
            } else {
                out.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    visit(root, &mut out);
    out
}

struct Filing {
    accession: &'static str,
    filed: &'static str,
    terms: &'static str,
    /// Total and terms of a sum the issuer's own figures do not support.
    conflict: Option<(&'static str, &'static str)>,
}

impl Filing {
    const fn new(accession: &'static str, filed: &'static str) -> Self {
        Self {
            accession,
            filed,
            terms: TERMS,
            conflict: None,
        }
    }

    /// Lay the figures out as a filing, reproduce them and retain the result.
    fn retain(&self, root: &Path, figures: &[Figure]) -> Result<Digest32, u16> {
        let url = format!(
            "https://www.sec.gov/Archives/edgar/data/89089/{}/synthetic.htm",
            self.accession.replace('-', "")
        );
        let mut page = format!("<html><body><table><caption>{}</caption>", self.accession);
        let mut cells = Vec::new();
        for (name, unit, year, base, shown) in figures {
            page.push_str("<tr>");
            let label = page.len();
            page.push_str(&format!("<th>Synthetic {name}</th>"));
            let start = page.len();
            page.push_str(&format!("<td>{shown}</td>"));
            let end = page.len();
            let pin = |from: usize, to: usize| Digest32::blake3(&page.as_bytes()[from..to]);
            cells.push(format!(
                "{{\"id\":\"{name}\",\"start\":{start},\"end\":{end},\"cell_blake3\":\"{}\",\
                 \"context_start\":{label},\"context_end\":{start},\"context_blake3\":\"{}\",\
                 \"unit\":\"{unit}\",\"support\":\"consolidated\",\"period_start\":\"{year}-01-01\",\
                 \"period_end\":\"{year}-12-31\",\"comparable_base_year\":{}}}",
                pin(start, end),
                pin(label, start),
                base.map_or("null".to_owned(), |year| year.to_string()),
            ));
            page.push_str("</tr>");
        }
        page.push_str("</table></body></html>");
        let mut manifest = SourceManifest::from_json_line(MANIFEST).unwrap();
        manifest.data_vintage = format!("synthetic-{}", self.accession);
        manifest.cas_blake3 = Digest32::blake3(page.as_bytes());
        manifest.content_sha256 = Sha256::digest(page.as_bytes());
        manifest.terms_sha256 = Sha256::digest(self.terms.as_bytes());
        manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(self.terms.as_bytes()));
        manifest.capture_status = CaptureStatus::Fixture {
            fixture_id: format!("synthetic-{}", self.accession),
            byte_len: page.len() as u64,
        };
        let residuals = self.conflict.map_or(String::new(), |(total, term)| {
            format!(
                "{{\"id\":\"conflict\",\"total\":\"{total}\",\"terms\":[{{\"cell\":\"{term}\",\"sign\":1}}]}}"
            )
        });
        let recipe = format!(
            "{{\"schema\":\"fdcare.edgar-reproduction/1\",\"manifest_digest\":\"{}\",\
             \"document_blake3\":\"{}\",\"document_sha256\":\"{}\",\"issuer_cik\":89089,\
             \"accession\":\"{}\",\"filed\":\"{}\",\"form\":\"10-K\",\"document_url\":\"{url}\",\
             \"cells\":[{}],\"identities\":[{{\"id\":\"revenue\",\"total\":\"total\",\
             \"rounding\":\"exact\",\"terms\":[{{\"cell\":\"funeral\",\"sign\":1}},\
             {{\"cell\":\"cemetery\",\"sign\":1}}]}}],\"residuals\":[{residuals}]}}",
            manifest.canonical_digest(),
            manifest.cas_blake3,
            manifest.content_sha256.to_hex(),
            self.accession,
            self.filed,
            cells.join(","),
        );
        retain_reproduction(
            root,
            ReproductionInputs {
                manifest: manifest.to_canonical_json().as_bytes(),
                filing: page.as_bytes(),
                terms: self.terms.as_bytes(),
                recipe: recipe.as_bytes(),
                expected_recipe_digest: Digest32::blake3(recipe.as_bytes()),
                as_of: parse_civil_date_iso("2026-11-30", None).unwrap(),
            },
        )
        .map(|receipt| receipt.bundle_digest)
        .map_err(|refusal| refusal.code_num)
    }
}

const TEN_K_2025: Filing = Filing::new("0000089089-26-000001", "2026-02-12");
const TEN_K_2024: Filing = Filing::new("0000089089-25-000001", "2025-02-13");

/// A series of a recipe: its name, its measure and its cells.
type Row = (&'static str, &'static str, Vec<(Digest32, &'static str)>);

fn recipe(series: &[Row]) -> String {
    let rows: Vec<String> = series
        .iter()
        .map(|(id, measure, cells)| {
            let cells: Vec<String> = cells
                .iter()
                .map(|(bundle, cell)| format!("{{\"bundle\":\"{bundle}\",\"cell\":\"{cell}\"}}"))
                .collect();
            format!(
                "{{\"id\":\"{id}\",\"measure\":\"{measure}\",\"cells\":[{}]}}",
                cells.join(",")
            )
        })
        .collect();
    format!(
        "{{\"schema\":\"fdcare.issuer-mirror-recipe/1\",\"series\":[{}]}}",
        rows.join(",")
    )
}

/// Every cell of both filings, each in its series.
fn whole(new: Digest32, old: Digest32) -> Vec<Row> {
    vec![
        ("total-k", "revenue", vec![(new, "total")]),
        ("funeral-k", "funeral-revenue", vec![(new, "funeral")]),
        ("cemetery-k", "cemetery-revenue", vec![(new, "cemetery")]),
        ("total-m", "revenue", vec![(old, "total")]),
        ("funeral-m", "funeral-revenue", vec![(old, "funeral")]),
        ("cemetery-m", "cemetery-revenue", vec![(old, "cemetery")]),
        (
            "services-2025",
            "comparable-services",
            vec![(new, "services"), (new, "services-prior")],
        ),
        (
            "services-2024",
            "comparable-services",
            vec![(old, "services")],
        ),
    ]
}

fn command(root: &Path, recipe: &str, pin: Digest32) -> Output {
    let path = scratch().join("recipe.json");
    fs::write(&path, recipe).unwrap();
    Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .arg("edgar-mirror")
        .arg("--root")
        .arg(root)
        .arg("--recipe")
        .arg(&path)
        .arg("--recipe-digest")
        .arg(pin.to_hex())
        .output()
        .unwrap()
}

/// The command refuses with this code and exit, and writes no part of a mirror.
#[track_caller]
fn refuses(root: &Path, recipe: &str, code: &str, exit: i32) {
    let out = command(root, recipe, Digest32::blake3(recipe.as_bytes()));
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(said.contains(code), "{said}");
    assert_eq!(out.status.code(), Some(exit), "{said}");
    assert!(out.stdout.is_empty());
}

#[test]
fn two_filings_become_one_mirror_that_core_reads_back() {
    let root = scratch();
    let new = TEN_K_2025.retain(&root, &FY2025).unwrap();
    let old = TEN_K_2024.retain(&root, &FY2024).unwrap();
    let recipe = recipe(&whole(new, old));
    let pin = Digest32::blake3(recipe.as_bytes());
    let before = tree(&root);
    let out = command(&root, &recipe, pin);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(tree(&root), before);
    assert_eq!(command(&root, &recipe, pin).stdout, out.stdout);

    let mirror = IssuerMirror::open(&out.stdout, Digest32::blake3(&out.stdout)).unwrap();
    assert_eq!(mirror.parts().recipe, pin);
    assert_eq!(mirror.parts().cells.len(), FY2025.len() + FY2024.len());
    // Both filings are this test's own, and the mirror says so.
    assert!(mirror.holds_fixtures());
    let kinds: Vec<Capture> = mirror.parts().filings.iter().map(|f| f.capture).collect();
    assert_eq!(kinds, [Capture::Fixture; 2]);
    assert_eq!(
        mirror.contract().producer,
        fdcare_ingest::producer::closure_digest()
    );
    let values = |measure: &str, unit, base| -> Vec<String> {
        mirror
            .history(89_089, measure, "consolidated", unit, base)
            .unwrap()
            .iter()
            .map(|cell| cell.value.to_string())
            .collect()
    };
    assert_eq!(values("revenue", Unit::UsdThousands, None), ["4309234"]);
    assert_eq!(values("revenue", Unit::UsdMillions, None), ["4186.4"]);
    assert_eq!(
        values("comparable-services", Unit::Count, Some(2025)),
        ["350607", "347696"]
    );
    assert_eq!(
        values("comparable-services", Unit::Count, Some(2024)),
        ["347894"]
    );
    // The digests lead back to the filing, not only to the mirror.
    let cell = &mirror.parts().cells[0];
    let filing = &mirror.parts().filings[0];
    let hex = filing.document.to_hex();
    let page = fs::read(root.join("cas/blake3").join(&hex[..2]).join(&hex)).unwrap();
    let shown = &page[cell.start as usize..cell.end as usize];
    assert_eq!(Digest32::blake3(shown), cell.cell_digest);
}

#[test]
fn comparable_figures_on_two_bases_cannot_share_a_series() {
    let root = scratch();
    let new = TEN_K_2025.retain(&root, &FY2025).unwrap();
    let old = TEN_K_2024.retain(&root, &FY2024).unwrap();
    // SCI's older figure for 2024 set beside the one it restated on the 2025 base.
    let mut series = whole(new, old);
    series.pop();
    series[6].2.push((old, "services"));
    let spliced = recipe(&series);
    refuses(&root, &spliced, "FDCARE-REF-261", 3);
}

#[test]
fn a_recipe_places_every_cell_once_and_only_cells_that_exist() {
    let root = scratch();
    let new = TEN_K_2025.retain(&root, &FY2025).unwrap();
    let old = TEN_K_2024.retain(&root, &FY2024).unwrap();
    type Edit = fn(&mut Vec<Row>, Digest32, Digest32);
    let edits: [(&str, Edit); 7] = [
        ("a cell left out", |series, _, _| {
            series[6].2.pop();
        }),
        ("a cell the filing does not have", |series, new, _| {
            series[6].2.push((new, "absent"));
        }),
        ("a cell in two series", |series, new, _| {
            series[0].2.push((new, "services"));
        }),
        ("a cell twice in one series", |series, new, _| {
            series[6].2.push((new, "services"));
        }),
        ("a series defined twice", |series, _, _| {
            series[3].0 = "total-k";
        }),
        ("thousands and millions in one series", |series, _, old| {
            series.remove(3);
            series[0].2.push((old, "total"));
        }),
        ("no series", |series, _, _| series.clear()),
    ];
    for (what, edit) in edits {
        let mut series = whole(new, old);
        edit(&mut series, new, old);
        println!("{what}");
        refuses(&root, &recipe(&series), "FDCARE-REF-251", 8);
    }
    let good = recipe(&whole(new, old));
    let noted = good.replacen("\"measure\"", "\"note\":\"x\",\"measure\"", 1);
    refuses(&root, &noted, "FDCARE-REF-251", 8);
    // A bundle that was never retained, and a recipe that is not the pinned one.
    refuses(
        &root,
        &good.replace(&old.to_hex(), &Digest32::blake3(b"absent").to_hex()),
        "FDCARE-REF-250",
        3,
    );
    let out = command(&root, &good, Digest32::blake3(b"another recipe"));
    assert_eq!(out.status.code(), Some(8));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("FDCARE-REF-235"));
}

#[test]
fn a_conflict_reaches_the_mirror_and_its_exit_code() {
    let root = scratch();
    let filing = Filing {
        conflict: Some(("total", "funeral")),
        ..TEN_K_2025
    };
    let bundle = filing.retain(&root, &FY2025[..3]).unwrap();
    let recipe = recipe(&[
        ("total", "revenue", vec![(bundle, "total")]),
        ("funeral", "funeral-revenue", vec![(bundle, "funeral")]),
        ("cemetery", "cemetery-revenue", vec![(bundle, "cemetery")]),
    ]);
    let out = command(&root, &recipe, Digest32::blake3(recipe.as_bytes()));
    assert_eq!(out.status.code(), Some(4));
    let mirror = IssuerMirror::open(&out.stdout, Digest32::blake3(&out.stdout)).unwrap();
    assert!(mirror.degraded());
    let left: Vec<(&str, String)> = mirror
        .parts()
        .identities
        .iter()
        .map(|identity| (identity.id.as_str(), identity.residual.to_string()))
        .collect();
    assert_eq!(
        left,
        [
            ("conflict", "1903704".to_owned()),
            ("revenue", "0".to_owned())
        ]
    );
}

#[test]
fn filings_retained_under_different_terms_are_not_joined() {
    let root = scratch();
    let new = TEN_K_2025.retain(&root, &FY2025).unwrap();
    let old = Filing {
        terms: "Other synthetic terms.",
        ..TEN_K_2024
    }
    .retain(&root, &FY2024)
    .unwrap();
    refuses(&root, &recipe(&whole(new, old)), "FDCARE-REF-260", 7);
}

#[test]
fn a_count_is_a_whole_number_of_things() {
    let root = scratch();
    for shown in ["$347,696", "347,696.5", "(347,696)", "-347,696"] {
        let mut figures = FY2025;
        figures[3].4 = shown;
        assert_eq!(TEN_K_2025.retain(&root, &figures), Err(251), "{shown}");
    }
    assert!(TEN_K_2025.retain(&root, &FY2025).is_ok());
}
