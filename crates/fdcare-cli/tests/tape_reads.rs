//! BD-061. Each invocation authenticates an actual provisioned tape from a new process.
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use fdcare_claim::envelope::{Envelope, VerifyOptions};
use fdcare_core::ids::{Digest32, TenantId, VintageRef, WorldKind};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerWriter, NoopTraceSink};
use fdcare_ledger::tape::{
    Section10Lane, SnapshotId, TapeRegistry, populate_section_10_4_week_1_tape,
};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

fn call(dir: &Path, args: &[&str], tenant: &str, exit: i32) -> Envelope {
    call_with_golden(dir, args, tenant, exit, None)
}

fn call_with_golden(
    dir: &Path,
    args: &[&str],
    tenant: &str,
    exit: i32,
    golden: Option<&str>,
) -> Envelope {
    call_at(dir, args, tenant, exit, golden, "8640000")
}

fn call_at(
    dir: &Path,
    args: &[&str],
    tenant: &str,
    exit: i32,
    golden: Option<&str>,
    epoch: &str,
) -> Envelope {
    let out = Command::new(env!("CARGO_BIN_EXE_fdcare"))
        .env_clear()
        .args(args)
        .arg("--json")
        .env("FDCARE_WORLD", "sim:W-tape")
        .env("FDCARE_WORLD_CATALOG", dir.join("catalog.toml"))
        .env("FDCARE_STORE_ROOT", dir.join("ledger"))
        .env("FDCARE_STORE_KEYS", dir.join("keys.toml"))
        .env("FDCARE_TENANT", tenant)
        .env("FDCARE_TRACE_LOG", dir.join("tape-reads.jsonl"))
        .env("SOURCE_DATE_EPOCH", epoch)
        .output()
        .unwrap();
    let raw = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{args:?}: {raw} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    if let Some(expected) = golden {
        assert_eq!(
            raw.as_bytes(),
            expected.as_bytes(),
            "stdout drift for {args:?}"
        );
    }
    Envelope::decode_and_verify(
        raw.trim(),
        &VerifyOptions {
            require_certificate: true,
            ..VerifyOptions::default()
        },
    )
    .unwrap()
}

#[test]
fn tape_reads_authenticate_the_partition_and_page_durable_captures() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test-logs")
        .join(format!(
            "tape-reads-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
    fs::create_dir_all(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let selector = WorldSelector::parse("sim:W-tape").unwrap();
    let catalog = WorldCatalog::new(vec![
        WorldDescriptor::new(selector.clone(), Digest32::blake3(b"bundle")).unwrap(),
    ])
    .unwrap();
    fs::write(dir.join("catalog.toml"), catalog.to_toml()).unwrap();
    fs::write(
        dir.join("keys.toml"),
        format!(
            "tape = \"{}\"\ncase = \"{}\"\n",
            "37".repeat(32),
            "38".repeat(32)
        ),
    )
    .unwrap();
    let tenant = TenantId::mint("operator-test").unwrap();
    let identity = StoreIdentity::new(selector.world().clone(), tenant.clone());
    let keys = BTreeMap::from([
        (CellId::Tape, CellMacKey::from_bytes([0x37; 32])),
        (CellId::Case, CellMacKey::from_bytes([0x38; 32])),
    ]);
    let mut store =
        FilesystemStore::create(&dir.join("ledger"), identity.clone(), keys.clone()).unwrap();
    let tape_head_file = store.partition_path().join("cells/tape/head");
    let empty_tape_head = fs::read(&tape_head_file).unwrap();
    let empty = call(&dir, &["tape", "status"], tenant.as_str(), 4);
    assert!(empty.anchor().heads.is_empty());
    assert!(empty.refusal().is_none());
    let mut registry = TapeRegistry::new(WorldKind::Sim);
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Tape,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let committed = populate_section_10_4_week_1_tape(
        &mut registry,
        &mut store,
        &mut writer,
        DcInstant::from_secs(8_600_000).unwrap(),
        DcInstant::EPOCH,
        &mut NoopTraceSink,
    )
    .unwrap();
    writer.close(&mut store).unwrap();
    let partition = store.partition_path().to_owned();
    drop(store);

    let head = call(&dir, &["ledger", "head"], tenant.as_str(), 0);
    let last = committed.last().unwrap();
    assert_eq!(head.anchor().heads.len(), 1);
    assert_eq!(head.anchor().heads[0].seq, last.seq);
    assert_eq!(head.anchor().heads[0].digest, last.record_digest.to_hex());
    assert_eq!(
        head.world().unwrap().tenant.as_deref(),
        Some(tenant.as_str())
    );
    assert_eq!(
        head.data().get("empty_cells").unwrap().as_array().unwrap()[0].as_str(),
        Some("CELL-CASE")
    );
    let expected_ref =
        fdcare_ledger::ledger::Anchor(vec![(CellId::Tape, last.seq, last.record_digest)])
            .to_anchor_ref()
            .unwrap();
    assert_eq!(
        head.data().get("anchor_ref").unwrap().as_str(),
        Some(expected_ref.to_string().as_str())
    );
    fs::write(
        dir.join("ledger_head.golden.json"),
        format!("{}\n", head.to_canonical_json()),
    )
    .unwrap();

    let scoped = call(
        &dir,
        &["ledger", "head", "--cell", "tape"],
        tenant.as_str(),
        0,
    );
    assert_eq!(scoped.anchor(), head.anchor());
    assert!(
        scoped
            .data()
            .get("empty_cells")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    let empty_cell = call(&dir, &["ledger", "head", "--cell=case"], tenant.as_str(), 0);
    assert_eq!(empty_cell.anchor(), head.anchor());
    assert_eq!(
        empty_cell.data().get("empty_cells"),
        head.data().get("empty_cells")
    );
    assert_eq!(
        call(
            &dir,
            &["ledger", "head", "--cell", "market"],
            tenant.as_str(),
            2
        )
        .refusal()
        .unwrap()
        .code
        .as_u16(),
        346
    );
    assert_eq!(
        call(
            &dir,
            &["ledger", "head", "--cell", "CELL-GYM"],
            tenant.as_str(),
            7
        )
        .refusal()
        .unwrap()
        .code
        .as_u16(),
        618
    );

    let stale = call_with_golden(
        &dir,
        &["tape", "status", "--source=statcan-13-10-0768"],
        tenant.as_str(),
        4,
        Some(include_str!("goldens/envelopes/tape_status.golden.json")),
    );
    assert!(stale.refusal().is_none());
    assert_eq!(stale.anchor().heads.len(), 1);
    assert_eq!(
        stale.anchor().heads[0].digest,
        committed.last().unwrap().record_digest.to_hex()
    );
    assert_eq!(
        stale.world().unwrap().tenant.as_deref(),
        Some(tenant.as_str())
    );
    let lanes = stale.data().get("lanes").unwrap().as_array().unwrap();
    assert_eq!(lanes.len(), 1);
    assert_eq!(
        lanes[0].as_object().unwrap().get("state").unwrap().as_str(),
        Some("Stale")
    );
    let page = call_with_golden(
        &dir,
        &["tape", "show", "--source", "cdc-wonder-1.02", "--limit=1"],
        tenant.as_str(),
        0,
        Some(include_str!("goldens/envelopes/tape_show.golden.json")),
    );
    assert_eq!(
        page.data().get("lanes").unwrap().as_array().unwrap().len(),
        2
    );
    let first = page.data().get("captures").unwrap().as_array().unwrap();
    assert_eq!(first.len(), 1);
    let entry = first[0].as_object().unwrap();
    assert_eq!(
        entry.get("entry_id").unwrap().as_str(),
        Some(committed[0].entry_id.to_string().as_str())
    );
    assert_eq!(
        entry.get("content_digest").unwrap().as_str(),
        Some(committed[0].entry.content_digest.to_hex().as_str())
    );
    let cursor = page
        .page()
        .unwrap()
        .list
        .as_ref()
        .unwrap()
        .next_cursor
        .as_ref()
        .unwrap();
    assert_eq!(cursor, "0");
    // A numeric sequence is a position in the selected source's history.
    // Sequence zero is the first WONDER capture, not a StatCan capture.
    assert!(page.next_actions().is_empty());
    for args in [
        vec![
            "tape",
            "show",
            "--source",
            "statcan-13-10-0768",
            "--cursor",
            cursor,
        ],
        vec!["tape", "show", "--cursor", "0", "--cursor=1"],
        vec!["tape", "show", "--limit=1", "--limit", "2"],
        vec![
            "tape",
            "status",
            "--source",
            "statcan-13-10-0768",
            "--source=cdc-wonder-1.02",
        ],
    ] {
        let rejected = call(&dir, &args, tenant.as_str(), 2);
        assert_eq!(rejected.refusal().unwrap().code.as_u16(), 346);
        assert!(rejected.data().get("captures").is_none());
    }
    let next = call(
        &dir,
        &[
            "tape",
            "show",
            "--source=cdc-wonder-1.02",
            "--limit",
            "1",
            "--cursor",
            cursor,
        ],
        tenant.as_str(),
        0,
    );
    let second = next.data().get("captures").unwrap().as_array().unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(
        second[0].as_object().unwrap().get("lane").unwrap().as_str(),
        Some(Section10Lane::WonderProvisionalOccurrence.slug())
    );
    assert!(
        next.page()
            .unwrap()
            .list
            .as_ref()
            .unwrap()
            .next_cursor
            .is_none()
    );
    assert_eq!(
        call(
            &dir,
            &["tape", "show", "--source=unknown"],
            tenant.as_str(),
            2
        )
        .refusal()
        .unwrap()
        .code
        .as_u16(),
        346
    );
    assert_eq!(
        call(&dir, &["tape", "status"], "another-tenant", 8)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        235
    );

    // A committed case that depends on the tape requires both heads in its refresh anchor.
    let mut store = FilesystemStore::open_read_write(&dir.join("ledger"), identity, keys).unwrap();
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Case,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let request = fdcare_ledger::ledger::AppendRequest {
        world: WorldKind::Sim,
        kind: fdcare_ledger::ledger::RecordKind::ClaimCommit,
        body_bytes: b"case-depends-on-capture".to_vec(),
        deps: vec![(CellId::Tape, last.seq)],
        recorded: fdcare_ledger::ledger::RecordTime::new(8_600_001, "test-clock", 0).unwrap(),
        metadata: fdcare_ledger::cas::MetadataContract::non_personal(),
        expected_seq: None,
    };
    let case = writer
        .append(&mut store, request, &mut NoopTraceSink)
        .unwrap();
    writer.close(&mut store).unwrap();
    // Append after reading the original two pages. The numeric cursor must
    // still continue after sequence zero, including the new release at equality.
    let mut writer = LedgerWriter::open(
        &mut store,
        WorldKind::Sim,
        CellId::Tape,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let captured = DcInstant::from_secs(8_639_999).unwrap();
    let moved = registry
        .record_endpoint_move(
            &mut store,
            &mut writer,
            &Section10Lane::WonderProvisionalResidence.lane_id(),
            VintageRef::mint("2026-W02").unwrap(),
            SnapshotId::parse("week-two").unwrap(),
            "https://example.invalid/retained/private-location".to_owned(),
            Digest32::blake3(b"second-manifest"),
            Digest32::blake3(b"second-content"),
            Digest32::blake3(b"second-terms"),
            captured,
            DcInstant::from_secs(8_640_000).unwrap(),
            fdcare_ledger::ledger::RecordTime::new(captured.as_micros(), "test-clock", 0).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    writer.close(&mut store).unwrap();
    drop(store);
    let resume = [
        "tape",
        "show",
        "--source=cdc-wonder-1.02",
        "--cursor",
        cursor,
    ];
    let premature = call_at(&dir, &resume, tenant.as_str(), 3, None, "8639999");
    assert_eq!(premature.refusal().unwrap().code.as_u16(), 248);
    let resumed = call(&dir, &resume, tenant.as_str(), 0);
    let tail = resumed.data().get("captures").unwrap().as_array().unwrap();
    assert_eq!(tail.len(), 2);
    assert_eq!(tail[0], second[0]);
    assert_eq!(
        tail[1]
            .as_object()
            .unwrap()
            .get("entry_id")
            .unwrap()
            .as_str(),
        Some(moved.entry_id.to_string().as_str())
    );
    assert!(!resumed.to_canonical_json().contains("private-location"));
    let both = call(&dir, &["ledger", "head"], tenant.as_str(), 0);
    for verb in ["show", "status"] {
        let filtered = call(
            &dir,
            &["tape", verb, "--source=cdc-wonder-1.02"],
            tenant.as_str(),
            0,
        );
        assert_eq!(filtered.anchor(), both.anchor());
    }
    let case_only = call(&dir, &["ledger", "head", "--cell=case"], tenant.as_str(), 0);
    assert_eq!(case_only.anchor(), both.anchor());
    assert_eq!(
        case_only.data().get("anchor_ref"),
        both.data().get("anchor_ref")
    );
    assert_eq!(case_only.anchor().heads.len(), 2);
    assert!(
        case_only
            .anchor()
            .heads
            .iter()
            .any(|head| head.cell == "CELL-CASE" && head.digest == case.digest.to_hex())
    );
    let selected = case_only.data().get("cells").unwrap().as_array().unwrap();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].as_str(), Some("CELL-CASE"));
    // Even an authentic old empty head fails closed when another cell refers beyond it.
    fs::write(&tape_head_file, empty_tape_head).unwrap();
    for verb in ["show", "status"] {
        let rolled_back = call(
            &dir,
            &["tape", verb, "--source=statcan-13-10-0768"],
            tenant.as_str(),
            6,
        );
        assert_eq!(rolled_back.refusal().unwrap().code.as_u16(), 232);
        assert!(rolled_back.data().get("lanes").is_none());
        assert!(rolled_back.data().get("captures").is_none());
    }
    assert_eq!(
        call(
            &dir,
            &["ledger", "head", "--cell", "case"],
            tenant.as_str(),
            6
        )
        .refusal()
        .unwrap()
        .code
        .as_u16(),
        232
    );

    fs::write(partition.join("identity"), b"damaged").unwrap();
    assert_eq!(
        call(&dir, &["ledger", "head"], tenant.as_str(), 8)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        235
    );
    assert_eq!(
        call(&dir, &["tape", "show"], tenant.as_str(), 8)
            .refusal()
            .unwrap()
            .code
            .as_u16(),
        235
    );
}
