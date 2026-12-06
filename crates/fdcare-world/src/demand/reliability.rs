//! Source-edition reliability and the separate conservative program floor.
//!
//! Confidence limits are supplied by the interpreted source record. This module
//! evaluates them with integer arithmetic; it does not fit or manufacture CIs,
//! replace `RateCell`, or authorize publication.

use std::fmt;

use fdcare_core::count::{CountCell, CountLane};
use fdcare_core::ids::Digest32;
use fdcare_core::rights::{
    CellStatus, CodingVersion, NotShownReason, RateCell, ReliabilityRule, SourceEditionId,
    WonderCell,
};

pub const PROGRAM_MIN_DEATHS: u32 = 20;
const MAX_CONTEXT_FIELD_BYTES: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReliabilityError {
    code: u16,
    reason: &'static str,
}

impl ReliabilityError {
    const fn new(code: u16, reason: &'static str) -> Self {
        Self { code, reason }
    }

    #[must_use]
    pub const fn code(self) -> u16 {
        self.code
    }

    #[must_use]
    pub const fn exit_code(self) -> u8 {
        if self.code == 255 { 7 } else { 3 }
    }

    #[must_use]
    pub const fn reason(self) -> &'static str {
        self.reason
    }
}

impl fmt::Display for ReliabilityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FDCARE-REF-{}: {}", self.code, self.reason)
    }
}

impl std::error::Error for ReliabilityError {}

/// A source's all-age and infant rules are distinct input contexts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MortalityMeasure {
    AllAge,
    Infant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReliabilityState {
    Reliable,
    Unreliable,
    NotAssessable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReliabilityTag {
    pub measure: MortalityMeasure,
    pub source_rule: ReliabilityRule,
    pub source_state: ReliabilityState,
    /// This is a program publication policy, never attributed to the source.
    pub program_rule: ReliabilityRule,
    pub program_state: ReliabilityState,
}

/// Interpreted source rules supplied with the exact database/help-page edition.
///
/// Neither a calendar date nor the all-age rule supplies an absent infant rule.
/// This context is not proof of publisher origin: authenticating the source
/// capture and its interpretation remains the caller's crossing responsibility.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditionReliabilityRules {
    pub edition: SourceEditionId,
    pub all_age: Option<ReliabilityRule>,
    pub infant: Option<ReliabilityRule>,
}

/// Reliability of one immutable interpreted cell, retaining its edition and
/// exposure instead of returning an unbound source verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellReliability {
    cell: Digest32,
    vintage: Digest32,
    edition: SourceEditionId,
    population_vintage: String,
    tag: ReliabilityTag,
    digest: Digest32,
}

impl CellReliability {
    #[must_use]
    pub const fn cell(&self) -> Digest32 {
        self.cell
    }

    #[must_use]
    pub const fn vintage(&self) -> Digest32 {
        self.vintage
    }

    #[must_use]
    pub const fn edition(&self) -> &SourceEditionId {
        &self.edition
    }

    #[must_use]
    pub fn population_vintage(&self) -> &str {
        &self.population_vintage
    }

    #[must_use]
    pub const fn tag(&self) -> &ReliabilityTag {
        &self.tag
    }

    /// Computation identity, not publisher authentication or release permission.
    /// It binds the complete cell, selected measure, source rule and program rule.
    #[must_use]
    pub const fn digest(&self) -> Digest32 {
        self.digest
    }
}

/// Assess an already interpreted WONDER cell under its own edition's rule.
///
/// This does not parse native publisher files, infer rules from retrieval dates,
/// or infer rate metadata from the aggregate FMT-VINTAGE-1 profile. Historical
/// cells must be supplied with their historical rules. The returned identity
/// retains population vintage, source suppression support, coding, reporting
/// lag, status and revision through the complete cell digest. Publication and
/// cross-vintage suppression protection remain separate release obligations.
pub fn assess_wonder_cell(
    cell: &WonderCell,
    measure: MortalityMeasure,
    rules: &EditionReliabilityRules,
) -> Result<CellReliability, ReliabilityError> {
    for field in [
        &cell.edition.source,
        &cell.edition.edition,
        &rules.edition.source,
        &rules.edition.edition,
    ] {
        if !valid_context_field(field) {
            return Err(ReliabilityError::new(728, "source reliability edition is unnamed or oversized"));
        }
    }
    if cell.edition != rules.edition {
        return Err(ReliabilityError::new(271, "cell and reliability rule name different editions"));
    }
    if !valid_context_field(&cell.pop_vintage) {
        return Err(ReliabilityError::new(726, "population vintage is unnamed or oversized"));
    }
    for field in [&cell.key.geo, &cell.key.period, &cell.key.stratum] {
        if !valid_context_field(field) {
            return Err(ReliabilityError::new(271, "interpreted cell support is unnamed or oversized"));
        }
    }
    for reason in [
        match &cell.status { CellStatus::NotShown(reason) => Some(reason), _ => None },
        match &cell.rate { RateCell::NotShown(reason) => Some(reason), _ => None },
    ].into_iter().flatten() {
        if let NotShownReason::Other(value) = reason
            && !valid_context_field(value)
        {
            return Err(ReliabilityError::new(271, "source withholding reason is unnamed or oversized"));
        }
    }
    if let CodingVersion::Other(value) = &cell.coding
        && !valid_context_field(value)
    {
        return Err(ReliabilityError::new(271, "source coding version is unnamed or oversized"));
    }
    let source_rule = match measure {
        MortalityMeasure::AllAge => rules.all_age,
        MortalityMeasure::Infant => rules.infant,
    }.ok_or_else(|| ReliabilityError::new(728, "source edition has no rule for this measure"))?;
    cell.count.validate_wonder_release().map_err(|_| {
        ReliabilityError::new(255, "interpreted WONDER cell violates count suppression")
    })?;
    match cell.count {
        CountCell::Suppressed { lo, hi } => {
            if (lo, hi) != (0, 9)
                || !matches!(&cell.status,
                    CellStatus::SuppressedBySource
                        | CellStatus::NotShown(NotShownReason::Suppressed)
                        | CellStatus::Withdrawn)
            {
                return Err(ReliabilityError::new(255, "suppressed WONDER count lacks its protected status"));
            }
            let (source_lo, source_hi) = cell.source_support.ok_or_else(|| {
                ReliabilityError::new(271, "suppressed cell has no source-edition support")
            })?;
            if source_lo > source_hi || source_lo < lo || source_hi > hi {
                return Err(ReliabilityError::new(271, "source suppression support lies outside the program interval"));
            }
        }
        _ if cell.source_support.is_some() => {
            return Err(ReliabilityError::new(271, "an unprotected count carries suppression support"));
        }
        _ => {}
    }
    let count = match &cell.status {
        CellStatus::Released => match cell.count {
            CountCell::Observed(_) => Some(cell.count),
            _ => return Err(ReliabilityError::new(255, "released status lacks an exact released count")),
        },
        CellStatus::SuppressedBySource | CellStatus::NotShown(NotShownReason::Suppressed) => {
            if !matches!(cell.count, CountCell::Suppressed { .. }) {
                return Err(ReliabilityError::new(255, "protected status carries an unprotected count"));
            }
            None
        }
        CellStatus::NotShown(_) | CellStatus::Withdrawn => None,
    };
    if count.is_none() && matches!(&cell.rate, RateCell::Released { .. }) {
        return Err(ReliabilityError::new(255, "a withheld or withdrawn count cannot carry a numeric rate"));
    }
    let unavailable = RateCell::NotShown(NotShownReason::Unavailable);
    let rate = if matches!(&cell.status, CellStatus::Withdrawn) {
        &unavailable
    } else {
        &cell.rate
    };
    let tag = assess_reliability(measure, source_rule, count, rate)?;
    let cell_digest = cell.digest();
    let mut bytes = b"fdcare:demand-cell-reliability:v1\0".to_vec();
    bytes.extend_from_slice(cell_digest.as_bytes());
    bytes.push(match measure { MortalityMeasure::AllAge => 0, MortalityMeasure::Infant => 1 });
    source_rule.encode_canonical(&mut bytes);
    tag.program_rule.encode_canonical(&mut bytes);
    Ok(CellReliability {
        cell: cell_digest,
        vintage: cell.vintage,
        edition: cell.edition.clone(),
        population_vintage: cell.pop_vintage.clone(),
        tag,
        digest: Digest32::blake3(&bytes),
    })
}

fn valid_context_field(value: &str) -> bool {
    value.len() <= MAX_CONTEXT_FIELD_BYTES && !value.trim().is_empty()
}

/// Evaluate the rule recorded at this source edition and the program's own floor.
///
/// The source rule is required; a missing or withheld rate is never reconstructed
/// from a count. A numeric rate beside a protected/missing count refuses 255.
/// For a relative-width rule, `(hi - lo) * 100 <= value * pct` is evaluated
/// exactly in i128; a zero rate has no defined relative width.
pub fn assess_reliability(
    measure: MortalityMeasure,
    source_rule: ReliabilityRule,
    count: Option<CountCell>,
    rate: &RateCell,
) -> Result<ReliabilityTag, ReliabilityError> {
    match source_rule {
        ReliabilityRule::MinDeaths(0) | ReliabilityRule::MaxRelativeCiWidth { pct: 0 } => {
            return Err(ReliabilityError::new(728, "source reliability rule is not a positive threshold"));
        }
        _ => {}
    }
    if let Some(cell) = &count {
        cell.validate_for_lane(CountLane::General).map_err(|_| {
            ReliabilityError::new(255, "reliability input contains an invalid protected interval")
        })?;
    }
    let observed = match count {
        Some(CountCell::Observed(value)) => Some(value),
        _ => None,
    };
    let program_state = observed.map_or(ReliabilityState::NotAssessable, |value| {
        if value < u64::from(PROGRAM_MIN_DEATHS) {
            ReliabilityState::Unreliable
        } else {
            ReliabilityState::Reliable
        }
    });
    let source_state = match rate {
        RateCell::UnreliableBySource | RateCell::NotShown(NotShownReason::Unreliable) => {
            ReliabilityState::Unreliable
        }
        RateCell::NotShown(_) => ReliabilityState::NotAssessable,
        RateCell::Released { value_per_100k_micros, ci95_lo_micros, ci95_hi_micros } => {
            let observed = observed.ok_or_else(|| {
                ReliabilityError::new(255, "a numeric rate cannot accompany a protected or missing count")
            })?;
            if *ci95_lo_micros < 0
                || ci95_lo_micros > value_per_100k_micros
                || value_per_100k_micros > ci95_hi_micros
            {
                return Err(ReliabilityError::new(271, "source rate or confidence interval is malformed"));
            }
            match source_rule {
                ReliabilityRule::MinDeaths(minimum) => {
                    state(observed >= u64::from(minimum))
                }
                ReliabilityRule::MaxRelativeCiWidth { pct } => {
                    if *value_per_100k_micros == 0 {
                        ReliabilityState::NotAssessable
                    } else {
                        let width = i128::from(*ci95_hi_micros) - i128::from(*ci95_lo_micros);
                        state(width * 100 <= i128::from(*value_per_100k_micros) * i128::from(pct))
                    }
                }
            }
        }
    };
    Ok(ReliabilityTag {
        measure,
        source_rule,
        source_state,
        program_rule: ReliabilityRule::MinDeaths(PROGRAM_MIN_DEATHS),
        program_state,
    })
}

const fn state(reliable: bool) -> ReliabilityState {
    if reliable { ReliabilityState::Reliable } else { ReliabilityState::Unreliable }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(value: i64, lo: i64, hi: i64) -> RateCell {
        RateCell::Released {
            value_per_100k_micros: value,
            ci95_lo_micros: lo,
            ci95_hi_micros: hi,
        }
    }

    #[test]
    fn supplied_ci_fixtures_keep_source_rule_separate_from_program_floor() {
        for (count, lo, hi, source, program) in [
            (7, 2_814, 14_423, ReliabilityState::Unreliable, ReliabilityState::Unreliable),
            (8, 3_454, 15_763, ReliabilityState::Reliable, ReliabilityState::Unreliable),
            (20, 12_217, 30_888, ReliabilityState::Reliable, ReliabilityState::Reliable),
        ] {
            let tag = assess_reliability(
                MortalityMeasure::AllAge,
                ReliabilityRule::MaxRelativeCiWidth { pct: 160 },
                Some(CountCell::Observed(count)),
                &rate(count as i64 * 1_000, lo, hi),
            ).unwrap();
            assert_eq!(tag.source_state, source);
            assert_eq!(tag.program_state, program);
            assert_eq!(tag.program_rule, ReliabilityRule::MinDeaths(20));
        }
        let older = assess_reliability(
            MortalityMeasure::AllAge, ReliabilityRule::MinDeaths(20),
            Some(CountCell::Observed(8)), &rate(8_000, 3_454, 15_763),
        ).unwrap();
        assert_eq!(older.source_state, ReliabilityState::Unreliable);
        let infant = assess_reliability(
            MortalityMeasure::Infant, ReliabilityRule::MinDeaths(10),
            Some(CountCell::Observed(12)), &rate(12_000, 6_000, 20_000),
        ).unwrap();
        assert_eq!(infant.measure, MortalityMeasure::Infant);
        assert_eq!(infant.source_state, ReliabilityState::Reliable);
        assert_eq!(infant.program_state, ReliabilityState::Unreliable);
    }

    #[test]
    fn protected_and_missing_rates_cannot_acquire_numbers() {
        for count in [None, Some(CountCell::wonder_suppressed()), Some(CountCell::MissingShutdown)] {
            assert_eq!(assess_reliability(
                MortalityMeasure::AllAge, ReliabilityRule::MinDeaths(20), count,
                &rate(20_000, 12_217, 30_888),
            ).unwrap_err().code(), 255);
            let tag = assess_reliability(
                MortalityMeasure::AllAge, ReliabilityRule::MinDeaths(20), count,
                &RateCell::NotShown(NotShownReason::Suppressed),
            ).unwrap();
            assert_eq!(tag.source_state, ReliabilityState::NotAssessable);
            assert_eq!(tag.program_state, ReliabilityState::NotAssessable);
        }
    }

    #[test]
    fn relative_width_is_exact_at_boundary_and_zero_is_not_divided() {
        let observed = Some(CountCell::Observed(20));
        for (hi, expected) in [(260, ReliabilityState::Reliable), (261, ReliabilityState::Unreliable)] {
            let tag = assess_reliability(
                MortalityMeasure::AllAge, ReliabilityRule::MaxRelativeCiWidth { pct: 160 },
                observed, &rate(100, 100, hi),
            ).unwrap();
            assert_eq!(tag.source_state, expected);
        }
        let zero = assess_reliability(
            MortalityMeasure::AllAge, ReliabilityRule::MaxRelativeCiWidth { pct: 160 },
            Some(CountCell::Observed(0)), &rate(0, 0, 1),
        ).unwrap();
        assert_eq!(zero.source_state, ReliabilityState::NotAssessable);
        assert_eq!(zero.program_state, ReliabilityState::Unreliable);
        assert_eq!(assess_reliability(
            MortalityMeasure::AllAge, ReliabilityRule::MinDeaths(20), observed,
            &rate(10, 11, 12),
        ).unwrap_err().code(), 271);
    }
}
