//! Synthetic interpreted cells, not acquired publisher observations.
//! Source and program policy remain distinct at the demand boundary.

use fdcare_core::count::CountCell;
use fdcare_core::ids::Digest32;
use fdcare_core::rights::{
    CellKey, CellStatus, CodingVersion, NotShownReason, RateCell, ReliabilityRule,
    SourceEditionId, WonderCell,
};
use fdcare_world::demand::{
    EditionReliabilityRules, MortalityMeasure, ReliabilityState, assess_wonder_cell,
};

fn cell() -> WonderCell {
    WonderCell {
        key: CellKey {
            geo: "synthetic-county".into(),
            period: "synthetic-month".into(),
            stratum: "synthetic-all-age".into(),
        },
        vintage: Digest32::blake3(b"synthetic-vintage-after-edition-change"),
        edition: SourceEditionId::new("synthetic-wonder", "synthetic-after-Feb-2026").unwrap(),
        count: CountCell::Observed(12),
        source_support: None,
        status: CellStatus::Released,
        rate: RateCell::Released {
            value_per_100k_micros: 12_000,
            ci95_lo_micros: 6_000,
            ci95_hi_micros: 20_000,
        },
        pop_vintage: "synthetic-population-2024".into(),
        report_lag_weeks: 4,
        coding: CodingVersion::Icd10Provisional,
        revision: Some(-1),
    }
}

fn rules(cell: &WonderCell) -> EditionReliabilityRules {
    EditionReliabilityRules {
        edition: cell.edition.clone(),
        all_age: Some(ReliabilityRule::MaxRelativeCiWidth { pct: 160 }),
        infant: None,
    }
}

#[test]
fn historical_cells_keep_their_edition_rule_across_the_february_boundary() {
    let newer = cell();
    let mut older = newer.clone();
    older.vintage = Digest32::blake3(b"synthetic-vintage-before-edition-change");
    older.edition.edition = "synthetic-before-Feb-2026".into();
    let older_rules = EditionReliabilityRules {
        edition: older.edition.clone(),
        all_age: Some(ReliabilityRule::MinDeaths(20)),
        infant: None,
    };
    let new_assessment = assess_wonder_cell(&newer, MortalityMeasure::AllAge, &rules(&newer)).unwrap();
    let old_assessment = assess_wonder_cell(&older, MortalityMeasure::AllAge, &older_rules).unwrap();
    assert_eq!(new_assessment.tag().source_state, ReliabilityState::Reliable);
    assert_eq!(old_assessment.tag().source_state, ReliabilityState::Unreliable);
    for assessment in [&new_assessment, &old_assessment] {
        assert_eq!(assessment.tag().program_rule, ReliabilityRule::MinDeaths(20));
        assert_eq!(assessment.tag().program_state, ReliabilityState::Unreliable);
    }
    assert_eq!(new_assessment.edition(), &newer.edition);
    assert_eq!(old_assessment.edition(), &older.edition);
    assert_eq!(new_assessment.cell(), newer.digest());
    assert_eq!(old_assessment.vintage(), older.vintage);
    assert_eq!(new_assessment.population_vintage(), newer.pop_vintage);
    assert_ne!(old_assessment.digest(), new_assessment.digest());
    // A later release never retroactively supplies the earlier cell's rule.
    let error = assess_wonder_cell(&older, MortalityMeasure::AllAge, &rules(&newer)).unwrap_err();
    assert_eq!((error.code(), error.exit_code()), (271, 3));
    assert_eq!(newer, cell());
}

#[test]
fn each_measure_requires_its_own_named_source_rule() {
    let mut cell = cell();
    cell.key.stratum = "synthetic-infant".into();
    let mut rules = rules(&cell);
    let error = assess_wonder_cell(&cell, MortalityMeasure::Infant, &rules).unwrap_err();
    assert_eq!((error.code(), error.exit_code()), (728, 3));
    rules.infant = Some(ReliabilityRule::MinDeaths(10));
    let infant = assess_wonder_cell(&cell, MortalityMeasure::Infant, &rules).unwrap();
    assert_eq!(infant.tag().measure, MortalityMeasure::Infant);
    assert_eq!(infant.tag().source_rule, ReliabilityRule::MinDeaths(10));
    assert_eq!(infant.tag().source_state, ReliabilityState::Reliable);
    assert_eq!(infant.tag().program_state, ReliabilityState::Unreliable);
    rules.all_age = Some(ReliabilityRule::MinDeaths(20));
    let all_age = assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules).unwrap();
    assert_eq!(all_age.tag().source_state, ReliabilityState::Unreliable);
    assert_ne!(all_age.digest(), infant.digest());
    rules.infant = Some(ReliabilityRule::MinDeaths(0));
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::Infant, &rules).unwrap_err().code(), 728);
}

#[test]
fn source_suppression_support_is_preserved_beside_the_program_interval() {
    let mut cell = cell();
    cell.count = CountCell::wonder_suppressed();
    cell.source_support = Some((1, 9));
    cell.status = CellStatus::SuppressedBySource;
    cell.rate = RateCell::NotShown(NotShownReason::Suppressed);
    let original = cell.clone();
    let assessment = assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap();
    assert_eq!(assessment.tag().source_state, ReliabilityState::NotAssessable);
    assert_eq!(assessment.tag().program_state, ReliabilityState::NotAssessable);
    assert_eq!(cell, original);
    cell.source_support = Some((0, 9));
    let wider = assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap();
    assert_ne!(wider.digest(), assessment.digest());
    for support in [None, Some((9, 1)), Some((0, 10))] {
        cell.source_support = support;
        assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 271);
    }
    cell.source_support = Some((1, 9));
    // Every strict subinterval, including the source's own [1, 9], must
    // fail before the support is interpreted. Only [0, 9] can be stored.
    for lo in 0..=9 {
        for hi in lo..=9 {
            if (lo, hi) != (0, 9) {
                cell.count = CountCell::Suppressed { lo, hi };
                assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 255,
                    "narrowed storage interval [{lo}, {hi}]");
            }
        }
    }
}

#[test]
fn protected_missing_and_withdrawn_cells_cannot_supply_numeric_rates() {
    for (count, status, support) in [
        (CountCell::wonder_suppressed(), CellStatus::SuppressedBySource, Some((1, 9))),
        (CountCell::MissingShutdown, CellStatus::NotShown(NotShownReason::Unavailable), None),
        (CountCell::Observed(12), CellStatus::Withdrawn, None),
    ] {
        let mut cell = cell();
        cell.count = count;
        cell.status = status;
        cell.source_support = support;
        let error = assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err();
        assert_eq!((error.code(), error.exit_code()), (255, 7));
    }
    let mut withdrawn = cell();
    withdrawn.status = CellStatus::Withdrawn;
    withdrawn.rate = RateCell::UnreliableBySource;
    let assessment = assess_wonder_cell(&withdrawn, MortalityMeasure::AllAge, &rules(&withdrawn)).unwrap();
    assert_eq!(assessment.tag().source_state, ReliabilityState::NotAssessable);
    assert_eq!(assessment.tag().program_state, ReliabilityState::NotAssessable);
    assert_eq!(withdrawn.count, CountCell::Observed(12));
    assert_eq!(withdrawn.rate, RateCell::UnreliableBySource);
    // A withdrawal can retain its earlier protected interval. It cannot turn
    // that interval into an observed zero or acquire a numeric reliability input.
    withdrawn.count = CountCell::wonder_suppressed();
    withdrawn.source_support = Some((1, 9));
    let protected = assess_wonder_cell(&withdrawn, MortalityMeasure::AllAge, &rules(&withdrawn)).unwrap();
    assert_eq!(protected.tag().source_state, ReliabilityState::NotAssessable);
    assert_eq!(protected.tag().program_state, ReliabilityState::NotAssessable);
    assert_eq!(withdrawn.count, CountCell::wonder_suppressed());
    assert_eq!(withdrawn.source_support, Some((1, 9)));
}

#[test]
fn observed_zero_is_not_suppressed_and_shutdown_is_not_zero() {
    let mut zero = cell();
    zero.count = CountCell::Observed(0);
    zero.rate = RateCell::Released {
        value_per_100k_micros: 0,
        ci95_lo_micros: 0,
        ci95_hi_micros: 1,
    };
    let assessment = assess_wonder_cell(&zero, MortalityMeasure::AllAge, &rules(&zero)).unwrap();
    assert_eq!(assessment.tag().source_state, ReliabilityState::NotAssessable);
    assert_eq!(assessment.tag().program_state, ReliabilityState::Unreliable);
    let mut missing = zero.clone();
    missing.count = CountCell::MissingShutdown;
    missing.status = CellStatus::NotShown(NotShownReason::Unavailable);
    missing.rate = RateCell::NotShown(NotShownReason::Unavailable);
    let missing_assessment = assess_wonder_cell(&missing, MortalityMeasure::AllAge, &rules(&missing)).unwrap();
    assert_eq!(missing_assessment.tag().source_state, ReliabilityState::NotAssessable);
    assert_eq!(missing_assessment.tag().program_state, ReliabilityState::NotAssessable);
    assert_ne!(assessment.digest(), missing_assessment.digest());
    for count in 1..=9 {
        zero.count = CountCell::Observed(count);
        assert_eq!(assess_wonder_cell(&zero, MortalityMeasure::AllAge, &rules(&zero)).unwrap_err().code(), 255);
    }
}

#[test]
fn source_flags_and_withheld_rates_remain_as_supplied() {
    let mut cell = cell();
    cell.count = CountCell::Observed(20);
    for rate in [RateCell::UnreliableBySource, RateCell::NotShown(NotShownReason::Unreliable)] {
        cell.rate = rate.clone();
        let assessment = assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap();
        assert_eq!(assessment.tag().source_state, ReliabilityState::Unreliable);
        assert_eq!(assessment.tag().program_state, ReliabilityState::Reliable);
        assert_eq!(cell.rate, rate);
    }
    cell.rate = RateCell::NotShown(NotShownReason::Unavailable);
    let assessment = assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap();
    assert_eq!(assessment.tag().source_state, ReliabilityState::NotAssessable);
    assert_eq!(assessment.tag().program_state, ReliabilityState::Reliable);
}

#[test]
fn assessment_identity_binds_exposure_lag_revision_coding_rate_and_rule() {
    let original = cell();
    let baseline = assess_wonder_cell(&original, MortalityMeasure::AllAge, &rules(&original)).unwrap();
    let mut changed = Vec::new();
    let mut cell = original.clone();
    cell.pop_vintage = "synthetic-population-2025".into();
    changed.push(cell);
    let mut cell = original.clone();
    cell.report_lag_weeks += 1;
    changed.push(cell);
    let mut cell = original.clone();
    cell.revision = Some(1);
    changed.push(cell);
    let mut cell = original.clone();
    cell.coding = CodingVersion::Icd10;
    changed.push(cell);
    let mut cell = original.clone();
    cell.rate = RateCell::Released {
        value_per_100k_micros: 12_000,
        ci95_lo_micros: 6_001,
        ci95_hi_micros: 20_000,
    };
    changed.push(cell);
    for cell in changed {
        let assessment = assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap();
        assert_ne!(assessment.cell(), baseline.cell());
        assert_ne!(assessment.digest(), baseline.digest());
    }
    let mut changed_rule = rules(&original);
    changed_rule.all_age = Some(ReliabilityRule::MinDeaths(20));
    let assessment = assess_wonder_cell(&original, MortalityMeasure::AllAge, &changed_rule).unwrap();
    assert_eq!(assessment.cell(), baseline.cell());
    assert_ne!(assessment.digest(), baseline.digest());
    assert_eq!(baseline, assess_wonder_cell(&original, MortalityMeasure::AllAge, &rules(&original)).unwrap());
}

#[test]
fn unnamed_or_oversized_context_and_status_contradictions_refuse() {
    let mut cell = cell();
    cell.pop_vintage.clear();
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 726);
    cell.pop_vintage = "x".repeat(4_097);
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 726);
    cell.pop_vintage = "synthetic-population".into();
    cell.edition.edition.clear();
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 728);
    cell.edition.edition = "synthetic-edition".into();
    cell.key.geo.clear();
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 271);
    cell.key.geo = "synthetic-county".into();
    cell.source_support = Some((0, 9));
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 271);
    cell.source_support = None;
    cell.status = CellStatus::SuppressedBySource;
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 255);
    cell.status = CellStatus::Released;
    cell.count = CountCell::MissingShutdown;
    assert_eq!(assess_wonder_cell(&cell, MortalityMeasure::AllAge, &rules(&cell)).unwrap_err().code(), 255);
}
