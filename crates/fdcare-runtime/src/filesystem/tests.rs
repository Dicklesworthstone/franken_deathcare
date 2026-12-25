use std::process::Command;

use fdcare_core::ids::{CaseId, OperatorId, RoleId, SiteId, TenantDecedentKey, WorldInstance};
use fdcare_core::time::DcInstant;
use fdcare_ledger::cas::{
    CAS_CHUNK_SIZE, CasObject, MetadataContract, put_cas_chunked, put_cas_chunked_with_size,
    read_cas_verified,
};
use fdcare_ledger::ledger::{
    AppendRequest, CommitSequencer, LedgerWriter, OperationId, PlannedCellWrite, RecordKind,
    RecordTime, SequencedOperationRequest, WitnessedState,
};
use fdcare_ledger::registers::RegisterLedgerEngine;
use fdcare_world::registers::{CaseChannel, CaseEvent, ProviderCaseId, RegisterPayload};

use super::*;

static NEXT_TEST: AtomicU64 = AtomicU64::new(1);

fn root(label: &str) -> PathBuf {
    loop {
        let serial = NEXT_TEST.fetch_add(1, Ordering::Relaxed);
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("crates directory")
            .parent()
            .expect("workspace directory")
            .join("target/test-logs/filesystem")
            .join(format!("{label}-{}-{serial}", std::process::id()));
        // Evidence is deliberately retained. A later process may reuse a PID.
        if !path.exists() {
            return path;
        }
    }
}

#[test]
fn independent_partitions_can_provision_shared_ancestors_concurrently() {
    let base = root("concurrent-provision").join("shared/nested/base");
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(8));
    let workers: Vec<_> = (0..8)
        .map(|index| {
            let base = base.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                let identity = identity(&format!("instance-{index}"), "tenant-test");
                let store = FilesystemStore::create(&base, identity.clone(), keys())
                    .expect("concurrent partition provision");
                assert_eq!(store.identity(), &identity);
                store.partition_path().to_owned()
            })
        })
        .collect();
    let partitions: BTreeSet<_> = workers
        .into_iter()
        .map(|worker| worker.join().expect("provision worker"))
        .collect();
    assert_eq!(partitions.len(), 8);
}

fn identity(instance: &str, tenant: &str) -> StoreIdentity {
    StoreIdentity::new(
        WorldRef::new(
            WorldKind::Sim,
            WorldInstance::mint(instance).expect("instance"),
        ),
        TenantId::mint(tenant).expect("tenant"),
    )
}

fn test_identity() -> StoreIdentity {
    identity("filesystem-test", "tenant-test")
}

fn keys() -> BTreeMap<CellId, CellMacKey> {
    (1..=15)
        .map(|tag| {
            let cell = CellId::from_tag(tag).expect("public cell");
            // Explicit test key fixtures enter through the same provisioning API.
            // Production storage never derives a key from a test seed.
            (cell, CellMacKey::from_bytes([0x40 + tag; 32]))
        })
        .collect()
}

fn request(body: &[u8]) -> AppendRequest {
    AppendRequest {
        world: WorldKind::Sim,
        kind: RecordKind::ClaimCommit,
        body_bytes: body.to_vec(),
        deps: Vec::new(),
        recorded: RecordTime::new(1_000_000, "filesystem_test", 0).expect("time"),
        metadata: MetadataContract::non_personal(),
        expected_seq: None,
    }
}

fn provision(label: &str) -> (PathBuf, FilesystemStore) {
    let base = root(label);
    let store = FilesystemStore::create(&base, test_identity(), keys()).expect("provision");
    (base, store)
}

fn append(store: &mut FilesystemStore, body: &[u8]) -> Digest32 {
    let mut writer = LedgerWriter::open(
        store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    )
    .expect("writer");
    let committed = writer
        .append(store, request(body), &mut NoopTraceSink)
        .expect("commit");
    writer.close(store).expect("close");
    committed.digest
}

fn snapshot(path: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).expect("directory") {
            let entry = entry.expect("entry");
            let path = entry.path();
            if entry.file_type().expect("type").is_dir() {
                visit(&path, out);
            } else {
                out.insert(path.clone(), fs::read(path).expect("file"));
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(path, &mut files);
    files
}

#[test]
fn commits_survive_reopen_and_read_only_access_writes_nothing() {
    let (base, mut store) = provision("reopen");
    let first = append(&mut store, b"forecast-body-one");
    let second = append(&mut store, b"forecast-body-two");
    let partition = store.partition_path().to_owned();
    drop(store);
    let before = snapshot(&base);
    let mut reader_store =
        FilesystemStore::open_read_only(&base, test_identity(), keys()).expect("read-only");
    assert!(reader_store.is_read_only());
    assert_eq!(reader_store.identity(), &test_identity());
    assert_eq!(reader_store.partition_path(), partition);
    let records = LedgerReader::new(WorldKind::Sim)
        .read_committed_records(&mut reader_store, CellId::Forecast, &mut NoopTraceSink)
        .expect("authenticated records");
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].seq, 0);
    assert_eq!(records[1].seq, 1);
    assert_eq!(records[1].prev, first);
    assert_eq!(
        reader_store
            .read_committed_head(WorldKind::Sim, CellId::Forecast)
            .expect("head")
            .expect("committed")
            .digest,
        second
    );
    assert!(
        LedgerWriter::open(
            &mut reader_store,
            WorldKind::Sim,
            CellId::Forecast,
            1,
            &mut NoopTraceSink
        )
        .is_err()
    );
    assert!(
        reader_store
            .fsync_cas(WorldKind::Sim, records[0].body)
            .is_err()
    );
    assert!(
        reader_store
            .fsync_dir(WorldKind::Sim, CellId::Forecast)
            .is_err()
    );
    assert!(
        reader_store
            .put_cas_object(WorldKind::Sim, compute_cas_digest(b"x"), b"x")
            .is_err()
    );
    assert_eq!(snapshot(&base), before);
}

#[test]
fn open_never_provisions_missing_or_unconfigured_storage() {
    let base = root("missing");
    assert!(!base.exists());
    assert!(FilesystemStore::open_read_only(&base, test_identity(), keys()).is_err());
    assert!(FilesystemStore::open_read_write(&base, test_identity(), keys()).is_err());
    assert!(!base.exists());
    assert!(FilesystemStore::create(&base, test_identity(), BTreeMap::new()).is_err());
    assert!(!base.exists());

    let (_base, store) = provision("key-authentication");
    let parent = store.partition_path().parent().expect("base");
    let before = snapshot(parent);
    let mut wrong = keys();
    wrong.insert(CellId::Forecast, CellMacKey::from_bytes([0x72; 32]));
    assert!(FilesystemStore::open_read_only(parent, test_identity(), wrong).is_err());
    let mut missing = keys();
    missing.remove(&CellId::Forecast);
    assert!(FilesystemStore::open_read_only(parent, test_identity(), missing).is_err());
    assert!(FilesystemStore::create(parent, test_identity(), keys()).is_err());
    assert_eq!(snapshot(parent), before);
}

#[test]
fn full_world_instance_and_tenant_isolate_storage_and_authentication() {
    let base = root("scope");
    let identities = [
        identity("instance-one", "tenant-one"),
        identity("instance-two", "tenant-one"),
        identity("instance-one", "tenant-two"),
    ];
    let mut partitions = BTreeSet::new();
    let mut effective_keys = BTreeSet::new();
    for (index, identity) in identities.iter().enumerate() {
        let mut store =
            FilesystemStore::create(&base, identity.clone(), keys()).expect("partition");
        append(&mut store, format!("opaque-observation-{index}").as_bytes());
        partitions.insert(store.partition_path().to_owned());
        effective_keys.insert(
            *store
                .cell_mac_key(WorldKind::Sim, CellId::Forecast)
                .expect("key")
                .as_bytes(),
        );
        assert_eq!(
            store
                .read_committed_head(WorldKind::Sim, CellId::Forecast)
                .expect("head")
                .expect("present")
                .seq,
            0
        );
        assert_eq!(
            store
                .read_cas_object(WorldKind::Shadow, compute_cas_digest(b"x"))
                .expect_err("cross-world")
                .code(),
            244
        );
    }
    assert_eq!(partitions.len(), 3);
    assert_eq!(effective_keys.len(), 3);

    // A valid head from one partition cannot authenticate in another even when
    // the caller originally supplied identical operator key material.
    let source = base
        .join(identities[0].partition_name())
        .join("cells/forecast/head");
    let target = base
        .join(identities[1].partition_name())
        .join("cells/forecast/head");
    fs::copy(source, target).expect("plant transplanted head");
    assert_eq!(
        FilesystemStore::open_read_only(&base, identities[1].clone(), keys())
            .expect_err("transplant")
            .code(),
        235,
    );
}

#[test]
fn real_and_replay_write_guards_run_before_filesystem_mutation() {
    for (world, code) in [(WorldKind::Real, 325), (WorldKind::Replay, 329)] {
        let base = root("closed-world");
        let identity = StoreIdentity::new(
            WorldRef::new(world, WorldInstance::mint("closed").expect("instance")),
            TenantId::mint("tenant-test").expect("tenant"),
        );
        let error = FilesystemStore::create(&base, identity.clone(), keys()).expect_err("closed");
        assert_eq!(error.code(), code);
        assert_eq!(error.exit_code(), 7);
        assert!(FilesystemStore::open_read_write(&base, identity.clone(), keys()).is_err());
        if world == WorldKind::Real {
            assert_eq!(
                FilesystemStore::open_read_only(&base, identity, keys())
                    .expect_err("Real closed even for read")
                    .code(),
                325
            );
        }
        assert!(!base.exists());
    }
}

#[test]
fn independently_opened_handles_contend_on_the_os_cell_lock() {
    let (base, mut first) = provision("two-handles");
    let mut second =
        FilesystemStore::open_read_write(&base, test_identity(), keys()).expect("second");
    let lease = first
        .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
        .expect("first lease");
    assert_eq!(
        second
            .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
            .expect_err("same epoch locked")
            .code(),
        231
    );
    assert_eq!(
        second
            .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 2)
            .expect_err("different epoch still locked")
            .code(),
        231
    );
    assert!(second.release_writer_lease(lease).is_err());
    assert!(first.is_writer_lease_active(lease));
    let other = second
        .acquire_writer_lease(WorldKind::Sim, CellId::Tape, 1)
        .expect("independent cell");
    second.release_writer_lease(other).expect("release tape");
    drop(first);
    let lease = second
        .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
        .expect("drop released OS lease");
    second.release_writer_lease(lease).expect("release");
    assert!(!second.is_writer_lease_active(lease));
    assert!(second.release_writer_lease(lease).is_err());
}

#[test]
fn read_only_snapshot_locks_exclude_epoch_changes_without_creating_files() {
    let (base, mut writer_store) = provision("read-snapshot-lock");
    let lease = writer_store
        .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
        .expect("writer lease");
    let before = snapshot(&base);
    assert_eq!(
        FilesystemStore::open_read_only(&base, test_identity(), keys())
            .expect_err("busy writer")
            .code(),
        231
    );
    writer_store
        .release_writer_lease(lease)
        .expect("release writer");
    let reader = FilesystemStore::open_read_only(&base, test_identity(), keys())
        .expect("stable read snapshot");
    assert_eq!(
        writer_store
            .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
            .expect_err("read snapshot holds shared lease")
            .code(),
        231
    );
    let second_reader =
        FilesystemStore::open_read_only(&base, test_identity(), keys()).expect("readers coexist");
    assert_eq!(snapshot(&base), before);
    drop(reader);
    drop(second_reader);
    let lease = writer_store
        .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
        .expect("readers dropped");
    writer_store.release_writer_lease(lease).expect("release");
}

/// Invoked as an exact test in a fresh process by the test below. Without the
/// parent fixture this test does not open any store or infer production authority.
#[test]
fn writer_lock_subprocess_probe() {
    let Some(base) = std::env::var_os("FDCARE_FILESYSTEM_TEST_ROOT") else {
        return;
    };
    let expect_locked = std::env::var_os("FDCARE_FILESYSTEM_EXPECT_LOCKED").is_some();
    let mut store = FilesystemStore::open_read_write(Path::new(&base), test_identity(), keys())
        .expect("child opens same partition");
    let result = store.acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1);
    if expect_locked {
        assert_eq!(
            result.expect_err("parent process holds OS lease").code(),
            231
        );
    } else {
        store
            .release_writer_lease(result.expect("lease available after parent drop"))
            .expect("release");
    }
}

fn subprocess_probe(base: &Path, locked: bool) {
    let mut command = Command::new(std::env::current_exe().expect("test executable"));
    command
        .args([
            "--exact",
            "filesystem::tests::writer_lock_subprocess_probe",
            "--nocapture",
        ])
        .env("FDCARE_FILESYSTEM_TEST_ROOT", base)
        .env_remove("FDCARE_FILESYSTEM_EXPECT_LOCKED");
    if locked {
        command.env("FDCARE_FILESYSTEM_EXPECT_LOCKED", "1");
    }
    let output = command.output().expect("start independent process");
    assert!(
        output.status.success(),
        "child lock assertion failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "exact subprocess probe must actually run"
    );
}

#[test]
fn writer_lease_is_fenced_across_processes_and_released_on_drop() {
    let (base, mut store) = provision("process-lock");
    store
        .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
        .expect("lease");
    subprocess_probe(&base, true);
    drop(store);
    subprocess_probe(&base, false);
}

#[test]
fn reopening_recovers_only_uncommitted_tail_and_continues_sequence() {
    let (base, mut store) = provision("tail");
    append(&mut store, b"acknowledged-zero");
    append(&mut store, b"acknowledged-one");
    let segment = store.segment_path(CellId::Forecast, 1, 0);
    let committed = fs::read(&segment).expect("segment");
    let lease = store
        .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
        .expect("lease");
    store
        .append_segment_bytes(
            WorldKind::Sim,
            CellId::Forecast,
            1,
            b"incomplete-frame-tail",
        )
        .expect("unacknowledged tail");
    store
        .fsync_segment(WorldKind::Sim, CellId::Forecast, 1)
        .expect("tail barrier");
    store.release_writer_lease(lease).expect("release");
    drop(store);
    let mut reopened =
        FilesystemStore::open_read_write(&base, test_identity(), keys()).expect("restart");
    let recovery = reopened
        .recover(CellId::Forecast, 1, &mut NoopTraceSink)
        .expect("recover");
    assert_eq!(recovery.record_count, 2);
    assert_eq!(
        recovery.abandoned_tail_bytes,
        b"incomplete-frame-tail".len()
    );
    assert_eq!(
        fs::read(segment).expect("preserved committed prefix"),
        committed
    );
    append(&mut reopened, b"acknowledged-two");
    assert_eq!(
        reopened
            .read_committed_head(WorldKind::Sim, CellId::Forecast)
            .expect("head")
            .expect("present")
            .seq,
        2
    );
}

#[test]
fn corrupt_committed_prefix_is_quarantined_without_repair() {
    let (base, mut store) = provision("prefix");
    append(&mut store, b"acknowledged-prefix");
    let segment = store.segment_path(CellId::Forecast, 1, 0);
    drop(store);
    let mut damaged = fs::read(&segment).expect("segment");
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    fs::write(&segment, &damaged).expect("plant CRC corruption");
    let mut reopened =
        FilesystemStore::open_read_write(&base, test_identity(), keys()).expect("open");
    assert_eq!(
        LedgerWriter::open(
            &mut reopened,
            WorldKind::Sim,
            CellId::Forecast,
            1,
            &mut NoopTraceSink
        )
        .expect_err("committed corruption")
        .code(),
        235
    );
    assert_eq!(fs::read(&segment).expect("preserved evidence"), damaged);
    assert!(
        reopened
            .quarantine_info(WorldKind::Sim, CellId::Forecast)
            .is_some()
    );
    drop(reopened);
    let reopened = FilesystemStore::open_read_only(&base, test_identity(), keys())
        .expect("read quarantined metadata");
    assert!(
        reopened
            .quarantine_info(WorldKind::Sim, CellId::Forecast)
            .is_some()
    );
}

#[test]
fn missing_truncated_or_forged_head_never_becomes_empty_store() {
    for variant in 0..3 {
        let (base, mut store) = provision("head-corruption");
        append(&mut store, b"acknowledged-head");
        let segment = store.segment_path(CellId::Forecast, 1, 0);
        let expected = fs::read(&segment).expect("prefix");
        let head = store.cell_path(CellId::Forecast).join("head");
        drop(store);
        match variant {
            0 => fs::rename(&head, head.with_extension("preserved"))
                .expect("plant missing head without deleting evidence"),
            1 => fs::write(&head, b"FDM").expect("plant torn head"),
            _ => {
                let mut bytes = fs::read(&head).expect("head");
                let last = bytes.len() - 1;
                bytes[last] ^= 1;
                fs::write(&head, bytes).expect("plant forged MAC");
            }
        }
        let before = snapshot(&base);
        assert_eq!(
            FilesystemStore::open_read_write(&base, test_identity(), keys())
                .expect_err("head corruption")
                .code(),
            235
        );
        assert_eq!(
            FilesystemStore::open_read_only(&base, test_identity(), keys())
                .expect_err("read must not hide missing head")
                .code(),
            235
        );
        assert_eq!(snapshot(&base), before);
        assert_eq!(
            fs::read(segment).expect("acknowledged bytes retained"),
            expected
        );
    }
}

#[test]
fn missing_committed_cas_body_preserves_acknowledged_prefix() {
    let (base, mut store) = provision("missing-cas");
    let body = b"acknowledged-cas";
    append(&mut store, body);
    let segment = store.segment_path(CellId::Forecast, 1, 0);
    let prefix = fs::read(&segment).expect("prefix");
    let cas = store.cas_path(compute_cas_digest(body));
    fs::rename(&cas, cas.with_extension("preserved")).expect("plant missing CAS");
    drop(store);
    let mut reopened =
        FilesystemStore::open_read_write(&base, test_identity(), keys()).expect("reopen");
    assert_eq!(
        reopened
            .recover(CellId::Forecast, 1, &mut NoopTraceSink)
            .expect_err("missing durable body")
            .code(),
        235
    );
    assert_eq!(fs::read(segment).expect("prefix preserved"), prefix);
}

#[test]
fn read_only_corruption_diagnostics_do_not_persist_quarantine() {
    let (base, mut store) = provision("readonly-corruption");
    append(&mut store, b"readonly-corrupt-prefix");
    let segment = store.segment_path(CellId::Forecast, 1, 0);
    drop(store);
    let bytes = fs::read(&segment).expect("segment");
    fs::write(&segment, &bytes[..bytes.len() - 1]).expect("plant committed truncation");
    let before = snapshot(&base);
    let mut reader = FilesystemStore::open_read_only(&base, test_identity(), keys()).expect("open");
    assert_eq!(
        LedgerReader::new(WorldKind::Sim)
            .read_committed_records(&mut reader, CellId::Forecast, &mut NoopTraceSink)
            .expect_err("truncated prefix")
            .code(),
        235
    );
    assert!(
        reader
            .quarantine_info(WorldKind::Sim, CellId::Forecast)
            .is_some()
    );
    assert_eq!(snapshot(&base), before);
}

#[test]
fn rotation_and_epoch_handover_replay_all_acknowledged_records() {
    let (base, mut store) = provision("rotation");
    let mut writer = LedgerWriter::open_with_rotation_bytes(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        200,
        &mut NoopTraceSink,
    )
    .expect("rotating writer");
    for index in 0..6 {
        writer
            .append(
                &mut store,
                request(format!("rotation-{index}").as_bytes()),
                &mut NoopTraceSink,
            )
            .expect("append");
    }
    writer.close(&mut store).expect("close");
    assert!(
        store
            .list_segment_indices(WorldKind::Sim, CellId::Forecast, 1)
            .expect("segments")
            .len()
            > 1
    );
    store
        .handover(CellId::Forecast, 1, 2, &mut NoopTraceSink)
        .expect("fenced handover");
    assert_eq!(
        store
            .active_epoch(WorldKind::Sim, CellId::Forecast)
            .expect("epoch"),
        Some(2)
    );
    assert_eq!(
        LedgerWriter::open(
            &mut store,
            WorldKind::Sim,
            CellId::Forecast,
            1,
            &mut NoopTraceSink
        )
        .expect_err("stale writer")
        .code(),
        231
    );
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        2,
        &mut NoopTraceSink,
    )
    .expect("new epoch");
    writer
        .append(&mut store, request(b"new-epoch"), &mut NoopTraceSink)
        .expect("append after handover");
    writer.close(&mut store).expect("close");
    drop(store);
    let mut reader =
        FilesystemStore::open_read_only(&base, test_identity(), keys()).expect("reopen");
    let records = LedgerReader::new(WorldKind::Sim)
        .read_committed_records(&mut reader, CellId::Forecast, &mut NoopTraceSink)
        .expect("all epochs");
    assert_eq!(records.len(), 7);
    assert_eq!(records[6].seq, 6);
    assert_eq!(records[6].epoch, 2);
}

#[test]
fn stale_handover_rechecks_committed_head_under_os_lock() {
    let (_base, mut store) = provision("stale-handover");
    append(&mut store, b"first-head");
    let old = store
        .read_committed_head(WorldKind::Sim, CellId::Forecast)
        .expect("head")
        .expect("present");
    let key = store
        .cell_mac_key(WorldKind::Sim, CellId::Forecast)
        .expect("key");
    let stale = EpochHandover::new_authenticated(
        &key,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        2,
        Some(old.seq),
        old.digest,
    );
    append(&mut store, b"head-advanced");
    assert_eq!(
        store
            .record_epoch_handover(WorldKind::Sim, stale)
            .expect_err("head changed")
            .code(),
        231
    );
    assert_eq!(
        store
            .active_epoch(WorldKind::Sim, CellId::Forecast)
            .expect("epoch preserved"),
        Some(1)
    );
}

#[test]
fn direct_truncation_cannot_cut_the_acknowledged_prefix() {
    let (_base, mut store) = provision("prefix-guard");
    append(&mut store, b"protected-prefix");
    let segment = store.segment_path(CellId::Forecast, 1, 0);
    let before = fs::read(&segment).expect("prefix");
    let lease = store
        .acquire_writer_lease(WorldKind::Sim, CellId::Forecast, 1)
        .expect("lease");
    assert_eq!(
        store
            .truncate_segment(WorldKind::Sim, CellId::Forecast, 1, 0)
            .expect_err("prefix protected")
            .code(),
        235
    );
    assert_eq!(fs::read(segment).expect("unchanged"), before);
    store.release_writer_lease(lease).expect("release");
}

#[test]
fn uncertain_write_failure_invalidates_old_writer_until_reopen() {
    let (base, mut store) = provision("write-failure");
    let segment = store.segment_path(CellId::Forecast, 1, 0);
    fs::create_dir(&segment).expect("plant IO failure");
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    );
    // Opening already detects a non-regular segment, so use a fresh cell and
    // install the obstruction after a legitimate writer has acquired its lease.
    assert!(writer.is_err());
    fs::rename(
        &segment,
        segment.parent().expect("cell").join("preserved-directory"),
    )
    .expect("preserve obstruction");
    writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        &mut NoopTraceSink,
    );
    let mut writer = writer.expect("writer");
    fs::create_dir(&segment).expect("plant append IO failure");
    assert_eq!(
        writer
            .append(&mut store, request(b"blocked-write"), &mut NoopTraceSink)
            .expect_err("IO failure")
            .code(),
        235
    );
    assert_eq!(
        writer
            .append(&mut store, request(b"retry-old-writer"), &mut NoopTraceSink)
            .expect_err("old lease invalidated")
            .code(),
        231
    );
    fs::rename(
        &segment,
        segment
            .parent()
            .expect("cell")
            .join("second-preserved-directory"),
    )
    .expect("preserve failure");
    drop(store);
    let mut reopened =
        FilesystemStore::open_read_write(&base, test_identity(), keys()).expect("reopen");
    append(&mut reopened, b"recovered-write");
    assert_eq!(
        reopened
            .read_committed_head(WorldKind::Sim, CellId::Forecast)
            .expect("head")
            .expect("present")
            .seq,
        0
    );
}

#[test]
fn chunked_cas_publishes_reopens_deduplicates_and_backs_a_ledger_record() {
    let (base, mut store) = provision("chunked-cas-reopen");
    let mut payload = vec![b'a'; CAS_CHUNK_SIZE];
    payload.push(b'z');
    let receipt = put_cas_chunked(&mut store, WorldKind::Sim, CellId::Forecast, &payload)
        .expect("publish canonical chunked body through the production store");
    let root = receipt.manifest.object.root;
    let manifest_bytes = receipt.manifest.to_canonical_bytes().expect("manifest");
    assert_eq!(receipt.chunks_written, 2);
    assert_eq!(receipt.chunks_deduped, 0);
    assert!(!receipt.root_deduped);
    assert_eq!(store.list_cas_digests(WorldKind::Sim).expect("objects").len(), 3);
    assert_eq!(fs::read(store.cas_path(root)).expect("persisted root"), manifest_bytes);
    drop(store);

    let mut reopened = FilesystemStore::open_read_write(&base, test_identity(), keys()).expect("reopen");
    let before_dedup = snapshot(&base);
    let duplicate = put_cas_chunked(&mut reopened, WorldKind::Sim, CellId::Forecast, &payload)
        .expect("recognize durable root and children after restart");
    assert_eq!(duplicate.manifest, receipt.manifest);
    assert_eq!(duplicate.chunks_written, 0);
    assert_eq!(duplicate.chunks_deduped, 2);
    assert!(duplicate.root_deduped);
    assert_eq!(snapshot(&base), before_dedup);

    let mut writer = LedgerWriter::open(&mut reopened, WorldKind::Sim, CellId::Forecast, 1, &mut NoopTraceSink)
        .expect("writer");
    let committed = writer.append_with_prestored_body(&mut reopened, request(b""), root, &mut NoopTraceSink)
        .expect("commit the verified production CAS root");
    writer.close(&mut reopened).expect("close writer");
    drop(reopened);

    let before_reads = snapshot(&base);
    let mut readonly = FilesystemStore::open_read_only(&base, test_identity(), keys()).expect("read-only reopen");
    assert!(readonly.has_durable_cas_object(WorldKind::Sim, root).expect("complete root closure"));
    assert_eq!(read_cas_verified(&readonly, WorldKind::Sim, CellId::Forecast, root).expect("verified chunked read"), payload);
    let records = LedgerReader::new(WorldKind::Sim)
        .read_committed_records(&mut readonly, CellId::Forecast, &mut NoopTraceSink)
        .expect("authenticate committed root after restart");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].body, root);
    assert_eq!(readonly.read_committed_head(WorldKind::Sim, CellId::Forecast).unwrap().unwrap().digest, committed.digest);
    assert!(readonly.put_cas_object(WorldKind::Sim, root, &manifest_bytes).is_err());
    assert!(put_cas_chunked(&mut readonly, WorldKind::Sim, CellId::Forecast, &payload).is_err());
    assert!(put_cas_chunked(&mut readonly, WorldKind::Sim, CellId::Forecast, b"new-read-only-body").is_err());
    assert_eq!(snapshot(&base), before_reads);
}

#[test]
fn chunked_cas_empty_and_repeated_chunks_keep_exact_logical_totals() {
    let (_base, mut store) = provision("chunked-cas-empty-repeated");
    let empty = put_cas_chunked(&mut store, WorldKind::Sim, CellId::Forecast, b"")
        .expect("empty manifest is a valid root with no children");
    assert!(empty.manifest.object.chunks.is_empty());
    assert!(store.has_durable_cas_object(WorldKind::Sim, empty.manifest.object.root).unwrap());
    assert!(read_cas_verified(&store, WorldKind::Sim, CellId::Forecast, empty.manifest.object.root).unwrap().is_empty());
    let repeated = put_cas_chunked_with_size(&mut store, WorldKind::Sim, CellId::Forecast, b"abcabc", 3)
        .expect("duplicate chunk digests retain two logical occurrences");
    assert_eq!(repeated.chunks_written, 1);
    assert_eq!(repeated.chunks_deduped, 1);
    assert_eq!(repeated.manifest.object.chunks[0], repeated.manifest.object.chunks[1]);
    assert_eq!(read_cas_verified(&store, WorldKind::Sim, CellId::Forecast, repeated.manifest.object.root).unwrap(), b"abcabc");
    let wrong_total = CasManifest {
        total_bytes: 5,
        object: CasObject::from_chunk_digests(repeated.manifest.object.chunks, 5),
    };
    let before = snapshot(store.partition_path());
    assert_eq!(store.put_cas_object(WorldKind::Sim, wrong_total.object.root, &wrong_total.to_canonical_bytes().unwrap())
        .expect_err("deduplicating reads must not deduplicate logical byte lengths").code(), 235);
    assert_eq!(snapshot(store.partition_path()), before);
}

#[test]
fn direct_cas_manifest_publication_refuses_invalid_child_closures_and_wrong_roots() {
    for failure in ["missing", "corrupt", "short-total", "long-total", "wrong-root"] {
        let (base, mut store) = provision(&format!("manifest-{failure}"));
        let first = compute_cas_digest(b"left");
        let second = compute_cas_digest(b"right");
        store.put_cas_object(WorldKind::Sim, first, b"left").expect("first child");
        if failure != "missing" {
            store.put_cas_object(WorldKind::Sim, second, b"right").expect("second child");
        }
        if failure == "corrupt" {
            fs::write(store.cas_path(second), b"WRONG").expect("retain corrupted child fixture");
        }
        let total_bytes = match failure {
            "short-total" => 8,
            "long-total" => 10,
            _ => 9,
        };
        let manifest = CasManifest {
            total_bytes,
            object: CasObject::from_chunk_digests(vec![first, second], total_bytes),
        };
        let address = if failure == "wrong-root" {
            compute_cas_digest(b"unrelated-root-address")
        } else { manifest.object.root };
        let before = snapshot(&base);
        assert_eq!(store.put_cas_object(WorldKind::Sim, address, &manifest.to_canonical_bytes().unwrap())
            .expect_err("no root may be published without a valid complete child closure").code(), 235, "{failure}");
        assert!(!store.cas_path(address).exists(), "root must remain unpublished: {failure}");
        assert!(!store.cas_path(manifest.object.root).exists());
        assert_eq!(snapshot(&base), before, "failed publication must preserve bytes: {failure}");
    }
}

#[test]
fn cas_manifest_durability_and_republication_reject_retained_corruption() {
    for failure in ["missing-child", "corrupt-child", "corrupt-root"] {
        let (base, mut store) = provision(&format!("manifest-recheck-{failure}"));
        let receipt = put_cas_chunked_with_size(&mut store, WorldKind::Sim, CellId::Forecast, b"leftRIGH", 4)
            .expect("publish complete object");
        let root = receipt.manifest.object.root;
        let root_bytes = receipt.manifest.to_canonical_bytes().unwrap();
        let child_path = store.cas_path(receipt.manifest.object.chunks[0]);
        match failure {
            "missing-child" => fs::rename(&child_path, child_path.with_extension("retained-missing")).unwrap(),
            "corrupt-child" => fs::write(&child_path, b"BAD!").unwrap(),
            _ => {
                let mut corrupt = root_bytes.clone();
                corrupt[0] ^= 1;
                fs::write(store.cas_path(root), corrupt).unwrap();
            }
        }
        drop(store);
        let before = snapshot(&base);
        let mut reopened = FilesystemStore::open_read_write(&base, test_identity(), keys()).unwrap();
        if failure == "corrupt-root" {
            assert!(!reopened.has_durable_cas_object(WorldKind::Sim, root).unwrap());
        } else {
            assert_eq!(reopened.has_durable_cas_object(WorldKind::Sim, root).unwrap_err().code(), 235);
        }
        assert_eq!(reopened.put_cas_object(WorldKind::Sim, root, &root_bytes).unwrap_err().code(), 235);
        assert_eq!(read_cas_verified(&reopened, WorldKind::Sim, CellId::Forecast, root).unwrap_err().code(), 235);
        assert_eq!(snapshot(&base), before, "a failed deduplication probe must not repair {failure}");
    }
}

#[test]
fn cas_manifest_publication_cannot_borrow_children_from_another_world_or_tenant() {
    let (base, mut source) = provision("manifest-partition-isolation");
    let receipt = put_cas_chunked(&mut source, WorldKind::Sim, CellId::Forecast, b"partition-scoped-body")
        .expect("source publication");
    let root = receipt.manifest.object.root;
    let bytes = receipt.manifest.to_canonical_bytes().unwrap();
    let source_before = snapshot(source.partition_path());
    assert_eq!(source.put_cas_object(WorldKind::Shadow, root, &bytes).unwrap_err().code(), 244);
    for identity in [identity("another-instance", "tenant-test"), identity("filesystem-test", "another-tenant")] {
        let mut other = FilesystemStore::create(&base, identity, keys()).expect("isolated partition");
        assert!(!other.has_durable_cas_object(WorldKind::Sim, root).unwrap());
        let before = snapshot(other.partition_path());
        assert_eq!(other.put_cas_object(WorldKind::Sim, root, &bytes).unwrap_err().code(), 235);
        assert_eq!(snapshot(other.partition_path()), before);
        assert!(!other.cas_path(root).exists());
    }
    assert_eq!(snapshot(source.partition_path()), source_before);
}

#[test]
fn cas_durability_probe_refuses_before_the_publishers_directory_barrier() {
    let (base, mut publisher) = provision("manifest-publication-barrier");
    let body = b"child-before-root";
    let child = compute_cas_digest(body);
    publisher.put_cas_object(WorldKind::Sim, child, body).expect("durable child");
    let manifest = CasManifest::from_bytes(body);
    let reader = FilesystemStore::open_read_only(&base, test_identity(), keys()).expect("independent reader");
    let cas_dir = publisher.partition_path().join("cas");
    let lock = disk::existing_file(&publisher.partition_path().join("cas.lock"), true).unwrap();
    lock.try_lock().expect("publisher's existing exclusive CAS lock");
    // Exercise the actual publish protocol's visible-root prefix: staged bytes are fsynced
    // and renamed, while the same writer lock still covers the pending directory barrier.
    let pending = cas_dir.join(".pending-barrier-fixture");
    disk::provision_file(&pending, &manifest.to_canonical_bytes().unwrap()).expect("durable staged root");
    fs::rename(&pending, publisher.cas_path(manifest.object.root)).expect("root becomes visible");
    let before_probe = snapshot(&base);
    assert_eq!(reader.has_durable_cas_object(WorldKind::Sim, manifest.object.root)
        .expect_err("visible root must not outrun the publisher's directory barrier").code(), 235);
    assert_eq!(snapshot(&base), before_probe);
    disk::sync_directory(&cas_dir).expect("complete root publication directory barrier");
    drop(lock);
    assert!(reader.has_durable_cas_object(WorldKind::Sim, manifest.object.root).expect("published root"));
    assert_eq!(read_cas_verified(&reader, WorldKind::Sim, CellId::Forecast, manifest.object.root).unwrap(), body);
}

#[test]
fn cas_is_immutable_and_unsupported_authority_or_gc_never_succeed() {
    let (_base, mut store) = provision("cas");
    let bytes = b"immutable-cas";
    let digest = compute_cas_digest(bytes);
    store
        .put_cas_object(WorldKind::Sim, digest, bytes)
        .expect("put");
    store
        .put_cas_object(WorldKind::Sim, digest, bytes)
        .expect("idempotent");
    assert!(
        store
            .has_durable_cas_object(WorldKind::Sim, digest)
            .expect("durable")
    );
    assert_eq!(
        store.list_cas_digests(WorldKind::Sim).expect("list"),
        vec![digest]
    );
    assert!(
        store
            .put_cas_object(WorldKind::Sim, digest, b"wrong-content")
            .is_err()
    );
    assert_eq!(
        store.read_cas_object(WorldKind::Sim, digest).expect("read"),
        Some(bytes.to_vec())
    );
    assert!(store.delete_cas_object(WorldKind::Sim, digest).is_err());
    let witness = HighWaterWitness {
        cell: CellId::Forecast,
        kind: WitnessedState::EffectDedup,
        seq: 0,
        digest,
        receipt: Digest32::blake3(b"unprovisioned-receipt"),
    };
    assert!(
        store
            .put_high_water_witness(WorldKind::Sim, witness)
            .is_err()
    );
    assert!(
        store
            .read_high_water_witnesses(WorldKind::Sim)
            .expect("none ever accepted")
            .is_empty()
    );
    assert!(
        store
            .read_restore_reconciliations(WorldKind::Sim)
            .expect("none ever accepted")
            .is_empty()
    );

    fs::write(store.cas_path(digest), b"corrupted").expect("plant CAS corruption");
    assert!(store.put_cas_object(WorldKind::Sim, digest, bytes).is_err());
    assert_eq!(
        fs::read(store.cas_path(digest)).expect("preserved evidence"),
        b"corrupted"
    );
}

// Re-enter through a second independently opened store at the exact decision
// boundary. This exercises the OS lease while the outer stack is still live.
struct AtCell<F> {
    cell: CellId,
    event: &'static str,
    once: Option<F>,
}

impl<F: FnOnce()> TraceSink for AtCell<F> {
    fn emit(&mut self, event: fdcare_ledger::ledger::LedgerTraceEvent) {
        if event.cell == self.cell
            && event.event == self.event
            && let Some(run) = self.once.take()
        {
            run();
        }
    }
}

fn register_engine() -> RegisterLedgerEngine {
    RegisterLedgerEngine::new(WorldKind::Sim, test_identity().tenant().clone(), 1)
}

fn register_terms(bays: u32) -> [RegisterPayload; 2] {
    let at = DcInstant::from_micros(1_000_000);
    [
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case: ProviderCaseId::new(OperatorId::mint(7), CaseId::mint(47)),
            site: SiteId::mint(3),
            decedent: TenantDecedentKey::derive_from_salt_and_nonce(&[0x18; 32], &[0x81; 32]),
            channel: CaseChannel::AtNeed,
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: at,
        }),
        RegisterPayload::Custody(
            fdcare_world::registers::CustodyEvent::RegisterCoolerCapacity {
                site: SiteId::mint(3),
                rated_bays: bays,
                at,
            },
        ),
    ]
}

fn register_time() -> RecordTime {
    RecordTime::new(1_000_000, "filesystem_test", 0).unwrap()
}

fn verify_register_decision(
    base: &Path,
    bays: u32,
    receipt: &fdcare_ledger::ledger::SequencedCommitReceipt,
) {
    let mut store = FilesystemStore::open_read_only(base, test_identity(), keys()).unwrap();
    let projection = store.register_projection(&mut NoopTraceSink).unwrap();
    assert_eq!(projection.state.cases.len(), 1);
    assert_eq!(projection.state.cooler_capacity[&SiteId::mint(3)], bays);
    let engine = register_engine();
    let (_, historical) = engine
        .verify_bit_identical_replay(&mut store, &receipt.closed_anchor, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(historical.state, projection.state);
    for cell in [CellId::OperationJournal, CellId::Custody, CellId::Case] {
        let records = engine
            .reader()
            .read_committed_records(&mut store, cell, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(records.len(), 1);
        let hwm = Some((0, records[0].digest().unwrap()));
        assert_eq!(receipt.closed_anchor.hwm(cell), hwm);
        assert_eq!(projection.high_water_mark.hwm(cell), hwm);
        if cell != CellId::OperationJournal {
            assert_eq!(records[0].deps, [(CellId::OperationJournal, 0)]);
        }
    }
}

fn forecast_operation(store: &mut FilesystemStore) -> (CommitSequencer, SequencedOperationRequest) {
    let sequencer = CommitSequencer::new(WorldKind::Sim, test_identity().tenant().clone(), 1);
    let cell = CellId::Forecast;
    let initial = SequencedOperationRequest {
        op: OperationId::from_label("sequenced-before-direct"),
        reads: sequencer
            .snapshot_read_vector(store, &[cell], &mut NoopTraceSink)
            .unwrap(),
        scopes: vec![],
        writes: vec![PlannedCellWrite {
            cell,
            kind: RecordKind::ClaimCommit,
            body_bytes: b"sequenced".to_vec(),
            extra_deps: vec![],
            recorded: register_time(),
            metadata: MetadataContract::non_personal(),
        }],
        lease: None,
        recorded: register_time(),
    };
    (sequencer, initial)
}

#[test]
fn recovery_rechecks_a_direct_write_between_verification_and_the_target_lease() {
    let (base, mut store) = provision("recovery-target-lease");
    let mut other = FilesystemStore::open_read_write(&base, test_identity(), keys()).unwrap();
    let cell = CellId::Forecast;
    let (mut sequencer, initial) = forecast_operation(&mut store);
    let receipt = sequencer
        .submit(
            &mut store,
            initial.clone(),
            |_, _| Ok(()),
            &mut NoopTraceSink,
        )
        .unwrap();
    let mut direct = None;
    let error = sequencer
        .recover_and_republish(
            &mut store,
            &mut AtCell {
                cell,
                event: "verify_ok",
                once: Some(|| {
                    direct = Some(append(&mut other, b"independent"));
                }),
            },
        )
        .unwrap_err();
    assert!(matches!(
        error,
        LedgerRefusal::StaleBasis {
            cell: CellId::Forecast,
            ..
        }
    ));
    let digest = direct.expect("direct writer advanced the verified target");
    let before = snapshot(&base);
    let report = sequencer
        .recover_and_republish(&mut other, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(report.republished_writes, 0);
    assert_eq!(report.already_published_writes, 1);
    assert_eq!(report.closed_anchor.hwm(cell), Some((1, digest)));
    let retry = sequencer
        .submit(&mut store, initial, |_, _| Ok(()), &mut NoopTraceSink)
        .unwrap();
    assert_eq!(retry, receipt);
    assert_eq!(snapshot(&base), before);
}

#[test]
fn an_occurrence_finished_after_preflight_is_never_posted_twice() {
    for recovering in [false, true] {
        let (base, mut store) = provision("target-published-during-handoff");
        let mut other = FilesystemStore::open_read_write(&base, test_identity(), keys()).unwrap();
        let (mut sequencer, initial) = forecast_operation(&mut store);
        let journal = CellId::OperationJournal;
        let target = CellId::Forecast;
        if recovering {
            let stop = sequencer.submit_with_crash_after_publishes(
                &mut store,
                initial.clone(),
                |_, _| Ok(()),
                Some(0),
                &mut NoopTraceSink,
            );
            assert!(matches!(stop, Err(LedgerRefusal::StoreIo { .. })));
        }
        // In both windows the decision is durable and the journal lease is
        // held. An independent target writer can still finish the occurrence.
        let mut direct = None;
        let mut sink = AtCell {
            cell: journal,
            event: if recovering {
                "writer_opened"
            } else {
                "append_committed"
            },
            once: Some(|| {
                let mut writer =
                    LedgerWriter::open(&mut other, WorldKind::Sim, target, 1, &mut NoopTraceSink)
                        .unwrap();
                let mut publication = request(&initial.writes[0].body_bytes);
                publication.deps.push((journal, 0));
                publication.expected_seq = Some(0);
                direct = Some(
                    writer
                        .append(&mut other, publication, &mut NoopTraceSink)
                        .unwrap(),
                );
                writer.close(&mut other).unwrap();
            }),
        };
        let error = if recovering {
            sequencer
                .recover_and_republish(&mut store, &mut sink)
                .unwrap_err()
        } else {
            sequencer
                .submit(&mut store, initial.clone(), |_, _| Ok(()), &mut sink)
                .unwrap_err()
        };
        assert!(matches!(error, LedgerRefusal::StaleBasis { cell, .. } if cell == target));
        let direct = direct.expect("the competing publication must finish");
        let before = snapshot(&base);
        let mut reopened =
            FilesystemStore::open_read_write(&base, test_identity(), keys()).unwrap();
        let mut fresh = CommitSequencer::new(WorldKind::Sim, test_identity().tenant().clone(), 1);
        for _ in 0..2 {
            let report = fresh
                .recover_and_republish(&mut reopened, &mut NoopTraceSink)
                .unwrap();
            assert_eq!(report.committed_entries, 1);
            assert_eq!(report.already_published_writes, 1);
            assert_eq!(report.republished_writes, 0);
            assert_eq!(report.closed_anchor.hwm(target), Some((0, direct.digest)));
            let receipt = fresh
                .submit(
                    &mut reopened,
                    initial.clone(),
                    |_, _| Ok(()),
                    &mut NoopTraceSink,
                )
                .unwrap();
            assert_eq!(receipt.opj_record.record.seq, 0);
            assert_eq!(
                receipt.published_records.as_slice(),
                std::slice::from_ref(&direct)
            );
            assert_eq!(receipt.closed_anchor, report.closed_anchor);
            assert_eq!(snapshot(&base), before);
        }
    }
}

#[test]
fn contender_between_read_validation_and_journal_lease_is_visible_to_submit() {
    for (same_id, same_terms) in [(true, true), (true, false), (false, true)] {
        let (base, mut paused) = provision("decision-before-lease");
        let mut other = FilesystemStore::open_read_write(&base, test_identity(), keys()).unwrap();
        let op = OperationId::from_label("paused");
        let competitor = if same_id {
            op
        } else {
            OperationId::from_label("different")
        };
        let bays = if same_terms { 2 } else { 3 };
        let mut first = None;
        let outcome = register_engine().commit_batch(
            &mut paused,
            op,
            &register_terms(2),
            register_time(),
            &mut AtCell {
                cell: CellId::OperationJournal,
                event: "sequencer_basis_observed",
                once: Some(|| {
                    first = Some(
                        register_engine()
                            .commit_batch(
                                &mut other,
                                competitor,
                                &register_terms(bays),
                                register_time(),
                                &mut NoopTraceSink,
                            )
                            .unwrap(),
                    );
                }),
            },
        );
        let winner = first.expect("paused before the journal lease");
        if same_id && same_terms {
            assert_eq!(outcome.unwrap(), winner);
        } else {
            assert_eq!(outcome.unwrap_err().code(), 231);
        }
        let retry = register_engine()
            .commit_batch(
                &mut paused,
                competitor,
                &register_terms(bays),
                register_time(),
                &mut NoopTraceSink,
            )
            .unwrap();
        assert_eq!(retry, winner);
        verify_register_decision(&base, bays, &winner);
    }
}

fn assert_journal_busy(contender: &mut FilesystemStore, op: OperationId) {
    for bays in [2, 3] {
        let error = register_engine()
            .commit_batch(
                contender,
                op,
                &register_terms(bays),
                register_time(),
                &mut NoopTraceSink,
            )
            .unwrap_err();
        assert!(
            matches!(
                error,
                RegisterLedgerError::Ledger(LedgerRefusal::WriterConflict {
                    cell: CellId::OperationJournal,
                    ..
                })
            ),
            "{error}"
        );
        assert_eq!(error.code(), 231);
    }
    assert!(matches!(
        register_engine().recover_and_republish(contender, &mut NoopTraceSink),
        Err(LedgerRefusal::WriterConflict {
            cell: CellId::OperationJournal,
            ..
        })
    ));
}

#[test]
fn journal_lease_covers_the_gap_before_the_first_publication_and_recovery() {
    let (base, mut writer) = provision("decision-publish");
    let mut contender = FilesystemStore::open_read_write(&base, test_identity(), keys()).unwrap();
    let op = OperationId::from_label("durable-decision");
    let mut paused = false;
    let receipt = register_engine()
        .commit_batch(
            &mut writer,
            op,
            &register_terms(2),
            register_time(),
            &mut AtCell {
                cell: CellId::OperationJournal,
                event: "append_committed",
                once: Some(|| {
                    paused = true;
                    assert_eq!(
                        contender
                            .read_committed_head(WorldKind::Sim, CellId::OperationJournal)
                            .unwrap()
                            .unwrap()
                            .seq,
                        0
                    );
                    for cell in [CellId::Case, CellId::Custody] {
                        assert_eq!(
                            contender.read_committed_head(WorldKind::Sim, cell).unwrap(),
                            None
                        );
                    }
                    assert_journal_busy(&mut contender, op);
                }),
            },
        )
        .unwrap();
    assert!(paused);
    let retry = register_engine()
        .commit_batch(
            &mut contender,
            op,
            &register_terms(2),
            register_time(),
            &mut NoopTraceSink,
        )
        .unwrap();
    assert_eq!(retry, receipt);
    assert_eq!(
        register_engine()
            .commit_batch(
                &mut contender,
                op,
                &register_terms(3),
                register_time(),
                &mut NoopTraceSink,
            )
            .unwrap_err()
            .code(),
        231
    );
    verify_register_decision(&base, 2, &receipt);
}

#[test]
fn filesystem_restart_recovers_each_publication_cut_twice_before_resubmission() {
    for cut in 0..=2 {
        let (base, mut writer) = provision("decision-recovery");
        let op = OperationId::from_label("crash-retry");
        let result = register_engine().commit_batch_with_crash_after_publishes(
            &mut writer,
            op,
            &register_terms(2),
            register_time(),
            cut,
            &mut NoopTraceSink,
        );
        if cut < 2 {
            assert!(matches!(
                &result,
                Err(RegisterLedgerError::Ledger(LedgerRefusal::StoreIo { .. }))
            ));
        } else {
            assert!(result.is_ok());
        }
        drop(writer);
        let open = || FilesystemStore::open_read_write(&base, test_identity(), keys()).unwrap();
        let mut recovery = open();
        let mut contender = open();
        if cut < 2 {
            assert_eq!(
                register_engine()
                    .commit_batch(
                        &mut contender,
                        op,
                        &register_terms(2),
                        register_time(),
                        &mut NoopTraceSink,
                    )
                    .unwrap_err()
                    .code(),
                231
            );
        }
        let mut paused = false;
        let first = register_engine()
            .recover_and_republish(
                &mut recovery,
                &mut AtCell {
                    cell: CellId::OperationJournal,
                    event: "writer_opened",
                    once: Some(|| {
                        paused = true;
                        assert_journal_busy(&mut contender, op);
                    }),
                },
            )
            .unwrap();
        assert!(paused);
        assert_eq!(first.committed_entries, 1);
        assert_eq!(first.already_published_writes, cut);
        assert_eq!(first.republished_writes, 2 - cut);
        let second = register_engine()
            .recover_and_republish(&mut contender, &mut NoopTraceSink)
            .unwrap();
        assert_eq!(
            (
                second.committed_entries,
                second.republished_writes,
                second.already_published_writes
            ),
            (1, 0, 2)
        );
        assert_eq!(second.closed_anchor, first.closed_anchor);
        let before = snapshot(&base);
        let retry = register_engine()
            .commit_batch(
                &mut open(),
                op,
                &register_terms(2),
                register_time(),
                &mut NoopTraceSink,
            )
            .unwrap();
        assert_eq!(retry.closed_anchor, second.closed_anchor);
        if let Ok(initial) = result {
            assert_eq!(retry, initial);
        }
        verify_register_decision(&base, 2, &retry);
        assert_eq!(snapshot(&base), before);
    }
}

#[test]
fn an_operation_cannot_draw_authority_from_another_world_or_tenant() {
    let (base, mut store) = provision("decision-partition");
    let op = OperationId::from_label("same-public-label");
    let send = |engine: &mut RegisterLedgerEngine, store: &mut FilesystemStore| {
        engine.commit_batch(
            store,
            op,
            &register_terms(2),
            register_time(),
            &mut NoopTraceSink,
        )
    };
    let first = send(&mut register_engine(), &mut store).unwrap();
    let before = snapshot(&base);
    for (world, tenant, code) in [
        (WorldKind::Shadow, "tenant-test", 244),
        (WorldKind::Sim, "different-tenant", 231),
    ] {
        let mut wrong = RegisterLedgerEngine::new(world, TenantId::mint(tenant).unwrap(), 1);
        assert_eq!(
            wrong
                .snapshot_anchor(&mut store, &mut NoopTraceSink)
                .unwrap_err()
                .code(),
            code
        );
        assert_eq!(
            wrong
                .verify_all_cells(&mut store, &mut NoopTraceSink)
                .unwrap_err()
                .code(),
            code
        );
        assert_eq!(
            wrong
                .replay_at_anchor(&mut store, &first.closed_anchor, &mut NoopTraceSink)
                .unwrap_err()
                .code(),
            code
        );
        assert_eq!(
            wrong
                .reader()
                .read_committed_records(&mut store, CellId::Case, &mut NoopTraceSink)
                .unwrap_err()
                .code(),
            code
        );
        assert_eq!(send(&mut wrong, &mut store).unwrap_err().code(), code);
        assert_eq!(
            wrong
                .recover_and_republish(&mut store, &mut NoopTraceSink)
                .unwrap_err()
                .code(),
            code
        );
    }
    assert_eq!(snapshot(&base), before);
    for id in [
        identity("other-instance", "tenant-test"),
        identity("filesystem-test", "other-tenant"),
    ] {
        let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, id.tenant().clone(), 1);
        let mut other = FilesystemStore::create(&base, id, keys()).unwrap();
        let independent = send(&mut engine, &mut other).unwrap();
        assert_ne!(independent.opj_record.digest, first.opj_record.digest);
        assert_eq!(independent.journal_entry.seq, 0);
        assert_eq!(send(&mut engine, &mut other).unwrap(), independent);
    }
}

#[test]
fn a_later_care_opening_from_another_instance_cannot_replace_the_verified_prefix() {
    use fdcare_core::ids::{EditionId, TrustId};
    use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
    use fdcare_ledger::registers::metadata_for_register_payload;
    use fdcare_world::registers::{TrustEvent, TrustKindTag};

    let (base, mut target) = provision("opening-owner");
    let sibling = identity("sibling-sim", "tenant-test");
    let mut source = FilesystemStore::create(&base, sibling.clone(), keys()).unwrap();
    let mut sink = NoopTraceSink;
    let start = |store: &mut FilesystemStore| {
        register_engine()
            .commit_batch(
                store,
                OperationId::from_label("prefix"),
                &register_terms(2),
                register_time(),
                &mut NoopTraceSink,
            )
            .unwrap()
    };
    let first = start(&mut target);
    let other = start(&mut source);
    assert_eq!(first.published_records.len(), 2);
    assert!(
        first
            .published_records
            .iter()
            .map(|r| r.digest)
            .eq(other.published_records.iter().map(|r| r.digest))
    );
    assert_ne!(first.opj_record.digest, other.opj_record.digest);
    let prior = target.register_projection(&mut sink).unwrap();
    let account = TrustId::mint(42);
    let t = DcInstant::from_micros(1_000_000);
    let establish = TrustEvent::EstablishTrust {
        trust: account,
        kind: TrustKindTag::PerpetualCare,
        site: SiteId::mint(3),
        edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
        trustee_role: RoleId::mint("care_trustee").unwrap(),
        currency: FaUnitRef::usd(),
        at: t,
    };
    let opening = establish
        .opening_care_principal(
            PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), 1250)).unwrap(),
            t,
        )
        .unwrap();
    let events = [
        RegisterPayload::Trust(establish),
        RegisterPayload::Trust(opening),
    ];
    let credit = register_engine()
        .commit_batch(
            &mut source,
            OperationId::from_label("opening"),
            &events,
            register_time(),
            &mut sink,
        )
        .unwrap();

    // Append the sibling's exact decision body and publications through
    // the target's own writer. Both sets of heads authenticate. Only the
    // journal's owner distinguishes these two Sim instances.
    let records = std::iter::once((&credit.opj_record, MetadataContract::non_personal())).chain(
        credit
            .published_records
            .iter()
            .zip(events.iter().map(metadata_for_register_payload)),
    );
    for (committed, metadata) in records {
        let record = &committed.record;
        let world = WorldKind::Sim;
        let body_bytes = read_cas_verified(&source, world, record.cell, record.body).unwrap();
        let mut writer = LedgerWriter::open(&mut target, world, record.cell, 1, &mut sink).unwrap();
        let posted = writer
            .append(
                &mut target,
                AppendRequest {
                    world,
                    kind: record.kind,
                    body_bytes,
                    deps: record.deps.clone(),
                    recorded: record.recorded.clone(),
                    metadata,
                    expected_seq: Some(record.seq),
                },
                &mut sink,
            )
            .unwrap();
        writer.close(&mut target).unwrap();
        assert_eq!(posted.record.body, record.body);
    }
    drop((source, target));
    let before = snapshot(&base);
    let mut source = FilesystemStore::open_read_only(&base, sibling, keys()).unwrap();
    let source_view = source.register_projection(&mut sink).unwrap();
    assert_eq!(source_view.state.trusts[&account].principal_minor, 1250);
    let mut target = FilesystemStore::open_read_only(&base, test_identity(), keys()).unwrap();
    let mut cells = vec![CellId::OperationJournal];
    cells.extend_from_slice(&FIVE_REGISTER_CELLS);
    let current = LedgerReader::new(WorldKind::Sim)
        .snapshot_closed_anchor(&mut target, &cells, &mut sink)
        .unwrap();
    assert_eq!(
        current.hwm(CellId::Trust),
        source_view.high_water_mark.hwm(CellId::Trust)
    );
    assert_eq!(current.hwm(CellId::OperationJournal).unwrap().0, 1);
    for err in [
        target.register_projection(&mut sink).unwrap_err(),
        register_engine()
            .replay_at_anchor(&mut target, &current, &mut sink)
            .unwrap_err(),
    ] {
        assert_eq!((err.code(), err.exit_code()), (231, 6));
        assert!(err.to_string().contains("CELL-OPJ#1"));
    }
    let (_, earlier) = register_engine()
        .verify_bit_identical_replay(&mut target, &prior.high_water_mark, &mut sink)
        .unwrap();
    assert_eq!(earlier.state, prior.state);
    assert!(earlier.state.trusts.is_empty());
    assert_eq!(snapshot(&base), before);
}

#[test]
fn actual_register_events_replay_after_restart_with_high_water_mark() {
    let (base, mut store) = provision("register-projection");
    let provider_case = ProviderCaseId::new(OperatorId::mint(7), CaseId::mint(42));
    let payload = RegisterPayload::Case(CaseEvent::OpenEpisode {
        provider_case,
        site: SiteId::mint(3),
        decedent: TenantDecedentKey::derive_from_salt_and_nonce(&[0x31; 32], &[0x81; 32]),
        channel: CaseChannel::AtNeed,
        authorizing_role: RoleId::mint("authorizing_agent").expect("role"),
        opened_at: DcInstant::from_micros(1_000_000),
    });
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, test_identity().tenant().clone(), 1);
    engine
        .commit_event(
            &mut store,
            OperationId::from_label("filesystem-case-opening"),
            &payload,
            RecordTime::new(1_000_000, "filesystem_test", 0).expect("time"),
            &mut NoopTraceSink,
        )
        .expect("commit through real register sequencer");
    drop(engine);
    drop(store);
    let before = snapshot(&base);
    let mut reader =
        FilesystemStore::open_read_only(&base, test_identity(), keys()).expect("read-only reopen");
    let projection = reader
        .register_projection(&mut NoopTraceSink)
        .expect("actual replay");
    assert_eq!(projection.state.cases.len(), 1);
    assert!(projection.state.cases.contains_key(&provider_case));
    assert!(projection.high_water_mark.hwm(CellId::Case).is_some());
    assert!(
        projection
            .high_water_mark
            .hwm(CellId::OperationJournal)
            .is_some()
    );
    assert_eq!(
        projection
            .try_consult_as_authority(&mut NoopTraceSink)
            .expect_err("projection cannot grant authority")
            .code(),
        243
    );
    assert_eq!(snapshot(&base), before);
}

#[test]
fn sim_maturity_survives_read_only_reopen_with_distinct_case_and_contract_clocks() {
    use fdcare_core::ids::{
        CohortKey, ContractId, EditionId, OccurrenceId, PriceListDigest, TenantPartyKey,
    };
    use fdcare_core::money::{FaUnitRef, Money, PositiveMoney};
    use fdcare_world::registers::{ContractEvent, ContractStatusTag, SimMaturityEvidence};

    let (base, mut store) = provision("maturity-restart");
    let provider_case = ProviderCaseId::new(OperatorId::mint(7), CaseId::mint(41));
    let contract = ContractId::mint(72);
    let proof = SimMaturityEvidence {
        contract,
        provider_case,
        beneficiary: TenantPartyKey::derive_from_salt_and_nonce(&[4; 32], &[1; 32]),
        decedent: TenantDecedentKey::derive_from_salt_and_nonce(&[5; 32], &[3; 32]),
        occurrence: OccurrenceId::mint(11),
        evidence_ref: Digest32::blake3(b"sim case proof"),
        act_ref: Digest32::blake3(b"sim match"),
        performed_at: DcInstant::from_micros(30),
    };
    let batch = [
        RegisterPayload::Contract(ContractEvent::ExecuteContract {
            contract,
            operator: provider_case.provider,
            purchaser: TenantPartyKey::derive_from_salt_and_nonce(&[4; 32], &[2; 32]),
            beneficiary: proof.beneficiary,
            edition: EditionId::mint("ED-US-TX-2026-V1").unwrap(),
            price_list: PriceListDigest::from_digest(Digest32::blake3(b"prices")),
            contract_total: PositiveMoney::new(Money::from_minor(FaUnitRef::usd(), 25_000))
                .unwrap(),
            cohort: CohortKey::mint("2026Q1-65_74-F-TRUST").unwrap(),
            act_ref: Digest32::blake3(b"sim sale"),
            at: DcInstant::from_micros(10),
        }),
        RegisterPayload::Case(CaseEvent::OpenEpisode {
            provider_case,
            site: SiteId::mint(3),
            decedent: proof.decedent,
            channel: CaseChannel::MaturedPreneed { contract },
            authorizing_role: RoleId::mint("authorizing_agent").unwrap(),
            opened_at: DcInstant::from_micros(20),
        }),
        RegisterPayload::Contract(ContractEvent::ObserveSimMaturity(proof)),
        RegisterPayload::Contract(ContractEvent::RecordMaturityMatch {
            contract,
            provider_case,
            decedent: proof.decedent,
            occurrence: proof.occurrence,
            attested_act_ref: Some(proof.act_ref),
            at: DcInstant::from_micros(40),
        }),
    ];
    let mut engine = RegisterLedgerEngine::new(WorldKind::Sim, test_identity().tenant().clone(), 1);
    let receipt = engine
        .commit_batch(
            &mut store,
            OperationId::from_label("performed-match"),
            &batch,
            RecordTime::new(50, "filesystem_test", 0).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    assert!(
        receipt
            .published_records
            .iter()
            .all(|r| r.record.recorded.instant_us == 50)
    );
    let point = engine
        .snapshot_anchor(&mut store, &mut NoopTraceSink)
        .unwrap();
    let expected = engine
        .verify_bit_identical_replay(&mut store, &point, &mut NoopTraceSink)
        .unwrap()
        .1;
    drop(store);
    let before = snapshot(&base);
    for _ in 0..2 {
        let mut reader = FilesystemStore::open_read_only(&base, test_identity(), keys()).unwrap();
        let view = reader.register_projection(&mut NoopTraceSink).unwrap();
        assert_eq!(view.high_water_mark, expected.high_water_mark);
        assert_eq!(view.state, expected.state);
        let c = &view.state.contracts[&contract];
        assert_eq!(c.status, ContractStatusTag::Matured);
        assert_eq!(c.matched_case, Some(provider_case));
        assert_eq!(c.maturity_evidence, Some(proof));
        assert_eq!(c.status_at.as_micros(), 40);
        assert_eq!(view.state.cases[&provider_case].opened_at.as_micros(), 20);
    }
    assert_eq!(snapshot(&base), before);
}

#[test]
fn projection_refuses_unprovisioned_registers_instead_of_reporting_empty() {
    let base = root("missing-register-keys");
    let keys = BTreeMap::from([(CellId::Forecast, CellMacKey::from_bytes([0x63; 32]))]);
    let mut store =
        FilesystemStore::create(&base, test_identity(), keys).expect("forecast-only partition");
    assert!(store.register_projection(&mut NoopTraceSink).is_err());
}

#[cfg(unix)]
#[test]
fn symlink_roots_and_lock_files_are_refused_without_following_them() {
    use std::os::unix::fs::symlink;
    let (base, store) = provision("symlink");
    let alias = base.with_extension("alias");
    symlink(&base, &alias).expect("plant symlink root");
    assert!(FilesystemStore::open_read_only(&alias, test_identity(), keys()).is_err());
    let lock = store.cell_path(CellId::Forecast).join("writer.lock");
    let preserved = lock.with_extension("preserved");
    fs::rename(&lock, &preserved).expect("preserve lock inode");
    symlink(&preserved, &lock).expect("plant symlink lock");
    assert!(FilesystemStore::open_read_write(&base, test_identity(), keys()).is_err());
}
