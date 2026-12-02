//! Snapshot producer provenance survives process boundaries and rejects a re-sealed swap.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use fdcare_core::ids::Digest32;
use fdcare_ingest::producer::closure_digest;
use fdcare_ingest::snapshot::{CrossingManifest, run_fixture_snapshot_set};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn verify(root: &Path, manifest: &Path, expected: Option<Digest32>) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fdcare-ingest"));
    command
        .arg("verify")
        .arg("--manifest")
        .arg(manifest)
        .arg("--store")
        .arg(root)
        .arg("--sources")
        .arg(repo_root().join("registries/sources.toml"));
    if let Some(expected) = expected {
        command.arg("--expected-producer").arg(expected.to_hex());
    }
    command.output().unwrap()
}

#[test]
fn capture_stamps_build_and_a_validly_resealed_producer_swap_is_refused() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = repo_root()
        .join("target/test-runs")
        .join(format!("producer-{}-{nonce}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let (crossing, manifest) =
        run_fixture_snapshot_set(&root, &repo_root().join("registries/sources.toml"), false)
            .unwrap();
    assert_eq!(crossing.contract.producer, closure_digest());
    assert_ne!(
        crossing.contract.producer,
        Digest32::blake3(b"fdcare-ingest:fixture-day1:v1")
    );
    let accepted = verify(&root, &manifest, None);
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );

    // Recompute all ordinary crossing seals around the wrong producer: the only failure is
    // the independent expected-producer check, not malformed JSON or an accidental hash break.
    let swapped_digest = Digest32::blake3(b"independently-archived-older-build");
    let swapped = CrossingManifest::build(
        crossing.manifests,
        swapped_digest,
        crossing.contract.status,
    );
    let swapped_path = root.join("swapped-producer.jsonl");
    fs::write(&swapped_path, swapped.to_canonical_jsonl()).unwrap();
    let refused = verify(&root, &swapped_path, None);
    assert_eq!(refused.status.code(), Some(8));
    let diagnostics = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert!(diagnostics.contains("FDCARE-REF-514"));

    // Explicitly selecting an independently known historical producer verifies integrity
    // without rewriting the archive or making it a current-build admission.
    let archived = verify(&root, &swapped_path, Some(swapped_digest));
    assert!(
        archived.status.success(),
        "{}",
        String::from_utf8_lossy(&archived.stderr)
    );
    assert_eq!(
        fs::read_to_string(&swapped_path).unwrap(),
        swapped.to_canonical_jsonl()
    );
}
