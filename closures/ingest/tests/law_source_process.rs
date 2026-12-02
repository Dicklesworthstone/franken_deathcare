//! Real operator capture executable and on-disk native law manifest interoperability.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::TermsStatus;
use fdcare_core::rights::source_manifest::CaptureStatus;
use fdcare_ingest::snapshot::SnapshotStore;

fn fixture() -> PathBuf {
    let base = std::env::var_os("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
    let root = base.join(format!(
        "law-source-process-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

fn sources_registry() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("registries/sources.toml")
}

fn run(dir: &Path, output: &Path) -> std::process::Output {
    run_with_sources(dir, output, &sources_registry())
}

fn run_with_sources(dir: &Path, output: &Path, sources: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .arg("law-snapshot")
        .arg("--root")
        .arg(output)
        .arg("--sources")
        .arg(sources)
        .arg("--config")
        .arg(dir.join("config.toml"))
        .arg("--data")
        .arg(dir.join("source.txt"))
        .arg("--terms")
        .arg(dir.join("terms.txt"))
        .output()
        .unwrap()
}

#[test]
fn a_registered_source_cannot_be_rebound_to_a_different_url() {
    use fdcare_core::registry::source_watch::source_identity;
    use fdcare_core::registry::{TomlValue, parse_toml};

    let dir = fixture();
    let output = dir.join("store");
    let content = b"Synthetic original statute for source-binding regression.";
    let terms = b"Synthetic source-binding test terms.";
    let config = write_inputs(&dir, content, terms);
    let captured = run(&dir, &output);
    assert!(
        captured.status.success(),
        "{}",
        String::from_utf8_lossy(&captured.stdout)
    );
    let store = SnapshotStore::open(&output).unwrap();
    let history = store.load_history().unwrap();
    let manifest = &history[0];
    let original_manifest =
        fs::read(store.manifest_file_path(&manifest.source_id, manifest.canonical_digest()))
            .unwrap();
    let registry = fs::read_to_string(sources_registry()).unwrap();
    let parsed = parse_toml(&registry).unwrap();
    let row = parsed
        .get("source")
        .and_then(TomlValue::as_array)
        .unwrap()
        .iter()
        .filter_map(TomlValue::as_table)
        .find(|row| row.get("id").and_then(TomlValue::as_str) == Some(manifest.source_id.as_str()))
        .unwrap();
    let url = row.get("source_url").and_then(TomlValue::as_str).unwrap();
    assert_eq!(
        manifest.rights.lineage,
        source_identity(&manifest.source_id, url)
    );

    let changed_registry = dir.join("substituted-sources.toml");
    fs::write(
        &changed_registry,
        registry.replace(url, &format!("{url}?synthetic-substitution=1")),
    )
    .unwrap();
    fs::write(
        dir.join("config.toml"),
        config.replace("2026-12-01", "2026-12-01-revision-two"),
    )
    .unwrap();
    let changed_content = b"Synthetic replacement statute for a different source endpoint.";
    fs::write(dir.join("source.txt"), changed_content).unwrap();
    let refused = run_with_sources(&dir, &output, &changed_registry);
    let stdout = String::from_utf8_lossy(&refused.stdout);
    assert_eq!(refused.status.code(), Some(8), "{stdout}");
    assert!(stdout.contains("FDCARE-REF-251"), "{stdout}");
    assert!(stdout.contains("law source ID or URL differs"), "{stdout}");
    assert_eq!(store.load_history().unwrap().len(), 1);
    assert_eq!(store.read_cas_blob(manifest).unwrap(), content);
    assert!(
        !store
            .cas_blob_path(Digest32::blake3(changed_content))
            .exists()
    );
    assert_eq!(
        fs::read(store.manifest_file_path(&manifest.source_id, manifest.canonical_digest(),))
            .unwrap(),
        original_manifest
    );
}

fn write_inputs(dir: &Path, content: &[u8], terms: &[u8]) -> String {
    let config = format!(
        "source_id = \"tx-statute-hs-716\"\ndata_vintage = \"2026-12-01\"\nexpected_terms_sha256 = \"{}\"\nterms_confirmed = true\npii_stripped = true\n",
        Sha256::digest(terms).to_hex()
    );
    fs::write(dir.join("config.toml"), &config).unwrap();
    fs::write(dir.join("source.txt"), content).unwrap();
    fs::write(dir.join("terms.txt"), terms).unwrap();
    config
}

#[test]
fn operator_capture_is_readable_by_shared_codec_and_preserves_accepted_terms() {
    let dir = fixture();
    let output = dir.join("store");
    let content = b"Synthetic statute source for an isolated process test.";
    let terms = b"Synthetic terms requiring attribution.";
    let config = write_inputs(&dir, content, terms);
    let captured = run(&dir, &output);
    assert!(
        captured.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&captured.stdout),
        String::from_utf8_lossy(&captured.stderr)
    );
    let store = SnapshotStore::open(&output).unwrap();
    let history = store.load_history().unwrap();
    assert_eq!(history.len(), 1);
    let manifest = &history[0];
    assert_eq!(store.read_cas_blob(manifest).unwrap(), content);
    assert!(matches!(
        manifest.capture_status,
        CaptureStatus::OperatorProvided { .. }
    ));
    assert_eq!(
        manifest.rights.terms,
        TermsStatus::Confirmed(Digest32::blake3(terms))
    );
    assert_eq!(
        fs::read(store.cas_blob_path(Digest32::blake3(terms))).unwrap(),
        terms
    );
    assert!(manifest.rights.export.is_empty());
    assert!(manifest.resolver.is_none());

    fs::write(dir.join("terms.txt"), b"changed terms").unwrap();
    let refused = run(&dir, &output);
    assert_eq!(refused.status.code(), Some(7));
    assert!(String::from_utf8_lossy(&refused.stdout).contains("FDCARE-REF-260"));
    assert_eq!(store.load_history().unwrap().len(), 1);
    assert_eq!(store.read_cas_blob(manifest).unwrap(), content);

    // A new explicit checksum and vintage cannot replace the source-wide terms pin.
    let changed_terms = b"changed terms";
    let changed_content = b"Synthetic amended statute source.";
    let repinned = config
        .replace(
            &Sha256::digest(terms).to_hex(),
            &Sha256::digest(changed_terms).to_hex(),
        )
        .replace("2026-12-01", "2026-12-01-revision-two");
    fs::write(dir.join("config.toml"), repinned).unwrap();
    fs::write(dir.join("source.txt"), changed_content).unwrap();
    let refused = run(&dir, &output);
    assert_eq!(refused.status.code(), Some(7));
    assert!(String::from_utf8_lossy(&refused.stdout).contains("FDCARE-REF-260"));
    assert!(
        !store
            .cas_blob_path(Digest32::blake3(changed_terms))
            .exists()
    );
    assert!(
        !store
            .cas_blob_path(Digest32::blake3(changed_content))
            .exists()
    );
    assert_eq!(store.load_history().unwrap().len(), 1);
    assert_eq!(store.read_cas_blob(manifest).unwrap(), content);
    assert_eq!(
        fs::read(store.cas_blob_path(Digest32::blake3(terms))).unwrap(),
        terms
    );

    fs::write(dir.join("terms.txt"), terms).unwrap();
    fs::write(
        dir.join("config.toml"),
        config.replace("terms_confirmed = true", "terms_confirmed = false"),
    )
    .unwrap();
    let unconfirmed = dir.join("unconfirmed");
    assert_eq!(run(&dir, &unconfirmed).status.code(), Some(7));
    assert!(!unconfirmed.exists());
}

#[test]
fn private_or_malformed_source_and_terms_text_refuse_before_output_storage() {
    let cases: &[(&[u8], &[u8], i32, &str)] = &[
        (
            b"decedent: synthetic-test-record",
            b"Synthetic public terms",
            7,
            "FDCARE-REF-258",
        ),
        (
            b"Synthetic statute text",
            b"decedent: synthetic-test-record",
            7,
            "FDCARE-REF-258",
        ),
        (
            b"\xffSynthetic statute text",
            b"Synthetic public terms",
            8,
            "FDCARE-REF-251",
        ),
        (
            b"Synthetic statute text",
            b"\xffSynthetic public terms",
            8,
            "FDCARE-REF-251",
        ),
        (
            b"Synthetic statute text",
            b"authorization: bearer synthetic-credential-marker",
            7,
            "FDCARE-REF-258",
        ),
    ];
    for &(content, terms, exit, code) in cases {
        let dir = fixture();
        let output = dir.join("store");
        write_inputs(&dir, content, terms);
        let refused = run(&dir, &output);
        let stdout = String::from_utf8_lossy(&refused.stdout);
        assert_eq!(refused.status.code(), Some(exit), "{stdout}");
        assert!(stdout.contains(code), "{stdout}");
        assert!(!stdout.contains("synthetic-test-record"));
        assert!(!stdout.contains("synthetic-credential-marker"));
        assert!(!output.exists());
    }
}

#[cfg(unix)]
#[test]
fn staging_symlink_cannot_redirect_confirmed_terms_outside_the_store() {
    use std::os::unix::fs::symlink;

    let dir = fixture();
    let output = dir.join("store");
    let outside = dir.join("outside");
    fs::create_dir_all(&output).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("sentinel"), b"unchanged").unwrap();
    symlink(&outside, output.join(".pending")).unwrap();
    write_inputs(&dir, b"Synthetic statute text", b"Synthetic public terms");
    let refused = run(&dir, &output);
    assert_eq!(refused.status.code(), Some(8));
    assert!(String::from_utf8_lossy(&refused.stdout).contains("FDCARE-REF-251"));
    assert!(!output.join("snapshot_history.jsonl").exists());
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 1);
    assert_eq!(fs::read(outside.join("sentinel")).unwrap(), b"unchanged");
}

#[test]
fn concurrent_first_captures_cannot_establish_conflicting_terms() {
    let first = fixture();
    let second = fixture();
    let output = first.join("store");
    let inputs: [(&[u8], &[u8]); 2] = [
        (b"Synthetic statute first", b"Synthetic terms first"),
        (b"Synthetic statute second", b"Synthetic terms second"),
    ];
    write_inputs(&first, inputs[0].0, inputs[0].1);
    write_inputs(&second, inputs[1].0, inputs[1].1);
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let workers: Vec<_> = [first, second]
        .into_iter()
        .map(|dir| {
            let output = output.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                run(&dir, &output)
            })
        })
        .collect();
    let results: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(
        results
            .iter()
            .filter(|result| result.status.success())
            .count(),
        1
    );
    let store = SnapshotStore::open(&output).unwrap();
    let history = store.load_history().unwrap();
    assert_eq!(history.len(), 1);
    for (index, result) in results.iter().enumerate() {
        let (content, terms) = inputs[index];
        if result.status.success() {
            assert_eq!(store.read_cas_blob(&history[0]).unwrap(), content);
            assert_eq!(
                fs::read(store.cas_blob_path(Digest32::blake3(terms))).unwrap(),
                terms
            );
        } else {
            assert_eq!(result.status.code(), Some(7));
            assert!(String::from_utf8_lossy(&result.stdout).contains("FDCARE-REF-260"));
            assert!(!store.cas_blob_path(Digest32::blake3(content)).exists());
            assert!(!store.cas_blob_path(Digest32::blake3(terms)).exists());
        }
    }
}
