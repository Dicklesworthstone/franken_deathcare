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
    /// An initially warm retort has the same hold window measured from time `0`.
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
    /// Feasible pairs of per-retort job orders represented by the search.
    /// Counts each order pair once, independent of possible start times.
    pub schedules_evaluated: u64,
}

/// Evaluate one fixed ordered job sequence on a single retort (`retort_index`), computing
/// earliest-start completion time, hot-loading count, cold starts, and §16.8 therm usage.
/// This first-come baseline never deliberately waits to preserve a later hot load.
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
    let mut seen = vec![false; jobs.len()];

    for &job_idx in order {
        let job = jobs.get(job_idx).ok_or_else(|| {
            OpsError::invalid_input(
                "order",
                format!("job index {job_idx} out of bounds for {} jobs", jobs.len()),
            )
        })?;
        if seen[job_idx] {
            return Err(OpsError::invalid_input(
                "order",
                format!(
                    "duplicate job index {job_idx} ('{}') in retort order",
                    job.job_id
                ),
            ));
        }
        seen[job_idx] = true;
        if job.duration_min == 0 {
            return Err(OpsError::invalid_input(
                "duration_min",
                format!("job '{}' must have duration_min > 0", job.job_id),
            ));
        }
        if job.requires_bariatric && !retort.bariatric_capable {
            return Err(OpsError::infeasible_retort(format!(
                "job '{}' requires bariatric capability absent on retort {retort_index}",
                job.job_id
            )));
        }

        // Determine if an already-warm retort cooled off between cycles (including mandatory
        // hot-load turnaround time before the next load can enter the chamber).
        if let Some(prev_end) = last_end {
            let earliest_after_turnaround = prev_end
                .checked_add(retort.hot_load_turnaround_min)
                .ok_or_else(|| {
                    OpsError::invalid_input(
                        "hot_load_turnaround_min",
                        "retort turnaround time overflowed u32 minutes",
                    )
                })?;
            let earliest_start = earliest_after_turnaround.max(job.ready_at_min);
            let idle_gap = earliest_start.saturating_sub(prev_end);
            if idle_gap > retort.warm_hold_window_min {
                state = ThermalState::Cold;
            }
            clock_min = clock_min.max(earliest_after_turnaround);
        } else if job.ready_at_min > retort.warm_hold_window_min {
            // Initial warmth is available at time zero, not indefinitely until the first
            // arrival. Use the ordinary cold-start path once that initial hold expires.
            state = ThermalState::Cold;
        }

        let (preheat_start, cycle_start, hot_loaded, therms) = match state {
            ThermalState::Warm => {
                let start = clock_min.max(job.ready_at_min);
                hot_loaded_cycles += 1;
                (None, start, true, WARM_CYCLE_THERMS)
            }
            ThermalState::Cold => {
                // Preheat may begin immediately once the retort is free so it is hot by ready_at_min.
                let preheat_begin =
                    clock_min.max(job.ready_at_min.saturating_sub(retort.cold_preheat_min));
                let preheat_done = preheat_begin
                    .checked_add(retort.cold_preheat_min)
                    .ok_or_else(|| {
                        OpsError::invalid_input(
                            "cold_preheat_min",
                            "retort preheat completion overflowed u32 minutes",
                        )
                    })?;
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

        let cycle_end = cycle_start.checked_add(job.duration_min).ok_or_else(|| {
            OpsError::invalid_input(
                "duration_min",
                "retort cycle completion overflowed u32 minutes",
            )
        })?;
        clock_min = cycle_end;
        last_end = Some(cycle_end);
        state = ThermalState::Warm;
        total_therms = total_therms.checked_add(therms).ok_or_else(|| {
            OpsError::invalid_input("total_therms", "retort total therms overflowed u32")
        })?;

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
    Ok((
        makespan,
        total_therms,
        hot_loaded_cycles,
        cold_starts,
        timeline,
    ))
}

/// Exact enumerative two-retort hot-loading optimizer (`KA-DC-28`, §16.8, `R8:451`).
///
/// Exhaustively enumerates all valid partitions and per-retort orderings for `<= 8` jobs,
/// minimizing makespan `C_max` first, breaking ties by lowest total therms, then lexicographically
/// by the chronological sequence of (start minute, retort index, input job index).
/// At most two scans of each subset's permutations, each trying at most n+1 thermal
/// patterns in linear time. No loop depends on the magnitude of a timestamp.
/// The result is a scheduling proposal and cannot start a cycle.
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
        if job.requires_bariatric && !retorts[0].bariatric_capable && !retorts[1].bariatric_capable
        {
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

        // A partition's best finish is the slower of its independent minima.
        // At that common deadline each side can minimize fuel independently.
        // Do not prune a slower equal-fuel order here: it may have an earlier
        // first cycle and still finish before the other machine.
        let (end0, count0) = earliest_finish(retorts[0], jobs, &r0_jobs);
        let (end1, count1) = earliest_finish(retorts[1], jobs, &r1_jobs);
        evaluated += count0 * count1;
        let makespan = end0.max(end1);
        if count0 == 0
            || count1 == 0
            || best
                .as_ref()
                .is_some_and(|best| best.makespan_min < makespan)
        {
            continue;
        }
        let left = best_by(retorts[0], jobs, &r0_jobs, makespan)?;
        let right = best_by(retorts[1], jobs, &r1_jobs, makespan)?;
        let cold_starts = left.cold_starts + right.cold_starts;
        let hot_loaded_cycles = n - cold_starts;
        let mut schedule = Vec::with_capacity(n);
        left.append_cycles(&mut schedule, 0, retorts[0], jobs, r0_jobs.len());
        right.append_cycles(&mut schedule, 1, retorts[1], jobs, r1_jobs.len());
        schedule.sort_unstable_by_key(cycle_key);
        let total_therms = schedule.iter().map(|c| c.therms_used).sum();
        // Merging two sorted lists preserves the lexicographic comparison
        // when only one list changes. Compare merged keys across partitions.
        if best.as_ref().is_none_or(|prior| {
            (makespan, total_therms) < (prior.makespan_min, prior.total_therms)
                || ((makespan, total_therms) == (prior.makespan_min, prior.total_therms)
                    && schedule
                        .iter()
                        .map(cycle_key)
                        .lt(prior.schedule.iter().map(cycle_key)))
        }) {
            best = Some(TwoRetortSolution {
                makespan_min: makespan,
                total_therms,
                hot_loaded_cycles,
                cold_starts,
                schedule,
                schedules_evaluated: evaluated,
            });
        }
    }

    let mut solution = best.ok_or_else(|| {
        OpsError::invalid_input(
            "duration_min",
            "no compatible schedule finishes within u32 minutes",
        )
    })?;
    solution.schedules_evaluated = evaluated;
    Ok(solution)
}

fn cycle_key(c: &ScheduledCycle) -> (u32, usize, usize) {
    (c.cycle_start_min, c.retort_index, c.job_index)
}

// Only compare orders on the same subset, so the unused suffix is identical.
// No strings or per-cycle allocations in the permutation loop.
#[derive(Clone, Copy)]
struct TimedOrder {
    slots: [(u32, usize); MAX_EXACT_ENUMERATION_JOBS],
    cold_starts: usize,
    finish: u32,
}

impl TimedOrder {
    fn append_cycles(
        &self,
        schedule: &mut Vec<ScheduledCycle>,
        retort_index: usize,
        config: RetortConfig,
        jobs: &[CremationJob],
        count: usize,
    ) {
        let mut warm = config.initial_state == ThermalState::Warm;
        let mut previous_end = 0;
        for &(start, index) in &self.slots[..count] {
            let job = &jobs[index];
            let hot = warm && start - previous_end <= config.warm_hold_window_min;
            previous_end = start + job.duration_min;
            warm = true;
            schedule.push(ScheduledCycle {
                retort_index,
                job_index: index,
                job_id: job.job_id.clone(),
                preheat_start_min: (!hot).then(|| start - config.cold_preheat_min),
                cycle_start_min: start,
                cycle_end_min: previous_end,
                hot_loaded: hot,
                therms_used: if hot {
                    WARM_CYCLE_THERMS
                } else {
                    COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS
                },
            });
        }
    }
}

// Each hot link puts an upper bound on the gap, hence a lower bound on
// the *preceding* start. Propagate those bounds back through the whole run.
// A cold link breaks that chain. Forward scheduling at these lower bounds
// gives the componentwise earliest legal starts for this pattern. Delaying
// a predecessor in the forward pass can only relax the hot upper bound.
fn time_order(
    config: RetortConfig,
    jobs: &[CremationJob],
    order: &[usize],
    first_cold: usize,
) -> Option<TimedOrder> {
    let hold = config.warm_hold_window_min;
    let turn = config.hot_load_turnaround_min;
    let cold = |i: usize| i == first_cold || (i > 0 && turn > hold);
    let mut slots = [(0_u32, 0); MAX_EXACT_ENUMERATION_JOBS];
    for i in (0..order.len()).rev() {
        let job = &jobs[order[i]];
        let mut earliest = job.ready_at_min;
        if i + 1 < order.len() && !cold(i + 1) {
            earliest = earliest.max(
                slots[i + 1]
                    .0
                    .saturating_sub(hold)
                    .saturating_sub(job.duration_min),
            );
        }
        slots[i] = (earliest, order[i]);
    }

    let mut finish = 0_u32;
    let mut cold_starts = 0;
    for (i, (start, index)) in slots[..order.len()].iter_mut().enumerate() {
        let available = if i == 0 { 0 } else { finish.checked_add(turn)? };
        if cold(i) {
            cold_starts += 1;
            *start = (*start).max(available.checked_add(config.cold_preheat_min)?);
            if i > 0 || config.initial_state == ThermalState::Warm {
                *start = (*start).max(finish.checked_add(hold)?.checked_add(1)?);
            }
        } else {
            *start = (*start).max(available);
            if *start - finish > hold {
                return None;
            }
        }
        finish = start.checked_add(jobs[*index].duration_min)?;
    }
    Some(TimedOrder {
        slots,
        cold_starts,
        finish,
    })
}

// If the turnaround exceeds the hold, every later cycle is forced cold.
// Otherwise only the first cold start can matter. For any proposed second
// cold start, pack the suffix from the first cold start backwards from its
// final finish, with just the turnaround between jobs. This only delays
// starts, so releases still hold and the first cold preheat still fits.
// The finish is unchanged and every later cycle is now hot, strictly cheaper.
// An initially warm machine may also run without any cold starts (cut = n).
fn visit_orders(
    config: RetortConfig,
    jobs: &[CremationJob],
    subset: &[usize],
    mut visit: impl FnMut(TimedOrder),
) -> u64 {
    let last_cut = if config.initial_state == ThermalState::Cold {
        0
    } else if config.hot_load_turnaround_min > config.warm_hold_window_min {
        subset.len().min(1)
    } else {
        subset.len()
    };
    let mut order = subset.to_vec(); // partitions arrive in ascending input order
    let mut represented = 0;
    loop {
        let mut feasible = false;
        for cut in 0..=last_cut {
            if let Some(candidate) = time_order(config, jobs, &order, cut) {
                visit(candidate);
                feasible = true;
            }
        }
        represented += u64::from(feasible);
        if !next_permutation(&mut order) {
            break;
        }
    }
    represented
}

fn earliest_finish(config: RetortConfig, jobs: &[CremationJob], subset: &[usize]) -> (u32, u64) {
    let mut end = u32::MAX;
    let count = visit_orders(config, jobs, subset, |order| end = end.min(order.finish));
    (end, count)
}

fn best_by(
    config: RetortConfig,
    jobs: &[CremationJob],
    subset: &[usize],
    deadline: u32,
) -> Result<TimedOrder, OpsError> {
    let mut best: Option<TimedOrder> = None;
    visit_orders(config, jobs, subset, |order| {
        if order.finish <= deadline
            && best.as_ref().is_none_or(|prior| {
                (order.cold_starts, order.slots) < (prior.cold_starts, prior.slots)
            })
        {
            best = Some(order);
        }
    });
    best.ok_or_else(|| OpsError::infeasible_retort("no retort order meets the computed deadline"))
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
        assert_eq!(
            sol.total_therms,
            2 * (COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS) + 3 * WARM_CYCLE_THERMS
        );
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
        assert_eq!(
            sol_mix.total_therms,
            2 * WARM_CYCLE_THERMS + COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS
        );

        // Infeasible capability instance refuses cleanly with code 152 (CapabilityMismatch).
        let no_bariatric = [
            RetortConfig::default_cold(false),
            RetortConfig::default_cold(false),
        ];
        let err = solve_two_retort_hot_loading(no_bariatric, &jobs).unwrap_err();
        assert_eq!(err.code(), 152);
    }

    #[test]
    fn two_retort_solver_preserves_pareto_frontier_for_therm_tie_break() {
        // R0 is bottlenecked at makespan 545 min (45 preheat + 500 bariatric cycle = 33 therms).
        // On R1 with {J1(ready=0, dur=120), J2(ready=250, dur=120)}:
        // - Order [J1, J2] finishes faster (370 min) but cools during the 85 min gap (> 60 min) -> 66 therms.
        // - Order [J2, J1] finishes at 490 min <= 545 min and hot-loads J1 -> 45 therms (saves 21 therms).
        // Global optimum must achieve (545 min, 78 therms), NOT (545 min, 99 therms).
        let retorts = [
            RetortConfig::default_cold(true),
            RetortConfig::default_cold(false),
        ];
        let jobs = [
            CremationJob {
                job_id: "BAR-LONG".to_string(),
                duration_min: 500,
                ready_at_min: 0,
                requires_bariatric: true,
            },
            CremationJob::standard("STD-EARLY", 0),
            CremationJob::standard("STD-LATE", 250),
        ];
        let sol = solve_two_retort_hot_loading(retorts, &jobs).unwrap();
        assert_eq!(sol.makespan_min, 545);
        assert_eq!(sol.cold_starts, 2);
        assert_eq!(sol.hot_loaded_cycles, 1);
        assert_eq!(sol.total_therms, 78);
    }

    #[test]
    fn evaluate_single_retort_rejects_bad_order_zero_duration_and_overflow_without_panicking() {
        let retort = RetortConfig::default_cold(true);
        let jobs = [
            CremationJob::standard("J0", 0),
            CremationJob::standard("J1", 0),
        ];

        // Out-of-bounds index returns Err instead of panicking.
        assert!(evaluate_single_retort(0, retort, &jobs, &[0, 5]).is_err());

        // Duplicate job index returns Err instead of double-scheduling.
        assert!(evaluate_single_retort(0, retort, &jobs, &[0, 0]).is_err());

        // Zero-duration job returns Err even on direct evaluate_single_retort calls.
        let zero_job = [CremationJob {
            job_id: "ZERO".to_string(),
            duration_min: 0,
            ready_at_min: 0,
            requires_bariatric: false,
        }];
        assert!(evaluate_single_retort(0, retort, &zero_job, &[0]).is_err());

        // Minute overflow returns Err instead of saturating to u32::MAX.
        let overflow_job = [CremationJob {
            job_id: "LATE".to_string(),
            duration_min: 120,
            ready_at_min: u32::MAX - 10,
            requires_bariatric: false,
        }];
        assert!(evaluate_single_retort(0, retort, &overflow_job, &[0]).is_err());
    }

    #[test]
    fn evaluate_single_retort_cools_when_turnaround_exceeds_warm_hold_window() {
        let retort = RetortConfig {
            hot_load_turnaround_min: 90,
            warm_hold_window_min: 60,
            ..RetortConfig::default_cold(true)
        };
        let jobs = [
            CremationJob::standard("J0", 0),
            CremationJob::standard("J1", 0),
        ];
        let (makespan, therms, hot_loaded, cold_starts, timeline) =
            evaluate_single_retort(0, retort, &jobs, &[0, 1]).unwrap();
        assert_eq!(cold_starts, 2);
        assert_eq!(hot_loaded, 0);
        assert_eq!(therms, 2 * (COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS));
        assert!(!timeline[1].hot_loaded);
        // J0: preheat [0..45], cycle [45..165]; turnaround to 255; cold preheat [255..300]; J1 [300..420].
        assert_eq!(timeline[1].preheat_start_min, Some(255));
        assert_eq!(timeline[1].cycle_start_min, 300);
        assert_eq!(makespan, 420);
    }

    #[test]
    fn initially_warm_retort_cools_before_delayed_first_job() {
        let retort = RetortConfig {
            initial_state: ThermalState::Warm,
            ..RetortConfig::default_cold(true)
        };
        for ready in [61, 600] {
            let jobs = [
                CremationJob::standard("DELAYED", ready),
                CremationJob::standard("NEXT", 0),
            ];
            let evaluated = evaluate_single_retort(0, retort, &jobs, &[0, 1]).unwrap();
            let (makespan, therms, hot_loaded, cold_starts, timeline) = &evaluated;
            assert_eq!(*makespan, ready + 2 * STANDARD_CYCLE_MIN);
            assert_eq!(
                *therms,
                COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS + WARM_CYCLE_THERMS
            );
            assert_eq!((*hot_loaded, *cold_starts), (1, 1));
            assert_eq!(timeline[0].preheat_start_min, Some(ready - COLD_PREHEAT_MIN));
            assert_eq!(timeline[0].cycle_start_min, ready);
            assert!(!timeline[0].hot_loaded);
            assert_eq!(timeline[1].preheat_start_min, None);
            assert!(timeline[1].hot_loaded);
            assert_eq!(timeline[1].cycle_start_min, timeline[0].cycle_end_min);
            // Initial warmth has expired: exactly one preheat, just as for an initially
            // cold retort, followed by an ordinary hot load after the completed cycle.
            assert_eq!(
                evaluated,
                evaluate_single_retort(0, RetortConfig::default_cold(true), &jobs, &[0, 1])
                    .unwrap()
            );
        }
    }

    #[test]
    fn initial_warmth_includes_exact_hold_boundary_and_no_first_job_turnaround() {
        let retort = RetortConfig {
            initial_state: ThermalState::Warm,
            hot_load_turnaround_min: 90,
            ..RetortConfig::default_cold(true)
        };
        for ready in [0, 59, 60] {
            let jobs = [CremationJob::standard("FIRST", ready)];
            let (makespan, therms, hot_loaded, cold_starts, timeline) =
                evaluate_single_retort(0, retort, &jobs, &[0]).unwrap();
            assert_eq!(makespan, ready + STANDARD_CYCLE_MIN);
            assert_eq!(therms, WARM_CYCLE_THERMS);
            assert_eq!((hot_loaded, cold_starts), (1, 0));
            assert_eq!(timeline[0].preheat_start_min, None);
            assert_eq!(timeline[0].cycle_start_min, ready);
            assert!(timeline[0].hot_loaded);
        }
        let no_hold = RetortConfig {
            warm_hold_window_min: 0,
            ..retort
        };
        let jobs = [CremationJob::standard("IMMEDIATE", 0)];
        assert_eq!(
            evaluate_single_retort(0, no_hold, &jobs, &[0]).unwrap().1,
            WARM_CYCLE_THERMS
        );
    }

    #[test]
    fn two_retort_solver_accounts_for_expired_initial_warmth() {
        let retort = RetortConfig {
            initial_state: ThermalState::Warm,
            warm_hold_window_min: 0,
            ..RetortConfig::default_cold(true)
        };
        // Both chambers cool before the first arrival. Only one is used, and the
        // preheat cannot finish before minute 45 even though the job is ready at 1.
        let jobs = [CremationJob::standard("FIRST", 1)];
        let solution = solve_two_retort_hot_loading([retort; 2], &jobs).unwrap();
        assert_eq!(solution.makespan_min, COLD_PREHEAT_MIN + STANDARD_CYCLE_MIN);
        assert_eq!(solution.total_therms, COLD_PREHEAT_THERMS + COLD_CYCLE_THERMS);
        assert_eq!(solution.cold_starts, 1);
        assert_eq!(solution.hot_loaded_cycles, 0);
        assert_eq!(solution.schedule.len(), 1);
        assert_eq!(solution.schedule[0].preheat_start_min, Some(0));
        assert_eq!(solution.schedule[0].cycle_start_min, COLD_PREHEAT_MIN);
    }
}
