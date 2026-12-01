//! BD-061. Each invocation authenticates an actual provisioned tape from a new process.
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use fdcare_claim::envelope::{Envelope, VerifyOptions};
use fdcare_core::ids::{Digest32, TenantId, WorldKind};
use fdcare_core::time::DcInstant;
use fdcare_ledger::ledger::{CellId, CellMacKey, LedgerWriter, NoopTraceSink};
use fdcare_ledger::tape::{Section10Lane, TapeRegistry, populate_section_10_4_week_1_tape};
use fdcare_runtime::filesystem::{FilesystemStore, StoreIdentity};
use fdcare_world::binding::{WorldCatalog, WorldDescriptor, WorldSelector};

fn call(dir: &Path, args: &[&str], tenant: &str, exit: i32) -> Envelope {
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
        .env("SOURCE_DATE_EPOCH", "8640000")
        .output()
        .unwrap();
    let raw = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        out.status.code(),
        Some(exit),
        "{args:?}: {raw} {}",
        String::from_utf8_lossy(&out.stderr)
    );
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
    let mut store = FilesystemStore::create(&dir.join("ledger"), identity, keys).unwrap();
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
    assert!(empty_cell.anchor().heads.is_empty());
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

    let stale = call(
        &dir,
        &["tape", "status", "--source=statcan-13-10-0768"],
        tenant.as_str(),
        4,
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
    fs::write(
        dir.join("tape_status.golden.json"),
        format!("{}\n", stale.to_canonical_json()),
    )
    .unwrap();
    let page = call(
        &dir,
        &["tape", "show", "--source", "cdc-wonder-1.02", "--limit=1"],
        tenant.as_str(),
        0,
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
    fs::write(
        dir.join("tape_show.golden.json"),
        format!("{}\n", page.to_canonical_json()),
    )
    .unwrap();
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
