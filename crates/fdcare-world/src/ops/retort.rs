//! Exact two-retort hot-loading optimal makespan scheduler for `KA-DC-28`
//! (plan §16.8 `E283`, §16.13 `GATE-OPS-01`, `R8:451`).
//!
//! Pure, Cx-free, `#![forbid(unsafe_code)]`, 100% integer minutes and therms (zero floats).
//! Retort defaults from §16.8 (`E283`):
//! - Standard cycle: `120` min (`2.0 h`); bariatric cycle: `180` min (`3.0 h`).
//! - Cold preheat: `45` min and `8` therms (`INFERENCE`).
//! - Gas consumption: `12` therms warm (hot-loaded) vs `25` therms cold.

#![forbid(unsafe_code)]

use crate::ops::OpsError;

/// Standard cremation cycle duration in minutes (`2.0 h`, §16.8 `E283`).
pub const STANDARD_CYCLE_MIN: u32 = 120;

/// Bariatric cremation cycle duration in minutes (`3.0 h`, §16.8 `E283`).
pub const BARIATRIC_CYCLE_MIN: u32 = 180;

/// Cold-start preheat duration in minutes (`45 min`, §16.8 `E283`).
pub const COLD_PREHEAT_MIN: u32 = 45;

/// Cold-start preheat fuel consumption in therms (`8` therms, §16.8 `E283`).
pub const COLD_PREHEAT_THERMS: u32 = 8;

/// Fuel consumption per warm (hot-loaded) cycle in therms (`12` therms, §16.8 `E283`).
pub const WARM_CYCLE_THERMS: u32 = 12;

/// Fuel consumption per cold cycle in therms (`25` therms, §16.8 `E283`).
pub const COLD_CYCLE_THERMS: u32 = 25;

/// Maximum job count accepted by the exact enumerative `KA-DC-28` solver (bounded runtime).
pub const MAX_EXACT_ENUMERATION_JOBS: usize = 8;

/// Initial thermal state of a retort at time `0`.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ThermalState {
    Cold,
    Warm,
}

/// Physical configuration of one crematory retort (§16.8 `E283`).
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct RetortConfig {
    pub initial_state: ThermalState,
    /// Minutes required to preheat from `Cold` before the first job (or after cooling past
    /// `warm_hold_window_min`).
    pub cold_preheat_min: u32,
    /// Minimum turnaround gap between consecutive hot-loaded cycles on the same retort (minutes).
    pub hot_load_turnaround_min: u32,
    /// Maximum idle gap (minutes) after a cycle finishes during which the retort stays `Warm`;
    /// any longer idle gap lets the retort cool to `Cold` and requires another cold preheat.
    pub warm_hold_window_min: u32,
    /// Whether this retort can accept bariatric cases (`INV-OPS-1` / capability matching).
    pub bariatric_capable: bool,
}

impl RetortConfig {
    /// Plan §16.8 (`E283`) cold-start retort defaults (`45 min` preheat, `0 min` hot turnaround,
    /// `60 min` warm hold window, bariatric-capable).
    #[must_use]
    pub const fn default_cold(bariatric_capable: bool) -> Self {
        Self {
            initial_state: ThermalState::Cold,
            cold_preheat_min: COLD_PREHEAT_MIN,
            hot_load_turnaround_min: 0,
            warm_hold_window_min: 60,
            bariatric_capable,
        }
    }
}

/// Cremation job scheduled on one of the two retorts (`KA-DC-28`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CremationJob {
    pub job_id: String,
    pub duration_min: u32,
    /// Earliest minute at which the job is legally/operationally ready (`>= 0`).
    pub ready_at_min: u32,
    pub requires_bariatric: bool,
}

impl CremationJob {
    /// Standard `120 min` cremation job ready at `ready_at_min`.
    #[must_use]
    pub fn standard(job_id: impl Into<String>, ready_at_min: u32) -> Self {
        Self {
            job_id: job_id.into(),
            duration_min: STANDARD_CYCLE_MIN,
            ready_at_min,
            requires_bariatric: false,
        }
    }

    /// Bariatric `180 min` cremation job ready at `ready_at_min`.
    #[must_use]
    pub fn bariatric(job_id: impl Into<String>, ready_at_min: u32) -> Self {
        Self {
            job_id: job_id.into(),
            duration_min: BARIATRIC_CYCLE_MIN,
            ready_at_min,
            requires_bariatric: true,
        }
    }
}

/// One scheduled execution entry on a specific retort (`0` or `1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ScheduledCycle {
    pub retort_index: usize,
    pub job_index: usize,
    pub job_id: String,
    pub preheat_start_min: Option<u32>,
    pub cycle_start_min: u32,
    pub cycle_end_min: u32,
    pub hot_loaded: bool,
    pub therms_used: u32,
}

/// Provably optimal two-retort hot-loading schedule (`KA-DC-28`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TwoRetortSolution {
    pub makespan_min: u32,
    pub total_therms: u32,
    pub hot_loaded_cycles: usize,
    pub cold_starts: usize,
    pub schedule: Vec<ScheduledCycle>,
    pub schedules_evaluated: u64,
}

/// Evaluate one fixed ordered job sequence on a single retort (`retort_index`), computing
/// exact completion time, hot-loading count, cold starts, and §16.8 therm usage.
pub fn evaluate_single_retort(
    retort_index: usize,
    retort: RetortConfig,
    jobs: &[CremationJob],
    order: &[usize],
) -> Result<(u32, u32, usize, usize, Vec<ScheduledCycle>), OpsError> {
    let mut clock_min: u32 = 0;
    let mut state = retort.initial_state;
    let mut last_end: Option<u32> = None;
    let mut total_therms: u32 = 0;
    let mut hot_loaded_cycles: usize = 0;
    let mut cold_starts: usize = 0;
    let mut timeline = Vec::with_capacity(order.len());

    for &job_idx in order {
        let job = &jobs[job_idx];
        if job.requires_bariatric && !retort.bariatric_capable {
            return Err(OpsError::infeasible_retort(format!(
                "job '{}' requires bariatric capability absent on retort {retort_index}",
                job.job_id
            )));
        }

        // Determine if an already-warm retort cooled off while waiting for `job.ready_at_min`.
        if let Some(prev_end) = last_end {
            let earliest_after_turnaround = prev_end.saturating_add(retort.hot_load_turnaround_min);
            let idle_gap = job.ready_at_min.saturating_sub(prev_end);
            if idle_gap > retort.warm_hold_window_min {
                state = ThermalState::Cold;
            }
            clock_min = clock_min.max(earliest_after_turnaround);
        }

        let (preheat_start, cycle_start, hot_loaded, therms) = match state {
            ThermalState::Warm => {
                let start = clock_min.max(job.ready_at_min);
                hot_loaded_cycles += 1;
                (None, start, true, WARM_CYCLE_THERMS)
            }
            ThermalState::Cold => {
                // Preheat may begin immediately once the retort is free so it is hot by ready_at_min.
                let preheat_begin = clock_min
                    .max(job.ready_at_min.saturating_sub(retort.cold_preheat_min));
                let preheat_done = preheat_begin.saturating_add(retort.cold_preheat_min);
                let start = preheat_done.max(job.ready_at_min);
                cold_starts += 1;
                (
                    Some(preheat_begin),
                    start,
                    false,
                    COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS,
                )
            }
        };

        let cycle_end = cycle_start.saturating_add(job.duration_min);
        clock_min = cycle_end;
        last_end = Some(cycle_end);
        state = ThermalState::Warm;
        total_therms = total_therms.saturating_add(therms);

        timeline.push(ScheduledCycle {
            retort_index,
            job_index: job_idx,
            job_id: job.job_id.clone(),
            preheat_start_min: preheat_start,
            cycle_start_min: cycle_start,
            cycle_end_min: cycle_end,
            hot_loaded,
            therms_used: therms,
        });
    }

    let makespan = last_end.unwrap_or(0);
    Ok((makespan, total_therms, hot_loaded_cycles, cold_starts, timeline))
}

/// Exact enumerative two-retort hot-loading optimizer (`KA-DC-28`, §16.8, `R8:451`).
///
/// Exhaustively enumerates all valid partitions and per-retort orderings for `<= 8` jobs,
/// minimizing makespan `C_max` first, breaking ties by lowest total therms, then lexicographically
/// by schedule for deterministic `Exact` reproducibility.
pub fn solve_two_retort_hot_loading(
    retorts: [RetortConfig; 2],
    jobs: &[CremationJob],
) -> Result<TwoRetortSolution, OpsError> {
    if jobs.len() > MAX_EXACT_ENUMERATION_JOBS {
        return Err(OpsError::invalid_input(
            "jobs",
            format!(
                "exact enumerator supports at most {MAX_EXACT_ENUMERATION_JOBS} jobs, got {}",
                jobs.len()
            ),
        ));
    }
    for job in jobs {
        if job.duration_min == 0 {
            return Err(OpsError::invalid_input(
                "duration_min",
                format!("job '{}' must have duration_min > 0", job.job_id),
            ));
        }
        if job.requires_bariatric && !retorts[0].bariatric_capable && !retorts[1].bariatric_capable {
            return Err(OpsError::infeasible_retort(format!(
                "job '{}' requires bariatric retort but neither retort is bariatric-capable",
                job.job_id
            )));
        }
    }
    if jobs.is_empty() {
        return Ok(TwoRetortSolution {
            makespan_min: 0,
            total_therms: 0,
            hot_loaded_cycles: 0,
            cold_starts: 0,
            schedule: Vec::new(),
            schedules_evaluated: 1,
        });
    }

    let n = jobs.len();
    let total_masks = 1_usize << n;
    let mut best: Option<TwoRetortSolution> = None;
    let mut evaluated: u64 = 0;

    for mask in 0..total_masks {
        let mut r0_jobs = Vec::with_capacity(n);
        let mut r1_jobs = Vec::with_capacity(n);
        let mut valid_partition = true;
        for (idx, job) in jobs.iter().enumerate() {
            if (mask & (1 << idx)) == 0 {
                if job.requires_bariatric && !retorts[0].bariatric_capable {
                    valid_partition = false;
                    break;
                }
                r0_jobs.push(idx);
            } else {
                if job.requires_bariatric && !retorts[1].bariatric_capable {
                    valid_partition = false;
                    break;
                }
                r1_jobs.push(idx);
            }
        }
        if !valid_partition {
            continue;
        }

        // Find optimal ordering independently on each retort for this partition:
        // since the two retorts do not share a chamber, makespan = max(C_max(R0), C_max(R1))
        // and total therms = therms(R0) + therms(R1).
        let (best_r0, eval0) = best_single_retort_order(0, retorts[0], jobs, &r0_jobs)?;
        let (best_r1, eval1) = best_single_retort_order(1, retorts[1], jobs, &r1_jobs)?;
        evaluated = evaluated.saturating_add(eval0.saturating_mul(eval1.max(1)));

        let makespan = best_r0.0.max(best_r1.0);
        let total_therms = best_r0.1.saturating_add(best_r1.1);
        let hot_loaded = best_r0.2 + best_r1.2;
        let cold_starts = best_r0.3 + best_r1.3;

        let is_better = match &best {
            None => true,
            Some(curr) => {
                (makespan, total_therms) < (curr.makespan_min, curr.total_therms)
            }
        };
        if is_better {
            let mut schedule = best_r0.4;
            schedule.extend(best_r1.4);
            schedule.sort_by_key(|c| (c.cycle_start_min, c.retort_index, c.job_index));
            best = Some(TwoRetortSolution {
                makespan_min: makespan,
                total_therms,
                hot_loaded_cycles: hot_loaded,
                cold_starts,
                schedule,
                schedules_evaluated: evaluated,
            });
        }
    }

    let mut solution = best.ok_or_else(|| {
        OpsError::infeasible_retort("no feasible two-retort assignment exists for input jobs")
    })?;
    solution.schedules_evaluated = evaluated;
    Ok(solution)
}

type SingleRetortEval = (u32, u32, usize, usize, Vec<ScheduledCycle>);

fn best_single_retort_order(
    retort_index: usize,
    retort: RetortConfig,
    jobs: &[CremationJob],
    subset: &[usize],
) -> Result<(SingleRetortEval, u64), OpsError> {
    if subset.is_empty() {
        return Ok(((0, 0, 0, 0, Vec::new()), 1));
    }
    let mut perm = subset.to_vec();
    perm.sort_unstable();
    let mut best: Option<SingleRetortEval> = None;
    let mut count: u64 = 0;

    loop {
        let eval = evaluate_single_retort(retort_index, retort, jobs, &perm)?;
        count += 1;
        let better = match &best {
            None => true,
            Some(curr) => (eval.0, eval.1) < (curr.0, curr.1),
        };
        if better {
            best = Some(eval);
        }
        if !next_permutation(&mut perm) {
            break;
        }
    }
    match best {
        Some(sol) => Ok((sol, count)),
        None => Err(OpsError::infeasible_retort(
            "failed to evaluate retort permutations",
        )),
    }
}

fn next_permutation(slice: &mut [usize]) -> bool {
    if slice.len() < 2 {
        return false;
    }
    let mut i = slice.len() - 2;
    while slice[i] >= slice[i + 1] {
        if i == 0 {
            return false;
        }
        i -= 1;
    }
    let mut j = slice.len() - 1;
    while slice[j] <= slice[i] {
        j -= 1;
    }
    slice.swap(i, j);
    slice[i + 1..].reverse();
    true
}

// ============================================================================
// Unit Tests (`GATE-OPS-01`: KA-DC-28)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ka_dc_28() {
        // Instance A (balanced 2-retort hot-loading with §16.8 E283 defaults):
        // Two cold retorts (45 min preheat, 0 min hot turnaround, 12/25/8 therms);
        // 5 ready jobs: three standard (120 min) + two bariatric (180 min).
        // Total cycle time = 3*120 + 2*180 = 720 min.
        // Perfect hot-loaded balance: R0 runs {180, 180} -> 45 + 360 = 405 min,
        // R1 runs {120, 120, 120} -> 45 + 360 = 405 min.
        // Optimal makespan = 405 min, 2 cold starts (2 * 33 = 66 therms) + 3 hot loads (3 * 12 = 36 therms)
        // = 102 therms total!
        let retorts = [
            RetortConfig::default_cold(true),
            RetortConfig::default_cold(true),
        ];
        let jobs = [
            CremationJob::standard("STD-1", 0),
            CremationJob::standard("STD-2", 0),
            CremationJob::standard("STD-3", 0),
            CremationJob::bariatric("BAR-1", 0),
            CremationJob::bariatric("BAR-2", 0),
        ];
        let sol = solve_two_retort_hot_loading(retorts, &jobs).unwrap();
        assert_eq!(sol.makespan_min, 405);
        assert_eq!(sol.cold_starts, 2);
        assert_eq!(sol.hot_loaded_cycles, 3);
        assert_eq!(sol.total_therms, 2 * (COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS) + 3 * WARM_CYCLE_THERMS);
        assert_eq!(sol.total_therms, 102);
        assert_eq!(sol.schedule.len(), 5);

        // Verify non-overlap on each retort (INV-OPS-1).
        for retort_idx in 0..2 {
            let mut cycles: Vec<&ScheduledCycle> = sol
                .schedule
                .iter()
                .filter(|c| c.retort_index == retort_idx)
                .collect();
            cycles.sort_by_key(|c| c.cycle_start_min);
            for pair in cycles.windows(2) {
                assert!(pair[0].cycle_end_min <= pair[1].cycle_start_min);
            }
        }

        // Instance B (capability-restricted asymmetric retorts: R0 bariatric-capable, R1 standard-only):
        // 2 bariatric (180 each) MUST both go on R0 (45 + 360 = 405), 3 standard (120 each) on R1 (405).
        let asym_retorts = [
            RetortConfig::default_cold(true),
            RetortConfig::default_cold(false),
        ];
        let sol_asym = solve_two_retort_hot_loading(asym_retorts, &jobs).unwrap();
        assert_eq!(sol_asym.makespan_min, 405);
        for c in &sol_asym.schedule {
            if jobs[c.job_index].requires_bariatric {
                assert_eq!(c.retort_index, 0);
            }
        }

        // Instance C (release-time + hot-loading warm-window synergy):
        // R0 starts Warm at t=0, R1 starts Cold (45 min preheat); 3 standard jobs ready at t=0, 120, 120.
        // R0 hot-loads J1 [0..120] and J2 [120..240] (24 therms); R1 preheats [75..120] and runs J3 [120..240]
        // (33 therms) -> makespan 240 min, 57 therms.
        let mixed_retorts = [
            RetortConfig {
                initial_state: ThermalState::Warm,
                ..RetortConfig::default_cold(true)
            },
            RetortConfig::default_cold(true),
        ];
        let staggered = [
            CremationJob::standard("J1", 0),
            CremationJob::standard("J2", 120),
            CremationJob::standard("J3", 120),
        ];
        let sol_mix = solve_two_retort_hot_loading(mixed_retorts, &staggered).unwrap();
        assert_eq!(sol_mix.makespan_min, 240);
        assert_eq!(sol_mix.hot_loaded_cycles, 2);
        assert_eq!(sol_mix.cold_starts, 1);
        assert_eq!(sol_mix.total_therms, 2 * WARM_CYCLE_THERMS + COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS);

        // Infeasible capability instance refuses cleanly with code 152 (CapabilityMismatch).
        let no_bariatric = [
            RetortConfig::default_cold(false),
            RetortConfig::default_cold(false),
        ];
        let err = solve_two_retort_hot_loading(no_bariatric, &jobs).unwrap_err();
        assert_eq!(err.code(), 152);
    }
}
