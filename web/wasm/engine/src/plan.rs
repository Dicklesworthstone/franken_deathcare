//! Sizing a home's cooler and its night desk (`fdcare_world::ops::queues`).

use fdcare_claim::envelope::JsonObject;
use fdcare_world::ops::queues::{
    ErlangAParams, OfferedLoad, Probability, SinusoidalArrivalSpec, StayDistribution,
    compare_cooler_pooling, erlang_a, erlang_b, min_slots_for_blocking, mt_g_inf_integrated_load,
    mt_g_inf_occupancy_tail,
};

use crate::json::{Answer, Fault, array, fault, float, int, number, object, whole};

const YEAR: f64 = 365.0;

/// A year of cooler demand for one home: how many people are in care on each day, how many bays
/// that takes, and what pooling several homes' coolers saves.
///
/// The arrival curve peaks at `sin(ωt) = 1`; the page turns day 0 into a date.
pub fn plan(ask: &JsonObject) -> Result<Answer, Fault> {
    let cases = number(ask, "cases")?;
    let arrivals =
        SinusoidalArrivalSpec::new(cases / YEAR, number(ask, "amplitude")?, YEAR).map_err(fault)?;
    let stay = StayDistribution::deterministic(number(ask, "days")?).map_err(fault)?;
    let target = Probability::new(number(ask, "target")?).map_err(fault)?;
    let sites: u32 = whole(ask, "sites")?;

    let mut curve = Vec::with_capacity(53);
    let mut peak = 0.0_f64;
    for week in 0..53 {
        let load = mt_g_inf_integrated_load(arrivals, stay, YEAR + f64::from(week) * 7.0)
            .map_err(fault)?
            .erlangs();
        peak = peak.max(load);
        curve.push(float(load));
    }
    let mean = OfferedLoad::new(cases / YEAR * number(ask, "days")?).map_err(fault)?;
    let peak = OfferedLoad::new(peak).map_err(fault)?;
    let average_bays = min_slots_for_blocking(mean, target).map_err(fault)?;
    let bays = min_slots_for_blocking(peak, target).map_err(fault)?;
    let pooled = compare_cooler_pooling(sites, bays, peak, target).map_err(fault)?;

    // The chance the cooler is over a given size, week by week, if it was sized for an average day.
    let mut over = Vec::with_capacity(53);
    for week in 0..53 {
        let (_, tail) = mt_g_inf_occupancy_tail(
            arrivals,
            stay,
            YEAR + f64::from(week) * 7.0,
            average_bays.saturating_add(1),
        )
        .map_err(fault)?;
        over.push(float(tail.value()));
    }
    Ok(object([
        ("mean", float(mean.erlangs())),
        ("peak", float(peak.erlangs())),
        ("averageBays", int(average_bays)),
        ("bays", int(bays)),
        ("curve", array(curve)),
        ("over", array(over)),
        (
            "turnedAway",
            array((0..=bays.saturating_add(3)).map(|s| float(erlang_b(peak, s).value()))),
        ),
        ("separateBays", int(pooled.separate_slots_for_target)),
        ("pooledBays", int(pooled.pooled_slots_for_target)),
        ("saved", int(pooled.bays_saved_at_target)),
    ]))
}

/// The first-call desk at one hour of the night, for one person on duty up to `most`.
pub fn desk(ask: &JsonObject) -> Result<Answer, Fault> {
    let calls = number(ask, "calls")?;
    let service = 60.0 / number(ask, "minutes")?;
    let patience = 60.0 / number(ask, "patience")?;
    let most: u32 = whole(ask, "most")?;
    let mut staffed = Vec::new();
    for people in 1..=most.min(40) {
        let params = ErlangAParams::new(calls, service, patience, people).map_err(fault)?;
        let result = erlang_a(params).map_err(fault)?;
        staffed.push(object([
            ("people", int(people)),
            ("waits", float(result.prob_wait.value())),
            ("hangsUp", float(result.prob_abandon.value())),
            ("queue", float(result.expected_queue_length)),
        ]));
    }
    Ok(object([("staffed", array(staffed))]))
}
