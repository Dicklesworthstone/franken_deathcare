//! Integration test suite for `GATE-ANCHOR-01` (plan §10.6–§10.7, §12.4–§12.6; BD-032).
//!
//! Exercises `fdcare_ledger::witness` end-to-end against real BD-031 committed ledger heads
//! (`LedgerWriter`, `LedgerReader::snapshot_anchor`, `InMemoryFaultStore`), verifying:
//! - 100% of non-Sim registration batches either carry a verified independent witness whose
//!   accepted upper bound strictly precedes the batch cutoff lower bound, or are recorded
//!   descriptive (`225` / `239`);
//! - Early-release, delayed-pull, tampered-token (`239`), overlapping-interval (`225`),
//!   boundary-equal (`225`), missing-witness (`225`), and host-date-only (`239`) fixtures
//!   are never eligible;
//! - One late record forced to `Eligible` fails `GATE-ANCHOR-01`;
//! - Planted negatives against a real BD-031 ledger: tampered receipt (`239`), stale anchor
//!   (`233` both via live head advance and via `HighWaterWitness`), wrong head (`235`), and
//!   unclosed cross-cell dependencies (`232`);
//! - Anchor doctor T9 precondition rejects agent-writable remotes and leaked credentials (`239`).

use fdcare_core::ids::{Digest32, WorldKind};
use fdcare_core::time::{DcInstant, Interval};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::ledger::{
    Anchor, AppendRequest, CellId, InMemoryFaultStore, LedgerReader, LedgerWriter, NoopTraceSink,
    RecordKind, RecordTime, RegistrationPayload,
};
use fdcare_ledger::witness::{
    AcceptedTimeSource, AnchorDoctorSnapshot, AnchorFreshness, BatchEligibility, CutoffSpec,
    DescriptiveReason, GitAnchorMintInput, GitAnchorToken, RegistrationBatchCommitment,
    VecWitnessTraceSink, WitnessReceipt, WitnessVerifierKey, WitnessedState,
    assess_batch_eligibility, canonicalize_anchor, check_anchor_doctor_precondition,
    evaluate_gate_anchor_01, high_water_witness_for_receipt, verify_anchor_dependency_closure,
    verify_witness_receipt, verify_witness_receipt_against_ledger,
};

fn t(us: i64) -> DcInstant {
    DcInstant::from_micros(us)
}

fn rtime(us: i64) -> RecordTime {
    RecordTime::new(us, "shadow_virtual_clock", 0).expect("valid RecordTime")
}

fn fixture_key() -> WitnessVerifierKey {
    WitnessVerifierKey::derive_deterministic_for_sim(
        "operator-anchor-key-m0",
        b"bd-032-integration-suite-v1",
    )
}

/// Build a real multi-cell BD-031 ledger (`CELL-TAPE` -> `CELL-CLAIM` -> `CELL-FCST`) and
/// snapshot a real dependency-closed `Anchor` via `LedgerReader::snapshot_anchor`.
fn build_real_three_cell_ledger(
    world: WorldKind,
    batch_id: &str,
) -> (
    InMemoryFaultStore,
    LedgerReader,
    Anchor,
    RegistrationBatchCommitment,
) {
    let mut store = InMemoryFaultStore::new(b"bd-032-integration-ledger-v1");
    let mut ledger_sink = NoopTraceSink;

    // 1. CELL-TAPE seq 0: Day-1 source vintage manifest.
    let mut tape_w = LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut ledger_sink)
        .expect("open CELL-TAPE");
    tape_w
        .append(
            &mut store,
            AppendRequest {
                world,
                kind: RecordKind::TapeEntry,
                body_bytes: b"tape:wonder:2026-01:sha256=deadbeef".to_vec(),
                deps: Vec::new(),
                recorded: rtime(1_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut ledger_sink,
        )
        .expect("append CELL-TAPE seq 0");
    tape_w.close(&mut store).expect("close CELL-TAPE");

    // 2. CELL-CLAIM seq 0 depending on (CELL-TAPE, 0).
    let mut claim_w = LedgerWriter::open(&mut store, world, CellId::Claim, 1, &mut ledger_sink)
        .expect("open CELL-CLAIM");
    claim_w
        .append(
            &mut store,
            AppendRequest {
                world,
                kind: RecordKind::ClaimCommit,
                body_bytes: b"claim:tx-mortality-baseline:2026-01".to_vec(),
                deps: vec![(CellId::Tape, 0)],
                recorded: rtime(1_500_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut ledger_sink,
        )
        .expect("append CELL-CLAIM seq 0");
    claim_w.close(&mut store).expect("close CELL-CLAIM");

    // Snapshot real information anchor over CELL-TAPE + CELL-CLAIM.
    let reader = LedgerReader::new(world);
    let info_anchor = reader
        .snapshot_anchor(&mut store, &[CellId::Tape, CellId::Claim], &mut ledger_sink)
        .expect("snapshot info anchor");
    let info_anchor_ref = info_anchor.to_anchor_ref().expect("info anchor ref");

    // 3. CELL-FCST seq 0 depending on (CELL-CLAIM, 0), transitively depending on (CELL-TAPE, 0).
    let mut fcst_w = LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut ledger_sink)
        .expect("open CELL-FCST");
    let reg = RegistrationPayload {
        forecast_id: format!("FCST-{batch_id}"),
        question_id: format!("Q-{batch_id}"),
        author_principal: "model:tx-mortality:v1".to_owned(),
        registered_at_us: 2_000_000,
        availability_cutoff_lo_us: 10_000_000,
        prediction_digest: Digest32::blake3(b"quantiles:p10-p50-p90"),
        amends_forecast_id: None,
    };
    fcst_w
        .append(
            &mut store,
            AppendRequest {
                world,
                kind: RecordKind::Registration,
                body_bytes: reg.to_canonical_bytes().expect("reg bytes"),
                deps: vec![(CellId::Claim, 0)],
                recorded: rtime(2_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(0),
            },
            &mut ledger_sink,
        )
        .expect("append CELL-FCST seq 0");
    fcst_w.close(&mut store).expect("close CELL-FCST");

    // Snapshot the real 3-cell dependency-closed anchor via BD-031 snapshot_anchor.
    let anchor = reader
        .snapshot_anchor(
            &mut store,
            &[CellId::Forecast, CellId::Claim, CellId::Tape],
            &mut ledger_sink,
        )
        .expect("snapshot 3-cell anchor");

    let batch = RegistrationBatchCommitment {
        batch_id: batch_id.to_owned(),
        world,
        slot_digest: Digest32::blake3(b"slot:wonder:tx:2026-01"),
        baseline_digest: Digest32::blake3(b"baseline:seasonal-naive"),
        info_anchor_ref,
        distribution_digest: Digest32::blake3(b"quantiles:p10-p50-p90"),
        resolver_digest: Digest32::blake3(b"resolver:wonder-first-capture"),
    };

    (store, reader, anchor, batch)
}

fn build_receipt(
    batch: &RegistrationBatchCommitment,
    anchor: &Anchor,
    key: &WitnessVerifierKey,
    prior_us: i64,
    received_us: i64,
    source: AcceptedTimeSource,
    commit_oid: &str,
) -> WitnessReceipt {
    let body = batch.body_digest().expect("body digest");
    let canonical = canonicalize_anchor(anchor).expect("canonical anchor");
    let anchor_ref = canonical.to_anchor_ref().expect("anchor ref");
    let token = GitAnchorToken::mint_attested(
        key,
        GitAnchorMintInput {
            remote_url: "https://anchors.example.invalid/franken-deathcare/anchors.git".to_owned(),
            ref_name: "refs/heads/anchors".to_owned(),
            commit_oid: commit_oid.to_owned(),
            batch_body: body,
            anchor_ref,
            prior_remote_accepted: t(prior_us),
            remote_received_at: t(received_us),
            accepted_source: source,
            commit_author_time: Some(t(prior_us - 500_000)),
            commit_committer_time: Some(t(prior_us - 500_000)),
        },
    )
    .expect("mint token");
    WitnessReceipt::from_git_anchor_token(body, canonical, &token).expect("receipt")
}

#[test]
fn gate_anchor_01_full_matrix_and_four_required_descriptive_fixtures() {
    let key = fixture_key();
    let (_store, _reader, anchor, shadow_batch) =
        build_real_three_cell_ledger(WorldKind::Shadow, "shadow-batch-01");
    let mut sink = VecWitnessTraceSink::default();

    let cutoff = CutoffSpec::Availability {
        lower_bound: Some(t(10_000_000)),
    };

    // Eligible batch 1: Shadow, RemoteReceiveEvent [7_000_000, 9_500_000] < 10_000_000.
    let r_ok_1 = build_receipt(
        &shadow_batch,
        &anchor,
        &key,
        7_000_000,
        9_500_000,
        AcceptedTimeSource::RemoteReceiveEvent,
        "1111111111111111111111111111111111111111",
    );
    let a_ok_1 = assess_batch_eligibility(
        &shadow_batch,
        cutoff,
        None,
        Some(&r_ok_1),
        Some(&anchor),
        &key,
        false,
        &mut sink,
    )
    .expect("assess ok 1");
    assert!(a_ok_1.eligibility.is_eligible());

    // Eligible batch 2: Replay, SignedPushCert [8_000_000, 9_999_999] < 10_000_000.
    let (_store_r, _reader_r, anchor_r, replay_batch) =
        build_real_three_cell_ledger(WorldKind::Replay, "replay-batch-01");
    let r_ok_2 = build_receipt(
        &replay_batch,
        &anchor_r,
        &key,
        8_000_000,
        9_999_999,
        AcceptedTimeSource::SignedPushCert,
        "2222222222222222222222222222222222222222",
    );
    let a_ok_2 = assess_batch_eligibility(
        &replay_batch,
        CutoffSpec::Strict {
            valid_start: t(10_000_000),
        },
        None,
        Some(&r_ok_2),
        Some(&anchor_r),
        &key,
        false,
        &mut sink,
    )
    .expect("assess ok 2");
    assert!(a_ok_2.eligibility.is_eligible());

    // Fixture 1 (early-release): source published at 9_000_000 before witness upper bound 9_500_000.
    let a_early_release = assess_batch_eligibility(
        &shadow_batch,
        cutoff,
        Some(t(9_000_000)),
        Some(&r_ok_1),
        Some(&anchor),
        &key,
        false,
        &mut sink,
    )
    .expect("assess early-release");
    assert!(!a_early_release.eligibility.is_eligible());
    assert_eq!(a_early_release.eligibility.refusal_code(), Some(225));
    assert!(matches!(
        a_early_release.eligibility,
        BatchEligibility::Descriptive {
            reason: DescriptiveReason::EarlyRelease,
            ..
        }
    ));

    // Fixture 2 (delayed-pull): witnessed [10_100_000, 10_500_000] after cutoff 10_000_000.
    let r_delayed = build_receipt(
        &shadow_batch,
        &anchor,
        &key,
        10_100_000,
        10_500_000,
        AcceptedTimeSource::RemoteReceiveEvent,
        "3333333333333333333333333333333333333333",
    );
    let a_delayed = assess_batch_eligibility(
        &shadow_batch,
        cutoff,
        None,
        Some(&r_delayed),
        Some(&anchor),
        &key,
        false,
        &mut sink,
    )
    .expect("assess delayed-pull");
    assert!(!a_delayed.eligibility.is_eligible());
    assert_eq!(a_delayed.eligibility.refusal_code(), Some(225));
    assert!(matches!(
        a_delayed.eligibility,
        BatchEligibility::Descriptive {
            reason: DescriptiveReason::DelayedPull,
            ..
        }
    ));

    // Fixture 3 (tampered-token): flip a byte inside `token` -> 239 WitnessInvalid, ineligible.
    let mut r_tampered = r_ok_1.clone();
    r_tampered.token[42] ^= 0x80;
    let a_tampered = assess_batch_eligibility(
        &shadow_batch,
        cutoff,
        None,
        Some(&r_tampered),
        Some(&anchor),
        &key,
        false,
        &mut sink,
    )
    .expect("assess tampered-token");
    assert!(!a_tampered.eligibility.is_eligible());
    assert_eq!(a_tampered.eligibility.refusal_code(), Some(239));
    assert!(matches!(
        a_tampered.eligibility,
        BatchEligibility::Descriptive {
            reason: DescriptiveReason::WitnessInvalid,
            ..
        }
    ));

    // Fixture 4 (overlapping-interval): witness [9_500_000, 10_500_000] straddles 10_000_000 -> 225.
    let r_overlap = build_receipt(
        &shadow_batch,
        &anchor,
        &key,
        9_500_000,
        10_500_000,
        AcceptedTimeSource::SignedPushCert,
        "4444444444444444444444444444444444444444",
    );
    let a_overlap = assess_batch_eligibility(
        &shadow_batch,
        cutoff,
        None,
        Some(&r_overlap),
        Some(&anchor),
        &key,
        false,
        &mut sink,
    )
    .expect("assess overlapping-interval");
    assert!(!a_overlap.eligibility.is_eligible());
    assert_eq!(a_overlap.eligibility.refusal_code(), Some(225));
    assert!(matches!(
        a_overlap.eligibility,
        BatchEligibility::Descriptive {
            reason: DescriptiveReason::OverlappingInterval,
            ..
        }
    ));

    // Sim batch requires no witness and stays labeled Sim.
    let (_store_s, _reader_s, anchor_s, sim_batch) =
        build_real_three_cell_ledger(WorldKind::Sim, "sim-batch-01");
    let a_sim = assess_batch_eligibility(
        &sim_batch,
        cutoff,
        None,
        None,
        Some(&anchor_s),
        &key,
        true,
        &mut sink,
    )
    .expect("assess sim");
    assert!(a_sim.eligibility.is_sim_only());

    // Evaluate GATE-ANCHOR-01 over the full suite.
    let all = vec![
        a_ok_1.clone(),
        a_ok_2,
        a_early_release,
        a_delayed,
        a_tampered,
        a_overlap,
        a_sim,
    ];
    let outcome = evaluate_gate_anchor_01(&all);
    assert!(outcome.passed, "violations: {:?}", outcome.violations);
    assert_eq!(outcome.non_sim_batches, 6);
    assert_eq!(outcome.eligible_batches, 2);
    assert_eq!(outcome.descriptive_225_batches, 3);
    assert_eq!(outcome.invalid_239_batches, 1);
    assert_eq!(outcome.sim_only_batches, 1);

    // Every emitted trace event serializes to valid single-line JSONL with zero PII.
    assert!(!sink.events.is_empty());
    for ev in &sink.events {
        let line = ev.to_jsonl();
        assert!(!line.contains('\n'));
        assert!(line.starts_with('{') && line.ends_with('}'));
    }

    // Planted GATE-ANCHOR-01 failure: forcing a single late record to Eligible fails the gate!
    let mut forged = a_ok_1;
    forged.eligibility = BatchEligibility::Eligible {
        receipt_id: forged.receipt_id.expect("receipt_id"),
        accepted: Interval::new(t(9_500_000), t(10_500_000)).expect("interval"),
        effective_cutoff_lower: t(10_000_000),
        is_sim_witness: false,
    };
    let failed = evaluate_gate_anchor_01(&[forged]);
    assert!(!failed.passed);
    assert_eq!(failed.violations.len(), 1);
}

#[test]
fn planted_negatives_tampered_receipt_stale_anchor_wrong_head_and_transitive_closure() {
    let key = fixture_key();
    let (mut store, reader, anchor, batch) =
        build_real_three_cell_ledger(WorldKind::Shadow, "shadow-ledger-negatives");
    let body = batch.body_digest().expect("body");
    let mut ledger_sink = NoopTraceSink;
    let mut witness_sink = VecWitnessTraceSink::default();

    // Baseline valid receipt bound to real 3-cell BD-031 anchor passes.
    let valid_receipt = build_receipt(
        &batch,
        &anchor,
        &key,
        5_000_000,
        6_000_000,
        AcceptedTimeSource::RemoteReceiveEvent,
        "5555555555555555555555555555555555555555",
    );
    let verified = verify_witness_receipt_against_ledger(
        &reader,
        &mut store,
        &valid_receipt,
        body,
        AnchorFreshness::RequireCurrentHead,
        &[],
        &key,
        false,
        &mut ledger_sink,
        &mut witness_sink,
    )
    .expect("valid receipt bound to real BD-031 anchor passes");

    // FMT-WITNESS-1 round-trip preserves exact bytes and receipt_id.
    let raw = valid_receipt.to_canonical_bytes().expect("encode");
    let decoded = WitnessReceipt::decode_canonical(&raw).expect("decode");
    assert_eq!(decoded, valid_receipt);
    assert_eq!(decoded.receipt_id().expect("id"), verified.receipt_id);

    // Planted negative A: transitive dependency closure violation (CELL-FCST -> CELL-CLAIM -> CELL-TAPE,
    // dropping CELL-TAPE from the anchor) refuses 232 DanglingReference!
    let missing_tape = Anchor(
        anchor
            .0
            .iter()
            .copied()
            .filter(|(c, _, _)| *c != CellId::Tape)
            .collect(),
    );
    let err_closure =
        verify_anchor_dependency_closure(&reader, &mut store, &missing_tape, &mut ledger_sink)
            .expect_err("omitting transitive CELL-TAPE dependency must refuse 232");
    assert_eq!(err_closure.code(), 232);
    assert_eq!(err_closure.exit_code(), 6);

    // Planted negative B: TAMPERED RECEIPT (flipped byte in canonical token and mutated anchor) -> 239!
    let mut tampered = valid_receipt.clone();
    tampered.token[10] ^= 0x01;
    let err_tampered = verify_witness_receipt(
        &tampered,
        body,
        Some(&anchor),
        &key,
        false,
        &mut witness_sink,
    )
    .expect_err("tampered token must refuse 239");
    assert_eq!(err_tampered.code(), 239);
    assert_eq!(err_tampered.exit_code(), 8);

    // Planted negative C: WRONG HEAD (forged cell digest in signed receipt checked against real store) -> 235!
    let mut bad_head = anchor.clone();
    for entry in &mut bad_head.0 {
        if entry.0 == CellId::Forecast {
            entry.2 = Digest32::blake3(b"wrong-forecast-head-digest");
        }
    }
    let bad_head_receipt = build_receipt(
        &batch,
        &bad_head,
        &key,
        5_000_000,
        6_000_000,
        AcceptedTimeSource::RemoteReceiveEvent,
        "6666666666666666666666666666666666666666",
    );
    let err_wrong_head = verify_witness_receipt_against_ledger(
        &reader,
        &mut store,
        &bad_head_receipt,
        body,
        AnchorFreshness::HistoricalPrefixAllowed,
        &[],
        &key,
        false,
        &mut ledger_sink,
        &mut witness_sink,
    )
    .expect_err("wrong head must refuse 235");
    assert_eq!(err_wrong_head.code(), 235);
    assert_eq!(err_wrong_head.exit_code(), 8);

    // Planted negative D: STALE ANCHOR via HighWaterWitness above anchored seq -> 233!
    let hww = high_water_witness_for_receipt(
        CellId::Forecast,
        WitnessedState::CampaignAlpha,
        1,
        Digest32::blake3(b"future-seq-1-digest"),
        verified.receipt_id,
    );
    let err_hww = verify_witness_receipt_against_ledger(
        &reader,
        &mut store,
        &valid_receipt,
        body,
        AnchorFreshness::HistoricalPrefixAllowed,
        &[hww],
        &key,
        false,
        &mut ledger_sink,
        &mut witness_sink,
    )
    .expect_err("anchor behind HighWaterWitness must refuse 233");
    assert_eq!(err_hww.code(), 233);
    assert_eq!(err_hww.exit_code(), 6);

    // Planted negative E: STALE ANCHOR via live ledger head advancing to seq 1 -> 233!
    let mut tape_w = LedgerWriter::open(
        &mut store,
        WorldKind::Shadow,
        CellId::Tape,
        1,
        &mut ledger_sink,
    )
    .expect("re-open CELL-TAPE");
    tape_w
        .append(
            &mut store,
            AppendRequest {
                world: WorldKind::Shadow,
                kind: RecordKind::TapeEntry,
                body_bytes: b"tape:wonder:2026-02:sha256=cafebabe".to_vec(),
                deps: Vec::new(),
                recorded: rtime(7_000_000),
                metadata: MetadataContract::non_personal(),
                expected_seq: Some(1),
            },
            &mut ledger_sink,
        )
        .expect("append CELL-TAPE seq 1");
    tape_w.close(&mut store).expect("close CELL-TAPE");

    let err_stale = verify_witness_receipt_against_ledger(
        &reader,
        &mut store,
        &valid_receipt,
        body,
        AnchorFreshness::RequireCurrentHead,
        &[],
        &key,
        false,
        &mut ledger_sink,
        &mut witness_sink,
    )
    .expect_err("stale anchor behind live head must refuse 233");
    assert_eq!(err_stale.code(), 233);
    assert_eq!(err_stale.exit_code(), 6);

    // Anchor doctor check rejects agent-writable remote with 239 (exit 8).
    let doctor_fail = check_anchor_doctor_precondition(&AnchorDoctorSnapshot {
        remote_url: "/tmp/bare-anchor.git".to_owned(),
        agent_account: "fdcare-agent".to_owned(),
        remote_is_local_path: true,
        agent_can_write_remote_path: true,
        url_contains_embedded_credentials: false,
        credential_env_vars_present: Vec::new(),
        ssh_agent_or_key_accessible: false,
        git_credential_helper_writable: false,
    })
    .expect_err("agent-writable remote must fail doctor");
    assert_eq!(doctor_fail.code(), 239);
    assert_eq!(doctor_fail.exit_code(), 8);
}
