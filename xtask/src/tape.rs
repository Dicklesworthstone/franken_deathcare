//! `xtask tape-register` — deterministic driver for `e2e:tape-register` and `GATE-TAPE-01 (a), (d), (e)`
//! (plan §10.4–§10.8; `BD-033`).
//!
//! Exercises the real `fdcare-ledger::{forecast, tape, ledger, replay}` engines on `CELL-FCST` and
//! `CELL-TAPE`, including the 7 §10.4 lanes, paused StatCan `Stale` status (exit `4`), first-capture
//! resolution, single-(author, lane) scoring, bit-identical ledger replay, and negative defect checks.

#![forbid(unsafe_code)]

use std::path::Path;

use fdcare_core::ids::{
    AnchorEntry, AnchorRef, ClaimId, Digest32, MeasurandId, ModelFamilyId, VintageRef, WorldKind,
};
use fdcare_core::lift::philox::philox4x32_10;
use fdcare_core::refusal::RefusalCatalog;
use fdcare_core::time::{DcInstant, Duration};
use fdcare_ledger::forecast::{
    CutoffRule, ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastAssessment,
    ForecastDistribution, ForecastPurpose, ForecastRecord, ForecastRefusal, ForecastRegistry,
    ForecastRegistryProjectionKernel, GuaranteeScope, LambdaRange, LossTransform, NullContract,
    NullDirection, Principal, PrincipalKind, Ratio, RegistrationRule, ScoringRule, SegmentKey,
    SlotId, TestRegime, UpdateBlock, WitnessReceiptId, WitnessTimeBound, evaluate_eligibility,
};
use fdcare_ledger::ledger::{
    CellId, InMemoryFaultStore, LedgerReader, LedgerWriter, RecordTime, VecTraceSink,
};
use fdcare_ledger::replay::{ForecastProjectionKernel, replay_at_anchor, verify_replay_match};
use fdcare_ledger::tape::{
    LaneState, QuestionId, ResolutionKind, STALE_READ_EXIT_CODE, Section10Lane, SnapshotId,
    SourceManifestRef, StalenessMonitor, TapeEntry, TapeProjectionKernel, TapeRefusal,
    TapeRegistry, populate_section_10_4_week_1_tape,
};

/// Execute `xtask tape-register [--case <name>] [--json]`, returning `(exit_code, stdout, stderr)`.
#[must_use]
pub fn execute_tape_register_subcommand(
    args: &[String],
    _repo_root: &Path,
) -> (i32, String, String) {
    let mut json_mode = false;
    let mut case_name: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                json_mode = true;
                i += 1;
            }
            "--case" => {
                let Some(val) = args.get(i + 1) else {
                    return (
                        2,
                        String::new(),
                        "FDCARE-REF-346: --case requires a scenario name\n".to_owned(),
                    );
                };
                case_name = Some(val.clone());
                i += 2;
            }
            other => {
                return (
                    2,
                    String::new(),
                    format!(
                        "FDCARE-REF-346: unknown tape-register flag '{other}' [fix: use `xtask tape-register [--case <name>] [--json]`]\n"
                    ),
                );
            }
        }
    }

    match case_name.as_deref().unwrap_or("cycle") {
        "cycle" => run_cycle_case(json_mode),
        "status-statcan" => run_statcan_status_case(json_mode),
        neg => run_negative_case(neg, json_mode),
    }
}

fn default_null_contract() -> NullContract {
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
pub(crate) fn make_sim_forecast(
    question: &str,
    slot: &str,
    author_kind: PrincipalKind,
    author_id: &str,
    lane: Section10Lane,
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
            family: ModelFamilyId::mint("sim-hier-v1").expect("fam"),
            estimand: "monthly-deaths".to_owned(),
            lane: lane.lane_id(),
            region: "US-TX-48201".to_owned(),
            horizon_days: 30,
            author,
        },
        measurand: MeasurandId::mint("deaths.provisional.residence").expect("meas"),
        world: WorldKind::Sim,
        purpose,
        test_regime: TestRegime::SequentialEProcess,
        registration_rule: RegistrationRule::Strict,
        cutoff_rule: CutoffRule::StrictValidStart(DcInstant::from_secs(t_cut_secs).expect("cut")),
        outcome_rule: lane.default_outcome_rule(),
        scoring_rule: ScoringRule::Log {
            min_mass: Ratio::new(1, 100).expect("min_mass"),
        },
        null_contract: default_null_contract(),
        required_baselines: vec!["seasonal-naive".to_owned()],
        min_resolved_epochs_for_precision: 1,
        min_clusters_for_precision: 1,
        distribution: ForecastDistribution::categorical_ppm(probs_ppm).expect("dist"),
        registered_at: DcInstant::from_secs(t_reg_secs).expect("reg"),
        code_digest: Digest32::blake3(b"sim-code-v1"),
        config_digest: Digest32::blake3(b"sim-cfg-v1"),
    }
}

fn make_tape_entry(
    spec: Section10Lane,
    vintage: &str,
    snapshot: &str,
    captured_secs: i64,
    content_tag: &[u8],
) -> TapeEntry {
    let captured = DcInstant::from_secs(captured_secs).expect("ts");
    let v = VintageRef::mint(vintage).expect("v");
    let s = SnapshotId::parse(snapshot).expect("s");
    let cd = Digest32::blake3(content_tag);
    let td = Digest32::blake3(format!("terms:{}", spec.source_slug()).as_bytes());
    let md = SourceManifestRef {
        source: spec.source_id(),
        vintage: v.clone(),
        snapshot: s.clone(),
        captured,
        content_digest: cd,
        terms_digest: td,
        endpoint_url: spec.default_endpoint_url().to_owned(),
    }
    .manifest_digest()
    .expect("manifest");
    TapeEntry {
        source: spec.source_id(),
        lane: spec.lane_id(),
        vintage: v,
        population_vintage: spec
            .requires_population_vintage()
            .then(|| VintageRef::mint("pop-2025-v1").expect("pop")),
        snapshot: s,
        manifest_digest: md,
        content_digest: cd,
        terms_digest: td,
        captured,
        release_available_lo: captured,
        endpoint_url: spec.default_endpoint_url().to_owned(),
        lane_state: LaneState::Live,
    }
}

fn run_cycle_case(json_mode: bool) -> (i32, String, String) {
    let mut store = InMemoryFaultStore::default();
    let mut sink = VecTraceSink::new();
    let mut fcst_writer =
        match LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink) {
            Ok(w) => w,
            Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
        };
    let mut tape_writer =
        match LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink) {
            Ok(w) => w,
            Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
        };
    let mut tape = TapeRegistry::new(WorldKind::Sim);
    let mut fcst = ForecastRegistry::new(WorldKind::Sim);

    let t_week1 = 1_770_000_000_i64;
    let t_statcan_paused = t_week1 - 50 * 86_400;
    let t_now = DcInstant::from_secs(t_week1 + 3_600).expect("now");

    if let Err(e) = populate_section_10_4_week_1_tape(
        &mut tape,
        &mut store,
        &mut tape_writer,
        DcInstant::from_secs(t_week1).expect("w1"),
        DcInstant::from_secs(t_statcan_paused).expect("paused"),
        &mut sink,
    ) {
        return (i32::from(e.exit_code()), String::new(), format!("{e}\n"));
    }

    let manifest = match tape.verify_week_1_manifest(t_now, &mut sink) {
        Ok(m) => m,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    // Register baseline + prospective primary on Sim lane, plus registration on paused StatCan lane.
    let res_lane = Section10Lane::WonderProvisionalResidence;
    let t_reg = t_week1 + 7_200;
    let t_cut = t_week1 + 86_400;
    let t_rel = t_cut + 3_600;
    let rt_reg = RecordTime::new(t_reg * 1_000_000, "sim-clock", 0).expect("rt");

    let base_rec = make_sim_forecast(
        "q-e2e-res-2026-02",
        "slot-base",
        PrincipalKind::Baseline,
        "seasonal-naive",
        res_lane,
        ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_owned(),
        },
        t_reg,
        t_cut,
        vec![500_000, 500_000],
    );
    if let Err(e) = fcst.register(
        &mut store,
        &mut fcst_writer,
        base_rec,
        None,
        rt_reg.clone(),
        &mut sink,
    ) {
        return (i32::from(e.exit_code()), String::new(), format!("{e}\n"));
    }

    let prim_rec = make_sim_forecast(
        "q-e2e-res-2026-02",
        "slot-primary",
        PrincipalKind::Model,
        "hier-sim-v1",
        res_lane,
        ForecastPurpose::ProspectivePrimary,
        t_reg + 10,
        t_cut,
        vec![700_000, 300_000],
    );
    let wit = WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse("wit-sim-e2e-01").expect("wit"),
        accepted_lo: DcInstant::from_secs(t_reg + 10).expect("lo"),
        accepted_hi: DcInstant::from_secs(t_reg + 15).expect("hi"),
        detached_token_digest: Digest32::blake3(b"e2e-wit-sig-01"),
        verified: true,
    };
    let committed_prim = match fcst.register(
        &mut store,
        &mut fcst_writer,
        prim_rec.clone(),
        Some(wit.clone()),
        rt_reg.clone(),
        &mut sink,
    ) {
        Ok(c) => c,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    // Idempotent retry returns the exact same ForecastId without duplicating.
    let retry_prim = match fcst.register(
        &mut store,
        &mut fcst_writer,
        prim_rec,
        Some(wit),
        rt_reg.clone(),
        &mut sink,
    ) {
        Ok(c) => c,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    if retry_prim.forecast_id != committed_prim.forecast_id {
        return (
            8,
            String::new(),
            "idempotent registration returned mismatched ForecastId\n".to_owned(),
        );
    }

    // Also register a baseline forecast on paused StatCan lane (`GATE-TAPE-01 (d)`).
    let sc_base = make_sim_forecast(
        "q-e2e-statcan-2026-w01",
        "slot-base",
        PrincipalKind::Baseline,
        "seasonal-naive",
        Section10Lane::StatCan13100768,
        ForecastPurpose::Baseline {
            baseline_name: "seasonal-naive".to_owned(),
        },
        t_reg,
        t_cut,
        vec![500_000, 500_000],
    );
    if let Err(e) = fcst.register(
        &mut store,
        &mut fcst_writer,
        sc_base,
        None,
        rt_reg,
        &mut sink,
    ) {
        return (i32::from(e.exit_code()), String::new(), format!("{e}\n"));
    }

    // Advance synthetic release on residence lane & resolve from first-capture snapshot.
    let rel_entry = make_tape_entry(
        res_lane,
        "2026-02-sim",
        "snap-first",
        t_rel,
        b"synthetic-release-2026-02",
    );
    let committed_snap = match tape.append_entry(
        &mut store,
        &mut tape_writer,
        rel_entry,
        RecordTime::new(t_rel * 1_000_000, "sim-clock", 0).expect("rt"),
        &mut sink,
    ) {
        Ok(c) => c,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    let mon = StalenessMonitor::new(res_lane.default_max_age()).expect("mon");
    let t_res = DcInstant::from_secs(t_rel + 600).expect("tres");
    let outcome = match fcst.resolve_from_tape(
        &mut store,
        &mut fcst_writer,
        &mut tape_writer,
        &mut tape,
        &committed_prim.forecast_id,
        &VintageRef::mint("2026-02-sim").expect("v"),
        committed_snap.entry_id,
        ClaimId::from_digest(Digest32::blake3(b"e2e-outcome-claim-01")),
        Some(0),
        ResolutionKind::First,
        t_res,
        mon,
        RecordTime::new(t_res.as_micros(), "sim-clock", 0).expect("rt"),
        &mut sink,
    ) {
        Ok(o) => o,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    let score_report = match fcst.score_lane_author(
        &tape,
        std::slice::from_ref(&committed_prim.forecast_id),
        t_res,
        mon,
        &mut sink,
    ) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };

    // Check paused StatCan status (`Stale`, exit `4`).
    let statcan_mon =
        StalenessMonitor::new(Section10Lane::StatCan13100768.default_max_age()).expect("mon");
    let statcan_view = tape.tape_status(
        &Section10Lane::StatCan13100768.lane_id(),
        t_res,
        statcan_mon,
        &mut sink,
    );

    // GATE-TAPE-01 (e): deterministic Philox sweep confirming 0 eligible after or overlapping cutoff.
    let mut eligible_after_cutoff = 0usize;
    for seed in 0u64..500 {
        let [a, b, c, d] = philox4x32_10([seed as u32, 0xE2E, 33, 1], [0x01, 0x0E]);
        let cut = DcInstant::from_secs(t_week1 + i64::from(a % 50_000)).expect("cut");
        let r_lo = DcInstant::from_secs(t_week1 + i64::from(b % 50_000)).expect("rlo");
        let r_hi =
            DcInstant::from_secs(r_lo.as_micros() / 1_000_000 + i64::from(c % 5_000)).expect("rhi");
        let w_lo = DcInstant::from_secs(t_week1 + i64::from(d % 50_000)).expect("wlo");
        let w_hi =
            DcInstant::from_secs(w_lo.as_micros() / 1_000_000 + i64::from((d >> 16) % 2_000))
                .expect("whi");
        let w = WitnessTimeBound {
            receipt_id: WitnessReceiptId::parse(format!("e2e-w-{seed}")).expect("w"),
            accepted_lo: w_lo,
            accepted_hi: w_hi,
            detached_token_digest: Digest32::blake3(&seed.to_le_bytes()),
            verified: true,
        };
        let elig = evaluate_eligibility(
            WorldKind::Shadow,
            &ForecastPurpose::ProspectivePrimary,
            CutoffRule::StrictValidStart(cut),
            r_lo,
            r_hi,
            Some(&w),
        );
        if elig.is_eligible() && r_hi.max(w_hi) >= cut {
            eligible_after_cutoff += 1;
        }
    }

    // Bit-identical dual replay across CELL-FCST and CELL-TAPE.
    let reader = LedgerReader::new(WorldKind::Sim);
    let anchor =
        match reader.snapshot_anchor(&mut store, &[CellId::Forecast, CellId::Tape], &mut sink) {
            Ok(a) => a,
            Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
        };
    let mut fk1 = ForecastRegistryProjectionKernel::new();
    let mut tk1 = TapeProjectionKernel::new();
    let mut lk1 = ForecastProjectionKernel::new();
    let r1 = match replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &reader,
        &mut [&mut fk1, &mut tk1, &mut lk1],
        &mut sink,
    ) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let mut fk2 = ForecastRegistryProjectionKernel::new();
    let mut tk2 = TapeProjectionKernel::new();
    let mut lk2 = ForecastProjectionKernel::new();
    let r2 = match replay_at_anchor(
        &mut store,
        WorldKind::Sim,
        &anchor,
        &reader,
        &mut [&mut fk2, &mut tk2, &mut lk2],
        &mut sink,
    ) {
        Ok(r) => r,
        Err(e) => return (i32::from(e.exit_code()), String::new(), format!("{e}\n")),
    };
    let replay_bit_identical = verify_replay_match(&r1, &r2, &mut sink).is_ok()
        && r1.combined_digest == r2.combined_digest;

    if !replay_bit_identical || eligible_after_cutoff != 0 {
        return (
            8,
            String::new(),
            format!(
                "GATE-TAPE-01 invariant violation: replay_bit_identical={replay_bit_identical} eligible_after_cutoff={eligible_after_cutoff}\n"
            ),
        );
    }

    if json_mode {
        let out = format!(
            "{{\"ok\":true,\"week1_lanes\":{},\"week1_manifest_digest\":\"{}\",\"statcan_state\":\"{}\",\"statcan_read_exit\":{},\"forecast_id\":\"{}\",\"tape_entry_id\":\"{}\",\"proper_loss_ppm\":{},\"scored_count\":{},\"eligible_after_cutoff\":{},\"replay_bit_identical\":{},\"replay_digest\":\"{}\",\"trace_events\":{}}}\n",
            manifest.lane_entries.len(),
            manifest.manifest_digest.to_hex(),
            statcan_view.state.label(),
            statcan_view.read_exit_code,
            committed_prim.forecast_id.as_str(),
            committed_snap.entry_id.as_digest().to_hex(),
            outcome.proper_loss_ppm.unwrap_or(0),
            score_report.eligible_scored_count,
            eligible_after_cutoff,
            replay_bit_identical,
            r1.combined_digest.to_hex(),
            sink.events.len()
        );
        (0, out, String::new())
    } else {
        let out = format!(
            "ok: tape-register (week1_lanes={}, statcan={}, eligible_after_cutoff={}, replay_bit_identical={}, digest={})\n",
            manifest.lane_entries.len(),
            statcan_view.state.label(),
            eligible_after_cutoff,
            replay_bit_identical,
            r1.combined_digest.to_hex()
        );
        (0, out, String::new())
    }
}

fn run_statcan_status_case(json_mode: bool) -> (i32, String, String) {
    let mut store = InMemoryFaultStore::default();
    let mut sink = VecTraceSink::new();
    let mut tape_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink).expect("writer");
    let mut tape = TapeRegistry::new(WorldKind::Sim);

    let t_week1 = 1_770_000_000_i64;
    let t_statcan_paused = t_week1 - 50 * 86_400;
    let t_now = DcInstant::from_secs(t_week1 + 3_600).expect("now");
    populate_section_10_4_week_1_tape(
        &mut tape,
        &mut store,
        &mut tape_writer,
        DcInstant::from_secs(t_week1).expect("w1"),
        DcInstant::from_secs(t_statcan_paused).expect("paused"),
        &mut sink,
    )
    .expect("populate week1");

    let spec = Section10Lane::StatCan13100768;
    let mon = StalenessMonitor::new(spec.default_max_age()).expect("mon");
    let view = tape.tape_status(&spec.lane_id(), t_now, mon, &mut sink);
    debug_assert_eq!(view.read_exit_code, STALE_READ_EXIT_CODE);

    let exit = i32::from(view.read_exit_code);
    if json_mode {
        let out = format!(
            "{{\"ok\":true,\"lane\":\"{}\",\"source\":\"{}\",\"state\":\"{}\",\"read_exit_code\":{},\"entries\":{}}}\n",
            view.lane,
            spec.source_slug(),
            view.state.label(),
            view.read_exit_code,
            view.entry_count
        );
        (exit, out, String::new())
    } else {
        let out = format!(
            "tape status: lane={} source={} state={} exit={}\n",
            view.lane,
            spec.source_slug(),
            view.state.label(),
            view.read_exit_code
        );
        (exit, out, String::new())
    }
}

fn render_refusal_response(
    case: &str,
    code: u16,
    exit_code: u8,
    name: &str,
    fix: &str,
    detail: &str,
    json_mode: bool,
) -> (i32, String, String) {
    let ref_id = format!("FDCARE-REF-{code:03}");
    if json_mode {
        let out = format!(
            "{{\"ok\":false,\"case\":\"{}\",\"refusal_code\":\"{}\",\"refusal_name\":\"{}\",\"exit_code\":{},\"refusal_fix\":\"{}\",\"detail\":\"{}\"}}\n",
            json_escape(case),
            ref_id,
            json_escape(name),
            exit_code,
            json_escape(fix),
            json_escape(detail)
        );
        (i32::from(exit_code), out, String::new())
    } else {
        let err = format!("{ref_id} ({name}, exit {exit_code}): {detail} [fix: {fix}]\n");
        (i32::from(exit_code), String::new(), err)
    }
}

fn emit_forecast_refusal(
    case: &str,
    err: &ForecastRefusal,
    json_mode: bool,
) -> (i32, String, String) {
    let cat = RefusalCatalog::embedded_m0();
    match err.to_refusal(cat) {
        Ok(r) => render_refusal_response(
            case,
            r.code().as_u16(),
            r.exit().as_u8(),
            r.name(),
            r.fix_hint(),
            &err.to_string(),
            json_mode,
        ),
        Err(e) => (
            8,
            String::new(),
            format!("RefusalCatalog raise error: {e}\n"),
        ),
    }
}

fn emit_tape_refusal(case: &str, err: &TapeRefusal, json_mode: bool) -> (i32, String, String) {
    let cat = RefusalCatalog::embedded_m0();
    match err.to_refusal(cat) {
        Ok(r) => render_refusal_response(
            case,
            r.code().as_u16(),
            r.exit().as_u8(),
            r.name(),
            r.fix_hint(),
            &err.to_string(),
            json_mode,
        ),
        Err(e) => (
            8,
            String::new(),
            format!("RefusalCatalog raise error: {e}\n"),
        ),
    }
}

fn run_negative_case(case: &str, json_mode: bool) -> (i32, String, String) {
    let mut store = InMemoryFaultStore::default();
    let mut sink = VecTraceSink::new();
    let mut fcst_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Forecast, 1, &mut sink).expect("fw");
    let mut tape_writer =
        LedgerWriter::open(&mut store, WorldKind::Sim, CellId::Tape, 1, &mut sink).expect("tw");
    let mut tape = TapeRegistry::new(WorldKind::Sim);
    let mut fcst = ForecastRegistry::new(WorldKind::Sim);

    let lane = Section10Lane::WonderProvisionalResidence;
    let t0 = 1_770_000_000_i64;
    let t_cut = t0 + 86_400;
    let t_rel = t_cut + 3_600;
    let rt0 = RecordTime::new(t0 * 1_000_000, "sim-clock", 0).expect("rt");
    let mon = StalenessMonitor::new(Duration::from_days(45).expect("45d")).expect("mon");

    match case {
        "backdate-tape" => {
            let e1 = make_tape_entry(lane, "2026-01", "snap-1", t_rel, b"v1");
            tape.append_entry(
                &mut store,
                &mut tape_writer,
                e1,
                RecordTime::new(t_rel * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("first entry");
            let backdated = make_tape_entry(lane, "2026-01", "snap-back", t_rel - 500, b"back");
            match tape.append_entry(
                &mut store,
                &mut tape_writer,
                backdated,
                RecordTime::new((t_rel + 10) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            ) {
                Err(e) => emit_tape_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "backdate-tape unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "overwrite-tape" => {
            let e1 = make_tape_entry(lane, "2026-01", "snap-1", t_rel, b"v1");
            tape.append_entry(
                &mut store,
                &mut tape_writer,
                e1,
                RecordTime::new(t_rel * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("first entry");
            let mutated = make_tape_entry(lane, "2026-01", "snap-1", t_rel, b"tampered");
            match tape.append_entry(
                &mut store,
                &mut tape_writer,
                mutated,
                RecordTime::new((t_rel + 10) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            ) {
                Err(e) => emit_tape_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "overwrite-tape unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "edit-forecast" => {
            let rec = make_sim_forecast(
                "q-neg-edit",
                "slot-1",
                PrincipalKind::Baseline,
                "seasonal-naive",
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![500_000, 500_000],
            );
            fcst.register(
                &mut store,
                &mut fcst_writer,
                rec.clone(),
                None,
                rt0.clone(),
                &mut sink,
            )
            .expect("base");
            let mut edited = rec;
            edited.distribution =
                ForecastDistribution::categorical_ppm(vec![800_000, 200_000]).unwrap();
            match fcst.register(&mut store, &mut fcst_writer, edited, None, rt0, &mut sink) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "edit-forecast unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "late-registration" => {
            let base = make_sim_forecast(
                "q-neg-late",
                "slot-base",
                PrincipalKind::Baseline,
                "seasonal-naive",
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![500_000, 500_000],
            );
            fcst.register(&mut store, &mut fcst_writer, base, None, rt0, &mut sink)
                .expect("base");
            let late = make_sim_forecast(
                "q-neg-late",
                "slot-late",
                PrincipalKind::Model,
                "model-late",
                lane,
                ForecastPurpose::ProspectivePrimary,
                t_cut + 5,
                t_cut,
                vec![600_000, 400_000],
            );
            match fcst.register(
                &mut store,
                &mut fcst_writer,
                late,
                None,
                RecordTime::new((t_cut + 5) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            ) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "late-registration unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "non-first-snapshot" => {
            let base = make_sim_forecast(
                "q-neg-nonfirst",
                "slot-base",
                PrincipalKind::Baseline,
                "seasonal-naive",
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![500_000, 500_000],
            );
            let c = fcst
                .register(&mut store, &mut fcst_writer, base, None, rt0, &mut sink)
                .expect("base");
            tape.append_entry(
                &mut store,
                &mut tape_writer,
                make_tape_entry(lane, "2026-01", "snap-1", t_rel, b"first"),
                RecordTime::new(t_rel * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("snap1");
            let s2 = tape
                .append_entry(
                    &mut store,
                    &mut tape_writer,
                    make_tape_entry(lane, "2026-01", "snap-2", t_rel + 3_600, b"second"),
                    RecordTime::new((t_rel + 3_600) * 1_000_000, "sim", 0).expect("rt"),
                    &mut sink,
                )
                .expect("snap2");
            match fcst.resolve_from_tape(
                &mut store,
                &mut fcst_writer,
                &mut tape_writer,
                &mut tape,
                &c.forecast_id,
                &VintageRef::mint("2026-01").expect("v"),
                s2.entry_id,
                ClaimId::from_digest(Digest32::blake3(b"out")),
                Some(0),
                ResolutionKind::First,
                DcInstant::from_secs(t_rel + 7_200).expect("now"),
                mon,
                RecordTime::new((t_rel + 7_200) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            ) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "non-first-snapshot unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "stale-lane-score" => {
            let spec = Section10Lane::StatCan13100768;
            let sc_mon = StalenessMonitor::new(spec.default_max_age()).expect("mon");
            tape.append_entry(
                &mut store,
                &mut tape_writer,
                make_tape_entry(spec, "2026-W01", "snap-1", t0 - 50 * 86_400, b"old"),
                RecordTime::new((t0 - 50 * 86_400) * 1_000_000, "sim", 0).expect("rt"),
                &mut sink,
            )
            .expect("stale snap");
            let base = make_sim_forecast(
                "q-neg-stale",
                "slot-base",
                PrincipalKind::Baseline,
                "seasonal-naive",
                spec,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![500_000, 500_000],
            );
            let c = fcst
                .register(&mut store, &mut fcst_writer, base, None, rt0, &mut sink)
                .expect("base");
            match fcst.score_lane_author(
                &tape,
                &[c.forecast_id],
                DcInstant::from_secs(t0 + 1_000).expect("now"),
                sc_mon,
                &mut sink,
            ) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "stale-lane-score unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "pooled-authors" => {
            let b1 = make_sim_forecast(
                "q-neg-pool",
                "slot-b",
                PrincipalKind::Baseline,
                "seasonal-naive",
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![500_000, 500_000],
            );
            let c1 = fcst
                .register(
                    &mut store,
                    &mut fcst_writer,
                    b1,
                    None,
                    rt0.clone(),
                    &mut sink,
                )
                .expect("b1");
            let m1 = make_sim_forecast(
                "q-neg-pool",
                "slot-m",
                PrincipalKind::Model,
                "model-a",
                lane,
                ForecastPurpose::ProspectivePrimary,
                t0 + 1,
                t_cut,
                vec![600_000, 400_000],
            );
            let c2 = fcst
                .register(&mut store, &mut fcst_writer, m1, None, rt0, &mut sink)
                .expect("m1");
            match fcst.score_lane_author(
                &tape,
                &[c1.forecast_id, c2.forecast_id],
                DcInstant::from_secs(t_rel).expect("now"),
                mon,
                &mut sink,
            ) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "pooled-authors unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "log-min-mass" => {
            let low = make_sim_forecast(
                "q-neg-mass",
                "slot-1",
                PrincipalKind::Baseline,
                "seasonal-naive",
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![100, 999_900],
            );
            match fcst.register(&mut store, &mut fcst_writer, low, None, rt0, &mut sink) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "log-min-mass unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "invalid-null-contract" => {
            let mut bad = make_sim_forecast(
                "q-neg-null",
                "slot-1",
                PrincipalKind::Baseline,
                "seasonal-naive",
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![500_000, 500_000],
            );
            bad.null_contract.filtration = FiltrationSpec::MarginalMeanOnly;
            match fcst.register(&mut store, &mut fcst_writer, bad, None, rt0, &mut sink) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "invalid-null-contract unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        "forged-assessment" => {
            let base = make_sim_forecast(
                "q-neg-forge",
                "slot-1",
                PrincipalKind::Baseline,
                "seasonal-naive",
                lane,
                ForecastPurpose::Baseline {
                    baseline_name: "seasonal-naive".to_owned(),
                },
                t0,
                t_cut,
                vec![500_000, 500_000],
            );
            let c = fcst
                .register(&mut store, &mut fcst_writer, base, None, rt0, &mut sink)
                .expect("base");
            let cut_ref = AnchorRef::from_anchor_entries(&[AnchorEntry::new(
                "CELL-FCST",
                c.reg_seq,
                c.reg_record_digest,
            )
            .expect("ae")])
            .expect("aref");
            let legit = fcst
                .assess_at_cut(&c.forecast_id, cut_ref, &mut sink)
                .expect("assess");
            let mut forged = legit.to_wire_bytes().expect("wire");
            let offset = 6 + 4 + c.forecast_id.as_str().len();
            forged[offset] = 1;
            forged.insert(offset + 1, 0);
            match ForecastAssessment::decode_wire_verified(&forged, &legit) {
                Err(e) => emit_forecast_refusal(case, &e, json_mode),
                Ok(_) => (
                    8,
                    String::new(),
                    "forged-assessment unexpectedly succeeded\n".to_owned(),
                ),
            }
        }
        unknown => (
            2,
            String::new(),
            format!(
                "FDCARE-REF-346: unknown tape-register case '{unknown}' [fix: use cycle, status-statcan, backdate-tape, overwrite-tape, edit-forecast, late-registration, non-first-snapshot, stale-lane-score, pooled-authors, log-min-mass, invalid-null-contract, forged-assessment]\n"
            ),
        ),
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}
