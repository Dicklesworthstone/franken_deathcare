//! `clock explain <rule> --from <t>` (plan §8.5, §9–§11, `INV-TIME-3`, `ADR-TIME-03`).
//!
//! A rule is a registered `FMT-EDITION-1` edition that carries a legal clock: the pinned
//! `registries/editions/US-TX` waiting and holding editions. The edition is decoded by
//! `fdcare-law`, its date and world admission checked there, and the clock is the audited
//! `fdcare-core::time::LegalClock` preset for that edition, computed under both readings by
//! `compute_deadlines` from one start instant. A `Limit` binds at the earlier reading and a
//! `MinimumWait` at the later one.
//!
//! `--from` is a local stamp in the rule's zone (`YYYY-MM-DDTHH:MM[:SS]`), the same stamp with an
//! explicit offset (`…-05:00`), or a UTC stamp (`…Z`). A bare local stamp in a spring gap or a
//! fall fold refuses 109 and is never normalized. The holding clock's discharges (refrigeration,
//! embalming) need continuous evidence, so this verb evaluates none of them: it is built with a
//! zero reading gap, which admits no discharge, and the fail-closed deadline stands.

use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::time::{
    BoundDeadlines, CivilDate, CivilDateTime, CivilTime, ClockEvidence, ClockRule, DcInstant,
    Discharge, Duration, LegalClock, TimeRefusal, UtcOffset, ZoneRef,
};
use fdcare_law::edition::{
    Edition, LawRefusal, RuleAspect, TX_HOLDING_EDITION_ID, TX_WAITING_EDITION_ID,
    VecLawTraceSink, WorldAdmission, decode_fmt_edition_1, edition_canonical_digest,
};

use super::calendar::local;
use super::{Ctx, Done, JsonValue, Refuse, decision, object, ok_envelope, one_arg, opt, s, seal, unknown};

/// The registered editions that carry a legal clock, with their pinned `FMT-EDITION-1` text.
const RULES: [(&str, &str); 2] = [
    (
        TX_HOLDING_EDITION_ID,
        include_str!("../../../../registries/editions/US-TX/holding/tx-holding-2026-assumed.toml"),
    ),
    (
        TX_WAITING_EDITION_ID,
        include_str!("../../../../registries/editions/US-TX/waiting/tx-waiting-2026-synth.toml"),
    ),
];

/// The waiting edition's parameter the 48 h `MinimumWait` reads.
const WAITING_PARAM: &str = "cremation_waiting_period_hours";

/// How the `--from` stamp names its offset.
#[derive(Debug, PartialEq, Eq)]
enum Zone {
    /// Bare local stamp in the rule's zone.
    Local,
    /// `Z`: a UTC stamp.
    Utc,
    /// Explicit `±HH:MM` offset (disambiguates a fall fold).
    Offset(i32, i32),
}

/// A syntactically parsed `--from` stamp: `(y, m, d)`, `(h, min, s)` and its offset form.
#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    date: (i16, u8, u8),
    time: (u8, u8, u8),
    zone: Zone,
}

fn digits<T: std::str::FromStr>(raw: &str, len: usize) -> Option<T> {
    (raw.len() == len && raw.bytes().all(|b| b.is_ascii_digit()))
        .then(|| raw.parse().ok())
        .flatten()
}

/// Parse `YYYY-MM-DDTHH:MM[:SS][Z|±HH:MM]`; any other shape is a usage error (346).
fn parse_stamp(raw: &str) -> Result<Stamp, Refuse> {
    let bad = || {
        Refuse::new(
            346,
            format!("--from '{raw}' is not YYYY-MM-DDTHH:MM[:SS] with an optional Z or ±HH:MM offset"),
        )
    };
    let (date, rest) = raw.split_once('T').ok_or_else(bad)?;
    let mut ymd = date.split('-');
    let (Some(y), Some(m), Some(d), None) = (ymd.next(), ymd.next(), ymd.next(), ymd.next()) else {
        return Err(bad());
    };
    let date = (
        digits(y, 4).ok_or_else(bad)?,
        digits(m, 2).ok_or_else(bad)?,
        digits(d, 2).ok_or_else(bad)?,
    );
    let (clock, zone) = if let Some(clock) = rest.strip_suffix('Z') {
        (clock, Zone::Utc)
    } else if let Some(at) = rest.rfind(['+', '-']) {
        let (clock, offset) = rest.split_at(at);
        let sign = if offset.starts_with('-') { -1 } else { 1 };
        let (h, m) = offset[1..].split_once(':').ok_or_else(bad)?;
        let h: i32 = digits(h, 2).ok_or_else(bad)?;
        let m: i32 = digits(m, 2).ok_or_else(bad)?;
        (clock, Zone::Offset(sign * h, sign * m))
    } else {
        (rest, Zone::Local)
    };
    let parts: Vec<&str> = clock.split(':').collect();
    let time = match parts.as_slice() {
        [h, m] => (digits(h, 2).ok_or_else(bad)?, digits(m, 2).ok_or_else(bad)?, 0),
        [h, m, sec] => (
            digits(h, 2).ok_or_else(bad)?,
            digits(m, 2).ok_or_else(bad)?,
            digits(sec, 2).ok_or_else(bad)?,
        ),
        _ => return Err(bad()),
    };
    Ok(Stamp { date, time, zone })
}

/// Resolve a stamp to one instant through the time kernel; a gap, a fold without an offset, a
/// wrong offset or an impossible date refuses 109 with a fix that shows the zone's calendar.
fn resolve(stamp: &Stamp, zone: &ZoneRef) -> Result<DcInstant, Refuse> {
    let refuse = |e: TimeRefusal| {
        Refuse::new(e.code(), e.to_string()).fix(fdcare_cmd(
            "calendar show",
            vec!["--site".to_owned(), zone.as_str().to_owned()],
        ))
    };
    let (y, m, d) = stamp.date;
    let (h, min, sec) = stamp.time;
    let date = CivilDate::new(y, m, d).map_err(refuse)?;
    let time = CivilTime::new(h, min, sec).map_err(refuse)?;
    match stamp.zone {
        Zone::Local => CivilDateTime::new(date, time, zone.clone()).to_instant(),
        Zone::Utc => ZoneRef::new("UTC")
            .and_then(|utc| CivilDateTime::new(date, time, utc).to_instant()),
        Zone::Offset(h, m) => UtcOffset::from_hours_minutes(h, m).and_then(|offset| {
            CivilDateTime::new(date, time, zone.clone()).to_instant_with_offset(offset)
        }),
    }
    .map_err(refuse)
}

fn law(e: &LawRefusal) -> Refuse {
    Refuse::new(e.code(), e.to_string())
}

/// The audited preset for a registered clock edition.
fn preset(edition: &Edition) -> Result<LegalClock, TimeRefusal> {
    if edition.id.as_str() == TX_WAITING_EDITION_ID {
        LegalClock::tx_cremation_wait_48h(edition.id.clone())
    } else {
        // Zero gap: no reading series can show continuity, so no discharge applies here.
        LegalClock::tx_holding_limit_24h_unread_default(edition.id.clone(), Duration::ZERO)
    }
}

fn hours(d: Duration) -> String {
    let micros = d.as_micros();
    let (h, rem) = (micros / 3_600_000_000, micros % 3_600_000_000);
    if rem == 0 {
        format!("{h}")
    } else {
        format!("{h}h{:02}m", rem / 60_000_000)
    }
}

fn discharge(d: &Discharge) -> String {
    match d {
        Discharge::Refrigeration {
            max_temp,
            scale,
            max_reading_gap,
        } => format!(
            "refrigeration at or below {max_temp} {scale:?}, readings at most {}s apart",
            max_reading_gap.as_micros() / 1_000_000
        ),
        Discharge::Embalmed => "embalmed".to_owned(),
        Discharge::SealedCasket => "sealed casket".to_owned(),
        Discharge::PermitOrOrder { permit_kind } => format!("permit or order: {permit_kind}"),
    }
}

fn reading(instant: Option<DcInstant>, zone: &ZoneRef) -> Result<JsonValue, Refuse> {
    instant.map_or(Ok(JsonValue::Null), |at| {
        Ok(object(vec![
            ("utc", s(super::calendar::stamp(at.to_secs_and_subsec_micros().0, UtcOffset::UTC))),
            ("local", s(local(at, zone).map_err(|e| Refuse::new(e.code(), e.to_string()))?)),
        ]))
    })
}

/// The elapsed time from `from` to `to`, in hours.
fn span(from: DcInstant, to: Option<DcInstant>) -> JsonValue {
    to.map_or(JsonValue::Null, |to| {
        s(hours(Duration::from_micros(to.as_micros() - from.as_micros())))
    })
}

pub(super) fn explain(ctx: &Ctx<'_>) -> Result<Done, Refuse> {
    let verb = &ctx.row.name;
    let raw_rule = one_arg(ctx.rest, verb, "<rule>")?;
    let from_raw = ctx.parsed.read_options.get("--from").map(|v| v.trim());
    let from_arg = from_raw.unwrap_or("<t>").to_owned();
    let Some(&(id, text)) = RULES.iter().find(|(id, _)| *id == raw_rule) else {
        let ids: Vec<&str> = RULES.iter().map(|(id, _)| *id).collect();
        return Err(unknown("clock rule", raw_rule, &ids, |near| {
            fdcare_cmd(verb, vec![near.to_owned(), "--from".to_owned(), from_arg])
        }));
    };
    let Some(from_raw) = from_raw else {
        return Err(Refuse::new(
            346,
            format!("missing --from <t>; usage: `fdcare {verb} <rule> --from <t> [--json]`"),
        )
        .fix(fdcare_cmd(verb, vec![id.to_owned(), "--from".to_owned(), "<t>".to_owned()])));
    };
    let stamp = parse_stamp(from_raw)?;
    let edition = decode_fmt_edition_1(text).map_err(|e| law(&e))?;
    let digest = edition_canonical_digest(&edition).map_err(|e| law(&e))?;
    let clock = preset(&edition).map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    let start = resolve(&stamp, &clock.zone)?;
    let (start_civil, _) = CivilDateTime::from_instant(start, clock.zone.clone())
        .map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    edition
        .check_date_admissible(start_civil.date())
        .map_err(|e| law(&e))?;
    let mut sink = VecLawTraceSink::new();
    let admission = match ctx.parsed.bound_world.as_ref() {
        Some(bound) => Some(
            edition
                .check_world_admission(bound.world(), &mut sink)
                .map_err(|e| law(&e))?,
        ),
        None => None,
    };
    let deadlines: BoundDeadlines = clock
        .compute_deadlines(&ClockEvidence::point(start, start))
        .map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    let mut done = json_and_text(ctx, &edition, digest, &clock, start, &deadlines, admission.as_ref())?;
    let law_lines: Vec<String> = sink
        .events
        .iter()
        .map(|e| e.to_jsonl(0, &ctx.row.name, "fdcare clock explain"))
        .collect();
    if !law_lines.is_empty() {
        done.decision = format!("{}\n{}", law_lines.join("\n"), done.decision);
    }
    Ok(done)
}

#[allow(clippy::too_many_lines)]
fn json_and_text(
    ctx: &Ctx<'_>,
    edition: &Edition,
    digest: fdcare_core::ids::Digest32,
    clock: &LegalClock,
    start: DcInstant,
    deadlines: &BoundDeadlines,
    admission: Option<&WorldAdmission>,
) -> Result<Done, Refuse> {
    let zone = &clock.zone;
    let (rule_kind, from_event, duration, discharges) = match &clock.rule {
        ClockRule::Limit {
            from,
            max,
            discharged_by,
        } => (
            "Limit",
            format!("{from:?}"),
            format!("{}h", hours(*max)),
            discharged_by.iter().map(discharge).collect::<Vec<String>>(),
        ),
        ClockRule::MinimumWait { from, min } => (
            "MinimumWait",
            format!("{from:?}"),
            format!("{}h", hours(*min)),
            Vec::new(),
        ),
        ClockRule::CivilDeadline {
            anchor,
            days,
            count,
        } => (
            "CivilDeadline",
            format!("{anchor:?}"),
            format!("{days} days ({count:?})"),
            Vec::new(),
        ),
    };
    let param = if edition.id.as_str() == TX_WAITING_EDITION_ID {
        let p = edition
            .params
            .lookup_at(edition.id.as_str(), WAITING_PARAM, edition.effective.from())
            .map_err(|e| law(&e))?;
        object(vec![
            ("name", s(p.name.as_str())),
            (
                "value",
                opt(p.value.as_integer().map(|v| v.to_string())),
            ),
            ("unit", s(p.unit.as_str())),
            ("provision", s(p.provision.as_str())),
        ])
    } else {
        JsonValue::Null
    };
    let indeterminate: Vec<JsonValue> = edition
        .aspects
        .iter()
        .filter_map(|(name, aspect)| match aspect {
            RuleAspect::Indeterminate { reason } => Some(object(vec![
                ("aspect", s(name.as_str())),
                ("reason", s(format!("{reason:?}"))),
            ])),
            _ => None,
        })
        .collect();
    let (admission_label, admission_fix) = match admission {
        Some(WorldAdmission::Admitted { verification_label }) => {
            (format!("Admitted({verification_label})"), None)
        }
        Some(WorldAdmission::Indeterminate { reason, fix }) => {
            (format!("Indeterminate({reason:?})"), Some(fix.clone()))
        }
        None => ("unbound".to_owned(), None),
    };
    let binding_reading = format!("{:?}", deadlines.binding_reading);
    let binds = if rule_kind == "Limit" {
        "a Limit binds at the earlier reading (ADR-TIME-03)"
    } else {
        "a MinimumWait binds at the later reading (ADR-TIME-03)"
    };
    let start_local = local(start, zone).map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    let binding_local =
        local(deadlines.binding, zone).map_err(|e| Refuse::new(e.code(), e.to_string()))?;
    let text = format!(
        "{} ({}, {}) {rule_kind} {duration} from {from_event} in {}\nfrom      {start_local}\nelapsed   {}\nwall      {}\nbinding   {binding_local} ({binding_reading}; {binds})\n",
        edition.id.as_str(),
        edition.verification.label(),
        format_args!("{:?}", clock.semantics_status),
        zone.as_str(),
        deadlines
            .elapsed
            .map_or_else(|| Ok("-".to_owned()), |d| local(d, zone))
            .map_err(|e| Refuse::new(e.code(), e.to_string()))?,
        deadlines
            .wall_clock
            .map_or_else(|| Ok("-".to_owned()), |d| local(d, zone))
            .map_err(|e| Refuse::new(e.code(), e.to_string()))?,
    );
    let json = seal(
        ok_envelope(ctx, digest)
            .data_extension("rule", s(edition.id.as_str()))
            .data_extension(
                "edition",
                object(vec![
                    ("id", s(edition.id.as_str())),
                    ("jurisdiction", s(edition.jurisdiction.as_str())),
                    ("topic", s(edition.topic.as_str())),
                    ("verification", s(edition.verification.label())),
                    ("effective_from", s(edition.effective.from().to_string())),
                    ("verified_to", s(edition.verified_to.to_string())),
                    ("digest", s(digest.to_hex())),
                    (
                        "start_event",
                        opt(edition.clock.as_ref().map(|c| c.start_event.clone())),
                    ),
                    ("param", param),
                    ("indeterminate_aspects", JsonValue::Array(indeterminate)),
                ]),
            )
            .data_extension(
                "clock",
                object(vec![
                    ("kind", s(rule_kind)),
                    ("from_event", s(from_event.as_str())),
                    ("duration", s(duration.as_str())),
                    ("zone", s(zone.as_str())),
                    (
                        "reading",
                        opt(clock.reading.map(|r| format!("{r:?}"))),
                    ),
                    ("semantics_status", s(format!("{:?}", clock.semantics_status))),
                    (
                        "discharged_by",
                        JsonValue::Array(discharges.into_iter().map(s).collect()),
                    ),
                    ("discharge_evaluated", JsonValue::Bool(false)),
                ]),
            )
            .data_extension("from", reading(Some(start), zone)?)
            .data_extension(
                "readings",
                object(vec![
                    ("elapsed", reading(deadlines.elapsed, zone)?),
                    ("wall_clock", reading(deadlines.wall_clock, zone)?),
                    ("wall_clock_hours", span(start, deadlines.wall_clock)),
                    (
                        "wall_clock_hit_gap",
                        JsonValue::Bool(deadlines.wall_clock_hit_gap),
                    ),
                ]),
            )
            .data_extension(
                "binding",
                object(vec![
                    ("reading", s(binding_reading.as_str())),
                    ("utc", s(super::calendar::stamp(
                        deadlines.binding.to_secs_and_subsec_micros().0,
                        UtcOffset::UTC,
                    ))),
                    ("local", s(binding_local.as_str())),
                    ("why", s(binds)),
                ]),
            )
            .data_extension("world_admission", s(admission_label.as_str()))
            .data_extension("world_admission_fix", opt(admission_fix)),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &ctx.row.name,
            "explained",
            &[
                ("rule", edition.id.as_str().to_owned()),
                ("binding_reading", binding_reading),
                ("edition_digest", digest.to_hex()),
                ("duration", duration.clone()),
            ],
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chicago() -> ZoneRef {
        ZoneRef::new("America/Chicago").unwrap()
    }

    #[test]
    fn stamps_parse_three_forms_and_refuse_other_shapes_346() {
        assert_eq!(
            parse_stamp("2026-03-07T22:00").unwrap(),
            Stamp {
                date: (2026, 3, 7),
                time: (22, 0, 0),
                zone: Zone::Local
            }
        );
        assert_eq!(parse_stamp("2026-11-01T01:30:00-05:00").unwrap().zone, Zone::Offset(-5, 0));
        assert_eq!(parse_stamp("2026-03-08T04:00:00Z").unwrap().zone, Zone::Utc);
        for bad in ["2026-03-07", "2026-3-07T22:00", "2026-03-07T22", "yesterday", "2026-03-07T22:00+5"] {
            assert_eq!(parse_stamp(bad).unwrap_err().code, 346, "{bad}");
        }
    }

    #[test]
    fn gaps_folds_wrong_offsets_and_impossible_dates_refuse_109_with_the_site_calendar_fix() {
        let zone = chicago();
        for raw in [
            "2026-03-08T02:30",
            "2026-11-01T01:30",
            "2026-03-07T22:00-05:00",
            "2026-02-30T10:00",
        ] {
            let refuse = resolve(&parse_stamp(raw).unwrap(), &zone).unwrap_err();
            assert_eq!(refuse.code, 109, "{raw}");
            let fix = refuse.fix.unwrap();
            assert_eq!(fix.verb, "calendar show");
            assert_eq!(fix.argv, vec!["--site", "America/Chicago"]);
        }
        // An explicit offset picks one side of the fold.
        let early = resolve(&parse_stamp("2026-11-01T01:30-05:00").unwrap(), &zone).unwrap();
        let late = resolve(&parse_stamp("2026-11-01T01:30-06:00").unwrap(), &zone).unwrap();
        assert_eq!(late.as_micros() - early.as_micros(), 3_600_000_000);
    }

    #[test]
    fn registered_rules_decode_and_the_waiting_preset_matches_its_edition_param() {
        for (id, text) in RULES {
            let edition = decode_fmt_edition_1(text).unwrap();
            assert_eq!(edition.id.as_str(), id);
            assert!(edition.clock.is_some(), "{id} carries a [clock] table");
        }
        let waiting = decode_fmt_edition_1(RULES[1].1).unwrap();
        let param = waiting
            .params
            .lookup_at(waiting.id.as_str(), WAITING_PARAM, waiting.effective.from())
            .unwrap();
        let ClockRule::MinimumWait { min, .. } = preset(&waiting).unwrap().rule else {
            panic!("waiting preset is a MinimumWait");
        };
        assert_eq!(Some(i128::from(min.as_micros() / 3_600_000_000)), param.value.as_integer());
    }

    #[test]
    fn spring_gap_readings_match_the_plan_fixture_shape() {
        let zone = chicago();
        let start = resolve(&parse_stamp("2026-03-07T22:00").unwrap(), &zone).unwrap();
        for (id, text) in RULES {
            let edition = decode_fmt_edition_1(text).unwrap();
            let d = preset(&edition)
                .unwrap()
                .compute_deadlines(&ClockEvidence::point(start, start))
                .unwrap();
            if id == TX_WAITING_EDITION_ID {
                assert_eq!(local(d.binding, &zone).unwrap(), "2026-03-09T23:00:00-05:00 CDT");
                assert_eq!(format!("{:?}", d.binding_reading), "Elapsed");
            } else {
                assert_eq!(local(d.binding, &zone).unwrap(), "2026-03-08T22:00:00-05:00 CDT");
                assert_eq!(format!("{:?}", d.binding_reading), "WallClock");
                assert_eq!(span(start, d.wall_clock), JsonValue::Str("23".to_owned()));
            }
        }
    }

    #[test]
    fn stamps_outside_the_edition_interval_refuse_114() {
        let edition = decode_fmt_edition_1(RULES[1].1).unwrap();
        let date = CivilDate::new(2027, 3, 13).unwrap();
        assert_eq!(law(&edition.check_date_admissible(date).unwrap_err()).code, 114);
        let before = CivilDate::new(2025, 12, 31).unwrap();
        assert_eq!(law(&edition.check_date_admissible(before).unwrap_err()).code, 114);
    }
}
