use super::*;
use crate::forecast::{Eligibility, WitnessReceiptId, evaluate_eligibility};
use crate::ledger::{CellId, InMemoryFaultStore, NoopTraceSink};
use crate::source_resolver::{SourceSnapshot, resolve_source_snapshot};
use crate::tape::{StalenessMonitor, TapeRegistry};
use fdcare_core::rights::SourceRights;
use fdcare_core::rights::issuer_mirror::{Capture, Parts, Series};
use fdcare_core::rights::source_manifest::ManifestVersion;
use fdcare_core::rights::vintage::{AccessState, FreshnessState, SourceManifest, source_policy};

const SCI: u32 = 89_089;
const CARRIAGE: u32 = 1_016_281;
const BOTH: [Reference; 2] = Reference::ALL;

fn day(year: i16, month: u8, day: u8) -> CivilDate {
    CivilDate::new(year, month, day).unwrap()
}

fn at(date: CivilDate) -> DcInstant {
    midnight(date).unwrap()
}

fn digest(label: &str) -> Digest32 {
    Digest32::blake3(label.as_bytes())
}

/// Synthetic releases, put together one figure at a time.
struct Book(Parts);

impl Book {
    fn new() -> Self {
        Self(Parts {
            recipe: digest("recipe"),
            rights: SourceRights::public_core(digest("replaced"), digest("terms")),
            filings: Vec::new(),
            series: Vec::new(),
            cells: Vec::new(),
            identities: Vec::new(),
        })
    }

    fn filing(&mut self, issuer_cik: u32, accession: &str, filed: CivilDate) -> &mut Self {
        self.0.filings.push(Filing {
            accession: accession.to_owned(),
            issuer_cik,
            form: "8-K".to_owned(),
            filed,
            as_of: filed,
            stale: false,
            capture: Capture::Captured,
            bundle: digest(&format!("bundle:{accession}")),
            manifest: digest(&format!("manifest:{accession}")),
            document: digest(&format!("document:{accession}")),
            document_sha256: Sha256::digest(accession.as_bytes()),
        });
        self
    }

    /// A figure of the last filing, for any period.
    fn period(
        &mut self,
        (measure, unit, base): (&str, Unit, Option<i16>),
        (start, end): (CivilDate, CivilDate),
        value: &str,
    ) -> &mut Self {
        let filing = self.0.filings.last().unwrap();
        let (accession, issuer_cik) = (filing.accession.clone(), filing.issuer_cik);
        let series = format!("s{issuer_cik}-{measure}-{}", base.unwrap_or(0));
        if !self.0.series.iter().any(|known| known.id == series) {
            self.0.series.push(Series {
                id: series.clone(),
                issuer_cik,
                measure: measure.to_owned(),
                support: "consolidated".to_owned(),
                unit,
                comparable_base_year: base,
            });
        }
        let start_byte = 100 * (self.0.cells.len() as u64 + 1);
        let cell = format!("c{start_byte}");
        self.0.cells.push(Cell {
            accession,
            cell_digest: digest(&format!("cell:{cell}")),
            context_digest: digest(&format!("context:{cell}")),
            extraction_digest: digest(&format!("extraction:{cell}")),
            cell,
            series,
            period_start: Some(start),
            period_end: end,
            comparable_base_year: base,
            value: Published::parse(value).unwrap(),
            start: start_byte,
            end: start_byte + 40,
        });
        self
    }

    fn quarter(
        &mut self,
        series: (&str, Unit, Option<i16>),
        quarter: &str,
        value: &str,
    ) -> &mut Self {
        let quarter = Quarter::parse(quarter).unwrap();
        let days = (quarter.first_day().unwrap(), quarter.last_day().unwrap());
        self.period(series, days, value)
    }

    fn mirror(self) -> IssuerMirror {
        IssuerMirror::build(self.0, digest("producer")).unwrap()
    }
}

const REVENUE: (&str, Unit, Option<i16>) = ("revenue", Unit::UsdThousands, None);
const SERVICES: &str = "comparable-services";
const CREMATION: &str = "comparable-cremation-rate";

/// Four releases of one issuer and two of the other. Each prints its quarter and the one a year before,
/// and comparable figures move to the new base with the first release of the year.
fn history() -> Book {
    let mut book = Book::new();
    for (accession, filed, base, quarters, revenue, services, rates) in [
        (
            "0000089089-26-000001",
            day(2026, 2, 11),
            2025,
            ["2025-Q4", "2024-Q4"],
            ["1060", "1000"],
            ["91", "90"],
            ["63.8", "62.9"],
        ),
        (
            "0000089089-26-000002",
            day(2026, 4, 29),
            2026,
            ["2026-Q1", "2025-Q1"],
            ["1070", "1010"],
            ["84", "86"],
            ["64.0", "63.0"],
        ),
        (
            "0000089089-26-000003",
            day(2026, 7, 29),
            2026,
            ["2026-Q2", "2025-Q2"],
            ["1100", "1030"],
            ["88", "89"],
            ["64.4", "63.5"],
        ),
        (
            "0000089089-26-000004",
            day(2026, 10, 28),
            2026,
            ["2026-Q3", "2025-Q3"],
            ["1080", "1020"],
            ["87", "87"],
            ["64.9", "63.9"],
        ),
    ] {
        book.filing(SCI, accession, filed);
        for (index, quarter) in quarters.into_iter().enumerate() {
            book.quarter(REVENUE, quarter, revenue[index])
                .quarter(
                    (SERVICES, Unit::Count, Some(base)),
                    quarter,
                    services[index],
                )
                .quarter(
                    (CREMATION, Unit::Percent, Some(base)),
                    quarter,
                    rates[index],
                );
        }
    }
    // Nine months are not a quarter, and must not be read as one.
    book.period(REVENUE, (day(2026, 1, 1), day(2026, 9, 30)), "3250");
    book.filing(CARRIAGE, "0001016281-26-000002", day(2026, 7, 30))
        .quarter(REVENUE, "2026-Q2", "105")
        .quarter(REVENUE, "2025-Q2", "102")
        .filing(CARRIAGE, "0001016281-26-000003", day(2026, 10, 29))
        .quarter(REVENUE, "2026-Q3", "103")
        .quarter(REVENUE, "2025-Q3", "101");
    book
}

fn quantiles(values: [i64; 7]) -> ForecastDistribution {
    ForecastDistribution::Quantiles {
        pairs: LEVELS.into_iter().zip(values).collect(),
    }
}

fn values(distribution: &ForecastDistribution) -> Vec<i64> {
    let ForecastDistribution::Quantiles { pairs } = distribution else {
        panic!("{distribution:?}")
    };
    assert!(pairs.iter().map(|(level, _)| *level).eq(LEVELS));
    pairs.iter().map(|(_, value)| *value).collect()
}

fn revenue() -> Asked {
    Asked {
        measure: "revenue".to_owned(),
        support: "consolidated".to_owned(),
        unit: Unit::UsdThousands,
        comparable_base_year: None,
        references: BOTH.to_vec(),
        prediction: quantiles(
            [1_000, 1_030, 1_060, 1_090, 1_120, 1_150, 1_180].map(|value| value * 1_000_000),
        ),
    }
}

fn comparable(measure: &str, unit: Unit, middle: i64) -> Asked {
    Asked {
        measure: measure.to_owned(),
        support: "consolidated".to_owned(),
        unit,
        comparable_base_year: Some(2026),
        references: vec![Reference::Persistence],
        prediction: quantiles([-9, -5, -2, 0, 2, 5, 9].map(|off| middle + off * 100_000)),
    }
}

fn plan(asked: Vec<Asked>) -> Plan {
    Plan {
        issuer_cik: SCI,
        quarter: Quarter::parse("2026-Q4").unwrap(),
        comparable_base_year: 2026,
        release_not_before: at(day(2027, 1, 1)),
        author: Principal::new(PrincipalKind::Agent, "kpi-forecaster").unwrap(),
        code_digest: digest("model"),
        registered_at: at(day(2026, 11, 10)),
        world: WorldKind::Sim,
        terms_sha256: Sha256::digest(b"terms"),
        asked,
    }
}

fn whole() -> Vec<Asked> {
    vec![
        revenue(),
        comparable(SERVICES, Unit::Count, 88_000_000),
        comparable(CREMATION, Unit::Percent, 65_300_000),
    ]
}

fn build(edit: impl FnOnce(&mut Plan)) -> Result<KpiVector, KpiRefusal> {
    let mut plan = plan(whole());
    edit(&mut plan);
    KpiVector::build(&history().mirror(), &plan)
}

fn refused(edit: impl FnOnce(&mut Plan)) -> u16 {
    build(edit).unwrap_err().code()
}

struct Ledger {
    world: WorldKind,
    store: InMemoryFaultStore,
    writer: LedgerWriter,
    registry: ForecastRegistry,
}

impl Ledger {
    fn new(world: WorldKind) -> Self {
        let mut store = InMemoryFaultStore::default();
        let writer =
            LedgerWriter::open(&mut store, world, CellId::Forecast, 1, &mut NoopTraceSink).unwrap();
        Self {
            world,
            store,
            writer,
            registry: ForecastRegistry::new(world),
        }
    }

    fn register(
        &mut self,
        vector: &KpiVector,
        witness: Option<&WitnessTimeBound>,
        recorded: CivilDate,
    ) -> Result<Vec<CommittedForecast>, KpiRefusal> {
        vector.register(
            &mut self.store,
            &mut self.registry,
            &mut self.writer,
            witness,
            &RecordTime::new(at(recorded).as_micros(), "test", 1_000).unwrap(),
            &mut NoopTraceSink,
        )
    }

    fn len(&mut self) -> usize {
        let world = self.world;
        ForecastRegistry::open(&mut self.store, world, &mut NoopTraceSink)
            .unwrap()
            .ledger_records()
            .len()
    }
}

fn witness(earliest: CivilDate, latest: CivilDate) -> WitnessTimeBound {
    WitnessTimeBound {
        receipt_id: WitnessReceiptId::parse("receipt-1").unwrap(),
        accepted_lo: at(earliest),
        accepted_hi: at(latest),
        detached_token_digest: digest("token"),
        verified: true,
    }
}

fn ids(committed: &[CommittedForecast]) -> Vec<String> {
    committed
        .iter()
        .map(|one| one.forecast_id.as_str().to_owned())
        .collect()
}

#[test]
fn a_quarter_is_three_whole_calendar_months() {
    let fourth = Quarter::parse("2026-Q4").unwrap();
    assert_eq!(fourth.first_day(), Some(day(2026, 10, 1)));
    assert_eq!(fourth.last_day(), Some(day(2026, 12, 31)));
    assert_eq!(
        Quarter::of(day(2024, 1, 1), day(2024, 3, 31)),
        Quarter::parse("2024-Q1")
    );
    for (start, end) in [
        (day(2026, 1, 1), day(2026, 9, 30)),
        (day(2026, 1, 1), day(2026, 12, 31)),
        (day(2026, 10, 1), day(2026, 12, 30)),
        (day(2026, 2, 1), day(2026, 4, 30)),
    ] {
        assert_eq!(Quarter::of(start, end), None, "{start} to {end}");
    }
    for text in [
        "2026-Q5", "2026-Q0", "2026Q4", "2026-q4", "2026-Q04", "+2026-Q4", "",
    ] {
        assert_eq!(Quarter::parse(text), None, "{text}");
    }
}

/// The expected quantiles were worked out apart from this code, from the definitions in the module text.
#[test]
fn the_vector_holds_every_forecast_with_its_references() {
    let vector = build(|_| ()).unwrap();
    let question = |rest: &str| format!("quarterly:issuer:89089:{rest}");
    let revenue = question("revenue:consolidated:USD_thousands");
    let services = question("comparable-services:consolidated:count:2026");
    let cremation = question("comparable-cremation-rate:consolidated:percent:2026");
    let expected: [(&str, &str, [i64; 7]); 7] = [
        (
            &revenue,
            "seasonal-naive",
            [
                937_208_606,
                979_710_997,
                1_017_743_322,
                1_060_000_000,
                1_102_256_678,
                1_140_289_003,
                1_182_791_394,
            ],
        ),
        (
            &revenue,
            "persistence",
            [
                1_035_552_193,
                1_050_937_132,
                1_064_704_004,
                1_080_000_000,
                1_095_295_996,
                1_109_062_868,
                1_124_447_807,
            ],
        ),
        (
            &services,
            "persistence",
            [
                81_632_417, 83_490_325, 85_152_833, 87_000_000, 88_847_167, 90_509_675, 92_367_583,
            ],
        ),
        (
            &cremation,
            "persistence",
            [
                64_012_587, 64_319_752, 64_594_611, 64_900_000, 65_205_389, 65_480_248, 65_787_413,
            ],
        ),
        (
            &revenue,
            "kpi-forecaster",
            [1_000, 1_030, 1_060, 1_090, 1_120, 1_150, 1_180].map(|value| value * 1_000_000),
        ),
        (
            &services,
            "kpi-forecaster",
            [
                87_100_000, 87_500_000, 87_800_000, 88_000_000, 88_200_000, 88_500_000, 88_900_000,
            ],
        ),
        (
            &cremation,
            "kpi-forecaster",
            [
                64_400_000, 64_800_000, 65_100_000, 65_300_000, 65_500_000, 65_800_000, 66_200_000,
            ],
        ),
    ];
    assert_eq!(vector.records().len(), expected.len());
    let mirror = history().mirror().digest().to_hex();
    for (record, (question, author, wanted)) in vector.records().iter().zip(expected) {
        assert_eq!(record.question.as_str(), question);
        assert_eq!(record.author.id, author);
        assert_eq!(values(&record.distribution), wanted, "{question} {author}");
        assert_eq!(record.slot.as_str(), "2026-Q4");
        assert_eq!(record.lane.as_str(), "issuer-kpi-sci-carriage");
        assert_eq!(record.segment.region, "issuer:89089");
        assert_eq!(record.segment.horizon_days, 92);
        assert_eq!(
            record.outcome_rule,
            OutcomeVintageRule::FirstPublishedFiling {
                comparable_base_year: 2026
            }
        );
        assert_eq!(record.cutoff_rule.lower_bound(), at(day(2027, 1, 1)));
        let FiltrationSpec::ConditionalPredictable {
            conditioning_set: seen,
        } = &record.null_contract.filtration
        else {
            panic!("{:?}", record.null_contract.filtration)
        };
        assert!(
            seen.contains(&mirror) && seen.contains("2026-10-28"),
            "{seen}"
        );
        let bytes = record.to_canonical_bytes().unwrap();
        assert_eq!(&ForecastRecord::decode_canonical(&bytes).unwrap(), record);
    }
    let required: Vec<_> = vector
        .records()
        .iter()
        .map(|record| record.required_baselines.join("+"))
        .collect();
    assert_eq!(
        required,
        [
            "",
            "",
            "",
            "",
            "seasonal-naive+persistence",
            "persistence",
            "persistence"
        ]
    );
    for (binding, record) in vector.resolvers().zip(&vector.records()[4..]) {
        assert_eq!(binding.source_id, "7.02");
        assert_eq!(binding.digest().unwrap(), record.config_digest);
    }
}

#[test]
fn persistence_widens_with_the_quarters_ahead() {
    let vector = build(|plan| {
        plan.quarter = Quarter::parse("2027-Q1").unwrap();
        plan.release_not_before = at(day(2027, 4, 1));
        plan.asked = vec![revenue()];
    })
    .unwrap();
    // The seasonal reference moves on to the first quarter of 2026 and keeps its spread.
    assert_eq!(values(&vector.records()[0].distribution)[3], 1_070_000_000);
    assert_eq!(
        values(&vector.records()[1].distribution),
        [
            1_017_141_309,
            1_038_898_897,
            1_058_368_195,
            1_080_000_000,
            1_101_631_805,
            1_121_101_103,
            1_142_858_691
        ]
    );
}

#[test]
fn a_flat_history_still_gives_a_distribution_and_a_count_stays_above_zero() {
    let flat = Published::parse("64.4").unwrap();
    assert_eq!(spread(&[0, 0], 1, last_digit(flat)).unwrap(), 100_000);
    // Rounded up: the root of 2 / 3 is above 0, and that of 9 / 1 is 3.
    assert_eq!(spread(&[1, 1, 0], 1, 0).unwrap(), 1);
    assert_eq!(spread(&[3], 1, 0).unwrap(), 3);
    assert_eq!(spread(&[i128::MAX], 1, 0).unwrap_err().code(), 248);
    let low = values(&around(1_000_000, 2_000_000, Unit::Count).unwrap());
    assert_eq!(low[..3], [0, 0, 0]);
    assert_eq!(low[3], 1_000_000);
    let signed = values(&around(1_000_000, 2_000_000, Unit::UsdThousands).unwrap());
    assert_eq!(signed[0], -2_919_928);
    // Finer than a millionth is refused, and never rounded.
    let fine = |text: &str| millionths(Published::parse(text).unwrap());
    assert_eq!(fine("0.1234560").unwrap(), 123_456);
    assert_eq!(fine("0.1234567").unwrap_err().code(), 248);
}

#[test]
fn a_forecast_is_a_distribution_and_never_a_point() {
    let with =
        |prediction: ForecastDistribution| refused(|plan| plan.asked[0].prediction = prediction);
    assert_eq!(with(quantiles([1_090_000_000; 7])), 228);
    assert_eq!(
        with(ForecastDistribution::Quantiles {
            pairs: vec![(5_000, 1_090_000_000)]
        }),
        228
    );
    assert_eq!(
        with(ForecastDistribution::Normal {
            mean_ppm: 1_090_000_000,
            std_dev_ppm: 1_000_000
        }),
        228
    );
    assert_eq!(
        with(ForecastDistribution::categorical_ppm(vec![500_000, 500_000]).unwrap()),
        228
    );
    // Quantiles that go down are not quantiles.
    assert!(build(|plan| plan.asked[0].prediction = quantiles([7, 6, 5, 4, 3, 2, 1])).is_err());
}

#[test]
fn a_figure_needs_a_reference_its_history_can_give() {
    assert_eq!(refused(|plan| plan.asked[0].references.clear()), 222);
    assert_eq!(
        refused(|plan| plan.asked[0].references = vec![Reference::Persistence; 2]),
        222
    );
    // The last quarter of 2025 was never stated on the 2026 base.
    let seasonal = |plan: &mut Plan| plan.asked[1].references = BOTH.to_vec();
    let refusal = build(seasonal).unwrap_err();
    assert_eq!(refusal.code(), 222);
    assert!(refusal.to_string().contains("on this base"), "{refusal}");
    // One release shows no change over a quarter.
    let mut book = Book::new();
    book.filing(SCI, "0000089089-26-000004", day(2026, 10, 28))
        .quarter(REVENUE, "2026-Q3", "1080")
        .quarter(REVENUE, "2025-Q3", "1020");
    let refusal = KpiVector::build(&book.mirror(), &plan(vec![revenue()])).unwrap_err();
    assert_eq!(refusal.code(), 222);
    assert_eq!(refused(|plan| plan.asked[0].measure = "profit".into()), 250);
    assert_eq!(refused(|plan| plan.asked[0].unit = Unit::UsdMillions), 250);
}

#[test]
fn a_comparable_figure_keeps_to_one_base() {
    // Asked on last year's base, on none, and on one the release is not registered for.
    assert_eq!(
        refused(|plan| plan.asked[1].comparable_base_year = Some(2025)),
        261
    );
    assert_eq!(
        refused(|plan| plan.asked[1].comparable_base_year = None),
        261
    );
    assert_eq!(refused(|plan| plan.comparable_base_year = 2027), 261);
}

#[test]
fn nothing_is_built_for_a_quarter_that_may_be_out() {
    assert_eq!(
        refused(|plan| plan.registered_at = plan.release_not_before),
        221
    );
    assert_eq!(
        refused(|plan| plan.release_not_before = at(day(2026, 12, 31))),
        248
    );
    // A filing from after the registration.
    assert_eq!(
        refused(|plan| plan.registered_at = at(day(2026, 10, 27))),
        221
    );
    // The full year gives the fourth quarter away, and so does another base or another measure.
    for (series, days) in [
        (REVENUE, (day(2026, 1, 1), day(2026, 12, 31))),
        (
            (SERVICES, Unit::Count, Some(2027)),
            (day(2026, 10, 1), day(2026, 12, 31)),
        ),
        (
            ("cash", Unit::UsdThousands, None),
            (day(2026, 12, 31), day(2026, 12, 31)),
        ),
    ] {
        let mut book = history();
        book.filing(SCI, "0000089089-27-000001", day(2027, 2, 10))
            .period(series, days, "4000");
        let mut plan = plan(vec![revenue()]);
        plan.registered_at = at(day(2027, 2, 11));
        plan.release_not_before = at(day(2027, 2, 12));
        let refusal = KpiVector::build(&book.mirror(), &plan).unwrap_err();
        assert_eq!(refusal.code(), 221, "{series:?}: {refusal}");
        assert!(refusal.to_string().contains("already covers"), "{refusal}");
    }
    assert_eq!(refused(|plan| plan.asked.clear()), 248);
    assert_eq!(refused(|plan| plan.asked.push(revenue())), 248);
    assert_eq!(refused(|plan| plan.issuer_cik = 320_193), 248);
    let reference = Principal::new(PrincipalKind::Baseline, "persistence").unwrap();
    assert_eq!(refused(|plan| plan.author = reference), 248);
}

#[test]
fn a_repeated_registration_returns_the_same_forecasts() {
    let mut ledger = Ledger::new(WorldKind::Sim);
    let vector = build(|_| ()).unwrap();
    // An interrupted batch: its first record is in, the others are not.
    ledger
        .registry
        .register_prospective(
            &mut ledger.store,
            &mut ledger.writer,
            vector.records()[0].clone(),
            None,
            RecordTime::new(at(day(2026, 11, 10)).as_micros(), "test", 1_000).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
    let first = ledger.register(&vector, None, day(2026, 11, 11)).unwrap();
    assert_eq!(first.len(), 7);
    assert_eq!(ledger.len(), 7);
    let again = ledger.register(&vector, None, day(2026, 11, 12)).unwrap();
    assert_eq!(ids(&again), ids(&first));
    // Built again a week later, and asked for once more when the release is out.
    let later = build(|plan| plan.registered_at = at(day(2026, 11, 17))).unwrap();
    assert_ne!(later, vector);
    let again = ledger.register(&later, None, day(2027, 3, 1)).unwrap();
    assert_eq!(ids(&again), ids(&first));
    assert_eq!(ledger.len(), 7);

    // Another guess for one figure changes nothing at all.
    let edited =
        build(|plan| plan.asked[2] = comparable(CREMATION, Unit::Percent, 65_400_000)).unwrap();
    let refusal = ledger
        .register(&edited, None, day(2026, 11, 18))
        .unwrap_err();
    assert_eq!(refusal.code(), 230);
    assert_eq!(ledger.len(), 7);
}

#[test]
fn a_late_batch_leaves_nothing_behind() {
    let vector = build(|_| ()).unwrap();
    let before = witness(day(2026, 11, 10), day(2026, 11, 11));
    let across = witness(day(2026, 12, 31), day(2027, 1, 1));
    let after = witness(day(2027, 1, 1), day(2027, 1, 2));
    for (recorded, bound, code) in [
        (day(2027, 1, 2), None, 221),
        (day(2027, 1, 2), Some(&before), 221),
        (day(2026, 11, 11), Some(&after), 221),
        (day(2026, 11, 11), Some(&across), 225),
        // The clock may be a millisecond off, and that is enough.
        (day(2027, 1, 1), Some(&before), 225),
    ] {
        let mut ledger = Ledger::new(WorldKind::Sim);
        let refusal = ledger.register(&vector, bound, recorded).unwrap_err();
        assert_eq!(refusal.code(), code, "{recorded} {bound:?}: {refusal}");
        assert_eq!(ledger.len(), 0, "{recorded} {bound:?}");
    }
}

#[test]
fn made_up_filings_stay_out_of_shadow() {
    let mut book = history();
    book.0.filings[0].capture = Capture::Fixture;
    let made_up = book.mirror();
    let mut asked = plan(whole());
    for (world, refusal) in [
        (WorldKind::Sim, None),
        (WorldKind::Replay, None),
        (WorldKind::Shadow, Some(308)),
        (WorldKind::Real, Some(308)),
    ] {
        asked.world = world;
        let built = KpiVector::build(&made_up, &asked);
        assert_eq!(built.err().map(|e| e.code()), refusal, "{world:?}");
    }
    // Neither is an outcome read from one.
    let vector = build(|plan| plan.world = WorldKind::Shadow).unwrap();
    assert_eq!(vector.observations(&made_up).unwrap_err().code(), 308);
    assert_eq!(
        vector.observations(&history().mirror()).unwrap_err().code(),
        250
    );
}

#[test]
fn outside_sim_only_a_witnessed_batch_is_eligible() {
    let vector = build(|plan| plan.world = WorldKind::Shadow).unwrap();
    let bound = witness(day(2026, 11, 10), day(2026, 11, 11));
    let eligible = |one: &CommittedForecast| {
        evaluate_eligibility(
            one.record.world,
            &one.record.purpose,
            one.record.cutoff_rule,
            one.record.registered_at,
            one.recorded_upper,
            one.witness.as_ref(),
        ) == Eligibility::Eligible
    };
    let mut ledger = Ledger::new(WorldKind::Shadow);
    let kept = ledger
        .register(&vector, Some(&bound), day(2026, 11, 12))
        .unwrap();
    assert!(kept.iter().all(eligible));

    let mut ledger = Ledger::new(WorldKind::Shadow);
    let kept = ledger.register(&vector, None, day(2026, 11, 12)).unwrap();
    assert_eq!(kept.len(), 7);
    assert!(!kept.iter().any(eligible));
    // A witness that comes later does not get attached to what is already there.
    let refusal = ledger
        .register(&vector, Some(&bound), day(2026, 11, 13))
        .unwrap_err();
    assert_eq!(refusal.code(), 225);
    // And a vector for one world stays out of the ledger of another.
    let mut sim = Ledger::new(WorldKind::Sim);
    assert!(
        sim.register(&vector, Some(&bound), day(2026, 11, 12))
            .is_err()
    );
    assert_eq!(sim.len(), 0);
}

#[test]
fn a_witness_commits_to_every_part_of_the_batch() {
    let anchor = AnchorRef::from_digest(digest("anchor"));
    let commit = |vector: &KpiVector| vector.commitment("batch-1", anchor).unwrap();
    let base = commit(&build(|_| ()).unwrap());
    let changed = |edit: fn(&mut Plan)| commit(&build(edit).unwrap());

    let guess = changed(|plan| plan.asked[2] = comparable(CREMATION, Unit::Percent, 65_400_000));
    assert_ne!(guess.distribution_digest, base.distribution_digest);
    assert_eq!(guess.baseline_digest, base.baseline_digest);
    assert_eq!(guess.resolver_digest, base.resolver_digest);

    let references = changed(|plan| plan.asked[0].references = vec![Reference::Persistence]);
    assert_ne!(references.baseline_digest, base.baseline_digest);

    let terms = changed(|plan| plan.terms_sha256 = Sha256::digest(b"other terms"));
    assert_ne!(terms.resolver_digest, base.resolver_digest);

    let quarter = changed(|plan| {
        plan.quarter = Quarter::parse("2027-Q1").unwrap();
        plan.release_not_before = at(day(2027, 4, 1));
    });
    assert_ne!(quarter.slot_digest, base.slot_digest);
    for other in [guess, references, terms, quarter] {
        assert_ne!(other.body_digest().unwrap(), base.body_digest().unwrap());
    }
}

/// The fourth quarter as the release prints it, and as a later filing corrects it.
fn release(base: i16) -> Book {
    let mut book = history();
    let fourth = "2026-Q4";
    book.filing(SCI, "0000089089-27-000001", day(2027, 2, 10))
        .quarter(REVENUE, fourth, "1100")
        .quarter((SERVICES, Unit::Count, Some(base)), fourth, "90")
        .quarter((CREMATION, Unit::Percent, Some(base)), fourth, "65.1")
        .filing(SCI, "0000089089-27-000002", day(2027, 2, 24))
        .quarter(REVENUE, fourth, "1111");
    book
}

#[test]
fn the_first_filing_of_the_quarter_settles_the_vector() {
    let vector = build(|_| ()).unwrap();
    let mut ledger = Ledger::new(WorldKind::Sim);
    let committed = ledger.register(&vector, None, day(2026, 11, 11)).unwrap();
    let content = vector.observations(&release(2026).mirror()).unwrap();
    assert_eq!(
        content,
        "question,slot,measurand,region,horizon_days,value_microunits,status\n\
         quarterly:issuer:89089:revenue:consolidated:USD_thousands,2026-Q4,issuer:89089:revenue:consolidated:USD_thousands,issuer:89089,92,1100000000,observed\n\
         quarterly:issuer:89089:comparable-services:consolidated:count:2026,2026-Q4,issuer:89089:comparable-services:consolidated:count:2026,issuer:89089,92,90000000,observed\n\
         quarterly:issuer:89089:comparable-cremation-rate:consolidated:percent:2026,2026-Q4,issuer:89089:comparable-cremation-rate:consolidated:percent:2026,issuer:89089,92,65100000,observed\n"
    );

    let terms = b"terms";
    let fetched = at(day(2027, 2, 10));
    let policy = source_policy("7.02", "issuer-kpi-sci-carriage").unwrap();
    let (content_digest, terms_digest) = (
        Digest32::blake3(content.as_bytes()),
        Digest32::blake3(terms),
    );
    let manifest = SourceManifest {
        wire_version: ManifestVersion::V2,
        content_len: Some(content.len() as u64),
        source_id: "7.02".to_owned(),
        resolver_lane: "issuer-kpi-sci-carriage".to_owned(),
        adapter: ADAPTER_ID.to_owned(),
        endpoint_url: "https://www.sec.gov/Archives/edgar/data/89089/000008908927000001/q4.htm"
            .to_owned(),
        fetched,
        release_available_lo: fetched,
        pull_date_utc: day(2027, 2, 10),
        data_vintage: "2026-Q4".to_owned(),
        pop_vintage: None,
        content_digest,
        terms_digest,
        content_sha256: Sha256::digest(content.as_bytes()),
        terms_sha256: Sha256::digest(terms),
        rights: policy.rights(content_digest, terms_digest),
        lane: policy.licence_lane,
        edition: None,
        access: AccessState::OperatorControlled,
        acquisition: None,
        pii_stripped_attestation: None,
        freshness: FreshnessState::Current,
        max_age_seconds: policy.max_age_seconds,
    }
    .to_canonical_bytes()
    .unwrap();
    let mut tape = LedgerWriter::open(
        &mut ledger.store,
        WorldKind::Sim,
        CellId::Tape,
        1,
        &mut NoopTraceSink,
    )
    .unwrap();
    let mut losses = Vec::new();
    for one in &committed {
        let binding = vector
            .resolvers()
            .find(|binding| binding.question == one.record.question.as_str())
            .unwrap();
        let outcome = resolve_source_snapshot(
            &mut ledger.store,
            &mut ledger.writer,
            &mut tape,
            &one.forecast_id,
            binding,
            SourceSnapshot {
                manifest: &manifest,
                content: content.as_bytes(),
                terms,
            },
            fetched,
            RecordTime::new(fetched.as_micros(), "test", 0).unwrap(),
            &mut NoopTraceSink,
        )
        .unwrap();
        losses.push(outcome.proper_loss_ppm.unwrap());
    }
    // Interval scores of the three revenue forecasts, worked out apart from this code.
    assert_eq!(
        [losses[4], losses[0], losses[1]],
        [10_428_571, 18_093_060, 8_681_990]
    );
}

#[test]
fn only_a_release_of_that_quarter_on_that_base_settles_it() {
    let vector = build(|_| ()).unwrap();
    let code = |book: Book| vector.observations(&book.mirror()).unwrap_err().code();
    // Not out yet. The other issuer's release does not count.
    assert_eq!(code(history()), 250);
    let mut other = history();
    other
        .filing(CARRIAGE, "0001016281-27-000001", day(2027, 2, 25))
        .quarter(REVENUE, "2026-Q4", "104");
    assert_eq!(code(other), 250);
    // Out, and restated on the next year's base.
    assert_eq!(code(release(2027)), 261);
    // The first filing leaves a figure out. The later one that has it is not the first publication.
    let mut late = history();
    late.filing(SCI, "0000089089-27-000001", day(2027, 2, 10))
        .quarter(REVENUE, "2026-Q4", "1100")
        .filing(SCI, "0000089089-27-000002", day(2027, 2, 24))
        .quarter((SERVICES, Unit::Count, Some(2026)), "2026-Q4", "90")
        .quarter((CREMATION, Unit::Percent, Some(2026)), "2026-Q4", "65.1");
    assert_eq!(code(late), 250);
}

#[test]
fn losses_of_two_issuers_or_two_measures_are_never_averaged() {
    let mut ledger = Ledger::new(WorldKind::Sim);
    let sci = ledger
        .register(&build(|_| ()).unwrap(), None, day(2026, 11, 11))
        .unwrap();
    let carriage = build(|plan| {
        plan.issuer_cik = CARRIAGE;
        plan.asked = vec![Asked {
            references: vec![Reference::Persistence],
            prediction: quantiles([98, 100, 102, 104, 106, 108, 110].map(|v| v * 1_000_000)),
            ..revenue()
        }];
    })
    .unwrap();
    assert_eq!(carriage.resolvers().next().unwrap().source_id, "7.03");
    let carriage = ledger.register(&carriage, None, day(2026, 11, 11)).unwrap();
    let tape = TapeRegistry::new(WorldKind::Sim);
    let monitor =
        StalenessMonitor::new(Section10Lane::IssuerKpiSciCarriage.default_max_age()).unwrap();
    let code = |pooled: [&CommittedForecast; 2]| {
        ledger
            .registry
            .score_lane_author(
                &tape,
                &pooled.map(|one| one.forecast_id.clone()),
                at(day(2027, 2, 11)),
                monitor,
                &mut NoopTraceSink,
            )
            .unwrap_err()
            .code()
    };
    // The author's revenue forecasts of two issuers, and one issuer's revenue with its services.
    assert_eq!(code([&sci[4], &carriage[1]]), 226);
    assert_eq!(code([&sci[4], &sci[5]]), 226);
    // One figure of one issuer gets past that check, and is refused because nothing is on the tape.
    assert_eq!(code([&sci[4], &sci[4]]), 234);
}
