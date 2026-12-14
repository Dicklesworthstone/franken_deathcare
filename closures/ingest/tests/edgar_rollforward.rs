//! Synthetic original filing cells exercise the actual retained-bundle reader
//! and executable. Arithmetic examples establish no SEC corpus, capture witness,
//! binary admission or public gate result.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{
    JsonValue, decode_source_rights_json, parse_json, push_json_str,
};
use fdcare_core::rights::{ExportForm, FreshnessState, InputRole, LineageNode, OdblClass, TermsStatus};
use fdcare_core::time::CivilDate;
use fdcare_ingest::edgar::archive::{
    ReproductionInputs, RetentionReceipt, replay_reproduction, retain_reproduction,
};
use fdcare_ingest::edgar::reproduce::{ReproductionReport, reproduce_filing};
use fdcare_ingest::edgar::rollforward::{
    MAX_BUNDLES, MAX_FLOWS, MAX_RECIPE_BYTES, RollForwardReport, reproduce_rollforward,
};
use fdcare_ingest::snapshot::{CaptureStatus, SnapshotRefusal, SourceManifest};

const ORIGINAL_MANIFEST: &str = include_str!(
    "../../../data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"
);
static NEXT: AtomicU64 = AtomicU64::new(1);

fn day(raw: &str) -> CivilDate {
    CivilDate::new(raw[..4].parse().unwrap(), raw[5..7].parse().unwrap(), raw[8..].parse().unwrap()).unwrap()
}
fn as_of() -> CivilDate { day("2026-11-30") }
fn s(raw: &str) -> JsonValue { JsonValue::Str(raw.into()) }
fn object(values: &[(&str, JsonValue)]) -> JsonValue {
    JsonValue::Object(values.iter().map(|(key, value)| (key.to_string(), value.clone())).collect())
}
fn field<'a>(value: &'a JsonValue, key: &str) -> &'a JsonValue { &value.as_object().unwrap()[key] }
fn fields(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(value) = value else { panic!("test object") }; value
}
fn list(value: &mut JsonValue) -> &mut Vec<JsonValue> {
    let JsonValue::Array(value) = value else { panic!("test array") }; value
}
fn set(value: &mut JsonValue, key: &str, replacement: JsonValue) { fields(value).insert(key.into(), replacement); }
fn term(cell: &str) -> JsonValue { object(&[("cell", s(cell)), ("sign", JsonValue::Int(1))]) }

fn encode(value: &JsonValue, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        JsonValue::Int(value) => out.push_str(&value.to_string()),
        JsonValue::Str(value) => push_json_str(out, value),
        JsonValue::Array(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index != 0 { out.push(','); } encode(value, out);
            }
            out.push(']');
        }
        JsonValue::Object(values) => {
            out.push('{');
            for (index, (key, value)) in values.iter().enumerate() {
                if index != 0 { out.push(','); }
                push_json_str(out, key); out.push(':'); encode(value, out);
            }
            out.push('}');
        }
    }
}
fn bytes(value: &JsonValue) -> Vec<u8> {
    let mut out = String::new(); encode(value, &mut out); out.into_bytes()
}
fn rows(raw: &str) -> Vec<JsonValue> { raw.lines().map(|line| parse_json(line).unwrap()).collect() }

fn scratch() -> PathBuf {
    loop {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/edgar-rollforward")
            .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        if !path.exists() { fs::create_dir_all(&path).unwrap(); return path.canonicalize().unwrap(); }
    }
}
fn cas(root: &Path, digest: Digest32) -> PathBuf {
    let hex = digest.to_hex(); root.join("cas/blake3").join(&hex[..2]).join(hex)
}
fn fingerprint(root: &Path) -> BTreeMap<PathBuf, Digest32> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Digest32>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { visit(root, &path, out); }
            else { out.insert(path.strip_prefix(root).unwrap().to_owned(), Digest32::blake3(&fs::read(path).unwrap())); }
        }
    }
    let mut out = BTreeMap::new(); visit(root, root, &mut out); out
}

#[derive(Clone)]
struct Cell {
    id: String, value: String, start: Option<String>, end: String,
    unit: String, support: String, base: Option<i16>,
}
impl Cell {
    fn instant(id: &str, value: &str, at: &str) -> Self {
        Self { id: id.into(), value: value.into(), start: None, end: at.into(),
            unit: "USD_thousands".into(), support: "contract-liability".into(), base: None }
    }
    fn flow(id: &str, value: &str) -> Self {
        let mut cell = Self::instant(id, value, "2025-12-31");
        cell.start = Some("2025-01-01".into()); cell
    }
}
fn ordinary_cells(closing: &str) -> Vec<Cell> {
    vec![Cell::instant("opening", "100.00", "2024-12-31"),
        Cell::flow("increase", "25.50"), Cell::flow("decrease", "5.25"),
        Cell::instant("closing", closing, "2025-12-31")]
}

#[derive(Clone)]
struct Filing {
    manifest: SourceManifest, filing: Vec<u8>, terms: Vec<u8>, recipe: JsonValue,
}
impl Filing {
    fn new(tag: &str, mut cells: Vec<Cell>) -> Self {
        // Each document includes its own independent, same-period published
        // identity. The dated roll-forward does not reuse that check as a flow.
        for (id, value) in [("check-left", "20"), ("check-right", "30"), ("check-total", "50")] {
            let mut cell = Cell::flow(id, value); cell.support = "synthetic-source-check".into(); cells.push(cell);
        }
        let mut filing = String::from("<!DOCTYPE html><html><body><table>");
        let mut selected = Vec::new();
        for cell in cells {
            filing.push_str("<tr>");
            let context_start = filing.len();
            filing.push_str(&format!("<th>Synthetic {tag} {}</th>", cell.id));
            let context_end = filing.len();
            let start = filing.len(); filing.push_str(&format!("<td>{}</td>", cell.value)); let end = filing.len();
            filing.push_str("</tr>");
            selected.push(object(&[
                ("id", s(&cell.id)), ("start", JsonValue::Int(start as i64)), ("end", JsonValue::Int(end as i64)),
                ("cell_blake3", s(&Digest32::blake3(&filing.as_bytes()[start..end]).to_hex())),
                ("context_start", JsonValue::Int(context_start as i64)), ("context_end", JsonValue::Int(context_end as i64)),
                ("context_blake3", s(&Digest32::blake3(&filing.as_bytes()[context_start..context_end]).to_hex())),
                ("unit", s(&cell.unit)), ("support", s(&cell.support)),
                ("period_start", cell.start.as_deref().map_or(JsonValue::Null, s)),
                ("period_end", s(&cell.end)),
                ("comparable_base_year", cell.base.map_or(JsonValue::Null, |year| JsonValue::Int(i64::from(year)))),
            ]));
        }
        filing.push_str("</table></body></html>");
        let terms = b"Synthetic public filing terms for roll-forward tests; no SEC witness.".to_vec();
        let url = format!("https://www.sec.gov/Archives/edgar/data/89089/000008908926000001/synthetic-{tag}.htm");
        let mut manifest = SourceManifest::from_json_line(ORIGINAL_MANIFEST).unwrap();
        manifest.data_vintage = format!("synthetic-rollforward-{tag}");
        manifest.cas_blake3 = Digest32::blake3(filing.as_bytes());
        manifest.content_sha256 = Sha256::digest(filing.as_bytes());
        manifest.terms_sha256 = Sha256::digest(&terms);
        manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(&terms));
        manifest.capture_status = CaptureStatus::Captured { url: url.clone(), http_status: 200, byte_len: filing.len() as u64 };
        let recipe = object(&[
            ("schema", s("fdcare.edgar-reproduction/1")),
            ("manifest_digest", s(&manifest.canonical_digest().to_hex())),
            ("document_blake3", s(&manifest.cas_blake3.to_hex())),
            ("document_sha256", s(&manifest.content_sha256.to_hex())),
            ("issuer_cik", JsonValue::Int(89_089)), ("accession", s("0000089089-26-000001")),
            ("filed", s("2026-02-12")), ("form", s("10-K")), ("document_url", s(&url)),
            ("cells", JsonValue::Array(selected)),
            ("identities", JsonValue::Array(vec![object(&[
                ("id", s("published-check")), ("total", s("check-total")),
                ("terms", JsonValue::Array(vec![term("check-left"), term("check-right")])),
                ("rounding", s("exact")),
            ])])), ("residuals", JsonValue::Array(Vec::new())),
        ]);
        Self { manifest, filing: filing.into_bytes(), terms, recipe }
    }
    fn input_bytes(&self) -> (Vec<u8>, Vec<u8>) {
        let mut recipe = self.recipe.clone();
        set(&mut recipe, "manifest_digest", s(&self.manifest.canonical_digest().to_hex()));
        (self.manifest.to_canonical_json().into_bytes(), bytes(&recipe))
    }
    fn retain(&self, root: &Path, at: CivilDate) -> RetentionReceipt {
        let (manifest, recipe) = self.input_bytes();
        retain_reproduction(root, ReproductionInputs { manifest: &manifest, filing: &self.filing,
            terms: &self.terms, recipe: &recipe, expected_recipe_digest: Digest32::blake3(&recipe), as_of: at }).unwrap()
    }
    fn report(&self, at: CivilDate) -> ReproductionReport {
        let (manifest, recipe) = self.input_bytes();
        reproduce_filing(&manifest, &self.filing, &self.terms, &recipe, Digest32::blake3(&recipe), at).unwrap()
    }
    fn change_terms(&mut self) {
        self.terms = b"Different synthetic terms require explicit readmission.".to_vec();
        self.manifest.terms_sha256 = Sha256::digest(&self.terms);
        self.manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(&self.terms));
    }
    fn cell_mut(&mut self, id: &str) -> &mut JsonValue {
        list(fields(&mut self.recipe).get_mut("cells").unwrap()).iter_mut()
            .find(|cell| field(cell, "id").as_str() == Some(id)).unwrap()
    }
}

fn reference(bundle: &str, cell: &str) -> JsonValue {
    object(&[("bundle", s(bundle)), ("cell", s(cell))])
}
fn flow(id: &str, bundle: &str, cell: &str, sign: i64) -> JsonValue {
    object(&[("id", s(id)), ("bundle", s(bundle)), ("cell", s(cell)), ("sign", JsonValue::Int(sign))])
}
fn recipe(bundles: &[(&str, &RetentionReceipt)], opening: JsonValue, flows: Vec<JsonValue>, closing: JsonValue) -> JsonValue {
    object(&[
        ("schema", s("fdcare.edgar-rollforward/1")), ("issuer_cik", JsonValue::Int(89_089)),
        ("period_start", s("2025-01-01")), ("period_end", s("2025-12-31")),
        ("unit", s("USD_thousands")), ("support", s("contract-liability")),
        ("comparable_base_year", JsonValue::Null),
        ("bundles", JsonValue::Array(bundles.iter().map(|(id, receipt)| object(&[
            ("id", s(id)), ("digest", s(&receipt.bundle_digest.to_hex())),
        ])).collect())),
        ("opening", opening), ("flows", JsonValue::Array(flows)), ("closing", closing),
        ("rounding", s("exact")),
    ])
}
fn one(receipt: &RetentionReceipt) -> JsonValue {
    recipe(&[("annual", receipt)], reference("annual", "opening"),
        vec![flow("increase", "annual", "increase", 1), flow("decrease", "annual", "decrease", -1)],
        reference("annual", "closing"))
}
fn run(root: &Path, recipe: &JsonValue) -> Result<RollForwardReport, SnapshotRefusal> {
    let raw = bytes(recipe); reproduce_rollforward(root, &raw, Digest32::blake3(&raw))
}
fn cli(root: &Path, path: &Path, pin: Digest32) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
    command.arg("edgar-rollforward").arg("--root").arg(root).arg("--recipe").arg(path)
        .arg("--recipe-digest").arg(pin.to_hex()); command
}
fn assert_refused(output: &Output, exit: i32, code: &str) {
    assert_eq!(output.status.code(), Some(exit), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains(code));
}

#[test]
fn two_filings_compose_truthful_periods_preserving_clocks_rights_and_exact_source_rows() {
    let all = ordinary_cells("120.25");
    let a = Filing::new("opening", vec![all[0].clone(), all[1].clone()]);
    let mut b = Filing::new("closing", vec![all[2].clone(), all[3].clone()]);
    b.manifest.rights.export = BTreeSet::from([ExportForm::Raw]);
    let root = scratch();
    let first = a.retain(&root, as_of());
    let second = b.retain(&root, day("2026-12-01"));
    let recipe = recipe(&[("a-opening", &first), ("z-closing", &second)],
        reference("a-opening", "opening"),
        vec![flow("sales", "a-opening", "increase", 1), flow("releases", "z-closing", "decrease", -1)],
        reference("z-closing", "closing"));
    let before = fingerprint(&root);
    let report = run(&root, &recipe).unwrap();
    assert_eq!(report.exit_code(), 0);
    assert_eq!(report.opening().decimal_string(), "100.00");
    assert_eq!(report.changes().decimal_string(), "20.25");
    assert_eq!(report.computed_closing().decimal_string(), "120.25");
    assert_eq!(report.closing().decimal_string(), "120.25");
    assert_eq!(report.residual().decimal_string(), "0.00");
    assert_eq!(report.changes().coefficient(), 2025);
    assert_eq!(report.changes().decimal_places(), 2);
    let recipe_pin = Digest32::blake3(&bytes(&recipe));
    assert_eq!(report.recipe_digest(), recipe_pin);
    let lineage = LineageNode {
        inputs: vec![(recipe_pin, InputRole::Selection), (first.bundle_digest, InputRole::ValueSource),
            (second.bundle_digest, InputRole::ValueSource)],
        transform: Digest32::blake3(include_bytes!("../src/edgar/rollforward.rs")),
        odbl: OdblClass::NotDerived,
    };
    assert_eq!(report.computation_digest(), lineage.digest());
    let output = rows(&report.to_jsonl());
    let mut joined = a.manifest.rights.join(&b.manifest.rights);
    joined.lineage = lineage.digest();
    assert_eq!(decode_source_rights_json(field(&output[0], "rights"), None).unwrap(), joined);
    for flag in ["new_source_capture", "independent_witness", "public_gate_passed", "execution_authorized"] {
        assert_eq!(field(&output[0], flag), &JsonValue::Bool(false));
    }
    for (alias, filing, receipt) in [("a-opening", &a, &first), ("z-closing", &b, &second)] {
        let source_report = filing.report(receipt.as_of).to_jsonl();
        let original = rows(&source_report);
        let retained = output.iter().find(|row| field(row, "record").as_str() == Some("retained_reproduction")
            && field(row, "bundle").as_str() == Some(alias)).unwrap();
        assert_eq!(field(retained, "source"), &original[0]);
        assert_eq!(field(retained, "report_digest").as_str().unwrap(), Digest32::blake3(source_report.as_bytes()).to_hex());
        for selected in output.iter().filter(|row| field(row, "record").as_str() == Some("rollforward_cell")
            && field(row, "bundle").as_str() == Some(alias))
        {
            let selected = field(selected, "source");
            assert!(original.iter().any(|source| source == selected));
        }
        for identity in original.iter().filter(|row| field(row, "record").as_str() == Some("identity")) {
            assert!(output.iter().any(|row| field(row, "record").as_str() == Some("retained_identity")
                && field(row, "bundle").as_str() == Some(alias) && field(row, "source") == identity));
        }
        assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap().to_jsonl(), source_report);
    }
    assert_eq!(report.to_jsonl(), run(&root, &recipe).unwrap().to_jsonl());
    assert_eq!(fingerprint(&root), before);
}

#[test]
fn synthetic_plan_arithmetic_keeps_preneed_and_care_conflicts_separate_from_the_rollforward() {
    let changes = [
        ("sales", "1,321,645", 1), ("income", "10,614", 1), ("acquired", "562,045", 1),
        ("services", "565,688", -1), ("contracts", "671,862", -1), ("refunds", "19,609", -1),
        ("fx", "975", 1), ("other", "7,849", 1),
    ];
    let mut cells = vec![Cell::instant("opening", "6,917,695", "2024-12-31"),
        Cell::instant("closing", "7,563,664", "2025-12-31")];
    cells.extend(changes.iter().map(|(id, value, _)| Cell::flow(id, value)));
    for (id, value, support) in [
        ("preneed-total", "20000", "preneed-basis"), ("preneed-part", "5441", "preneed-basis"),
        ("care-total", "20000", "care-basis"), ("care-part", "2894", "care-basis"),
    ] {
        let mut cell = Cell::instant(id, value, "2025-12-31"); cell.support = support.into(); cells.push(cell);
    }
    let mut filing = Filing::new("known-arithmetic", cells);
    set(&mut filing.recipe, "residuals", JsonValue::Array(vec![
        object(&[("id", s("preneed-gap")), ("total", s("preneed-total")),
            ("terms", JsonValue::Array(vec![term("preneed-part")]))]),
        object(&[("id", s("care-gap")), ("total", s("care-total")),
            ("terms", JsonValue::Array(vec![term("care-part")]))]),
    ]));
    let root = scratch(); let receipt = filing.retain(&root, as_of());
    let recipe = recipe(&[("annual", &receipt)], reference("annual", "opening"),
        changes.iter().map(|(id, _, sign)| flow(id, "annual", id, *sign)).collect(),
        reference("annual", "closing"));
    let report = run(&root, &recipe).unwrap();
    assert_eq!(report.exit_code(), 4);
    assert_eq!(report.computed_closing().decimal_string(), "7563664");
    assert_eq!(report.changes().decimal_string(), "645969");
    assert_eq!(report.residual().decimal_string(), "0");
    let output = rows(&report.to_jsonl());
    let conflicts: BTreeMap<_, _> = output.iter()
        .filter(|row| field(row, "record").as_str() == Some("retained_conflicted_residual"))
        .map(|row| {
            let source = field(row, "source");
            assert_eq!(field(source, "status").as_str(), Some("Conflicted"));
            (field(source, "support").as_str().unwrap(), field(source, "residual").as_str().unwrap())
        }).collect();
    assert_eq!(conflicts, BTreeMap::from([("care-basis", "17106"), ("preneed-basis", "14559")]));
    assert_eq!(field(&output[0], "public_gate_passed"), &JsonValue::Bool(false));
}

#[test]
fn source_instant_and_duration_roles_are_required_without_date_reinterpretation() {
    for mutation in 0..8 {
        let mut cells = ordinary_cells("120.25");
        match mutation {
            0 => cells[0].end = "2024-12-30".into(),
            1 => cells[0].start = Some("2024-01-01".into()),
            2 => cells[1].start = None,
            3 => cells[1].start = Some("2025-01-02".into()),
            4 => cells[1].end = "2025-12-30".into(),
            5 => cells[3].start = Some("2025-01-01".into()),
            6 => cells[3].end = "2026-01-01".into(),
            _ => {}
        }
        let filing = Filing::new(&format!("date-{mutation}"), cells);
        let root = scratch(); let receipt = filing.retain(&root, as_of());
        let mut recipe = one(&receipt);
        if mutation == 7 { set(&mut recipe, "period_start", s("2025-01-02")); }
        let before = fingerprint(&root);
        assert_eq!(run(&root, &recipe).unwrap_err().code_num, 251, "date mutation {mutation}");
        assert_eq!(fingerprint(&root), before);
    }
}

#[test]
fn source_unit_support_and_comparable_base_cannot_be_changed_to_make_a_total_foot() {
    for mutation in 0..4 {
        let mut cells = ordinary_cells("120.25");
        match mutation {
            0 => cells[1].unit = "USD".into(),
            1 => cells[1].support = "other-liability".into(),
            2 => cells[1].base = Some(2024),
            _ => for cell in &mut cells { cell.base = Some(2025); },
        }
        let filing = Filing::new(&format!("basis-{mutation}"), cells);
        let root = scratch(); let receipt = filing.retain(&root, as_of());
        let recipe = one(&receipt);
        assert_eq!(run(&root, &recipe).unwrap_err().code_num, if mutation < 2 { 251 } else { 261 });
        if mutation == 3 {
            let mut matched = recipe;
            set(&mut matched, "comparable_base_year", JsonValue::Int(2025));
            assert_eq!(run(&root, &matched).unwrap().computed_closing().decimal_string(), "120.25");
        }
    }
}

#[test]
fn signs_and_published_closing_precision_control_exact_and_rounded_arithmetic() {
    let mut cells = ordinary_cells("120.25"); cells[2].value = "-5.25".into();
    let filing = Filing::new("signed", cells);
    let root = scratch(); let receipt = filing.retain(&root, as_of());
    let mut signed = one(&receipt);
    let flows = list(fields(&mut signed).get_mut("flows").unwrap());
    set(&mut flows[1], "sign", JsonValue::Int(1));
    assert_eq!(run(&root, &signed).unwrap().computed_closing().decimal_string(), "120.25");
    for (closing, expected) in [("120.3", Some("0.05")), ("120.2", Some("-0.05")),
        ("120.4", None), ("120.30", None)]
    {
        let filing = Filing::new("rounded", ordinary_cells(closing));
        let root = scratch(); let receipt = filing.retain(&root, as_of());
        let mut recipe = one(&receipt);
        assert_eq!(run(&root, &recipe).unwrap_err().code_num, 144);
        set(&mut recipe, "rounding", s("last_digit"));
        if let Some(residual) = expected {
            let report = run(&root, &recipe).unwrap();
            assert_eq!(report.exit_code(), 0);
            assert_eq!(report.residual().decimal_string(), residual);
            assert_eq!(field(rows(&report.to_jsonl()).last().unwrap(), "status").as_str(), Some("RoundingResidual"));
        } else { assert_eq!(run(&root, &recipe).unwrap_err().code_num, 144); }
    }
}

#[test]
fn physical_cell_aliases_across_distinct_retained_recipes_refuse_even_when_the_sum_would_foot() {
    let filing = Filing::new("alias", ordinary_cells("145.75"));
    let root = scratch(); let first = filing.retain(&root, as_of());
    let mut alias = filing.clone();
    set(alias.cell_mut("increase"), "id", s("alias-increase"));
    let second = alias.retain(&root, day("2026-12-01"));
    assert_ne!(first.bundle_digest, second.bundle_digest);
    let recipe = recipe(&[("original", &first), ("renamed", &second)],
        reference("original", "opening"),
        vec![flow("first-addition", "original", "increase", 1),
            flow("second-addition", "renamed", "alias-increase", 1),
            flow("releases", "original", "decrease", -1)],
        reference("original", "closing"));
    // Without the physical source identity guard this would double-count the
    // same 25.50 and silently produce the independently supplied 145.75 total.
    assert_eq!(run(&root, &recipe).unwrap_err().code_num, 251);
}

#[test]
fn literal_amounts_repeated_refs_and_computed_checks_cannot_be_flow_inputs() {
    let filing = Filing::new("references", ordinary_cells("120.25"));
    let root = scratch(); let receipt = filing.retain(&root, as_of());
    for mutation in 0..6 {
        let mut recipe = one(&receipt);
        match mutation {
            0 => set(&mut recipe, "amount", s("20.25")),
            1 => {
                let flows = list(fields(&mut recipe).get_mut("flows").unwrap());
                set(&mut flows[0], "amount", s("25.50"));
            }
            2 => {
                let flows = list(fields(&mut recipe).get_mut("flows").unwrap());
                set(&mut flows[1], "cell", s("increase"));
            }
            3 => set(&mut recipe, "closing", reference("annual", "published-check")),
            4 => set(&mut recipe, "opening", reference("annual", "not-present")),
            _ => {
                let flows = list(fields(&mut recipe).get_mut("flows").unwrap());
                set(&mut flows[0], "bundle", s("unconfigured"));
            }
        }
        assert_eq!(run(&root, &recipe).unwrap_err().code_num, 251, "reference mutation {mutation}");
    }
}

#[test]
fn all_source_terms_and_issuer_identity_are_checked_and_staleness_is_preserved() {
    for mutation in 0..3 {
        let all = ordinary_cells("120.25");
        let first = Filing::new("first", vec![all[0].clone(), all[1].clone()]);
        let mut second = Filing::new("second", vec![all[2].clone(), all[3].clone()]);
        match mutation {
            0 => second.change_terms(),
            1 => second.manifest.freshness = FreshnessState::Stale { silent_days: 100 },
            _ => {
                second.manifest.source_id = "7.03".into();
                let url = "https://www.sec.gov/Archives/edgar/data/1016281/000101628126000001/synthetic-second.htm";
                second.manifest.capture_status = CaptureStatus::Captured {
                    url: url.into(), http_status: 200, byte_len: second.filing.len() as u64,
                };
                set(&mut second.recipe, "issuer_cik", JsonValue::Int(1_016_281));
                set(&mut second.recipe, "accession", s("0001016281-26-000001"));
                set(&mut second.recipe, "document_url", s(url));
            }
        }
        let root = scratch();
        let a = first.retain(&root, as_of()); let b = second.retain(&root, day("2026-12-01"));
        let recipe = recipe(&[("a-first", &a), ("z-second", &b)],
            reference("a-first", "opening"),
            vec![flow("new", "a-first", "increase", 1), flow("released", "z-second", "decrease", -1)],
            reference("z-second", "closing"));
        if mutation == 1 {
            let report = run(&root, &recipe).unwrap();
            assert_eq!(report.exit_code(), 4);
            let output = rows(&report.to_jsonl());
            let source = output.iter().find(|row| field(row, "record").as_str() == Some("retained_reproduction")
                && field(row, "bundle").as_str() == Some("z-second")).unwrap();
            assert_eq!(field(field(source, "source"), "freshness_state").as_str(), Some("Stale"));
            assert_eq!(field(field(source, "source"), "as_of").as_str(), Some("2026-12-01"));
        } else { assert_eq!(run(&root, &recipe).unwrap_err().code_num, if mutation == 0 { 260 } else { 251 }); }
    }
}

fn plant(root: &Path, bytes: &[u8]) -> Digest32 {
    let digest = Digest32::blake3(bytes); let path = cas(root, digest);
    fs::create_dir_all(path.parent().unwrap()).unwrap(); fs::write(path, bytes).unwrap(); digest
}

#[test]
fn retained_report_divergence_and_missing_dependencies_refuse_without_repair() {
    let filing = Filing::new("integrity", ordinary_cells("120.25"));
    let root = scratch(); let receipt = filing.retain(&root, as_of());
    let node = LineageNode::decode_canonical(&fs::read(cas(&root, receipt.bundle_digest)).unwrap()).unwrap();
    let mut changed = node.clone();
    let report = String::from_utf8(fs::read(cas(&root, node.inputs[4].0)).unwrap()).unwrap();
    let altered = report.replacen("\"value\":\"100.00\"", "\"value\":\"100.01\"", 1);
    assert_ne!(altered, report);
    changed.inputs[4].0 = plant(&root, altered.as_bytes());
    let mut forged = receipt.clone();
    forged.bundle_digest = plant(&root, &changed.to_canonical_bytes());
    forged.report_digest = changed.inputs[4].0;
    let before = fingerprint(&root);
    assert_eq!(run(&root, &one(&forged)).unwrap_err().code_num, 236);
    assert_eq!(fingerprint(&root), before);
    assert_eq!(run(&root, &one(&receipt)).unwrap().computed_closing().decimal_string(), "120.25");
    let missing = cas(&root, node.inputs[0].0);
    fs::rename(&missing, missing.with_extension("held-for-test")).unwrap();
    let before = fingerprint(&root);
    assert_eq!(run(&root, &one(&receipt)).unwrap_err().code_num, 250);
    assert_eq!(fingerprint(&root), before);
}

#[test]
fn extreme_signed_values_and_precision_refuse_checked_i128_overflow() {
    for mutation in 0..4 {
        let mut cells = ordinary_cells("0");
        let (opening, increase, decrease, closing) = match mutation {
            0 => (i128::MAX.to_string(), "1".into(), "0".into(), i128::MAX.to_string()),
            1 => (i128::MIN.to_string(), "-1".into(), "0".into(), i128::MIN.to_string()),
            2 => ("0".into(), "0".into(), i128::MIN.to_string(), "0".into()),
            _ => (i128::MAX.to_string(), "0.0".into(), "0.0".into(), i128::MAX.to_string()),
        };
        cells[0].value = opening; cells[1].value = increase; cells[2].value = decrease; cells[3].value = closing;
        let filing = Filing::new(&format!("overflow-{mutation}"), cells);
        let root = scratch(); let receipt = filing.retain(&root, as_of());
        let before = fingerprint(&root);
        assert_eq!(run(&root, &one(&receipt)).unwrap_err().code_num, 251);
        assert_eq!(fingerprint(&root), before);
    }
}

#[test]
fn recipe_pins_bounds_and_complete_reference_sets_refuse_before_any_root_creation() {
    let filing = Filing::new("bounds", ordinary_cells("120.25"));
    let parent = scratch(); let root = parent.join("source");
    let receipt = filing.retain(&root, as_of()); let absent = parent.join("absent");
    let raw = bytes(&one(&receipt));
    assert_eq!(reproduce_rollforward(&absent, &raw, Digest32::blake3(b"wrong independent pin")).unwrap_err().code_num, 235);
    let oversized = vec![b' '; MAX_RECIPE_BYTES + 1];
    assert_eq!(reproduce_rollforward(&absent, &oversized, Digest32::blake3(&oversized)).unwrap_err().code_num, 251);
    for mutation in 0..7 {
        let mut recipe = one(&receipt);
        match mutation {
            0 => set(&mut recipe, "flows", JsonValue::Array(Vec::new())),
            1 => {
                let first = field(&recipe, "flows").as_array().unwrap()[0].clone();
                set(&mut recipe, "flows", JsonValue::Array(vec![first; MAX_FLOWS + 1]));
            }
            2 => {
                let first = field(&recipe, "bundles").as_array().unwrap()[0].clone();
                set(&mut recipe, "bundles", JsonValue::Array(vec![first; MAX_BUNDLES + 1]));
            }
            3 => {
                let first = field(&recipe, "bundles").as_array().unwrap()[0].clone();
                list(fields(&mut recipe).get_mut("bundles").unwrap()).push(first);
            }
            4 => set(&mut recipe, "period_end", s("2024-12-31")),
            5 => set(&mut recipe, "period_start", s("0001-01-01")),
            _ => list(fields(&mut recipe).get_mut("bundles").unwrap()).push(object(&[
                ("id", s("unused")), ("digest", s(&Digest32::blake3(b"unused bundle").to_hex())),
            ])),
        }
        assert_eq!(run(&absent, &recipe).unwrap_err().code_num, 251, "bound mutation {mutation}");
        assert!(!absent.exists());
    }
    assert_eq!(run(&absent, &one(&receipt)).unwrap_err().code_num, 250);
    assert!(!absent.exists());
}

#[test]
fn executable_emits_exact_degraded_and_rounded_reports_without_changing_retained_evidence() {
    for (case, closing, stale, rounding, expected_exit) in [
        ("exact", "120.25", false, "exact", 0),
        ("stale", "120.25", true, "exact", 4),
        ("rounded", "120.3", false, "last_digit", 0),
    ] {
        let parent = scratch(); let root = parent.join("archive");
        let mut filing = Filing::new(case, ordinary_cells(closing));
        if stale { filing.manifest.freshness = FreshnessState::Stale { silent_days: 100 }; }
        let receipt = filing.retain(&root, as_of());
        let mut recipe = one(&receipt); set(&mut recipe, "rounding", s(rounding));
        let raw = bytes(&recipe); let path = parent.join("recipe.json");
        fs::write(&path, &raw).unwrap();
        let expected = run(&root, &recipe).unwrap();
        let before = fingerprint(&root);
        let first = cli(&root, &path, Digest32::blake3(&raw)).output().unwrap();
        let second = cli(&root, &path, Digest32::blake3(&raw)).output().unwrap();
        assert_eq!(first.status.code(), Some(expected_exit), "{}", String::from_utf8_lossy(&first.stderr));
        assert_eq!(second.status.code(), Some(expected_exit));
        assert!(first.stderr.is_empty()); assert!(second.stderr.is_empty());
        assert_eq!(first.stdout, expected.to_jsonl().as_bytes());
        assert_eq!(second.stdout, first.stdout);
        assert_eq!(fingerprint(&root), before);
        assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap().to_jsonl(), filing.report(as_of()).to_jsonl());
        // These logs are created only by executing the real child process.
        let log_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs/edgar-rollforward");
        fs::create_dir_all(&log_dir).unwrap();
        let log = log_dir.join(format!("{}-{}-{case}.jsonl", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        fs::write(log, &first.stdout).unwrap();
    }
}

#[test]
fn executable_refuses_replacements_bad_pins_unfooted_totals_and_late_corruption_without_partial_stdout() {
    let all = ordinary_cells("120.25");
    let first = Filing::new("cli-first", vec![all[0].clone(), all[1].clone()]);
    let second = Filing::new("cli-second", vec![all[2].clone(), all[3].clone()]);
    let parent = scratch(); let root = parent.join("archive");
    let a = first.retain(&root, as_of()); let b = second.retain(&root, as_of());
    let recipe = recipe(&[("a-first", &a), ("z-second", &b)], reference("a-first", "opening"),
        vec![flow("new", "a-first", "increase", 1), flow("released", "z-second", "decrease", -1)],
        reference("z-second", "closing"));
    let raw = bytes(&recipe); let path = parent.join("recipe.json");
    fs::write(&path, &raw).unwrap(); let pin = Digest32::blake3(&raw);
    let before = fingerprint(&root);
    for replacement in ["--root", "--as-of", "--terms"] {
        // Keep exactly three option pairs: duplicate and unknown fields must
        // refuse even when the outer argument count is otherwise correct.
        let mut args: Vec<OsString> = cli(&root, &path, pin).get_args().map(OsString::from).collect();
        args[3] = OsString::from(replacement);
        let output = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest")).args(args).output().unwrap();
        assert_refused(&output, 2, "usage: fdcare-ingest edgar-rollforward");
    }
    let output = cli(&root, &path, Digest32::blake3(b"unrelated independent recipe pin")).output().unwrap();
    assert_refused(&output, 8, "FDCARE-REF-235");
    let huge_path = parent.join("oversized.json");
    let huge = vec![b' '; MAX_RECIPE_BYTES + 1]; fs::write(&huge_path, &huge).unwrap();
    assert_refused(&cli(&root, &huge_path, Digest32::blake3(&huge)).output().unwrap(), 8, "FDCARE-REF-251");
    assert_eq!(fingerprint(&root), before);

    let unfooted = Filing::new("cli-unfooted", ordinary_cells("120.26")).retain(&root, as_of());
    let unfooted_raw = bytes(&one(&unfooted)); let unfooted_path = parent.join("unfooted.json");
    fs::write(&unfooted_path, &unfooted_raw).unwrap();
    let before = fingerprint(&root);
    assert_refused(&cli(&root, &unfooted_path, Digest32::blake3(&unfooted_raw)).output().unwrap(), 3, "FDCARE-REF-144");
    assert_eq!(fingerprint(&root), before);

    // The first bundle still authenticates. Corruption in the later bundle
    // must not leak its successfully read predecessor or a partial total.
    assert_eq!(replay_reproduction(&root, a.bundle_digest).unwrap().to_jsonl(), first.report(as_of()).to_jsonl());
    fs::write(cas(&root, second.manifest.cas_blake3), b"altered retained filing").unwrap();
    let before = fingerprint(&root);
    assert_refused(&cli(&root, &path, pin).output().unwrap(), 8, "FDCARE-REF-235");
    assert_eq!(fingerprint(&root), before);
}
