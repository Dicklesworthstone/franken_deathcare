//! Bind the registered forecast representation to the shared proper-score kernels.
//! No rule fallback, interpolation of missing quantiles, or post-resolution clipping.

use fdcare_core::units::ExactRational;

use super::{BPS_SCALE, ForecastDistribution, ForecastRefusal, PPM_SCALE, ScoringRule};
use crate::score::{
    CentralInterval, ScoreRefusal, neg_ln_femto, score_interval_exact, score_wis_exact,
};

fn incompatible(detail: impl Into<String>) -> ForecastRefusal {
    ForecastRefusal::ScoreOutsideLossSpan {
        field: "distribution.scoring_rule".into(),
        detail: detail.into(),
    }
}

fn score_error(error: ScoreRefusal) -> ForecastRefusal {
    match error {
        ScoreRefusal::ScoreOutsideLossSpan { field, detail } => {
            ForecastRefusal::ScoreOutsideLossSpan { field, detail }
        }
        ScoreRefusal::NonCanonicalScalar { field, detail } => {
            ForecastRefusal::NonCanonicalScalar { field, detail }
        }
        ScoreRefusal::SkillClaimWording { detail } => ForecastRefusal::SkillClaimWording { detail },
    }
}

fn quantile(pairs: &[(u16, i64)], level: u16) -> Result<i64, ForecastRefusal> {
    pairs
        .binary_search_by_key(&level, |&(q, _)| q)
        .map(|index| pairs[index].1)
        .map_err(|_| {
            incompatible(format!(
                "registered scoring rule requires quantile {level} bps"
            ))
        })
}

fn interval(pairs: &[(u16, i64)], coverage: u16) -> Result<(i64, i64), ForecastRefusal> {
    let alpha = BPS_SCALE - coverage;
    if !alpha.is_multiple_of(2) {
        return Err(incompatible(
            "central interval endpoints must be exactly representable in quantile basis points",
        ));
    }
    Ok((
        quantile(pairs, alpha / 2)?,
        quantile(pairs, BPS_SCALE - alpha / 2)?,
    ))
}

pub(super) fn validate(
    distribution: &ForecastDistribution,
    rule: &ScoringRule,
) -> Result<(), ForecastRefusal> {
    distribution.validate()?;
    rule.validate()?;
    match (distribution, rule) {
        (ForecastDistribution::Categorical { probs_ppm }, ScoringRule::Log { min_mass }) => {
            for (index, &probability) in probs_ppm.iter().enumerate() {
                if !min_mass.allows_prob_ppm(probability) {
                    return Err(incompatible(format!(
                        "outcome[{index}] mass {probability}ppm is below the registered log-score floor"
                    )));
                }
            }
        }
        (ForecastDistribution::Categorical { .. }, ScoringRule::Brier) => {}
        (ForecastDistribution::Categorical { probs_ppm }, ScoringRule::Crps { span }) => {
            // On ordered integer categories, CRPS is convex in the outcome. Its maximum
            // is at an endpoint and its minimum at a median, so three linear scans
            // cover every admitted outcome without quadratic registration work.
            let mut cumulative = 0_u64;
            let median = probs_ppm
                .iter()
                .position(|&probability| {
                    cumulative += u64::from(probability);
                    cumulative * 2 >= u64::from(PPM_SCALE)
                })
                .expect("validated probabilities sum to one");
            for outcome in [0, median, probs_ppm.len() - 1] {
                let numerator = categorical_crps_numerator(probs_ppm, outcome);
                let scale = i128::from(PPM_SCALE);
                if numerator < i128::from(span.lo_ppm) * scale
                    || numerator > i128::from(span.hi_ppm) * scale
                {
                    return Err(incompatible(
                        "registered CRPS loss span does not cover every admissible category",
                    ));
                }
            }
        }
        (
            ForecastDistribution::Interval {
                level_bps: forecast_level,
                ..
            },
            ScoringRule::Interval { level_bps },
        ) if forecast_level == level_bps => {}
        (ForecastDistribution::Quantiles { pairs }, ScoringRule::Interval { level_bps }) => {
            interval(pairs, *level_bps)?;
        }
        (ForecastDistribution::Quantiles { pairs }, ScoringRule::Wis { levels_bps }) => {
            quantile(pairs, BPS_SCALE / 2)?;
            for &level in levels_bps {
                interval(pairs, level)?;
            }
        }
        _ => {
            return Err(incompatible(
                "the declared scoring rule is unsupported for this forecast representation",
            ));
        }
    }
    Ok(())
}

/// Numerator of CRPS in ppm for the ordered, unit-spaced categories 0..k-1.
fn categorical_crps_numerator(probabilities: &[u32], outcome: usize) -> i128 {
    let mut cumulative = 0_i128;
    let mut sum = 0_i128;
    for (index, &probability) in probabilities.iter().enumerate() {
        cumulative += i128::from(probability);
        let step = if index >= outcome {
            i128::from(PPM_SCALE)
        } else {
            0
        };
        let difference = cumulative - step;
        sum += difference * difference;
    }
    sum
}

/// Nonnegative exact score rounded once, half away from zero, without saturation.
fn round_score(numerator: i128, denominator: i128) -> Result<i64, ForecastRefusal> {
    if numerator < 0 || denominator <= 0 {
        return Err(incompatible("proper loss must be finite and nonnegative"));
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let round_up = remainder >= denominator / 2 + denominator % 2;
    let rounded = quotient
        .checked_add(i128::from(round_up))
        .ok_or_else(|| incompatible("proper loss exceeds the supported numeric range"))?;
    i64::try_from(rounded)
        .map_err(|_| incompatible("proper loss exceeds the supported numeric range"))
}

pub(super) fn categorical(
    distribution: &ForecastDistribution,
    outcome: usize,
    rule: &ScoringRule,
) -> Result<i64, ForecastRefusal> {
    validate(distribution, rule)?;
    let ForecastDistribution::Categorical { probs_ppm } = distribution else {
        return Err(incompatible(
            "category observations require a categorical forecast",
        ));
    };
    if outcome >= probs_ppm.len() {
        return Err(incompatible(
            "observed category lies outside the admitted domain",
        ));
    }
    match rule {
        ScoringRule::Log { .. } => {
            let femto = neg_ln_femto(u128::from(probs_ppm[outcome]), u128::from(PPM_SCALE))
                .map_err(score_error)?;
            // Convert femtonats directly to ppm; avoid double rounding via nanonats.
            round_score(femto, 1_000_000_000)
        }
        ScoringRule::Brier => {
            let sum = probs_ppm
                .iter()
                .enumerate()
                .map(|(index, &probability)| {
                    let target = if index == outcome {
                        i128::from(PPM_SCALE)
                    } else {
                        0
                    };
                    let difference = i128::from(probability) - target;
                    difference * difference
                })
                .sum();
            round_score(sum, i128::from(PPM_SCALE))
        }
        ScoringRule::Crps { .. } => round_score(
            categorical_crps_numerator(probs_ppm, outcome),
            i128::from(PPM_SCALE),
        ),
        ScoringRule::Wis { .. } | ScoringRule::Interval { .. } => Err(incompatible(
            "WIS and interval scores cannot be replaced by categorical Brier loss",
        )),
    }
}

fn central_interval(lo: i64, hi: i64, coverage: u16) -> Result<CentralInterval, ForecastRefusal> {
    Ok(CentralInterval {
        lo: ExactRational::from_int(i128::from(lo)),
        hi: ExactRational::from_int(i128::from(hi)),
        alpha: ExactRational::new(i128::from(BPS_SCALE - coverage), i128::from(BPS_SCALE))
            .map_err(|error| incompatible(error.to_string()))?,
    })
}

pub(super) fn numeric(
    distribution: &ForecastDistribution,
    outcome: i64,
    rule: &ScoringRule,
) -> Result<i64, ForecastRefusal> {
    validate(distribution, rule)?;
    let y = ExactRational::from_int(i128::from(outcome));
    let loss = match (distribution, rule) {
        (
            ForecastDistribution::Interval { lo_ppm, hi_ppm, .. },
            ScoringRule::Interval { level_bps },
        ) => {
            let bounds = central_interval(*lo_ppm, *hi_ppm, *level_bps)?;
            score_interval_exact(bounds.lo, bounds.hi, bounds.alpha, y)
        }
        (ForecastDistribution::Quantiles { pairs }, ScoringRule::Interval { level_bps }) => {
            let (lo, hi) = interval(pairs, *level_bps)?;
            let bounds = central_interval(lo, hi, *level_bps)?;
            score_interval_exact(bounds.lo, bounds.hi, bounds.alpha, y)
        }
        (ForecastDistribution::Quantiles { pairs }, ScoringRule::Wis { levels_bps }) => {
            let median = ExactRational::from_int(i128::from(quantile(pairs, BPS_SCALE / 2)?));
            let intervals = levels_bps
                .iter()
                .map(|&level| {
                    let (lo, hi) = interval(pairs, level)?;
                    central_interval(lo, hi, level)
                })
                .collect::<Result<Vec<_>, ForecastRefusal>>()?;
            score_wis_exact(median, &intervals, y)
        }
        _ => {
            return Err(incompatible(
                "numeric observations require a supported numeric scoring rule",
            ));
        }
    }
    .map_err(score_error)?;
    round_score(loss.num(), loss.den())
}
