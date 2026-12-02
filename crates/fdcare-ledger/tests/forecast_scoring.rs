//! Registered-score regressions: the stored rule determines the actual loss.
use fdcare_ledger::forecast::{
    ErrorAllocation, ErrorAllocationMethod, FiltrationSpec, ForecastDistribution, GuaranteeScope,
    LambdaRange, LossSpan, LossTransform, NullContract, NullDirection, Ratio, ScoringRule,
    UpdateBlock,
};

#[test]
fn categorical_rules_have_distinct_exact_known_answers_and_no_substitution() {
    let distribution =
        ForecastDistribution::categorical_ppm(vec![250_000, 500_000, 250_000]).unwrap();
    let crps = ScoringRule::Crps {
        span: LossSpan::new(0, 1_000_000).unwrap(),
    };
    assert_eq!(
        distribution.score_categorical_outcome(1, &crps).unwrap(),
        125_000
    );
    assert_eq!(
        distribution.score_categorical_outcome(0, &crps).unwrap(),
        625_000
    );
    assert_eq!(
        distribution.score_categorical_outcome(2, &crps).unwrap(),
        625_000
    );
    assert_eq!(
        distribution
            .score_categorical_outcome(1, &ScoringRule::Brier)
            .unwrap(),
        375_000
    );
    assert_eq!(
        distribution
            .score_categorical_outcome(0, &ScoringRule::Brier)
            .unwrap(),
        875_000
    );
    let log = ScoringRule::Log {
        min_mass: Ratio::new(1, 100).unwrap(),
    };
    assert_eq!(
        distribution.score_categorical_outcome(1, &log).unwrap(),
        693_147
    );
    assert_eq!(
        distribution.score_categorical_outcome(0, &log).unwrap(),
        1_386_294
    );

    for rule in [
        ScoringRule::Wis {
            levels_bps: vec![8_000],
        },
        ScoringRule::Interval { level_bps: 8_000 },
    ] {
        assert_eq!(
            distribution
                .validate_against_scoring_rule(&rule)
                .unwrap_err()
                .code(),
            228
        );
        assert_eq!(
            distribution
                .score_categorical_outcome(1, &rule)
                .unwrap_err()
                .code(),
            228
        );
    }
    assert_eq!(
        distribution
            .score_categorical_outcome(3, &log)
            .unwrap_err()
            .code(),
        228
    );
}

#[test]
fn registration_checks_the_whole_score_domain_before_seeing_an_outcome() {
    let distribution =
        ForecastDistribution::categorical_ppm(vec![250_000, 500_000, 250_000]).unwrap();
    // The central outcome scores 0.125, but the admitted tails score 0.625.
    let too_narrow = ScoringRule::Crps {
        span: LossSpan::new(0, 500_000).unwrap(),
    };
    assert_eq!(
        distribution
            .validate_against_scoring_rule(&too_narrow)
            .unwrap_err()
            .code(),
        228
    );
    assert_eq!(
        distribution
            .score_categorical_outcome(1, &too_narrow)
            .unwrap_err()
            .code(),
        228
    );
    let excludes_median = ScoringRule::Crps {
        span: LossSpan::new(200_000, 700_000).unwrap(),
    };
    assert_eq!(
        distribution
            .validate_against_scoring_rule(&excludes_median)
            .unwrap_err()
            .code(),
        228
    );

    let floor = ScoringRule::Log {
        min_mass: Ratio::new(1, 100).unwrap(),
    };
    let invalid = ForecastDistribution::categorical_ppm(vec![1, 999_999]).unwrap();
    assert_eq!(
        invalid
            .score_categorical_outcome(1, &floor)
            .unwrap_err()
            .code(),
        228
    );
    let malformed = ForecastDistribution::Categorical {
        probs_ppm: vec![900_000, 900_000],
    };
    assert_eq!(
        malformed
            .score_categorical_outcome(0, &ScoringRule::Brier)
            .unwrap_err()
            .code(),
        248
    );
}

#[test]
fn brier_rounding_is_exact_across_the_binary_domain() {
    for probability in (0..=1_000_000_u32).step_by(997).chain([1_000_000]) {
        let distribution = ForecastDistribution::binary_ppm(probability).unwrap();
        for outcome in [0, 1] {
            let miss = i128::from(if outcome == 0 {
                1_000_000 - probability
            } else {
                probability
            });
            let expected = (2 * miss * miss + 500_000) / 1_000_000;
            assert_eq!(
                i128::from(
                    distribution
                        .score_categorical_outcome(outcome, &ScoringRule::Brier)
                        .unwrap()
                ),
                expected,
            );
        }
    }
}

#[test]
fn interval_and_wis_use_the_shared_numeric_known_answers() {
    let interval = ForecastDistribution::Interval {
        lo_ppm: 3_000_000,
        hi_ppm: 6_000_000,
        level_bps: 8_000,
    };
    let rule = ScoringRule::Interval { level_bps: 8_000 };
    assert_eq!(
        interval.score_numeric_outcome(4_000_000, &rule).unwrap(),
        3_000_000
    );
    assert_eq!(
        interval.score_numeric_outcome(8_000_000, &rule).unwrap(),
        23_000_000
    );
    assert_eq!(
        interval.score_numeric_outcome(1_000_000, &rule).unwrap(),
        23_000_000
    );
    assert_eq!(
        interval
            .score_categorical_outcome(0, &rule)
            .unwrap_err()
            .code(),
        228
    );

    let quantiles = ForecastDistribution::Quantiles {
        pairs: vec![(1_000, 3_000_000), (5_000, 4_000_000), (9_000, 6_000_000)],
    };
    let wis = ScoringRule::Wis {
        levels_bps: vec![8_000],
    };
    // Appendix D.16: [0.5 * |8 - 4| + 0.1 * IS_0.2(3, 6; 8)] / 1.5 = 43/15.
    assert_eq!(
        quantiles.score_numeric_outcome(8_000_000, &wis).unwrap(),
        2_866_667
    );
    assert_eq!(
        quantiles.score_numeric_outcome(8_000_000, &rule).unwrap(),
        23_000_000
    );
    let shifted = ForecastDistribution::Quantiles {
        pairs: vec![(1_000, -2_000_000), (5_000, -1_000_000), (9_000, 1_000_000)],
    };
    assert_eq!(
        shifted.score_numeric_outcome(3_000_000, &wis).unwrap(),
        2_866_667
    );
}

#[test]
fn numeric_scores_refuse_missing_levels_mismatches_and_overflow() {
    let wis = ScoringRule::Wis {
        levels_bps: vec![8_000],
    };
    for pairs in [
        vec![(1_000, 3), (9_000, 6)],
        vec![(1_000, 3), (5_000, 4)],
        vec![(1_001, 3), (5_000, 4), (9_000, 6)],
    ] {
        let distribution = ForecastDistribution::Quantiles { pairs };
        assert_eq!(
            distribution
                .validate_against_scoring_rule(&wis)
                .unwrap_err()
                .code(),
            228
        );
    }
    let interval = ForecastDistribution::Interval {
        lo_ppm: 3,
        hi_ppm: 6,
        level_bps: 8_000,
    };
    assert_eq!(
        interval
            .validate_against_scoring_rule(&ScoringRule::Interval { level_bps: 9_000 })
            .unwrap_err()
            .code(),
        228
    );
    assert_eq!(
        interval
            .validate_against_scoring_rule(&wis)
            .unwrap_err()
            .code(),
        228
    );
    assert_eq!(
        interval
            .validate_against_scoring_rule(&ScoringRule::Brier)
            .unwrap_err()
            .code(),
        228
    );
    let enormous = ForecastDistribution::Interval {
        lo_ppm: i64::MIN,
        hi_ppm: i64::MAX,
        level_bps: 8_000,
    };
    assert_eq!(
        enormous
            .score_numeric_outcome(0, &ScoringRule::Interval { level_bps: 8_000 })
            .unwrap_err()
            .code(),
        228
    );
    let unsupported = ForecastDistribution::Normal {
        mean_ppm: 0,
        std_dev_ppm: 1_000_000,
    };
    assert_eq!(
        unsupported
            .validate_against_scoring_rule(&ScoringRule::Brier)
            .unwrap_err()
            .code(),
        228
    );
}

fn contract(direction: NullDirection, min: i64, max: i64) -> NullContract {
    NullContract {
        filtration: FiltrationSpec::conditional("prior release blocks").unwrap(),
        direction,
        update_block: UpdateBlock::new("release", 1).unwrap(),
        loss_transform: LossTransform::bounded("registered transform").unwrap(),
        lambda: LambdaRange::new(min, max).unwrap(),
        scope: GuaranteeScope::SingleLane,
        allocation: ErrorAllocation::new(500, ErrorAllocationMethod::SingleTest).unwrap(),
    }
}

#[test]
fn conditional_bets_cannot_admit_negative_wealth_at_either_domain_endpoint() {
    let upper = NullDirection::AtMost { mu0_ppm: 200_000 };
    assert!(contract(upper, 0, 5_000_000).validate().is_ok());
    assert_eq!(
        contract(upper, 0, 5_000_001).validate().unwrap_err().code(),
        247
    );
    assert_eq!(
        contract(upper, 0, i64::MAX).validate().unwrap_err().code(),
        247
    );
    let lower = NullDirection::AtLeast { mu0_ppm: 200_000 };
    assert!(contract(lower, -1_250_000, 0).validate().is_ok());
    assert_eq!(
        contract(lower, -1_250_001, 0)
            .validate()
            .unwrap_err()
            .code(),
        247
    );
    assert_eq!(
        contract(lower, i64::MIN, 0).validate().unwrap_err().code(),
        247
    );
    let equal = NullDirection::Equality { mu0_ppm: 200_000 };
    assert!(contract(equal, -1_250_000, 5_000_000).validate().is_ok());
    assert_eq!(
        contract(equal, -1_250_001, 5_000_000)
            .validate()
            .unwrap_err()
            .code(),
        247
    );
    assert_eq!(
        contract(equal, -1_250_000, 5_000_001)
            .validate()
            .unwrap_err()
            .code(),
        247
    );
}
