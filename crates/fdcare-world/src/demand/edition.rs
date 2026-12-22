//! WONDER exports as interpreted cells, each bound to the database edition that published it
//! (plan §32.4, `ADR-DATA-09`, `INV-DATA-11`).
//!
//! The database changed which rates it flags, and may again. A cell therefore carries the rules in
//! force at its own data vintage; a later edition never relabels an earlier cell. The caller
//! supplies the table of editions: dates and rules come from the publisher's notes, never from the
//! numbers. A flag that the edition's rule could not have set refuses.

use std::collections::BTreeMap;

use fdcare_core::count::{CountCell, WONDER_SUPPRESSED_HI};
use fdcare_core::rights::native_wonder::{AgeScope, SourceCount, SourceRate, WonderRow};
use fdcare_core::rights::{
    CellKey, CellStatus, CodingVersion, NotShownReason, RateCell, ReliabilityRule, SourceEditionId,
    WonderCell,
};
use fdcare_core::time::CivilDate;

use super::release::ReleaseInputCell;
use super::{
    DemandError, DemandSource, EditionReliabilityRules, MortalityMeasure, NativeWonderSnapshot,
};
use crate::ops::queues::{OfferedLoad, poisson_cdf, poisson_upper_tail};

/// The exact (Garwood) 95% limits of a Poisson count, which the database uses for rates on fewer
/// than 100 deaths. A rate's limits are these divided by its population, so its relative width
/// depends on the count alone.
#[must_use]
pub fn garwood_limits(deaths: u32) -> (f64, f64) {
    const TAIL: f64 = 0.025;
    // Each tail moves one way as the mean grows: halve an interval that holds the crossing.
    let solve = |short_of: &dyn Fn(OfferedLoad) -> bool| {
        let (mut lo, mut hi) = (0.0, 2.0 * f64::from(deaths) + 10.0);
        for _ in 0..60 {
            let middle = (lo + hi) / 2.0;
            if OfferedLoad::new(middle).is_ok_and(short_of) {
                lo = middle;
            } else {
                hi = middle;
            }
        }
        lo
    };
    let lower = if deaths == 0 {
        0.0
    } else {
        solve(&|mean| poisson_upper_tail(mean, deaths).value() < TAIL)
    };
    (
        lower,
        solve(&|mean| poisson_cdf(mean, deaths).value() > TAIL),
    )
}

/// The fewest deaths on which a rule leaves a rate unflagged; `None` for a rule without a threshold.
#[must_use]
pub fn reliable_from(rule: ReliabilityRule) -> Option<u64> {
    match rule {
        ReliabilityRule::MinDeaths(0) | ReliabilityRule::MaxRelativeCiWidth { pct: 0 } => None,
        ReliabilityRule::MinDeaths(deaths) => Some(deaths.into()),
        ReliabilityRule::MaxRelativeCiWidth { pct } => (1..=99_u32)
            .find(|&deaths| {
                let (lo, hi) = garwood_limits(deaths);
                (hi - lo) * 100.0 <= f64::from(deaths) * f64::from(pct)
            })
            .map(u64::from)
            // From 100 deaths on the limits are 1.96 standard errors either side: a relative width
            // of 392% over the square root of the deaths.
            .or_else(|| Some((392 * 392_u64).div_ceil(u64::from(pct).pow(2)).max(100))),
    }
}

/// What one edition of the database says about its own rates and suppressed counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WonderEdition {
    pub id: SourceEditionId,
    /// The first data vintage published under these rules.
    pub effective_from: CivilDate,
    /// The counts it prints as `Suppressed`, inside the program's own 0 to 9.
    pub suppressed: (u64, u64),
    pub all_age: Option<ReliabilityRule>,
    pub infant: Option<ReliabilityRule>,
}

impl WonderEdition {
    fn threshold(&self, measure: MortalityMeasure) -> Result<u64, DemandError> {
        match measure {
            MortalityMeasure::AllAge => self.all_age,
            MortalityMeasure::Infant => self.infant,
        }
        .and_then(reliable_from)
        .ok_or(DemandError::new(
            728,
            "the edition states no reliability rule for this measure",
        ))
    }

    /// Refuse a verdict that this edition cannot have given: the program's own floor written into
    /// the source's cell, or a rate from another edition.
    pub fn check_verdict(
        &self,
        measure: MortalityMeasure,
        cell: &WonderCell,
    ) -> Result<(), DemandError> {
        if cell.edition != self.id {
            return Err(DemandError::new(
                271,
                "the cell was read under another edition",
            ));
        }
        let flagged = match &cell.rate {
            RateCell::Released { .. } => Some(false),
            RateCell::UnreliableBySource | RateCell::NotShown(NotShownReason::Unreliable) => {
                Some(true)
            }
            RateCell::NotShown(_) => None,
        };
        check_flag(self.threshold(measure)?, cell.count, flagged)
    }
}

/// A rate on no deaths has no relative width, so either verdict on one stands.
fn check_flag(from: u64, count: CountCell, flagged: Option<bool>) -> Result<(), DemandError> {
    match (count, flagged) {
        (CountCell::Observed(deaths), Some(flagged))
            if deaths > 0 && flagged != (deaths < from) =>
        {
            Err(DemandError::new(
                271,
                "a rate's reliability flag contradicts its edition's own rule",
            ))
        }
        _ => Ok(()),
    }
}

/// The editions of one source, oldest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WonderEditions(Vec<WonderEdition>);

/// Every cell of one export under the edition in force at its data vintage, by key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditionCells {
    pub edition: SourceEditionId,
    pub source: DemandSource,
    pub measure: MortalityMeasure,
    pub cells: Vec<ReleaseInputCell>,
}

impl WonderEditions {
    pub fn new(editions: Vec<WonderEdition>) -> Result<Self, DemandError> {
        let ordered = editions.windows(2).all(|pair| {
            pair[0].id.source == pair[1].id.source
                && pair[0].effective_from < pair[1].effective_from
        });
        let distinct = (1..editions.len())
            .all(|i| editions[..i].iter().all(|other| other.id != editions[i].id));
        let bounded = editions.iter().all(|edition| {
            let (lo, hi) = edition.suppressed;
            lo <= hi
                && hi <= WONDER_SUPPRESSED_HI
                && [edition.all_age, edition.infant]
                    .into_iter()
                    .flatten()
                    .all(|rule| reliable_from(rule).is_some())
        });
        if editions.is_empty() || !(ordered && distinct && bounded) {
            return Err(DemandError::new(
                728,
                "source editions must be distinct, in date order and state usable rules",
            ));
        }
        Ok(Self(editions))
    }

    /// The edition under which a data vintage was published.
    pub fn in_force(&self, vintage: CivilDate) -> Result<&WonderEdition, DemandError> {
        self.0
            .iter()
            .rev()
            .find(|edition| edition.effective_from <= vintage)
            .ok_or(DemandError::new(
                728,
                "no source edition covers this data vintage",
            ))
    }

    /// Interpret an export, and against an earlier one of the same query record each correction as
    /// a signed revision. The earlier export is only read.
    ///
    /// A key that the earlier export had and this one lacks stays as an unavailable cell. The
    /// database can leave zeros and suppressed rows out, so absence is not a withdrawal.
    pub fn read(
        &self,
        snapshot: &NativeWonderSnapshot,
        previous: Option<&NativeWonderSnapshot>,
    ) -> Result<EditionCells, DemandError> {
        let batch = snapshot.batch();
        let metadata = &batch.metadata;
        let edition = self.in_force(metadata.data_vintage)?;
        if snapshot.manifest().edition.as_ref() != Some(&edition.id) {
            return Err(DemandError::new(
                271,
                "the export names another edition than the one in force at its data vintage",
            ));
        }
        let (Some(query), Some(ages)) = (batch.query_support_digest(), batch.age_scope()) else {
            return Err(DemandError::new(
                725,
                "interpreting an export requires its published query criteria",
            ));
        };
        // One rule covers infants and the other every other selection of ages.
        let (measure, label) = match ages {
            AgeScope::All => (MortalityMeasure::AllAge, "all ages"),
            AgeScope::Groups => (MortalityMeasure::AllAge, "selected ages"),
            AgeScope::Infant => (MortalityMeasure::Infant, "under 1 year"),
        };
        let from = edition.threshold(measure)?;
        let mut earlier = BTreeMap::new();
        if let Some(previous) = previous {
            previous.matches_support(
                snapshot.source(),
                query,
                metadata.county_catalog_sha256,
                &metadata.population_vintage,
                // Another edition may have published it: a correction can cross one.
                &previous.metadata().edition,
            )?;
            // The cells carry the later export's rights, which must be the earlier one's too.
            if previous.metadata().terms_sha256 != metadata.terms_sha256 {
                return Err(DemandError::new(
                    260,
                    "a revision needs both exports under the same confirmed terms",
                ));
            }
            if previous.metadata().data_vintage >= metadata.data_vintage {
                return Err(DemandError::new(
                    251,
                    "a revision needs an earlier data vintage",
                ));
            }
            earlier.extend(
                previous
                    .rows()
                    .iter()
                    .map(|row| ((&row.county_fips, &row.month), row.deaths)),
            );
        }
        let rules = EditionReliabilityRules {
            edition: edition.id.clone(),
            all_age: edition.all_age,
            infant: edition.infant,
        };
        type Interpreted = Result<ReleaseInputCell, DemandError>;
        let interpret = |place: &str, month: &str, observed: Observed, revision| -> Interpreted {
            Ok(ReleaseInputCell {
                cell: WonderCell {
                    key: CellKey {
                        geo: place.to_owned(),
                        period: month.to_owned(),
                        stratum: format!("{label}; query {query}"),
                    },
                    vintage: snapshot.digest(),
                    edition: edition.id.clone(),
                    count: observed.count,
                    source_support: matches!(observed.count, CountCell::Suppressed { .. })
                        .then_some(edition.suppressed),
                    status: observed.status,
                    rate: observed.rate,
                    pop_vintage: metadata.population_vintage.clone(),
                    report_lag_weeks: weeks_since(month, metadata.data_vintage)?,
                    coding: CodingVersion::Icd10Provisional,
                    revision,
                },
                rules: rules.clone(),
                rights: snapshot.manifest().rights.clone(),
            })
        };
        let mut cells = Vec::with_capacity(batch.rows().len());
        for row in batch.rows() {
            let observed = Observed::from_row(row);
            check_flag(
                from,
                observed.count,
                match row.crude_rate {
                    SourceRate::Per100kMicros(_) => Some(false),
                    SourceRate::Unreliable => Some(true),
                    _ => None,
                },
            )?;
            let before = earlier.remove(&(&row.county_fips, &row.month));
            let revision = match (before, observed.count) {
                (
                    Some(SourceCount::Count(CountCell::Observed(before))),
                    CountCell::Observed(now),
                ) => Some(now.checked_signed_diff(before).ok_or(DemandError::new(
                    251,
                    "a revision between vintages is out of range",
                ))?),
                _ => None,
            };
            cells.push(interpret(&row.county_fips, &row.month, observed, revision)?);
        }
        for (place, month) in earlier.into_keys() {
            cells.push(interpret(place, month, Observed::absent(), None)?);
        }
        cells.sort_by(|a, b| a.cell.key.cmp(&b.cell.key));
        Ok(EditionCells {
            edition: edition.id.clone(),
            source: snapshot.source(),
            measure,
            cells,
        })
    }
}

/// A row in the terms of [`WonderCell`]: nothing filled in, nothing computed.
struct Observed {
    count: CountCell,
    status: CellStatus,
    rate: RateCell,
}

impl Observed {
    fn from_row(row: &WonderRow) -> Self {
        let not_shown = |why: &str| NotShownReason::Other(why.to_owned());
        let (count, status) = match row.deaths {
            SourceCount::Count(count @ CountCell::Observed(_)) => (count, CellStatus::Released),
            SourceCount::Count(count @ CountCell::Suppressed { .. }) => {
                (count, CellStatus::SuppressedBySource)
            }
            SourceCount::NotApplicable => (
                CountCell::MissingShutdown,
                CellStatus::NotShown(not_shown("not applicable")),
            ),
            _ => (
                CountCell::MissingShutdown,
                CellStatus::NotShown(NotShownReason::Unavailable),
            ),
        };
        let rate = match (row.crude_rate, row.crude_rate_ci95) {
            (SourceRate::Per100kMicros(value), Some((lo, hi))) => RateCell::Released {
                value_per_100k_micros: value,
                ci95_lo_micros: lo,
                ci95_hi_micros: hi,
            },
            (SourceRate::Per100kMicros(_), None) => {
                RateCell::NotShown(not_shown("published without confidence limits"))
            }
            (SourceRate::Unreliable, _) => RateCell::UnreliableBySource,
            (SourceRate::Suppressed, _) => RateCell::NotShown(NotShownReason::Suppressed),
            (SourceRate::Missing, _) => RateCell::NotShown(NotShownReason::Unavailable),
            (SourceRate::NotApplicable, _) => RateCell::NotShown(not_shown("not applicable")),
        };
        Self {
            count,
            status,
            rate,
        }
    }

    fn absent() -> Self {
        let reason = NotShownReason::Other("absent from this vintage".to_owned());
        Self {
            count: CountCell::MissingShutdown,
            status: CellStatus::NotShown(reason.clone()),
            rate: RateCell::NotShown(reason),
        }
    }
}

/// Whole weeks from the end of a `YYYY-MM` month to a data vintage; 0 while the month still runs.
fn weeks_since(month: &str, vintage: CivilDate) -> Result<u16, DemandError> {
    let unreadable = || DemandError::new(251, "an interpreted month is unreadable");
    let (year, number) = month.split_once('-').ok_or_else(unreadable)?;
    let year: i16 = year.parse().map_err(|_| unreadable())?;
    let number: u8 = number.parse().map_err(|_| unreadable())?;
    let days = CivilDate::days_in_month(year, number).ok_or_else(unreadable)?;
    let end = CivilDate::new(year, number, days).map_err(|_| unreadable())?;
    let weeks = (vintage.to_unix_days() - end.to_unix_days()).max(0) / 7;
    u16::try_from(weeks).map_err(|_| unreadable())
}

#[cfg(test)]
mod tests {
    use super::super::native::{captured, captured_under};
    use super::super::{ReliabilityState, assess_wonder_cell};
    use super::*;

    const OLD: &str = "2026-01-10";
    const NEW: &str = "2026-03-07";
    const PLACES: &str = "01001\n01003\n01005\n";
    const INFANTS: &str = "\"Five-Year Age Groups: < 1 year\"\n";
    const ELDERLY: &str = "\"Ten-Year Age Groups: 85+ years\"\n";
    /// `(place, deaths, rate and its limits)` for January 2025; every number is made up.
    type Row<'a> = (&'a str, &'a str, [&'a str; 3]);
    const FLAGGED: [&str; 3] = ["Unreliable"; 3];
    const HIDDEN: [&str; 3] = ["Suppressed"; 3];
    const TWELVE: [&str; 3] = ["12.0", "6.2", "21.0"];
    const THIRTY: [&str; 3] = ["30.0", "20.2", "42.8"];

    fn export(ages: &str, rows: &[Row]) -> String {
        let mut text = "\"Notes\"\t\"Residence County\"\t\"Residence County Code\"\t\"Month\"\t\"Month Code\"\tDeaths\tPopulation\tCrude Rate\tCrude Rate Lower 95% Confidence Interval\tCrude Rate Upper 95% Confidence Interval\n".to_owned();
        for (place, deaths, [rate, lo, hi]) in rows {
            text += &format!(
                "\t\"Synthetic\"\t\"{place}\"\t\"Jan., 2025\"\t\"2025/01\"\t{deaths}\t100000\t{rate}\t{lo}\t{hi}\n"
            );
        }
        text + "\"---\"\n\"Query Parameters:\"\n"
            + ages
            + "\"Group By: Residence County; Month\"\n\"---\"\n"
    }

    fn sidecar(vintage: &str) -> String {
        let edition = if vintage < "2026-02" {
            "before"
        } else {
            "since"
        };
        format!(
            "basis = \"residence\"\nedition = \"{edition}\"\ndata_vintage = \"{vintage}\"\npop_vintage = \"PEP-2025\"\n"
        )
    }

    fn at(vintage: &str, rows: &[Row]) -> NativeWonderSnapshot {
        captured(&export("", rows), &sidecar(vintage), PLACES).unwrap()
    }

    /// The publisher dates its new rule to February 2026; the day is made up, as is how the
    /// infant rule stands beside it.
    fn editions() -> WonderEditions {
        let edition = |name: &str, year, month, all_age| WonderEdition {
            id: SourceEditionId::new("1.02", name).unwrap(),
            effective_from: CivilDate::new(year, month, 1).unwrap(),
            suppressed: (1, 9),
            all_age: Some(all_age),
            infant: Some(ReliabilityRule::MinDeaths(20)),
        };
        WonderEditions::new(vec![
            edition("before", 2018, 1, ReliabilityRule::MinDeaths(20)),
            edition(
                "since",
                2026,
                2,
                ReliabilityRule::MaxRelativeCiWidth { pct: 160 },
            ),
        ])
        .unwrap()
    }

    /// The source's own verdict on one cell of a file, or the refusal of the file.
    fn verdict(vintage: &str, ages: &str, row: Row) -> Result<ReliabilityState, u16> {
        let snapshot = captured(&export(ages, &[row]), &sidecar(vintage), PLACES).unwrap();
        let read = editions()
            .read(&snapshot, None)
            .map_err(|refusal| refusal.code())?;
        let input = &read.cells[0];
        let assessed = assess_wonder_cell(&input.cell, read.measure, &input.rules).unwrap();
        Ok(assessed.tag().source_state)
    }

    #[test]
    fn exact_limits_match_published_tables_and_set_each_rules_threshold() {
        for (deaths, lo, hi) in [
            (0, 0.0, 3.689),
            (1, 0.025, 5.572),
            (7, 2.814, 14.423),
            (8, 3.454, 15.763),
            (10, 4.795, 18.390),
            (20, 12.217, 30.888),
        ] {
            let (l, h) = garwood_limits(deaths);
            assert!(
                (l - lo).abs() < 0.001 && (h - hi).abs() < 0.001,
                "{deaths}: {l} {h}"
            );
        }
        let width = |pct| reliable_from(ReliabilityRule::MaxRelativeCiWidth { pct });
        assert_eq!(width(160), Some(8));
        // Twenty deaths: 18.671 / 20 is 93.4%.
        assert_eq!((width(94), width(93)), (Some(20), Some(21)));
        // 392% over the root of 1,537 deaths is 9.999%.
        assert_eq!(width(10), Some(1_537));
        assert_eq!(width(0), None);
        assert_eq!(reliable_from(ReliabilityRule::MinDeaths(20)), Some(20));
        assert_eq!(reliable_from(ReliabilityRule::MinDeaths(0)), None);
    }

    #[test]
    fn a_correction_is_signed_and_the_earlier_cell_keeps_its_count_and_edition() {
        let earlier = at(
            OLD,
            &[
                ("01001", "12", FLAGGED),
                ("01003", "Suppressed", HIDDEN),
                ("01005", "30", THIRTY),
            ],
        );
        let later = at(
            NEW,
            &[
                ("01001", "11", ["11.0", "5.5", "19.7"]),
                ("01003", "10", ["10.0", "4.8", "18.4"]),
            ],
        );
        let editions = editions();
        let before = editions.read(&earlier, None).unwrap();
        let after = editions.read(&later, Some(&earlier)).unwrap();
        let [first, second, third] = &after.cells[..] else {
            panic!("three keys")
        };

        assert_eq!(first.cell.count, CountCell::Observed(11));
        assert_eq!(first.cell.revision, Some(-1));
        // A difference against a suppressed count would bound the count it hides.
        assert_eq!(second.cell.revision, None);
        // Gone from the file is neither a zero nor a withdrawal.
        assert_eq!(third.cell.key.geo, "01005");
        assert_eq!(third.cell.count, CountCell::MissingShutdown);
        assert!(matches!(
            &third.cell.status,
            CellStatus::NotShown(NotShownReason::Other(why)) if why.starts_with("absent")
        ));

        let old = &before.cells[0].cell;
        assert_eq!((old.count, old.revision), (CountCell::Observed(12), None));
        assert_eq!(old.key, first.cell.key);
        assert_ne!(old.vintage, first.cell.vintage);
        assert_eq!(old.edition.edition, "before");
        assert_eq!(first.cell.edition.edition, "since");
        // January 2025 ended 344 days before one vintage and 400 before the other.
        assert_eq!(old.report_lag_weeks, 49);
        assert_eq!(first.cell.report_lag_weeks, 57);
        // Reading the later export left the earlier one as it was.
        assert_eq!(editions.read(&earlier, None).unwrap(), before);
    }

    #[test]
    fn each_vintage_keeps_the_verdict_of_its_own_edition() {
        use ReliabilityState::{Reliable, Unreliable};
        assert_eq!(verdict(OLD, "", ("01001", "12", FLAGGED)), Ok(Unreliable));
        assert_eq!(verdict(NEW, "", ("01001", "12", TWELVE)), Ok(Reliable));
        // Neither edition can give the other's verdict on twelve deaths.
        assert_eq!(verdict(OLD, "", ("01001", "12", TWELVE)), Err(271));
        assert_eq!(verdict(NEW, "", ("01001", "12", FLAGGED)), Err(271));
        // The same edition, vintage and count under the infant rule.
        assert_eq!(
            verdict(NEW, INFANTS, ("01001", "12", FLAGGED)),
            Ok(Unreliable)
        );
        assert_eq!(verdict(NEW, INFANTS, ("01001", "12", TWELVE)), Err(271));
        // Every other selection of ages goes by the general rule.
        assert_eq!(verdict(NEW, ELDERLY, ("01001", "12", TWELVE)), Ok(Reliable));
        // A numeric rate without its limits is no less a verdict.
        let bare = ["12.0", "Not Applicable", "Not Applicable"];
        assert_eq!(verdict(OLD, "", ("01001", "12", bare)), Err(271));
        assert_eq!(
            verdict(NEW, "", ("01001", "12", bare)),
            Ok(ReliabilityState::NotAssessable)
        );
    }

    #[test]
    fn a_key_says_which_ages_and_query_it_counts() {
        let stratum = |ages: &str| {
            let snapshot = captured(
                &export(ages, &[("01001", "30", THIRTY)]),
                &sidecar(NEW),
                PLACES,
            );
            let read = editions().read(&snapshot.unwrap(), None).unwrap();
            (read.measure, read.cells[0].cell.key.stratum.clone())
        };
        let [all, infants, elderly] = ["", INFANTS, ELDERLY].map(stratum);
        assert_eq!(all.0, MortalityMeasure::AllAge);
        assert_eq!(infants.0, MortalityMeasure::Infant);
        assert_eq!(elderly.0, MortalityMeasure::AllAge);
        assert!(all.1.starts_with("all ages; query "));
        assert!(infants.1.starts_with("under 1 year; query "));
        assert!(elderly.1.starts_with("selected ages; query "));
    }

    #[test]
    fn a_released_zero_is_not_a_suppressed_count() {
        let snapshot = at(
            NEW,
            &[("01001", "0", FLAGGED), ("01003", "Suppressed", HIDDEN)],
        );
        let read = editions().read(&snapshot, None).unwrap();
        let [zero, hidden] = &read.cells[..] else {
            panic!("two rows")
        };
        assert_eq!(zero.cell.count, CountCell::Observed(0));
        assert_eq!(zero.cell.status, CellStatus::Released);
        assert_eq!(zero.cell.source_support, None);
        assert_eq!(hidden.cell.count, CountCell::wonder_suppressed());
        assert_eq!(hidden.cell.status, CellStatus::SuppressedBySource);
        // The source hides 1 to 9 and the program's own interval stays 0 to 9.
        assert_eq!(hidden.cell.source_support, Some((1, 9)));
        for input in [zero, hidden] {
            assert!(assess_wonder_cell(&input.cell, read.measure, &input.rules).is_ok());
        }
    }

    #[test]
    fn the_programs_floor_cannot_pass_for_the_sources_verdict() {
        let snapshot = at(NEW, &[("01001", "12", TWELVE)]);
        let editions = editions();
        let read = editions.read(&snapshot, None).unwrap();
        let edition = editions
            .in_force(CivilDate::new(2026, 3, 7).unwrap())
            .unwrap();
        let mut cell = read.cells[0].cell.clone();
        assert_eq!(edition.check_verdict(read.measure, &cell), Ok(()));
        for floor in [
            RateCell::UnreliableBySource,
            RateCell::NotShown(NotShownReason::Unreliable),
        ] {
            cell.rate = floor;
            let refusal = edition.check_verdict(read.measure, &cell).unwrap_err();
            assert_eq!((refusal.code(), refusal.exit_code()), (271, 3));
        }
        // Thirty deaths have a rate under either edition, but a verdict belongs to one.
        let thirty = at(OLD, &[("01001", "30", THIRTY)]);
        let earlier = editions.read(&thirty, None).unwrap();
        let refusal = edition
            .check_verdict(earlier.measure, &earlier.cells[0].cell)
            .unwrap_err();
        assert_eq!(refusal.code(), 271);
    }

    #[test]
    fn exports_that_do_not_belong_together_refuse() {
        let editions = editions();
        let rows = [("01001", "30", THIRTY)];
        let (earlier, later) = (at(OLD, &rows), at(NEW, &rows));
        let code = |later: &NativeWonderSnapshot, earlier| {
            editions
                .read(later, Some(earlier))
                .map_or_else(|refusal| refusal.code(), |_| 0)
        };
        assert_eq!(code(&later, &earlier), 0);
        assert_eq!(code(&earlier, &later), 251);
        assert_eq!(code(&later, &later), 251);

        let with = |from: &str, to: &str| {
            let sidecar = sidecar(NEW).replace(from, to);
            code(
                &captured(&export("", &rows), &sidecar, PLACES).unwrap(),
                &earlier,
            )
        };
        assert_eq!(with("since", "before"), 271);
        assert_eq!(with("PEP-2025", "PEP-2026"), 726);
        assert_eq!(with(NEW, "2016-03-07"), 728);

        let elderly = captured(&export(ELDERLY, &rows), &sidecar(NEW), PLACES).unwrap();
        assert_eq!(code(&elderly, &earlier), 251);
        let elsewhere = captured(
            &export("", &rows).replace("Residence ", "Occurrence "),
            &sidecar(NEW).replace("residence", "occurrence"),
            PLACES,
        );
        assert_eq!(code(&elsewhere.unwrap(), &earlier), 101);
        let unstated = export("", &rows).replace("\"Query Parameters:\"\n", "");
        let unstated = captured(&unstated, &sidecar(NEW), PLACES).unwrap();
        assert_eq!(code(&unstated, &earlier), 725);
        let other_terms = captured_under(
            "Other synthetic terms",
            &export("", &rows),
            &sidecar(NEW),
            PLACES,
        );
        assert_eq!(code(&other_terms.unwrap(), &earlier), 260);
    }

    #[test]
    fn an_edition_table_is_ordered_distinct_and_usable() {
        let good = editions().0;
        let refused = |change: fn(&mut Vec<WonderEdition>)| {
            let mut table = good.clone();
            change(&mut table);
            WonderEditions::new(table).unwrap_err().code()
        };
        assert_eq!(refused(Vec::clear), 728);
        assert_eq!(refused(|table| table.reverse()), 728);
        assert_eq!(refused(|table| table[1].id = table[0].id.clone()), 728);
        assert_eq!(refused(|table| table[1].id.source = "1.03".into()), 728);
        assert_eq!(refused(|table| table[1].suppressed = (0, 10)), 728);
        assert_eq!(
            refused(|table| table[0].infant = Some(ReliabilityRule::MinDeaths(0))),
            728
        );
        let table = editions();
        let named = |year, month, day| {
            table
                .in_force(CivilDate::new(year, month, day).unwrap())
                .map(|edition| edition.id.edition.as_str())
                .map_err(DemandError::code)
        };
        assert_eq!(named(2017, 12, 31), Err(728));
        assert_eq!(named(2026, 1, 31), Ok("before"));
        assert_eq!(named(2026, 2, 1), Ok("since"));
    }
}
