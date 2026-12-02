//! Independent producer-binding checks for the ingest source closure.

use std::path::{Path, PathBuf};

use fdcare_core::ids::Digest32;
use xtask::stack::{compute_ingest_closure_digest, verify_ingest_crossing_producer};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn actual_source_closure_has_a_deterministic_nonempty_fingerprint() {
    let first = compute_ingest_closure_digest(&repo_root()).unwrap();
    assert_eq!(first, compute_ingest_closure_digest(&repo_root()).unwrap());
    assert_ne!(first, Digest32::blake3(b"fdcare-ingest:live-week1:v1"));
    assert_ne!(first, Digest32::blake3(b"fdcare-ingest:fixture-day1:v1"));
}

#[test]
fn absent_source_closure_is_an_error_instead_of_an_empty_digest() {
    let error =
        compute_ingest_closure_digest(&repo_root().join("no-such-source-tree")).unwrap_err();
    assert_eq!(error.code, "FDCARE-REF-513");
}

#[test]
fn binding_checks_accept_matching_and_reject_swapped_missing_or_malformed_producer() {
    let expected = Digest32::blake3(b"independently-selected-closure");
    let header = format!(
        "{{\"format\":\"FMT-CROSS-1\",\"contract\":{{\"producer\":\"{}\"}}}}\n",
        expected.to_hex()
    );
    verify_ingest_crossing_producer(&header, expected).unwrap();
    let error = verify_ingest_crossing_producer(&header, Digest32::blake3(b"swapped")).unwrap_err();
    assert_eq!((error.code, error.exit_code), ("FDCARE-REF-514", 8));
    for bad in [
        "",
        "[]",
        "{\"format\":\"FMT-CROSS-1\"}",
        "{\"format\":\"FMT-CROSS-1\",\"contract\":{}}",
        "{\"format\":\"FMT-CROSS-1\",\"contract\":{\"producer\":\"broken\"}}",
    ] {
        assert_eq!(
            verify_ingest_crossing_producer(bad, expected)
                .unwrap_err()
                .code,
            "FDCARE-REF-514"
        );
    }
}

#[test]
fn committed_historical_crossing_remains_verifiable_only_under_its_archived_pin() {
    let historical =
        std::fs::read_to_string(repo_root().join("data/snapshots/week1/week1_manifest.jsonl"))
            .unwrap();
    let archived = Digest32::blake3(b"fdcare-ingest:live-week1:v1");
    verify_ingest_crossing_producer(&historical, archived).unwrap();
    let current = compute_ingest_closure_digest(&repo_root()).unwrap();
    assert_eq!(
        verify_ingest_crossing_producer(&historical, current)
            .unwrap_err()
            .code,
        "FDCARE-REF-514"
    );
}
