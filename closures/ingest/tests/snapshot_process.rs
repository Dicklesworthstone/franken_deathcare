//! Real isolated executable captures; no in-process registry can hide restart bugs.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::{Digest32, Sha256};
use fdcare_core::rights::vintage::{OBSERVATION_HEADER, SourceManifest, capture_key};

fn run(root: &Path, inputs: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"))
        .args(["snapshot", "--root"])
        .arg(root)
        .arg("--config")
        .arg(inputs.join("config.toml"))
        .arg("--data")
        .arg(inputs.join("data.csv"))
        .arg("--terms")
        .arg(inputs.join("terms.txt"))
        .output()
        .unwrap()
}

#[test]
fn executable_retains_first_capture_after_restart_and_refuses_terms_drift() {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros();
    let dir = std::env::temp_dir().join(format!("fdc-ingest-process-{}-{now}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let root = dir.join("receipts");
    let terms = b"BLS public statistical data terms v1";
    let config = format!(
        "source_id = \"2.04\"\nresolver_lane = \"cpi-segd02\"\ndata_vintage = \"2026-11\"\nendpoint_url = \"https://api.bls.gov/publicAPI/v2/timeseries/data/\"\nrelease_available_lo_micros = {}\nexpected_terms_sha256 = \"{}\"\naggregate_only = true\npii_stripped = true\n",
        now - 1_000_000,
        Sha256::digest(terms).to_hex()
    );
    fs::write(dir.join("config.toml"), &config).unwrap();
    fs::write(dir.join("terms.txt"), terms).unwrap();
    let original = format!("{OBSERVATION_HEADER}\nq1,s1,cpi,US,30,301250000,observed\n");
    fs::write(dir.join("data.csv"), &original).unwrap();
    let result = run(&root, &dir);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).contains("\"is_first_capture\":true"));
    let key = capture_key("2.04", "cpi-segd02", "2026-11").to_hex();
    let first_path = root.join("first").join(format!("{key}.ref"));
    let first = fs::read_to_string(&first_path).unwrap();
    let manifest_bytes = fs::read(
        root.join("manifests")
            .join(format!("{}.jsonl", first.trim())),
    )
    .unwrap();
    assert_eq!(Digest32::blake3(&manifest_bytes).to_hex(), first.trim());
    let manifest = SourceManifest::decode_canonical(&manifest_bytes).unwrap();
    let shared = fdcare_core::rights::source_manifest::SourceManifest::from_json_line(
        std::str::from_utf8(&manifest_bytes).unwrap(),
    )
    .unwrap();
    assert_eq!(
        shared.wire_version,
        fdcare_core::rights::source_manifest::ManifestVersion::V2
    );
    assert_eq!(shared.canonical_digest(), manifest.digest().unwrap());
    assert!(matches!(shared.capture_status,
        fdcare_core::rights::source_manifest::CaptureStatus::OperatorProvided { byte_len }
        if byte_len == original.len() as u64));

    let held = fs::read(root.join("objects").join(manifest.content_digest.to_hex())).unwrap();
    assert_eq!(held, original.as_bytes());
    assert_eq!(manifest.verify_content(&held, terms).unwrap().len(), 1);
    fs::write(
        dir.join("data.csv"),
        original.replace("301250000", "401250000"),
    )
    .unwrap();
    let retry = run(&root, &dir);
    assert!(
        retry.status.success(),
        "{}",
        String::from_utf8_lossy(&retry.stderr)
    );
    assert!(String::from_utf8_lossy(&retry.stdout).contains("\"is_first_capture\":false"));
    assert_eq!(fs::read_to_string(&first_path).unwrap(), first);
    assert_ne!(
        fs::read_to_string(root.join("latest").join(format!("{key}.ref"))).unwrap(),
        first
    );
    let revised_terms = b"BLS revised terms v2";
    fs::write(dir.join("terms.txt"), revised_terms).unwrap();
    fs::write(
        dir.join("config.toml"),
        config.replace(
            &Sha256::digest(terms).to_hex(),
            &Sha256::digest(revised_terms).to_hex(),
        ),
    )
    .unwrap();
    let drift = run(&root, &dir);
    assert_eq!(drift.status.code(), Some(7));
    assert!(String::from_utf8_lossy(&drift.stderr).contains("FDCARE-REF-260"));
    assert!(!String::from_utf8_lossy(&drift.stderr).contains("BLS revised"));
    assert_eq!(fs::read_to_string(&first_path).unwrap(), first);
}
