//! Synthetic HTML exercises the real offline reproduction path. No fixture is
//! asserted to be an actual SEC filing, witness, or public reproduction gate.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json, push_json_str};
use fdcare_core::rights::TermsStatus;
use fdcare_core::time::CivilDate;
use fdcare_ingest::edgar::reproduce::{
    MAX_FILING_BYTES, MAX_RECIPE_BYTES, ReproductionReport, reproduce_filing,
};
use fdcare_ingest::snapshot::{CaptureStatus, SnapshotRefusal, SourceManifest};

const ORIGINAL_MANIFEST: &str = include_str!(
    "../../../data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"
);
const URL: &str = "https://www.sec.gov/Archives/edgar/data/89089/000008908926000001/synthetic.htm";

fn as_of() -> CivilDate { CivilDate::new(2026, 11, 30).unwrap() }
fn s(value: &str) -> JsonValue { JsonValue::Str(value.into()) }
fn object(pairs: &[(&str, JsonValue)]) -> JsonValue {
    JsonValue::Object(pairs.iter().map(|(key, value)| (key.to_string(), value.clone())).collect())
}
fn encode(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        JsonValue::Int(value) => out.push_str(&value.to_string()),
        JsonValue::Str(value) => push_json_str(out, value),
        JsonValue::Array(values) => {
            out.push('[');
            for (i, value) in values.iter().enumerate() { if i > 0 { out.push(','); } encode(value, out); }
            out.push(']');
        }
        JsonValue::Object(values) => {
            out.push('{');
            for (i, (key, value)) in values.iter().enumerate() {
                if i > 0 { out.push(','); } push_json_str(out, key); out.push(':'); encode(value, out);
            }
            out.push('}');
        }
    }
}
fn fields(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    match value { JsonValue::Object(fields) => fields, _ => panic!("test object") }
}
fn list(value: &mut JsonValue) -> &mut Vec<JsonValue> {
    match value { JsonValue::Array(values) => values, _ => panic!("test array") }
}
fn term(id: &str, sign: i64) -> JsonValue { object(&[("cell", s(id)), ("sign", JsonValue::Int(sign))]) }

struct Fixture {
    filing: String,
    terms: Vec<u8>,
    manifest: SourceManifest,
    recipe: JsonValue,
}

impl Fixture {
    fn new(values: &[(&str, &str)]) -> Self {
        let mut filing = String::from("<!DOCTYPE html><html><body><table>");
        let mut cells = Vec::new();
        for (id, value) in values {
            filing.push_str("<tr>");
            let context_start = filing.len();
            filing.push_str(&format!("<th>Synthetic {id}</th>"));
            let context_end = filing.len();
            let start = filing.len();
            filing.push_str(&format!("<td style=\"text-align:right\"><span>{value}</span></td>"));
            let end = filing.len();
            filing.push_str("</tr>");
            cells.push(object(&[
                ("id", s(id)), ("start", JsonValue::Int(start as i64)), ("end", JsonValue::Int(end as i64)),
                ("cell_blake3", s(&Digest32::blake3(&filing.as_bytes()[start..end]).to_hex())),
                ("context_start", JsonValue::Int(context_start as i64)),
                ("context_end", JsonValue::Int(context_end as i64)),
                ("context_blake3", s(&Digest32::blake3(&filing.as_bytes()[context_start..context_end]).to_hex())),
                ("unit", s("USD_thousands")), ("support", s("consolidated-revenue")),
                ("period_start", s("2025-01-01")), ("period_end", s("2025-12-31")),
                ("comparable_base_year", JsonValue::Null),
            ]));
        }
        filing.push_str("</table></body></html>");
        let terms = b"Synthetic unrestricted public-data terms for a parser fixture.".to_vec();
        let mut manifest = SourceManifest::from_json_line(ORIGINAL_MANIFEST).unwrap();
        manifest.data_vintage = "synthetic-reproduction-test".into();
        manifest.cas_blake3 = Digest32::blake3(filing.as_bytes());
        manifest.content_sha256 = Sha256::digest(filing.as_bytes());
        manifest.terms_sha256 = Sha256::digest(&terms);
        manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(&terms));
        manifest.capture_status = CaptureStatus::Captured { url: URL.into(), http_status: 200, byte_len: filing.len() as u64 };
        let recipe = object(&[
            ("schema", s("fdcare.edgar-reproduction/1")),
            ("manifest_digest", s(&manifest.canonical_digest().to_hex())),
            ("document_blake3", s(&manifest.cas_blake3.to_hex())),
            ("document_sha256", s(&manifest.content_sha256.to_hex())),
            ("issuer_cik", JsonValue::Int(89_089)), ("accession", s("0000089089-26-000001")),
            ("filed", s("2026-02-12")), ("form", s("10-K")), ("document_url", s(URL)),
            ("cells", JsonValue::Array(cells)),
            ("identities", JsonValue::Array(vec![object(&[
                ("id", s("revenue-check")), ("total", s("total")),
                ("terms", JsonValue::Array(vec![term("funeral", 1), term("cemetery", 1)])),
                ("rounding", s("exact")),
            ])])),
            ("residuals", JsonValue::Array(vec![])),
        ]);
        Self { filing, terms, manifest, recipe }
    }
    fn ordinary() -> Self {
        Self::new(&[("funeral", "2,405,530"), ("cemetery", "1,903,704"), ("total", "4,309,234")])
    }
    fn recipe_bytes(&self) -> Vec<u8> {
        let mut json = String::new(); encode(&self.recipe, &mut json); json.into_bytes()
    }
    fn cell_mut(&mut self, id: &str) -> &mut BTreeMap<String, JsonValue> {
        let rows = list(fields(&mut self.recipe).get_mut("cells").unwrap());
        let index = rows.iter().position(|row| row.as_object().unwrap()["id"].as_str() == Some(id)).unwrap();
        fields(&mut rows[index])
    }
    fn check_mut(&mut self) -> &mut BTreeMap<String, JsonValue> {
        fields(&mut list(fields(&mut self.recipe).get_mut("identities").unwrap())[0])
    }
    fn read(&self) -> Result<ReproductionReport, SnapshotRefusal> {
        let recipe = self.recipe_bytes();
        reproduce_filing(self.manifest.to_canonical_json().as_bytes(), self.filing.as_bytes(),
            &self.terms, &recipe, Digest32::blake3(&recipe), as_of())
    }
    fn repin_manifest(&mut self) {
        fields(&mut self.recipe).insert("manifest_digest".into(), s(&self.manifest.canonical_digest().to_hex()));
    }
    fn repin_document(&mut self) {
        self.manifest.cas_blake3 = Digest32::blake3(self.filing.as_bytes());
        self.manifest.content_sha256 = Sha256::digest(self.filing.as_bytes());
        if let CaptureStatus::Captured { byte_len, .. } = &mut self.manifest.capture_status { *byte_len = self.filing.len() as u64; }
        let root = fields(&mut self.recipe);
        root.insert("document_blake3".into(), s(&self.manifest.cas_blake3.to_hex()));
        root.insert("document_sha256".into(), s(&self.manifest.content_sha256.to_hex()));
        self.repin_manifest();
    }
}

#[test]
fn authenticated_original_cells_foot_exactly_with_complete_provenance() {
    let f = Fixture::ordinary();
    let report = f.read().unwrap();
    assert_eq!(report.cells().len(), 3);
    assert_eq!(report.cells()[0].id(), "cemetery");
    assert_eq!(report.cells()[0].value().coefficient(), 1_903_704);
    assert_eq!(report.cells()[0].value().decimal_places(), 0);
    assert_eq!(report.cells()[0].unit(), "USD_thousands");
    assert_eq!(report.cells()[0].context_text(), "Synthetic cemetery");
    assert_eq!(report.identities()[0].total().decimal_string(), "4309234");
    assert_eq!(report.identities()[0].residual().coefficient(), 0);
    assert!(!report.identities()[0].conflicted());
    assert!(report.residuals().is_empty());
    assert_eq!(report.exit_code(), 0);
    let jsonl = report.to_jsonl();
    assert_eq!(jsonl, f.read().unwrap().to_jsonl());
    assert_eq!(jsonl.lines().count(), 5);
    for line in jsonl.lines() { parse_json(line).unwrap(); }
    let header = parse_json(jsonl.lines().next().unwrap()).unwrap();
    let header = header.as_object().unwrap();
    assert_eq!(header["terms_bytes_verified"], JsonValue::Bool(true));
    for field in ["independent_witness", "first_publication_verified", "rendered_page_verified", "public_gate_passed"] {
        assert_eq!(header[field], JsonValue::Bool(false));
    }
    assert_eq!(header["freshness_state"].as_str(), Some("Unknown"));
}

#[test]
fn signed_decimals_parentheses_entities_and_precision_are_exact() {
    let f = Fixture::new(&[("funeral", "(1,234.500)"), ("cemetery", "$&nbsp;2,000.500"), ("total", "+766.000")]);
    let report = f.read().unwrap();
    let funeral = report.cells().iter().find(|cell| cell.id() == "funeral").unwrap();
    assert_eq!(funeral.value().decimal_string(), "-1234.500");
    assert_eq!(funeral.value().coefficient(), -1_234_500);
    assert_eq!(report.identities()[0].sum().decimal_string(), "766.000");
    assert_eq!(report.identities()[0].residual().decimal_string(), "0.000");
}

#[test]
fn one_last_digit_is_an_explicit_signed_residual_never_a_plug() {
    for (total, residual) in [("3.00", "-0.010"), ("3.02", "0.010")] {
        let mut f = Fixture::new(&[("funeral", "1.005"), ("cemetery", "2.005"), ("total", total)]);
        assert_eq!(f.read().unwrap_err().code_num, 144);
        f.check_mut().insert("rounding".into(), s("last_digit"));
        let report = f.read().unwrap();
        assert_eq!(report.identities()[0].residual().decimal_string(), residual);
        assert!(report.to_jsonl().contains("\"status\":\"RoundingResidual\""));
    }
    let mut f = Fixture::new(&[("funeral", "1.005"), ("cemetery", "2.005"), ("total", "2.99")]);
    f.check_mut().insert("rounding".into(), s("last_digit"));
    assert_eq!(f.read().unwrap_err().code_num, 144);
}

#[test]
fn conflicts_retain_their_distinct_supports_and_cannot_become_identity_terms() {
    let mut f = Fixture::new(&[("funeral", "2"), ("cemetery", "3"), ("total", "5"),
        ("preneed-book", "100000"), ("preneed-note", "114559"),
        ("care-book", "100000"), ("care-note", "117106")]);
    for id in ["preneed-book", "preneed-note"] { f.cell_mut(id).insert("support".into(), s("preneed-basis")); }
    for id in ["care-book", "care-note"] { f.cell_mut(id).insert("support".into(), s("care-basis")); }
    fields(&mut f.recipe).insert("residuals".into(), JsonValue::Array(vec![
        object(&[("id", s("preneed-gap")), ("total", s("preneed-note")), ("terms", JsonValue::Array(vec![term("preneed-book", 1)]))]),
        object(&[("id", s("care-gap")), ("total", s("care-note")), ("terms", JsonValue::Array(vec![term("care-book", 1)]))]),
    ]));
    let report = f.read().unwrap();
    assert_eq!(report.residuals()[0].residual().coefficient(), 17_106);
    assert_eq!(report.residuals()[1].residual().coefficient(), 14_559);
    assert!(report.residuals().iter().all(|residual| residual.conflicted()));
    assert_eq!(report.exit_code(), 4);
    assert_eq!(report.identities()[0].residual().coefficient(), 0);
    f.check_mut().insert("terms".into(), JsonValue::Array(vec![term("funeral", 1), term("preneed-gap", 1)]));
    assert_eq!(f.read().unwrap_err().code_num, 251);
}

#[test]
fn comparable_bases_never_splice_even_when_values_foot() {
    let mut f = Fixture::ordinary();
    for id in ["funeral", "cemetery", "total"] {
        f.cell_mut(id).insert("comparable_base_year".into(), JsonValue::Int(2025));
    }
    assert_eq!(f.read().unwrap().cells()[0].comparable_base_year(), Some(2025));
    for invalid_base in [JsonValue::Int(2024), JsonValue::Null] {
        f.cell_mut("funeral").insert("comparable_base_year".into(), invalid_base);
        assert_eq!(f.read().unwrap_err().code_num, 261);
    }
}

#[test]
fn units_supports_periods_and_issuer_cannot_be_merged_by_value() {
    for (field, value) in [("unit", "USD_millions"), ("support", "another-support"),
        ("period_start", "2025-04-01"), ("period_end", "2025-09-30")]
    {
        let mut f = Fixture::ordinary();
        f.cell_mut("funeral").insert(field.into(), s(value));
        assert_eq!(f.read().unwrap_err().code_num, 251, "{field}");
    }
    let mut f = Fixture::ordinary();
    fields(&mut f.recipe).insert("issuer_cik".into(), JsonValue::Int(1_016_281));
    assert_eq!(f.read().unwrap_err().code_num, 251);
    f.manifest.source_id = "7.03".into(); f.repin_manifest();
    assert_eq!(f.read().unwrap_err().code_num, 251, "issuer URL still names SCI");
}

#[test]
fn all_independent_pins_are_checked_and_cannot_be_self_replaced() {
    let f = Fixture::ordinary();
    let recipe = f.recipe_bytes();
    assert_eq!(reproduce_filing(f.manifest.to_canonical_json().as_bytes(), f.filing.as_bytes(), &f.terms,
        &recipe, Digest32::blake3(b"different independent pin"), as_of()).unwrap_err().code_num, 235);
    for pin in ["manifest_digest", "document_blake3", "document_sha256"] {
        let mut f = Fixture::ordinary();
        fields(&mut f.recipe).insert(pin.into(), s(&Digest32::blake3(b"wrong").to_hex()));
        assert_eq!(f.read().unwrap_err().code_num, 235, "{pin}");
    }
    for pin in ["cell_blake3", "context_blake3"] {
        let mut f = Fixture::ordinary();
        f.cell_mut("funeral").insert(pin.into(), s(&Digest32::blake3(b"wrong").to_hex()));
        assert_eq!(f.read().unwrap_err().code_num, 235, "{pin}");
    }
    let mut f = Fixture::ordinary(); f.terms.push(b' ');
    assert_eq!(f.read().unwrap_err().code_num, 260);
}

#[test]
fn future_filings_periods_and_capture_cutoffs_refuse() {
    let mut f = Fixture::ordinary();
    fields(&mut f.recipe).insert("filed".into(), s("2026-12-01"));
    assert_eq!(f.read().unwrap_err().code_num, 251);
    let mut f = Fixture::ordinary();
    f.cell_mut("funeral").insert("period_end".into(), s("2026-03-01"));
    assert_eq!(f.read().unwrap_err().code_num, 251);
    let f = Fixture::ordinary(); let recipe = f.recipe_bytes();
    assert_eq!(reproduce_filing(f.manifest.to_canonical_json().as_bytes(), f.filing.as_bytes(), &f.terms,
        &recipe, Digest32::blake3(&recipe), CivilDate::new(2026, 11, 29).unwrap()).unwrap_err().code_num, 251);
}

#[test]
fn malformed_grouping_unknown_numbers_and_overflow_refuse_without_imputation() {
    for bad in ["1,23", "12 34", "1.2.3", "1.", ".5", "--1", "(-1)", "—", "N/A", "1e3",
        "1&unknown;", "1&#x200B;", "170141183460469231731687303715884105728",
        "1.0000000000000000000"]
    {
        let f = Fixture::new(&[("funeral", bad), ("cemetery", "0"), ("total", "0")]);
        assert_eq!(f.read().unwrap_err().code_num, 251, "{bad}");
    }
    let f = Fixture::new(&[("funeral", "170141183460469231731687303715884105727"),
        ("cemetery", "1"), ("total", "0")]);
    assert_eq!(f.read().unwrap_err().code_num, 251, "sum overflow");
    let f = Fixture::new(&[("funeral", "-170141183460469231731687303715884105728"),
        ("cemetery", "0"), ("total", "-170141183460469231731687303715884105728")]);
    assert_eq!(f.read().unwrap().identities()[0].total().coefficient(), i128::MIN);
}

#[test]
fn selected_ranges_are_actual_complete_cells_outside_comments_and_raw_text() {
    for (prefix, suffix) in [("<!--", "-->"), ("<script>", "</script>"), ("<style>", "</style>"),
        ("<textarea>", "</textarea>"), ("<!DOCTYPE html SYSTEM '>", "'>"),
        ("<!DOCTYPE html PUBLIC \"synthetic\" '>", "'>"), ("<plaintext>", ""),
        ("<script><!--<script></script>", "</script>"), ("<noscript>", "</noscript>"),
        ("<select>", "</select>"), ("<svg>", "</svg>"), ("<template>", "</template>"),
        ("<frameset>", "</frameset>")]
    {
        let mut f = Fixture::ordinary();
        f.filing = format!("{prefix}{}{suffix}", f.filing);
        for cell in list(fields(&mut f.recipe).get_mut("cells").unwrap()) {
            let fields = fields(cell);
            for name in ["start", "end", "context_start", "context_end"] {
                let offset = fields[name].as_i64().unwrap();
                fields.insert(name.into(), JsonValue::Int(offset + prefix.len() as i64));
            }
        }
        f.repin_document();
        assert_eq!(f.read().unwrap_err().code_num, 251, "{prefix}");
    }
    let mut f = Fixture::ordinary();
    let cell = f.cell_mut("funeral");
    cell.insert("start".into(), JsonValue::Int(cell["start"].as_i64().unwrap() + 1));
    assert_eq!(f.read().unwrap_err().code_num, 251);
}

#[test]
fn inline_hidden_content_ambiguous_attributes_and_markup_are_rejected() {
    for bad in ["<span hidden>1</span>", "<span style=\"display:none\">1</span>",
        "<span class=\"hidden\">1</span>", "<span id=\"a\">1</span>",
        "<span style=\"font-size:0px\">1</span>", "<span style=\"font-size:0.0001px\">1</span>",
        "<span style=\"font-size:0.999999999999999999pt\">1</span>", "<a href=\"elsewhere\">1</a>",
        "1<script>2</script>", "<span>1</b>", "<span align=right>1</span>",
        "<span align=\"right\"align=\"left\">1</span>"]
    {
        let f = Fixture::new(&[("funeral", bad), ("cemetery", "0"), ("total", "1")]);
        assert_eq!(f.read().unwrap_err().code_num, 251, "{bad}");
    }
}

#[test]
fn every_cell_validates_even_if_not_used_by_a_requested_identity() {
    let f = Fixture::new(&[("funeral", "2"), ("cemetery", "3"), ("total", "5"), ("unused", "N/A")]);
    assert_eq!(f.read().unwrap_err().code_num, 251);
    let mut f = Fixture::ordinary();
    f.cell_mut("funeral").insert("unrecognized".into(), s("field"));
    assert_eq!(f.read().unwrap_err().code_num, 251);
    let mut f = Fixture::ordinary();
    f.check_mut().insert("terms".into(), JsonValue::Array(vec![term("funeral", 1), term("funeral", 1)]));
    assert_eq!(f.read().unwrap_err().code_num, 251);
}

#[test]
fn ordinary_quoted_doctype_and_positive_font_sizes_preserve_cell_selection() {
    let mut f = Fixture::new(&[("funeral", "<b style=\"font-size:1.000pt\">2</b>"),
        ("cemetery", "<i style=\"font-size:200px\">3</i>"), ("total", "5")]);
    let prefix = "<!DOCTYPE html SYSTEM 'synthetic>identifier'>";
    f.filing = format!("{prefix}{}", f.filing);
    for cell in list(fields(&mut f.recipe).get_mut("cells").unwrap()) {
        let fields = fields(cell);
        for name in ["start", "end", "context_start", "context_end"] {
            let offset = fields[name].as_i64().unwrap();
            fields.insert(name.into(), JsonValue::Int(offset + prefix.len() as i64));
        }
    }
    f.repin_document();
    assert_eq!(f.read().unwrap().identities()[0].residual().coefficient(), 0);
}

#[test]
fn input_bounds_refuse_before_unbounded_parsing() {
    let f = Fixture::ordinary(); let recipe = f.recipe_bytes();
    let large = vec![b' '; MAX_FILING_BYTES + 1];
    assert_eq!(reproduce_filing(f.manifest.to_canonical_json().as_bytes(), &large, &f.terms, &recipe,
        Digest32::blake3(&recipe), as_of()).unwrap_err().code_num, 251);
    let large = vec![b' '; MAX_RECIPE_BYTES + 1];
    assert_eq!(reproduce_filing(f.manifest.to_canonical_json().as_bytes(), f.filing.as_bytes(), &f.terms, &large,
        Digest32::blake3(&large), as_of()).unwrap_err().code_num, 251);
}

struct ProcessFixture {
    root: PathBuf,
    recipe_digest: String,
}
impl ProcessFixture {
    fn new(f: &Fixture) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test-logs").join(format!(
            "edgar-reproduce-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(&root).unwrap();
        let recipe = f.recipe_bytes();
        fs::write(root.join("manifest.json"), f.manifest.to_canonical_json()).unwrap();
        fs::write(root.join("filing.htm"), &f.filing).unwrap();
        fs::write(root.join("terms.txt"), &f.terms).unwrap();
        fs::write(root.join("recipe.json"), &recipe).unwrap();
        Self { root, recipe_digest: Digest32::blake3(&recipe).to_hex() }
    }
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
        command.arg("edgar-reproduce").arg("--manifest").arg(self.root.join("manifest.json"))
            .arg("--data").arg(self.root.join("filing.htm"))
            .arg("--terms").arg(self.root.join("terms.txt"))
            .arg("--recipe").arg(self.root.join("recipe.json"))
            .arg("--recipe-digest").arg(&self.recipe_digest).args(["--as-of", "2026-11-30"]);
        command
    }
    fn run(&self) -> Output { self.command().output().unwrap() }
}

#[test]
fn offline_cli_emits_only_verified_complete_reproduction() {
    let f = Fixture::ordinary();
    let process = ProcessFixture::new(&f);
    let output = process.run();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(String::from_utf8(output.stdout).unwrap(), f.read().unwrap().to_jsonl());
    fs::write(process.root.join("filing.htm"), format!("{} ", f.filing)).unwrap();
    let output = process.run();
    assert_ne!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("235"));
    fs::write(process.root.join("filing.htm"), &f.filing).unwrap();
    fs::write(process.root.join("recipe.json"), b"{}").unwrap();
    let output = process.run();
    assert_ne!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("235"));
}

#[test]
fn offline_cli_requires_exact_flags_and_an_independent_recipe_pin() {
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest")).arg("edgar-reproduce").output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let process = ProcessFixture::new(&Fixture::ordinary());
    let output = process.command().args(["--as-of", "2026-11-30"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("\"record\":\"cell\""));
}

const REAL_FONT: &str = "color:#000000;font-family:'Times New Roman',sans-serif;font-size:10pt;font-weight:400;line-height:100%";

/// `f` with text around its page, every offset moved along and every pin renewed.
fn surrounded(mut f: Fixture, prefix: &str, suffix: &str) -> Fixture {
    f.filing = format!("{prefix}{}{suffix}", f.filing);
    for cell in list(fields(&mut f.recipe).get_mut("cells").unwrap()) {
        let fields = fields(cell);
        for name in ["start", "end", "context_start", "context_end"] {
            let offset = fields[name].as_i64().unwrap();
            fields.insert(name.into(), JsonValue::Int(offset + prefix.len() as i64));
        }
    }
    f.repin_document();
    f
}

/// Seven filings from 2023 to 2026 were measured, 2,133 figures in all. Every figure had styles like these.
#[test]
fn figures_in_the_markup_of_real_filings_are_read() {
    let plain = format!("<font style=\"{REAL_FONT}\">2,405,530&#160;</font>");
    let block = format!("<div style=\"margin-bottom:0.08pt;text-align:right\"><font style=\"{REAL_FONT}\">1,903,704</font></div>");
    let tagged = format!("<span style=\"{REAL_FONT};text-decoration:underline\">$<ix:nonFraction unitRef=\"usd\" contextRef=\"c-1\" decimals=\"-3\" name=\"us-gaap:Revenues\" format=\"ixt:num-dot-decimal\" scale=\"3\" id=\"f-1\">4,309,234</ix:nonFraction></span>");
    let f = Fixture::new(&[("funeral", plain.as_str()), ("cemetery", block.as_str()), ("total", tagged.as_str())]);
    let report = f.read().unwrap();
    assert_eq!(report.identities()[0].total().coefficient(), 4_309_234);
    assert_eq!(report.identities()[0].residual().coefficient(), 0);
    // White on dark blue is legible, and an inline-XBRL file starts with an XML declaration. The scripts
    // are the ones sec.gov adds to the pages it serves.
    let dark = "<font style=\"background-color:#003366;color:#ffffff\">3</font>";
    let f = Fixture::new(&[("funeral", "2"), ("cemetery", dark), ("total", "5")]);
    let prefix = "<?xml version='1.0' encoding='ASCII'?>\n<!--Synthetic--><script type=\"text/javascript\" src=\"/Ywbw0/TjZ\"></script><noscript><img src=\"/pixel\" style=\"visibility: hidden\"/></noscript><div style=\"display:none\"><table><tr><td>9</td></tr></table></div><style>td{color:#000}</style>";
    assert_eq!(surrounded(f, prefix, "<script>1 < 2</script>").read().unwrap().cells().len(), 3);
}

#[test]
fn a_figure_that_shows_as_something_else_is_refused() {
    let ix = |attributes: &str, text: &str| format!("<ix:nonFraction {attributes}>{text}</ix:nonFraction>");
    let tagged = [
        // In another scale, twice, or in a form this reader does not parse.
        ix("scale=\"6\"", "1"), ix("", "1"), ix("scale=\"3\" xsi:nil=\"true\"", "1"),
        ix("scale=\"3\" format=\"ixt:num-comma-decimal\"", "1"),
        ix("scale=\"3\"", "1") + &ix("scale=\"3\"", "0"),
    ];
    let shown = [
        // Not to be seen, or not where the text stands.
        "<font style=\"color:#ffffff\">1</font>",
        "<font style=\"background-color:#000000\">1</font>",
        "<font style=\"background-color:#cceeff;color:#cfeeff\">1</font>",
        "<font style=\"color:transparent\">1</font>",
        "<font style=\"line-height:0%\">1</font>",
        "<font style=\"text-indent:-9pt\">1</font>",
        "<font style=\"position:relative;top:-3pt\">1</font>",
        "<font style=\"text-decoration:line-through\">1</font>",
        "<font style=\"margin-left:-20pt\">1</font>",
        "<font style=\"border-top:900pt solid #000000\">1</font>",
        // Two lines, or a raised mark, are not one number.
        "<div>1</div><div>0</div>", "1<sup>0</sup>", "1<br>0", "<p>1</p>0",
    ];
    for bad in shown.into_iter().chain(tagged.iter().map(String::as_str)) {
        let f = Fixture::new(&[("funeral", bad), ("cemetery", "0"), ("total", "1")]);
        assert_eq!(f.read().unwrap_err().code_num, 251, "{bad}");
    }
}

/// A cremation rate is printed as `64.4%`, with the sign in the cell or in the next one, and tagged as 0.644.
#[test]
fn a_percentage_is_read_as_printed_and_never_as_money() {
    let read = |text: &str, unit: &str| {
        let mut f = Fixture::new(&[("funeral", text), ("cemetery", "0"), ("total", "0")]);
        f.cell_mut("funeral").insert("unit".into(), s(unit));
        // A recipe reproduces at least one identity; this one leaves the percentage out of it.
        f.check_mut().insert("terms".into(), JsonValue::Array(vec![term("cemetery", 1)]));
        f.read().map(|report| {
            let cell = report.cells().iter().find(|cell| cell.id() == "funeral").unwrap();
            (cell.value().coefficient(), cell.value().decimal_places(), cell.unit().to_owned())
        })
    };
    let ix = |scale: &str| format!("<ix:nonFraction scale=\"{scale}\">64.4</ix:nonFraction>%");
    let (tagged, unscaled) = (ix("-2"), ix("0"));
    for text in ["64.4", "64.4%", "64.4 %", tagged.as_str()] {
        assert_eq!(read(text, "percent").unwrap(), (644, 1, "percent".to_owned()), "{text}");
    }
    for text in ["(2.3%)", "(2.3)%", "-2.3%"] {
        assert_eq!(read(text, "percent").unwrap().0, -23, "{text}");
    }
    for (text, unit) in [
        ("$64.4%", "percent"), ("$64.4", "percent"), ("64.4%%", "percent"), ("%", "percent"),
        (unscaled.as_str(), "percent"), ("64.4%", "USD"), ("64%", "count"), ("64.4%", "USD_millions"),
        ("64.4", "percentage"), ("64.4", "%"),
    ] {
        assert_eq!(read(text, unit).unwrap_err().code_num, 251, "{text} as {unit}");
    }
}

#[test]
fn nothing_around_a_table_can_hide_it_unnoticed() {
    for (prefix, suffix) in [
        ("<div style=\"display: none\">", "</div>"), ("<section hidden>", "</section>"),
        ("<div style=\"display:none\"><div></div>", "</div>"), ("<div style=\"visibility:hidden\">", ""),
        ("<div style=\"display:/**/none\">", "</div>"), ("<style>table{display:none}</style>", ""),
        ("<style>td:before{content:'9'}</style>", ""), ("<script><!-- x --></script>", ""),
        ("<table><tr><td style=\"display:none\">", "</td></tr></table>"),
        ("<table><tr style=\"display:none\"><td>", "</td></tr></table>"),
        ("<table><tbody hidden><tr><td>", "</td></tr></tbody></table>"),
        ("<table><tr><td><script></script>", "</td></tr></table>"),
    ] {
        let f = surrounded(Fixture::ordinary(), prefix, suffix);
        assert_eq!(f.read().unwrap_err().code_num, 251, "{prefix}");
    }
    // The same page behind markup that hides nothing.
    for (prefix, suffix) in [("<div>", "</div>"), ("<table><tr><td>", "</td></tr></table>"),
        ("<div style=\"display:none\"><div></div></div>", "")]
    {
        assert_eq!(surrounded(Fixture::ordinary(), prefix, suffix).read().unwrap().cells().len(), 3, "{prefix}");
    }
}
