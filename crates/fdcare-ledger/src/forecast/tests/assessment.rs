//! Actual committed-history tests for cut isolation and independently absent evidence.
use super::*;
use crate::tape::VoidReason;

struct Harness {
    world: WorldKind,
    store: InMemoryFaultStore,
    forecast_writer: LedgerWriter,
    tape_writer: LedgerWriter,
    forecasts: ForecastRegistry,
    tape: TapeRegistry,
}

impl Harness {
    fn new(world: WorldKind) -> Self {
        let mut store = InMemoryFaultStore::default();
        let forecast_writer =
            LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut NoopTraceSink).unwrap();
        let tape_writer =
            LedgerWriter::open(&mut store, world, CellId::Tape, 1, &mut NoopTraceSink).unwrap();
        Self {
            world,
            store,
            forecast_writer,
            tape_writer,
            forecasts: ForecastRegistry::new(world),
            tape: TapeRegistry::new(world),
        }
    }

    fn register(&mut self, witness: Option<WitnessTimeBound>) -> CommittedForecast {
        let record = make_record(
            self.world,
            "q-assessment",
            "slot-assessment",
            PrincipalKind::Baseline,
            "seasonal-naive",
            Section10Lane::WonderProvisionalResidence,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".into(),
            },
            100,
            200,
            vec![750_000, 250_000],
        );
        self.forecasts
            .register(
                &mut self.store,
                &mut self.forecast_writer,
                record,
                witness,
                RecordTime::new(100_000_000, "sim", 0).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap()
    }

    fn capture(&mut self, snapshot: &str, at: i64) -> TapeEntryId {
        commit_tape_snap(
            &mut self.store,
            &mut self.tape_writer,
            &mut self.tape,
            Section10Lane::WonderProvisionalResidence,
            "v1",
            snapshot,
            at,
            &mut NoopTraceSink,
        )
    }

    fn resolve(
        &mut self,
        id: &ForecastId,
        entry: TapeEntryId,
        kind: ResolutionKind,
        category: Option<usize>,
        at: i64,
    ) -> ForecastOutcomeRecord {
        self.forecasts
            .resolve_from_tape(
                &mut self.store,
                &mut self.forecast_writer,
                &mut self.tape_writer,
                &mut self.tape,
                id,
                &VintageRef::mint("v1").unwrap(),
                entry,
                ClaimId::from_digest(Digest32::blake3(b"assessment-observed")),
                category,
                kind,
                DcInstant::from_secs(at).unwrap(),
                StalenessMonitor::new(Section10Lane::WonderProvisionalResidence.default_max_age())
                    .unwrap(),
                RecordTime::new(at * 1_000_000, "sim", 0).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap()
    }

    fn cut(&mut self) -> Anchor {
        LedgerReader::new(self.world)
            .snapshot_closed_anchor(
                &mut self.store,
                &[CellId::Forecast, CellId::Tape],
                &mut NoopTraceSink,
            )
            .unwrap()
    }

    fn assess(&mut self, id: &ForecastId, cut: &Anchor) -> ForecastAssessment {
        self.forecasts
            .assess_at_verified_cut(&mut self.store, id, cut, &mut NoopTraceSink)
            .unwrap()
    }

    fn scoring_view(&mut self, cut: &Anchor) -> ForecastScoringView {
        ForecastScoringView::open_at_anchor(&mut self.store, self.world, cut, &mut NoopTraceSink)
            .unwrap()
    }
}

fn registration_cut(registered: &CommittedForecast) -> Anchor {
    Anchor(vec![(
        CellId::Forecast,
        registered.reg_seq,
        registered.reg_record_digest,
    )])
}

#[test]
fn authenticated_historical_assessment_excludes_future_outcomes_and_captures() {
    let mut h = Harness::new(WorldKind::Sim);
    let registered = h.register(None);
    let id = &registered.forecast_id;
    let initial_cut = registration_cut(&registered);
    let initial = h.assess(id, &initial_cut);
    assert_eq!(initial.lane_evidence(), LaneEvidence::descriptive(0, false));
    assert_eq!(initial.calibration(), &CalibrationFlag::Uncalibrated);

    let entry = h.capture("first", 210);
    let capture_cut = h.cut();
    let outcome = h.resolve(id, entry, ResolutionKind::First, Some(0), 220);
    let first_cut = h.cut();
    let resolved = h.assess(id, &first_cut);
    assert_eq!(resolved.lane_evidence(), LaneEvidence::descriptive(1, true));
    assert_eq!(resolved.calibration(), &CalibrationFlag::Uncalibrated);
    assert_eq!(resolved.lane_evidence().unavailable_evidence().len(), 7);

    let revision = h.capture("revision", 230);
    h.resolve(id, revision, ResolutionKind::Restated(1), Some(1), 240);
    assert_eq!(h.assess(id, &initial_cut), initial);
    assert_eq!(h.assess(id, &first_cut), resolved);
    assert_eq!(
        h.forecasts
            .assess_at_cut(id, initial_cut.to_anchor_ref().unwrap(), &mut NoopTraceSink)
            .unwrap(),
        initial,
        "the receipt-only API cannot import a later outcome"
    );

    let old_forecasts =
        ForecastRegistry::open_at_anchor(&mut h.store, h.world, &initial_cut, &mut NoopTraceSink)
            .unwrap();
    assert!(old_forecasts.outcome(id).is_none());
    assert_eq!(
        old_forecasts.due(DcInstant::from_secs(250).unwrap()).len(),
        1
    );
    let old_tape =
        TapeRegistry::open_at_anchor(&mut h.store, h.world, &capture_cut, &mut NoopTraceSink)
            .unwrap();
    assert!(old_tape.get_entry(entry).is_some());
    assert!(old_tape.get_entry(revision).is_none());
    assert!(
        old_tape
            .resolutions_for_question(&registered.record.question)
            .is_empty()
    );
    assert_eq!(old_tape.head(), capture_cut.hwm(CellId::Tape));

    let report = h
        .forecasts
        .score_lane_author(
            &h.tape,
            &[id.clone(), id.clone()],
            DcInstant::from_secs(250).unwrap(),
            StalenessMonitor::new(Section10Lane::WonderProvisionalResidence.default_max_age())
                .unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    assert_eq!(report.eligible_scored_count, 1);
    assert_eq!(
        report.mean_proper_loss_ppm,
        outcome.proper_loss_ppm.unwrap()
    );
    assert_eq!(report.sequential_log_e_value_ppm, None);
    assert_eq!(report.lane_evidence, LaneEvidence::descriptive(1, true));

    let mut dangling = first_cut.clone();
    dangling.0.retain(|(cell, _, _)| *cell != CellId::Tape);
    assert_eq!(
        h.forecasts
            .assess_at_verified_cut(&mut h.store, id, &dangling, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        232
    );
    let mut forged = first_cut.clone();
    forged
        .0
        .iter_mut()
        .find(|(cell, _, _)| *cell == CellId::Forecast)
        .unwrap()
        .2 = Digest32::blake3(b"wrong cut");
    assert_eq!(
        h.forecasts
            .assess_at_verified_cut(&mut h.store, id, &forged, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        235
    );
    assert_eq!(
        h.forecasts
            .assess_at_cut(id, first_cut.to_anchor_ref().unwrap(), &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        232
    );
}

#[test]
fn witness_eligibility_is_local_to_the_authenticated_cut() {
    let mut h = Harness::new(WorldKind::Shadow);
    let registered = h.register(Some(WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse("witness-cut").unwrap(),
        accepted_lo: DcInstant::from_secs(100).unwrap(),
        accepted_hi: DcInstant::from_secs(101).unwrap(),
        detached_token_digest: Digest32::blake3(b"witness-token"),
        verified: true,
    }));
    assert!(registered.witness_seq.unwrap() > registered.reg_seq);
    let before_witness = registration_cut(&registered);
    let full_cut = h.cut();
    let unwitnessed = h.assess(&registered.forecast_id, &before_witness);
    assert_eq!(
        unwitnessed.eligible(),
        &Eligibility::Descriptive(DescriptiveReason::Unwitnessed)
    );
    let witnessed = h.assess(&registered.forecast_id, &full_cut);
    assert_eq!(witnessed.eligible(), &Eligibility::Eligible);
    assert_eq!(
        witnessed.lane_evidence(),
        LaneEvidence::descriptive(0, false)
    );
    assert_eq!(
        h.forecasts
            .assess_at_cut(
                &registered.forecast_id,
                before_witness.to_anchor_ref().unwrap(),
                &mut NoopTraceSink
            )
            .unwrap(),
        unwitnessed
    );
}

#[test]
fn scoring_view_keeps_outcome_and_source_freshness_at_one_cut() {
    let mut h = Harness::new(WorldKind::Sim);
    let registered = h.register(None);
    let id = &registered.forecast_id;
    let registration_only = registration_cut(&registered);
    let entry = h.capture("first", 210);
    let before_resolution = h.cut();
    let outcome = h.resolve(id, entry, ResolutionKind::First, Some(0), 220);
    let first_cut = h.cut();
    let monitor = StalenessMonitor::new(Duration::from_secs(100).unwrap()).unwrap();
    let now = DcInstant::from_secs(250).unwrap();
    let score = |view: &ForecastScoringView, at| {
        view.score_lane_author(std::slice::from_ref(id), at, monitor, &mut NoopTraceSink)
    };
    let first_view = h.scoring_view(&first_cut);
    let report = score(&first_view, now).unwrap();
    assert_eq!(first_view.anchor(), &first_cut);
    assert_eq!(
        first_view.forecasts().head(),
        first_cut.hwm(CellId::Forecast)
    );
    assert_eq!(first_view.tape().head(), first_cut.hwm(CellId::Tape));
    assert_eq!(report.eligible_scored_count, 1);
    assert_eq!(
        report.mean_proper_loss_ppm,
        outcome.proper_loss_ppm.unwrap()
    );

    assert_eq!(
        score(&first_view, DcInstant::from_secs(220).unwrap()).unwrap(),
        report
    );
    assert_eq!(
        score(&first_view, DcInstant::from_micros(219_999_999))
            .unwrap_err()
            .code(),
        248
    );

    // An outcome committed after this cut cannot turn the pending slot into a score.
    let pending = h.scoring_view(&before_resolution);
    assert!(pending.forecasts().outcome(id).is_none());
    assert_eq!(score(&pending, now).unwrap_err().code(), 223);
    // Omitting tape from a registration-only cut means no tape evidence, even though
    // a live head now exists. It is not permission to open that later head.
    let initial = h.scoring_view(&registration_only);
    assert!(initial.tape().head().is_none());
    assert!(initial.forecasts().outcome(id).is_none());
    assert_eq!(score(&initial, now).unwrap_err().code(), 234);

    let revision = h.capture("later-release", 390);
    h.resolve(id, revision, ResolutionKind::Restated(1), Some(1), 395);
    let latest_cut = h.cut();
    let latest = h.scoring_view(&latest_cut);
    let later = DcInstant::from_secs(400).unwrap();
    assert_eq!(
        score(&latest, later).unwrap(),
        report,
        "a source refresh permits a current read, while retaining the first outcome"
    );
    assert_eq!(
        score(&latest, DcInstant::from_secs(390).unwrap()).unwrap(),
        report,
        "the source refresh is available at its exact evidence boundary"
    );
    assert_eq!(
        score(&latest, DcInstant::from_micros(389_999_999))
            .unwrap_err()
            .code(),
        248,
        "a future source refresh cannot supply freshness before it is available"
    );
    assert_eq!(score(&first_view, now).unwrap(), report);
    assert_eq!(
        score(&h.scoring_view(&first_cut), now).unwrap(),
        report,
        "reopening the old cut still excludes the restatement and refreshed lane"
    );
    assert!(first_view.tape().get_entry(revision).is_none());
    assert_eq!(
        score(&first_view, later).unwrap_err().code(),
        234,
        "a future source refresh cannot make the earlier cut fresh"
    );

    let mut dangling = first_cut.clone();
    dangling.0.retain(|(cell, _, _)| *cell != CellId::Tape);
    assert_eq!(
        ForecastScoringView::open_at_anchor(&mut h.store, h.world, &dangling, &mut NoopTraceSink,)
            .unwrap_err()
            .code(),
        232
    );
    let mut forged = first_cut;
    forged
        .0
        .iter_mut()
        .find(|(cell, _, _)| *cell == CellId::Tape)
        .unwrap()
        .2 = Digest32::blake3(b"forged scoring cut");
    assert_eq!(
        ForecastScoringView::open_at_anchor(&mut h.store, h.world, &forged, &mut NoopTraceSink,)
            .unwrap_err()
            .code(),
        235
    );
}

#[test]
fn scoring_view_does_not_import_a_later_witness_into_an_earlier_cut() {
    let mut h = Harness::new(WorldKind::Shadow);
    let registered = h.register(Some(WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse("score-witness-cut").unwrap(),
        accepted_lo: DcInstant::from_secs(100).unwrap(),
        accepted_hi: DcInstant::from_secs(101).unwrap(),
        detached_token_digest: Digest32::blake3(b"score-witness-token"),
        verified: true,
    }));
    let id = &registered.forecast_id;
    let before_witness = registration_cut(&registered);
    let with_witness = h.cut();
    let witnessed = h.scoring_view(&with_witness);
    assert_eq!(
        witnessed
            .validate_evaluation_time(id, DcInstant::from_micros(100_999_999))
            .unwrap_err()
            .code(),
        248
    );
    witnessed
        .validate_evaluation_time(id, DcInstant::from_secs(101).unwrap())
        .unwrap();
    let unwitnessed = h.scoring_view(&before_witness);
    assert_eq!(
        unwitnessed
            .validate_evaluation_time(id, DcInstant::from_micros(99_999_999))
            .unwrap_err()
            .code(),
        248
    );
    unwitnessed
        .validate_evaluation_time(id, DcInstant::from_secs(100).unwrap())
        .unwrap();
    let entry = h.capture("first", 210);
    h.resolve(id, entry, ResolutionKind::First, Some(0), 220);
    let full_cut = h.cut();
    let now = DcInstant::from_secs(250).unwrap();
    let monitor =
        StalenessMonitor::new(Section10Lane::WonderProvisionalResidence.default_max_age()).unwrap();
    let current = h.scoring_view(&full_cut);
    let report = current
        .score_lane_author(std::slice::from_ref(id), now, monitor, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(report.eligible_scored_count, 1);

    let earlier = h.scoring_view(&before_witness);
    assert!(earlier.forecasts().get(id).unwrap().witness.is_none());
    assert_eq!(
        earlier
            .score_lane_author(std::slice::from_ref(id), now, monitor, &mut NoopTraceSink,)
            .unwrap_err()
            .code(),
        225
    );
    assert!(earlier.tape().get_entry(entry).is_none());
    assert_eq!(
        h.scoring_view(&full_cut)
            .score_lane_author(std::slice::from_ref(id), now, monitor, &mut NoopTraceSink,)
            .unwrap(),
        report
    );
}

#[test]
fn scoring_time_respects_committed_outcome_clock_uncertainty() {
    let mut h = Harness::new(WorldKind::Sim);
    let registered = h.register(None);
    let id = &registered.forecast_id;
    let entry = h.capture("first", 210);
    let monitor =
        StalenessMonitor::new(Section10Lane::WonderProvisionalResidence.default_max_age()).unwrap();
    h.forecasts
        .resolve_from_tape(
            &mut h.store,
            &mut h.forecast_writer,
            &mut h.tape_writer,
            &mut h.tape,
            id,
            &VintageRef::mint("v1").unwrap(),
            entry,
            ClaimId::from_digest(Digest32::blake3(b"delayed-score-publication")),
            Some(0),
            ResolutionKind::First,
            DcInstant::from_secs(220).unwrap(),
            monitor,
            RecordTime::new(230_000_000, "bounded-publication-clock", 500).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    let cut = h.cut();
    let view = h.scoring_view(&cut);
    assert_eq!(
        view.score_lane_author(
            std::slice::from_ref(id),
            DcInstant::from_micros(230_000_499),
            monitor,
            &mut NoopTraceSink,
        )
        .unwrap_err()
        .code(),
        248
    );
    assert_eq!(
        view.score_lane_author(
            std::slice::from_ref(id),
            DcInstant::from_micros(230_000_500),
            monitor,
            &mut NoopTraceSink,
        )
        .unwrap()
        .eligible_scored_count,
        1
    );
}

#[test]
fn voids_do_not_supply_precision_or_calibration_and_wire_claims_are_recomputed() {
    let mut h = Harness::new(WorldKind::Sim);
    let registered = h.register(None);
    let entry = h.capture("suppressed", 210);
    h.resolve(
        &registered.forecast_id,
        entry,
        ResolutionKind::Void(VoidReason::Suppressed),
        None,
        220,
    );
    let cut = h.cut();
    let assessment = h.assess(&registered.forecast_id, &cut);
    assert_eq!(
        assessment.lane_evidence(),
        LaneEvidence::descriptive(0, false)
    );
    assert_eq!(assessment.calibration(), &CalibrationFlag::Uncalibrated);
    let wire = assessment.to_wire_bytes().unwrap();
    assert_eq!(u16::from_le_bytes([wire[4], wire[5]]), 2);
    assert_eq!(
        ForecastAssessment::decode_wire_verified(&wire, &assessment).unwrap(),
        assessment
    );

    let mut invented = assessment.clone();
    invented.lane_evidence.expected_power_bps = Some(0);
    assert_eq!(
        ForecastAssessment::decode_wire_verified(&invented.to_wire_bytes().unwrap(), &assessment)
            .unwrap_err()
            .code(),
        238
    );
    invented = assessment.clone();
    invented.calibration = CalibrationFlag::Calibrated {
        record: CalibRecordId::mint("invented-calibration").unwrap(),
        epochs: 1,
    };
    assert_eq!(
        ForecastAssessment::decode_wire_verified(&invented.to_wire_bytes().unwrap(), &assessment)
            .unwrap_err()
            .code(),
        238
    );

    // Version 1 had only numeric evidence fields. Its zeroes remain claims requiring
    // recomputation; accepting them as None would silently bless an ambiguous record.
    let mut legacy = FMT_FASM_MAGIC.to_vec();
    legacy.extend_from_slice(&1_u16.to_le_bytes());
    encode_str_le(assessment.forecast_id.as_str(), &mut legacy).unwrap();
    assessment.eligible.encode_canonical(&mut legacy).unwrap();
    encode_calibration_flag(&assessment.calibration, &mut legacy).unwrap();
    legacy.extend_from_slice(&0_u16.to_le_bytes());
    legacy.extend_from_slice(&0_u32.to_le_bytes());
    legacy.extend_from_slice(&0_i64.to_le_bytes());
    legacy.push(0);
    legacy.extend_from_slice(&0_u16.to_le_bytes());
    legacy.extend_from_slice(&0_u16.to_le_bytes());
    for _ in 0..3 {
        legacy.extend_from_slice(&0_i64.to_le_bytes());
    }
    assessment
        .cut_anchor
        .as_digest()
        .encode_canonical(&mut legacy);
    assessment.record_digest.encode_canonical(&mut legacy);
    assert_eq!(
        ForecastAssessment::decode_wire_verified(&legacy, &assessment)
            .unwrap_err()
            .code(),
        238
    );
}

#[test]
fn anchored_readers_verify_transitive_dependency_cells() {
    let mut h = Harness::new(WorldKind::Sim);
    let registered = h.register(None);
    let mut claim_writer =
        LedgerWriter::open(&mut h.store, h.world, CellId::Claim, 1, &mut NoopTraceSink).unwrap();
    let append = |store: &mut InMemoryFaultStore, writer: &mut LedgerWriter, deps| {
        writer
            .append(
                store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind: RecordKind::ClaimCommit,
                    recorded: RecordTime::new(100_000_000, "sim", 0).unwrap(),
                    body_bytes: b"dependency-evidence".to_vec(),
                    deps,
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut NoopTraceSink,
            )
            .unwrap()
    };
    let claim = append(&mut h.store, &mut claim_writer, vec![]);
    let tape = append(
        &mut h.store,
        &mut h.tape_writer,
        vec![(CellId::Claim, claim.record.seq)],
    );
    let forecast = append(
        &mut h.store,
        &mut h.forecast_writer,
        vec![(CellId::Tape, tape.record.seq)],
    );
    let incomplete = Anchor(vec![
        (CellId::Forecast, forecast.record.seq, forecast.digest),
        (CellId::Tape, tape.record.seq, tape.digest),
    ]);
    assert_eq!(
        ForecastRegistry::open_at_anchor(&mut h.store, h.world, &incomplete, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        232
    );
    assert_eq!(
        TapeRegistry::open_at_anchor(&mut h.store, h.world, &incomplete, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        232
    );
    let mut complete = incomplete;
    complete
        .0
        .insert(0, (CellId::Claim, claim.record.seq, claim.digest));
    let forecast_view =
        ForecastRegistry::open_at_anchor(&mut h.store, h.world, &complete, &mut NoopTraceSink)
            .unwrap();
    assert!(forecast_view.get(&registered.forecast_id).is_some());
    let tape_view =
        TapeRegistry::open_at_anchor(&mut h.store, h.world, &complete, &mut NoopTraceSink).unwrap();
    assert_eq!(tape_view.head(), Some((tape.record.seq, tape.digest)));
}
