//! Custody that counts cannot see, and words an agent may not use.

use std::cell::OnceCell;

use fdcare_claim::envelope::JsonObject;
use fdcare_claim::noclaim::NoClaimLexicon;
use fdcare_core::ids::ResourceId;
use fdcare_core::registry::Milestone;
use fdcare_core::time::DcInstant;
use fdcare_core::units::{ExactInterval, ExactRational, TempScale, TemperatureReading};
use fdcare_world::custody::{
    ClockRunningReason, DEFAULT_HOLDING_LIMIT_HOURS, DEFAULT_REFRIGERATION_BOUND_F, Environment,
    HoldingClockStatus, HoldingOccupancy, HoldingOrigin, MICROS_PER_HOUR as HOUR,
    NoopCustodyTraceSink, SensorTrace, check_custody_schedule, evaluate_count_only_control,
    evaluate_occupied_holding_clock,
};
use fdcare_world::registers::{CustodyEvent, RegisterPayload, build_s0_s1_s2_schedules};

use crate::json::{Answer, Fault, array, fault, flag, float, int, object, string, text, whole};

/// When the third person leaves the unrefrigerated bay, in hours from the start of the schedule.
const LEAVES_AT: i64 = 36;
const START: i64 = 1_700_000_000_000_000;

/// The project's three-day, four-person schedule, with the third person waiting `ambient` hours and,
/// if `swap` is set, two wristbands exchanged. Both checks read the same events.
pub fn custody(ask: &JsonObject) -> Result<Answer, Fault> {
    let ambient: i64 = whole(ask, "ambient")?;
    if !(1..LEAVES_AT).contains(&ambient) {
        return Err(Fault("ambient must be between 1 and 35 hours".to_owned()));
    }
    let [clean, _, swapped] = build_s0_s1_s2_schedules();
    let mut schedule = if flag(ask, "swap") { swapped } else { clean };
    for event in schedule.days.iter_mut().flat_map(|day| &mut day.events) {
        if let RegisterPayload::Custody(CustodyEvent::IntakeUnit { location, at, .. }) = event
            && !location.refrigerated
        {
            *at = DcInstant::from_micros(START + (LEAVES_AT - ambient) * HOUR);
        }
    }
    let count = evaluate_count_only_control(&schedule);
    let each = check_custody_schedule(&schedule, &mut NoopCustodyTraceSink);
    Ok(object([
        ("countPassed", Answer::Bool(count.passed)),
        (
            "days",
            array(count.daily_tuples.iter().map(|d| {
                array([int(d.intake), int(d.disposed), int(d.occupancy), int(d.refrigerated)])
            })),
        ),
        ("passed", Answer::Bool(each.passed)),
        ("codes", array(each.refusal_codes.iter().map(|&c| int(c)))),
        ("hours", int(each.ex1_body_hours)),
    ]))
}

/// Keep the original display's half-open interval. Converting 4.4 °C to a rounded 39.9 °F
/// before the custody check would turn inconclusive evidence into a qualifying reading.
fn displayed(ask: &JsonObject) -> Result<TemperatureReading, Fault> {
    let tenths = i128::from(whole::<i16>(ask, "tenths")?);
    match text(ask, "scale")? {
        "C" => TemperatureReading::from_displayed_celsius_tenths(tenths).map_err(fault),
        "F" => {
            let lo = ExactRational::new(tenths * 10 - 5, 100).map_err(fault)?;
            let hi = ExactRational::new(tenths * 10 + 5, 100).map_err(fault)?;
            Ok(TemperatureReading {
                scale: TempScale::Fahrenheit,
                interval: ExactInterval::half_open(lo, hi).map_err(fault)?,
            })
        }
        _ => Err(Fault("expected a display in C or F".to_owned())),
    }
}

/// One uninterrupted Sim occupancy, provisionally timed from intake. The exercise's
/// probe accepts readings up to an hour old. The governing limit stays with custody.
pub fn holding(ask: &JsonObject) -> Result<Answer, Fault> {
    let elapsed: i64 = whole(ask, "elapsedMicros")?;
    let age: i64 = whole(ask, "ageMicros")?;
    if !(0..=36 * HOUR).contains(&elapsed) || !(0..=2 * HOUR).contains(&age) {
        return Err(Fault("time outside the cooler exercise".to_owned()));
    }
    let required = |key: &str| {
        ask.get(key)
            .and_then(Answer::as_bool)
            .ok_or_else(|| Fault(format!("missing or malformed '{key}'")))
    };
    let reading = displayed(ask)?;
    let observed = required("reading")?;
    let compartment = ResourceId::mint(1);
    let sensor = if required("sameCompartment")? { compartment } else { ResourceId::mint(2) };
    let trace = SensorTrace::new(
        "Sim cooler",
        sensor,
        required("calibrated")?,
        observed.then_some(reading),
        observed.then_some(DcInstant::from_micros(elapsed - age)),
        HOUR,
    );
    let environment = Environment::Refrigerated {
        compartment_id: compartment,
        setpoint_f: ExactRational::from_int(38),
        trace,
    };
    let intake = DcInstant::from_micros(0);
    let occupancy = HoldingOccupancy {
        origin: HoldingOrigin::ProvisionalIntake,
        intake_at: intake,
        occupied_since: intake,
        compartment,
        vehicle: None,
    };
    let status = evaluate_occupied_holding_clock(
        &environment,
        occupancy,
        DcInstant::from_micros(elapsed),
        DEFAULT_HOLDING_LIMIT_HOURS,
        None,
    )
    .map_err(fault)?;
    let breached = matches!(status, HoldingClockStatus::Breached { .. });
    let (reason, exposure) = match status {
        HoldingClockStatus::DischargedByRefrigeration { read_at } => ("cold", read_at.as_micros()),
        HoldingClockStatus::Running { reason, elapsed_micros, .. }
        | HoldingClockStatus::Breached { reason, elapsed_micros, .. } => {
            let name = match reason {
                ClockRunningReason::PreservationAfterDeadline => "cold",
                ClockRunningReason::ReadingAboveBound => "warm",
                ClockRunningReason::ReadingStraddledBound => "straddles",
                ClockRunningReason::ReadingStale => "stale",
                ClockRunningReason::SensorCompartmentMismatch => "mismatch",
                ClockRunningReason::SensorUncalibrated => "uncalibrated",
                ClockRunningReason::SetpointWithoutReading => "setpoint",
                ClockRunningReason::ReadingOutsideOccupancy => "outside",
                ClockRunningReason::AmbientStorage => return Err(Fault("unexpected ambient storage".to_owned())),
            };
            (name, elapsed_micros)
        }
        HoldingClockStatus::DischargedByEmbalming { .. } => {
            return Err(Fault("unexpected preservation in cooler exercise".to_owned()));
        }
    };
    // Only the drawing uses floating point. All evidence and decisions above are exact.
    let interval = reading.to_exact_scale(TempScale::Fahrenheit).map_err(fault)?.interval;
    let degrees = |v: ExactRational| float(v.num() as f64 / v.den() as f64);
    Ok(object([
        ("stops", Answer::Bool(reason == "cold")),
        ("reason", string(reason)),
        ("breached", Answer::Bool(breached)),
        ("exposureMicros", int(exposure)),
        ("limitHours", int(DEFAULT_HOLDING_LIMIT_HOURS)),
        ("boundF", int(DEFAULT_REFRIGERATION_BOUND_F)),
        ("loF", degrees(interval.lo())),
        ("hiF", degrees(interval.hi())),
    ]))
}

thread_local! {
    static LEXICON: OnceCell<Result<NoClaimLexicon, String>> = const { OnceCell::new() };
}

pub fn words(ask: &JsonObject) -> Result<Answer, Fault> {
    let said = text(ask, "text")?;
    LEXICON.with(|slot| {
        let lexicon = slot
            .get_or_init(|| {
                NoClaimLexicon::from_registry_toml(
                    include_str!("../../../../registries/no_claim_words.toml"),
                    Milestone::M0,
                )
                .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(fault)?;
        let hits = lexicon.check_text_all(said).into_iter().map(|hit| {
            object([
                ("rule", string(hit.word_id)),
                ("phrase", string(hit.phrase)),
                // Offsets into UTF-8; the page wants UTF-16 for its own strings.
                ("start", int(utf16(said, hit.byte_offset))),
                ("end", int(utf16(said, hit.byte_end))),
                ("instead", array(hit.permitted.into_iter().map(string))),
            ])
        });
        Ok(object([
            ("hits", array(hits)),
            (
                "receipt",
                lexicon
                    .check_text(said)
                    .map_or(Answer::Null, |r| string(r.text_digest.to_hex())),
            ),
        ]))
    })
}

fn utf16(text: &str, byte: usize) -> usize {
    text.get(..byte).map_or(0, |head| head.encode_utf16().count())
}
