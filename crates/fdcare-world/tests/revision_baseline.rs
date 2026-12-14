//! Synthetic known answers and independent integer oracles for BD-045 / D.13.
//! These check model arithmetic, not source completeness or calibration.

use fdcare_core::count::CountCell;
use fdcare_core::units::ExactRational;
use fdcare_world::demand::chain_ladder::{
    AdditionsProjection, MAX_CHAIN_LADDER_LAGS, ProjectionUnavailable, TriangleRow,
    fit_additions_baseline,
};
use fdcare_world::demand::revision::{
    RevisionBaseline, RevisionProjection, RevisionRateEstimate, fit_revision_baseline,
};

fn exact(num: i128, den: i128) -> ExactRational {
    ExactRational::new(num, den).expect("valid fixture rational")
}

fn observed(counts: &[u64]) -> Vec<Option<CountCell>> {
    counts
        .iter()
        .map(|&count| Some(CountCell::Observed(count)))
        .collect()
}

fn row(cell: &str, counts: Vec<Option<CountCell>>) -> TriangleRow {
    TriangleRow {
        cell: cell.to_owned(),
        counts,
    }
}

fn projection<'a>(fit: &'a RevisionBaseline, cell: &str) -> &'a RevisionProjection {
    &fit.rows
        .iter()
        .find(|row| row.cell == cell)
        .expect("fixture cohort retained")
        .projection
}

// Bounded cross products avoid reproducing the implementation's rational operations.
fn assert_ratio(actual: ExactRational, numerator: i128, denominator: i128) {
    assert!(denominator > 0);
    assert_eq!(
        actual.num() * denominator,
        numerator * actual.den(),
        "{actual:?} must equal {numerator}/{denominator}"
    );
}

// Used only for bounded fixtures; extreme cases compare exact answers directly.
fn assert_flows_conserve_counts(fit: &RevisionBaseline) {
    let zero = ExactRational::from_int(0);
    for row in &fit.rows {
        let RevisionProjection::Estimated {
            observed_at_lag,
            observed,
            ultimate,
            net_change,
            steps,
        } = &row.projection
        else {
            continue;
        };
        assert_eq!(steps.len(), fit.lag_count - 1 - observed_at_lag);
        let initial = ExactRational::from_int(i128::from(*observed));
        let mut previous = initial;
        let mut total_change = zero;
        for (offset, step) in steps.iter().enumerate() {
            assert_eq!(step.lag, observed_at_lag + offset);
            assert_eq!(step.starting, previous);
            assert!(step.added >= zero);
            assert!(step.removed >= zero);
            assert!(step.removed <= step.starting);
            assert!(step.projected >= zero);
            let change = step.added.checked_sub(step.removed).unwrap();
            assert_eq!(step.projected, step.starting.checked_add(change).unwrap());
            total_change = total_change.checked_add(change).unwrap();
            previous = step.projected;
        }
        assert_eq!(*ultimate, previous);
        assert_eq!(*net_change, total_change);
        assert_eq!(*net_change, ultimate.checked_sub(initial).unwrap());
    }
}

#[test]
fn twelve_to_eleven_models_one_removal_and_applies_it_to_later_cohorts() {
    let fit = fit_revision_baseline(&[
        row("corrected", observed(&[12, 11])),
        row("younger", observed(&[24])),
    ])
    .unwrap();
    let factor = &fit.factors[0];
    assert_eq!((factor.observed_pairs, factor.starting_count), (1, 12));
    assert_eq!((factor.additions, factor.removals), (0, 1));
    assert_eq!(
        factor.estimate,
        RevisionRateEstimate::Estimated {
            additions: exact(0, 1),
            removals: exact(1, 12),
        }
    );
    let RevisionProjection::Estimated {
        observed_at_lag,
        observed,
        ultimate,
        net_change,
        steps,
    } = projection(&fit, "younger")
    else {
        panic!("bounded revision must produce a projection")
    };
    assert_eq!((*observed_at_lag, *observed), (0, 24));
    assert_eq!((*ultimate, *net_change), (exact(22, 1), exact(-2, 1)));
    assert_eq!(steps.len(), 1);
    assert_eq!(
        (steps[0].added, steps[0].removed),
        (exact(0, 1), exact(2, 1))
    );
    assert!(matches!(projection(&fit, "corrected"),
        RevisionProjection::Estimated { observed_at_lag: 1, observed: 11, steps, .. }
        if steps.is_empty()));
    assert_flows_conserve_counts(&fit);
}

#[test]
fn corrections_and_late_reports_remain_separate_even_when_net_is_negative() {
    let fit = fit_revision_baseline(&[
        row("corrected", observed(&[12, 11])),
        row("late-reports", observed(&[10, 20])),
        row("withdrawn", observed(&[10, 0])),
        row("younger", observed(&[32])),
    ])
    .unwrap();
    let factor = &fit.factors[0];
    assert_eq!((factor.observed_pairs, factor.starting_count), (3, 32));
    assert_eq!((factor.additions, factor.removals), (10, 11));
    assert_eq!(
        factor.estimate,
        RevisionRateEstimate::Estimated {
            additions: exact(5, 16),
            removals: exact(11, 32),
        }
    );
    let RevisionProjection::Estimated {
        ultimate,
        net_change,
        steps,
        ..
    } = projection(&fit, "younger")
    else {
        panic!("mixed revisions fit")
    };
    assert_eq!((*ultimate, *net_change), (exact(31, 1), exact(-1, 1)));
    assert_eq!(
        (steps[0].added, steps[0].removed),
        (exact(10, 1), exact(11, 1))
    );
    assert_flows_conserve_counts(&fit);
}

#[test]
fn each_lag_uses_its_own_rates_and_previous_projected_count() {
    let fit = fit_revision_baseline(&[
        row("first-training", observed(&[100, 120, 90])),
        row("second-training", observed(&[50, 40, 80])),
        row("younger", observed(&[30])),
        row("middle", vec![None, Some(CountCell::Observed(40))]),
    ])
    .unwrap();
    assert_eq!(fit.lag_count, 3);
    assert_eq!(
        fit.factors[0].estimate,
        RevisionRateEstimate::Estimated {
            additions: exact(2, 15),
            removals: exact(1, 15),
        }
    );
    assert_eq!(
        fit.factors[1].estimate,
        RevisionRateEstimate::Estimated {
            additions: exact(1, 4),
            removals: exact(3, 16),
        }
    );
    let RevisionProjection::Estimated {
        ultimate,
        net_change,
        steps,
        ..
    } = projection(&fit, "younger")
    else {
        panic!("both lags estimable")
    };
    assert_eq!((*ultimate, *net_change), (exact(34, 1), exact(4, 1)));
    assert_eq!(
        (
            steps[0].starting,
            steps[0].added,
            steps[0].removed,
            steps[0].projected
        ),
        (exact(30, 1), exact(4, 1), exact(2, 1), exact(32, 1))
    );
    assert_eq!(
        (
            steps[1].starting,
            steps[1].added,
            steps[1].removed,
            steps[1].projected
        ),
        (exact(32, 1), exact(8, 1), exact(6, 1), exact(34, 1))
    );
    let RevisionProjection::Estimated {
        ultimate, steps, ..
    } = projection(&fit, "middle")
    else {
        panic!("middle observation needs only final rate")
    };
    assert_eq!(*ultimate, exact(85, 2));
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].lag, 1);
    assert_flows_conserve_counts(&fit);
}

#[test]
fn d13_additions_only_known_answers_are_preserved_exactly() {
    let rows = [
        row("week-1", observed(&[60, 90, 100])),
        row("week-2", observed(&[70, 100])),
        row("week-3", observed(&[65])),
    ];
    let fit = fit_revision_baseline(&rows).unwrap();
    assert_eq!(
        fit.factors[0].estimate,
        RevisionRateEstimate::Estimated {
            additions: exact(6, 13),
            removals: exact(0, 1),
        }
    );
    assert_eq!(
        fit.factors[1].estimate,
        RevisionRateEstimate::Estimated {
            additions: exact(1, 9),
            removals: exact(0, 1),
        }
    );
    for (cell, expected_ultimate, expected_change) in [
        ("week-1", exact(100, 1), exact(0, 1)),
        ("week-2", exact(1000, 9), exact(100, 9)),
        ("week-3", exact(950, 9), exact(365, 9)),
    ] {
        let RevisionProjection::Estimated {
            ultimate,
            net_change,
            ..
        } = projection(&fit, cell)
        else {
            panic!("D.13 fixture is estimable")
        };
        assert_eq!(
            (*ultimate, *net_change),
            (expected_ultimate, expected_change)
        );
    }
    for legacy in fit_additions_baseline(&rows).unwrap().rows {
        let AdditionsProjection::Estimated {
            ultimate,
            additional,
            ..
        } = legacy.projection
        else {
            panic!("additions fixture fits both baselines")
        };
        let RevisionProjection::Estimated {
            ultimate: revised,
            net_change,
            ..
        } = projection(&fit, &legacy.cell)
        else {
            panic!("additions-only result preserved")
        };
        assert_eq!((*revised, *net_change), (ultimate, additional));
    }
    assert_flows_conserve_counts(&fit);
}

#[test]
fn complete_withdrawal_can_remove_every_count_but_never_more() {
    let fit = fit_revision_baseline(&[
        row("training-a", observed(&[u64::MAX, 0])),
        row("training-b", observed(&[u64::MAX, 0])),
        row("younger", observed(&[u64::MAX])),
    ])
    .unwrap();
    assert_eq!(fit.factors[0].starting_count, u128::from(u64::MAX) * 2);
    assert_eq!(fit.factors[0].removals, u128::from(u64::MAX) * 2);
    assert_eq!(
        fit.factors[0].estimate,
        RevisionRateEstimate::Estimated {
            additions: exact(0, 1),
            removals: exact(1, 1),
        }
    );
    let RevisionProjection::Estimated {
        ultimate,
        net_change,
        steps,
        ..
    } = projection(&fit, "younger")
    else {
        panic!("complete withdrawal is estimable")
    };
    assert_eq!(*ultimate, exact(0, 1));
    assert_eq!(*net_change, exact(-i128::from(u64::MAX), 1));
    assert_eq!(steps[0].removed, exact(i128::from(u64::MAX), 1));
    assert_eq!(steps[0].removed, steps[0].starting);
}

#[test]
fn a_missing_snapshot_never_becomes_a_longer_lag_pair() {
    let fit = fit_revision_baseline(&[
        row(
            "mature-with-gap",
            vec![
                Some(CountCell::Observed(60)),
                None,
                Some(CountCell::Observed(100)),
            ],
        ),
        row("first-pair", observed(&[30, 20])),
        row(
            "young-with-tail",
            vec![Some(CountCell::Observed(65)), None, None],
        ),
    ])
    .unwrap();
    assert_eq!(fit.factors[0].observed_pairs, 1);
    assert_eq!(fit.factors[0].starting_count, 30);
    assert_eq!(fit.factors[1].lag, 1);
    assert_eq!(fit.factors[1].observed_pairs, 0);
    assert_eq!(
        fit.factors[1].estimate,
        RevisionRateEstimate::InsufficientData
    );
    assert_eq!(
        projection(&fit, "young-with-tail"),
        &RevisionProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 1 })
    );
    assert!(matches!(projection(&fit, "mature-with-gap"),
        RevisionProjection::Estimated { observed_at_lag: 2, observed: 100, steps, .. }
        if steps.is_empty()));
}

#[test]
fn protected_and_shutdown_latest_cells_block_old_count_fallback() {
    let rows = [
        row("training", observed(&[100, 80, 60])),
        row(
            "protected",
            vec![
                Some(CountCell::Observed(70)),
                Some(CountCell::wonder_suppressed()),
                None,
            ],
        ),
        row(
            "shutdown",
            vec![
                Some(CountCell::Observed(70)),
                Some(CountCell::MissingShutdown),
                None,
            ],
        ),
        row(
            "singleton-protected",
            vec![
                Some(CountCell::Observed(70)),
                Some(CountCell::Suppressed { lo: 5, hi: 5 }),
                None,
            ],
        ),
        row("missing", vec![None, None, None]),
    ];
    let original = rows.clone();
    let fit = fit_revision_baseline(&rows).unwrap();
    assert!(fit.factors.iter().all(|factor| factor.observed_pairs == 1));
    for cell in ["protected", "singleton-protected"] {
        assert_eq!(
            projection(&fit, cell),
            &RevisionProjection::Unavailable(ProjectionUnavailable::SuppressedLatest { lag: 1 })
        );
    }
    assert_eq!(
        projection(&fit, "shutdown"),
        &RevisionProjection::Unavailable(ProjectionUnavailable::ShutdownLatest { lag: 1 })
    );
    assert_eq!(
        projection(&fit, "missing"),
        &RevisionProjection::Unavailable(ProjectionUnavailable::NoObservedCell)
    );
    assert_eq!(rows, original, "fitting must not replace protected cells");
}

#[test]
fn zero_exposure_differs_from_no_pairs_and_from_a_released_zero() {
    let fit = fit_revision_baseline(&[
        row("new-reports", observed(&[0, 10])),
        row("younger", observed(&[7])),
        row("final-zero", vec![None, Some(CountCell::Observed(0))]),
    ])
    .unwrap();
    assert_eq!(fit.factors[0].observed_pairs, 1);
    assert_eq!(fit.factors[0].additions, 10);
    assert_eq!(
        fit.factors[0].estimate,
        RevisionRateEstimate::ZeroDenominator
    );
    assert_eq!(
        projection(&fit, "younger"),
        &RevisionProjection::Unavailable(ProjectionUnavailable::ZeroDenominator { lag: 0 })
    );
    let RevisionProjection::Estimated {
        observed,
        ultimate,
        net_change,
        steps,
        ..
    } = projection(&fit, "final-zero")
    else {
        panic!("final observed zero needs no extrapolation")
    };
    assert_eq!(*observed, 0);
    assert_eq!((*ultimate, *net_change), (exact(0, 1), exact(0, 1)));
    assert!(steps.is_empty());
}

#[test]
fn single_lag_retains_zero_protection_and_missing_without_inventing_a_rate() {
    let fit = fit_revision_baseline(&[
        row("zero", observed(&[0])),
        row("protected", vec![Some(CountCell::wonder_suppressed())]),
        row("missing", vec![None]),
        row("shutdown", vec![Some(CountCell::MissingShutdown)]),
    ])
    .unwrap();
    assert_eq!(fit.lag_count, 1);
    assert!(fit.factors.is_empty());
    assert!(matches!(projection(&fit, "zero"),
        RevisionProjection::Estimated { observed: 0, steps, .. } if steps.is_empty()));
    for (cell, reason) in [
        (
            "protected",
            ProjectionUnavailable::SuppressedLatest { lag: 0 },
        ),
        ("missing", ProjectionUnavailable::NoObservedCell),
        ("shutdown", ProjectionUnavailable::ShutdownLatest { lag: 0 }),
    ] {
        assert_eq!(
            projection(&fit, cell),
            &RevisionProjection::Unavailable(reason)
        );
    }
    assert_flows_conserve_counts(&fit);
}

#[test]
fn replay_is_independent_of_row_order_and_missing_tail_padding() {
    let rows = [
        row("a-corrected", observed(&[100, 90, 95])),
        row("b-additions", observed(&[50, 70])),
        row("c-younger", observed(&[30])),
    ];
    let expected = fit_revision_baseline(&rows).unwrap();
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let reordered: Vec<_> = order.into_iter().map(|i| rows[i].clone()).collect();
        let actual = fit_revision_baseline(&reordered).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.digest(), expected.digest());
    }
    let mut padded = rows;
    for row in &mut padded {
        row.counts.resize(3, None);
    }
    assert_eq!(fit_revision_baseline(&padded).unwrap(), expected);
    assert_flows_conserve_counts(&expected);
}

#[test]
fn malformed_support_and_invalid_suppressed_intervals_refuse() {
    for rows in [
        Vec::new(),
        vec![row("empty", Vec::new())],
        vec![row(" leading-space", observed(&[10]))],
        vec![
            row("duplicate", observed(&[10])),
            row("duplicate", observed(&[20])),
        ],
        vec![row("too-many-lags", vec![None; MAX_CHAIN_LADDER_LAGS + 1])],
    ] {
        assert_eq!(fit_revision_baseline(&rows).unwrap_err().code(), 723);
    }
    let error = fit_revision_baseline(&[
        row(
            "source-text-must-not-escape",
            vec![Some(CountCell::Suppressed { lo: 9, hi: 1 })],
        ),
        row("training", observed(&[10, 20])),
    ])
    .unwrap_err();
    assert_eq!(error.code(), 255);
    assert!(!error.to_string().contains("source-text-must-not-escape"));
}

#[test]
fn genuine_projection_overflow_refuses_instead_of_wrapping_or_rounding() {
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
    assert_eq!(fit_revision_baseline(&rows).unwrap_err().code(), 107);
}

#[test]
fn missing_factor_suffix_is_reported_before_unusable_prefix_arithmetic() {
    let fit = fit_revision_baseline(&[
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
    .expect("an incomplete projection must not overflow in an unusable prefix");
    assert_eq!(
        projection(&fit, "young"),
        &RevisionProjection::Unavailable(ProjectionUnavailable::InsufficientFactor { lag: 2 })
    );
}

#[test]
fn balanced_flows_do_not_overflow_when_every_returned_quantity_fits() {
    let initial = u64::MAX / 2;
    let fit = fit_revision_baseline(&[
        row(
            "first-pair",
            vec![
                Some(CountCell::Observed(1)),
                Some(CountCell::Observed(u64::MAX)),
                None,
            ],
        ),
        row(
            "balanced-addition",
            vec![
                None,
                Some(CountCell::Observed(1)),
                Some(CountCell::Observed(2)),
            ],
        ),
        row(
            "balanced-removal",
            vec![
                None,
                Some(CountCell::Observed(1)),
                Some(CountCell::Observed(0)),
            ],
        ),
        row("young", observed(&[initial])),
    ])
    .expect("balanced flows must not create artificial intermediate overflow");
    let expected = i128::from(initial) * i128::from(u64::MAX);
    let RevisionProjection::Estimated {
        ultimate,
        net_change,
        steps,
        ..
    } = projection(&fit, "young")
    else {
        panic!("all returned quantities fit exactly")
    };
    assert_eq!(*ultimate, exact(expected, 1));
    assert_eq!(*net_change, exact(expected - i128::from(initial), 1));
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[1].starting, exact(expected, 1));
    assert_eq!(steps[1].added, exact(expected, 2));
    assert_eq!(steps[1].removed, exact(expected, 2));
    assert_eq!(steps[1].projected, exact(expected, 1));
}

#[test]
fn ten_thousand_signed_transitions_match_an_independent_integer_oracle() {
    fn next(seed: &mut u64) -> u64 {
        *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        *seed
    }
    let mut seed = 0x0045_d132_0260_u64;
    for scenario in 0..10_000 {
        let cohort_count = 1 + scenario % 7;
        let mut rows = Vec::new();
        let mut total_from = 0_i128;
        let mut total_to = 0_i128;
        let mut total_added = 0_i128;
        let mut total_removed = 0_i128;
        for cohort in 0..cohort_count {
            let from = if cohort == 0 {
                1 + next(&mut seed) % 10_000
            } else {
                next(&mut seed) % 10_001
            };
            let to = next(&mut seed) % 20_001;
            let signed_delta = i128::from(to) - i128::from(from);
            total_from += i128::from(from);
            total_to += i128::from(to);
            total_added += signed_delta.max(0);
            total_removed += (-signed_delta).max(0);
            rows.push(row(&format!("training-{cohort}"), observed(&[from, to])));
        }
        let initial = next(&mut seed) % 20_001;
        rows.push(row("target", observed(&[initial])));
        let fit = fit_revision_baseline(&rows)
            .unwrap_or_else(|error| panic!("scenario {scenario} unexpectedly refused: {error}"));
        let factor = &fit.factors[0];
        assert_eq!(factor.observed_pairs, cohort_count);
        assert_eq!(factor.starting_count, u128::try_from(total_from).unwrap());
        assert_eq!(factor.additions, u128::try_from(total_added).unwrap());
        assert_eq!(factor.removals, u128::try_from(total_removed).unwrap());
        assert!(factor.removals <= factor.starting_count);
        let RevisionRateEstimate::Estimated {
            additions,
            removals,
        } = factor.estimate
        else {
            panic!("a positive paired denominator must be estimable")
        };
        assert_ratio(additions, total_added, total_from);
        assert_ratio(removals, total_removed, total_from);
        let RevisionProjection::Estimated {
            ultimate,
            net_change,
            steps,
            ..
        } = projection(&fit, "target")
        else {
            panic!("target has a complete fitted suffix")
        };
        let initial = i128::from(initial);
        // The endpoint oracle uses the two column totals directly, without
        // reproducing the implementation's addition/removal recurrence.
        assert_ratio(*ultimate, initial * total_to, total_from);
        assert_ratio(*net_change, initial * (total_to - total_from), total_from);
        assert_eq!(steps.len(), 1);
        assert_ratio(steps[0].added, initial * total_added, total_from);
        assert_ratio(steps[0].removed, initial * total_removed, total_from);
        assert_flows_conserve_counts(&fit);
    }
}

#[test]
fn many_halvings_keep_a_representable_signed_change_at_the_i128_boundary() {
    let mut rows = Vec::new();
    for lag in 0..127 {
        let mut counts = vec![None; 128];
        counts[lag] = Some(CountCell::Observed(2));
        counts[lag + 1] = Some(CountCell::Observed(1));
        rows.push(row(&format!("training-{lag:03}"), counts));
    }
    rows.push(row("younger", observed(&[2])));
    let fit = fit_revision_baseline(&rows).unwrap();
    let RevisionProjection::Estimated {
        ultimate,
        net_change,
        steps,
        ..
    } = projection(&fit, "younger")
    else {
        panic!("complete paired suffix");
    };
    assert_eq!(*ultimate, exact(1, 1_i128 << 126));
    assert_eq!(*net_change, exact(-i128::MAX, 1_i128 << 126));
    assert_eq!(steps.len(), 127);
    assert!(steps.iter().all(|step| step.added.num() == 0
        && step.removed.num() >= 0
        && step.removed <= step.starting));
}
