use super::*;
use super::super::{ReleasedCell, ReleasedMargin, guard_255_back_solve};

fn key(geo: &str) -> CellKey {
    CellKey { geo: geo.into(), period: "synthetic-month".into(), stratum: "synthetic-query".into() }
}

fn cell(geo: &str, vintage: &str, count: CountCell) -> ReleasedCell {
    ReleasedCell { key: key(geo), vintage: Digest32::blake3(vintage.as_bytes()), count }
}

fn margin(vintage: &str, total: u64, members: &[&str]) -> ReleasedMargin {
    ReleasedMargin {
        vintage: Digest32::blake3(vintage.as_bytes()), total,
        members: members.iter().map(|value| key(value)).collect(),
    }
}

fn pair(residual: u64) -> CountRelease {
    CountRelease {
        cells: vec![
            cell("known", "v1", CountCell::Observed(20)),
            cell("P", "v1", CountCell::wonder_suppressed()),
            cell("Q", "v1", CountCell::wonder_suppressed()),
        ],
        margins: vec![margin("v1", 20 + residual, &["known", "P", "Q"])],
    }
}

fn refused(release: &CountRelease) {
    let refusal = guard_255_back_solve(release).expect("release must refuse");
    assert_eq!(refusal.code_u16(), 255);
    assert_eq!(refusal.guard, G_BACK_SOLVE);
}

#[test]
fn protected_support_preserves_zero_and_nine_not_just_multiple_values() {
    // Every candidate still has at least one integer solution. Only residual 9
    // keeps the entire program interval for both protected members.
    for residual in 0..=18 {
        let release = pair(residual);
        assert_eq!(guard_255_back_solve(&release).is_none(), residual == 9, "residual={residual}");
    }
    // B+C=10 removes only zero; B+C=15 still has four solutions. Both refuse.
    refused(&pair(10));
    refused(&pair(15));
}

#[test]
fn an_exact_occurrence_cannot_override_historical_protection_without_margins() {
    for observed in [0, 10, 20, u64::MAX] {
        let release = CountRelease {
            cells: vec![cell("P", "old", CountCell::Observed(observed)),
                cell("P", "new", CountCell::wonder_suppressed())],
            margins: vec![],
        };
        refused(&release);
        let reversed = CountRelease { cells: release.cells.into_iter().rev().collect(), margins: vec![] };
        refused(&reversed);
    }
}

#[test]
fn revised_exact_offsets_never_make_a_margin_disappear() {
    let mut release = pair(9);
    release.cells.extend([
        cell("known", "v2", CountCell::Observed(30)),
        cell("P", "v2", CountCell::wonder_suppressed()),
        cell("Q", "v2", CountCell::wonder_suppressed()),
    ]);
    release.margins.push(margin("v2", 39, &["known", "P", "Q"]));
    assert_eq!(guard_255_back_solve(&release), None, "each vintage has its own exact offset");
    release.margins[1].total = 35;
    refused(&release);

    // A changing exact neighbour must not hide the simple P=6 reconstruction.
    let revealed = CountRelease {
        cells: vec![cell("known", "v1", CountCell::Observed(20)),
            cell("known", "v2", CountCell::Observed(30)),
            cell("P", "v1", CountCell::wonder_suppressed()),
            cell("P", "v2", CountCell::wonder_suppressed())],
        margins: vec![margin("v1", 26, &["known", "P"]), margin("v2", 36, &["known", "P"])],
    };
    refused(&revealed);
}

#[test]
fn exact_values_are_not_borrowed_from_another_vintage() {
    let release = CountRelease {
        cells: vec![cell("A", "v1", CountCell::Observed(10)),
            cell("known", "v2", CountCell::Observed(20)),
            cell("P", "v2", CountCell::wonder_suppressed())],
        margins: vec![margin("v2", 29, &["known", "A", "P"])],
    };
    assert_eq!(guard_255_back_solve(&release), None,
        "A has no exact observation in v2; it can complement every P in 0..9");
}

#[test]
fn full_u64_values_are_exact_and_excess_offsets_do_not_wrap() {
    let exact = CountRelease {
        cells: vec![cell("known", "v1", CountCell::Observed(u64::MAX))],
        margins: vec![margin("v1", u64::MAX, &["known"])],
    };
    assert_eq!(guard_255_back_solve(&exact), None);
    let invalid = CountRelease {
        cells: vec![cell("A", "v1", CountCell::Observed(u64::MAX)),
            cell("B", "v1", CountCell::Observed(u64::MAX))],
        margins: vec![margin("v1", u64::MAX, &["A", "B"])],
    };
    refused(&invalid);
    let wide_unknown = CountRelease {
        cells: vec![cell("P", "v1", CountCell::wonder_suppressed()),
            cell("Q", "v1", CountCell::wonder_suppressed())],
        margins: vec![margin("v1", u64::MAX, &["P", "Q", "unreported"])],
    };
    assert_eq!(guard_255_back_solve(&wide_unknown), None,
        "the unreported nonnegative member can absorb the remainder without narrowing P or Q");
}

#[test]
fn margins_themselves_cannot_publish_small_protected_totals() {
    for total in 1..=9 {
        refused(&CountRelease { cells: vec![], margins: vec![margin("v1", total, &["unreported"])] });
    }
    assert_eq!(guard_255_back_solve(&CountRelease {
        cells: vec![cell("zero", "v1", CountCell::Observed(0))],
        margins: vec![margin("v1", 0, &["zero"])],
    }), None);
}

#[test]
fn duplicate_conflicting_observations_and_repeated_members_refuse() {
    refused(&CountRelease {
        cells: vec![cell("A", "v1", CountCell::Observed(10)),
            cell("A", "v1", CountCell::Observed(20))],
        margins: vec![],
    });
    let mut repeated = pair(9);
    repeated.margins[0].members.push(key("P"));
    refused(&repeated);
    let mut duplicate = pair(9);
    duplicate.cells.extend(duplicate.cells.clone());
    duplicate.margins.extend(duplicate.margins.clone());
    assert_eq!(guard_255_back_solve(&duplicate), None, "identical repeated facts add no constraint");
}

#[test]
fn missing_is_an_unknown_and_distinct_support_is_never_merged() {
    let mut release = pair(9);
    release.cells[2].count = CountCell::MissingShutdown;
    assert_eq!(guard_255_back_solve(&release), None, "missing Q is not an observed zero");
    let mut other = cell("P", "v1", CountCell::Observed(20));
    other.key.period = "another-month".into();
    release.cells.push(other);
    let mut other = cell("P", "v1", CountCell::Observed(30));
    other.key.stratum = "another-query".into();
    release.cells.push(other);
    assert_eq!(guard_255_back_solve(&release), None, "the complete CellKey is the support identity");
}

#[test]
fn work_and_input_budgets_fail_closed() {
    let release = pair(9);
    for mut budget in [Budget { nodes: 0, work: WORK_BUDGET }, Budget { nodes: NODE_BUDGET, work: 0 }] {
        assert_eq!(prove(&release, &mut budget), Err(WORK_LIMIT));
    }
    let too_many_cells = CountRelease {
        cells: vec![cell("zero", "v1", CountCell::Observed(0)); MAX_CELLS + 1], margins: vec![],
    };
    refused(&too_many_cells);
    let too_many_margins = CountRelease {
        cells: vec![], margins: vec![margin("v1", 0, &[]); MAX_MARGINS + 1],
    };
    refused(&too_many_margins);
    let too_many_members = CountRelease {
        cells: vec![], margins: vec![ReleasedMargin {
            vintage: Digest32::blake3(b"v1"), total: 20,
            members: vec![key("A"); MAX_MEMBER_REFERENCES + 1],
        }],
    };
    refused(&too_many_members);
    let too_many_variables = CountRelease {
        cells: vec![], margins: vec![ReleasedMargin {
            vintage: Digest32::blake3(b"v1"), total: 1_000,
            members: (0..=MAX_VARIABLES).map(|index| key(&format!("X{index}"))).collect(),
        }],
    };
    refused(&too_many_variables);
    let mut oversized_key = pair(9);
    oversized_key.cells[0].key.geo = "X".repeat(MAX_KEY_FIELD_BYTES + 1);
    refused(&oversized_key);
    assert_eq!(guard_255_back_solve(&release), None, "the valid positive control remains usable");
}

#[test]
fn equivalent_orderings_keep_the_same_proof_result() {
    let mut release = pair(9);
    release.margins.push(margin("v1", 29, &["Q", "known", "P"]));
    assert_eq!(guard_255_back_solve(&release), None);
    release.cells.reverse();
    release.margins.reverse();
    for margin in &mut release.margins { margin.members.reverse(); }
    assert_eq!(guard_255_back_solve(&release), None);
}

#[test]
fn small_declared_systems_match_an_independent_full_support_oracle() {
    // Exhaustively enumerate the small integer cube independently of the proof
    // algorithm. Every visible margin includes a known 20-count offset.
    let mut state = 0x8e31_a6c4_9b72_d501_u64;
    let mut next = || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 32) as usize
    };
    for _ in 0..512 {
        let equations: Vec<_> = (0..next() % 4).map(|_| (next() % 7 + 1, next() % 28)).collect();
        let mut support = [[false; 10]; 3];
        for a in 0..10 {
            for b in 0..10 {
                for c in 0..10 {
                    let values = [a, b, c];
                    if equations.iter().all(|&(mask, total)| {
                        values.iter().enumerate().filter(|(i, _)| mask & (1_usize << *i) != 0)
                            .map(|(_, value)| *value).sum::<usize>() == total
                    }) {
                        for (index, value) in values.into_iter().enumerate() { support[index][value] = true; }
                    }
                }
            }
        }
        let expected = support.iter().flatten().all(|value| *value);
        let mut release = CountRelease {
            cells: vec![cell("known", "v1", CountCell::Observed(20)),
                cell("P", "v1", CountCell::wonder_suppressed()),
                cell("Q", "v1", CountCell::wonder_suppressed()),
                cell("R", "v1", CountCell::wonder_suppressed())], margins: vec![],
        };
        for &(mask, total) in &equations {
            let mut members = vec!["known"];
            for (index, name) in ["P", "Q", "R"].into_iter().enumerate() {
                if mask & (1 << index) != 0 { members.push(name); }
            }
            release.margins.push(margin("v1", 20 + total as u64, &members));
        }
        assert_eq!(guard_255_back_solve(&release).is_none(), expected, "equations={equations:?}");
    }
}
