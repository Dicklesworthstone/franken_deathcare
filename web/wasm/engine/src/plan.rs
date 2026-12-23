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
    let days = number(ask, "days")?;
    let stay = StayDistribution::deterministic(days).map_err(fault)?;
    let target = Probability::new(number(ask, "target")?).map_err(fault)?;
    let sites: u32 = whole(ask, "sites")?;

    // Occupancy integrates the previous stay's arrivals. Whole years
    // contribute a constant. The remaining window has its largest integral
    // when centred on the arrival peak, even between two weekly samples.
    let mean = OfferedLoad::new(cases / YEAR * days).map_err(fault)?;
    let lag = (days % YEAR) / 2.0;
    let seasonal = cases > 0.0 && arrivals.amplitude > 0.0 && lag > 0.0;
    let peak = if seasonal {
        mt_g_inf_integrated_load(arrivals, stay, YEAR / 4.0 + lag).map_err(fault)?
    } else {
        mean
    };
    let average_bays = min_slots_for_blocking(mean, target).map_err(fault)?;
    let bays = min_slots_for_blocking(peak, target).map_err(fault)?;
    let pooled = compare_cooler_pooling(sites, bays, peak, target).map_err(fault)?;

    // The chance the cooler is over a given size, week by week, if it was sized for an average day.
    let mut curve = Vec::with_capacity(53);
    let mut over = Vec::with_capacity(53);
    for week in 0..53 {
        let (load, tail) = mt_g_inf_occupancy_tail(
            arrivals,
            stay,
            YEAR + f64::from(week) * 7.0,
            average_bays.saturating_add(1),
        )
        .map_err(fault)?;
        curve.push(float(load.erlangs()));
        over.push(float(tail.value()));
    }
    Ok(object([
        ("mean", float(mean.erlangs())),
        ("peak", float(peak.erlangs())),
        (
            "peakLagDays",
            if seasonal { float(lag) } else { Answer::Null },
        ),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::list;

    fn county(cases: f64, amplitude: f64, days: f64) -> Result<Answer, Fault> {
        let mut request = JsonObject::new();
        request.insert("cases", float(cases));
        request.insert("amplitude", float(amplitude));
        request.insert("days", float(days));
        request.insert("sites", int(4));
        request.insert("target", float(0.01));
        plan(&request)
    }

    #[test]
    fn a_peak_between_weekly_samples_can_change_either_bay_count() -> Result<(), Fault> {
        for (cases, amplitude, single, shared) in [(25.6, 0.0825, 4, 6), (116.24, 0.0609, 7, 16)] {
            let result = county(cases, amplitude, 6.0)?;
            let fields = result
                .as_object()
                .ok_or_else(|| Fault("missing plan".into()))?;
            assert_eq!(number(fields, "peakLagDays")?, 3.0);
            let peak = number(fields, "peak")?;
            let phase = std::f64::consts::PI * 6.0 / YEAR;
            let exact = cases * 6.0 / YEAR * (1.0 + amplitude * phase.sin() / phase);
            assert!((peak - exact).abs() < 1e-12);
            let curve = list(fields, "curve")?;
            assert_eq!(curve.len(), 53);
            assert!(curve.iter().all(|v| v.as_f64().is_some_and(|x| x < peak)));
            assert_eq!(list(fields, "over")?.len(), 53);
            assert_eq!(whole::<u32>(fields, "bays")?, single);
            assert_eq!(whole::<u32>(fields, "pooledBays")?, shared);
        }
        Ok(())
    }

    #[test]
    fn constant_load_has_no_peak_date_and_no_calls_require_no_bays() -> Result<(), Fault> {
        for (cases, amplitude, days) in [(0.0, 0.1, 6.0), (0.25, 0.0, 14.0), (2.0, 0.3, YEAR)] {
            let result = county(cases, amplitude, days)?;
            let fields = result
                .as_object()
                .ok_or_else(|| Fault("missing plan".into()))?;
            assert_eq!(fields.get("peakLagDays"), Some(&Answer::Null));
            assert_eq!(number(fields, "peak")?, number(fields, "mean")?);
            assert!((number(fields, "mean")? - cases * days / YEAR).abs() < 1e-12);
            if cases == 0.0 {
                for key in ["averageBays", "bays", "pooledBays", "separateBays", "saved"] {
                    assert_eq!(whole::<u32>(fields, key)?, 0);
                }
                for key in ["curve", "over", "turnedAway"] {
                    assert!(list(fields, key)?.iter().all(|v| v.as_f64() == Some(0.0)));
                }
            }
        }
        assert!(county(-1.0, 0.1, 6.0).is_err());
        assert!(county(0.0, 0.1, 0.0).is_err());
        Ok(())
    }
}
