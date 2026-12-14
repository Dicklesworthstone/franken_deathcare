//! Exact additions-only reporting development (BD-045, plan §14.3 and D.13).
//!
//! This is a scheduling baseline, not a calibrated forecast, a count observation,
//! or a publication path. Factors and estimates are internal model results, never
//! a release view. The caller must first partition authenticated vintage rows by
//! compatible source, basis, measure, support, exposure vintage, and lag calendar.
//! A lag is a position in that declared calendar; missing positions never move.
//!
//! For each adjacent observed pair (from, to), the net-only revision is split
//! into added = max(to - from, 0) and removed = max(from - to, 0). This is a
//! derived decomposition, not evidence about gross source movements. The
//! additions factor is sum(from + added) / sum(from): removals are retained
//! separately and can never manufacture a factor below one. No correction model
//! or gross additions/removals model is implied by this baseline.

use std::fmt;

use fdcare_core::count::{CountCell, CountLane};
use fdcare_core::units::ExactRational;

/// Limits apply before sorting or allocating derived structures. The rectangle
/// limit also bounds projection work for highly ragged inputs.
pub const MAX_CHAIN_LADDER_ROWS: usize = 100_000;
pub const MAX_CHAIN_LADDER_LAGS: usize = 1_024;
pub const MAX_CHAIN_LADDER_CELLS: usize = 1_000_000;
pub const MAX_CHAIN_LADDER_CELL_ID_BYTES: usize = 1_024;

/// Static diagnostics never echo source contents or count values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainLadderError {
    code: u16,
    reason: &'static str,
}

impl ChainLadderError {
    pub(super) const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn reason(self) -> &'static str {
        self.reason
    }
}

impl fmt::Display for ChainLadderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for ChainLadderError {}

/// One reporting cohort at explicit development-lag positions.
///
/// None is an unavailable snapshot, not zero or a statistical-agency shutdown.
/// A shorter row has no observations at subsequent lags. Suppressed cells retain
/// their intervals and are never used as points in fitting or projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriangleRow {
    pub cell: String,
    pub counts: Vec<Option<CountCell>>,
}

/// Absence of a fitted factor is distinct from the neutral factor one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactorEstimate {
    Estimated(ExactRational),
    /// No row is observed at both adjacent lags.
    InsufficientData,
    /// Paired observations exist, but all starting counts are zero.
    ZeroDenominator,
}

/// Fitted transition from lag to lag + 1 with an auditable revision split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DevelopmentFactor {
    pub lag: usize,
    pub observed_pairs: usize,
    pub starting_count: u128,
    pub additions: u128,
    pub removals: u128,
    pub estimate: FactorEstimate,
}

/// A projection can be unavailable without invalidating other triangle rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionUnavailable {
    NoObservedCell,
    SuppressedLatest { lag: usize },
    ShutdownLatest { lag: usize },
    InsufficientFactor { lag: usize },
    ZeroDenominator { lag: usize },
}

/// Exact model quantities stay separate from observed or protected count cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdditionsProjection {
    Estimated {
        /// Most recent non-missing lag; a trailing missing snapshot is not filled.
        observed_at_lag: usize,
        observed: u64,
        ultimate: ExactRational,
        additional: ExactRational,
    },
    Unavailable(ProjectionUnavailable),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowProjection {
    pub cell: String,
    pub projection: AdditionsProjection,
}

/// Factors retain every lag position; projections are sorted by cell ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainLadder {
    pub lag_count: usize,
    pub factors: Vec<DevelopmentFactor>,
    pub rows: Vec<RowProjection>,
}

/// Fit a deterministic additions baseline using only adjacent observed pairs.
///
/// Trailing missing snapshots permit an estimate from the most recent known
/// observation, whose lag is explicit in the result. A more recent suppressed
/// or shutdown cell blocks that estimate: the kernel never falls back through
/// protection or imputes a suppressed point. An interior missing slot blocks
/// both adjoining pairs, but does not discard other observations in the row.
/// Every factor needed for a projection must be estimable; missing factors are
/// never replaced by one. A row already at the final lag needs no factors.
///
/// Refuses malformed/duplicate row support or excessive inputs (723), invalid
/// suppressed intervals (255), and exact arithmetic overflow (107). The caller
/// retains and applies source-specific suppression and release rules; this
/// kernel accepts general count cells and does not authorize publication.
pub fn fit_additions_baseline(rows: &[TriangleRow]) -> Result<ChainLadder, ChainLadderError> {
    let PreparedTriangle {
        lag_count,
        ordered,
        factors,
    } = prepare_triangle(rows)?;
    let projections = ordered
        .into_iter()
        .map(|row| {
            Ok(RowProjection {
                cell: row.cell.clone(),
                projection: project_row(row, &factors)?,
            })
        })
        .collect::<Result<Vec<_>, ChainLadderError>>()?;
    Ok(ChainLadder {
        lag_count,
        factors,
        rows: projections,
    })
}

/// Shared validation and adjacent-pair statistics. Projection is deliberately
/// separate: an additions-only product can overflow even when the revision
/// model's bounded removals keep every projected count representable.
pub(super) struct PreparedTriangle<'a> {
    pub lag_count: usize,
    pub ordered: Vec<&'a TriangleRow>,
    pub factors: Vec<DevelopmentFactor>,
}

pub(super) fn prepare_triangle(
    rows: &[TriangleRow],
) -> Result<PreparedTriangle<'_>, ChainLadderError> {
    let lag_count = validate_input(rows)?;
    let mut ordered: Vec<_> = rows.iter().collect();
    ordered.sort_unstable_by(|left, right| left.cell.cmp(&right.cell));
    if ordered.windows(2).any(|pair| pair[0].cell == pair[1].cell) {
        return Err(ChainLadderError::new(723, "duplicate reporting-cohort ID"));
    }

    let mut factors = Vec::with_capacity(lag_count - 1);
    for lag in 0..lag_count - 1 {
        let mut factor = DevelopmentFactor {
            lag,
            observed_pairs: 0,
            starting_count: 0,
            additions: 0,
            removals: 0,
            estimate: FactorEstimate::InsufficientData,
        };
        for row in &ordered {
            let (Some(Some(CountCell::Observed(from))), Some(Some(CountCell::Observed(to)))) =
                (row.counts.get(lag), row.counts.get(lag + 1))
            else {
                continue;
            };
            factor.observed_pairs += 1;
            factor.starting_count = checked_sum(factor.starting_count, u128::from(*from))?;
            if to >= from {
                factor.additions = checked_sum(factor.additions, u128::from(*to - *from))?;
            } else {
                // Both operands are unsigned, and this branch proves the bound.
                // The removal is at most from; no negative lag count exists.
                factor.removals = checked_sum(factor.removals, u128::from(*from - *to))?;
            }
        }
        factor.estimate = if factor.observed_pairs == 0 {
            FactorEstimate::InsufficientData
        } else if factor.starting_count == 0 {
            FactorEstimate::ZeroDenominator
        } else {
            let numerator = checked_sum(factor.starting_count, factor.additions)?;
            let numerator = i128::try_from(numerator).map_err(|_| arithmetic_overflow())?;
            let denominator =
                i128::try_from(factor.starting_count).map_err(|_| arithmetic_overflow())?;
            FactorEstimate::Estimated(
                ExactRational::new(numerator, denominator).map_err(|_| arithmetic_overflow())?,
            )
        };
        factors.push(factor);
    }

    Ok(PreparedTriangle {
        lag_count,
        ordered,
        factors,
    })
}

fn validate_input(rows: &[TriangleRow]) -> Result<usize, ChainLadderError> {
    if rows.is_empty() || rows.len() > MAX_CHAIN_LADDER_ROWS {
        return Err(ChainLadderError::new(
            723,
            "reporting-cohort count is out of bounds",
        ));
    }
    let mut lag_count = 0;
    for row in rows {
        if row.cell.is_empty()
            || row.cell.len() > MAX_CHAIN_LADDER_CELL_ID_BYTES
            || row.cell.trim() != row.cell
            || row.cell.chars().any(char::is_control)
        {
            return Err(ChainLadderError::new(723, "invalid reporting-cohort ID"));
        }
        if row.counts.is_empty() || row.counts.len() > MAX_CHAIN_LADDER_LAGS {
            return Err(ChainLadderError::new(
                723,
                "reporting-lag count is out of bounds",
            ));
        }
        lag_count = lag_count.max(row.counts.len());
    }
    if rows
        .len()
        .checked_mul(lag_count)
        .is_none_or(|cells| cells > MAX_CHAIN_LADDER_CELLS)
    {
        return Err(ChainLadderError::new(
            723,
            "reporting-triangle rectangle is too large",
        ));
    }
    for row in rows {
        for cell in row.counts.iter().flatten() {
            cell.validate_for_lane(CountLane::General).map_err(|_| {
                ChainLadderError::new(255, "invalid suppressed interval in reporting triangle")
            })?;
        }
    }
    Ok(lag_count)
}

fn project_row(
    row: &TriangleRow,
    factors: &[DevelopmentFactor],
) -> Result<AdditionsProjection, ChainLadderError> {
    let (lag, observed) = match latest_observed(row) {
        Ok(observation) => observation,
        Err(reason) => return Ok(AdditionsProjection::Unavailable(reason)),
    };

    // Establish estimability before multiplying: an incomplete suffix is missing
    // evidence, not an arithmetic failure in a partial, unreportable projection.
    for factor in factors.iter().skip(lag) {
        match factor.estimate {
            FactorEstimate::Estimated(_) => {}
            FactorEstimate::InsufficientData => {
                return Ok(AdditionsProjection::Unavailable(
                    ProjectionUnavailable::InsufficientFactor { lag: factor.lag },
                ));
            }
            FactorEstimate::ZeroDenominator => {
                return Ok(AdditionsProjection::Unavailable(
                    ProjectionUnavailable::ZeroDenominator { lag: factor.lag },
                ));
            }
        }
    }
    let start = ExactRational::from_int(i128::from(observed));
    let mut ultimate = start;
    for factor in factors.iter().skip(lag) {
        if let FactorEstimate::Estimated(ratio) = factor.estimate {
            ultimate = ultimate
                .checked_mul(ratio)
                .map_err(|_| arithmetic_overflow())?;
        }
    }
    let additional = ultimate
        .checked_sub(start)
        .map_err(|_| arithmetic_overflow())?;
    Ok(AdditionsProjection::Estimated {
        observed_at_lag: lag,
        observed,
        ultimate,
        additional,
    })
}

pub(super) fn latest_observed(row: &TriangleRow) -> Result<(usize, u64), ProjectionUnavailable> {
    let Some((lag, cell)) = row
        .counts
        .iter()
        .enumerate()
        .rev()
        .find_map(|(lag, cell)| cell.map(|cell| (lag, cell)))
    else {
        return Err(ProjectionUnavailable::NoObservedCell);
    };
    let observed = match cell {
        CountCell::Observed(value) => value,
        CountCell::Suppressed { .. } => {
            return Err(ProjectionUnavailable::SuppressedLatest { lag });
        }
        CountCell::MissingShutdown => {
            return Err(ProjectionUnavailable::ShutdownLatest { lag });
        }
    };

    Ok((lag, observed))
}

fn checked_sum(left: u128, right: u128) -> Result<u128, ChainLadderError> {
    left.checked_add(right).ok_or_else(arithmetic_overflow)
}

const fn arithmetic_overflow() -> ChainLadderError {
    ChainLadderError::new(
        107,
        "exact chain-ladder arithmetic exceeds its supported range",
    )
}
