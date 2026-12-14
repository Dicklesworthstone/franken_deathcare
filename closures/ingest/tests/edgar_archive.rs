//! Synthetic filing evidence exercises immutable retention and replay through
//! the real APIs and executable. No test document is asserted to be a SEC filing,
//! an independent witness, a capture admission, or public-gate evidence.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::source_manifest::wire::{JsonValue, parse_json, push_json_str};
use fdcare_core::rights::{FreshnessState, InputRole, LineageNode, OdblClass, TermsStatus};
use fdcare_core::time::CivilDate;
use fdcare_ingest::edgar::archive::{
    ReproductionInputs, RetentionReceipt, replay_reproduction, retain_reproduction,
};
use fdcare_ingest::edgar::reproduce::{ReproductionReport, reproduce_filing};
use fdcare_ingest::snapshot::{CaptureStatus, SourceManifest};

const ORIGINAL_MANIFEST: &str = include_str!(
    "../../../data/snapshots/week1/manifests/7.02/f01df0b660fbad25fa5cc506b1f16107af87c39dda782a702b9a427ae1ef6c89.jsonl"
);
const URL: &str = "https://www.sec.gov/Archives/edgar/data/89089/000008908926000001/synthetic.htm";
static NEXT: AtomicU64 = AtomicU64::new(1);

fn as_of() -> CivilDate { CivilDate::new(2026, 11, 30).unwrap() }
fn s(text: &str) -> JsonValue { JsonValue::Str(text.into()) }
fn object(values: &[(&str, JsonValue)]) -> JsonValue {
    JsonValue::Object(values.iter().map(|(key, value)| (key.to_string(), value.clone())).collect())
}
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

fn scratch() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp/edgar-archive")
        .join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

fn cas(root: &Path, digest: Digest32) -> PathBuf {
    let hex = digest.to_hex();
    root.join("cas/blake3").join(&hex[..2]).join(hex)
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        if !path.exists() { return; }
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
    fetched: i64,
}

impl Fixture {
    fn new(total: &str, stale: bool, conflicted: bool, rounded: bool) -> Self {
        let mut filing = String::from("<!DOCTYPE html><html><body><table>");
        let mut cells = Vec::new();
        for (id, value) in [("funeral", "1.50"), ("cemetery", "2.50"), ("total", total)] {
            filing.push_str("<tr>");
            let context_start = filing.len();
            filing.push_str(&format!("<th>Synthetic {id}</th>"));
            let context_end = filing.len();
            let start = filing.len();
            filing.push_str(&format!("<td><span>{value}</span></td>"));
            let end = filing.len();
            filing.push_str("</tr>");
            cells.push(object(&[
                ("id", s(id)), ("start", JsonValue::Int(start as i64)), ("end", JsonValue::Int(end as i64)),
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
        let terms = b"Synthetic unrestricted public-data terms for archive testing.".to_vec();
        let mut manifest = SourceManifest::from_json_line(ORIGINAL_MANIFEST).unwrap();
        manifest.data_vintage = "synthetic-archive-test".into();
        manifest.cas_blake3 = Digest32::blake3(filing.as_bytes());
        manifest.content_sha256 = Sha256::digest(filing.as_bytes());
        manifest.terms_sha256 = Sha256::digest(&terms);
        manifest.rights.terms = TermsStatus::Confirmed(Digest32::blake3(&terms));
        manifest.capture_status = CaptureStatus::Captured {
            url: URL.into(), http_status: 200, byte_len: filing.len() as u64,
        };
        if stale { manifest.freshness = FreshnessState::Stale { silent_days: 200 }; }
        let residuals = if conflicted { vec![object(&[
            ("id", s("synthetic-conflict")), ("total", s("total")),
            ("terms", JsonValue::Array(vec![term("funeral")])),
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
                ("id", s("revenue-check")), ("total", s("total")),
                ("terms", JsonValue::Array(vec![term("funeral"), term("cemetery")])),
                ("rounding", s(if rounded { "last_digit" } else { "exact" })),
            ])])), ("residuals", JsonValue::Array(residuals)),
        ]);
        let mut recipe_text = String::new(); encode(&recipe, &mut recipe_text);
        Self {
            fetched: manifest.fetched.as_micros(), manifest: manifest.to_canonical_json().into_bytes(),
            filing: filing.into_bytes(), terms, recipe: recipe_text.into_bytes(),
        }
    }
    fn ordinary() -> Self { Self::new("4.00", false, false, false) }
    fn input(&self) -> ReproductionInputs<'_> {
        ReproductionInputs {
            manifest: &self.manifest, filing: &self.filing, terms: &self.terms, recipe: &self.recipe,
            expected_recipe_digest: Digest32::blake3(&self.recipe), as_of: as_of(),
        }
    }
    fn report(&self) -> ReproductionReport {
        let input = self.input();
        reproduce_filing(input.manifest, input.filing, input.terms, input.recipe,
            input.expected_recipe_digest, input.as_of).unwrap()
    }
    fn retain(&self, root: &Path) -> RetentionReceipt { retain_reproduction(root, self.input()).unwrap() }
}

fn node(root: &Path, receipt: &RetentionReceipt) -> LineageNode {
    LineageNode::decode_canonical(&fs::read(cas(root, receipt.bundle_digest)).unwrap()).unwrap()
}

/// Test-only coherent mutations model an untrusted candidate bundle. They are
/// deliberately written under new content addresses, leaving the original intact.
fn planted_object(root: &Path, bytes: &[u8]) -> Digest32 {
    let digest = Digest32::blake3(bytes);
    let path = cas(root, digest);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap(); digest
}
fn changed_report(root: &Path, receipt: &RetentionReceipt, bytes: &[u8]) -> Digest32 {
    let mut value = node(root, receipt);
    value.inputs[4].0 = planted_object(root, bytes);
    planted_object(root, &value.to_canonical_bytes())
}

#[test]
fn retention_keeps_all_original_bytes_and_replays_exactly_without_writes() {
    let f = Fixture::ordinary(); let root = scratch().join("archive");
    let receipt = f.retain(&root); let expected = f.report().to_jsonl();
    assert_eq!(receipt.exit_code, 0);
    assert_eq!(receipt.as_of, as_of());
    assert_eq!(receipt.report_digest, Digest32::blake3(expected.as_bytes()));
    let value = node(&root, &receipt);
    assert_eq!(value.inputs.len(), 5);
    assert_eq!(value.odbl, OdblClass::NotDerived);
    for ((digest, role), (bytes, expected_role)) in value.inputs.iter().zip([
        (f.manifest.as_slice(), InputRole::Selection), (f.filing.as_slice(), InputRole::ValueSource),
        (f.terms.as_slice(), InputRole::Selection), (f.recipe.as_slice(), InputRole::Selection),
        (expected.as_bytes(), InputRole::Rendering),
    ]) {
        assert_eq!(*role, expected_role); assert_eq!(*digest, Digest32::blake3(bytes));
        assert_eq!(fs::read(cas(&root, *digest)).unwrap(), bytes);
    }
    assert!(!root.join("snapshot_history.jsonl").exists());
    assert_eq!(fs::read_dir(root.join("manifests")).unwrap().count(), 0);
    let before = files(&root);
    assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap().to_jsonl(), expected);
    assert_eq!(files(&root), before);
    assert_eq!(f.retain(&root), receipt);
    assert_eq!(files(&root), before);
    let header = parse_json(expected.lines().next().unwrap()).unwrap();
    let header = header.as_object().unwrap();
    assert_eq!(header["capture_fetched_micros"].as_str(), Some(f.fetched.to_string().as_str()));
    assert_eq!(header["as_of"].as_str(), Some("2026-11-30"));
    let receipt_json = parse_json(&receipt.to_json_line()).unwrap();
    for name in ["new_source_capture", "source_manifest_rewritten", "independent_witness", "public_gate_passed"] {
        assert_eq!(receipt_json.as_object().unwrap()[name], JsonValue::Bool(false));
    }
}

#[test]
fn pin_terms_and_identity_failures_publish_no_archive() {
    let f = Fixture::ordinary(); let parent = scratch();
    let mut input = f.input(); input.expected_recipe_digest = Digest32::blake3(b"wrong independent pin");
    assert_eq!(retain_reproduction(&parent.join("wrong-pin"), input).unwrap_err().code_num, 235);
    let mut input = f.input(); input.terms = b"changed synthetic terms";
    assert_eq!(retain_reproduction(&parent.join("wrong-terms"), input).unwrap_err().code_num, 260);
    let bad = Fixture::new("4.01", false, false, false);
    assert_eq!(retain_reproduction(&parent.join("bad-footing"), bad.input()).unwrap_err().code_num, 144);
    assert_eq!(fs::read_dir(parent).unwrap().count(), 0);
}

#[test]
fn every_dependency_and_root_is_hash_checked_and_missing_objects_refuse() {
    let f = Fixture::ordinary();
    for target in 0..6 {
        let root = scratch().join("archive"); let receipt = f.retain(&root);
        let value = node(&root, &receipt);
        let digest = if target == 5 { receipt.bundle_digest } else { value.inputs[target].0 };
        let path = cas(&root, digest); let original = fs::read(&path).unwrap();
        fs::write(&path, b"synthetic corruption").unwrap();
        let before = files(&root);
        assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap_err().code_num, 235);
        assert_eq!(files(&root), before);
        fs::write(&path, original).unwrap();
        fs::rename(&path, path.with_extension("held-for-test")).unwrap();
        let before = files(&root);
        assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap_err().code_num, 250);
        assert_eq!(files(&root), before);
    }
}

#[test]
fn retained_output_and_reader_identity_cannot_be_rewritten_under_new_hashes() {
    let f = Fixture::ordinary(); let root = scratch().join("archive"); let receipt = f.retain(&root);
    let original = f.report().to_jsonl();
    let altered = original.replacen("\"value\":\"1.50\"", "\"value\":\"1.51\"", 1);
    assert_ne!(altered, original);
    let bad = changed_report(&root, &receipt, altered.as_bytes());
    assert_eq!(replay_reproduction(&root, bad).unwrap_err().code_num, 236);
    let header = parse_json(original.lines().next().unwrap()).unwrap();
    let adapter = header.as_object().unwrap()["adapter_digest"].as_str().unwrap();
    let altered = original.replacen(adapter, &Digest32::blake3(b"other reader").to_hex(), 1);
    let bad = changed_report(&root, &receipt, altered.as_bytes());
    assert_eq!(replay_reproduction(&root, bad).unwrap_err().code_num, 236);
    let altered = original.replacen("fdcare.edgar-pinned-cells/1", "fdcare.edgar-pinned-cells/2", 1);
    let bad = changed_report(&root, &receipt, altered.as_bytes());
    assert_eq!(replay_reproduction(&root, bad).unwrap_err().code_num, 236);
    assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap().to_jsonl(), original);
}

#[test]
fn bundle_profiles_cannot_change_order_roles_transform_or_rights_class() {
    let f = Fixture::ordinary(); let root = scratch().join("archive"); let receipt = f.retain(&root);
    let original = node(&root, &receipt);
    let mut mutants = Vec::new();
    let mut value = original.clone(); value.inputs.swap(0, 1); mutants.push(value);
    let mut value = original.clone(); value.inputs.pop(); mutants.push(value);
    let mut value = original.clone(); value.inputs[4].1 = InputRole::ValueSource; mutants.push(value);
    let mut value = original.clone(); value.transform = Digest32::blake3(b"other profile"); mutants.push(value);
    let mut value = original; value.odbl = OdblClass::DerivativeDatabase; mutants.push(value);
    for value in mutants {
        let digest = planted_object(&root, &value.to_canonical_bytes());
        assert_eq!(replay_reproduction(&root, digest).unwrap_err().code_num, 251);
    }
    assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap().to_jsonl(), f.report().to_jsonl());
}

#[test]
fn incomplete_publication_has_no_root_and_exact_retry_completes_it() {
    let f = Fixture::ordinary(); let source = scratch().join("complete"); let receipt = f.retain(&source);
    let value = node(&source, &receipt); let root = scratch().join("partial");
    for (digest, _) in &value.inputs[..2] {
        let bytes = fs::read(cas(&source, *digest)).unwrap();
        assert_eq!(planted_object(&root, &bytes), *digest);
    }
    assert!(!cas(&root, receipt.bundle_digest).exists());
    let before = files(&root);
    assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap_err().code_num, 250);
    assert_eq!(files(&root), before);
    assert_eq!(f.retain(&root), receipt);
    assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap().to_jsonl(), f.report().to_jsonl());
}

#[test]
fn corrupted_existing_target_is_not_overwritten_or_published_as_a_bundle() {
    let f = Fixture::ordinary(); let root = scratch().join("archive");
    let payload_digest = Digest32::blake3(&f.filing);
    let path = cas(&root, payload_digest);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, b"preexisting corrupt fixture").unwrap();
    assert_eq!(retain_reproduction(&root, f.input()).unwrap_err().code_num, 235);
    assert_eq!(fs::read(path).unwrap(), b"preexisting corrupt fixture");
    assert!(!cas(&root, Digest32::blake3(&f.manifest)).exists());
    assert!(!cas(&root, Digest32::blake3(&f.report().to_jsonl().into_bytes())).exists());
}

#[test]
fn observation_time_staleness_rounding_and_conflicts_survive_retention() {
    for (stale, conflicted, rounded) in [(true, false, false), (false, true, false), (false, false, true)] {
        let f = Fixture::new(if rounded { "4.01" } else { "4.00" }, stale, conflicted, rounded);
        let root = scratch().join("archive"); let receipt = f.retain(&root);
        let expected_exit = if stale || conflicted { 4 } else { 0 };
        assert_eq!(receipt.exit_code, expected_exit);
        let report = replay_reproduction(&root, receipt.bundle_digest).unwrap();
        assert_eq!(report.exit_code(), expected_exit);
        assert_eq!(report.to_jsonl(), f.report().to_jsonl());
        if rounded { assert_eq!(report.identities()[0].residual().decimal_string(), "0.01"); }
        let mut later = f.input(); later.as_of = CivilDate::new(2026, 12, 1).unwrap();
        let later = retain_reproduction(&root, later).unwrap();
        assert_ne!(later.bundle_digest, receipt.bundle_digest);
        let original = replay_reproduction(&root, receipt.bundle_digest).unwrap().to_jsonl();
        let header = parse_json(original.lines().next().unwrap()).unwrap();
        assert_eq!(header.as_object().unwrap()["as_of"].as_str(), Some("2026-11-30"));
        assert_eq!(header.as_object().unwrap()["capture_fetched_micros"].as_str(), Some(f.fetched.to_string().as_str()));
    }
}

#[test]
fn replay_of_an_absent_root_creates_nothing() {
    let parent = scratch(); let root = parent.join("absent");
    assert_eq!(replay_reproduction(&root, Digest32::blake3(b"absent bundle")).unwrap_err().code_num, 250);
    assert_eq!(fs::read_dir(parent).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn symlink_roots_shards_and_objects_are_refused() {
    use std::os::unix::fs::symlink;
    let f = Fixture::ordinary(); let parent = scratch(); let real = parent.join("real");
    fs::create_dir(&real).unwrap(); let link = parent.join("root-link"); symlink(&real, &link).unwrap();
    assert_eq!(retain_reproduction(&link, f.input()).unwrap_err().code_num, 251);
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0);
    let receipt = f.retain(&real); let value = node(&real, &receipt);
    let path = cas(&real, value.inputs[1].0); let held = path.with_extension("held-for-test");
    fs::rename(&path, &held).unwrap(); symlink(&held, &path).unwrap();
    assert_eq!(replay_reproduction(&real, receipt.bundle_digest).unwrap_err().code_num, 251);
    assert_eq!(retain_reproduction(&real, f.input()).unwrap_err().code_num, 251);
    let root = scratch().join("archive"); let receipt = f.retain(&root);
    let path = cas(&root, receipt.bundle_digest); let shard = path.parent().unwrap();
    let held = shard.with_extension("held-for-test");
    fs::rename(shard, &held).unwrap(); symlink(&held, shard).unwrap();
    assert_eq!(replay_reproduction(&root, receipt.bundle_digest).unwrap_err().code_num, 251);
}

struct ProcessFixture { inputs: PathBuf, archive: PathBuf, recipe_digest: String }
impl ProcessFixture {
    fn new(f: &Fixture) -> Self {
        let root = scratch(); let inputs = root.join("inputs"); fs::create_dir(&inputs).unwrap();
        for (name, bytes) in [("manifest.jsonl", &f.manifest), ("filing.htm", &f.filing),
            ("terms.txt", &f.terms), ("recipe.json", &f.recipe)] {
            fs::write(inputs.join(name), bytes).unwrap();
        }
        Self { inputs, archive: root.join("archive"), recipe_digest: Digest32::blake3(&f.recipe).to_hex() }
    }
    fn retain(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
        command.arg("edgar-retain").arg("--root").arg(&self.archive)
            .arg("--manifest").arg(self.inputs.join("manifest.jsonl"))
            .arg("--data").arg(self.inputs.join("filing.htm"))
            .arg("--terms").arg(self.inputs.join("terms.txt"))
            .arg("--recipe").arg(self.inputs.join("recipe.json"))
            .arg("--recipe-digest").arg(&self.recipe_digest).args(["--as-of", "2026-11-30"]);
        command
    }
    fn replay(&self, digest: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
        command.arg("edgar-replay").arg("--root").arg(&self.archive).args(["--bundle", digest]); command
    }
}

fn assert_refused(output: &Output, exit: i32, code: &str) {
    assert_eq!(output.status.code(), Some(exit), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains(code));
}

#[test]
fn cli_retains_idempotently_and_replays_original_complete_report() {
    let f = Fixture::ordinary(); let process = ProcessFixture::new(&f);
    let retained = process.retain().output().unwrap();
    assert_eq!(retained.status.code(), Some(0), "{}", String::from_utf8_lossy(&retained.stderr));
    let receipt = parse_json(std::str::from_utf8(&retained.stdout).unwrap().trim_end()).unwrap();
    let digest = receipt.as_object().unwrap()["bundle_digest"].as_str().unwrap();
    let before = files(&process.archive);
    let repeated = process.retain().output().unwrap();
    assert_eq!(repeated.status.code(), Some(0)); assert_eq!(repeated.stdout, retained.stdout);
    assert_eq!(files(&process.archive), before);
    let replayed = process.replay(digest).output().unwrap();
    assert_eq!(replayed.status.code(), Some(0), "{}", String::from_utf8_lossy(&replayed.stderr));
    assert_eq!(replayed.stdout, f.report().to_jsonl().into_bytes());
    assert_eq!(files(&process.archive), before);
    let log = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-logs/edgar-archive.jsonl");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    let mut log_bytes = b"{\"record\":\"test_fixture\",\"synthetic\":true,\"case\":\"edgar-archive-roundtrip\"}\n".to_vec();
    log_bytes.extend_from_slice(&retained.stdout); log_bytes.extend_from_slice(&replayed.stdout);
    fs::write(&log, log_bytes).unwrap();
    assert!(log.is_file(), "log: {}", log.display());
}

#[test]
fn cli_refusals_emit_no_partial_report_and_replacement_options_are_rejected() {
    let f = Fixture::ordinary(); let process = ProcessFixture::new(&f);
    let retained = process.retain().output().unwrap(); assert_eq!(retained.status.code(), Some(0));
    let receipt = parse_json(std::str::from_utf8(&retained.stdout).unwrap().trim_end()).unwrap();
    let digest = receipt.as_object().unwrap()["bundle_digest"].as_str().unwrap();
    for extra in [["--as-of", "2026-12-01"], ["--recipe", "replacement.json"], ["--bundle", digest]] {
        let output = process.replay(digest).args(extra).output().unwrap();
        assert_refused(&output, 2, "usage:");
    }
    let mut duplicated: Vec<OsString> = process.retain().get_args().map(OsString::from).collect();
    let index = duplicated.iter().position(|arg| arg == "--terms").unwrap();
    duplicated[index] = OsString::from("--manifest");
    let output = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest")).args(duplicated).output().unwrap();
    assert_refused(&output, 2, "usage:");
    fs::write(process.inputs.join("filing.htm"), b"changed synthetic loose filing").unwrap();
    assert_refused(&process.retain().output().unwrap(), 8, "235");
    let input_digest = Digest32::blake3(&f.filing);
    fs::write(cas(&process.archive, input_digest), b"changed synthetic retained filing").unwrap();
    assert_refused(&process.replay(digest).output().unwrap(), 8, "235");
}
