//! Synthetic interpreted tables and declared supports, not publisher evidence.
//! These fixtures exercise the useful exact subset and history constraints;
//! a checked mathematical view does not authenticate geography or permit export.

use fdcare_core::count::{CountCell, CountError, CountLane};
use fdcare_core::ids::Digest32;
use fdcare_core::rights::{
    CellKey, CellStatus, CodingVersion, LicenceObligation, NotShownReason, RateCell,
    ReliabilityRule, SourceEditionId, SourceRights, WonderCell,
};
use fdcare_world::demand::{
    DemandSource, EditionReliabilityRules, MortalityMeasure, ReliabilityState,
};
use fdcare_world::demand::release::{
    CheckedCountRelease, CountReleaseHistory, CountReleasePlan, CountWithholding,
    RateWithholding, ReleaseBatch, ReleaseCount, ReleaseInputCell, ReleaseProofStatus,
    ReleaseRate, ReleaseSupportContext, ReleaseSupportMargin, ReleaseViewRow,
};

fn digest(label: &str) -> Digest32 { Digest32::blake3(label.as_bytes()) }

fn key(geo: &str) -> CellKey {
    CellKey { geo: geo.into(), period: "synthetic-month".into(), stratum: "synthetic-all-age".into() }
}

fn context() -> ReleaseSupportContext {
    ReleaseSupportContext {
        source: DemandSource::WonderProvisionalResidence,
        source_id: "1.02".into(), measure: MortalityMeasure::AllAge,
        declaration: digest("synthetic-support-declaration"),
    }
}

fn plan(names: &[&str], sums: &[(&str, &[&str])], release_keys: &[&str]) -> CountReleasePlan {
    CountReleasePlan::new(
        context(), names.iter().map(|name| key(name)).collect(),
        sums.iter().map(|(total, members)| ReleaseSupportMargin {
            total: key(total), members: members.iter().map(|name| key(name)).collect(),
        }).collect(),
        release_keys.iter().map(|name| key(name)).collect(),
    ).unwrap()
}

fn input(geo: &str, count: CountCell, vintage: &str) -> ReleaseInputCell {
    let protected = matches!(count, CountCell::Suppressed { .. });
    let missing = matches!(count, CountCell::MissingShutdown);
    let edition = SourceEditionId::new("1.02", "synthetic-edition").unwrap();
    ReleaseInputCell {
        cell: WonderCell {
            key: key(geo), vintage: digest(vintage), edition: edition.clone(), count,
            source_support: protected.then_some((1, 9)),
            status: if protected { CellStatus::SuppressedBySource }
                else if missing { CellStatus::NotShown(NotShownReason::Unavailable) }
                else { CellStatus::Released },
            rate: if protected { RateCell::NotShown(NotShownReason::Suppressed) }
                else if missing { RateCell::NotShown(NotShownReason::Unavailable) }
                else { RateCell::Released {
                    value_per_100k_micros: 1_000, ci95_lo_micros: 900, ci95_hi_micros: 1_100,
                } },
            pop_vintage: "synthetic-population".into(), report_lag_weeks: 4,
            coding: CodingVersion::Icd10Provisional, revision: Some(-1),
        },
        rules: EditionReliabilityRules {
            edition, all_age: Some(ReliabilityRule::MinDeaths(10)), infant: None,
        },
        rights: if protected {
            SourceRights::wonder_suppressed(digest(geo), digest("terms"), "synthetic-protected-rule")
        } else { SourceRights::public_core(digest(geo), digest("terms")) },
    }
}

fn batch<'a>(vintage: &str, cells: &'a [ReleaseInputCell]) -> ReleaseBatch<'a> {
    ReleaseBatch {
        source: DemandSource::WonderProvisionalResidence, vintage: digest(vintage),
        declaration: context().declaration, cells,
    }
}

fn protected(geo: &str, vintage: &str) -> ReleaseInputCell {
    input(geo, CountCell::wonder_suppressed(), vintage)
}

fn coarse_cells(vintage: &str) -> Vec<ReleaseInputCell> {
    vec![
        input("total", CountCell::Observed(100), vintage),
        input("neighbour", CountCell::Observed(96), vintage),
        protected("protected", vintage),
        input("independent", CountCell::Observed(50), vintage),
    ]
}

fn coarse_plan() -> CountReleasePlan {
    plan(
        &["total", "neighbour", "protected", "independent"],
        &[("total", &["neighbour", "protected"])],
        &["total", "independent"],
    )
}

fn row<'a>(view: &'a CheckedCountRelease, geo: &str) -> &'a ReleaseViewRow {
    view.rows().iter().find(|row| row.key.geo == geo).unwrap()
}

#[test]
fn a_real_coarser_total_and_unrelated_observations_survive_complementary_suppression() {
    let history = CountReleaseHistory::new(coarse_plan());
    let cells = coarse_cells("v1");
    let original = cells.clone();
    let view = history.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&view, "total").count, ReleaseCount::Exact(100));
    assert_eq!(row(&view, "independent").count, ReleaseCount::Exact(50));
    assert_eq!(row(&view, "neighbour").count,
        ReleaseCount::Withheld(CountWithholding::Protection));
    assert_eq!(row(&view, "protected").count,
        ReleaseCount::Withheld(CountWithholding::Protection));
    assert_eq!(row(&view, "neighbour").rate, ReleaseRate::Withheld(RateWithholding::CountWithheld));
    assert!(matches!(row(&view, "total").rate, ReleaseRate::Source { .. }));
    assert_eq!(view.proof_status(), ReleaseProofStatus::DeclaredHistoryChecked);
    assert_eq!(view.rows().len(), 4);
    assert_eq!(view.retained_inputs().len(), 4);
    assert!(view.rows().iter().all(|row| !row.key.geo.starts_with('\0')));
    for input in &cells { assert!(view.rights().dominates(&input.rights)); }
    assert!(history.retained().is_empty(), "preview must not publish or retain itself");
    assert_eq!(cells, original);
}

#[test]
fn the_frozen_release_keys_can_keep_a_neighbour_instead_of_its_coarse_total() {
    let alternate = plan(
        &["total", "neighbour", "protected", "independent"],
        &[("total", &["neighbour", "protected"])],
        &["neighbour", "independent"],
    );
    let history = CountReleaseHistory::new(alternate);
    let cells = coarse_cells("v1");
    let view = history.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&view, "neighbour").count, ReleaseCount::Exact(96));
    assert_eq!(row(&view, "total").count,
        ReleaseCount::Withheld(CountWithholding::Protection));
    assert_eq!(row(&view, "total").rate, ReleaseRate::Withheld(RateWithholding::CountWithheld));
    assert_ne!(view.plan(), coarse_plan().digest());
}

#[test]
fn reordered_source_rows_and_set_declarations_replay_identically() {
    let first_plan = coarse_plan();
    let mut universe = first_plan.universe().to_vec();
    universe.reverse();
    let mut margins = first_plan.margins().to_vec();
    margins[0].members.reverse();
    let reordered_plan = CountReleasePlan::new(
        context(), universe, margins, first_plan.release_keys().to_vec(),
    ).unwrap();
    assert_eq!(first_plan, reordered_plan);
    let mut a = CountReleaseHistory::new(first_plan);
    let mut b = CountReleaseHistory::new(reordered_plan);
    let cells = coarse_cells("v1");
    let mut reordered = cells.clone();
    reordered.reverse();
    let first = a.preview(batch("v1", &cells)).unwrap();
    let second = b.preview(batch("v1", &reordered)).unwrap();
    assert_eq!(first, second);
    assert_eq!(a.retain(first).unwrap(), b.retain(second).unwrap());
    assert_eq!(a, b);
}

#[test]
fn incomplete_duplicate_and_context_changed_batches_cannot_enter_history() {
    let history = CountReleaseHistory::new(coarse_plan());
    let original = history.clone();
    let cells = coarse_cells("v1");
    assert_eq!(history.preview(batch("v1", &cells[..3])).unwrap_err().code(), 271);
    let mut duplicate = cells.clone();
    duplicate[2] = duplicate[1].clone();
    assert_eq!(history.preview(batch("v1", &duplicate)).unwrap_err().code(), 271);
    let mut undeclared = cells.clone();
    undeclared[2].cell.key = key("undeclared");
    assert_eq!(history.preview(batch("v1", &undeclared)).unwrap_err().code(), 271);
    let mut wrong_source = cells.clone();
    wrong_source[0].cell.edition.source = "another-source".into();
    assert_eq!(history.preview(batch("v1", &wrong_source)).unwrap_err().code(), 271);
    let mut request = batch("v1", &cells);
    request.source = DemandSource::WonderProvisionalOccurrence;
    assert_eq!(history.preview(request).unwrap_err().code(), 271);
    request = batch("v1", &cells);
    request.declaration = digest("different-support");
    assert_eq!(history.preview(request).unwrap_err().code(), 271);
    assert_eq!(history.preview(batch("different-vintage", &cells)).unwrap_err().code(), 271);
    assert_eq!(history, original);
}

#[test]
fn contradictory_original_source_totals_refuse_before_hiding_any_neighbour() {
    let history = CountReleaseHistory::new(coarse_plan());
    for (total, neighbour) in [(100, 110), (110, 100)] {
        let mut cells = coarse_cells("v1");
        cells[0].cell.count = CountCell::Observed(total);
        cells[1].cell.count = CountCell::Observed(neighbour);
        assert_eq!(history.preview(batch("v1", &cells)).unwrap_err().code(), 723);
        assert!(history.retained().is_empty());
    }
    let all_observed = vec![
        input("total", CountCell::Observed(100), "v1"),
        input("a", CountCell::Observed(70), "v1"),
        input("b", CountCell::Observed(20), "v1"),
    ];
    let history = CountReleaseHistory::new(plan(
        &["total", "a", "b"], &[("total", &["a", "b"])], &["total", "a", "b"],
    ));
    assert_eq!(history.preview(batch("v1", &all_observed)).unwrap_err().code(), 723);
}

#[test]
fn observed_zero_stays_source_distinct_but_never_becomes_numeric_public_output() {
    let history = CountReleaseHistory::new(plan(
        &["total", "a", "zero"], &[("total", &["a", "zero"])], &["total"],
    ));
    let cells = vec![
        input("total", CountCell::Observed(20), "v1"),
        input("a", CountCell::Observed(20), "v1"),
        input("zero", CountCell::Observed(0), "v1"),
    ];
    let view = history.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&view, "total").count, ReleaseCount::Exact(20));
    assert_eq!(row(&view, "a").count, ReleaseCount::Withheld(CountWithholding::Protection));
    assert_eq!(row(&view, "zero").count, ReleaseCount::Withheld(CountWithholding::Protection));
    assert_eq!(row(&view, "zero").rate, ReleaseRate::Withheld(RateWithholding::CountWithheld));
    let original_zero = view.retained_inputs().iter().find(|input| input.cell.key.geo == "zero").unwrap();
    assert_eq!(original_zero.cell.count, CountCell::Observed(0));
    assert_eq!(original_zero.cell.status, CellStatus::Released);
    assert_eq!(original_zero.cell.source_support, None);
    assert!(view.rows().iter().all(|row| !matches!(row.count, ReleaseCount::Exact(0..=9))));
}

#[test]
fn missing_and_withdrawn_totals_are_never_fabricated_from_their_members() {
    for withdrawn in [false, true] {
        let history = CountReleaseHistory::new(plan(
            &["total", "neighbour", "protected", "independent"],
            &[("total", &["neighbour", "protected"])], &["neighbour", "independent"],
        ));
        let mut cells = coarse_cells("v1");
        cells[0].cell.status = if withdrawn { CellStatus::Withdrawn }
            else { CellStatus::NotShown(NotShownReason::Unavailable) };
        if !withdrawn { cells[0].cell.count = CountCell::MissingShutdown; }
        cells[0].cell.rate = RateCell::NotShown(NotShownReason::Unavailable);
        assert_eq!(CountReleaseHistory::new(coarse_plan())
            .preview(batch("v1", &cells)).unwrap_err().code(), 255);
        let view = history.preview(batch("v1", &cells)).unwrap();
        assert_eq!(row(&view, "total").count, ReleaseCount::Withheld(CountWithholding::Protection));
        assert_eq!(row(&view, "total").rate, ReleaseRate::Withheld(RateWithholding::CountWithheld));
        assert_eq!(row(&view, "neighbour").count, ReleaseCount::Exact(96));
        assert!(view.retained_inputs().iter().any(|input| input == &cells[0]));
    }
}

#[test]
fn a_later_protected_key_cannot_erase_an_earlier_exact_disclosure() {
    let mut history = CountReleaseHistory::new(plan(
        &["total", "neighbour", "protected", "independent"],
        &[("total", &["neighbour", "protected"])],
        &["total", "neighbour", "protected", "independent"],
    ));
    let mut old = coarse_cells("v1");
    old[1].cell.count = CountCell::Observed(80);
    old[2] = input("protected", CountCell::Observed(20), "v1");
    let first = history.preview(batch("v1", &old)).unwrap();
    assert_eq!(row(&first, "protected").count, ReleaseCount::Exact(20));
    history.retain(first).unwrap();
    let retained = history.clone();
    let protected_now = coarse_cells("v2");
    let error = history.preview(batch("v2", &protected_now)).unwrap_err();
    assert_eq!((error.code(), error.exit_code()), (255, 7));
    assert_eq!(history, retained);
}

#[test]
fn stale_or_foreign_previews_refuse_without_rewriting_retained_history() {
    let mut history = CountReleaseHistory::new(coarse_plan());
    let cells1 = coarse_cells("v1");
    let cells2 = coarse_cells("v2");
    let first = history.preview(batch("v1", &cells1)).unwrap();
    let stale = history.preview(batch("v2", &cells2)).unwrap();
    history.retain(first).unwrap();
    let retained = history.clone();
    assert_eq!(history.retain(stale).unwrap_err().code(), 248);
    assert_eq!(history.preview(batch("v1", &cells1)).unwrap_err().code(), 248);
    let foreign = CountReleaseHistory::new(plan(
        &["total", "neighbour", "protected", "independent"],
        &[("total", &["neighbour", "protected"])],
        &["neighbour", "independent"],
    )).preview(batch("v2", &cells2)).unwrap();
    assert_eq!(history.retain(foreign).unwrap_err().code(), 248);
    assert_eq!(history, retained);
}

#[test]
fn a_revision_conflicting_with_the_complete_history_refuses_without_changing_the_mask() {
    let mut history = CountReleaseHistory::new(coarse_plan());
    let old = coarse_cells("v1");
    let first = history.preview(batch("v1", &old)).unwrap();
    history.retain(first.clone()).unwrap();
    let retained = history.clone();
    let mut new = coarse_cells("v2");
    new[0].cell.count = CountCell::Observed(101);
    new[1].cell.count = CountCell::Observed(97);
    // S0 conservatively shares hidden keys across vintages. The new requested
    // total conflicts with the previous hidden-neighbour equation. It must
    // refuse the whole request; an exact new neighbour is not a fallback.
    assert_eq!(history.preview(batch("v2", &new)).unwrap_err().code(), 255);
    assert_eq!(history, retained);
    assert_eq!(history.retained()[0], first);
}

#[test]
fn selected_exact_offsets_belong_to_their_own_vintage() {
    let mut history = CountReleaseHistory::new(plan(
        &["total", "a", "b", "protected"], &[("total", &["a", "b"])], &["total", "a", "b"],
    ));
    let cells = vec![
        input("total", CountCell::Observed(100), "v1"),
        input("a", CountCell::Observed(80), "v1"),
        input("b", CountCell::Observed(20), "v1"),
        protected("protected", "v1"),
    ];
    let first = history.preview(batch("v1", &cells)).unwrap();
    history.retain(first.clone()).unwrap();
    let new = vec![
        input("total", CountCell::Observed(101), "v2"),
        input("a", CountCell::Observed(81), "v2"),
        input("b", CountCell::Observed(20), "v2"),
        protected("protected", "v2"),
    ];
    let second = history.preview(batch("v2", &new)).unwrap();
    assert_eq!(row(&second, "total").count, ReleaseCount::Exact(101));
    assert_eq!(row(&second, "a").count, ReleaseCount::Exact(81));
    history.retain(second).unwrap();
    assert_eq!(history.retained()[0], first);
    assert_eq!(history.retained().len(), 2);
}

#[test]
fn withholding_an_intermediate_total_does_not_drop_its_member_equality() {
    let history = CountReleaseHistory::new(plan(
        &["upper", "total", "a", "b", "protected"],
        &[("upper", &["total", "protected"]), ("total", &["a", "b"])],
        &["upper", "a"],
    ));
    let cells = vec![
        input("upper", CountCell::Observed(100), "v1"),
        input("total", CountCell::Observed(96), "v1"),
        input("a", CountCell::Observed(40), "v1"),
        input("b", CountCell::Observed(56), "v1"),
        protected("protected", "v1"),
    ];
    let view = history.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&view, "upper").count, ReleaseCount::Exact(100));
    assert_eq!(row(&view, "a").count, ReleaseCount::Exact(40));
    for name in ["total", "b"] {
        assert_eq!(row(&view, name).count, ReleaseCount::Withheld(CountWithholding::Protection));
        assert_eq!(row(&view, name).rate, ReleaseRate::Withheld(RateWithholding::CountWithheld));
    }
}

#[test]
fn protected_coarse_totals_keep_complete_support_as_well_as_protected_leaves() {
    let history = CountReleaseHistory::new(plan(
        &["upper", "total", "a", "b", "neighbour"],
        &[("upper", &["total", "neighbour"]), ("total", &["a", "b"])],
        &["upper"],
    ));
    let cells = vec![
        input("upper", CountCell::Observed(20), "v1"),
        protected("total", "v1"), protected("a", "v1"), protected("b", "v1"),
        input("neighbour", CountCell::Observed(14), "v1"),
    ];
    let view = history.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&view, "upper").count, ReleaseCount::Exact(20));
    assert_eq!(row(&view, "neighbour").count,
        ReleaseCount::Withheld(CountWithholding::Protection));
    for name in ["total", "a", "b"] {
        assert_eq!(row(&view, name).count, ReleaseCount::Withheld(CountWithholding::Protection));
    }
}

#[test]
fn source_reliability_and_program_floor_both_control_numeric_rate_projection() {
    let names = ["floor", "source", "absent", "flag", "allowed"];
    let history = CountReleaseHistory::new(plan(&names, &[], &names));
    let mut cells = vec![
        input("floor", CountCell::Observed(12), "v1"),
        input("source", CountCell::Observed(25), "v1"),
        input("absent", CountCell::Observed(30), "v1"),
        input("flag", CountCell::Observed(40), "v1"),
        input("allowed", CountCell::Observed(50), "v1"),
    ];
    cells[1].rules.all_age = Some(ReliabilityRule::MinDeaths(40));
    cells[2].cell.rate = RateCell::NotShown(NotShownReason::Unavailable);
    cells[3].cell.rate = RateCell::UnreliableBySource;
    let view = history.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&view, "floor").reliability.as_ref().unwrap().tag().source_state, ReliabilityState::Reliable);
    assert_eq!(row(&view, "floor").rate, ReleaseRate::Withheld(RateWithholding::ProgramMinimumDeaths));
    assert_eq!(row(&view, "source").rate, ReleaseRate::Withheld(RateWithholding::SourceReliability));
    assert_eq!(row(&view, "absent").rate, ReleaseRate::Withheld(RateWithholding::SourceUnavailable));
    assert_eq!(row(&view, "flag").rate, ReleaseRate::Withheld(RateWithholding::SourceReliability));
    assert_eq!(row(&view, "allowed").rate, ReleaseRate::Source {
        value_per_100k_micros: 1_000, ci95_lo_micros: 900, ci95_hi_micros: 1_100,
    });
    for input in &cells { assert!(view.retained_inputs().contains(input)); }
    let mut infant_context = context();
    infant_context.measure = MortalityMeasure::Infant;
    let infant = CountReleaseHistory::new(CountReleasePlan::new(
        infant_context, vec![key("infant")], vec![], vec![key("infant")],
    ).unwrap());
    let mut infant_cells = vec![input("infant", CountCell::Observed(12), "v1")];
    assert_eq!(infant.preview(batch("v1", &infant_cells)).unwrap_err().code(), 728);
    infant_cells[0].rules.infant = Some(ReliabilityRule::MinDeaths(10));
    let view = infant.preview(batch("v1", &infant_cells)).unwrap();
    assert_eq!(view.rows()[0].reliability.as_ref().unwrap().tag().measure, MortalityMeasure::Infant);
    assert_eq!(view.rows()[0].rate, ReleaseRate::Withheld(RateWithholding::ProgramMinimumDeaths));
}

/// The floor is 20 deaths, and what the source calls unreliable stays withheld on either side of it.
#[test]
fn rates_are_released_from_20_deaths_and_only_where_the_source_calls_them_reliable() {
    let names = ["reliable-19", "reliable-20", "unreliable-19", "unreliable-20"];
    let history = CountReleaseHistory::new(plan(&names, &[], &names));
    let mut cells = [19, 20, 19, 20]
        .iter()
        .zip(names)
        .map(|(deaths, name)| input(name, CountCell::Observed(*deaths), "v1"))
        .collect::<Vec<_>>();
    for flagged in &mut cells[2..] {
        flagged.cell.rate = RateCell::UnreliableBySource;
    }
    let view = history.preview(batch("v1", &cells)).unwrap();
    let withheld = |why| ReleaseRate::Withheld(why);
    for (name, deaths, rate) in [
        ("reliable-19", 19, withheld(RateWithholding::ProgramMinimumDeaths)),
        ("reliable-20", 20, ReleaseRate::Source {
            value_per_100k_micros: 1_000, ci95_lo_micros: 900, ci95_hi_micros: 1_100,
        }),
        ("unreliable-19", 19, withheld(RateWithholding::SourceReliability)),
        ("unreliable-20", 20, withheld(RateWithholding::SourceReliability)),
    ] {
        assert_eq!(row(&view, name).count, ReleaseCount::Exact(deaths), "{name}");
        assert_eq!(row(&view, name).rate, rate, "{name}");
    }
}

#[test]
fn complete_input_identity_and_rights_survive_complementary_hiding_and_new_vintages() {
    let mut history = CountReleaseHistory::new(coarse_plan());
    let mut cells = coarse_cells("v1");
    cells[1].rights.obligations.insert(LicenceObligation::NoMarketingUse);
    let first = history.preview(batch("v1", &cells)).unwrap();
    assert!(first.rights().obligations.contains(&LicenceObligation::NoMarketingUse));
    let mut changed = cells.clone();
    changed[1].cell.report_lag_weeks += 1;
    changed[1].cell.revision = Some(-2);
    changed[1].cell.pop_vintage = "another-source-population".into();
    let revised = history.preview(batch("v1", &changed)).unwrap();
    assert_ne!(first.input_digest(), revised.input_digest());
    assert_ne!(first.digest(), revised.digest());
    assert_eq!(row(&first, "neighbour").count, row(&revised, "neighbour").count);
    changed = cells.clone();
    changed[2].cell.source_support = Some((0, 9));
    let support_changed = history.preview(batch("v1", &changed)).unwrap();
    assert_ne!(first.input_digest(), support_changed.input_digest());
    assert_eq!(row(&first, "protected").count, row(&support_changed, "protected").count);
    history.retain(first.clone()).unwrap();
    let next_cells = coarse_cells("v2");
    let next = history.preview(batch("v2", &next_cells)).unwrap();
    assert!(next.rights().dominates(first.rights()));
    assert!(next.rights().obligations.contains(&LicenceObligation::NoMarketingUse));
    assert_eq!(history.retained()[0], first);
}

#[test]
fn full_u64_source_totals_are_preserved_without_arithmetic_overflow_or_imputation() {
    let history = CountReleaseHistory::new(coarse_plan());
    let mut cells = coarse_cells("v1");
    cells[0].cell.count = CountCell::Observed(u64::MAX);
    cells[1].cell.count = CountCell::Observed(u64::MAX - 4);
    let view = history.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&view, "total").count, ReleaseCount::Exact(u64::MAX));
    assert_eq!(row(&view, "neighbour").count,
        ReleaseCount::Withheld(CountWithholding::Protection));
    cells[1].cell.count = CountCell::Observed(u64::MAX);
    cells[2] = input("protected", CountCell::Observed(10), "v1");
    assert_eq!(history.preview(batch("v1", &cells)).unwrap_err().code(), 723);
}

#[test]
fn both_wire_versions_preserve_observations_but_refuse_small_counts_before_masking() {
    // The reader must preserve exact observations for other lanes. Even a
    // masked WONDER input must pass release validation before entering history.
    let mut history =
        CountReleaseHistory::new(plan(&["control", "raw", "suppressed"], &[], &["control"]));
    let fresh = history.clone();
    let previous = [
        input("control", CountCell::Observed(20), "prior"),
        input("raw", CountCell::Observed(11), "prior"),
        protected("suppressed", "prior"),
    ];
    let prior = history.preview(batch("prior", &previous)).unwrap();
    history.retain(prior).unwrap();
    let before = history.clone();
    let exact = CountReleaseHistory::new(plan(&["raw"], &[], &["raw"]));
    for version in [0_u8, 1] {
        // Literal FDSC tags, versions and little-endian fields. Neither the
        // encoder nor its constants supply the expected input to the reader.
        let mut tail = b"FDSC".to_vec();
        tail.extend([version, 0, 1]);
        tail.extend(0_u64.to_le_bytes());
        tail.extend(9_u64.to_le_bytes());
        for n in (0_u64..=10).chain([u64::MAX]) {
            let mut wire = b"FDSC".to_vec();
            wire.extend([version, 0, 0]);
            wire.extend(n.to_le_bytes());
            assert_eq!(
                CountCell::from_canonical_bytes(&wire),
                Ok(CountCell::Observed(n))
            );
            wire.extend_from_slice(&tail);
            for lane in [CountLane::General, CountLane::Wonder] {
                assert!(matches!(
                    CountCell::from_canonical_bytes_for_lane(&wire, lane),
                    Err(CountError::CanonicalDecode { .. })
                ));
            }
            let (raw, rest) =
                CountCell::decode_canonical_for_lane(&wire, CountLane::Wonder).unwrap();
            assert_eq!(raw, CountCell::Observed(n));
            assert_eq!(rest, tail);
            assert_eq!(CountCell::decode_canonical(&wire), Ok((raw, rest)));
            let masked = CountCell::from_canonical_bytes_for_lane(rest, CountLane::Wonder).unwrap();
            assert_eq!(masked, CountCell::Suppressed { lo: 0, hi: 9 });
            let cells = [
                input("control", CountCell::Observed(20), "next"),
                input("raw", raw, "next"),
                input("suppressed", masked, "next"),
            ];
            let preview = fresh.preview(batch("next", &cells));
            if (1..=9).contains(&n) {
                let error = raw.validate_wonder_release().unwrap_err();
                assert_eq!(
                    (error.refusal_code(), error.exit_code()),
                    (Some(255), Some(7))
                );
                assert!(error.fix_hint().contains("Suppressed { lo: 0, hi: 9 }"));
                let refused = preview.unwrap_err();
                assert_eq!((refused.code(), refused.exit_code()), (255, 7));
            } else {
                raw.validate_wonder_release().unwrap();
                let view = preview.unwrap();
                assert_eq!(row(&view, "control").count, ReleaseCount::Exact(20));
                assert_eq!(
                    row(&view, "raw").count,
                    ReleaseCount::Withheld(CountWithholding::Protection)
                );
            }
            // A withheld large count still proves a floor of ten. The same
            // hidden key cannot later support 0..9, even for a source zero
            // that passed the fresh preview. No exact small count may escape.
            let retained = history.preview(batch("next", &cells));
            let requested = exact.preview(batch("next", &cells[1..2]));
            if n <= 9 {
                let error = retained.unwrap_err();
                assert_eq!((error.code(), error.exit_code()), (255, 7));
                assert_eq!(requested.unwrap_err().code(), 255);
            } else {
                assert_eq!(
                    row(&retained.unwrap(), "control").count,
                    ReleaseCount::Exact(20)
                );
                assert_eq!(
                    row(&requested.unwrap(), "raw").count,
                    ReleaseCount::Exact(n)
                );
            }
            assert_eq!(history, before);
        }
    }
}

#[test]
fn malformed_counts_reserved_support_and_bounded_histories_fail_closed() {
    let history = CountReleaseHistory::new(coarse_plan());
    for count in 1..=9 {
        let mut cells = coarse_cells("v1");
        cells[2] = input("protected", CountCell::Observed(count), "v1");
        // Choose a physically consistent source total so raw exact disclosure,
        // rather than a contradictory margin, is the refusal being exercised.
        cells[0].cell.count = CountCell::Observed(96 + count);
        assert_eq!(history.preview(batch("v1", &cells)).unwrap_err().code(), 255);
    }
    // Include the publisher's stated support (1, 9) among the rejected storage
    // intervals. Only the full program interval may enter a release proof.
    let original = history.digest();
    let mut cells = coarse_cells("v1");
    assert_eq!(cells[2].cell.source_support, Some((1, 9)));
    for lo in 0..=9 {
        for hi in 0..=9 {
            cells[2].cell.count = CountCell::Suppressed { lo, hi };
            let preview = history.preview(batch("v1", &cells));
            if (lo, hi) == (0, 9) {
                let view = preview.expect("full support with separate publisher metadata");
                assert_eq!(row(&view, "total").count, ReleaseCount::Exact(100));
                assert_eq!(row(&view, "protected").count,
                    ReleaseCount::Withheld(CountWithholding::Protection));
            } else {
                let err = preview.expect_err("a noncanonical suppressed interval must refuse");
                assert_eq!((err.code(), err.exit_code()), (255, 7), "bounds {lo}..={hi}");
            }
            assert_eq!(history.digest(), original);
            assert!(history.retained().is_empty());
        }
    }
    let reserved = key("\0fdcare-release-aux-v1:pretend");
    assert_eq!(CountReleasePlan::new(context(), vec![reserved.clone()], vec![], vec![reserved])
        .unwrap_err().code(), 271);
    let too_many: Vec<_> = (0..33).map(|index| key(&format!("geo-{index}"))).collect();
    assert_eq!(CountReleasePlan::new(context(), too_many.clone(), vec![], too_many)
        .unwrap_err().code(), 271);
    let mut long_context = context();
    long_context.source_id = "x".repeat(4_097);
    assert_eq!(CountReleasePlan::new(long_context, vec![key("a")], vec![], vec![key("a")])
        .unwrap_err().code(), 271);
    let mut history = CountReleaseHistory::new(plan(&["a"], &[], &["a"]));
    for index in 0..8 {
        let vintage = format!("v{index}");
        let cells = vec![input("a", CountCell::Observed(20), &vintage)];
        let view = history.preview(batch(&vintage, &cells)).unwrap();
        history.retain(view).unwrap();
    }
    let before = history.clone();
    let cells = vec![input("a", CountCell::Observed(20), "v8")];
    assert_eq!(history.preview(batch("v8", &cells)).unwrap_err().code(), 271);
    assert_eq!(history, before);
}

#[test]
fn the_known_large_neighbour_floor_refuses_the_whole_unsafe_mask_without_fallback() {
    let history = CountReleaseHistory::new(coarse_plan());
    let original = history.clone();
    let mut cells = coarse_cells("v1");
    cells[0].cell.count = CountCell::Observed(12);
    cells[1].cell.count = CountCell::Observed(10);
    // Publishing total12 beside the known nonsmall neighbour would narrow the
    // protected cell to0..2. There is no checked view or alternate exact output.
    assert_eq!(history.preview(batch("v1", &cells)).unwrap_err().code(), 255);
    assert_eq!(history, original);
    let explicit_neighbour_mask = CountReleaseHistory::new(plan(
        &["total", "neighbour", "protected", "independent"],
        &[("total", &["neighbour", "protected"])], &["neighbour", "independent"],
    ));
    let neighbour = explicit_neighbour_mask.preview(batch("v1", &cells)).unwrap();
    assert_eq!(row(&neighbour, "neighbour").count, ReleaseCount::Exact(10));
    assert_eq!(row(&neighbour, "total").count, ReleaseCount::Withheld(CountWithholding::Protection));
    assert_eq!(row(&neighbour, "total").source_cell, None);
    assert_eq!(row(&neighbour, "total").reliability, None);
    assert_ne!(neighbour.plan(), history.plan().digest());
    cells[0].cell.count = CountCell::Observed(21);
    cells[1].cell.count = CountCell::Observed(17);
    let positive = history.preview(batch("v1", &cells)).unwrap();
    // Every protected value0..9 now leaves a neighbour between12 and21.
    assert_eq!(row(&positive, "total").count, ReleaseCount::Exact(21));
    assert_eq!(row(&positive, "neighbour").count, ReleaseCount::Withheld(CountWithholding::Protection));
    assert_eq!(row(&positive, "neighbour").source_cell, None);
    assert_eq!(row(&positive, "neighbour").reliability, None);
}

#[test]
fn protected_zero_and_secondary_rows_have_no_distinguishing_point_or_threshold_metadata() {
    let history = CountReleaseHistory::new(coarse_plan());
    let mut cells = coarse_cells("v1");
    cells[0].cell.count = CountCell::Observed(96);
    cells[2] = input("protected", CountCell::Observed(0), "v1");
    cells[2].cell.rate = RateCell::Released {
        value_per_100k_micros: 0, ci95_lo_micros: 0, ci95_hi_micros: 0,
    };
    let zero = history.preview(batch("v1", &cells)).unwrap();
    cells[2] = protected("protected", "v1");
    let suppressed = history.preview(batch("v1", &cells)).unwrap();
    for view in [&zero, &suppressed] {
        for name in ["protected", "neighbour"] {
            let row = row(view, name);
            assert_eq!(row.count, ReleaseCount::Withheld(CountWithholding::Protection));
            assert_eq!(row.source_cell, None);
            assert_eq!(row.reliability, None);
            assert_eq!(row.rate, ReleaseRate::Withheld(RateWithholding::CountWithheld));
        }
        let exact = row(view, "total");
        assert!(exact.source_cell.is_some());
        assert!(exact.reliability.is_some());
    }
    assert_eq!(row(&zero, "protected"), row(&suppressed, "protected"));
    // Internal provenance still distinguishes source zero from suppression.
    assert_ne!(zero.input_digest(), suppressed.input_digest());
}

#[test]
fn accumulated_source_classification_constraints_share_the_s0_variable_bound() {
    let names: Vec<_> = (0..32).map(|index| format!("geo-{index}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let mut history = CountReleaseHistory::new(plan(&names, &[], &names));
    let first: Vec<_> = names.iter().map(|name| input(name, CountCell::Observed(20), "v1")).collect();
    let view = history.preview(batch("v1", &first)).unwrap();
    history.retain(view).unwrap();
    let before = history.clone();
    let next: Vec<_> = names.iter().map(|name| input(name, CountCell::Observed(20), "v2")).collect();
    assert_eq!(history.preview(batch("v2", &next)).unwrap_err().code(), 255);
    assert_eq!(history, before);
}

#[test]
fn the_requested_mask_is_canonical_unique_and_cannot_request_protected_or_missing_cells() {
    let original = coarse_plan();
    let mut reversed = original.release_keys().to_vec();
    reversed.reverse();
    let reordered = CountReleasePlan::new(
        context(), original.universe().to_vec(), original.margins().to_vec(), reversed,
    ).unwrap();
    assert_eq!(original, reordered);
    for mask in [vec![key("total"), key("total")], vec![key("undeclared")]] {
        assert_eq!(CountReleasePlan::new(
            context(), original.universe().to_vec(), original.margins().to_vec(), mask,
        ).unwrap_err().code(), 271);
    }
    let source_cells = coarse_cells("v1");
    let requested_protected = CountReleaseHistory::new(CountReleasePlan::new(
        context(), original.universe().to_vec(), original.margins().to_vec(),
        vec![key("protected")],
    ).unwrap());
    assert_eq!(requested_protected.preview(batch("v1", &source_cells)).unwrap_err().code(), 255);
    let mut zero = source_cells.clone();
    zero[2] = input("protected", CountCell::Observed(0), "v1");
    zero[0].cell.count = CountCell::Observed(96);
    assert_eq!(requested_protected.preview(batch("v1", &zero)).unwrap_err().code(), 255);
    let mut missing = source_cells.clone();
    missing[2] = input("protected", CountCell::MissingShutdown, "v1");
    assert_eq!(requested_protected.preview(batch("v1", &missing)).unwrap_err().code(), 255);
}
