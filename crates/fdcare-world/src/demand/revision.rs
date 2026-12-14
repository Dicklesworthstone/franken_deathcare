//! Exact net-revision baseline (BD-045, plan §14.3 and D.13).
//!
//! At each adjacent lag, paired source counts identify a minimal net split:
//! additions = max(to - from, 0), removals = max(from - to, 0). We fit each
//! component per starting count, then project C_next = C + N_plus - N_minus.
//! Removals are bounded by C; the signed net change is never an incidence count.
//!
//! These are empirical net movements, not identified gross late reports,
//! correction causes, calibrated forecasts or predictive intervals. Applying
//! historical component rates to another cohort is a modelling assumption.
//! Callers must authenticate and partition source, basis, measure, support,
//! exposure vintage and lag calendar. The archive adapters do that preparation;
//! this general count kernel neither imports evidence nor authorizes release.

use fdcare_core::ids::Digest32;
use fdcare_core::lift::hash::Blake3;
use fdcare_core::units::ExactRational;

use super::chain_ladder::{
    ChainLadderError, DevelopmentFactor, PreparedTriangle, ProjectionUnavailable, TriangleRow,
    latest_observed, prepare_triangle,
};

/// Versioned identity of this uncalibrated, net-only empirical construction.
pub const REVISION_BASELINE_ALGORITHM: &str = "fdcare.net-revision-baseline/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevisionRateEstimate {
    Estimated {
        /// Nonnegative net additions per paired starting count.
        additions: ExactRational,
        /// Net removals per paired starting count, in the closed interval [0, 1].
        removals: ExactRational,
    },
    InsufficientData,
    ZeroDenominator,
}

/// Paired totals and separately fitted components for lag -> lag + 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionDevelopmentFactor {
    pub lag: usize,
    pub observed_pairs: usize,
    pub starting_count: u128,
    pub additions: u128,
    pub removals: u128,
    pub estimate: RevisionRateEstimate,
}

/// An exact model step, not a replacement for either original source observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionProjectionStep {
    pub lag: usize,
    pub starting: ExactRational,
    pub added: ExactRational,
    pub removed: ExactRational,
    pub projected: ExactRational,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RevisionProjection {
    Estimated {
        observed_at_lag: usize,
        observed: u64,
        ultimate: ExactRational,
        /// May be negative. It is a revision of the starting observation, not
        /// negative deaths, negative incidence, or an observed source correction.
        net_change: ExactRational,
        steps: Vec<RevisionProjectionStep>,
    },
    Unavailable(ProjectionUnavailable),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionRowProjection {
    pub cell: String,
    pub projection: RevisionProjection,
}

/// Factors preserve all lag positions and rows are sorted by cohort ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RevisionBaseline {
    pub lag_count: usize,
    pub factors: Vec<RevisionDevelopmentFactor>,
    pub rows: Vec<RevisionRowProjection>,
}

impl RevisionBaseline {
    /// Canonical computation-result identity, including all fitted totals,
    /// component rates, explicit unavailable reasons and projection steps.
    /// Archive identities additionally bind the authenticated input timelines
    /// and rights. This digest is not an independent correctness attestation.
    /// Streaming avoids allocating a second copy of the bounded step trace.
    #[must_use]
    pub fn digest(&self) -> Digest32 {
        let mut hash = Blake3::new();
        hash.update(b"fdcare:revision-baseline-result:v1\0");
        text(&mut hash, REVISION_BASELINE_ALGORITHM);
        size(&mut hash, self.lag_count);
        size(&mut hash, self.factors.len());
        for factor in &self.factors {
            size(&mut hash, factor.lag);
            size(&mut hash, factor.observed_pairs);
            hash.update(&factor.starting_count.to_le_bytes());
            hash.update(&factor.additions.to_le_bytes());
            hash.update(&factor.removals.to_le_bytes());
            match factor.estimate {
                RevisionRateEstimate::Estimated {
                    additions,
                    removals,
                } => {
                    hash.update(&[0]);
                    rational(&mut hash, additions);
                    rational(&mut hash, removals);
                }
                RevisionRateEstimate::InsufficientData => hash.update(&[1]),
                RevisionRateEstimate::ZeroDenominator => hash.update(&[2]),
            }
        }
        size(&mut hash, self.rows.len());
        for row in &self.rows {
            text(&mut hash, &row.cell);
            match &row.projection {
                RevisionProjection::Estimated {
                    observed_at_lag,
                    observed,
                    ultimate,
                    net_change,
                    steps,
                } => {
                    hash.update(&[0]);
                    size(&mut hash, *observed_at_lag);
                    hash.update(&observed.to_le_bytes());
                    rational(&mut hash, *ultimate);
                    rational(&mut hash, *net_change);
                    size(&mut hash, steps.len());
                    for step in steps {
                        size(&mut hash, step.lag);
                        for value in [step.starting, step.added, step.removed, step.projected] {
                            rational(&mut hash, value);
                        }
                    }
                }
                RevisionProjection::Unavailable(reason) => {
                    hash.update(&[1]);
                    match *reason {
                        ProjectionUnavailable::NoObservedCell => hash.update(&[0]),
                        ProjectionUnavailable::SuppressedLatest { lag } => {
                            hash.update(&[1]);
                            size(&mut hash, lag);
                        }
                        ProjectionUnavailable::ShutdownLatest { lag } => {
                            hash.update(&[2]);
                            size(&mut hash, lag);
                        }
                        ProjectionUnavailable::InsufficientFactor { lag } => {
                            hash.update(&[3]);
                            size(&mut hash, lag);
                        }
                        ProjectionUnavailable::ZeroDenominator { lag } => {
                            hash.update(&[4]);
                            size(&mut hash, lag);
                        }
                    }
                }
            }
        }
        Digest32::from_bytes(hash.finalize().0)
    }
}

/// Fit additions and bounded removals independently on adjacent observed pairs.
///
/// Uses the additions baseline's input limits, validation and paired statistics,
/// without computing its projections. Missing lags remain in place; every rate
/// in a projected suffix must be estimable. A newer suppressed or shutdown cell
/// blocks fallback. A complete final-lag observation needs no fitted rate.
/// The number of emitted steps cannot exceed the validated triangle rectangle.
///
/// Refuses malformed or duplicate support and oversized input (723), invalid
/// suppressed intervals (255), or unrepresentable exact arithmetic (107).
/// No rounding, clipping, point imputation or release decision occurs here.
pub fn fit_revision_baseline(rows: &[TriangleRow]) -> Result<RevisionBaseline, ChainLadderError> {
    let PreparedTriangle {
        lag_count,
        ordered,
        factors,
    } = prepare_triangle(rows)?;
    let factors = factors
        .into_iter()
        .map(fit_components)
        .collect::<Result<Vec<_>, _>>()?;
    let rows = ordered
        .into_iter()
        .map(|row| {
            Ok(RevisionRowProjection {
                cell: row.cell.clone(),
                projection: project(row, &factors)?,
            })
        })
        .collect::<Result<Vec<_>, ChainLadderError>>()?;
    Ok(RevisionBaseline {
        lag_count,
        factors,
        rows,
    })
}

fn fit_components(
    factor: DevelopmentFactor,
) -> Result<RevisionDevelopmentFactor, ChainLadderError> {
    let estimate = if factor.observed_pairs == 0 {
        RevisionRateEstimate::InsufficientData
    } else if factor.starting_count == 0 {
        RevisionRateEstimate::ZeroDenominator
    } else {
        // Paired net removals are individually <= their starting counts, so
        // summing them preserves the bound without clipping an estimated rate.
        debug_assert!(factor.removals <= factor.starting_count);
        RevisionRateEstimate::Estimated {
            additions: ratio(factor.additions, factor.starting_count)?,
            removals: ratio(factor.removals, factor.starting_count)?,
        }
    };
    Ok(RevisionDevelopmentFactor {
        lag: factor.lag,
        observed_pairs: factor.observed_pairs,
        starting_count: factor.starting_count,
        additions: factor.additions,
        removals: factor.removals,
        estimate,
    })
}

fn project(
    row: &TriangleRow,
    factors: &[RevisionDevelopmentFactor],
) -> Result<RevisionProjection, ChainLadderError> {
    let (lag, observed) = match latest_observed(row) {
        Ok(observation) => observation,
        Err(reason) => return Ok(RevisionProjection::Unavailable(reason)),
    };
    // Diagnose the whole suffix before arithmetic, allocation or partial output.
    for factor in factors.iter().skip(lag) {
        let reason = match factor.estimate {
            RevisionRateEstimate::Estimated { .. } => continue,
            RevisionRateEstimate::InsufficientData => {
                ProjectionUnavailable::InsufficientFactor { lag: factor.lag }
            }
            RevisionRateEstimate::ZeroDenominator => {
                ProjectionUnavailable::ZeroDenominator { lag: factor.lag }
            }
        };
        return Ok(RevisionProjection::Unavailable(reason));
    }
    let start = ExactRational::from_int(i128::from(observed));
    let mut current = start;
    let mut steps = Vec::with_capacity(factors.len().saturating_sub(lag));
    for factor in factors.iter().skip(lag) {
        let RevisionRateEstimate::Estimated {
            additions,
            removals,
        } = factor.estimate
        else {
            unreachable!("the complete projected suffix was checked above");
        };
        let added = current.checked_mul(additions).map_err(|_| overflow())?;
        let removed = current.checked_mul(removals).map_err(|_| overflow())?;
        // Evaluate C + N_plus - N_minus after balancing the shared denominator.
        // Adding or subtracting separately can overflow i128 unnecessarily even
        // when every output is representable (for example a = r = 1/2).
        // This preserves the separate components; it never replaces the
        // additions-only chain-ladder factor with a declining factor.
        let next_total = factor
            .starting_count
            .checked_sub(factor.removals)
            .and_then(|remaining| remaining.checked_add(factor.additions))
            .ok_or_else(overflow)?;
        let projected = current
            .checked_mul(ratio(next_total, factor.starting_count)?)
            .map_err(|_| overflow())?;
        debug_assert!(removed.num() >= 0 && !removed.exact_cmp(current).is_gt());
        debug_assert!(projected.num() >= 0);
        steps.push(RevisionProjectionStep {
            lag: factor.lag,
            starting: current,
            added,
            removed,
            projected,
        });
        current = projected;
    }
    let net_change = difference_from_count(current, observed)?;
    Ok(RevisionProjection::Estimated {
        observed_at_lag: lag,
        observed,
        ultimate: current,
        net_change,
        steps,
    })
}

// Subtract an observed u64 count from a nonnegative reduced model estimate.
// Signed cross multiplication can overflow before a representable cancellation
// (for example 1/2^126 - 2). Unsigned arithmetic covers that intermediate range.
// gcd(n - count*d, d) = gcd(n,d) = 1, so an out-of-range final numerator cannot
// be rescued by reduction. If count*d exceeds u128, the difference cannot fit
// i128 either, because n is at most i128::MAX.
fn difference_from_count(
    value: ExactRational,
    count: u64,
) -> Result<ExactRational, ChainLadderError> {
    let numerator = u128::try_from(value.num()).map_err(|_| overflow())?;
    let denominator = u128::try_from(value.den()).map_err(|_| overflow())?;
    let scaled = u128::from(count)
        .checked_mul(denominator)
        .ok_or_else(overflow)?;
    let difference = if numerator >= scaled {
        i128::try_from(numerator - scaled).map_err(|_| overflow())?
    } else {
        let magnitude = scaled - numerator;
        if magnitude == (1_u128 << 127) {
            i128::MIN
        } else {
            -i128::try_from(magnitude).map_err(|_| overflow())?
        }
    };
    ExactRational::new(difference, value.den()).map_err(|_| overflow())
}

fn ratio(numerator: u128, denominator: u128) -> Result<ExactRational, ChainLadderError> {
    ExactRational::new(
        i128::try_from(numerator).map_err(|_| overflow())?,
        i128::try_from(denominator).map_err(|_| overflow())?,
    )
    .map_err(|_| overflow())
}

const fn overflow() -> ChainLadderError {
    ChainLadderError::new(
        107,
        "exact revision-baseline arithmetic exceeds its supported range",
    )
}

fn size(hash: &mut Blake3, value: usize) {
    hash.update(&(value as u64).to_le_bytes());
}

fn text(hash: &mut Blake3, value: &str) {
    size(hash, value.len());
    hash.update(value.as_bytes());
}

fn rational(hash: &mut Blake3, value: ExactRational) {
    hash.update(&value.num().to_le_bytes());
    hash.update(&value.den().to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_change_accepts_the_exact_negative_i128_boundary() {
        let denominator = (1_i128 << 126) + 1;
        let value = ExactRational::new(2, denominator).unwrap();
        assert_eq!(
            difference_from_count(value, 2).unwrap(),
            ExactRational::new(i128::MIN, denominator).unwrap(),
        );
    }

    #[test]
    fn signed_change_refuses_only_unrepresentable_final_values() {
        let value = ExactRational::new(1, i128::MAX).unwrap();
        assert_eq!(difference_from_count(value, 2).unwrap_err().code(), 107);
        assert_eq!(
            difference_from_count(value, u64::MAX).unwrap_err().code(),
            107
        );
        assert_eq!(difference_from_count(value, 0).unwrap(), value);
    }
}
