//! Synthetic retained filing evidence exercises corpus coverage and its real
//! executable. These fixtures are not SEC filings, independent witnesses,
//! capture admissions, or evidence that a public gate has passed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{
    JsonValue, decode_source_rights_json, parse_json, push_json_str,
};
use fdcare_core::rights::{ExportForm, FreshnessState, InputRole, LineageNode, OdblClass, SourceRights, TermsStatus};
use fdcare_core::time::CivilDate;
use fdcare_ingest::edgar::archive::{ReproductionInputs, RetentionReceipt, retain_reproduction};
use fdcare_ingest::edgar::corpus::{
    CorpusReport, MAX_BUNDLES, MAX_EXPECTED_CELLS, MAX_RECIPE_BYTES, reproduce_corpus,
};
use fdcare_ingest::edgar::reproduce::{ReproductionReport, reproduce_filing};
use fdcare_ingest::snapshot::{CaptureStatus, SourceManifest};

const ORIGINAL_MANIFEST: &str = include_str!(
    "../../../data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"
);
const URL: &str = "https://www.sec.gov/Archives/edgar/data/89089/000008908926000001/synthetic.htm";
const TERMS: &str = "Synthetic unrestricted public-data terms for corpus testing.";
static NEXT: AtomicU64 = AtomicU64::new(1);

fn as_of() -> CivilDate { CivilDate::new(2026, 11, 30).unwrap() }
fn s(value: &str) -> JsonValue { JsonValue::Str(value.into()) }
fn object(values: &[(&str, JsonValue)]) -> JsonValue {
    JsonValue::Object(values.iter().map(|(key, value)| (key.to_string(), value.clone())).collect())
}
fn term(cell: &str) -> JsonValue { object(&[("cell", s(cell)), ("sign", JsonValue::Int(1))]) }

fn field<'a>(value: &'a JsonValue, key: &str) -> &'a JsonValue {
    value.as_object().unwrap().get(key).unwrap()
}
fn set(value: &mut JsonValue, key: &str, replacement: JsonValue) {
    let JsonValue::Object(fields) = value else { panic!("object expected") };
    fields.insert(key.into(), replacement);
}
fn expected_mut(value: &mut JsonValue) -> &mut Vec<JsonValue> {
    let JsonValue::Object(fields) = value else { panic!("object expected") };
    let Some(JsonValue::Array(expected)) = fields.get_mut("expected") else { panic!("expected array") };
    expected
}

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
fn rows(text: &str) -> Vec<JsonValue> { text.lines().map(|line| parse_json(line).unwrap()).collect() }

fn scratch() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/edgar-corpus")
        .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir_all(&root).unwrap(); root.canonicalize().unwrap()
}
fn cas(root: &Path, digest: Digest32) -> PathBuf {
    let hex = digest.to_hex(); root.join("cas/blake3").join(&hex[..2]).join(hex)
}
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() { visit(root, &path, out); }
            else { out.insert(path.strip_prefix(root).unwrap().to_owned(), fs::read(path).unwrap()); }
        }
    }
    let mut result = BTreeMap::new(); visit(root, root, &mut result); result
}

struct Fixture {
    manifest: Vec<u8>,
    filing: Vec<u8>,
    terms: Vec<u8>,
    recipe: Vec<u8>,
    tag: String,
}

impl Fixture {
    fn ordinary(tag: &str, count: usize) -> Self { Self::new(tag, count, false, false, TERMS) }

    fn new(tag: &str, count: usize, stale: bool, conflicted: bool, terms: &str) -> Self {
        assert!(count >= 3);
        let mut filing = String::from("<!DOCTYPE html><html><body><table>");
        let mut cells = Vec::new();
        for index in 0..count {
            let id = format!("cell{index:03}");
            filing.push_str("<tr>");
            let context_start = filing.len();
            filing.push_str(&format!("<th>Synthetic {tag} {id}</th>"));
            let context_end = filing.len();
            let start = filing.len();
            filing.push_str(&format!("<td>{}.00</td>", index + 1));
            let end = filing.len();
            filing.push_str("</tr>");
            cells.push(object(&[
                ("id", s(&id)), ("start", JsonValue::Int(start as i64)), ("end", JsonValue::Int(end as i64)),
                ("cell_blake3", s(&Digest32::blake3(&filing.as_bytes()[start..end]).to_hex())),
                ("context_start", JsonValue::Int(context_start as i64)),
                ("context_end", JsonValue::Int(context_end as i64)),
                ("context_blake3", s(&Digest32::blake3(&filing.as_bytes()[context_start..context_end]).to_hex())),
                ("unit", s("USD_thousands")), ("support", s("synthetic-revenue")),
                ("period_start", s("2025-01-01")), ("period_end", s("2025-12-31")),
                ("comparable_base_year", JsonValue::Null),
            ]));
        }
        filing.push_str("</table></body></html>");
        let mut manifest = SourceManifest::from_json_line(ORIGINAL_MANIFEST).unwrap();
        manifest.data_vintage = format!("synthetic-corpus-{tag}");
        manifest.cas_blake3 = Digest32::blake3(filing.as_bytes());
        manifest.content_sha256 = Sha256::digest(filing.as_bytes());
        manifest.terms_sha256 = Sha256::digest(terms.as_bytes());
        manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(terms.as_bytes()));
        manifest.capture_status = CaptureStatus::Captured {
            url: URL.into(), http_status: 200, byte_len: filing.len() as u64,
        };
        if stale { manifest.freshness = FreshnessState::Stale { silent_days: 200 }; }
        let residuals = if conflicted { vec![object(&[
            ("id", s("synthetic-conflict")), ("total", s("cell002")),
            ("terms", JsonValue::Array(vec![term("cell000")])),
        ])] } else { Vec::new() };
        let recipe = object(&[
            ("schema", s("fdcare.edgar-reproduction/1")),
            ("manifest_digest", s(&manifest.canonical_digest().to_hex())),
            ("document_blake3", s(&manifest.cas_blake3.to_hex())),
            ("document_sha256", s(&manifest.content_sha256.to_hex())),
            ("issuer_cik", JsonValue::Int(89_089)), ("accession", s("0000089089-26-000001")),
            ("filed", s("2026-02-12")), ("form", s("10-K")), ("document_url", s(URL)),
            ("cells", JsonValue::Array(cells)),
            ("identities", JsonValue::Array(vec![object(&[
                ("id", s("source-check")), ("total", s("cell002")),
                ("terms", JsonValue::Array(vec![term("cell000"), term("cell001")])),
                ("rounding", s("exact")),
            ])])), ("residuals", JsonValue::Array(residuals)),
        ]);
        Self { manifest: manifest.to_canonical_json().into_bytes(), filing: filing.into_bytes(),
            terms: terms.as_bytes().to_vec(), recipe: bytes(&recipe), tag: tag.into() }
    }

    fn input(&self, at: CivilDate) -> ReproductionInputs<'_> {
        ReproductionInputs { manifest: &self.manifest, filing: &self.filing, terms: &self.terms,
            recipe: &self.recipe, expected_recipe_digest: Digest32::blake3(&self.recipe), as_of: at }
    }
    fn restrict_to_raw(&mut self) {
        let mut manifest = SourceManifest::from_json_line(std::str::from_utf8(&self.manifest).unwrap()).unwrap();
        manifest.rights.export = BTreeSet::from([ExportForm::Raw]);
        let mut recipe = parse_json(std::str::from_utf8(&self.recipe).unwrap()).unwrap();
        set(&mut recipe, "manifest_digest", s(&manifest.canonical_digest().to_hex()));
        self.manifest = manifest.to_canonical_json().into_bytes(); self.recipe = bytes(&recipe);
    }
    fn retain(&self, root: &Path, at: CivilDate) -> RetentionReceipt {
        retain_reproduction(root, self.input(at)).unwrap()
    }
    fn report(&self, at: CivilDate) -> ReproductionReport {
        reproduce_filing(&self.manifest, &self.filing, &self.terms, &self.recipe,
            Digest32::blake3(&self.recipe), at).unwrap()
    }
    fn expected(&self, receipt: &RetentionReceipt) -> Vec<JsonValue> {
        let report = rows(&self.report(receipt.as_of).to_jsonl());
        report.iter().filter(|row| field(row, "record").as_str() == Some("cell")).map(|row| {
            let id = field(row, "id").as_str().unwrap();
            let mut expected = BTreeMap::from([
                ("id".into(), s(&format!("expected-{}-{id}", self.tag))),
                ("bundle_digest".into(), s(&receipt.bundle_digest.to_hex())),
                ("cell_id".into(), s(id)),
                ("document_blake3".into(), field(&report[0], "document_blake3").clone()),
            ]);
            for key in ["start", "end", "cell_digest", "context_digest", "extraction_digest", "value",
                "unit", "support", "period_start", "period_end", "comparable_base_year"]
            { expected.insert(key.into(), field(row, key).clone()); }
            JsonValue::Object(expected)
        }).collect()
    }
}

fn corpus(bundles: &[&RetentionReceipt], expected: Vec<JsonValue>) -> JsonValue {
    object(&[
        ("schema", s("fdcare.edgar-corpus/1")), ("id", s("synthetic-pinned-corpus")),
        ("bundles", JsonValue::Array(bundles.iter().map(|receipt| s(&receipt.bundle_digest.to_hex())).collect())),
        ("expected", JsonValue::Array(expected)),
    ])
}
fn run(root: &Path, recipe: &JsonValue) -> Result<CorpusReport, fdcare_ingest::snapshot::SnapshotRefusal> {
    let raw = bytes(recipe); reproduce_corpus(root, &raw, Digest32::blake3(&raw))
}
fn cli(root: &Path, recipe_path: &Path, pin: Digest32) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .arg("edgar-corpus").arg("--root").arg(root)
        .arg("--recipe").arg(recipe_path).arg("--recipe-digest").arg(pin.to_hex())
        .output().unwrap()
}

#[test]
fn complete_expected_list_controls_coverage_and_replay_is_read_only() {
    let root = scratch();
    let a = Fixture::ordinary("alpha", 5); let first = a.retain(&root, as_of());
    let mut b = Fixture::ordinary("beta", 3); b.restrict_to_raw(); let second = b.retain(&root, as_of());
    let expected = vec![a.expected(&first)[0].clone(), b.expected(&second)[1].clone()];
    let recipe = corpus(&[&first, &second], expected);
    let before = files(&root);
    let report = run(&root, &recipe).unwrap();
    assert_eq!(report.expected_count(), 2);
    assert_eq!(report.matched_count(), 2);
    assert!(report.threshold_met()); assert_eq!(report.exit_code(), 0);
    let output = report.to_jsonl();
    let records = rows(&output);
    assert_eq!(field(&records[0], "replayed_cell_records").as_i64(), Some(8));
    assert_eq!(field(&records[0], "coverage_numerator").as_i64(), Some(2));
    assert_eq!(field(&records[0], "coverage_denominator").as_i64(), Some(2));
    assert_eq!(field(&records[0], "public_gate_passed"), &JsonValue::Bool(false));
    let unlisted: i64 = records.iter().filter(|row| field(row, "record").as_str() == Some("corpus_bundle"))
        .map(|row| field(row, "unlisted_cells").as_i64().unwrap()).sum();
    assert_eq!(unlisted, 6);
    let derived_rights = decode_source_rights_json(field(&records[0], "rights"), None).unwrap();
    let mut expected_rights: Option<SourceRights> = None;
    for row in records.iter().filter(|row| field(row, "record").as_str() == Some("corpus_bundle")) {
        let source = field(row, "reproduction");
        let rights = decode_source_rights_json(field(source, "rights"), field(source, "source_id").as_str()).unwrap();
        expected_rights = Some(match expected_rights { None => rights, Some(prior) => prior.join(&rights) });
    }
    let node = field(&records[0], "lineage");
    let lineage = LineageNode {
        inputs: field(node, "inputs").as_array().unwrap().iter().map(|input| {
            (Digest32::from_hex(field(input, "digest").as_str().unwrap()).unwrap(),
             match field(input, "role").as_str().unwrap() {
                 "ValueSource" => InputRole::ValueSource, "Selection" => InputRole::Selection,
                 _ => panic!("unexpected lineage role"),
             })
        }).collect(),
        transform: Digest32::from_hex(field(node, "transform").as_str().unwrap()).unwrap(),
        odbl: OdblClass::NotDerived,
    };
    let recipe_pin = Digest32::blake3(&bytes(&recipe));
    let mut required_inputs = vec![(recipe_pin, InputRole::ValueSource), (recipe_pin, InputRole::Selection),
        (first.bundle_digest, InputRole::ValueSource), (second.bundle_digest, InputRole::ValueSource)];
    required_inputs.sort(); required_inputs.dedup();
    assert_eq!(lineage.inputs, required_inputs);
    assert_eq!(field(&records[0], "lineage_digest").as_str(), Some(lineage.digest().to_hex().as_str()));
    assert_eq!(field(&records[0], "adapter_digest").as_str(), Some(lineage.transform.to_hex().as_str()));
    let mut expected_rights = expected_rights.unwrap(); expected_rights.lineage = lineage.digest();
    assert_eq!(derived_rights, expected_rights);
    assert_eq!(derived_rights.export, BTreeSet::from([ExportForm::Raw]));
    let mut canonical_rights = Vec::new(); derived_rights.encode_canonical(&mut canonical_rights);
    assert_eq!(field(&records[0], "rights_digest").as_str(), Some(Digest32::blake3(&canonical_rights).to_hex().as_str()));
    assert!(!output.contains("raw_text")); assert!(!output.contains("context_text"));
    assert!(!output.contains("<td>"));
    assert_eq!(run(&root, &recipe).unwrap().to_jsonl(), output);
    assert_eq!(files(&root), before);
}

#[test]
fn exact_nineteen_of_twenty_meets_threshold_but_discrepancies_still_degrade() {
    let root = scratch(); let fixture = Fixture::ordinary("threshold", 20);
    let receipt = fixture.retain(&root, as_of());
    let mut recipe = corpus(&[&receipt], fixture.expected(&receipt));
    set(&mut expected_mut(&mut recipe)[19], "value", s("999.00"));
    let report = run(&root, &recipe).unwrap();
    assert_eq!((report.matched_count(), report.expected_count()), (19, 20));
    assert!(report.threshold_met()); assert_eq!(report.exit_code(), 4);
    set(&mut expected_mut(&mut recipe)[18], "value", s("998.00"));
    let report = run(&root, &recipe).unwrap();
    assert_eq!((report.matched_count(), report.expected_count()), (18, 20));
    assert!(!report.threshold_met()); assert_eq!(report.exit_code(), 4);
}

#[test]
fn missing_cells_remain_in_the_denominator_and_every_mismatch_field_is_listed() {
    let root = scratch(); let fixture = Fixture::ordinary("mismatch", 3);
    let receipt = fixture.retain(&root, as_of());
    let mut expected = fixture.expected(&receipt);
    set(&mut expected[0], "cell_id", s("not-extracted"));
    let changed = &mut expected[1];
    for key in ["document_blake3", "cell_digest", "context_digest", "extraction_digest"] {
        set(changed, key, s(&Digest32::blake3(key.as_bytes()).to_hex()));
    }
    let start = field(changed, "start").as_i64().unwrap();
    let end = field(changed, "end").as_i64().unwrap();
    set(changed, "start", JsonValue::Int(start + 1)); set(changed, "end", JsonValue::Int(end + 1));
    set(changed, "value", s("999.00")); set(changed, "unit", s("USD_millions"));
    set(changed, "support", s("different-support")); set(changed, "period_start", JsonValue::Null);
    set(changed, "period_end", s("2024-12-31")); set(changed, "comparable_base_year", JsonValue::Int(2024));
    let report = run(&root, &corpus(&[&receipt], expected)).unwrap();
    assert_eq!((report.matched_count(), report.expected_count()), (1, 3));
    assert_eq!(report.exit_code(), 4);
    let records = rows(&report.to_jsonl());
    assert_eq!(field(&records[0], "missing_cells").as_i64(), Some(1));
    assert_eq!(field(&records[0], "mismatched_cells").as_i64(), Some(1));
    let cells: Vec<_> = records.iter().filter(|row| field(row, "record").as_str() == Some("corpus_cell")).collect();
    assert_eq!(field(cells[0], "status").as_str(), Some("Missing"));
    assert_eq!(field(cells[0], "observed"), &JsonValue::Null);
    assert_eq!(field(cells[1], "mismatches").as_array().unwrap().len(), 12);
    assert_eq!(field(field(cells[1], "observed"), "value").as_str(), Some("2.00"));
}

#[test]
fn exact_value_comparison_retains_displayed_precision_without_unit_conversion() {
    let root = scratch(); let fixture = Fixture::ordinary("precision", 3);
    let receipt = fixture.retain(&root, as_of());
    let mut expected = fixture.expected(&receipt); expected.truncate(1);
    set(&mut expected[0], "value", s("1.0"));
    let report = run(&root, &corpus(&[&receipt], expected)).unwrap();
    assert_eq!(report.matched_count(), 0); assert_eq!(report.exit_code(), 4);
    let records = rows(&report.to_jsonl());
    let row = records.iter().find(|row| field(row, "record").as_str() == Some("corpus_cell")).unwrap();
    assert_eq!(field(row, "mismatches").as_array().unwrap(), &[s("value")]);
}

#[test]
fn repeated_expected_references_and_declared_original_aliases_refuse() {
    let root = scratch(); let fixture = Fixture::ordinary("aliases", 3);
    let first = fixture.retain(&root, as_of());
    let second = fixture.retain(&root, CivilDate::new(2026, 12, 1).unwrap());
    let base = fixture.expected(&first)[0].clone();
    let mut duplicate = base.clone(); set(&mut duplicate, "id", s("another-name"));
    set(&mut duplicate, "document_blake3", s(&Digest32::blake3(b"declared-other-document").to_hex()));
    assert_eq!(run(&root, &corpus(&[&first], vec![base.clone(), duplicate])).unwrap_err().code_num, 251);
    let mut alias = fixture.expected(&second)[0].clone(); set(&mut alias, "id", s("recapture-alias"));
    assert_eq!(run(&root, &corpus(&[&first, &second], vec![base, alias])).unwrap_err().code_num, 251);
}

#[test]
fn forged_expected_ranges_cannot_hide_authenticated_original_aliases() {
    let root = scratch(); let fixture = Fixture::ordinary("actual-alias", 3);
    let first = fixture.retain(&root, as_of());
    let second = fixture.retain(&root, CivilDate::new(2026, 12, 1).unwrap());
    let first_cell = fixture.expected(&first)[0].clone();
    let mut alias = fixture.expected(&second)[0].clone(); set(&mut alias, "id", s("concealed-alias"));
    let start = field(&alias, "start").as_i64().unwrap(); let end = field(&alias, "end").as_i64().unwrap();
    set(&mut alias, "start", JsonValue::Int(start + 1)); set(&mut alias, "end", JsonValue::Int(end + 1));
    assert_eq!(run(&root, &corpus(&[&first, &second], vec![first_cell, alias])).unwrap_err().code_num, 251);
}

#[test]
fn every_listed_bundle_is_replayed_even_when_no_expected_cell_selects_it() {
    let root = scratch(); let good = Fixture::ordinary("good", 3);
    let selected = good.retain(&root, as_of());
    let hidden = Fixture::ordinary("unselected", 3); let unused = hidden.retain(&root, as_of());
    let recipe = corpus(&[&selected, &unused], good.expected(&selected));
    fs::write(cas(&root, Digest32::blake3(&hidden.filing)), b"corrupted unselected filing").unwrap();
    let before = files(&root);
    assert_eq!(run(&root, &recipe).unwrap_err().code_num, 235);
    assert_eq!(files(&root), before);
}

#[test]
fn same_source_terms_drift_cannot_be_filtered_out() {
    let root = scratch(); let original = Fixture::ordinary("terms-a", 3);
    let first = original.retain(&root, as_of());
    let changed = Fixture::new("terms-b", 3, false, false, "Different synthetic public source terms.");
    let second = changed.retain(&root, as_of());
    let recipe = corpus(&[&first, &second], original.expected(&first));
    let before = files(&root);
    assert_eq!(run(&root, &recipe).unwrap_err().code_num, 260);
    assert_eq!(files(&root), before);
}

#[test]
fn unused_stale_conflicted_bundle_preserves_source_clocks_rights_and_residuals() {
    let root = scratch(); let ordinary = Fixture::ordinary("fresh", 3);
    let first = ordinary.retain(&root, as_of());
    let degraded = Fixture::new("stale-conflicted", 3, true, true, TERMS);
    let second = degraded.retain(&root, CivilDate::new(2026, 12, 1).unwrap());
    let recipe = corpus(&[&first, &second], ordinary.expected(&first));
    let report = run(&root, &recipe).unwrap();
    assert_eq!(report.exit_code(), 4); assert!(report.threshold_met());
    assert_eq!(report.matched_count(), 3);
    let records = rows(&report.to_jsonl());
    assert_eq!(field(&records[0], "freshness_state").as_str(), Some("Stale"));
    assert_eq!(field(&records[0], "conflicted_bundles").as_i64(), Some(1));
    let source_rows = rows(&degraded.report(second.as_of).to_jsonl());
    let bundle = records.iter().find(|row| field(row, "record").as_str() == Some("corpus_bundle")
        && field(row, "bundle_digest").as_str() == Some(second.bundle_digest.to_hex().as_str())).unwrap();
    assert_eq!(field(bundle, "reproduction"), &source_rows[0]);
    let residual = source_rows.iter().find(|row| field(row, "record").as_str() == Some("conflicted_residual")).unwrap();
    assert!(records.iter().any(|row| field(row, "record").as_str() == Some("corpus_source_check")
        && field(row, "reproduced_check") == residual));
}

#[test]
fn malformed_unpinned_and_unbounded_recipes_refuse_before_archive_access() {
    let root = scratch(); let fixture = Fixture::ordinary("invalid", 3);
    let receipt = fixture.retain(&root, as_of());
    let baseline = corpus(&[&receipt], fixture.expected(&receipt));
    let raw = bytes(&baseline); let absent = root.join("never-created");
    assert_eq!(reproduce_corpus(&absent, &raw, Digest32::blake3(b"wrong pin")).unwrap_err().code_num, 235);
    for value in ["+1", "01.00", "-0", "1.", "1e0", "1,000", "$1", "-.5", "1.0000000000000000000",
        "170141183460469231731687303715884105728"]
    {
        let mut recipe = baseline.clone(); set(&mut expected_mut(&mut recipe)[0], "value", s(value));
        assert_eq!(run(&absent, &recipe).unwrap_err().code_num, 251, "{value}");
    }
    let mut unknown = baseline.clone(); set(&mut unknown, "threshold", JsonValue::Int(0));
    assert_eq!(run(&absent, &unknown).unwrap_err().code_num, 251);
    let mut empty = baseline.clone(); set(&mut empty, "expected", JsonValue::Array(Vec::new()));
    assert_eq!(run(&absent, &empty).unwrap_err().code_num, 251);
    let mut oversized = baseline.clone();
    let cell = fixture.expected(&receipt)[0].clone();
    set(&mut oversized, "expected", JsonValue::Array(vec![cell; MAX_EXPECTED_CELLS + 1]));
    assert_eq!(run(&absent, &oversized).unwrap_err().code_num, 251);
    let mut many_bundles = baseline.clone();
    set(&mut many_bundles, "bundles", JsonValue::Array(vec![s(&receipt.bundle_digest.to_hex()); MAX_BUNDLES + 1]));
    assert_eq!(run(&absent, &many_bundles).unwrap_err().code_num, 251);
    let large = vec![b' '; MAX_RECIPE_BYTES + 1];
    assert_eq!(reproduce_corpus(&absent, &large, Digest32::blake3(&large)).unwrap_err().code_num, 251);
    assert!(!absent.exists());
}

#[test]
fn process_returns_complete_jsonl_and_preserves_nonzero_coverage_status_without_writes() {
    let root = scratch(); let fixture = Fixture::ordinary("process", 3);
    let receipt = fixture.retain(&root, as_of());
    let mut recipe = corpus(&[&receipt], fixture.expected(&receipt));
    let path = root.join("corpus-recipe.json");
    let raw = bytes(&recipe); fs::write(&path, &raw).unwrap();
    let before = files(&root);
    let output = cli(&root, &path, Digest32::blake3(&raw));
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.stdout, run(&root, &recipe).unwrap().to_jsonl().as_bytes());
    assert_eq!(files(&root), before);
    set(&mut expected_mut(&mut recipe)[0], "cell_id", s("missing-cell"));
    let raw = bytes(&recipe); fs::write(&path, &raw).unwrap();
    let before = files(&root);
    let output = cli(&root, &path, Digest32::blake3(&raw));
    assert_eq!(output.status.code(), Some(4));
    assert_eq!(output.stdout, run(&root, &recipe).unwrap().to_jsonl().as_bytes());
    assert_eq!(files(&root), before);
    let output = cli(&root, &path, Digest32::blake3(b"incorrect independent corpus pin"));
    assert_eq!(output.status.code(), Some(8)); assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("235"));
    assert_eq!(files(&root), before);
}
