//! Independent bounded minute search for KA-DC-28. No scheduling or timing
//! helpers from the implementation are used to construct the reference result.
#![forbid(unsafe_code)]

use fdcare_world::ops::retort::{
    CremationJob, RetortConfig, ThermalState, TwoRetortSolution, evaluate_single_retort,
    solve_two_retort_hot_loading,
};

type Key = (u32, usize, usize);
type Score = (u32, u32, Vec<Key>);

fn defaults() -> [RetortConfig; 2] {
    [
        RetortConfig::default_cold(true),
        RetortConfig::default_cold(false),
    ]
}

fn large_pair(first: u32, second: u32) -> [CremationJob; 2] {
    [
        CremationJob::bariatric("a", first),
        CremationJob::bariatric("b", second),
    ]
}

// Check the proposed cycles from their public fields, including prep intervals.
fn score(
    machines: [RetortConfig; 2],
    jobs: &[CremationJob],
    solution: &TwoRetortSolution,
) -> Score {
    let mut seen = vec![false; jobs.len()];
    let mut last = [None, None];
    let mut fuel = 0;
    let mut cold = 0;
    let mut key = Vec::new();
    for c in &solution.schedule {
        let r = c.retort_index;
        let m = machines[r];
        let job = &jobs[c.job_index];
        assert!(!seen[c.job_index]);
        seen[c.job_index] = true;
        assert_eq!(c.job_id, job.job_id);
        assert!(m.bariatric_capable || !job.requires_bariatric);
        assert!(c.cycle_start_min >= job.ready_at_min);
        assert_eq!(c.cycle_end_min - c.cycle_start_min, job.duration_min);
        let free = last[r].map_or(0, |end| end + m.hot_load_turnaround_min);
        assert!(c.cycle_start_min >= free);
        let hot = (last[r].is_some() || m.initial_state == ThermalState::Warm)
            && c.cycle_start_min - last[r].unwrap_or(0) <= m.warm_hold_window_min;
        assert_eq!(c.hot_loaded, hot);
        if hot {
            assert!(c.preheat_start_min.is_none());
            assert_eq!(c.therms_used, 12);
        } else {
            let start = c.preheat_start_min.unwrap();
            assert!(start >= free);
            assert_eq!(c.cycle_start_min - start, m.cold_preheat_min);
            assert_eq!(c.therms_used, 33);
            cold += 1;
        }
        fuel += c.therms_used;
        last[r] = Some(c.cycle_end_min);
        key.push((c.cycle_start_min, r, c.job_index));
    }
    assert!(seen.into_iter().all(|x| x));
    assert!(key.is_sorted());
    let finish = last.into_iter().flatten().max().unwrap_or(0);
    assert_eq!(solution.makespan_min, finish);
    assert_eq!(solution.total_therms, fuel);
    assert_eq!(solution.cold_starts, cold);
    assert_eq!(solution.hot_loaded_cycles, jobs.len() - cold);
    (finish, fuel, key)
}

struct MinuteSearch<'a> {
    machines: [RetortConfig; 2],
    jobs: &'a [CremationJob],
    horizon: u32,
    best: Option<Score>,
}

impl MinuteSearch<'_> {
    // Insert the next job chronologically, branching over both machines, all
    // unscheduled jobs and every integer start. A known feasible finish bounds
    // the search, and ties remain live until fuel and the entire key are checked.
    fn visit(&mut self, last: [Option<u32>; 2], fuel: u32, key: &mut Vec<Key>) {
        if key.len() == self.jobs.len() {
            let end = last.into_iter().flatten().max().unwrap_or(0);
            if self
                .best
                .as_ref()
                .is_none_or(|b| (end, fuel, key.as_slice()) < (b.0, b.1, b.2.as_slice()))
            {
                self.best = Some((end, fuel, key.clone()));
            }
            return;
        }
        for j in 0..self.jobs.len() {
            if key.iter().any(|&(_, _, job)| j == job) {
                continue;
            }
            let job = &self.jobs[j];
            for (r, m) in self.machines.into_iter().enumerate() {
                if job.requires_bariatric && !m.bariatric_capable {
                    continue;
                }
                let prev = last[r].unwrap_or(0);
                let free = if last[r].is_none() {
                    0
                } else {
                    prev + m.hot_load_turnaround_min
                };
                let release = job
                    .ready_at_min
                    .max(free)
                    .max(key.last().map_or(0, |k| k.0));
                for start in release..=self.horizon {
                    let end = start + job.duration_min;
                    if end > self.best.as_ref().map_or(self.horizon, |b| b.0) {
                        break;
                    }
                    let next = (start, r, j);
                    if key.last().is_some_and(|&k| k >= next) {
                        continue;
                    }
                    let hot = (last[r].is_some() || m.initial_state == ThermalState::Warm)
                        && start - prev <= m.warm_hold_window_min;
                    if !hot && start - free < m.cold_preheat_min {
                        continue;
                    }
                    let mut ends = last;
                    ends[r] = Some(end);
                    key.push(next);
                    self.visit(ends, fuel + if hot { 12 } else { 33 }, key);
                    key.pop();
                }
            }
        }
    }
}

fn compare_with_minutes(machines: [RetortConfig; 2], jobs: &[CremationJob], horizon: u32) -> Score {
    let mut search = MinuteSearch {
        machines,
        jobs,
        horizon,
        best: None,
    };
    search.visit([None; 2], 0, &mut Vec::new());
    let exact = solve_two_retort_hot_loading(machines, jobs).unwrap();
    let answer = score(machines, jobs, &exact);
    assert_eq!(Some(&answer), search.best.as_ref(), "{machines:?} {jobs:?}");
    answer
}

#[test]
fn a_later_first_cycle_saves_fuel_or_finishes_earlier() {
    for (preheat, window, ready, first, finish, eager_finish) in
        [(45, 60, 300, 60, 480, 480), (90, 30, 301, 91, 481, 540)]
    {
        let mut m = defaults();
        m[0].cold_preheat_min = preheat;
        m[0].warm_hold_window_min = window;
        let jobs = large_pair(0, ready);
        let eager = evaluate_single_retort(0, m[0], &jobs, &[0, 1]).unwrap();
        assert_eq!((eager.0, eager.1), (eager_finish, 66));
        assert_eq!(
            compare_with_minutes(m, &jobs, eager_finish),
            (finish, 45, vec![(first, 0, 0), (ready, 0, 1)])
        );
    }
}

#[test]
fn all_663_release_pairs_match_the_minute_oracle_and_tightening_never_helps() {
    let mut previous_row = vec![None; 51];
    let mut count = 0;
    for a in (0..=60).step_by(5) {
        let mut left = None;
        for (column, b) in (200..=450).step_by(5).enumerate() {
            // Running A then B with an extra 45 minutes for setup is always feasible.
            let upper = (a.max(45) + 180 + 45).max(b) + 180;
            let answer = compare_with_minutes(defaults(), &large_pair(a, b), upper);
            let objective = (answer.0, answer.1);
            for earlier in [left, previous_row[column]].into_iter().flatten() {
                assert!(earlier <= objective, "release pair {a}, {b}");
            }
            left = Some(objective);
            previous_row[column] = left;
            count += 1;
        }
    }
    assert_eq!(count, 663);
}

#[test]
fn minute_oracle_checks_whole_runs_initial_warmth_turnaround_and_global_ties() {
    for warm in [false, true] {
        for (preheat, turn, hold) in [(0, 0, 0), (3, 0, 2), (5, 1, 3), (2, 3, 1), (3, 2, 2)] {
            let config = RetortConfig {
                initial_state: if warm {
                    ThermalState::Warm
                } else {
                    ThermalState::Cold
                },
                cold_preheat_min: preheat,
                hot_load_turnaround_min: turn,
                warm_hold_window_min: hold,
                bariatric_capable: true,
            };
            for (b, c) in [(0, 0), (1, 3), (2, 8), (6, 11), (9, 15)] {
                let mut jobs = [
                    CremationJob::standard("A", 0),
                    CremationJob::standard("B", b),
                    CremationJob::standard("C", c),
                ];
                for (job, duration) in jobs.iter_mut().zip([2, 1, 3]) {
                    job.duration_min = duration;
                    job.requires_bariatric = true;
                }
                let other = RetortConfig {
                    bariatric_capable: false,
                    initial_state: ThermalState::Warm,
                    ..config
                };
                compare_with_minutes([config, other], &jobs, 32);
                jobs[0].requires_bariatric = false;
                jobs[1].requires_bariatric = false;
                compare_with_minutes([config, other], &jobs, 32);
            }
        }
    }
}

#[test]
fn a_non_bottleneck_order_can_finish_later_and_win_the_global_tie() {
    let mut jobs = [
        CremationJob::bariatric("long", 0),
        CremationJob::standard("first", 1),
        CremationJob::standard("second", 4),
    ];
    jobs[0].duration_min = 6;
    jobs[1].duration_min = 1;
    jobs[2].duration_min = 1;
    let m = RetortConfig {
        initial_state: ThermalState::Warm,
        cold_preheat_min: 3,
        warm_hold_window_min: 1,
        hot_load_turnaround_min: 0,
        bariatric_capable: true,
    };
    // R1 cold at 3 then hot at 4 finishes at 5. Hot at 1 then cold at 5
    // uses the same fuel and finishes at 6, still on time beside R0's job.
    // The earlier first start must win the tie.
    let machines = [
        m,
        RetortConfig {
            bariatric_capable: false,
            ..m
        },
    ];
    assert_eq!(
        compare_with_minutes(machines, &jobs, 6),
        (6, 57, vec![(0, 0, 0), (1, 1, 1), (5, 1, 2)])
    );
}

#[test]
fn ties_limit_capability_and_far_future_arithmetic_are_bounded() {
    let standard = RetortConfig::default_cold(false);
    let pair = large_pair(0, 0);
    assert_eq!(
        solve_two_retort_hot_loading([standard; 2], &pair)
            .unwrap_err()
            .code(),
        152
    );
    let simultaneous = [
        CremationJob::standard("z", 0),
        CremationJob::standard("a", 0),
    ];
    let tied = solve_two_retort_hot_loading(defaults(), &simultaneous).unwrap();
    assert_eq!(
        score(defaults(), &simultaneous, &tied),
        (165, 66, vec![(45, 0, 0), (45, 1, 1)])
    );
    assert_eq!(tied.schedules_evaluated, 6);
    assert_eq!(
        solve_two_retort_hot_loading(defaults(), &[])
            .unwrap()
            .schedules_evaluated,
        1
    );
    let impossible = [CremationJob::standard("no finish", u32::MAX - 119)];
    assert!(solve_two_retort_hot_loading(defaults(), &impossible).is_err());
    let fits = [
        CremationJob::standard("edge", u32::MAX - 120),
        CremationJob::standard("other", 0),
    ];
    let exact = solve_two_retort_hot_loading(defaults(), &fits).unwrap();
    assert_eq!(score(defaults(), &fits, &exact).0, u32::MAX);
    let mut jobs: Vec<_> = (0..8)
        .map(|i| CremationJob::standard(i.to_string(), 4_000_000_000))
        .collect();
    let started = std::time::Instant::now();
    let exact = solve_two_retort_hot_loading(defaults(), &jobs).unwrap();
    eprintln!(
        "8-job solve at minute 4 billion: {:?}, {} order pairs",
        started.elapsed(),
        exact.schedules_evaluated
    );
    assert_eq!(score(defaults(), &jobs, &exact).0, 4_000_000_480);
    assert_eq!(exact.schedules_evaluated, 9 * 40_320);
    assert_eq!(exact.total_therms, 138);
    assert_eq!(
        exact,
        solve_two_retort_hot_loading(defaults(), &jobs).unwrap()
    );
    jobs.push(CremationJob::standard("ninth", 0));
    assert!(solve_two_retort_hot_loading(defaults(), &jobs).is_err());
}
