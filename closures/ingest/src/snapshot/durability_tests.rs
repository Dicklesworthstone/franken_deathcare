//! Real-filesystem regressions for the common native snapshot commit path.

use super::*;
use fdcare_core::rights::source_manifest::ManifestVersion;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;

static TEST_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn store(label: &str) -> SnapshotStore {
    let base = std::env::var_os("BUILD_SSD")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-scratch"));
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    SnapshotStore::open(base.join(format!(
        "snapshot-durability-{label}-{}-{stamp}-{sequence}", std::process::id(),
    ))).unwrap()
}

fn manifest(index: i64, payload: &[u8]) -> SourceManifest {
    let terms = b"unchanged synthetic source terms";
    SourceManifest {
        wire_version: ManifestVersion::V2,
        resolver: None,
        source_id: "2.04".into(),
        tape_lane: "cpi-segd02".into(),
        domain: "prices-labour".into(),
        lane: LicenceLane::CoreT0T1,
        pull_date_utc: CivilDate::new(2026, 12, 5).unwrap(),
        fetched: DcInstant::from_micros(1_796_428_800_000_000 + index * 1_000_000),
        data_vintage: format!("synthetic-release-{index}"),
        pop_vintage: None,
        cas_blake3: Digest32::blake3(payload),
        content_sha256: sha256_bytes(payload),
        terms_sha256: sha256_bytes(terms),
        rights: SourceRights::public_core(
            Digest32::blake3(b"synthetic snapshot lineage"), Digest32::blake3(terms),
        ),
        edition: None,
        access: AccessState::BulkDownload,
        acquisition: None,
        pii_stripped_attestation: Some(Digest32::blake3(b"synthetic aggregate only")),
        freshness: FreshnessState::Current,
        capture_status: CaptureStatus::Fixture {
            fixture_id: "snapshot-durability".into(),
            byte_len: payload.len() as u64,
        },
    }
}

fn admit(store: &SnapshotStore, record: &SourceManifest, bytes: &[u8]) {
    assert_eq!(
        store.admit_snapshot(record, Some(bytes), None, false).unwrap(),
        record.canonical_digest(),
    );
}

fn write_file(path: &Path, bytes: &[u8]) {
    snapshot_directory(path.parent().unwrap(), true).unwrap();
    fs::write(path, bytes).unwrap();
}

fn assert_not_published(store: &SnapshotStore, record: &SourceManifest) {
    assert!(!store.cas_blob_path(record.cas_blake3).exists());
    assert!(!store.manifest_file_path(&record.source_id, record.canonical_digest()).exists());
}

#[test]
fn exact_orphan_objects_recover_but_completed_captures_remain_immutable() {
    for initial_history in [false, true] {
        for manifest_published in [false, true] {
            let store = store("orphan-recovery");
            let previous = if initial_history {
                admit(&store, &manifest(0, b"original"), b"original");
                fs::read(store.history_log_path()).unwrap()
            } else {
                Vec::new()
            };
            let payload = b"recovered observation";
            let record = manifest(1, payload);
            let cas_path = store.cas_blob_path(record.cas_blake3);
            snapshot_directory(cas_path.parent().unwrap(), true).unwrap();
            aggregate::publish_immutable(store.root(), &cas_path, payload, payload.len()).unwrap();
            let manifest_path = store.manifest_file_path(&record.source_id, record.canonical_digest());
            let line = format!("{}\n", record.to_canonical_json());
            if manifest_published {
                snapshot_directory(manifest_path.parent().unwrap(), true).unwrap();
                aggregate::publish_immutable(
                    store.root(), &manifest_path, line.as_bytes(), MAX_SNAPSHOT_MANIFEST_BYTES,
                ).unwrap();
            }
            // These are the real on-disk states after an interruption between
            // object publication and the atomic history commit.
            assert_eq!(store.load_history().unwrap().len(), usize::from(initial_history));
            let reopened = SnapshotStore::open(store.root()).unwrap();
            admit(&reopened, &record, payload);
            let expected = [previous.as_slice(), line.as_bytes()].concat();
            assert_eq!(fs::read(store.history_log_path()).unwrap(), expected);
            assert_eq!(fs::read(&cas_path).unwrap(), payload);
            assert_eq!(fs::read(&manifest_path).unwrap(), line.as_bytes());
            assert_eq!(
                reopened.admit_snapshot(&record, Some(payload), None, false).unwrap_err().code_num,
                251,
            );
            assert_eq!(fs::read(store.history_log_path()).unwrap(), expected);
            assert_eq!(reopened.load_history().unwrap().len(), usize::from(initial_history) + 1);
        }
    }
}

#[test]
fn partial_or_conflicting_final_objects_are_never_overwritten() {
    for object in ["partial-cas", "conflicting-cas", "partial-manifest", "conflicting-manifest"] {
        let store = store(object);
        admit(&store, &manifest(0, b"original"), b"original");
        let previous = fs::read(store.history_log_path()).unwrap();
        let payload = b"new observation";
        let record = manifest(1, payload);
        let path = if object.ends_with("-cas") {
            store.cas_blob_path(record.cas_blake3)
        } else {
            store.manifest_file_path(&record.source_id, record.canonical_digest())
        };
        let poisoned = if object.starts_with("partial-") {
            b"{".as_slice()
        } else {
            b"conflicting immutable object".as_slice()
        };
        write_file(&path, poisoned);
        assert_eq!(
            store.admit_snapshot(&record, Some(payload), None, false).unwrap_err().code_num,
            251,
            "{object}",
        );
        assert_eq!(fs::read(&path).unwrap(), poisoned, "{object}");
        assert_eq!(fs::read(store.history_log_path()).unwrap(), previous, "{object}");
        assert_eq!(store.load_history().unwrap().len(), 1);
        assert_eq!(store.read_cas_blob(&manifest(0, b"original")).unwrap(), b"original");
    }
}

#[test]
fn malformed_or_oversized_history_refuses_before_new_objects() {
    for mutation in ["truncated", "blank", "whitespace", "duplicate", "crlf", "utf8", "oversized"] {
        let store = store(mutation);
        admit(&store, &manifest(0, b"original"), b"original");
        let path = store.history_log_path();
        let original = fs::read(&path).unwrap();
        let damaged = match mutation {
            "truncated" => original[..original.len() - 1].to_vec(),
            "blank" => [original.as_slice(), b"\n"].concat(),
            "whitespace" => [b" ", original.as_slice()].concat(),
            "duplicate" => [original.as_slice(), original.as_slice()].concat(),
            "crlf" => [&original[..original.len() - 1], b"\r\n"].concat(),
            "utf8" => vec![0xff, b'\n'],
            "oversized" => original,
            _ => unreachable!(),
        };
        fs::write(&path, &damaged).unwrap();
        if mutation == "oversized" {
            fs::OpenOptions::new().write(true).open(&path).unwrap()
                .set_len(MAX_SNAPSHOT_HISTORY_BYTES as u64 + 1).unwrap();
        }
        let before = fs::read(&path).unwrap();
        let payload = b"must not be published";
        let record = manifest(1, payload);
        assert_eq!(store.load_history().unwrap_err().code_num, 251, "{mutation}");
        assert_eq!(
            store.admit_snapshot(&record, Some(payload), None, false).unwrap_err().code_num,
            251,
            "{mutation}",
        );
        assert_eq!(fs::read(&path).unwrap(), before, "{mutation}");
        assert_not_published(&store, &record);
    }
}

#[test]
fn tampered_retained_manifest_or_rewritten_history_blocks_publication() {
    for mutation in ["manifest", "history", "missing-manifest", "clock", "terms", "capture-key"] {
        let store = store(mutation);
        let first = manifest(0, b"original");
        let second = manifest(1, b"second observation");
        admit(&store, &first, b"original");
        admit(&store, &second, b"second observation");
        let first_path = store.manifest_file_path(&first.source_id, first.canonical_digest());
        match mutation {
            "manifest" => fs::write(&first_path, b"damaged retained manifest").unwrap(),
            "missing-manifest" => {
                fs::rename(&first_path, store.root().join("retained-manifest-backup")).unwrap();
            }
            _ => {
                let mut changed_first = first.clone();
                let mut changed_second = second.clone();
                match mutation {
                    "history" => changed_first.data_vintage.push_str("-rewritten"),
                    "clock" => changed_first.fetched = DcInstant::from_micros(second.fetched.as_micros() + 1),
                    "terms" => changed_first.terms_sha256 = sha256_bytes(b"rewritten terms"),
                    "capture-key" => changed_second.data_vintage = first.data_vintage.clone(),
                    _ => unreachable!(),
                }
                fs::write(store.history_log_path(), format!(
                    "{}\n{}\n", changed_first.to_canonical_json(), changed_second.to_canonical_json(),
                )).unwrap();
            }
        }
        let before = fs::read(store.history_log_path()).unwrap();
        let payload = b"new source bytes must remain absent";
        let next = manifest(2, payload);
        assert_eq!(
            store.admit_snapshot(&next, Some(payload), None, false).unwrap_err().code_num,
            251,
            "{mutation}",
        );
        assert_eq!(fs::read(store.history_log_path()).unwrap(), before, "{mutation}");
        assert_not_published(&store, &next);
    }
}

#[test]
fn history_directory_is_not_treated_as_an_empty_history() {
    let store = store("history-directory");
    fs::create_dir(store.history_log_path()).unwrap();
    let payload = b"must not be published";
    let record = manifest(0, payload);
    assert_eq!(store.load_history().unwrap_err().code_num, 251);
    assert_eq!(
        store.admit_snapshot(&record, Some(payload), None, false).unwrap_err().code_num,
        251,
    );
    assert!(store.history_log_path().is_dir());
    assert_not_published(&store, &record);
}

#[cfg(unix)]
#[test]
fn history_symlink_is_refused_without_changing_its_target() {
    let store = store("history-symlink");
    admit(&store, &manifest(0, b"original"), b"original");
    let target = store.root().join("original-history.jsonl");
    fs::rename(store.history_log_path(), &target).unwrap();
    std::os::unix::fs::symlink(&target, store.history_log_path()).unwrap();
    let before = fs::read(&target).unwrap();
    let payload = b"must not be published";
    let record = manifest(1, payload);
    assert_eq!(store.load_history().unwrap_err().code_num, 251);
    assert_eq!(
        store.admit_snapshot(&record, Some(payload), None, false).unwrap_err().code_num,
        251,
    );
    assert_eq!(fs::read(&target).unwrap(), before);
    assert!(fs::symlink_metadata(store.history_log_path()).unwrap().file_type().is_symlink());
    assert_not_published(&store, &record);
}

#[test]
fn backdating_checks_the_last_matching_source_and_lane() {
    let store = store("lane-clock");
    let first = manifest(0, b"first lane observation");
    admit(&store, &first, b"first lane observation");
    let mut other_lane = manifest(1, b"other lane observation");
    other_lane.tape_lane = "other-public-lane".into();
    other_lane.fetched = DcInstant::from_micros(first.fetched.as_micros() - 100);
    admit(&store, &other_lane, b"other lane observation");
    let mut other_source = manifest(2, b"other source observation");
    other_source.source_id = "7.02".into();
    admit(&store, &other_source, b"other source observation");
    let before = fs::read(store.history_log_path()).unwrap();
    let payload = b"backdated observation";
    let mut backdated = manifest(3, payload);
    backdated.fetched = DcInstant::from_micros(first.fetched.as_micros() - 1);
    assert_eq!(
        store.admit_snapshot(&backdated, Some(payload), None, false).unwrap_err().code_num,
        221,
    );
    assert_eq!(fs::read(store.history_log_path()).unwrap(), before);
    assert_not_published(&store, &backdated);
    // Other sources and lanes do not impose a global clock. Equal timestamps
    // on this source/lane remain valid for a distinct release.
    backdated.fetched = first.fetched;
    admit(&store, &backdated, payload);
    assert_eq!(store.load_history().unwrap().len(), 4);
}

#[test]
fn archived_v1_history_keeps_its_original_bytes_and_digest() {
    let store = store("archived-v1");
    let archive = include_str!("../../../../data/snapshots/week1/snapshot_history.jsonl");
    let line = archive.lines().next().unwrap();
    let old = SourceManifest::from_json_line(line).unwrap();
    assert_eq!(old.wire_version, ManifestVersion::V1);
    assert_eq!(old.canonical_digest(), Digest32::blake3(line.as_bytes()));
    let retained = format!("{line}\n");
    let old_path = store.manifest_file_path(&old.source_id, old.canonical_digest());
    write_file(&old_path, retained.as_bytes());
    fs::write(store.history_log_path(), retained.as_bytes()).unwrap();
    let payload = b"current format observation";
    let current = manifest(1, payload);
    admit(&store, &current, payload);
    let expected = format!("{retained}{}\n", current.to_canonical_json());
    assert_eq!(fs::read(store.history_log_path()).unwrap(), expected.as_bytes());
    assert_eq!(fs::read(&old_path).unwrap(), retained.as_bytes());
    let history = store.load_history().unwrap();
    assert_eq!(history, vec![old, current]);
    assert_eq!(history[0].canonical_digest(), Digest32::blake3(line.as_bytes()));
}

#[test]
fn readers_only_observe_complete_histories_with_replayable_objects() {
    let store = store("atomic-reader");
    admit(&store, &manifest(0, b"initial"), b"initial");
    let done = AtomicBool::new(false);
    let (observed_tx, observed_rx) = mpsc::channel();
    let (proceed_tx, proceed_rx) = mpsc::channel();
    std::thread::scope(|scope| {
        let reader_store = &store;
        let reader_done = &done;
        let reader = scope.spawn(move || {
            assert_eq!(reader_store.load_history().unwrap().len(), 1);
            observed_tx.send(1).unwrap();
            if !proceed_rx.recv().unwrap_or(false) {
                return 0;
            }
            let mut observations = 0;
            while !reader_done.load(Ordering::Acquire) {
                let history = reader_store.load_history().unwrap();
                assert!(!history.is_empty());
                let count = history.len();
                for row in history {
                    let bytes = fs::read(reader_store.manifest_file_path(
                        &row.source_id, row.canonical_digest(),
                    )).unwrap();
                    assert_eq!(bytes, format!("{}\n", row.to_canonical_json()).as_bytes());
                    guard_content_digest(&row, &reader_store.read_cas_blob(&row).unwrap()).unwrap();
                }
                if observations == 0 {
                    assert_eq!(count, 2);
                    observed_tx.send(count).unwrap();
                }
                observations += 1;
                std::thread::yield_now();
            }
            observations
        });
        assert_eq!(observed_rx.recv().unwrap(), 1);
        let first_payload = b"synthetic observation 1";
        let first = store.admit_snapshot(&manifest(1, first_payload), Some(first_payload), None, false);
        proceed_tx.send(first.is_ok()).unwrap();
        first.unwrap();
        assert_eq!(observed_rx.recv().unwrap(), 2);
        let result = (2..=16).try_for_each(|index| {
            let payload = format!("synthetic observation {index}");
            store.admit_snapshot(&manifest(index, payload.as_bytes()), Some(payload.as_bytes()), None, false)?;
            Ok::<(), SnapshotRefusal>(())
        });
        done.store(true, Ordering::Release);
        result.unwrap();
        assert!(reader.join().unwrap() > 0);
    });
    assert_eq!(store.load_history().unwrap().len(), 17);
}
