//! A crematory's day on two retorts, and which cases to send out (`fdcare_world::ops`).

use fdcare_claim::envelope::JsonObject;
use fdcare_core::money::{FaUnitRef, Money};
use fdcare_world::ops::retort::{
    CremationJob, RetortConfig, ScheduledCycle, evaluate_single_retort,
    solve_two_retort_hot_loading,
};
use fdcare_world::ops::trade::{
    TradeCapacity, TradeCase, TradeOutcome, TradeRoute, evaluate_trade_fifo_order,
    solve_trade_routing_exact,
};

use crate::json::{Answer, Fault, array, fault, flag, int, object, rows, string, text, whole};

fn cycles(schedule: &[ScheduledCycle]) -> Answer {
    array(schedule.iter().map(|c| {
        object([
            ("retort", int(c.retort_index)),
            ("id", string(c.job_id.clone())),
            ("preheat", c.preheat_start_min.map_or(Answer::Null, int)),
            ("start", int(c.cycle_start_min)),
            ("end", int(c.cycle_end_min)),
            ("hot", Answer::Bool(c.hot_loaded)),
            ("therms", int(c.therms_used)),
        ])
    }))
}

/// First come, first served: each case goes to whichever retort would finish it sooner.
fn in_order(
    retorts: [RetortConfig; 2],
    jobs: &[CremationJob],
) -> Result<(u32, u32, Vec<ScheduledCycle>), Fault> {
    let mut waiting: Vec<usize> = (0..jobs.len()).collect();
    waiting.sort_by_key(|&j| jobs.get(j).map_or(0, |job| job.ready_at_min));
    let mut orders: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for job in waiting {
        let mut best: Option<(u32, usize)> = None;
        for (retort, order) in orders.iter().enumerate() {
            let mut tried = order.clone();
            tried.push(job);
            if let Ok((end, ..)) = evaluate_single_retort(retort, retorts[retort], jobs, &tried)
                && best.is_none_or(|(soonest, _)| end < soonest)
            {
                best = Some((end, retort));
            }
        }
        let (_, retort) = best.ok_or_else(|| Fault("no retort can take this case".to_owned()))?;
        orders[retort].push(job);
    }
    let (mut finish, mut therms, mut schedule) = (0, 0, Vec::new());
    for (retort, order) in orders.iter().enumerate() {
        let (end, used, _, _, timeline) =
            evaluate_single_retort(retort, retorts[retort], jobs, order).map_err(fault)?;
        finish = finish.max(end);
        therms += used;
        schedule.extend(timeline);
    }
    Ok((finish, therms, schedule))
}

pub fn day(ask: &JsonObject) -> Result<Answer, Fault> {
    let mut jobs = Vec::new();
    for row in rows(ask, "jobs")? {
        let (id, ready) = (text(row, "id")?, whole(row, "ready")?);
        jobs.push(if flag(row, "large") {
            CremationJob::bariatric(id, ready)
        } else {
            CremationJob::standard(id, ready)
        });
    }
    // The first retort is the larger one.
    let retorts = [RetortConfig::default_cold(true), RetortConfig::default_cold(false)];
    let best = solve_two_retort_hot_loading(retorts, &jobs).map_err(fault)?;
    let (finish, therms, schedule) = in_order(retorts, &jobs)?;
    Ok(object([
        ("makespan", int(best.makespan_min)),
        ("therms", int(best.total_therms)),
        ("hot", int(best.hot_loaded_cycles)),
        ("cold", int(best.cold_starts)),
        // Count feasible pairs of job orders once, even when several
        // timings were possible. Expose the FIFO control independently.
        ("evaluated", int(best.schedules_evaluated)),
        ("cycles", cycles(&best.schedule)),
        (
            "inOrder",
            object([
                ("makespan", int(finish)),
                ("therms", int(therms)),
                ("cycles", cycles(&schedule)),
            ]),
        ),
    ]))
}

fn outcome(result: TradeOutcome) -> Answer {
    match result {
        TradeOutcome::Feasible(plan) => object([
            ("cost", int(plan.total_cost.mantissa())),
            (
                "inHouse",
                array(plan.routes.iter().filter_map(|(id, route)| match route {
                    TradeRoute::Internal => Some(string(id.clone())),
                    TradeRoute::Trade => None,
                })),
            ),
        ]),
        TradeOutcome::Infeasible(witness) => object([
            ("short", int(witness.slot_deficit)),
            ("code", int(153)),
            ("cases", array(witness.affected_case_ids.into_iter().map(string))),
        ]),
    }
}

pub fn route(ask: &JsonObject) -> Result<Answer, Fault> {
    let usd = |cents: i64| Money::from_minor(FaUnitRef::usd(), i128::from(cents));
    let mut cases = Vec::new();
    for row in rows(ask, "cases")? {
        cases.push(
            TradeCase::new(
                text(row, "id")?,
                usd(whole(row, "inHouse")?),
                usd(whole(row, "trade")?),
            )
            .map_err(fault)?,
        );
    }
    let capacity = TradeCapacity {
        internal_slots: whole(ask, "slots")?,
        trade_slots: whole(ask, "tradeSlots")?,
    };
    let order: Vec<usize> = (0..cases.len()).collect();
    Ok(object([
        ("best", outcome(solve_trade_routing_exact(&cases, capacity).map_err(fault)?)),
        ("inOrder", outcome(evaluate_trade_fifo_order(&cases, &order, capacity).map_err(fault)?)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delaying_a_large_job_keeps_the_second_hot_and_fifo_unchanged() -> Result<(), Fault> {
        let jobs = array([("A", 0), ("B", 300)].map(|(id, ready)| {
            object([
                ("id", string(id)),
                ("ready", int(ready)),
                ("large", Answer::Bool(true)),
            ])
        }));
        let mut input = JsonObject::new();
        input.insert("jobs", jobs);
        let result = day(&input)?;
        let fields = result
            .as_object()
            .ok_or_else(|| Fault("missing day".into()))?;
        let fifo = fields
            .get("inOrder")
            .and_then(Answer::as_object)
            .ok_or_else(|| Fault("missing first-come result".into()))?;
        for (side, fuel, first, second_hot) in
            [(fields, 45_u32, 60_u32, true), (fifo, 66, 45, false)]
        {
            assert_eq!(whole::<u32>(side, "makespan")?, 480);
            assert_eq!(whole::<u32>(side, "therms")?, fuel);
            let cycles = rows(side, "cycles")?;
            assert_eq!(cycles.len(), 2);
            assert_eq!(whole::<u32>(cycles[0], "start")?, first);
            assert_eq!(whole::<u32>(cycles[1], "start")?, 300);
            assert_eq!(flag(cycles[1], "hot"), second_hot);
            assert!(
                cycles
                    .iter()
                    .all(|c| whole::<u32>(c, "retort").ok() == Some(0))
            );
        }
        assert_eq!(whole::<u32>(fields, "evaluated")?, 2);
        Ok(())
    }
}
