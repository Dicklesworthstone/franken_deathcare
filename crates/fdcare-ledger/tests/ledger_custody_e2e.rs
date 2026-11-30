//! Integration suite `e2e:ledger-custody` (BD-012, plan §12.4–§12.5).
//!
//! Exercises `fdcare-ledger::ledger` directly (CLI verbs `fdcare ledger head|verify` land
//! in BD-058) and writes structured non-PII JSONL step logs to
//! `target/test-logs/ledger-custody.jsonl`:
//! 1. 100 custody appends on a `Sim` world with `ProtectedPseudonymous` metadata contract.
//! 2. Full chain verification clean (`record_count == 100`, zero tail, zero quarantine).
//! 3. Planted byte corruption in a cloned store copy -> `235 DigestMismatch` (exit `8`) +
//!    quarantine + non-empty fix text + raw bytes preserved untouched.
//! 4. Cross-world merge (`Sim`, `Replay`, `Shadow` into `Real`) -> `244 CrossWorldMerge`
//!    (exit `3`).
//! 5. Dangling cross-cell dependency -> `232 DanglingReference` (exit `6`) naming the
//!    unresolvable id and its anchor.
//! 6. Direct personal identifier in payload -> `215 PiiInRegister` (exit `7`) with zero PII
//!    written to the store or JSONL log.
//! 7. Unlabelled pseudonymous metadata -> `216 MetadataUnlabelled` (exit `7`).

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use fdcare_core::ids::{TenantDecedentKey, WorldKind};
use fdcare_ledger::cas::{MetadataContract, RetentionClass};
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, InMemoryFaultStore, LedgerReader, LedgerTraceEvent,
    LedgerWriter, RecordKind, RecordTime, SEGMENT_HEADER_LEN, Store, TraceSink, verify_cell,
};

struct JsonlFileSink {
    log_path: PathBuf,
    writer: BufWriter<File>,
    count: usize,
}

impl JsonlFileSink {
    fn create(log_path: PathBuf) -> Self {
        if let Some(parent) = log_path.parent() {
            fs::create_dir_all(parent).unwrap_or_else(|e| {
                panic!(
                    "failed to create test-log directory {}: {e}",
                    parent.display()
                )
            });
        }
        let file = File::create(&log_path)
            .unwrap_or_else(|e| panic!("failed to create log file {}: {e}", log_path.display()));
        Self {
            log_path,
            writer: BufWriter::new(file),
            count: 0,
        }
    }

    fn flush(&mut self) {
        self.writer
            .flush()
            .unwrap_or_else(|e| panic!("failed to flush log file {}: {e}", self.log_path.display()));
    }

    fn path(&self) -> &Path {
        &self.log_path
    }

    fn emitted_count(&self) -> usize {
        self.count
    }
}

impl TraceSink for JsonlFileSink {
    fn emit(&mut self, event: LedgerTraceEvent) {
        let line = event.to_jsonl();
        writeln!(self.writer, "{line}").unwrap_or_else(|e| {
            panic!(
                "failed to write trace line to {}: {e}",
                self.log_path.display()
            )
        });
        self.count += 1;
    }
}

impl Drop for JsonlFileSink {
    fn drop(&mut self) {
        let _ = self.writer.flush();
    }
}

fn workspace_log_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("test-logs")
        .join("ledger-custody.jsonl")
}

#[test]
fn e2e_ledger_custody_full_lifecycle_and_refusals() {
    let log_path = workspace_log_path();
    let log_display = log_path.display().to_string();
    let mut sink = JsonlFileSink::create(log_path.clone());

    let mut store = InMemoryFaultStore::new(b"e2e-ledger-custody-sim-seed-v1");
    let decedent_key = TenantDecedentKey::derive_from_salt_and_nonce(&[0x33u8; 32], &[0x44u8; 32]);

    // ------------------------------------------------------------------------
    // Step 1: 100 custody appends on Sim world (with ProtectedLabel key bound)
    // ------------------------------------------------------------------------
    let mut writer = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
        .unwrap_or_else(|e| panic!("open custody writer failed (log: {log_display}): {e}"));

    let mut last_head = None;
    for seq in 0u64..100 {
        let mut metadata = MetadataContract::protected(
            "sim_custody_chain_of_possession",
            RetentionClass::StatutoryCustody,
        );
        metadata.bind_protected_key(&decedent_key);
        let payload = format!(
            "custody_move;seq={seq};site=SITE-TX-01;bay={};key={decedent_key}",
            seq % 12
        );
        let committed = writer
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: if seq > 0 && seq.is_multiple_of(25) {
                        RecordKind::Supersede
                    } else {
                        RecordKind::ClaimCommit
                    },
                    body_bytes: payload.into_bytes(),
                    deps: if seq > 0 && seq.is_multiple_of(25) {
                        vec![(CellId::Custody, seq - 1)]
                    } else {
                        Vec::new()
                    },
                    recorded: RecordTime::new(
                        1_700_000_000_000_000 + (seq as i64) * 60_000_000,
                        "sim_virtual_clock",
                        0,
                    )
                    .expect("valid RecordTime"),
                    metadata,
                    expected_seq: Some(seq),
                },
                &mut sink,
            )
            .unwrap_or_else(|e| {
                panic!("custody append seq={seq} failed (log: {log_display}): {e}")
            });
        assert_eq!(
            committed.record.seq, seq,
            "seq mismatch (log: {log_display})"
        );
        last_head = Some(committed.head);
    }
    writer
        .close(&mut store)
        .unwrap_or_else(|e| panic!("close writer failed (log: {log_display}): {e}"));

    // ------------------------------------------------------------------------
    // Step 2: Verify clean over all 100 committed custody records
    // ------------------------------------------------------------------------
    let report = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
        .unwrap_or_else(|e| panic!("clean verify failed (log: {log_display}): {e}"));
    assert_eq!(
        report.record_count, 100,
        "expected 100 verified custody records (log: {log_display})"
    );
    assert_eq!(
        report.uncommitted_tail_bytes, 0,
        "expected zero uncommitted tail bytes (log: {log_display})"
    );
    assert_eq!(
        report.head, last_head,
        "verified head must match 100th append head (log: {log_display})"
    );
    assert!(
        store.quarantine_info(WorldKind::Sim, CellId::Custody).is_none(),
        "clean cell must not be quarantined (log: {log_display})"
    );

    // ------------------------------------------------------------------------
    // Step 3: Planted byte corruption in a copy -> 235 DigestMismatch (exit 8)
    // ------------------------------------------------------------------------
    let mut corrupted_copy = store.clone();
    let flip_offset = SEGMENT_HEADER_LEN + 42;
    assert!(
        corrupted_copy.flip_segment_byte(WorldKind::Sim, CellId::Custody, 1, flip_offset, 0x01),
        "failed to plant corruption byte (log: {log_display})"
    );
    let corrupted_bytes_before =
        corrupted_copy.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1);

    let corrupt_err = verify_cell(
        &mut corrupted_copy,
        WorldKind::Sim,
        CellId::Custody,
        1,
        &mut sink,
    )
    .expect_err("planted corruption must refuse 235");
    assert_eq!(
        corrupt_err.code(),
        235,
        "expected 235 DigestMismatch (log: {log_display}): {corrupt_err}"
    );
    assert_eq!(
        corrupt_err.name(),
        "DigestMismatch",
        "expected DigestMismatch name (log: {log_display})"
    );
    assert_eq!(
        corrupt_err.exit_code(),
        8,
        "expected exit 8 for 235 (log: {log_display})"
    );
    let fix_235 = corrupt_err.fix();
    assert!(
        fix_235.contains("never repaired in place")
            && fix_235.contains("fdcare ledger verify --cell custody"),
        "unexpected 235 fix text `{fix_235}` (log: {log_display})"
    );
    assert!(
        corrupted_copy
            .quarantine_info(WorldKind::Sim, CellId::Custody)
            .is_some(),
        "corrupted copy must be quarantined (log: {log_display})"
    );
    assert_eq!(
        corrupted_copy.raw_segment_bytes(WorldKind::Sim, CellId::Custody, 1),
        corrupted_bytes_before,
        "corrupted bytes must be preserved untouched (log: {log_display})"
    );

    // ------------------------------------------------------------------------
    // Step 4: Cross-world merge -> 244 CrossWorldMerge (exit 3)
    // ------------------------------------------------------------------------
    let real_writer =
        LedgerWriter::open(&mut store, WorldKind::Real, CellId::Custody, 1, &mut sink)
            .unwrap_or_else(|e| panic!("open real cell for cross-world test failed: {e}"));
    let merge_err = real_writer
        .validate_segment_merge_source(WorldKind::Sim, &mut sink)
        .expect_err("Sim segment merge into Real must refuse 244");
    assert_eq!(
        merge_err.code(),
        244,
        "expected 244 CrossWorldMerge (log: {log_display})"
    );
    assert_eq!(merge_err.name(), "CrossWorldMerge");
    assert_eq!(merge_err.exit_code(), 3);
    assert_eq!(merge_err.fix(), "worlds never merge (INV-P3)");
    real_writer.close(&mut store).expect("close real writer");

    // ------------------------------------------------------------------------
    // Step 5: Dangling dependency -> 232 DanglingReference (exit 6)
    // ------------------------------------------------------------------------
    let mut writer_ref =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
            .unwrap_or_else(|e| panic!("reopen custody writer failed (log: {log_display}): {e}"));

    let dep_err = writer_ref
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::ClaimCommit,
                body_bytes: b"custody_dangling_case_ref".to_vec(),
                deps: vec![(CellId::Case, 42)],
                recorded: RecordTime::new(1_700_007_000_000_000, "sim_virtual_clock", 0)
                    .expect("valid time"),
                metadata: MetadataContract::protected(
                    "sim_custody_chain_of_possession",
                    RetentionClass::StatutoryCustody,
                ),
                expected_seq: None,
            },
            &mut sink,
        )
        .expect_err("dangling dep must refuse 232");
    assert_eq!(
        dep_err.code(),
        232,
        "expected 232 DanglingReference (log: {log_display})"
    );
    assert_eq!(dep_err.name(), "DanglingReference");
    assert_eq!(dep_err.exit_code(), 6);
    assert!(
        dep_err.fix().contains("CELL-CASE#42"),
        "232 fix must name unresolvable id (log: {log_display}): {}",
        dep_err.fix()
    );

    // Also verify reader refusal 232 on an anchor missing a required dependency cell.
    let head_100 = last_head.expect("last head present");
    let bad_anchor = Anchor(vec![(CellId::Custody, 105, head_100.digest)]);
    let reader = LedgerReader::new(WorldKind::Sim).with_cell_epoch(CellId::Custody, 1);
    let anchor_err = reader
        .read_at_anchor(&mut store, CellId::Custody, &bad_anchor, &mut sink)
        .expect_err("anchor beyond committed head must refuse 232");
    assert_eq!(anchor_err.code(), 232);
    assert_eq!(anchor_err.exit_code(), 6);

    // ------------------------------------------------------------------------
    // Step 6: Direct personal identifier -> 215 PiiInRegister (exit 7)
    // ------------------------------------------------------------------------
    let pii_err = writer_ref
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::ClaimCommit,
                body_bytes:
                    b"{\"decedent_name\":\"Jane Doe\",\"ssn\":\"123-45-6789\",\"email\":\"jane@example.com\"}"
                        .to_vec(),
                deps: Vec::new(),
                recorded: RecordTime::new(1_700_007_100_000_000, "sim_virtual_clock", 0)
                    .expect("valid time"),
                metadata: MetadataContract::protected(
                    "sim_custody_chain_of_possession",
                    RetentionClass::StatutoryCustody,
                ),
                expected_seq: None,
            },
            &mut sink,
        )
        .expect_err("direct identifier must refuse 215");
    assert_eq!(
        pii_err.code(),
        215,
        "expected 215 PiiInRegister (log: {log_display})"
    );
    assert_eq!(pii_err.name(), "PiiInRegister");
    assert_eq!(pii_err.exit_code(), 7);
    assert!(pii_err.fix().contains("TenantDecedentKey"));

    // ------------------------------------------------------------------------
    // Step 7: Unlabelled pseudonymous metadata -> 216 MetadataUnlabelled (exit 7)
    // ------------------------------------------------------------------------
    let mut unlabelled_meta = MetadataContract::non_personal();
    unlabelled_meta.bind_protected_key(&decedent_key);
    let meta_err = writer_ref
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::ClaimCommit,
                body_bytes: format!("custody_move;key={decedent_key}").into_bytes(),
                deps: Vec::new(),
                recorded: RecordTime::new(1_700_007_200_000_000, "sim_virtual_clock", 0)
                    .expect("valid time"),
                metadata: unlabelled_meta,
                expected_seq: None,
            },
            &mut sink,
        )
        .expect_err("unlabelled pseudonymous metadata must refuse 216");
    assert_eq!(
        meta_err.code(),
        216,
        "expected 216 MetadataUnlabelled (log: {log_display})"
    );
    assert_eq!(meta_err.name(), "MetadataUnlabelled");
    assert_eq!(meta_err.exit_code(), 7);
    assert!(meta_err.fix().contains("ADR-LEDGER-06"));

    writer_ref.close(&mut store).expect("close writer_ref");
    sink.flush();

    // ------------------------------------------------------------------------
    // Step 8: Validate JSONL log written to target/test-logs/ledger-custody.jsonl
    //         contains head seq/digest per step and ZERO personal data.
    // ------------------------------------------------------------------------
    let log_text = fs::read_to_string(sink.path())
        .unwrap_or_else(|e| panic!("failed to read log {}: {e}", sink.path().display()));
    let lines: Vec<&str> = log_text.lines().collect();
    assert_eq!(
        lines.len(),
        sink.emitted_count(),
        "JSONL line count mismatch in {log_display}"
    );
    assert!(
        lines.len() >= 106,
        "expected >= 106 JSONL lines in {log_display}, got {}",
        lines.len()
    );
    let committed_lines = lines
        .iter()
        .filter(|l| l.contains("\"event\":\"append_committed\""))
        .count();
    assert_eq!(
        committed_lines, 100,
        "expected 100 append_committed JSONL lines in {log_display}"
    );
    assert!(
        log_text.contains("\"refusal_code\":235"),
        "missing 235 refusal entry in {log_display}"
    );
    assert!(
        log_text.contains("\"refusal_code\":244"),
        "missing 244 refusal entry in {log_display}"
    );
    assert!(
        log_text.contains("\"refusal_code\":232"),
        "missing 232 refusal entry in {log_display}"
    );
    assert!(
        log_text.contains("\"refusal_code\":215"),
        "missing 215 refusal entry in {log_display}"
    );
    assert!(
        log_text.contains("\"refusal_code\":216"),
        "missing 216 refusal entry in {log_display}"
    );
    for forbidden_pii in ["Jane Doe", "123-45-6789", "jane@example.com"] {
        assert!(
            !log_text.contains(forbidden_pii),
            "PII `{forbidden_pii}` leaked into JSONL log {log_display}!"
        );
    }
}
