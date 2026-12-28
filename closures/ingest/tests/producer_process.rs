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

fn scratch(label: &str) -> PathBuf {
    let started_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let parent = repo_root().join("target/test-runs");
    fs::create_dir_all(&parent).unwrap();
    let dir = parent.join(format!("{label}-{}-{started_ns}", std::process::id()));
    fs::create_dir(&dir).expect("fresh test directory");
    dir
}

#[test]
fn capture_stamps_build_and_a_validly_resealed_producer_swap_is_refused() {
    let root = scratch("producer");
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

#[test]
fn week_one_verification_leaves_the_archive_unchanged_on_success_and_refusal() {
    let original = repo_root().join("data/snapshots/week1");
    let manifest = original.join("week1_manifest.jsonl");
    let raw = fs::read_to_string(&manifest).unwrap();
    let crossing = CrossingManifest::from_jsonl(&raw).unwrap();
    let producer = Digest32::blake3(b"fdcare-ingest:live-week1:v1");
    let root = scratch("verify-week-one");
    let refused = |output: std::process::Output, code: &str| {
        assert_eq!(output.status.code(), Some(8));
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains(code), "{err}");
    };
    let absent = root.join("absent");
    refused(verify(&absent, &manifest, Some(producer)), "FDCARE-REF-251");
    assert!(!absent.exists());

    // Only the archived manifest and its real blobs are needed. Neither a
    // successful read nor a refusal may initialize a writable snapshot store.
    for damaged in [false, true] {
        let store = root.join(if damaged { "damaged" } else { "intact" });
        let mut copies = Vec::new();
        for row in &crossing.manifests {
            if row.capture_status.is_missing() {
                continue;
            }
            let hex = row.cas_blake3.to_hex();
            let relative = Path::new("cas/blake3").join(&hex[..2]).join(hex);
            let mut bytes = fs::read(original.join(&relative)).unwrap();
            if damaged && copies.is_empty() {
                *bytes.first_mut().expect("nonempty week-one capture") ^= 1;
            }
            let path = store.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &bytes).unwrap();
            copies.push((path, bytes));
        }
        assert_eq!(copies.len(), 5);
        let file = store.join("week1_manifest.jsonl");
        fs::write(&file, &raw).unwrap();
        refused(verify(&store, &file, None), "FDCARE-REF-514");
        let output = verify(&store, &file, Some(producer));
        if damaged {
            refused(output, "FDCARE-REF-251");
        } else {
            assert!(output.status.success(), "{output:?}");
            let report = String::from_utf8(output.stdout).unwrap();
            assert!(report.contains(r#""total_rows":8,"verified_blobs":5,"missing_lanes":3"#));
        }
        assert_eq!(fs::read_dir(&store).unwrap().count(), 2);
        assert_eq!(fs::read_to_string(&file).unwrap(), raw);
        for (path, bytes) in copies {
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
    }
}
