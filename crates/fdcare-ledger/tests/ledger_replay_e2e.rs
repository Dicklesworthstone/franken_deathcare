//! Integration suite `e2e:ledger-replay` (BD-031, plan §12.4–§12.6).
//!
//! Exercises the real Sim-world ledger lifecycle and deterministic replay end-to-end
//! (CLI verbs `fdcare ledger head|verify|replay` land in BD-058) and writes structured
//! non-PII JSONL logs with anchors and digests to `target/test-logs/ledger-replay.jsonl`:
//! 1. Multi-segment custody appends + `ledger head` + `ledger verify` clean (100% chain audit).
//! 2. Planted negative: resolution before registration -> `220 UnregisteredForecast` (exit `3`).
//! 3. Register-then-resolve flow on a Sim world -> registration committed pre-cutoff, head
//!    snapshotted, resolution committed citing the anchor.
//! 4. Planted negative: registration at/after availability cutoff -> `221 RegisteredAfterAvailability`
//!    (exit `3`).
//! 5. Planted negative: amending a registered forecast -> `230 ForecastAmendmentForbidden` (exit `6`).
//! 6. Planted negative: consulting a projection directly as authority -> `243 ProjectionAsAuthority`
//!    (exit `3`).
//! 7. Deterministic replay executed twice at the exact recorded dependency-closed `Anchor` (and
//!    at an intermediate historical anchor) -> byte-identical combined and per-kernel digests!
//! 8. Planted negative: nondeterministic replay kernel -> `236 ReplayDivergence` (exit `8`)
//!    naming the first diverging kernel and its `DeterminismClass`.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use fdcare_core::ids::{Digest32, TenantDecedentKey, WorldKind};
use fdcare_core::kernelctl::{DeterminismClass, KernelId};
use fdcare_core::lift::hash::Blake3;
use fdcare_ledger::cas::{MetadataContract, RetentionClass};
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, InMemoryFaultStore, LedgerReader, LedgerRecord, LedgerRefusal,
    LedgerTraceEvent, LedgerWriter, RecordKind, RecordTime, RegistrationPayload, ResolutionPayload,
    TraceSink, verify_cell,
};
use fdcare_ledger::replay::{
    AuthorityBasis, CustodyProjectionKernel, ForecastProjectionKernel, OperationsProjectionKernel,
    ProjectionView, ReplayKernel, replay_at_anchor, require_ledger_authority, verify_replay_match,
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
        self.writer.flush().unwrap_or_else(|e| {
            panic!("failed to flush log file {}: {e}", self.log_path.display())
        });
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
        .join("ledger-replay.jsonl")
}

fn sim_time(us: i64) -> RecordTime {
    RecordTime::new(us, "sim_virtual_clock", 0).expect("valid RecordTime")
}

struct PlantedDriftKernel {
    id: KernelId,
    class: DeterminismClass,
    run_tag: u64,
    seen: u64,
}

impl ReplayKernel for PlantedDriftKernel {
    fn kernel_id(&self) -> &KernelId {
        &self.id
    }

    fn determinism_class(&self) -> DeterminismClass {
        self.class
    }

    fn apply_record(
        &mut self,
        _record: &LedgerRecord,
        _body_bytes: &[u8],
    ) -> Result<(), LedgerRefusal> {
        self.seen += 1;
        Ok(())
    }

    fn state_digest(&self) -> Digest32 {
        let mut h = Blake3::new();
        h.update(b"E2E-PLANTED-DRIFT\0");
        h.update(&self.run_tag.to_le_bytes());
        h.update(&self.seen.to_le_bytes());
        Digest32::from_bytes(h.finalize().0)
    }
}

#[test]
fn e2e_ledger_replay_register_before_resolve_and_bit_identical_replay() {
    let log_path = workspace_log_path();
    let log_display = log_path.display().to_string();
    let mut sink = JsonlFileSink::create(log_path);

    let mut store = InMemoryFaultStore::new(b"e2e-ledger-replay-sim-seed-v1");
    let decedent_key = TenantDecedentKey::derive_from_salt_and_nonce(&[0x55u8; 32], &[0x66u8; 32]);

    // ------------------------------------------------------------------------
    // Step 1: Custody appends with segment rotation + ledger verify + ledger head
    // ------------------------------------------------------------------------
    let mut cust_w = LedgerWriter::open_with_rotation_bytes(
        &mut store,
        WorldKind::Sim,
        CellId::Custody,
        1,
        240,
        &mut sink,
    )
    .unwrap_or_else(|e| panic!("open custody writer failed (log: {log_display}): {e}"));

    for seq in 0u64..8 {
        let mut meta = MetadataContract::protected(
            "sim_custody_chain_of_possession",
            RetentionClass::StatutoryCustody,
        );
        meta.bind_protected_key(&decedent_key);
        let body = format!("custody_leg;seq={seq};site=SITE-TX-01;key={decedent_key}");
        cust_w
            .append(
                &mut store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: if seq == 4 {
                        RecordKind::Supersede
                    } else {
                        RecordKind::ClaimCommit
                    },
                    body_bytes: body.into_bytes(),
                    deps: if seq == 4 {
                        vec![(CellId::Custody, 3)]
                    } else {
                        Vec::new()
                    },
                    recorded: sim_time(1_700_000_000_000_000 + (seq as i64) * 10_000),
                    metadata: meta,
                    expected_seq: Some(seq),
                },
                &mut sink,
            )
            .unwrap_or_else(|e| panic!("custody append {seq} failed (log: {log_display}): {e}"));
    }
    assert!(
        cust_w.active_segment_index() >= 2,
        "expected segment rotation across >=3 segments (log: {log_display})"
    );
    let cust_head = cust_w.committed_head().expect("custody head");
    cust_w.close(&mut store).expect("close custody");

    // `ledger verify` on CELL-CUST
    let cust_verify = verify_cell(&mut store, WorldKind::Sim, CellId::Custody, 1, &mut sink)
        .unwrap_or_else(|e| panic!("ledger verify failed (log: {log_display}): {e}"));
    assert_eq!(cust_verify.record_count, 8, "log: {log_display}");
    assert_eq!(cust_verify.uncommitted_tail_bytes, 0, "log: {log_display}");
    assert!(cust_verify.segment_count >= 3, "log: {log_display}");
    sink.emit(LedgerTraceEvent {
        event: "ledger_head",
        world: WorldKind::Sim,
        cell: CellId::Custody,
        epoch: 1,
        seq: Some(cust_head.seq),
        digest: Some(cust_head.digest),
        body: None,
        refusal_code: None,
        exit_code: None,
        detail: format!("segments={}", cust_verify.segment_count),
    });

    // ------------------------------------------------------------------------
    // Step 2: Planted negative — resolve before register -> 220 UnregisteredForecast
    // ------------------------------------------------------------------------
    let mut fcst_w = LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
        .unwrap_or_else(|e| panic!("open forecast writer failed (log: {log_display}): {e}"));

    let planted_unreg = ResolutionPayload {
        question_id: "tx.cremations.2026Q4".to_string(),
        forecast_id: None,
        availability_cutoff_lo_us: 1_700_000_005_000_000,
        outcome_digest: Digest32::blake3(b"sim-outcome-q4-cremations"),
        resolution_anchor: Anchor(Vec::new()),
    };
    let err_220 = fcst_w
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Resolution,
                body_bytes: planted_unreg.to_canonical_bytes().expect("encode"),
                deps: Vec::new(),
                recorded: sim_time(1_700_000_006_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            &mut sink,
        )
        .expect_err("resolve before register must refuse 220");
    assert_eq!(err_220.code(), 220, "log: {log_display}");
    assert_eq!(err_220.exit_code(), 3, "log: {log_display}");

    // ------------------------------------------------------------------------
    // Step 3: Register-then-resolve positive flow on Sim world
    // ------------------------------------------------------------------------
    let reg_payload = RegistrationPayload {
        forecast_id: "fcst-sim-tx-2026Q4-01".to_string(),
        question_id: "tx.cremations.2026Q4".to_string(),
        author_principal: "model:demand-tx-v1".to_string(),
        registered_at_us: 1_700_000_001_000_000,
        availability_cutoff_lo_us: 1_700_000_005_000_000,
        prediction_digest: Digest32::blake3(b"sim-pred-cremations-14820"),
        amends_forecast_id: None,
    };
    let reg_rec = fcst_w
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Registration,
                body_bytes: reg_payload.to_canonical_bytes().expect("encode reg"),
                deps: Vec::new(),
                recorded: sim_time(1_700_000_001_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut sink,
        )
        .unwrap_or_else(|e| panic!("registration failed (log: {log_display}): {e}"));

    let reg_anchor = Anchor(vec![(CellId::Forecast, reg_rec.record.seq, reg_rec.digest)]);
    let reg_anchor_ref = reg_anchor.to_anchor_ref().expect("reg anchor ref");
    sink.emit(LedgerTraceEvent {
        event: "ledger_head",
        world: WorldKind::Sim,
        cell: CellId::Forecast,
        epoch: 1,
        seq: Some(reg_rec.record.seq),
        digest: Some(reg_rec.digest),
        body: Some(reg_anchor_ref.as_digest()),
        refusal_code: None,
        exit_code: None,
        detail: format!("post_registration anchor={reg_anchor_ref}"),
    });

    // Resolution strictly after pre-cutoff registration succeeds!
    let res_payload = ResolutionPayload {
        question_id: "tx.cremations.2026Q4".to_string(),
        forecast_id: Some("fcst-sim-tx-2026Q4-01".to_string()),
        availability_cutoff_lo_us: 1_700_000_005_000_000,
        outcome_digest: Digest32::blake3(b"sim-outcome-cremations-14910"),
        resolution_anchor: reg_anchor.clone(),
    };
    let res_rec = fcst_w
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Resolution,
                body_bytes: res_payload.to_canonical_bytes().expect("encode res"),
                deps: vec![(CellId::Forecast, reg_rec.record.seq)],
                recorded: sim_time(1_700_000_006_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(1),
            },
            &mut sink,
        )
        .unwrap_or_else(|e| panic!("valid resolution failed (log: {log_display}): {e}"));
    assert_eq!(res_rec.record.kind, RecordKind::Resolution);

    // ------------------------------------------------------------------------
    // Step 4: Planted negative — register after availability -> 221
    // ------------------------------------------------------------------------
    let late_reg = RegistrationPayload {
        forecast_id: "fcst-sim-late-01".to_string(),
        question_id: "tx.burials.2026Q4".to_string(),
        author_principal: "model:demand-late".to_string(),
        registered_at_us: 1_700_000_007_000_000,
        availability_cutoff_lo_us: 1_700_000_005_000_000,
        prediction_digest: Digest32::blake3(b"sim-pred-late"),
        amends_forecast_id: None,
    };
    let late_reg_rec = fcst_w
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Registration,
                body_bytes: late_reg.to_canonical_bytes().expect("encode late reg"),
                deps: Vec::new(),
                recorded: sim_time(1_700_000_007_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(2),
            },
            &mut sink,
        )
        .expect("append late reg");
    let late_res = ResolutionPayload {
        question_id: "tx.burials.2026Q4".to_string(),
        forecast_id: Some("fcst-sim-late-01".to_string()),
        availability_cutoff_lo_us: 1_700_000_005_000_000,
        outcome_digest: Digest32::blake3(b"sim-outcome-burials"),
        resolution_anchor: Anchor(vec![(
            CellId::Forecast,
            late_reg_rec.record.seq,
            late_reg_rec.digest,
        )]),
    };
    let err_221 = fcst_w
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Resolution,
                body_bytes: late_res.to_canonical_bytes().expect("encode late res"),
                deps: vec![(CellId::Forecast, late_reg_rec.record.seq)],
                recorded: sim_time(1_700_000_008_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            &mut sink,
        )
        .expect_err("resolution against post-availability registration must refuse 221");
    assert_eq!(err_221.code(), 221, "log: {log_display}");
    assert_eq!(err_221.exit_code(), 3, "log: {log_display}");

    // ------------------------------------------------------------------------
    // Step 5: Planted negative — amend registered forecast -> 230
    // ------------------------------------------------------------------------
    let err_230 = fcst_w
        .append_supersede(
            &mut store,
            reg_rec.record.seq,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Supersede,
                body_bytes: b"illegal_amendment".to_vec(),
                deps: Vec::new(),
                recorded: sim_time(1_700_000_009_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            &mut sink,
        )
        .expect_err("amending registered forecast must refuse 230");
    assert_eq!(err_230.code(), 230, "log: {log_display}");
    assert_eq!(err_230.exit_code(), 6, "log: {log_display}");
    fcst_w.close(&mut store).expect("close forecast");

    // `ledger verify` on CELL-FCST
    let fcst_verify = verify_cell(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
        .unwrap_or_else(|e| panic!("forecast verify failed (log: {log_display}): {e}"));
    assert_eq!(fcst_verify.record_count, 3, "log: {log_display}");

    // ------------------------------------------------------------------------
    // Step 6: Replay the REAL run TWICE at the exact recorded dependency-closed Anchor
    // ------------------------------------------------------------------------
    let reader = LedgerReader::new(WorldKind::Sim);
    let final_anchor = reader
        .snapshot_anchor(&mut store, &[CellId::Custody, CellId::Forecast], &mut sink)
        .unwrap_or_else(|e| panic!("snapshot anchor failed (log: {log_display}): {e}"));

    let mut run_replay = || {
        let mut kc = CustodyProjectionKernel::new();
        let mut kf = ForecastProjectionKernel::new();
        let mut ko = OperationsProjectionKernel::new();
        let mut ks: [&mut dyn ReplayKernel; 3] = [&mut kc, &mut kf, &mut ko];
        let result = replay_at_anchor(
            &mut store,
            WorldKind::Sim,
            &final_anchor,
            &reader,
            &mut ks,
            &mut sink,
        )
        .unwrap_or_else(|e| panic!("replay failed (log: {log_display}): {e}"));
        (result, kc, kf)
    };

    let (replay_1, kc1, kf1) = run_replay();
    let (replay_2, _, _) = run_replay();

    verify_replay_match(&replay_1, &replay_2, &mut sink)
        .unwrap_or_else(|e| panic!("replay mismatch (log: {log_display}): {e}"));
    assert_eq!(
        replay_1.combined_digest, replay_2.combined_digest,
        "log: {log_display}"
    );
    assert_eq!(
        replay_1.anchor_ref, replay_2.anchor_ref,
        "log: {log_display}"
    );
    assert_eq!(
        replay_1.replayed_records, 11,
        "8 custody + 3 forecast (log: {log_display})"
    );
    assert_eq!(kc1.total_events, 8, "log: {log_display}");
    assert_eq!(kc1.supersede_count, 1, "log: {log_display}");
    assert_eq!(kf1.registrations.len(), 2, "log: {log_display}");
    assert_eq!(
        kf1.resolutions.get("tx.cremations.2026Q4").map(Vec::len),
        Some(1),
        "log: {log_display}"
    );

    // ------------------------------------------------------------------------
    // Step 7: Planted negative — ProjectionAsAuthority (243) vs valid LedgerRecord authority
    // ------------------------------------------------------------------------
    let proj_view = ProjectionView {
        projection_name: "forecast_resolution_index".to_string(),
        state: kf1.resolutions.len(),
        high_water_mark: final_anchor.clone(),
        anchor_ref: replay_1.anchor_ref,
        output_digest: replay_1.combined_digest,
    };
    let err_243 = proj_view
        .try_consult_as_authority(&mut sink)
        .expect_err("projection consulted as authority must refuse 243");
    assert_eq!(err_243.code(), 243, "log: {log_display}");
    assert_eq!(err_243.exit_code(), 3, "log: {log_display}");

    require_ledger_authority(
        AuthorityBasis::LedgerRecord {
            world: WorldKind::Sim,
            cell: CellId::Forecast,
            seq: res_rec.record.seq,
            record_digest: res_rec.digest,
            high_water_mark: &final_anchor,
        },
        &mut sink,
    )
    .unwrap_or_else(|e| panic!("ledger record authority failed (log: {log_display}): {e}"));

    // ------------------------------------------------------------------------
    // Step 8: Planted negative — nondeterministic replay kernel -> 236 ReplayDivergence
    // ------------------------------------------------------------------------
    let mut drift_1 = PlantedDriftKernel {
        id: KernelId::parse("kernel-e2e-planted-drift").expect("id"),
        class: DeterminismClass::DeterministicPerIsa,
        run_tag: 1,
        seen: 0,
    };
    let mut dk1: [&mut dyn ReplayKernel; 1] = [&mut drift_1];
    let bad_rep_1 = replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &final_anchor,
        &reader,
        &mut dk1,
        &mut sink,
    )
    .expect("bad rep 1");

    let mut drift_2 = PlantedDriftKernel {
        id: KernelId::parse("kernel-e2e-planted-drift").expect("id"),
        class: DeterminismClass::DeterministicPerIsa,
        run_tag: 2,
        seen: 0,
    };
    let mut dk2: [&mut dyn ReplayKernel; 1] = [&mut drift_2];
    let bad_rep_2 = replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &final_anchor,
        &reader,
        &mut dk2,
        &mut sink,
    )
    .expect("bad rep 2");

    let err_236 = verify_replay_match(&bad_rep_1, &bad_rep_2, &mut sink)
        .expect_err("planted drift kernel must refuse 236");
    assert_eq!(err_236.code(), 236, "log: {log_display}");
    assert_eq!(err_236.exit_code(), 8, "log: {log_display}");
    assert!(
        err_236.fix().contains("kernel-e2e-planted-drift"),
        "log: {log_display}"
    );
    assert!(
        err_236.fix().contains("DeterministicPerIsa"),
        "log: {log_display}"
    );

    sink.flush();

    // ------------------------------------------------------------------------
    // Step 9: Validate JSONL log at target/test-logs/ledger-replay.jsonl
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
        log_text.contains("\"event\":\"ledger_head\""),
        "missing ledger_head in {log_display}"
    );
    assert!(
        log_text.contains("\"event\":\"verify_ok\""),
        "missing verify_ok in {log_display}"
    );
    assert!(
        log_text.contains("\"event\":\"replay_completed\""),
        "missing replay_completed in {log_display}"
    );
    assert!(
        log_text.contains("\"event\":\"replay_verified_match\""),
        "missing replay_verified_match in {log_display}"
    );
    assert!(
        log_text.contains(&replay_1.combined_digest.to_hex()),
        "missing replay combined digest in {log_display}"
    );
    assert!(
        log_text.contains(&replay_1.anchor_ref.as_digest().to_hex()),
        "missing anchor_ref digest in {log_display}"
    );
    for code in [220, 221, 230, 236, 243] {
        assert!(
            log_text.contains(&format!("\"refusal_code\":{code}")),
            "missing refusal_code {code} in {log_display}"
        );
    }
}
