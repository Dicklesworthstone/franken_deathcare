use std::cmp::Ordering;

use fdcare_core::count::CountCell;
use fdcare_core::units::ExactRational;
use fdcare_world::demand::chain_ladder::{
    AdditionsProjection, ChainLadder, FactorEstimate, MAX_CHAIN_LADDER_CELL_ID_BYTES,
    MAX_CHAIN_LADDER_LAGS, MAX_CHAIN_LADDER_ROWS, ProjectionUnavailable, TriangleRow,
    fit_additions_baseline,
};

fn rational(num: i128, den: i128) -> ExactRational {
    ExactRational::new(num, den).expect("valid test rational")
}

fn observed(counts: &[u64]) -> Vec<Option<CountCell>> {
    counts
        .iter()
        .map(|&n| Some(CountCell::Observed(n)))
        .collect()
}

fn row(cell: &str, counts: Vec<Option<CountCell>>) -> TriangleRow {
    TriangleRow {
        cell: cell.to_owned(),
        counts,
    }
}

fn projection(result: &ChainLadder, cell: &str) -> AdditionsProjection {
    result
        .rows
        .iter()
        .find(|r| r.cell == cell)
        .expect("row exists")
        .projection
}

fn toy() -> Vec<TriangleRow> {
    vec![
        row("week-1", observed(&[60, 90, 100])),
        row("week-2", observed(&[70, 100])),
        row("week-3", observed(&[65])),
    ]
}

#[test]
fn d13_toy_factors_and_ultimates_are_exact_rationals() {
    let result = fit_additions_baseline(&toy()).expect("toy triangle fits");
    assert_eq!(result.lag_count, 3);
    assert_eq!(result.factors.len(), 2);
    assert_eq!(
        result.factors[0].estimate,
        FactorEstimate::Estimated(rational(19, 13))
    );
    assert_eq!(result.factors[0].observed_pairs, 2);
    assert_eq!(result.factors[0].starting_count, 130);
    assert_eq!(result.factors[0].additions, 60);
    assert_eq!(result.factors[0].removals, 0);
    assert_eq!(
        result.factors[1].estimate,
        FactorEstimate::Estimated(rational(10, 9))
    );
    assert_eq!(result.factors[1].observed_pairs, 1);
    assert_eq!(
        projection(&result, "week-1"),
        AdditionsProjection::Estimated {
            observed_at_lag: 2,
            observed: 100,
            ultimate: rational(100, 1),
            additional: rational(0, 1),
        }
    );
    assert_eq!(
        projection(&result, "week-2"),
        AdditionsProjection::Estimated {
            observed_at_lag: 1,
            observed: 100,
            ultimate: rational(1000, 9),
            additional: rational(100, 9),
        }
    );
    assert_eq!(
        projection(&result, "week-3"),
        AdditionsProjection::Estimated {
            observed_at_lag: 0,
            observed: 65,
            ultimate: rational(950, 9),
            additional: rational(365, 9),
        }
    );
}

#[test]
fn twelve_to_eleven_is_one_removal_never_negative_development() {
    let result = fit_additions_baseline(&[
        row("corrected", observed(&[12, 11])),
        row("younger", observed(&[20])),
    ])
    .expect("signed revision fits");
    let factor = &result.factors[0];
    assert_eq!(factor.removals, 1);
    assert_eq!(factor.additions, 0);
    assert_eq!(factor.estimate, FactorEstimate::Estimated(rational(1, 1)));
    assert_eq!(
        projection(&result, "younger"),
        AdditionsProjection::Estimated {
            observed_at_lag: 0,
            observed: 20,
            ultimate: rational(20, 1),
            additional: rational(0, 1),
        }
    );
    assert_eq!(
        projection(&result, "corrected"),
        AdditionsProjection::Estimated {
            observed_at_lag: 1,
            observed: 11,
            ultimate: rational(11, 1),
            additional: rational(0, 1),
        }
    );
}

#[test]
fn corrections_do_not_cancel_additions_in_other_cohorts() {
    let result = fit_additions_baseline(&[
        row("corrected", observed(&[12, 11])),
        row("late-reports", observed(&[10, 20])),
        row("complete-withdrawal", observed(&[10, 0])),
    ])
    .expect("mixed revision directions fit");
    let factor = &result.factors[0];
    assert_eq!(factor.starting_count, 32);
    assert_eq!(factor.additions, 10);
    assert_eq!(factor.removals, 11);
    assert_eq!(factor.estimate, FactorEstimate::Estimated(rational(21, 16)));
    assert_eq!(
        projection(&result, "complete-withdrawal"),
        AdditionsProjection::Estimated {
            observed_at_lag: 1,
            observed: 0,
            ultimate: rational(0, 1),
            additional: rational(0, 1),
        }
    );
}

#[test]
fn an_interior_gap_is_not_stitched_into_a_pair() {
    let rows = [
        row(
            "mature",
            vec![
                Some(CountCell::Observed(60)),
                None,
                Some(CountCell::Observed(100)),
            ],
        ),
        row("young", vec![Some(CountCell::Observed(65)), None, None]),
    ];
    let result = fit_additions_baseline(&rows).expect("missing snapshot degrades triangle");
    assert_eq!(result.lag_count, 3);
    assert_eq!(
        result.factors.iter().map(|f| f.lag).collect::<Vec<_>>(),
        vec![0, 1]
    );
    for factor in &result.factors {
        assert_eq!(factor.estimate, FactorEstimate::InsufficientData);
        assert_eq!(factor.observed_pairs, 0);
    }
    assert!(matches!(
        projection(&result, "mature"),
        AdditionsProjection::Estimated {
            observed_at_lag: 2,
            observed: 100,
            ..
        }
    ));
    assert_eq!(
        projection(&result, "young"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 0 })
    );
    assert_eq!(rows[0].counts[1], None, "the kernel does not fill the gap");
}

#[test]
fn suppression_never_becomes_a_point_or_a_development_pair() {
    let protected = CountCell::wonder_suppressed();
    let rows = [
        row(
            "mature",
            vec![
                Some(CountCell::Observed(60)),
                Some(protected),
                Some(CountCell::Observed(100)),
            ],
        ),
        row(
            "protected",
            vec![Some(CountCell::Observed(65)), Some(protected), None],
        ),
    ];
    let result = fit_additions_baseline(&rows).expect("protected cells retained");
    assert!(
        result
            .factors
            .iter()
            .all(|f| f.estimate == FactorEstimate::InsufficientData)
    );
    assert_eq!(
        projection(&result, "protected"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::SuppressedLatest { lag: 1 })
    );
    assert_eq!(rows[0].counts[1], Some(protected));
    assert_eq!(rows[1].counts[1], Some(protected));
}

#[test]
fn trailing_missing_positions_keep_the_original_observation_lag() {
    let result = fit_additions_baseline(&[
        row("training", observed(&[60, 90, 100])),
        row("partial", vec![Some(CountCell::Observed(70)), None, None]),
    ])
    .expect("estimate from earlier available snapshot");
    assert_eq!(
        projection(&result, "partial"),
        AdditionsProjection::Estimated {
            observed_at_lag: 0,
            observed: 70,
            ultimate: rational(350, 3),
            additional: rational(140, 3),
        }
    );
}

#[test]
fn more_recent_shutdown_or_suppression_blocks_old_count_fallback() {
    let result = fit_additions_baseline(&[
        row("training", observed(&[60, 90, 100])),
        row(
            "shutdown",
            vec![
                Some(CountCell::Observed(70)),
                Some(CountCell::MissingShutdown),
                None,
            ],
        ),
        row(
            "protected",
            vec![
                Some(CountCell::Observed(70)),
                Some(CountCell::wonder_suppressed()),
                None,
            ],
        ),
    ])
    .expect("unavailable rows do not invalidate training");
    assert!(
        result
            .factors
            .iter()
            .all(|f| matches!(f.estimate, FactorEstimate::Estimated(_)))
    );
    assert_eq!(
        projection(&result, "shutdown"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::ShutdownLatest { lag: 1 })
    );
    assert_eq!(
        projection(&result, "protected"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::SuppressedLatest { lag: 1 })
    );
}

#[test]
fn zero_denominator_is_explicit_and_does_not_mean_neutral_development() {
    let result = fit_additions_baseline(&[
        row("initially-zero", observed(&[0, 10])),
        row("young", observed(&[0])),
        row("final-zero", vec![None, Some(CountCell::Observed(0))]),
    ])
    .expect("zero exposure is a typed result");
    assert_eq!(result.factors[0].observed_pairs, 1);
    assert_eq!(result.factors[0].additions, 10);
    assert_eq!(result.factors[0].estimate, FactorEstimate::ZeroDenominator);
    assert_eq!(
        projection(&result, "young"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::ZeroDenominator { lag: 0 })
    );
    assert_eq!(
        projection(&result, "final-zero"),
        AdditionsProjection::Estimated {
            observed_at_lag: 1,
            observed: 0,
            ultimate: rational(0, 1),
            additional: rational(0, 1),
        }
    );
}

#[test]
fn single_lag_preserves_released_zero_suppression_and_missing() {
    let result = fit_additions_baseline(&[
        row("zero", observed(&[0])),
        row("suppressed", vec![Some(CountCell::wonder_suppressed())]),
        row("missing", vec![None]),
    ])
    .expect("single-lag triangle is valid");
    assert!(result.factors.is_empty());
    assert_eq!(
        projection(&result, "zero"),
        AdditionsProjection::Estimated {
            observed_at_lag: 0,
            observed: 0,
            ultimate: rational(0, 1),
            additional: rational(0, 1),
        }
    );
    assert_eq!(
        projection(&result, "suppressed"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::SuppressedLatest { lag: 0 })
    );
    assert_eq!(
        projection(&result, "missing"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::NoObservedCell)
    );
}

#[test]
fn input_permutations_and_missing_tail_padding_rebuild_identically() {
    let rows = toy();
    let expected = fit_additions_baseline(&rows).expect("toy");
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let permutation: Vec<_> = order.into_iter().map(|i| rows[i].clone()).collect();
        assert_eq!(
            fit_additions_baseline(&permutation).expect("permutation"),
            expected
        );
    }
    let mut padded = rows;
    for row in &mut padded {
        row.counts.resize(3, None);
    }
    assert_eq!(fit_additions_baseline(&padded).expect("padded"), expected);
}

#[test]
fn malformed_support_and_bounded_resource_requests_are_rejected() {
    let cases = [
        Vec::new(),
        vec![row("a", Vec::new())],
        vec![row("", observed(&[10]))],
        vec![row(" a", observed(&[10]))],
        vec![row("a\nb", observed(&[10]))],
        vec![row(
            &"a".repeat(MAX_CHAIN_LADDER_CELL_ID_BYTES + 1),
            observed(&[10]),
        )],
        vec![row("a", vec![None; MAX_CHAIN_LADDER_LAGS + 1])],
        vec![
            row("duplicate", observed(&[10])),
            row("duplicate", observed(&[20])),
        ],
        vec![row("a", observed(&[10])); MAX_CHAIN_LADDER_ROWS + 1],
    ];
    for rows in cases {
        let error = fit_additions_baseline(&rows).expect_err("invalid support refused");
        assert_eq!(error.code(), 723);
        assert!(!error.reason().is_empty());
        assert!(error.to_string().starts_with("FDCARE-REF-723:"));
    }
    // An extreme ragged shape is bounded by its rectangle, not just input cells.
    let mut ragged: Vec<_> = (0..1_000)
        .map(|i| row(&format!("cohort-{i}"), observed(&[10])))
        .collect();
    ragged[0].counts.resize(MAX_CHAIN_LADDER_LAGS, None);
    assert_eq!(
        fit_additions_baseline(&ragged)
            .expect_err("rectangle bound")
            .code(),
        723
    );
}

#[test]
fn invalid_suppressed_interval_is_rejected_even_when_not_used_in_fitting() {
    let error = fit_additions_baseline(&[
        row(
            "private-source-text",
            vec![Some(CountCell::Suppressed { lo: 9, hi: 1 }), None],
        ),
        row("training", observed(&[10, 20])),
    ])
    .expect_err("invalid interval rejected");
    assert_eq!(error.code(), 255);
    assert!(!error.to_string().contains("private-source-text"));
}

#[test]
fn extreme_development_refuses_rational_overflow_instead_of_wrapping() {
    let rows = [
        row(
            "first-pair",
            vec![
                Some(CountCell::Observed(1)),
                Some(CountCell::Observed(u64::MAX)),
                None,
            ],
        ),
        row(
            "second-pair",
            vec![
                None,
                Some(CountCell::Observed(1)),
                Some(CountCell::Observed(u64::MAX)),
            ],
        ),
        row("young", observed(&[1])),
    ];
    let error = fit_additions_baseline(&rows).expect_err("u64::MAX squared exceeds i128");
    assert_eq!(error.code(), 107);
    let mut reversed = rows;
    reversed.reverse();
    assert_eq!(
        fit_additions_baseline(&reversed).expect_err("same overflow"),
        error
    );
}

#[test]
fn incomplete_factor_suffix_is_unavailable_before_projection_arithmetic() {
    let result = fit_additions_baseline(&[
        row(
            "first-pair",
            vec![
                Some(CountCell::Observed(1)),
                Some(CountCell::Observed(u64::MAX)),
                None,
                None,
            ],
        ),
        row(
            "second-pair",
            vec![
                None,
                Some(CountCell::Observed(1)),
                Some(CountCell::Observed(u64::MAX)),
                None,
            ],
        ),
        row("young", observed(&[1])),
    ])
    .expect("missing final factor must not multiply an unreportable prefix");
    assert_eq!(
        projection(&result, "young"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 2 })
    );
    assert_eq!(
        projection(&result, "first-pair"),
        AdditionsProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 2 })
    );
}

#[test]
fn mixed_revision_triangles_never_produce_a_factor_below_one() {
    let mut seed = 0x45_d13_u64;
    let mut rows = Vec::new();
    for cohort in 0..128 {
        let mut cells = Vec::new();
        for lag in 0..8 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            cells.push(if (cohort + lag) % 13 == 0 {
                None
            } else if (cohort + lag) % 17 == 0 {
                Some(CountCell::wonder_suppressed())
            } else {
                Some(CountCell::Observed(seed % 1_000))
            });
        }
        rows.push(row(&format!("cohort-{cohort:03}"), cells));
    }
    let result = fit_additions_baseline(&rows).expect("bounded deterministic stress triangle");
    for factor in result.factors {
        assert!(factor.removals <= factor.starting_count);
        if let FactorEstimate::Estimated(ratio) = factor.estimate {
            assert_ne!(ratio.exact_cmp(rational(1, 1)), Ordering::Less);
        }
    }
    for row in result.rows {
        if let AdditionsProjection::Estimated {
            observed,
            ultimate,
            additional,
            ..
        } = row.projection
        {
            assert_ne!(
                ultimate.exact_cmp(rational(i128::from(observed), 1)),
                Ordering::Less
            );
            assert_ne!(additional.exact_cmp(rational(0, 1)), Ordering::Less);
        }
    }
}
