use super::*;
use fdcare_core::ids::MeasurandId;
use fdcare_core::rights::vintage::{ADAPTER_ID, AccessState, OBSERVATION_HEADER};
use fdcare_core::time::CivilDate;

use crate::forecast::{CutoffRule, Principal, ScoringRule, SlotId};
use crate::ledger::{InMemoryFaultStore, NoopTraceSink, StoreFault, StoreOp, handover_cell_epoch};
use crate::tape::{QuestionId, Section10Lane};

fn instant(seconds: i64) -> DcInstant {
    DcInstant::from_secs(seconds).unwrap()
}

fn record_time(seconds: i64) -> RecordTime {
    RecordTime::new(instant(seconds).as_micros(), "source-fixture", 0).unwrap()
}

fn base_record() -> ForecastRecord {
    let golden = include_str!("../../../../goldens/formats/FMT-FCST-1.golden.toml");
    let hex = golden
        .lines()
        .find_map(|line| line.strip_prefix("hex = \""))
        .unwrap()
        .trim_end_matches('"');
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect::<Vec<_>>();
    ForecastRecord::decode_canonical(&bytes).unwrap()
}

fn register_binding(
    store: &mut InMemoryFaultStore,
    forecast_writer: &mut LedgerWriter,
    binding: &SourceResolverBinding,
    baseline_mismatch: bool,
) -> (ForecastId, ForecastId) {
    register_predictions(store, forecast_writer, binding, baseline_mismatch, None)
}

fn register_predictions(
    store: &mut InMemoryFaultStore,
    forecast_writer: &mut LedgerWriter,
    binding: &SourceResolverBinding,
    baseline_mismatch: bool,
    predictions: Option<(ForecastDistribution, ForecastDistribution, ScoringRule)>,
) -> (ForecastId, ForecastId) {
    let spec = Section10Lane::from_slug(&binding.lane).unwrap();
    let mut baseline = base_record();
    baseline.question = QuestionId::parse(&binding.question).unwrap();
    baseline.slot = SlotId::parse(&binding.slot).unwrap();
    baseline.lane = spec.lane_id();
    baseline.segment.lane = baseline.lane.clone();
    baseline.segment.region = binding.region.clone();
    baseline.segment.estimand = binding.measurand.clone();
    baseline.segment.horizon_days = binding.horizon_days;
    baseline.measurand = MeasurandId::mint(&binding.measurand).unwrap();
    baseline.cutoff_rule = CutoffRule::StrictValidStart(instant(100));
    baseline.registered_at = instant(10);
    baseline.outcome_rule = spec.default_outcome_rule();
    baseline.config_digest = binding.digest().unwrap();
    if baseline_mismatch {
        baseline.config_digest = Digest32::blake3(b"a-different-fixed-resolver");
    }
    let primary_distribution =
        if let Some((baseline_prediction, primary_prediction, rule)) = predictions {
            baseline.distribution = baseline_prediction;
            baseline.scoring_rule = rule;
            primary_prediction
        } else {
            ForecastDistribution::categorical_ppm(vec![600_000, 400_000]).unwrap()
        };
    let mut registry = ForecastRegistry::new(WorldKind::Sim);
    let committed_baseline = registry
        .register(
            store,
            forecast_writer,
            baseline.clone(),
            None,
            record_time(10),
            &mut NoopTraceSink,
        )
        .unwrap();
    let mut primary = baseline;
    primary.author = Principal::new(PrincipalKind::Agent, "public-forecaster").unwrap();
    primary.segment.author = primary.author.clone();
    primary.purpose = ForecastPurpose::ProspectivePrimary;
    primary.required_baselines = vec!["seasonal-naive".into()];
    primary.distribution = primary_distribution;
    primary.registered_at = instant(11);
    primary.config_digest = binding.digest().unwrap();
    let primary = registry
        .register_prospective(
            store,
            forecast_writer,
            primary,
            None,
            record_time(11),
            &mut NoopTraceSink,
        )
        .unwrap()
        .forecast_id;
    (primary, committed_baseline.forecast_id)
}

struct Fixture {
    store: InMemoryFaultStore,
    forecast_writer: LedgerWriter,
    tape_writer: LedgerWriter,
    binding: SourceResolverBinding,
    manifest: SourceManifest,
    content: Vec<u8>,
    terms: Vec<u8>,
    primary: ForecastId,
    baseline: ForecastId,
}

impl Fixture {
    fn new(observation: &str, baseline_mismatch: bool) -> Self {
        Self::with_predictions(observation, baseline_mismatch, None)
    }

    fn with_predictions(
        observation: &str,
        baseline_mismatch: bool,
        predictions: Option<(ForecastDistribution, ForecastDistribution, ScoringRule)>,
    ) -> Self {
        let mut store = InMemoryFaultStore::new(b"trusted-public-source-fixture");
        let mut forecast_writer = LedgerWriter::open(
            &mut store,
            WorldKind::Sim,
            CellId::Forecast,
            1,
            &mut NoopTraceSink,
        )
        .unwrap();
        let tape_writer = LedgerWriter::open(
            &mut store,
            WorldKind::Sim,
            CellId::Tape,
            1,
            &mut NoopTraceSink,
        )
        .unwrap();
        let terms = b"Public aggregate source terms".to_vec();
        let content = format!("question,slot,measurand,region,horizon_days,value_microunits,status\nq-cpi-release,slot-nov,cpi.index,US,30,{observation}\n").into_bytes();
        let binding = SourceResolverBinding {
            source_id: "2.04".into(),
            lane: "cpi-segd02".into(),
            data_vintage: "2026-11".into(),
            population_vintage: None,
            adapter: ADAPTER_ID.into(),
            terms_sha256: Sha256::digest(&terms),
            question: "q-cpi-release".into(),
            slot: "slot-nov".into(),
            measurand: "cpi.index".into(),
            region: "US".into(),
            horizon_days: 30,
            outcome: if predictions.is_some() {
                SourceOutcomeDomain::NumericMicrounits
            } else {
                SourceOutcomeDomain::Categorical {
                    cutpoints_microunits: vec![300_000_000],
                }
            },
        };
        let policy = source_policy(&binding.source_id, &binding.lane).unwrap();
        let content_digest = Digest32::blake3(&content);
        let terms_digest = Digest32::blake3(&terms);
        let manifest = SourceManifest {
            wire_version: fdcare_core::rights::source_manifest::ManifestVersion::V2,
            content_len: Some(content.len() as u64),
            source_id: binding.source_id.clone(),
            resolver_lane: binding.lane.clone(),
            adapter: ADAPTER_ID.into(),
            endpoint_url: "https://api.bls.gov/publicAPI/v2/timeseries/data/".into(),
            fetched: instant(120),
            release_available_lo: instant(110),
            pull_date_utc: CivilDate::from_unix_days(0).unwrap(),
            data_vintage: binding.data_vintage.clone(),
            pop_vintage: None,
            content_digest,
            terms_digest,
            content_sha256: Sha256::digest(&content),
            terms_sha256: Sha256::digest(&terms),
            rights: policy.rights(content_digest, terms_digest),
            lane: policy.licence_lane,
            edition: None,
            access: AccessState::OperatorControlled,
            acquisition: None,
            pii_stripped_attestation: None,
            freshness: FreshnessState::Current,
            max_age_seconds: policy.max_age_seconds,
        };
        let (primary, baseline) = register_predictions(
            &mut store,
            &mut forecast_writer,
            &binding,
            baseline_mismatch,
            predictions,
        );
        Self {
            store,
            forecast_writer,
            tape_writer,
            binding,
            manifest,
            content,
            terms,
            primary,
            baseline,
        }
    }

    fn resolve(
        &mut self,
        id: &ForecastId,
        seconds: i64,
    ) -> Result<ForecastOutcomeRecord, SourceResolutionRefusal> {
        let manifest = self.manifest.to_canonical_bytes().unwrap();
        resolve_source_snapshot(
            &mut self.store,
            &mut self.forecast_writer,
            &mut self.tape_writer,
            id,
            &self.binding,
            SourceSnapshot {
                manifest: &manifest,
                content: &self.content,
                terms: &self.terms,
            },
            instant(seconds),
            record_time(seconds),
            &mut NoopTraceSink,
        )
    }

    fn restart(&mut self, epoch: u64) {
        self.store.simulate_restart();
        self.forecast_writer = LedgerWriter::open(
            &mut self.store,
            WorldKind::Sim,
            CellId::Forecast,
            epoch,
            &mut NoopTraceSink,
        )
        .unwrap();
        self.tape_writer = LedgerWriter::open(
            &mut self.store,
            WorldKind::Sim,
            CellId::Tape,
            epoch,
            &mut NoopTraceSink,
        )
        .unwrap();
    }

    fn tape_head(&self) -> Option<crate::ledger::CommittedHead> {
        self.store
            .read_committed_head(WorldKind::Sim, CellId::Tape)
            .unwrap()
    }
}

#[test]
fn measured_source_resolves_fixed_bins_once_and_reopens_across_epochs() {
    let mut f = Fixture::new("301250000,observed", false);
    let primary = f.primary.clone();
    let result = f.resolve(&primary, 121).unwrap();
    assert_eq!(result.kind, ResolutionKind::First);
    assert_eq!(result.proper_loss_ppm, Some(720_000));
    let tape_head = f.tape_head();
    let baseline = f.baseline.clone();
    let baseline_result = f.resolve(&baseline, 122).unwrap();
    assert_eq!(baseline_result.outcome_claim, result.outcome_claim);
    assert_eq!(baseline_result.proper_loss_ppm, Some(500_000));
    assert_eq!(f.tape_head(), tape_head);
    f.store.simulate_restart();
    for cell in [CellId::Forecast, CellId::Tape] {
        handover_cell_epoch(&mut f.store, WorldKind::Sim, cell, 1, 2, &mut NoopTraceSink).unwrap();
    }
    f.restart(2);
    assert_eq!(f.resolve(&primary, 10_000_000).unwrap(), result);
    let registry =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(registry.outcome(&primary), Some(&result));
    let tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(tape.tape_show(&Section10Lane::CpiSegd02.lane_id()).len(), 1);
    assert_eq!(
        tape.source_evidence(result.tape_resolution_seq),
        Some((f.binding.digest().unwrap(), f.manifest.digest().unwrap()))
    );
    assert!(
        LedgerReader::new(WorldKind::Sim)
            .snapshot_closed_anchor(
                &mut f.store,
                &[CellId::Forecast, CellId::Tape],
                &mut NoopTraceSink
            )
            .is_ok()
    );
}

#[test]
fn source_denials_publish_no_tape_or_forecast_records() {
    let mut f = Fixture::new("301250000,observed", false);
    let primary = f.primary.clone();
    let original = f.forecast_writer.committed_head();
    f.content[0] ^= 1;
    assert_eq!(f.resolve(&primary, 121).unwrap_err().code(), 251);
    f.content[0] ^= 1;
    if let SourceOutcomeDomain::Categorical {
        cutpoints_microunits,
    } = &mut f.binding.outcome
    {
        cutpoints_microunits[0] += 1;
    }
    assert_eq!(f.resolve(&primary, 121).unwrap_err().code(), 234);
    if let SourceOutcomeDomain::Categorical {
        cutpoints_microunits,
    } = &mut f.binding.outcome
    {
        cutpoints_microunits[0] -= 1;
    }
    f.manifest.release_available_lo = instant(10);
    assert_eq!(f.resolve(&primary, 121).unwrap_err().code(), 221);
    f.manifest.release_available_lo = instant(110);
    assert_eq!(f.resolve(&primary, 10_000_000).unwrap_err().code(), 234);
    assert_eq!(f.tape_head(), None);
    assert_eq!(f.forecast_writer.committed_head(), original);
    f.resolve(&primary, 121).unwrap();

    let mut wrong_baseline = Fixture::new("301250000,observed", true);
    let primary = wrong_baseline.primary.clone();
    assert_eq!(
        wrong_baseline.resolve(&primary, 121).unwrap_err().code(),
        222
    );
    assert_eq!(wrong_baseline.tape_head(), None);
}

#[test]
fn suppressed_slot_is_void_and_source_bytes_are_required_on_reopen() {
    let mut f = Fixture::new(",suppressed", false);
    let primary = f.primary.clone();
    let result = f.resolve(&primary, 121).unwrap();
    assert_eq!(result.kind, ResolutionKind::Void(VoidReason::Suppressed));
    assert_eq!(result.proper_loss_ppm, None);
    f.restart(1);
    assert_eq!(f.resolve(&primary, 122).unwrap(), result);
    assert!(
        f.store
            .flip_cas_byte(WorldKind::Sim, f.manifest.content_digest, 0, 1)
    );
    assert_eq!(
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        235
    );
}

#[test]
fn every_publication_head_boundary_recovers_without_duplicate_capture_or_outcome() {
    for after_hits in 0..9 {
        let mut f = Fixture::new("301250000,observed", false);
        let primary = f.primary.clone();
        f.store.set_fault(Some(StoreFault::FailOn {
            op: StoreOp::FsyncHead,
            after_hits,
        }));
        assert!(
            f.resolve(&primary, 121).is_err(),
            "fault after {after_hits} publications"
        );
        f.restart(1);
        let result = f.resolve(&primary, 122).unwrap();
        assert_eq!(result.proper_loss_ppm, Some(720_000));
        let tape_head = f.tape_head();
        f.restart(1);
        assert_eq!(f.resolve(&primary, 123).unwrap(), result);
        assert_eq!(f.tape_head(), tape_head);
        let tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
        assert_eq!(tape.tape_show(&Section10Lane::CpiSegd02.lane_id()).len(), 1);
        assert_eq!(
            tape.resolutions_for_question(&QuestionId::parse(&f.binding.question).unwrap())
                .len(),
            1
        );
    }
}

#[test]
fn legacy_category_argument_cannot_reinterpret_a_committed_source_observation() {
    let mut f = Fixture::new("301250000,observed", false);
    let primary = f.primary.clone();
    // The source proof and tape resolution commit before the forecast category.
    f.store.set_fault(Some(StoreFault::FailOn {
        op: StoreOp::PutCas,
        after_hits: 7,
    }));
    assert!(f.resolve(&primary, 121).is_err());
    f.restart(1);
    let mut forecasts =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert!(forecasts.outcome(&primary).is_none());
    let mut tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    let resolution =
        tape.resolutions_for_question(&QuestionId::parse(&f.binding.question).unwrap())[0].clone();
    let before = f.forecast_writer.committed_head();
    let refusal = forecasts
        .resolve_from_tape(
            &mut f.store,
            &mut f.forecast_writer,
            &mut f.tape_writer,
            &mut tape,
            &primary,
            &VintageRef::mint(&format!(
                "{}:{}",
                f.binding.source_id, f.binding.data_vintage
            ))
            .unwrap(),
            resolution.resolution.entry,
            resolution.resolution.outcome,
            Some(0),
            ResolutionKind::First,
            instant(122),
            StalenessMonitor::new(Section10Lane::CpiSegd02.default_max_age()).unwrap(),
            record_time(122),
            &mut NoopTraceSink,
        )
        .unwrap_err();
    assert_eq!(refusal.code(), 228);
    assert_eq!(f.forecast_writer.committed_head(), before);
    assert_eq!(
        f.resolve(&primary, 122).unwrap().proper_loss_ppm,
        Some(720_000)
    );
}

#[test]
fn policy_requires_canonical_bytes_and_strict_ordered_cutpoints() {
    let f = Fixture::new("301250000,observed", false);
    let bytes = f.binding.to_canonical_bytes().unwrap();
    assert_eq!(
        SourceResolverBinding::decode_canonical(&bytes).unwrap(),
        f.binding
    );
    assert!(SourceResolverBinding::decode_canonical(&bytes[..bytes.len() - 1]).is_err());
    let mut invalid = f.binding.clone();
    invalid.outcome = SourceOutcomeDomain::Categorical {
        cutpoints_microunits: vec![30, 30],
    };
    assert!(invalid.to_canonical_bytes().is_err());
    invalid.outcome = SourceOutcomeDomain::Categorical {
        cutpoints_microunits: vec![30, 20],
    };
    assert!(invalid.to_canonical_bytes().is_err());
}

fn update_capture(fixture: &mut Fixture, content: Vec<u8>) {
    let binding = &fixture.binding;
    let policy = source_policy(&binding.source_id, &binding.lane).unwrap();
    fixture.content = content;
    fixture.manifest.source_id = binding.source_id.clone();
    fixture.manifest.resolver_lane = binding.lane.clone();
    fixture.manifest.data_vintage = binding.data_vintage.clone();
    fixture.manifest.max_age_seconds = policy.max_age_seconds;
    fixture.manifest.lane = policy.licence_lane;
    fixture.manifest.content_len = Some(fixture.content.len() as u64);
    fixture.manifest.content_digest = Digest32::blake3(&fixture.content);
    fixture.manifest.content_sha256 = Sha256::digest(&fixture.content);
    fixture.manifest.rights = policy.rights(
        fixture.manifest.content_digest,
        fixture.manifest.terms_digest,
    );
}

fn update_observation(fixture: &mut Fixture, observation: &str) {
    let binding = &fixture.binding;
    let content = format!(
        "{OBSERVATION_HEADER}\n{},{},{},{},{},{observation}\n",
        binding.question, binding.slot, binding.measurand, binding.region, binding.horizon_days
    )
    .into_bytes();
    update_capture(fixture, content);
}

/// When the counts of the WONDER fixture are due: its period starts at second 100 and lasts 30 days,
/// and twelve weeks follow.
const WONDER_RELEASE: i64 = 100 + (30 + 12 * 7) * 86_400;

/// Move the capture to a release at `available`, fetched ten seconds later.
fn release_at(fixture: &mut Fixture, available: DcInstant) {
    let fetched = available.try_add_micros(10_000_000).unwrap();
    let day = fetched.as_micros().div_euclid(86_400_000_000);
    fixture.manifest.release_available_lo = available;
    fixture.manifest.fetched = fetched;
    fixture.manifest.pull_date_utc = CivilDate::from_unix_days(day).unwrap();
}

fn wonder_fixture(observation: &str) -> Fixture {
    let mut f = Fixture::new("301250000,observed", false);
    f.binding.source_id = "1.02".into();
    f.binding.lane = Section10Lane::WonderProvisionalResidence.slug().into();
    f.binding.question = "q-wonder-release".into();
    f.binding.measurand = "deaths.provisional.residence".into();
    f.binding.population_vintage = Some("2025-vintage".into());
    f.binding.outcome = SourceOutcomeDomain::Categorical {
        cutpoints_microunits: vec![1_000_000],
    };
    f.manifest.pop_vintage = f.binding.population_vintage.clone();
    f.manifest.edition = Some("provisional-2026-11".into());
    f.manifest.endpoint_url = "https://wonder.cdc.gov/mcd-icd10-provisional.html".into();
    release_at(&mut f, instant(WONDER_RELEASE));
    update_observation(&mut f, observation);
    (f.primary, f.baseline) =
        register_binding(&mut f.store, &mut f.forecast_writer, &f.binding, false);
    f
}

#[test]
fn wonder_released_zero_is_scored_from_authenticated_source_and_reopens() {
    for (observation, category, loss) in [
        ("0,observed", 0, 320_000),
        ("10000000,observed", 1, 720_000),
    ] {
        let mut f = wonder_fixture(observation);
        let primary = f.primary.clone();
        let result = f.resolve(&primary, WONDER_RELEASE + 11).unwrap();
        assert_eq!(result.kind, ResolutionKind::First);
        assert_eq!(result.proper_loss_ppm, Some(loss));
        let binding_digest = f.binding.digest().unwrap();
        let manifest_digest = f.manifest.digest().unwrap();
        let tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
        assert_eq!(
            tape.source_evidence(result.tape_resolution_seq),
            Some((binding_digest, manifest_digest))
        );
        let assessment =
            reopen_source_assessment(&f.store, WorldKind::Sim, binding_digest, manifest_digest)
                .unwrap();
        assert_eq!(
            assessment.observation,
            Some(ForecastObservation::Category(category))
        );
        assert_eq!(assessment.kind, ResolutionKind::First);
        f.restart(1);
        let registry =
            ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
        assert_eq!(registry.outcome(&primary), Some(&result));
        assert!(
            LedgerReader::new(WorldKind::Sim)
                .snapshot_closed_anchor(
                    &mut f.store,
                    &[CellId::Forecast, CellId::Tape],
                    &mut NoopTraceSink,
                )
                .is_ok()
        );
    }
}

#[test]
fn wonder_unsafe_counts_publish_nothing_and_suppression_remains_void() {
    let mut f = wonder_fixture("0,observed");
    let primary = f.primary.clone();
    let forecast_head = f.forecast_writer.committed_head();
    let unsafe_counts = (1..=9)
        .map(|count| format!("{},observed", count * 1_000_000))
        .chain(
            [
                "-1,observed",
                "-1000000,observed",
                "500000,observed",
                "10500000,observed",
            ]
            .into_iter()
            .map(str::to_owned),
        );
    for observation in unsafe_counts {
        update_observation(&mut f, &observation);
        let refusal = f.resolve(&primary, WONDER_RELEASE + 11).unwrap_err();
        assert_eq!(refusal.code(), 255, "{observation}");
        assert_eq!(refusal.exit_code(), 7);
        assert_eq!(f.tape_head(), None);
        assert_eq!(f.forecast_writer.committed_head(), forecast_head);
    }
    update_observation(&mut f, ",suppressed");
    let result = f.resolve(&primary, WONDER_RELEASE + 11).unwrap();
    assert_eq!(result.kind, ResolutionKind::Void(VoidReason::Suppressed));
    assert_eq!(result.proper_loss_ppm, None);
    f.restart(1);
    let registry =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(registry.outcome(&primary), Some(&result));
}

#[test]
fn a_wonder_release_before_its_twelfth_week_settles_nothing() {
    for observation in ["10000000,observed", ",suppressed"] {
        let mut f = wonder_fixture(observation);
        let primary = f.primary.clone();
        let heads = (f.forecast_writer.committed_head(), f.tape_head());
        let just_early = instant(WONDER_RELEASE).try_add_micros(-1).unwrap();
        // Both captures are fresh when they are used, so nothing else refuses them.
        for (available, now) in [(instant(101), 112), (just_early, WONDER_RELEASE + 11)] {
            release_at(&mut f, available);
            let refusal = f.resolve(&primary, now).unwrap_err();
            assert_eq!((refusal.code(), refusal.exit_code()), (234, 6));
            assert!(refusal.to_string().contains("vintage rule"), "{refusal}");
            assert_eq!((f.forecast_writer.committed_head(), f.tape_head()), heads);
        }
        release_at(&mut f, instant(WONDER_RELEASE));
        f.resolve(&primary, WONDER_RELEASE + 11).unwrap();
    }
}

#[test]
fn the_wait_runs_from_the_end_of_the_period_where_the_rule_names_one() {
    let mut record = base_record();
    record.segment.horizon_days = 30;
    for lane in Section10Lane::ALL {
        record.outcome_rule = lane.default_outcome_rule();
        record.cutoff_rule = CutoffRule::StrictValidStart(instant(100));
        let waits = lane.source_slug() == "cdc-wonder-1.02";
        let due = waits.then(|| instant(WONDER_RELEASE));
        assert_eq!(record.outcome_release_lo(), due, "{}", lane.slug());
        record.cutoff_rule = CutoffRule::AvailabilityLowerBound {
            lower_bound: instant(500),
            author_non_access_attested: true,
        };
        let due = waits.then(|| instant(500));
        assert_eq!(record.outcome_release_lo(), due, "{}", lane.slug());
    }
    record.outcome_rule = OutcomeVintageRule::ProvisionalFixedLagWeeks { weeks: u16::MAX };
    record.segment.horizon_days = u32::MAX;
    record.cutoff_rule = CutoffRule::StrictValidStart(instant(100));
    let never = Some(DcInstant::from_micros(i64::MAX));
    assert_eq!(record.outcome_release_lo(), never);
    // A start a day before the epoch: the wait alone is past the last instant, the release is not.
    record.outcome_rule = OutcomeVintageRule::ProvisionalFixedLagWeeks { weeks: 12 };
    record.cutoff_rule = CutoffRule::StrictValidStart(DcInstant::from_micros(-86_400_000_000));
    record.segment.horizon_days = 106_751_908;
    let last_day = Some(DcInstant::from_micros(9_223_372_022_400_000_000));
    assert_eq!(record.outcome_release_lo(), last_day);
    record.segment.horizon_days += 1;
    assert_eq!(record.outcome_release_lo(), never);
}

/// A forecast of the same month under a rule without a lag settles from the early release, which
/// puts that release on the Tape. An outcome citing it for the forecast that has to wait is then
/// written by hand, and the ledger does not open. After the wait the same records do.
#[test]
fn a_ledger_with_an_early_wonder_outcome_does_not_reopen() {
    for (release, now, opens) in [
        (101, 112, false),
        (WONDER_RELEASE, WONDER_RELEASE + 11, true),
    ] {
        let mut f = wonder_fixture("10000000,observed");
        release_at(&mut f, instant(release));
        let mut registry =
            ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
        let mut record = registry.get(&f.baseline).unwrap().record.clone();
        record.author = Principal::new(PrincipalKind::Baseline, "release-day").unwrap();
        record.segment.author = record.author.clone();
        record.purpose = ForecastPurpose::Baseline {
            baseline_name: "release-day".into(),
        };
        record.outcome_rule = OutcomeVintageRule::ReleaseBatch {
            source: Section10Lane::WonderProvisionalResidence.source_id(),
        };
        let hasty = registry
            .register(
                &mut f.store,
                &mut f.forecast_writer,
                record,
                None,
                record_time(12),
                &mut NoopTraceSink,
            )
            .unwrap()
            .forecast_id;
        f.resolve(&hasty, now).unwrap();
        let primary = f.primary.clone();
        append_outcome(&mut f, &primary, ForecastObservation::Category(1), now + 1);
        let reopened = ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink);
        if opens {
            assert_eq!(
                reopened.unwrap().outcome(&primary).unwrap().proper_loss_ppm,
                Some(720_000)
            );
        } else {
            assert_eq!(reopened.unwrap_err().code(), 235);
        }
    }
}

#[test]
fn distinct_slots_under_one_question_resolve_their_own_frozen_measurements() {
    let mut f = Fixture::new("301250000,observed", false);
    let first_binding = f.binding.clone();
    let first_id = f.primary.clone();
    let mut content = f.content.clone();
    content.extend_from_slice(b"q-cpi-release,slot-dec,cpi.index,US,30,299000000,observed\n");
    update_capture(&mut f, content);
    let mut second_binding = first_binding.clone();
    second_binding.slot = "slot-dec".into();
    let (second_id, _) =
        register_binding(&mut f.store, &mut f.forecast_writer, &second_binding, false);
    let first = f.resolve(&first_id, 121).unwrap();
    f.binding = second_binding.clone();
    let second = f.resolve(&second_id, 122).unwrap();
    assert_eq!(first.proper_loss_ppm, Some(720_000));
    assert_eq!(second.proper_loss_ppm, Some(320_000));
    assert_eq!(first.tape_entry_id, second.tape_entry_id);
    assert_ne!(first.tape_resolution_seq, second.tape_resolution_seq);
    f.restart(1);
    f.binding = first_binding;
    assert_eq!(f.resolve(&first_id, 123).unwrap(), first);
    f.binding = second_binding;
    assert_eq!(f.resolve(&second_id, 123).unwrap(), second);
    let tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(
        tape.resolutions_for_question(&QuestionId::parse(&f.binding.question).unwrap())
            .len(),
        2
    );
}

#[test]
fn issuer_sources_with_the_same_lane_and_publisher_vintage_keep_distinct_first_captures() {
    let mut f = Fixture::new("301250000,observed", false);
    f.binding.source_id = "7.02".into();
    f.binding.lane = "issuer-kpi-sci-carriage".into();
    f.binding.data_vintage = "2026-Q3".into();
    f.binding.question = "q-sci-release".into();
    f.binding.measurand = "issuer.kpi".into();
    f.manifest.endpoint_url = "https://www.sec.gov/Archives/edgar/data/".into();
    update_capture(&mut f, b"question,slot,measurand,region,horizon_days,value_microunits,status\nq-sci-release,slot-nov,issuer.kpi,US,30,301250000,observed\n".to_vec());
    let first_binding = f.binding.clone();
    let first_manifest = f.manifest.clone();
    let first_content = f.content.clone();
    let (first_id, _) = register_binding(&mut f.store, &mut f.forecast_writer, &f.binding, false);
    f.binding.source_id = "7.03".into();
    f.binding.question = "q-carriage-release".into();
    update_capture(&mut f, b"question,slot,measurand,region,horizon_days,value_microunits,status\nq-carriage-release,slot-nov,issuer.kpi,US,30,299000000,observed\n".to_vec());
    let second_binding = f.binding.clone();
    let second_manifest = f.manifest.clone();
    let second_content = f.content.clone();
    let (second_id, _) = register_binding(&mut f.store, &mut f.forecast_writer, &f.binding, false);
    f.binding = first_binding;
    f.manifest = first_manifest;
    f.content = first_content;
    let first = f.resolve(&first_id, 121).unwrap();
    f.binding = second_binding;
    f.manifest = second_manifest;
    f.content = second_content;
    let second = f.resolve(&second_id, 122).unwrap();
    assert_ne!(first.tape_entry_id, second.tape_entry_id);
    assert_eq!(first.proper_loss_ppm, Some(720_000));
    assert_eq!(second.proper_loss_ppm, Some(320_000));
    f.restart(1);
    let registry =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(registry.outcome(&first_id), Some(&first));
    assert_eq!(registry.outcome(&second_id), Some(&second));
    let tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    let lane = Section10Lane::IssuerKpiSciCarriage.lane_id();
    assert_eq!(tape.tape_show(&lane).len(), 2);
    assert_eq!(
        tape.first_capture_entry(&lane, &VintageRef::mint("7.02:2026-Q3").unwrap())
            .unwrap()
            .entry_id,
        first.tape_entry_id
    );
    assert_eq!(
        tape.first_capture_entry(&lane, &VintageRef::mint("7.03:2026-Q3").unwrap())
            .unwrap()
            .entry_id,
        second.tape_entry_id
    );
}

#[test]
fn native_capture_codec_resolves_and_reopens_with_the_shared_manifest_identity() {
    let mut f = Fixture::new("301250000,observed", false);
    let capture = f.manifest.to_capture_manifest().unwrap();
    let bytes = format!("{}\n", capture.to_canonical_json()).into_bytes();
    let digest = capture.canonical_digest();
    assert_eq!(digest, Digest32::blake3(&bytes));
    let result = resolve_source_snapshot(
        &mut f.store,
        &mut f.forecast_writer,
        &mut f.tape_writer,
        &f.primary,
        &f.binding,
        SourceSnapshot {
            manifest: &bytes,
            content: &f.content,
            terms: &f.terms,
        },
        instant(121),
        record_time(121),
        &mut NoopTraceSink,
    )
    .unwrap();
    assert_eq!(result.kind, ResolutionKind::First);
    assert_eq!(result.proper_loss_ppm, Some(720_000));
    f.restart(1);
    let replay = reopen_source_assessment(
        &f.store,
        WorldKind::Sim,
        f.binding.digest().unwrap(),
        digest,
    )
    .unwrap();
    assert_eq!(replay.observation, Some(ForecastObservation::Category(1)));
    assert_eq!(replay.manifest.digest().unwrap(), digest);
}

#[test]
fn legacy_aggregate_capture_reopens_without_rewriting_its_proof() {
    let mut f = Fixture::new("301250000,observed", false);
    f.manifest.wire_version = fdcare_core::rights::source_manifest::ManifestVersion::V1;
    f.manifest.content_len = None;
    let original_bytes = f.manifest.to_canonical_bytes().unwrap();
    let original_digest = Digest32::blake3(&original_bytes);
    let primary = f.primary.clone();
    f.resolve(&primary, 121).unwrap();
    f.restart(1);
    let replay = reopen_source_assessment(
        &f.store,
        WorldKind::Sim,
        f.binding.digest().unwrap(),
        original_digest,
    )
    .unwrap();
    assert_eq!(
        replay.manifest.to_canonical_bytes().unwrap(),
        original_bytes
    );
    assert_eq!(replay.manifest.digest().unwrap(), original_digest);
}

fn interval_prediction(lo: i64, hi: i64) -> ForecastDistribution {
    ForecastDistribution::Interval {
        lo_ppm: lo,
        hi_ppm: hi,
        level_bps: 8000,
    }
}

fn numeric_interval_fixture(observation: &str) -> Fixture {
    Fixture::with_predictions(
        observation,
        false,
        Some((
            interval_prediction(298_000_000, 302_000_000),
            interval_prediction(300_000_000, 301_000_000),
            ScoringRule::Interval { level_bps: 8000 },
        )),
    )
}

#[test]
fn numeric_interval_sources_score_baselines_independently_and_reopen_across_epochs() {
    let mut f = numeric_interval_fixture("301250000,observed");
    let primary = f.primary.clone();
    let baseline = f.baseline.clone();
    let result = f.resolve(&primary, 121).unwrap();
    // Width 1 + (2 / 0.2) * 0.25 = 3.5; the baseline's in-band loss is its width 4.
    assert_eq!(result.proper_loss_ppm, Some(3_500_000));
    let tape_head = f.tape_head();
    let baseline_result = f.resolve(&baseline, 122).unwrap();
    assert_eq!(baseline_result.proper_loss_ppm, Some(4_000_000));
    assert_eq!(result.outcome_claim, baseline_result.outcome_claim);
    assert_eq!(
        result.tape_resolution_seq,
        baseline_result.tape_resolution_seq
    );
    assert_eq!(f.tape_head(), tape_head);

    f.store.simulate_restart();
    for cell in [CellId::Forecast, CellId::Tape] {
        handover_cell_epoch(&mut f.store, WorldKind::Sim, cell, 1, 2, &mut NoopTraceSink).unwrap();
    }
    f.restart(2);
    // An exact retry returns the old result even after its source freshness window.
    assert_eq!(f.resolve(&primary, 10_000_000).unwrap(), result);
    let registry =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(registry.outcome(&primary), Some(&result));
    assert_eq!(registry.outcome(&baseline), Some(&baseline_result));
}

#[test]
fn numeric_quantile_source_uses_registered_wis_with_exact_final_rounding() {
    let quantiles = |lo, median, hi| ForecastDistribution::Quantiles {
        pairs: vec![(1000, lo), (5000, median), (9000, hi)],
    };
    let mut f = Fixture::with_predictions(
        "303000000,observed",
        false,
        Some((
            quantiles(298_000_000, 300_000_000, 302_000_000),
            quantiles(300_000_000, 301_000_000, 302_000_000),
            ScoringRule::Wis {
                levels_bps: vec![8000],
            },
        )),
    );
    let primary = f.primary.clone();
    let baseline = f.baseline.clone();
    let primary_result = f.resolve(&primary, 121).unwrap();
    let baseline_result = f.resolve(&baseline, 122).unwrap();
    // WIS = (0.5 * |y - median| + 0.1 * interval_score) / 1.5.
    assert_eq!(primary_result.proper_loss_ppm, Some(1_466_667));
    assert_eq!(baseline_result.proper_loss_ppm, Some(1_933_333));
    f.restart(1);
    let registry =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert_eq!(registry.outcome(&primary), Some(&primary_result));
    assert_eq!(registry.outcome(&baseline), Some(&baseline_result));
}

#[test]
fn numeric_zero_and_signed_observations_remain_distinct_from_voids() {
    for (input, value, kind) in [
        ("0,observed", Some(0), ResolutionKind::First),
        ("-250000,observed", Some(-250_000), ResolutionKind::First),
        (
            ",suppressed",
            None,
            ResolutionKind::Void(VoidReason::Suppressed),
        ),
        (
            ",withdrawn",
            None,
            ResolutionKind::Void(VoidReason::Withdrawn),
        ),
        (
            ",source-gone",
            None,
            ResolutionKind::Void(VoidReason::SourceGone),
        ),
    ] {
        let mut f = Fixture::with_predictions(
            input,
            false,
            Some((
                interval_prediction(-2_000_000, 2_000_000),
                interval_prediction(-1_000_000, 1_000_000),
                ScoringRule::Interval { level_bps: 8000 },
            )),
        );
        let primary = f.primary.clone();
        let result = f.resolve(&primary, 121).unwrap();
        assert_eq!(result.kind, kind);
        assert_eq!(result.proper_loss_ppm, value.map(|_| 2_000_000));
        let observed = reopen_source_assessment(
            &f.store,
            WorldKind::Sim,
            f.binding.digest().unwrap(),
            f.manifest.digest().unwrap(),
        )
        .unwrap();
        assert_eq!(
            observed.observation,
            value.map(ForecastObservation::NumericMicrounits)
        );
        f.restart(1);
        let registry =
            ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
        assert_eq!(registry.outcome(&primary), Some(&result));
    }
}

#[test]
fn numeric_loss_overflow_and_stale_sources_publish_no_evidence() {
    let mut f = numeric_interval_fixture(&format!("{},observed", i64::MAX));
    let primary = f.primary.clone();
    let forecast_head = f.forecast_writer.committed_head();
    assert_eq!(f.resolve(&primary, 121).unwrap_err().code(), 228);
    assert_eq!(f.forecast_writer.committed_head(), forecast_head);
    assert_eq!(f.tape_head(), None);

    let mut stale = numeric_interval_fixture("301250000,observed");
    let primary = stale.primary.clone();
    let forecast_head = stale.forecast_writer.committed_head();
    assert_eq!(stale.resolve(&primary, 10_000_000).unwrap_err().code(), 234);
    assert_eq!(stale.forecast_writer.committed_head(), forecast_head);
    assert_eq!(stale.tape_head(), None);
}

#[test]
fn numeric_publication_recovers_at_every_head_boundary_without_duplicate_outcomes() {
    for after_hits in 0..9 {
        let mut f = numeric_interval_fixture("301250000,observed");
        let primary = f.primary.clone();
        f.store.set_fault(Some(StoreFault::FailOn {
            op: StoreOp::FsyncHead,
            after_hits,
        }));
        assert!(
            f.resolve(&primary, 121).is_err(),
            "fault after {after_hits} publications"
        );
        f.restart(1);
        let result = f.resolve(&primary, 122).unwrap();
        assert_eq!(result.proper_loss_ppm, Some(3_500_000));
        let tape_head = f.tape_head();
        f.restart(1);
        assert_eq!(f.resolve(&primary, 123).unwrap(), result);
        assert_eq!(f.tape_head(), tape_head);
        let tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
        assert_eq!(tape.tape_show(&Section10Lane::CpiSegd02.lane_id()).len(), 1);
        assert_eq!(
            tape.resolutions_for_question(&QuestionId::parse(&f.binding.question).unwrap())
                .len(),
            1
        );
    }
}

#[test]
fn numeric_binding_requires_v2_and_cannot_reinterpret_categorical_v1() {
    let categorical = Fixture::new("301250000,observed", false);
    let legacy = String::from_utf8(categorical.binding.to_canonical_bytes().unwrap()).unwrap();
    assert!(legacy.contains("\"format\":\"fdcare-source-resolver-v1\""));
    assert!(legacy.contains("\"cutpoints_microunits\":[300000000]"));
    assert!(!legacy.contains("outcome_kind"));
    assert_eq!(
        SourceResolverBinding::decode_canonical(legacy.as_bytes()).unwrap(),
        categorical.binding
    );

    let f = numeric_interval_fixture("301250000,observed");
    let bytes = f.binding.to_canonical_bytes().unwrap();
    assert_eq!(
        SourceResolverBinding::decode_canonical(&bytes).unwrap(),
        f.binding
    );
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\"format\":\"fdcare-source-resolver-v2\""));
    assert!(text.contains("\"outcome_kind\":\"numeric_microunits\""));
    for invalid in [
        text.replace("fdcare-source-resolver-v2", "fdcare-source-resolver-v1"),
        text.replace("numeric_microunits", "categorical"),
        text.replace(
            "\"outcome_kind\"",
            "\"cutpoints_microunits\":[],\"outcome_kind\"",
        ),
        legacy.replace("fdcare-source-resolver-v1", "fdcare-source-resolver-v2"),
    ] {
        assert_eq!(
            SourceResolverBinding::decode_canonical(invalid.as_bytes())
                .unwrap_err()
                .code(),
            248
        );
    }
    let mut record = base_record();
    record.config_digest = f.binding.digest().unwrap();
    assert_eq!(
        f.binding.validate_forecast(&record).unwrap_err().code(),
        228
    );
}

/// Commit an outcome by hand: two well-formed, authenticated records that cite the first Tape
/// resolution of the question, past every check of the resolver.
fn append_outcome(
    f: &mut Fixture,
    id: &ForecastId,
    observation: ForecastObservation,
    seconds: i64,
) {
    use crate::ledger::{Anchor, ResolutionPayload};
    let forecasts =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    let registered = forecasts.get(id).unwrap().clone();
    let tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    let taped = tape.resolutions_for_question(&registered.record.question)[0].clone();
    let mut append = |kind, body_bytes, deps| {
        f.forecast_writer
            .append(
                &mut f.store,
                AppendRequest {
                    world: WorldKind::Sim,
                    kind,
                    recorded: record_time(seconds),
                    body_bytes,
                    deps,
                    metadata: MetadataContract::non_personal(),
                    expected_seq: None,
                },
                &mut NoopTraceSink,
            )
            .unwrap()
    };
    let mut deps = vec![
        (CellId::Forecast, registered.reg_seq),
        (CellId::Tape, taped.seq),
    ];
    let observed = append(
        RecordKind::ClaimCommit,
        observation.to_canonical_bytes().unwrap(),
        deps.clone(),
    );
    let payload = ResolutionPayload {
        question_id: registered.record.question.to_string(),
        forecast_id: Some(id.to_string()),
        availability_cutoff_lo_us: registered.record.cutoff_rule.lower_bound().as_micros(),
        outcome_digest: taped.resolution_digest,
        resolution_anchor: Anchor(vec![
            (CellId::Forecast, observed.record.seq, observed.digest),
            (CellId::Tape, taped.seq, taped.record_digest),
        ]),
    };
    deps.push((CellId::Forecast, observed.record.seq));
    append(
        RecordKind::Resolution,
        payload.to_canonical_bytes().unwrap(),
        deps,
    );
}

#[test]
fn equal_loss_numeric_forgery_is_rejected_before_publication_and_during_replay() {
    let mut f = Fixture::with_predictions(
        "500000,observed",
        false,
        Some((
            interval_prediction(0, 2_000_000),
            interval_prediction(0, 2_000_000),
            ScoringRule::Interval { level_bps: 8000 },
        )),
    );
    let primary = f.primary.clone();
    // Interrupt after the tape proof commits but before any forecast observation does.
    f.store.set_fault(Some(StoreFault::FailOn {
        op: StoreOp::PutCas,
        after_hits: 7,
    }));
    assert!(f.resolve(&primary, 121).is_err());
    f.restart(1);
    let mut forecasts =
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    assert!(forecasts.outcome(&primary).is_none());
    let registered = forecasts.get(&primary).unwrap().clone();
    let mut tape = TapeRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink).unwrap();
    let taped = tape.resolutions_for_question(&registered.record.question)[0].clone();
    let forged = ForecastObservation::NumericMicrounits(1_500_000);
    assert_eq!(
        forged.score(&registered.record).unwrap(),
        ForecastObservation::NumericMicrounits(500_000)
            .score(&registered.record)
            .unwrap()
    );
    let before = f.forecast_writer.committed_head();
    let refusal = forecasts
        .resolve_observed_from_tape(
            &mut f.store,
            &mut f.forecast_writer,
            &mut f.tape_writer,
            &mut tape,
            &primary,
            &VintageRef::mint("2.04:2026-11").unwrap(),
            taped.resolution.entry,
            taped.resolution.outcome,
            Some(forged),
            ResolutionKind::First,
            instant(122),
            StalenessMonitor::new(Section10Lane::CpiSegd02.default_max_age()).unwrap(),
            record_time(122),
            &mut NoopTraceSink,
        )
        .unwrap_err();
    assert_eq!(refusal.code(), 228);
    assert_eq!(f.forecast_writer.committed_head(), before);

    // Even a well-formed, MAC-authenticated ledger append must rederive the actual
    // observation from the source bytes rather than accepting its unchanged loss.
    append_outcome(&mut f, &primary, forged, 122);
    assert_eq!(
        ForecastRegistry::open(&mut f.store, WorldKind::Sim, &mut NoopTraceSink)
            .unwrap_err()
            .code(),
        235
    );
}
