//! The positive path executes a real built fdcare-ingest and its genuine crossing/CAS reader.
//! Test rows are independently measured fixture inputs, never written to the admission registry.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::rights::source_manifest::SourceManifest;
use fdcare_core::rights::{InputRole, LineageNode, OdblClass};
use xtask::airlock::{
    AirlockReport, AirlockRow, BuildEnv, INGEST_BIN, RunOutcome, parse_airlock_rows, row_digest,
};
use xtask::airlock_artifact::{
    ArtifactRequest, execute_verify_ingest_artifact_subcommand, load_ingest_row, verify_ingest_artifact,
};
use xtask::e2e::log::{JsonValue, parse_json};
use xtask::e2e::run::resolve_or_build_fdcare_ingest_bin;
use xtask::stack::compute_ingest_closure_digest;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .canonicalize()
        .expect("canonical workspace root")
}

fn file_digest(path: &Path) -> String {
    let mut file = fs::File::open(path).expect("open actual input");
    let mut hasher = Blake3::new();
    let mut buffer = [0_u8; 64 << 10];
    loop {
        let count = file.read(&mut buffer).expect("read actual input");
        if count == 0 {
            return hasher.finalize().to_hex();
        }
        hasher.update(&buffer[..count]);
    }
}

fn fresh_directory() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let base = std::env::var_os("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo_root().join("target"))
        .join("ingest-artifact-tests");
    fs::create_dir_all(&base).expect("create test parent");
    for _ in 0..128 {
        let path = base.join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&path) {
            Ok(()) => return path.canonicalize().expect("canonical test root"),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => panic!("create test root: {error}"),
        }
    }
    panic!("could not reserve test root");
}

fn clean_command(binary: &Path, cwd: &Path) -> Command {
    let mut command = Command::new(binary);
    command.current_dir(cwd).env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
}

fn object(value: &JsonValue) -> &BTreeMap<String, JsonValue> {
    value.as_object().expect("JSON object")
}

fn object_mut(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    match value {
        JsonValue::Object(map) => map,
        _ => panic!("JSON object"),
    }
}

fn field<'a>(value: &'a JsonValue, key: &str) -> &'a str {
    object(value).get(key).and_then(JsonValue::as_str).expect("string field")
}

struct Fixture {
    root: PathBuf,
    row: AirlockRow,
    request: ArtifactRequest,
}

fn real_fixture() -> Fixture {
    let repo = repo_root();
    let root = fresh_directory();
    let binary = resolve_or_build_fdcare_ingest_bin(&repo)
        .expect("build or select the actual fdcare-ingest")
        .canonicalize()
        .expect("canonical actual executable");
    let mut row = parse_airlock_rows(&repo)
        .expect("real row parses")
        .into_iter()
        .find(|row| row.bin == INGEST_BIN)
        .expect("real ingest row");
    // These pins are measured independently of the submitted crossing. In particular, never
    // obtain the expected producer from the fixture's header, which would make the test vacuous.
    row.binary = file_digest(&binary);
    row.producer = compute_ingest_closure_digest(&repo)
        .expect("independent source fingerprint")
        .to_hex();
    row.closure = row.producer.clone();
    row.build_env = "intentionally-unmatched-test-build-environment".to_owned();
    row.build_hosts = vec!["intentionally-unmatched-test-host".to_owned()];
    let sources = root.join("sources.toml");
    fs::copy(repo.join("registries/sources.toml"), &sources).expect("copy selected catalog");
    let store = root.join("submitted-store");
    let output = clean_command(&binary, &repo)
        .arg("snapshot-fixture")
        .arg("--out").arg(&store)
        .arg("--sources").arg(&sources)
        .output()
        .expect("execute genuine fixture capture");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let stdout = parse_json(std::str::from_utf8(&output.stdout).expect("UTF-8 capture stdout"))
        .expect("genuine capture JSON");
    assert_eq!(object(&stdout).get("ok"), Some(&JsonValue::Bool(true)));
    let manifest = PathBuf::from(field(&stdout, "manifest_path"));
    assert!(manifest.is_absolute());
    Fixture {
        root,
        row,
        request: ArtifactRequest { binary, manifest, store, sources },
    }
}

fn tree_hashes(root: &Path) -> BTreeMap<PathBuf, String> {
    fn visit(root: &Path, path: &Path, output: &mut BTreeMap<PathBuf, String>) {
        for entry in fs::read_dir(path).expect("read fixture directory") {
            let path = entry.expect("fixture entry").path();
            if path.is_dir() {
                visit(root, &path, output);
            } else {
                output.insert(
                    path.strip_prefix(root).expect("fixture relative path").to_path_buf(),
                    file_digest(&path),
                );
            }
        }
    }
    let mut result = BTreeMap::new();
    visit(root, root, &mut result);
    result
}

#[test]
fn genuine_artifact_verifies_on_an_unmatched_host_and_binds_actual_stdout() {
    let fixture = real_fixture();
    let before = tree_hashes(&fixture.request.store);
    let report = verify_ingest_artifact(
        &fixture.row, &fixture.request, &fixture.root.join("verification"),
    ).expect("actual pinned artifact verifies despite unlisted build host");
    assert_eq!(report.binary_digest, fixture.row.binary);
    assert_eq!(report.producer, fixture.row.producer);
    assert_eq!(report.crossing_digest, file_digest(&fixture.request.manifest));
    assert_eq!((report.total_rows, report.verified_blobs, report.missing_lanes), (4, 4, 0));
    assert_eq!(report.unique_cas_objects, 4);
    let native = clean_command(&fixture.request.binary, &fixture.root)
        .arg("verify")
        .arg("--manifest").arg(&fixture.request.manifest)
        .arg("--store").arg(&fixture.request.store)
        .arg("--sources").arg(&fixture.request.sources)
        .arg("--expected-producer").arg(&fixture.row.producer)
        .output().expect("real direct verifier");
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    assert_eq!(report.verifier_stdout_digest, Digest32::blake3(&native.stdout).to_hex());
    assert_eq!(before, tree_hashes(&fixture.request.store));
    let repeated = verify_ingest_artifact(
        &fixture.row, &fixture.request, &fixture.root.join("verification"),
    ).expect("repeat actual verification");
    assert_eq!(report, repeated);
    let json = parse_json(&report.to_json()).expect("report JSON");
    for key in ["binary_pin_verified", "producer_binding_verified", "crossing_integrity_verified", "cas_content_verified"] {
        assert_eq!(object(&json).get(key), Some(&JsonValue::Bool(true)), "{key}");
    }
    for key in ["artifact_admission", "closure_receipt_verified", "independent_receipts_verified"] {
        assert_eq!(object(&json).get(key), Some(&JsonValue::Bool(false)), "{key}");
    }
}

#[test]
fn binary_and_producer_pins_are_independent_and_checked_before_execution() {
    let fixture = real_fixture();
    let work = fixture.root.join("must-not-execute");
    let mut wrong = fixture.row.clone();
    wrong.binary = Digest32::blake3(b"another executable").to_hex();
    let mut absent = fixture.request.clone();
    absent.manifest = fixture.root.join("manifest-does-not-exist");
    let error = verify_ingest_artifact(&wrong, &absent, &work).unwrap_err();
    assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-514", "binary"));
    assert!(!work.exists(), "binary mismatch must fail before preparing a child");

    let raw = fs::read_to_string(&fixture.request.manifest).unwrap();
    let (header, rows) = raw.split_once('\n').unwrap();
    let mut header = parse_json(header).unwrap();
    let contract = object_mut(&mut header).get_mut("contract").unwrap();
    object_mut(contract).insert(
        "producer".to_owned(), JsonValue::str(Digest32::blake3(b"another producer").to_hex()),
    );
    let changed = fixture.root.join("different-producer.jsonl");
    fs::write(&changed, format!("{}\n{rows}", header.to_canonical_json())).unwrap();
    let mut submitted = fixture.request.clone();
    submitted.manifest = changed;
    let error = verify_ingest_artifact(&fixture.row, &submitted, &work).unwrap_err();
    assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-514", "producer"));
    assert!(!work.exists(), "a submitted producer cannot select its own expected pin");

    #[cfg(unix)]
    {
        let alias = fixture.root.join("symlink-ingest");
        std::os::unix::fs::symlink(&fixture.request.binary, &alias).unwrap();
        let mut submitted = fixture.request.clone();
        submitted.binary = alias;
        let error = verify_ingest_artifact(&fixture.row, &submitted, &work).unwrap_err();
        assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-524", "path"));
        assert!(!work.exists());
    }
}

/// Recompute the crossing seal and lineage after changing SHA-256 only. The BLAKE3-addressed
/// content remains authentic, so pre-copy CAS checks cannot catch this defect; the actual
/// ingest verifier must check the independent SHA-256 semantic binding and refuse it.
fn crossing_with_wrong_sha256(fixture: &Fixture) -> PathBuf {
    let raw = fs::read_to_string(&fixture.request.manifest).unwrap();
    let mut lines = raw.lines();
    let mut header = parse_json(lines.next().unwrap()).unwrap();
    let mut manifests: Vec<SourceManifest> = lines
        .map(|line| SourceManifest::from_json_line(line).unwrap())
        .collect();
    manifests[0].content_sha256 = Sha256::digest(b"bytes that are not the captured object");
    let digests: Vec<Digest32> = manifests.iter().map(SourceManifest::canonical_digest).collect();
    let mut body = String::new();
    for manifest in &manifests {
        body.push_str(&manifest.to_canonical_json());
        body.push('\n');
    }
    object_mut(&mut header).insert(
        "rows_blake3".to_owned(), JsonValue::str(Digest32::blake3(body.as_bytes()).to_hex()),
    );
    let contract = object_mut(&mut header).get_mut("contract").unwrap();
    object_mut(contract).insert(
        "manifests".to_owned(),
        JsonValue::Array(digests.iter().map(|digest| JsonValue::str(digest.to_hex())).collect()),
    );
    let lineage = LineageNode {
        inputs: digests.iter().map(|&digest| (digest, InputRole::ValueSource)).collect(),
        transform: Digest32::blake3(b"fdcare-ingest::snapshot:v1"),
        odbl: OdblClass::NotDerived,
    };
    object_mut(contract).insert("lineage".to_owned(), JsonValue::str(lineage.digest().to_hex()));
    let path = fixture.root.join("resealed-wrong-sha256.jsonl");
    fs::write(&path, format!("{}\n{body}", header.to_canonical_json())).unwrap();
    path
}

#[test]
fn actual_verifier_rejects_resealed_content_and_supervisor_enforces_the_row_budget() {
    let fixture = real_fixture();
    let mut submitted = fixture.request.clone();
    submitted.manifest = crossing_with_wrong_sha256(&fixture);
    let error = verify_ingest_artifact(
        &fixture.row, &submitted, &fixture.root.join("sha-verification"),
    ).unwrap_err();
    assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-251", "verifier"));
    assert!(error.detail.contains("SHA-256 mismatch"), "{}", error.detail);

    let mut tight = fixture.row.clone();
    tight.budget.stdout_max_bytes = 1;
    let error = verify_ingest_artifact(
        &tight, &fixture.request, &fixture.root.join("budget-verification"),
    ).unwrap_err();
    assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-524", "stdout"));

    let raw = fs::read_to_string(&fixture.request.manifest).unwrap();
    let manifest = SourceManifest::from_json_line(raw.lines().nth(1).unwrap()).unwrap();
    let digest = manifest.cas_blake3.to_hex();
    let blob = fixture.request.store.join("cas/blake3").join(&digest[..2]).join(&digest);
    fs::write(&blob, b"corrupted stored bytes").unwrap();
    let error = verify_ingest_artifact(
        &fixture.row, &fixture.request, &fixture.root.join("cas-verification"),
    ).unwrap_err();
    assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-251", "cas"));
}

#[test]
fn measurement_reports_stay_non_admission_and_cli_cannot_override_the_producer() {
    let row = parse_airlock_rows(&repo_root()).unwrap()
        .into_iter().find(|row| row.bin == INGEST_BIN).unwrap();
    // Construct a measurement report solely to test its classification. This does not stand in
    // for the real verifier exercised by the process tests above.
    let mut report = AirlockReport {
        bins: vec![INGEST_BIN.to_owned()],
        closure_digest: row.closure.clone(),
        sibling_trees: row.sibling_trees.clone(),
        binary_digest: row.binary.clone(),
        build_env: BuildEnv { name: "other".to_owned(), hostname: "other".to_owned() },
        binary_compare: "host-bound-not-compared",
        control: RunOutcome {
            exit_code: Some(0), stdout: Vec::new(), stderr: Vec::new(), lines: 0,
            elapsed_ms: 0, peak_rss_bytes: 0, peak_cpu_ms: 0, samples: 0,
        },
        control_stdout_blake3: Digest32::blake3(b"").to_hex(),
        crossing_producer: row.producer.clone(),
        audit_digest: row_digest(&row),
        row,
    };
    let json = parse_json(&report.to_json(true)).unwrap();
    assert_eq!(field(&json, "binary_compare"), "host-bound-not-compared");
    assert_eq!(field(&json, "verification_scope"), "build-measurement");
    for key in ["binary_pin_verified", "artifact_admission", "closure_receipt_verified", "independent_receipts_verified"] {
        assert_eq!(object(&json).get(key), Some(&JsonValue::Bool(false)), "{key}");
    }
    report.binary_compare = "matched";
    assert!(report.binary_pin_verified());
    report.binary_digest = Digest32::blake3(b"unmatched bytes").to_hex();
    assert!(!report.binary_pin_verified());

    for args in [
        vec!["--expected-producer", "untrusted"],
        vec!["--binary", "relative", "--manifest", "x", "--store", "y"],
        vec!["--binary", "/one", "--binary", "/two", "--manifest", "x", "--store", "y"],
    ] {
        let args: Vec<String> = args.into_iter().map(ToOwned::to_owned).collect();
        let (code, _, _) = execute_verify_ingest_artifact_subcommand(&args, &repo_root());
        assert_eq!(code, 2);
    }
}

#[test]
fn independent_registry_rejects_future_and_ambiguous_admission_rows() {
    let root = fresh_directory();
    let registry = root.join("registries/airlocks.toml");
    fs::create_dir_all(registry.parent().unwrap()).unwrap();
    let original = fs::read_to_string(repo_root().join("registries/airlocks.toml")).unwrap();
    fs::write(&registry, original.replace("milestone = \"M0\"", "milestone = \"M1\"")).unwrap();
    let error = load_ingest_row(&root).unwrap_err();
    assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-524", "row"));

    let (_, row) = original.split_once("[[airlock]]").unwrap();
    fs::write(&registry, format!("{original}\n[[airlock]]{row}")).unwrap();
    let error = load_ingest_row(&root).unwrap_err();
    assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-524", "row"));
    assert!(error.detail.contains("more than one active"), "{}", error.detail);
}

#[test]
fn forged_rights_and_lineage_are_rejected_by_native_and_before_any_wrapper_child() {
    let fixture = real_fixture();
    let raw = fs::read_to_string(&fixture.request.manifest).unwrap();
    let (header, rows) = raw.split_once('\n').unwrap();
    for field_name in ["rights", "lineage"] {
        let mut header = parse_json(header).unwrap();
        let contract = object_mut(&mut header).get_mut("contract").unwrap();
        object_mut(contract).insert(
            field_name.to_owned(),
            JsonValue::str(Digest32::blake3(format!("forged-{field_name}").as_bytes()).to_hex()),
        );
        let manifest = fixture.root.join(format!("forged-{field_name}.jsonl"));
        fs::write(&manifest, format!("{}\n{rows}", header.to_canonical_json())).unwrap();

        // Genuine native reader: unchanged rows, producer and CAS cannot legitimize a forged
        // derived header. No surrogate executable is used for this process regression.
        let native = clean_command(&fixture.request.binary, &fixture.root)
            .arg("verify")
            .arg("--manifest").arg(&manifest)
            .arg("--store").arg(&fixture.request.store)
            .arg("--sources").arg(&fixture.request.sources)
            .arg("--expected-producer").arg(&fixture.row.producer)
            .output().expect("real native header verification");
        assert_eq!(native.status.code(), Some(8));
        let refusal = parse_json(std::str::from_utf8(&native.stdout).unwrap()).unwrap();
        assert_eq!(field(&refusal, "refusal_code"), "FDCARE-REF-251");

        // Independently reject before preparing a child, so this guarantee does not depend
        // on the selected binary having been rebuilt with the native fix.
        let mut submitted = fixture.request.clone();
        submitted.manifest = manifest;
        let work = fixture.root.join(format!("must-not-run-{field_name}"));
        let error = verify_ingest_artifact(&fixture.row, &submitted, &work).unwrap_err();
        assert_eq!((error.code.as_str(), error.stage.as_str()), ("FDCARE-REF-251", "crossing-contract"));
        assert!(!work.exists());
    }
}
