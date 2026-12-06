//! Immutable primaries and append-only descriptive views share one forecast slot.
use super::*;
use crate::ledger::{CommittedHead, Frame};

struct Harness {
    store: InMemoryFaultStore,
    writer: LedgerWriter,
    registry: ForecastRegistry,
    primary: CommittedForecast,
}

impl Harness {
    fn new() -> Self {
        let mut store = InMemoryFaultStore::default();
        let mut writer = LedgerWriter::open(
            &mut store,
            WorldKind::Sim,
            CellId::Forecast,
            1,
            &mut NoopTraceSink,
        )
        .unwrap();
        let mut registry = ForecastRegistry::new(WorldKind::Sim);
        let baseline = make_record(
            WorldKind::Sim,
            "q-views",
            "slot-views",
            PrincipalKind::Baseline,
            "seasonal-naive",
            Section10Lane::WonderProvisionalResidence,
            ForecastPurpose::Baseline {
                baseline_name: "seasonal-naive".into(),
            },
            100,
            200,
            vec![500_000, 500_000],
        );
        registry
            .register(
                &mut store,
                &mut writer,
                baseline,
                None,
                RecordTime::new(100_000_000, "sim", 0).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap();
        let primary = registry
            .register(
                &mut store,
                &mut writer,
                make_record(
                    WorldKind::Sim,
                    "q-views",
                    "slot-views",
                    PrincipalKind::Agent,
                    "agent-views",
                    Section10Lane::WonderProvisionalResidence,
                    ForecastPurpose::ProspectivePrimary,
                    101,
                    200,
                    vec![750_000, 250_000],
                ),
                None,
                RecordTime::new(101_000_000, "sim", 0).unwrap(),
                &mut NoopTraceSink,
            )
            .unwrap();
        Self { store, writer, registry, primary }
    }

    fn view(&self, at: i64, p: u32) -> ForecastRecord {
        let mut record = self.primary.record.clone();
        record.purpose = ForecastPurpose::ProspectiveSecondaryView;
        record.registered_at = DcInstant::from_secs(at).unwrap();
        record.distribution = ForecastDistribution::categorical_ppm(vec![p, 1_000_000 - p])
            .unwrap();
        record
    }

    fn register(&mut self, record: ForecastRecord) -> Result<CommittedForecast, ForecastRefusal> {
        let time = RecordTime::new(record.registered_at.as_micros(), "sim", 0).unwrap();
        self.registry.register(
            &mut self.store,
            &mut self.writer,
            record,
            None,
            time,
            &mut NoopTraceSink,
        )
    }

    fn reopen(&mut self) {
        self.registry =
            ForecastRegistry::open(&mut self.store, WorldKind::Sim, &mut NoopTraceSink)
                .unwrap();
    }

    fn assert_frozen(&self, expected_views: usize) {
        let record = &self.primary.record;
        assert_eq!(
            self.registry
                .get_by_slot(&record.question, &record.slot, &record.author),
            Some(&self.primary)
        );
        let history = self.registry
            .registrations_for_slot(&record.question, &record.slot, &record.author)
            .collect::<Vec<_>>();
        assert_eq!(history.len(), expected_views);
        assert_eq!(history[0], &self.primary);
        assert!(history.windows(2).all(|pair| pair[0].reg_seq < pair[1].reg_seq));
    }
}

#[test]
fn every_view_survives_restart_and_exact_retries_keep_the_primary_frozen() {
    let mut h = Harness::new();
    let first = h.register(h.view(150, 600_000)).unwrap();
    // A post-cutoff view is useful history, never a replacement prospective forecast.
    let second = h.register(h.view(250, 900_000)).unwrap();
    h.assert_frozen(3);
    h.writer.close(&mut h.store).unwrap();
    crate::ledger::handover_cell_epoch(
        &mut h.store,
        WorldKind::Sim,
        CellId::Forecast,
        1,
        2,
        &mut NoopTraceSink,
    )
    .unwrap();
    h.writer = LedgerWriter::open(
        &mut h.store,
        WorldKind::Sim,
        CellId::Forecast,
        2,
        &mut NoopTraceSink,
    )
    .unwrap();
    h.reopen();
    h.assert_frozen(3);
    assert_eq!(h.registry.due(DcInstant::from_secs(300).unwrap()).len(), 2);
    let head = h.writer.committed_head();
    for expected in [first, h.primary.clone(), second] {
        assert_eq!(h.register(expected.record.clone()).unwrap(), expected);
        assert_eq!(h.writer.committed_head(), head);
    }
    let record = &h.primary.record;
    let old_cut = Anchor(vec![(
        CellId::Forecast,
        h.primary.reg_seq,
        h.primary.reg_record_digest,
    )]);
    let before = ForecastRegistry::open_at_anchor(
        &mut h.store,
        WorldKind::Sim,
        &old_cut,
        &mut NoopTraceSink,
    )
    .unwrap();
    assert_eq!(before
        .registrations_for_slot(&record.question, &record.slot, &record.author)
        .count(), 1);
}

#[test]
fn changed_primary_and_changed_secondary_context_refuse_without_appending() {
    let mut h = Harness::new();
    let view = h.view(150, 600_000);
    let mut variants = Vec::new();
    let mut changed = view.clone();
    changed.purpose = ForecastPurpose::ProspectivePrimary;
    variants.push(changed);
    let mut changed = view.clone();
    changed.cutoff_rule = CutoffRule::StrictValidStart(DcInstant::from_secs(300).unwrap());
    variants.push(changed);
    let mut changed = view.clone();
    changed.config_digest = Digest32::blake3(b"different-resolver");
    variants.push(changed);
    let mut changed = view.clone();
    changed.required_baselines = vec!["different-baseline".into()];
    variants.push(changed);
    let mut changed = view.clone();
    changed.distribution =
        ForecastDistribution::categorical_ppm(vec![500_000, 300_000, 200_000]).unwrap();
    variants.push(changed);
    let mut changed = view.clone();
    changed.scoring_rule = ScoringRule::Brier;
    variants.push(changed);
    let mut changed = view.clone();
    changed.segment.region = "CA-ON".into();
    variants.push(changed);
    let mut changed = view.clone();
    changed.lane = Section10Lane::WonderProvisionalOccurrence.lane_id();
    changed.segment.lane = changed.lane.clone();
    variants.push(changed);
    let mut changed = view.clone();
    changed.registered_at = DcInstant::from_secs(99).unwrap();
    variants.push(changed);
    let mut changed = view.clone();
    changed.null_contract.allocation =
        ErrorAllocation::new(100, ErrorAllocationMethod::SingleTest).unwrap();
    variants.push(changed);
    let head = h.writer.committed_head();
    for invalid in variants {
        assert_eq!(h.register(invalid).unwrap_err().code(), 230);
        assert_eq!(h.writer.committed_head(), head);
    }
    // A new implementation may provide the descriptive distribution without rewriting
    // the primary's code identity, study, resolver or registered outcome domain.
    let mut updated_model = view;
    updated_model.code_digest = Digest32::blake3(b"model-v2");
    h.register(updated_model).unwrap();
    h.reopen();
    h.assert_frozen(2);
}

#[test]
fn secondary_views_cannot_replace_the_primary_score_or_become_eligible() {
    let mut h = Harness::new();
    let mut tw = LedgerWriter::open(
        &mut h.store, WorldKind::Sim, CellId::Tape, 1, &mut NoopTraceSink,
    ).unwrap();
    let mut tape = TapeRegistry::new(WorldKind::Sim);
    let lane = Section10Lane::WonderProvisionalResidence;
    let entry = commit_tape_snap(
        &mut h.store, &mut tw, &mut tape, lane, "view-vintage", "view-capture", 210,
        &mut NoopTraceSink,
    );
    let monitor = StalenessMonitor::new(lane.default_max_age()).unwrap();
    let outcome = h.registry.resolve_from_tape(
        &mut h.store, &mut h.writer, &mut tw, &mut tape, &h.primary.forecast_id,
        &VintageRef::mint("view-vintage").unwrap(), entry,
        ClaimId::from_digest(Digest32::blake3(b"view-outcome")), Some(0),
        ResolutionKind::First, DcInstant::from_secs(220).unwrap(), monitor,
        RecordTime::new(220_000_000, "sim", 0).unwrap(), &mut NoopTraceSink,
    ).unwrap();
    let secondary = h.register(h.view(250, 990_000)).unwrap();
    h.reopen();
    h.assert_frozen(2);
    assert_eq!(h.registry.outcome(&h.primary.forecast_id), Some(&outcome));
    assert!(h.registry.outcome(&secondary.forecast_id).is_none());
    let cut = LedgerReader::new(WorldKind::Sim).snapshot_closed_anchor(
        &mut h.store, &[CellId::Forecast, CellId::Tape], &mut NoopTraceSink,
    ).unwrap();
    let assessment = h.registry.assess_at_verified_cut(
        &mut h.store, &secondary.forecast_id, &cut, &mut NoopTraceSink,
    ).unwrap();
    assert_eq!(assessment.eligible(),
        &Eligibility::Descriptive(DescriptiveReason::NonPrimaryView));
    assert_eq!(assessment.calibration(), &CalibrationFlag::Uncalibrated);
    assert_eq!(h.registry.score_lane_author(
        &tape, &[secondary.forecast_id], DcInstant::from_secs(260).unwrap(), monitor,
        &mut NoopTraceSink,
    ).unwrap_err().code(), 225);
    let report = h.registry.score_lane_author(
        &tape, std::slice::from_ref(&h.primary.forecast_id),
        DcInstant::from_secs(260).unwrap(), monitor, &mut NoopTraceSink,
    ).unwrap();
    assert_eq!(report.eligible_scored_count, 1);
    assert_eq!(report.mean_proper_loss_ppm, outcome.proper_loss_ppm.unwrap());
}

fn append_raw(h: &mut Harness, record: &ForecastRecord) {
    let time = RecordTime::new(record.registered_at.as_micros(), "sim", 0).unwrap();
    let body = h.writer.append(
        &mut h.store,
        AppendRequest {
            world: WorldKind::Sim,
            kind: RecordKind::ClaimCommit,
            recorded: time.clone(),
            body_bytes: record.to_canonical_bytes().unwrap(),
            deps: vec![],
            metadata: MetadataContract::non_personal(),
            expected_seq: None,
        },
        &mut NoopTraceSink,
    ).unwrap();
    let payload = RegistrationPayload {
        forecast_id: record.forecast_id().unwrap().as_str().into(),
        question_id: record.question.as_str().into(),
        author_principal: record.author.canonical_label(),
        registered_at_us: record.registered_at.as_micros(),
        availability_cutoff_lo_us: record.cutoff_rule.lower_bound().as_micros(),
        prediction_digest: body.record.body,
        amends_forecast_id: None,
    };
    // The writer correctly rejects duplicate IDs before publication. Plant a
    // correctly chained and authenticated record directly so this test reaches
    // the independent semantic checks performed when reopening stored history.
    let bytes = payload.to_canonical_bytes().unwrap();
    let digest = Digest32::blake3(&bytes);
    let registration = LedgerRecord {
        cell: CellId::Forecast,
        epoch: h.writer.epoch(),
        seq: body.record.seq + 1,
        prev: body.digest,
        body: digest,
        kind: RecordKind::Registration,
        deps: vec![(CellId::Forecast, body.record.seq)],
        recorded: time,
    };
    let frame = Frame::from_record_bytes(registration.to_canonical_bytes().unwrap())
        .unwrap()
        .to_canonical_bytes()
        .unwrap();
    let key = h.store.cell_mac_key(WorldKind::Sim, CellId::Forecast).unwrap();
    let head = CommittedHead::new_authenticated(
        &key,
        WorldKind::Sim,
        CellId::Forecast,
        registration.epoch,
        registration.seq,
        registration.digest().unwrap(),
    );
    h.store.put_cas_object(WorldKind::Sim, digest, &bytes).unwrap();
    h.store.fsync_cas(WorldKind::Sim, digest).unwrap();
    h.store.append_segment_bytes(
        WorldKind::Sim, CellId::Forecast, registration.epoch, &frame,
    ).unwrap();
    h.store.fsync_segment(WorldKind::Sim, CellId::Forecast, registration.epoch).unwrap();
    h.store.write_committed_head(WorldKind::Sim, head).unwrap();
    h.store.fsync_head(WorldKind::Sim, CellId::Forecast).unwrap();
    h.store.fsync_dir(WorldKind::Sim, CellId::Forecast).unwrap();
    let authenticated = LedgerReader::new(WorldKind::Sim)
        .read_committed_records(&mut h.store, CellId::Forecast, &mut NoopTraceSink)
        .unwrap();
    assert_eq!(authenticated.last(), Some(&registration));
}

#[test]
fn authenticated_reopen_rejects_primary_replacement_and_duplicate_view_commits() {
    let mut replacement = Harness::new();
    let mut forged = replacement.view(150, 900_000);
    forged.purpose = ForecastPurpose::ProspectivePrimary;
    append_raw(&mut replacement, &forged);
    assert_eq!(ForecastRegistry::open(
        &mut replacement.store, WorldKind::Sim, &mut NoopTraceSink,
    ).unwrap_err().code(), 235);

    let mut duplicate = Harness::new();
    let view = duplicate.view(150, 900_000);
    duplicate.register(view.clone()).unwrap();
    append_raw(&mut duplicate, &view);
    assert_eq!(ForecastRegistry::open(
        &mut duplicate.store, WorldKind::Sim, &mut NoopTraceSink,
    ).unwrap_err().code(), 235);

    let mut context = Harness::new();
    let mut view = context.view(150, 900_000);
    view.config_digest = Digest32::blake3(b"rewritten-resolver");
    append_raw(&mut context, &view);
    assert_eq!(ForecastRegistry::open(
        &mut context.store, WorldKind::Sim, &mut NoopTraceSink,
    ).unwrap_err().code(), 235);
}
