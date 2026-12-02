//! `calendar show --site S | --source SRC | --mmwr` (plan §8.5–§8.7; the 109 fix).
//!
//! - `--mmwr`: the pinned CDC MMWR week oracle (`fdcare-core::time::mmwr`): its provenance,
//!   digests and the per-year week table. Weeks never sum to months (102).
//! - `--source SRC`: a source's release calendar from `registries/sources.toml`: its watch
//!   cadence and the editions watching it, and the §10.4 resolver lanes with their outcome
//!   vintage rule and maximum age.
//! - `--site S`: a site calendar. No site registry exists at M0, so a site resolves to a pinned
//!   `FD-TZDATA-00` zone with calendar-day counting: the verb lists that zone's offset changes in
//!   the `as_of` year, each a spring gap or a fall fold where a bare local stamp refuses 109. No
//!   holiday calendar is registered, so a business-day count refuses 109.

use std::fmt::Write as _;

use fdcare_cli::verbs::fdcare_cmd;
use fdcare_core::time::mmwr::pinned_mmwr_oracle;
use fdcare_core::time::{
    CivilDate, CivilDateTime, CivilTime, DcInstant, TimeRefusal, UtcOffset, ZoneRef,
    pinned_tzdata_digest, pinned_tzdata_version, pinned_zone_ids,
};

use super::{
    Ctx, Done, JsonValue, Refuse, Sources, decision, int, no_args, object, ok_envelope, opt,
    resolver_lanes, s, seal, strs, unknown,
};

/// One change of a zone's UTC offset.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Transition {
    /// First UTC second at the new offset.
    pub at: i64,
    pub before: (UtcOffset, &'static str),
    pub after: (UtcOffset, &'static str),
}

fn time_refusal(e: &TimeRefusal) -> Refuse {
    Refuse::new(e.code(), e.to_string())
}

/// `YYYY-MM-DDTHH:MM:SS` followed by `Z` or the offset, from a UTC second and an offset.
pub(super) fn stamp(utc_secs: i64, offset: UtcOffset) -> String {
    let local = crate::format_unix_utc(utc_secs + i64::from(offset.as_seconds()));
    let wall = local.trim_end_matches('Z');
    if offset == UtcOffset::UTC {
        format!("{wall}Z")
    } else {
        format!("{wall}{offset}")
    }
}

/// An instant read in `zone`: local wall time with its offset, then the zone abbreviation.
pub(super) fn local(instant: DcInstant, zone: &ZoneRef) -> Result<String, TimeRefusal> {
    let (offset, _, abbr) = zone.offset_at(instant)?;
    let (secs, _) = instant.to_secs_and_subsec_micros();
    Ok(format!("{} {abbr}", stamp(secs, offset)))
}

/// The calendar year of the invocation's `as_of` stamp (`YYYY-…`).
pub(super) fn as_of_year(as_of: &str) -> Result<i16, Refuse> {
    as_of
        .get(..4)
        .and_then(|y| y.parse::<i16>().ok())
        .ok_or_else(|| Refuse::new(109, format!("as_of '{as_of}' carries no calendar year")))
}

fn year_start(year: i16) -> Result<i64, TimeRefusal> {
    let midnight = CivilTime::new(0, 0, 0)?;
    let utc = ZoneRef::new("UTC")?;
    let instant = CivilDateTime::new(CivilDate::new(year, 1, 1)?, midnight, utc).to_instant()?;
    Ok(instant.to_secs_and_subsec_micros().0)
}

fn offset_at(zone: &ZoneRef, secs: i64) -> Result<(UtcOffset, &'static str), TimeRefusal> {
    let (offset, _, abbr) = zone.offset_at(DcInstant::from_secs(secs)?)?;
    Ok((offset, abbr))
}

/// Every offset change of `zone` in calendar `year` (UTC), read from the pinned tzdata through
/// `ZoneRef::offset_at`: an hourly scan, then a binary search for the exact second.
pub(super) fn transitions(zone: &ZoneRef, year: i16) -> Result<Vec<Transition>, TimeRefusal> {
    let lo = year_start(year)?;
    let hi = year_start(year + 1)?;
    let mut out = Vec::new();
    let mut prev_t = lo;
    let mut prev = offset_at(zone, lo)?;
    let mut t = lo;
    while t < hi {
        t = (t + 3_600).min(hi);
        let cur = offset_at(zone, t)?;
        if cur.0 != prev.0 {
            // The offset at `prev_t` is `prev`, at `t` it is `cur`: find the first second at `cur`.
            let (mut a, mut b) = (prev_t, t);
            while b - a > 1 {
                let mid = a + (b - a) / 2;
                if offset_at(zone, mid)?.0 == prev.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            out.push(Transition {
                at: b,
                before: prev,
                after: offset_at(zone, b)?,
            });
        }
        prev = cur;
        prev_t = t;
    }
    Ok(out)
}

fn transition_json(t: &Transition) -> JsonValue {
    let gap = t.after.0.as_seconds() > t.before.0.as_seconds();
    let (kind, effect) = if gap {
        ("gap", "local stamps in [wall_before, wall_after) do not exist; a bare one refuses 109")
    } else {
        ("fold", "local stamps in [wall_after, wall_before) occur twice; without an offset one refuses 109")
    };
    object(vec![
        ("at_utc", s(stamp(t.at, UtcOffset::UTC))),
        ("kind", s(kind)),
        ("wall_before", s(stamp(t.at, t.before.0))),
        ("wall_after", s(stamp(t.at, t.after.0))),
        ("abbr_before", s(t.before.1)),
        ("abbr_after", s(t.after.1)),
        ("effect", s(effect)),
    ])
}

/// `calendar show`: exactly one of `--site S`, `--source SRC` or `--mmwr`.
pub(super) fn show(ctx: &Ctx<'_>) -> Result<Done, Refuse> {
    no_args(ctx.rest, &ctx.row.name)?;
    let mmwr = ctx.parsed.passed_flags.iter().any(|f| f == "--mmwr");
    let site = ctx.parsed.read_options.get("--site").map(|v| v.trim());
    let source = ctx.parsed.source.as_deref().map(str::trim);
    match (site, source, mmwr) {
        (Some(site), None, false) => site_calendar(ctx, site),
        (None, Some(source), false) => source_calendar(ctx, source),
        (None, None, true) => mmwr_calendar(ctx),
        _ => Err(Refuse::new(
            346,
            "choose exactly one calendar: --site S, --source SRC or --mmwr",
        )
        .fix(fdcare_cmd(&ctx.row.name, vec!["--mmwr".to_owned()]))),
    }
}

fn mmwr_calendar(ctx: &Ctx<'_>) -> Result<Done, Refuse> {
    let oracle = pinned_mmwr_oracle().map_err(|e| time_refusal(&e))?;
    let years: Vec<JsonValue> = oracle
        .mmwr_years
        .iter()
        .map(|y| {
            object(vec![
                ("year", int(y.year)),
                ("week1_start", s(y.week1_start.to_string())),
                ("last_week_end", s(y.last_week_end.to_string())),
                ("weeks", int(y.weeks)),
            ])
        })
        .collect();
    let first = oracle.mmwr_years.first().map(|y| y.year);
    let last = oracle.mmwr_years.last().map(|y| y.year);
    let mut text = format!(
        "MMWR oracle {} (as of {}), table {}\nweeks run Sunday to Saturday; week 1 is the first with at least 4 days in the year\n",
        oracle.oracle_id, oracle.as_of, oracle.table_file_digest
    );
    for y in &oracle.mmwr_years {
        let _ = writeln!(
            text,
            "{}  week 1 starts {}  {} weeks  ends {}",
            y.year, y.week1_start, y.weeks, y.last_week_end
        );
    }
    let json = seal(
        ok_envelope(ctx, oracle.table_file_digest)
            .data_extension("calendar", s("mmwr"))
            .data_extension("oracle_id", s(oracle.oracle_id.as_str()))
            .data_extension("source_url", s(oracle.source_url.as_str()))
            .data_extension("source_doc_digest", s(oracle.source_doc_digest.to_hex()))
            .data_extension("oracle_as_of", s(oracle.as_of.as_str()))
            .data_extension("table_file_digest", s(oracle.table_file_digest.to_hex()))
            .data_extension("global_row_digest", s(oracle.global_row_digest.to_hex()))
            .data_extension("first_year", opt(first.map(|y| y.to_string())))
            .data_extension("last_year", opt(last.map(|y| y.to_string())))
            .data_extension(
                "definition",
                s("Sunday-to-Saturday weeks; week 1 is the first week with at least 4 days in the calendar year"),
            )
            .data_extension("years", JsonValue::Array(years))
            .data_extension(
                "rule",
                s("MMWR weeks never sum to months (102); a week label outside the oracle's years refuses 109"),
            ),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &ctx.row.name,
            "shown",
            &[
                ("calendar", "mmwr".to_owned()),
                ("years", oracle.mmwr_years.len().to_string()),
                ("table_file_digest", oracle.table_file_digest.to_hex()),
            ],
        ),
    })
}

fn source_calendar(ctx: &Ctx<'_>, raw: &str) -> Result<Done, Refuse> {
    let sources = Sources::pinned()?;
    let row = sources.find(raw, |near| {
        fdcare_cmd(&ctx.row.name, vec!["--source".to_owned(), near.to_owned()])
    })?;
    let table = sources.table(&row.id);
    let cadence = table
        .and_then(|t| t.get("cadence_days"))
        .and_then(fdcare_core::registry::TomlValue::as_usize);
    let watched_by: Vec<&str> = table
        .and_then(|t| t.get("watched_by"))
        .and_then(fdcare_core::registry::TomlValue::as_array)
        .map(|items| items.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();
    let lanes = resolver_lanes(&row.id);
    let mut text = format!("{}  {} ({})\n", row.id, row.name, row.publisher);
    match cadence {
        Some(days) => {
            let _ = writeln!(
                text,
                "watched every {days} days by {}",
                watched_by.join(", ")
            );
        }
        None => text.push_str("no watch cadence is registered\n"),
    }
    let _ = writeln!(text, "resolver lanes: {}", lanes.len());
    let json = seal(
        ok_envelope(ctx, sources.digest)
            .data_extension("calendar", s("source"))
            .data_extension("source", s(row.id.as_str()))
            .data_extension("name", s(row.name.as_str()))
            .data_extension("registry_digest", s(sources.digest.to_hex()))
            .data_extension("watch_cadence_days", opt(cadence.map(|d| d.to_string())))
            .data_extension("watched_by", strs(watched_by.iter().copied()))
            .data_extension("lanes", JsonValue::Array(lanes.clone()))
            .data_extension(
                "rule",
                s("lags schedule work and never fill `available`; a capture older than a lane's max age is Stale"),
            ),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &ctx.row.name,
            "shown",
            &[
                ("calendar", "source".to_owned()),
                ("source", row.id.clone()),
                ("lanes", lanes.len().to_string()),
            ],
        ),
    })
}

fn site_calendar(ctx: &Ctx<'_>, raw: &str) -> Result<Done, Refuse> {
    let zone = ZoneRef::new(raw).map_err(|_| {
        let zones = pinned_zone_ids();
        unknown("site", raw, &zones, |near| {
            fdcare_cmd(&ctx.row.name, vec!["--site".to_owned(), near.to_owned()])
        })
    })?;
    let year = as_of_year(ctx.as_of)?;
    let found = transitions(&zone, year).map_err(|e| time_refusal(&e))?;
    let digest = pinned_tzdata_digest();
    let mut text = format!(
        "site {} (pinned FD-TZDATA-00 {}, calendar days, no holiday calendar), {year}\n",
        zone.as_str(),
        pinned_tzdata_version()
    );
    for t in &found {
        let _ = writeln!(
            text,
            "{}  {} {} -> {} {}",
            stamp(t.at, UtcOffset::UTC),
            stamp(t.at, t.before.0),
            t.before.1,
            stamp(t.at, t.after.0),
            t.after.1
        );
    }
    if found.is_empty() {
        text.push_str("no offset change this year\n");
    }
    let json = seal(
        ok_envelope(ctx, digest)
            .data_extension("calendar", s("site"))
            .data_extension("site", s(zone.as_str()))
            .data_extension("resolved_as", s("pinned FD-TZDATA-00 zone; no site registry exists at M0"))
            .data_extension("tzdata_version", s(pinned_tzdata_version()))
            .data_extension("tzdata_digest", s(digest.to_hex()))
            .data_extension("year", int(year))
            .data_extension("day_count", s("Calendar"))
            .data_extension("holiday_calendar", JsonValue::Null)
            .data_extension(
                "transitions",
                JsonValue::Array(found.iter().map(transition_json).collect()),
            )
            .data_extension(
                "rule",
                s("a bare local stamp in a gap or fold refuses 109 and is never normalized; give an explicit offset, and a business-day count needs a registered holiday calendar"),
            ),
    )?;
    Ok(Done {
        json,
        text,
        decision: decision(
            &ctx.row.name,
            "shown",
            &[
                ("calendar", "site".to_owned()),
                ("site", zone.as_str().to_owned()),
                ("transitions", found.len().to_string()),
            ],
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chicago_2027_has_the_plan_fixture_gap_and_fold() {
        let zone = ZoneRef::new("America/Chicago").unwrap();
        let found = transitions(&zone, 2027).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(stamp(found[0].at, UtcOffset::UTC), "2027-03-14T08:00:00Z");
        assert_eq!(stamp(found[0].at, found[0].before.0), "2027-03-14T02:00:00-06:00");
        assert_eq!(stamp(found[0].at, found[0].after.0), "2027-03-14T03:00:00-05:00");
        assert_eq!((found[0].before.1, found[0].after.1), ("CST", "CDT"));
        assert_eq!(stamp(found[1].at, found[1].before.0), "2027-11-07T02:00:00-05:00");
        assert_eq!(stamp(found[1].at, found[1].after.0), "2027-11-07T01:00:00-06:00");
        assert!(transitions(&ZoneRef::new("UTC").unwrap(), 2027).unwrap().is_empty());
    }

    #[test]
    fn as_of_year_refuses_109_without_a_year() {
        assert_eq!(as_of_year("1970-04-11T00:00:00Z").unwrap(), 1970);
        assert_eq!(as_of_year("x").unwrap_err().code, 109);
    }

    #[test]
    fn local_reads_an_instant_in_its_zone() {
        let zone = ZoneRef::new("America/Chicago").unwrap();
        let instant = DcInstant::from_secs(1_804_226_400).unwrap();
        assert_eq!(local(instant, &zone).unwrap(), "2027-03-05T00:00:00-06:00 CST");
    }
}
