//! Integration tests for `GATE-TAPE-01 (a), (d), (e)` — forecast registry (`FMT-FCST-1`),
//! append-only vintage tape (`FMT-TAPE-1`), staleness monitor, planted negative refusals
//! (`220..=230`, `234`, `238`, `247`), and bit-identical cross-cell ledger replay (`BD-033`).

#![forbid(unsafe_code)]

use fdcare_core::ids::{
    AnchorEntry, AnchorRef, ClaimId, Digest32, MeasurandId, ModelFamilyId, VintageRef,
    VintageSplitId, WorldKind,
};
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::time::{DcInstant, Duration};
use fdcare_ledger::cas::MetadataContract;
use fdcare_ledger::forecast::{
    CutoffRule, DescriptiveReason, Eligibility, ErrorAllocation, ErrorAllocationMethod,
    FiltrationSpec, ForecastAssessment, ForecastDistribution, ForecastPurpose, ForecastRecord,
    ForecastRegistry, ForecastRegistryProjectionKernel, GuaranteeScope, LambdaRange, LossTransform,
    NullContract, NullDirection, Principal, PrincipalKind, Ratio, RegistrationRule, ScoringRule,
    SegmentKey, SlotId, TestRegime, UpdateBlock, WitnessReceiptId, WitnessTimeBound,
    evaluate_eligibility, validate_skill_claim_wording,
};
use fdcare_ledger::ledger::{
    AppendRequest, CellId, InMemoryFaultStore, LedgerReader, LedgerWriter, RecordKind, RecordTime,
    VecTraceSink,
};
use fdcare_ledger::replay::{
    ForecastProjectionKernel, ProjectionView, replay_at_anchor, verify_replay_match,
};
use fdcare_ledger::tape::{
    LaneId, LaneState, QuestionId, ResolutionKind, STALE_READ_EXIT_CODE, Section10Lane, SnapshotId,
    SourceManifestRef, StalenessMonitor, TapeEntry, TapeProjectionKernel, TapeRegistry, VoidReason,
    populate_section_10_4_week_1_tape,
};

fn base_null_contract() -> NullContract {
    NullContract {
        filtration: FiltrationSpec::conditional("F_{t-1}: prior releases & vintage tape")
            .expect("filtration"),
        direction: NullDirection::AtMost { mu0_ppm: 500_000 },
        update_block: UpdateBlock::new("county-month", 1).expect("block"),
        loss_transform: LossTransform::bounded("scaled-log-loss-diff").expect("transform"),
        lambda: LambdaRange::new(0, 500_000).expect("lambda"),
        scope: GuaranteeScope::SingleLane,
        allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest).expect("alloc"),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_forecast(
    world: WorldKind,
    question: &str,
    slot: &str,
    author_kind: PrincipalKind,
    author_id: &str,
    lane: Section10Lane,
    region: &str,
    purpose: ForecastPurpose,
    t_reg_secs: i64,
    t_cut_secs: i64,
    probs_ppm: Vec<u32>,
) -> ForecastRecord {
    let author = Principal::new(author_kind, author_id).expect("author");
    ForecastRecord {
        question: QuestionId::parse(question).expect("question"),
        slot: SlotId::parse(slot).expect("slot"),
        author: author.clone(),
        lane: lane.lane_id(),
        segment: SegmentKey {
            family: ModelFamilyId::mint("deathcare-hier-v1").expect("family"),
            estimand: "monthly-count-bin".to_string(),
            lane: lane.lane_id(),
            region: region.to_string(),
            horizon_days: 30,
            author,
        },
        measurand: MeasurandId::mint("deaths.provisional.count").expect("measurand"),
        world,
        purpose,
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(DcInstant::from_secs(t_cut_secs).expect("cut")),
        outcome_rule: lane.default_outcome_rule(),
        scoring_rule: ScoringRule::Log {
            min_mass: Ratio::new(1, 100).expect("min_mass"),
        },
        null_contract: base_null_contract(),
        required_baselines: vec!["seasonal-naive".to_string()],
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: ForecastDistribution::categorical_ppm(probs_ppm).expect("dist"),
        registered_at: DcInstant::from_secs(t_reg_secs).expect("reg"),
        code_digest: Digest32::blake3(b"bd033-code-v1"),
        config_digest: Digest32::blake3(b"bd033-config-v1"),
    }
}

#[test]
fn gate_tape_01_a_and_d_seven_lanes_statcan_paused_stale_and_recovery() {
    let mut store = InMemoryFaultStore::default();
    let mut sink = VecTraceSink::new();
    let mut tape_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
            .expect("open tape writer");
    let mut fcst_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
            .expect("open fcst writer");
    let mut tape = TapeRegistry::new(WorldKind::Sim);
    let mut fcst = ForecastRegistry::new(WorldKind::Sim);

    let t_week1_secs = 1_770_000_000_i64;
    let t_statcan_paused_secs = t_week1_secs - 50 * 86_400; // 50d old > 45d max_age
    let t_now = DcInstant::from_secs(t_week1_secs + 3_600).expect("now");

    // 1. GATE-TAPE-01 (a): populate all 7 §10.4 lanes with INV-TAPE-1 fields and FMT-VINTAGE-1 manifest digests.
    let entries = populate_section_10_4_week_1_tape(
        &mut tape,
        &mut store,
        &mut tape_writer,
        DcInstant::from_secs(t_week1_secs).expect("w1"),
        DcInstant::from_secs(t_statcan_paused_secs).expect("paused"),
        &mut sink,
    )
    .expect("populate 7 lanes");
    assert_eq!(entries.len(), 7);

    let manifest = tape
        .verify_week_1_manifest(t_now, &mut sink)
        .expect("week-1 manifest must satisfy GATE-TAPE-01 (a)");
    assert_eq!(manifest.lane_entries.len(), 7);
    assert_eq!(manifest.source_manifest_digests.len(), 7);
    for spec in Section10Lane::ALL {
        let lid = spec.lane_id();
        let entry_id = *manifest.lane_entries.get(&lid).expect("lane present");
        let rec = tape.get_entry(entry_id).expect("entry present");
        assert_ne!(*rec.entry.manifest_digest.as_bytes(), [0u8; 32]);
        assert_ne!(*rec.entry.content_digest.as_bytes(), [0u8; 32]);
        assert_ne!(*rec.entry.terms_digest.as_bytes(), [0u8; 32]);
        if spec.requires_population_vintage() {
            assert!(rec.entry.population_vintage.is_some());
        }
    }

    // 2. GATE-TAPE-01 (d): StatCan 13-10-0768 registrations exist and lane renders Stale while paused.
    let statcan = Section10Lane::StatCan13100768;
    let statcan_mon = StalenessMonitor::new(statcan.default_max_age()).expect("mon");
    let statcan_status = tape.tape_status(&statcan.lane_id(), t_now, statcan_mon, &mut sink);
    assert!(
        statcan_status.state.is_stale(),
        "paused StatCan lane must render Stale"
    );
    assert_eq!(
        statcan_status.read_exit_code, STALE_READ_EXIT_CODE,
        "stale lane read must exit 4 (ADR-GUARD-03), not refuse"
    );

    // Register baseline + prospective primary forecast on paused StatCan lane.
    let t_reg = t_statcan_paused_secs - 7 * 86_400;
    let t_cut = t_statcan_paused_secs - 86_400;
    let rt_reg = RecordTime::new(t_reg * 1_000_000, "sim-clock", 0).expect("rt");

    let sc_base = build_forecast(
        WorldKind::Sim,
        "q-statcan-on-w01",
        "slot-base",
        PrincipalKind::Baseline,
        "seasonal-naive",
        statcan,
        "CA-ON",
        ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_string(),
        },
        t_reg,
        t_cut,
        vec![500_000, 500_000],
    );
    fcst.register(
        &mut store,
        &mut fcst_writer,
        sc_base,
        None,
        rt_reg.clone(),
        &mut sink,
    )
    .expect("statcan baseline registers");

    let sc_prim = build_forecast(
        WorldKind::Sim,
        "q-statcan-on-w01",
        "slot-model",
        PrincipalKind::Model,
        "ca-prov-model-v1",
        statcan,
        "CA-ON",
        ForecastPurpose::ProspectivePrimary,
        t_reg + 10,
        t_cut,
        vec![620_000, 380_000],
    );
    let c_sc_prim = fcst
        .register(
            &mut store,
            &mut fcst_writer,
            sc_prim,
            None,
            rt_reg,
            &mut sink,
        )
        .expect("statcan primary registers");

    // Gate-eligible resolution on paused Stale StatCan lane refuses `234 SourceStale` (exit 6, no waiver).
    let sc_entry_id = *manifest
        .lane_entries
        .get(&statcan.lane_id())
        .expect("statcan entry");
    let sc_vintage = VintageRef::mint("2026-W01-statcan-13-10-0768").expect("v");
    let err_stale_res = fcst
        .resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &c_sc_prim.forecast_id,
            &sc_vintage,
            sc_entry_id,
            ClaimId::from_digest(Digest32::blake3(b"statcan-outcome-1")),
            Some(0),
            ResolutionKind::First,
            t_now,
            statcan_mon,
            RecordTime::new(t_now.as_micros(), "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect_err("stale StatCan resolution must refuse 234");
    assert_eq!(err_stale_res.code(), 234);
    assert_eq!(err_stale_res.exit_code(), 6);

    // Gate-eligible scoring on paused Stale StatCan lane ALSO refuses `234` (exit 6).
    let err_stale_score = fcst
        .score_lane_author(
            &tape,
            std::slice::from_ref(&c_sc_prim.forecast_id),
            t_now,
            statcan_mon,
            &mut sink,
        )
        .expect_err("stale StatCan scoring must refuse 234");
    assert_eq!(err_stale_score.code(), 234);
    assert_eq!(err_stale_score.exit_code(), 6);

    // Fresh StatCan capture transitions lane back from Stale -> Live (`read_exit_code == 0`).
    let fresh_vintage = VintageRef::mint("2026-W07-statcan-13-10-0768").expect("v2");
    let fresh_snap = SnapshotId::parse("snap-w07-statcan").expect("s2");
    let fresh_content = Digest32::blake3(b"statcan-resumed-payload");
    let fresh_terms = Digest32::blake3(b"week1-terms:statcan-13-10-0768");
    let fresh_manifest = SourceManifestRef {
        source: statcan.source_id(),
        vintage: fresh_vintage.clone(),
        snapshot: fresh_snap.clone(),
        captured: t_now,
        content_digest: fresh_content,
        terms_digest: fresh_terms,
        endpoint_url: statcan.default_endpoint_url().to_string(),
    }
    .manifest_digest()
    .expect("manifest");
    let fresh_entry = TapeEntry {
        source: statcan.source_id(),
        lane: statcan.lane_id(),
        vintage: fresh_vintage,
        population_vintage: Some(VintageRef::mint("pop-2026-ca-v1").expect("pop")),
        snapshot: fresh_snap,
        manifest_digest: fresh_manifest,
        content_digest: fresh_content,
        terms_digest: fresh_terms,
        captured: t_now,
        release_available_lo: t_now,
        endpoint_url: statcan.default_endpoint_url().to_string(),
        lane_state: LaneState::Live,
    };
    tape.append_entry(
        &mut store,
        &mut tape_writer,
        fresh_entry,
        RecordTime::new(t_now.as_micros(), "sim-clock", 0).expect("rt"),
        &mut sink,
    )
    .expect("append fresh statcan capture");

    let recovered = tape.tape_status(
        &statcan.lane_id(),
        DcInstant::from_secs(t_week1_secs + 7_200).expect("now+1h"),
        statcan_mon,
        &mut sink,
    );
    assert_eq!(recovered.state, LaneState::Live);
    assert_eq!(recovered.read_exit_code, 0);
}

#[test]
fn gate_tape_01_e_and_planted_negatives_and_bit_identical_cross_cell_replay() {
    let mut store = InMemoryFaultStore::default();
    let mut sink = VecTraceSink::new();
    let mut fcst_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink)
            .expect("open fcst writer");
    let mut tape_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink)
            .expect("open tape writer");
    let mut tape = TapeRegistry::new(WorldKind::Sim);
    let mut fcst = ForecastRegistry::new(WorldKind::Sim);

    let res_lane = Section10Lane::WonderProvisionalResidence;
    let occ_lane = Section10Lane::WonderProvisionalOccurrence;
    let t0 = 1_770_000_000_i64;
    let t_cut = t0 + 86_400;
    let t_rel = t_cut + 3_600;
    let rt0 = RecordTime::new(t0 * 1_000_000, "sim-clock", 0).expect("rt");

    // 1. Register baseline + prospective primary on residence lane, plus a separate occurrence lane forecast.
    let base_res = build_forecast(
        WorldKind::Sim,
        "q-tx-48201-2026-01",
        "slot-base",
        PrincipalKind::Baseline,
        "seasonal-naive",
        res_lane,
        "US-TX-48201",
        ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_string(),
        },
        t0,
        t_cut,
        vec![500_000, 500_000],
    );
    fcst.register(
        &mut store,
        &mut fcst_writer,
        base_res,
        None,
        rt0.clone(),
        &mut sink,
    )
    .expect("res baseline");

    let prim_res = build_forecast(
        WorldKind::Sim,
        "q-tx-48201-2026-01",
        "slot-primary",
        PrincipalKind::Model,
        "hier-bayes-v1",
        res_lane,
        "US-TX-48201",
        ForecastPurpose::ProspectivePrimary,
        t0 + 5,
        t_cut,
        vec![720_000, 280_000],
    );
    let wit = WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse("wit-git-001").expect("wit"),
        accepted_lo: DcInstant::from_secs(t0 + 5).expect("lo"),
        accepted_hi: DcInstant::from_secs(t0 + 10).expect("hi"),
        detached_token_digest: Digest32::blake3(b"detached-sig-001"),
        verified: true,
    };
    let c_prim_res = fcst
        .register(
            &mut store,
            &mut fcst_writer,
            prim_res.clone(),
            Some(wit),
            rt0.clone(),
            &mut sink,
        )
        .expect("res primary");

    // Suppressed slot (ADR-FCST-10) on same author/lane to test void slot + honesty wording (`229`).
    let base_supp = build_forecast(
        WorldKind::Sim,
        "q-tx-48301-2026-01",
        "slot-base",
        PrincipalKind::Baseline,
        "seasonal-naive",
        res_lane,
        "US-TX-48301",
        ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_string(),
        },
        t0,
        t_cut,
        vec![500_000, 500_000],
    );
    fcst.register(
        &mut store,
        &mut fcst_writer,
        base_supp,
        None,
        rt0.clone(),
        &mut sink,
    )
    .expect("supp baseline");
    let prim_supp = build_forecast(
        WorldKind::Sim,
        "q-tx-48301-2026-01",
        "slot-primary",
        PrincipalKind::Model,
        "hier-bayes-v1",
        res_lane,
        "US-TX-48301",
        ForecastPurpose::ProspectivePrimary,
        t0 + 6,
        t_cut,
        vec![600_000, 400_000],
    );
    let c_prim_supp = fcst
        .register(
            &mut store,
            &mut fcst_writer,
            prim_supp,
            None,
            rt0.clone(),
            &mut sink,
        )
        .expect("supp primary");

    // Occurrence lane forecast by same author (must refuse `226` if pooled across lanes!).
    let base_occ = build_forecast(
        WorldKind::Sim,
        "q-tx-48201-occ-2026-01",
        "slot-base",
        PrincipalKind::Baseline,
        "seasonal-naive",
        occ_lane,
        "US-TX-48201",
        ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_string(),
        },
        t0,
        t_cut,
        vec![500_000, 500_000],
    );
    fcst.register(
        &mut store,
        &mut fcst_writer,
        base_occ,
        None,
        rt0.clone(),
        &mut sink,
    )
    .expect("occ baseline");
    let prim_occ = build_forecast(
        WorldKind::Sim,
        "q-tx-48201-occ-2026-01",
        "slot-primary",
        PrincipalKind::Model,
        "hier-bayes-v1",
        occ_lane,
        "US-TX-48201",
        ForecastPurpose::ProspectivePrimary,
        t0 + 7,
        t_cut,
        vec![680_000, 320_000],
    );
    let c_prim_occ = fcst
        .register(
            &mut store,
            &mut fcst_writer,
            prim_occ,
            None,
            rt0.clone(),
            &mut sink,
        )
        .expect("occ primary");

    // 2. Planted negative: LedgerWriter itself refuses direct `append_supersede` on a Registration (`230`)!
    let err_ledger_supersede = fcst_writer
        .append_supersede(
            &mut store,
            c_prim_res.reg_seq,
            AppendRequest {
                world: WorldKind::Sim,
                kind: RecordKind::Supersede,
                recorded: RecordTime::new((t0 + 20) * 1_000_000, "sim-clock", 0).expect("rt"),
                body_bytes: b"forged-amendment".to_vec(),
                deps: vec![(CellId::Forecast, c_prim_res.reg_seq)],
                metadata: MetadataContract::non_personal(),
                expected_seq: None,
            },
            &mut sink,
        )
        .expect_err("superseding Registration directly on CELL-FCST must refuse 230");
    assert_eq!(err_ledger_supersede.code(), 230);
    assert_eq!(err_ledger_supersede.exit_code(), 6);

    // 3. Planted negative: backdated or overwritten vintage tape entry refuses `230`!
    let v_2026_01 = VintageRef::mint("2026-01").expect("v");
    let make_snap = |snap_name: &str, cap_secs: i64, content: &[u8]| {
        let cap = DcInstant::from_secs(cap_secs).expect("cap");
        let s = SnapshotId::parse(snap_name).expect("snap");
        let cd = Digest32::blake3(content);
        let td = Digest32::blake3(b"wonder-terms-2026");
        let md = SourceManifestRef {
            source: res_lane.source_id(),
            vintage: v_2026_01.clone(),
            snapshot: s.clone(),
            captured: cap,
            content_digest: cd,
            terms_digest: td,
            endpoint_url: res_lane.default_endpoint_url().to_string(),
        }
        .manifest_digest()
        .expect("md");
        TapeEntry {
            source: res_lane.source_id(),
            lane: res_lane.lane_id(),
            vintage: v_2026_01.clone(),
            population_vintage: Some(VintageRef::mint("pop-2025-v1").expect("pop")),
            snapshot: s,
            manifest_digest: md,
            content_digest: cd,
            terms_digest: td,
            captured: cap,
            release_available_lo: cap,
            endpoint_url: res_lane.default_endpoint_url().to_string(),
            lane_state: LaneState::Live,
        }
    };
    let snap_first = tape
        .append_entry(
            &mut store,
            &mut tape_writer,
            make_snap("snap-first", t_rel, b"wonder-first-release"),
            RecordTime::new(t_rel * 1_000_000, "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect("first capture");
    let err_overwrite = tape
        .append_entry(
            &mut store,
            &mut tape_writer,
            make_snap("snap-first", t_rel, b"wonder-tampered"),
            RecordTime::new((t_rel + 10) * 1_000_000, "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect_err("overwriting tape entry must refuse 230");
    assert_eq!(err_overwrite.code(), 230);

    let err_backdate_tape = tape
        .append_entry(
            &mut store,
            &mut tape_writer,
            make_snap("snap-backdated", t_rel - 1_000, b"wonder-backdated"),
            RecordTime::new((t_rel + 10) * 1_000_000, "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect_err("backdating tape capture must refuse 230");
    assert_eq!(err_backdate_tape.code(), 230);

    let snap_second = tape
        .append_entry(
            &mut store,
            &mut tape_writer,
            make_snap("snap-second", t_rel + 86_400, b"wonder-revised-release"),
            RecordTime::new((t_rel + 86_400) * 1_000_000, "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect("second snapshot appends cleanly");

    // 4. Planted negative: resolving First from non-first snapshot refuses `234` (`G-TAPE`)!
    let mon = StalenessMonitor::new(Duration::from_days(45).expect("45d")).expect("mon");
    let t_resolve = DcInstant::from_secs(t_rel + 90_000).expect("t_res");
    let err_non_first = fcst
        .resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &c_prim_res.forecast_id,
            &v_2026_01,
            snap_second.entry_id,
            ClaimId::from_digest(Digest32::blake3(b"outcome-claim-nonfirst")),
            Some(0),
            ResolutionKind::First,
            t_resolve,
            mon,
            RecordTime::new(t_resolve.as_micros(), "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect_err("non-first snapshot resolution must refuse 234");
    assert_eq!(err_non_first.code(), 234);
    assert_eq!(err_non_first.exit_code(), 6);

    // Resolve legitimately from FIRST snapshot + void suppressed slot (`ADR-FCST-10`).
    let outcome_res = fcst
        .resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &c_prim_res.forecast_id,
            &v_2026_01,
            snap_first.entry_id,
            ClaimId::from_digest(Digest32::blake3(b"outcome-claim-first")),
            Some(0),
            ResolutionKind::First,
            t_resolve,
            mon,
            RecordTime::new(t_resolve.as_micros(), "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect("first-capture resolution succeeds");
    assert!(outcome_res.proper_loss_ppm.is_some());

    let outcome_supp = fcst
        .resolve_from_tape(
            &mut store,
            &mut fcst_writer,
            &mut tape_writer,
            &mut tape,
            &c_prim_supp.forecast_id,
            &v_2026_01,
            snap_first.entry_id,
            ClaimId::from_digest(Digest32::blake3(b"outcome-claim-suppressed")),
            None,
            ResolutionKind::Void(VoidReason::Suppressed),
            t_resolve,
            mon,
            RecordTime::new((t_resolve.as_micros()) + 1000, "sim-clock", 0).expect("rt"),
            &mut sink,
        )
        .expect("void suppressed slot records cleanly");
    assert_eq!(outcome_supp.proper_loss_ppm, None);

    // 5. Keep the void in the audit count without treating its region as scored
    // evidence. The observed slot contributes one cluster and one source release.
    let report = fcst
        .score_lane_author(
            &tape,
            &[
                c_prim_res.forecast_id.clone(),
                c_prim_supp.forecast_id.clone(),
            ],
            t_resolve,
            mon,
            &mut sink,
        )
        .expect("single author+lane score succeeds");
    assert_eq!(report.eligible_scored_count, 1);
    assert_eq!(report.void_slot_count, 1);
    assert_eq!(report.distinct_clusters, 1);
    assert_eq!(report.lane_evidence.information_resolved_epochs, 1);

    // A suppressed slot alone cannot satisfy either registered precision floor.
    let err_void_precision = fcst
        .score_lane_author(
            &tape,
            std::slice::from_ref(&c_prim_supp.forecast_id),
            t_resolve,
            mon,
            &mut sink,
        )
        .expect_err("a void has no observed loss and supplies no precision evidence");
    assert!(matches!(
        err_void_precision,
        fdcare_ledger::forecast::ForecastRefusal::PrecisionPolicyUnmet {
            required_epochs: 1,
            actual_epochs: 0,
            required_clusters: 1,
            actual_clusters: 0,
            ..
        }
    ));

    // Pooling residence + occurrence lanes refuses `226 PooledAuthorsOrLanes`!
    let err_pooled_lane = fcst
        .score_lane_author(
            &tape,
            &[c_prim_res.forecast_id.clone(), c_prim_occ.forecast_id],
            t_resolve,
            mon,
            &mut sink,
        )
        .expect_err("pooling lanes must refuse 226");
    assert_eq!(err_pooled_lane.code(), 226);
    assert_eq!(err_pooled_lane.exit_code(), 3);

    // Honesty-loop wording (`229`) with void slot present.
    assert_eq!(
        validate_skill_claim_wording("Beats baseline across Texas", 1, true, true)
            .expect_err("must require eligible public cells qualifier")
            .code(),
        229
    );
    assert!(
        validate_skill_claim_wording(
            "Improves log score vs seasonal-naive on eligible public cells",
            1,
            true,
            true,
        )
        .is_ok()
    );

    // 6. GATE-TAPE-01 (e): 3,000 Philox-seeded random registration/cutoff/witness orders -> 0 eligible after/overlapping cutoff!
    let mut eligible_after_or_overlap = 0usize;
    for seed in 0u64..3_000 {
        let [a, b, c, d] = philox4x32_10([seed as u32, 0xB033, 0x7A9E, 1], [0x01, 0x0E]);
        let cut = DcInstant::from_secs(t0 + i64::from(a % 100_000)).expect("cut");
        let r_lo = DcInstant::from_secs(t0 + i64::from(b % 100_000)).expect("rlo");
        let r_hi = DcInstant::from_secs(r_lo.as_micros() / 1_000_000 + i64::from(c % 10_000))
            .expect("rhi");
        let w_lo = DcInstant::from_secs(t0 + i64::from(d % 100_000)).expect("wlo");
        let w_hi =
            DcInstant::from_secs(w_lo.as_micros() / 1_000_000 + i64::from((d >> 16) % 5_000))
                .expect("whi");
        let wit_opt = Some(WitnessTimeBound {
            receipt_id: WitnessReceiptId::parse(format!("w-{seed}")).expect("w"),
            accepted_lo: w_lo,
            accepted_hi: w_hi,
            detached_token_digest: Digest32::blake3(&seed.to_le_bytes()),
            verified: true,
        });
        let elig = evaluate_eligibility(
            WorldKind::Shadow,
            &ForecastPurpose::ProspectivePrimary,
            CutoffRule::StrictValidStart(cut),
            r_lo,
            r_hi,
            wit_opt.as_ref(),
        );
        if elig.is_eligible() && r_hi.max(w_hi) >= cut {
            eligible_after_or_overlap += 1;
        }
    }
    assert_eq!(eligible_after_or_overlap, 0);

    // Explicit overlapping-interval sanity check -> Descriptive(OverlappingTimeBounds).
    let overlap_elig = evaluate_eligibility(
        WorldKind::Sim,
        &ForecastPurpose::ProspectivePrimary,
        CutoffRule::StrictValidStart(DcInstant::from_secs(t_cut).expect("cut")),
        DcInstant::from_secs(t_cut - 10).expect("lo"),
        DcInstant::from_secs(t_cut + 10).expect("hi"),
        None,
    );
    assert_eq!(
        overlap_elig,
        Eligibility::Descriptive(DescriptiveReason::OverlappingTimeBounds)
    );

    // 7. Bit-identical dual replay of BOTH `CELL-FCST` and `CELL-TAPE` through `fdcare-ledger::replay`!
    let reader = LedgerReader::new(WorldKind::Sim);
    let anchor = reader
        .snapshot_anchor(&mut store, &[CellId::Forecast, CellId::Tape], &mut sink)
        .expect("dependency-closed anchor over CELL-FCST + CELL-TAPE");

    let mut fk1 = ForecastRegistryProjectionKernel::new();
    let mut tk1 = TapeProjectionKernel::new();
    let mut lk1 = ForecastProjectionKernel::new();
    let r1 = replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &reader,
        &mut [&mut fk1, &mut tk1, &mut lk1],
        &mut sink,
    )
    .expect("replay run 1");

    let mut fk2 = ForecastRegistryProjectionKernel::new();
    let mut tk2 = TapeProjectionKernel::new();
    let mut lk2 = ForecastProjectionKernel::new();
    let r2 = replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &reader,
        &mut [&mut fk2, &mut tk2, &mut lk2],
        &mut sink,
    )
    .expect("replay run 2");

    verify_replay_match(&r1, &r2, &mut sink).expect("replays must be bit-identical");
    assert_eq!(r1.combined_digest, r2.combined_digest);
    assert_eq!(fk1.records.len(), 6);
    assert_eq!(fk1.resolutions.len(), 2);
    assert_eq!(tk1.entries.len(), 2);
    assert_eq!(tk1.resolutions.len(), 2);

    // Unclosed anchor omitting `CELL-TAPE` refuses `232 DanglingReference` (`INV-LEDGER-6`)!
    let unclosed_anchor = reader
        .snapshot_anchor(&mut store, &[CellId::Forecast], &mut sink)
        .expect("single-cell snapshot");
    let mut fk_bad = ForecastRegistryProjectionKernel::new();
    let err_232 = replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &unclosed_anchor,
        &reader,
        &mut [&mut fk_bad],
        &mut sink,
    )
    .expect_err("omitting CELL-TAPE dep must refuse 232");
    assert_eq!(err_232.code(), 232);
    assert_eq!(err_232.exit_code(), 6);

    // Consulting a rebuilt projection directly as authority refuses `243` (`INV-LEDGER-2`)!
    let view = ProjectionView {
        projection_name: "forecast_tape_projection".to_string(),
        state: fk1,
        high_water_mark: r1.high_water_mark.clone(),
        anchor_ref: r1.anchor_ref,
        output_digest: r1.combined_digest,
    };
    let err_243 = view
        .try_consult_as_authority(&mut sink)
        .expect_err("projection as authority must refuse 243");
    assert_eq!(err_243.code(), 243);

    // Forged `ForecastAssessment` wire decode refuses `238 ForgedComputedField` (exit 8)!
    let cut_ref = AnchorRef::from_anchor_entries(&[AnchorEntry::new(
        "CELL-FCST",
        c_prim_res.reg_seq,
        c_prim_res.reg_record_digest,
    )
    .expect("ae")])
    .expect("aref");
    let legit_asm = fcst
        .assess_at_cut(&c_prim_res.forecast_id, cut_ref, &mut sink)
        .expect("assess");
    let mut forged = legit_asm.to_wire_bytes().expect("wire");
    let offset = 6 + 4 + c_prim_res.forecast_id.as_str().len();
    forged[offset] = 1;
    forged.insert(offset + 1, 2); // Unwitnessed
    let err_238 = ForecastAssessment::decode_wire_verified(&forged, &legit_asm)
        .expect_err("forged assessment must refuse 238");
    assert_eq!(err_238.code(), 238);
    assert_eq!(err_238.exit_code(), 8);

    // Ensure non-PII structured JSONL trace events were emitted cleanly.
    assert!(!sink.events.is_empty());
    let cat = RefusalCatalog::embedded_m0();
    for ev in &sink.events {
        let line = ev.to_jsonl();
        assert!(line.starts_with('{') && line.ends_with('}'));
        if let Some(code) = ev.refusal_code {
            assert!(
                cat.get_active(code).is_some(),
                "trace event refusal code {code} must be active in RefusalCatalog"
            );
        }
    }

    // Confirm Hindcast cannot be registered as prospective (`224`).
    let hind = build_forecast(
        WorldKind::Sim,
        "q-hind-check",
        "slot-hind",
        PrincipalKind::Model,
        "hier-bayes-v1",
        res_lane,
        "US-TX-48201",
        ForecastPurpose::Hindcast {
            split: VintageSplitId::mint("split-2023").expect("split"),
        },
        t0,
        t_cut,
        vec![500_000, 500_000],
    );
    let err_224 = fcst
        .register_prospective(&mut store, &mut fcst_writer, hind, None, rt0, &mut sink)
        .expect_err("hindcast as prospective must refuse 224");
    assert_eq!(err_224.code(), 224);

    // Silence unused-import warning on LaneId while confirming type equality.
    let _: LaneId = res_lane.lane_id();
}
