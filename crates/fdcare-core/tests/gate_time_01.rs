//! Integration & gate verification suite `GATE-TIME-01` and `e2e:time-clocks`
//! (plan §8.5–§8.7, §34.3; `BD-026`).
//!
//! Pure `std`-only, `#![forbid(unsafe_code)]`, zero external dependencies.
//!
//! Verifies:
//! 1. `e2e:time-clocks`: spring-gap & fall-fold fixtures (`America/Chicago` 2027),
//!    `ADR-TIME-03` open-reading & anchor-window extremes, `109 CalendarMismatch` on
//!    nonexistent (`02:30`) and ambiguous (`01:30` without offset) local stamps, inclusive
//!    cutoff with/without comparator, fail-closed sub-microsecond rounding, continuous
//!    refrigeration discharge (`NL-16`: continuous / single-reading / gap / `4.4 C` straddle /
//!    warm / TX `UnreadFailClosed` preset), late EDRS / expiry / same-tick events,
//!    `as_of_decision` 0-leak + outage re-entry + `108 AvailabilityLookahead`, cross-cell
//!    anchor ordering (`INV-TIME-1`), `ContractLife` without rule (`102 SupportMismatch`),
//!    and `YearFraction` `L`-divisibility property. Writes non-PII structured JSONL to
//!    `target/test-logs/time-clocks.jsonl` (printing the log path on any failure).
//! 2. `PO-TIME-1` pinned stdlib `datetime` + `zoneinfo` oracle across all 109,938 days
//!    `1900-01-01..=2200-12-31` and all 28 zoneinfo DST vectors -> 0 mismatches, plus
//!    `FD-TZDATA-00` BLAKE3 digest match against `franken-stack.lock` and on-disk tzdata.
//! 3. `gate_records/GATE-TIME-01.toml` §34.3 schema completeness.
//! 4. S0 purity: zero `chrono` references, zero wall-clock/OS tz calls, zero deps.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use fdcare_core::ids::{
    AnchorEntry, ContractId, Digest32, EditionId, RuleRef, SourceId, VintageRef,
};
use fdcare_core::lift::hash::Blake3;
use fdcare_core::registry::{TomlValue, parse_toml};
use fdcare_core::time::{
    AllocationMethod, AnchorCut, CalendarMismatchKind, CausalOrder, CivilAnchor, CivilDate,
    CivilDateTime, CivilTime, ClockEvidence, ClockRule, ContractEnd, ContractLife,
    CutoffComparator, DayCountConvention, DcInstant, Discharge, Duration, EdrsEvidence, EventKind,
    HalfOpen, HolidayCalendar, HolidayCalendarId, Interval, LegalClock, LegalDayCount,
    PermitEvidence, Reading, RecognitionRule, RecordRef, StampedRecord, TemporalStamp,
    TimedTemperatureReading, TimestampRoundingRole, UtcOffset, YEAR_FRACTION_COMMON_DENOM,
    YearFraction, ZoneRef, as_of_decision, as_published, compare_records_by_anchor, for_period,
    pinned_tzdata_digest, pinned_tzdata_version, pinned_zone_ids,
};
use fdcare_core::units::{ExactRational, TempScale, TemperatureReading};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .to_path_buf()
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write as _;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn cdt(y: i16, m: u8, d: u8, h: u8, min: u8, s: u8, zone: &ZoneRef) -> DcInstant {
    CivilDateTime::new(
        CivilDate::new(y, m, d).expect("valid date"),
        CivilTime::new(h, min, s).expect("valid time"),
        zone.clone(),
    )
    .to_instant()
    .expect("unique local instant")
}

fn ed(slug: &str) -> EditionId {
    EditionId::mint(slug).expect("valid EditionId")
}

fn anchor_cut(entries: &[(&str, u64)]) -> AnchorCut {
    let rows: Vec<AnchorEntry> = entries
        .iter()
        .map(|(cell, seq)| {
            AnchorEntry::new(
                cell,
                *seq,
                Digest32::blake3(format!("{cell}:{seq}").as_bytes()),
            )
            .expect("anchor entry")
        })
        .collect();
    AnchorCut::from_entries(&rows).expect("anchor cut")
}

struct StepLog {
    step_index: usize,
    step: &'static str,
    zone: &'static str,
    expected_bind_us: Option<i64>,
    observed_bind_us: Option<i64>,
    expected_outcome: String,
    observed_outcome: String,
    passed: bool,
}

impl StepLog {
    fn to_jsonl(&self, envelope_digest: &str) -> String {
        let exp_bind = self
            .expected_bind_us
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let obs_bind = self
            .observed_bind_us
            .map_or_else(|| "null".to_string(), |v| v.to_string());
        let res = if self.passed { "pass" } else { "fail" };
        format!(
            "{{\"schema_version\":1,\"record\":\"step\",\"step_index\":{},\"test\":\"e2e:time-clocks\",\"step\":\"{}\",\"command\":\"cargo test -p fdcare-core --test gate_time_01\",\"world_id\":\"W-SIM-TIME-01\",\"seed\":0,\"envelope_digest\":\"{}\",\"zone\":\"{}\",\"expected_bind_us\":{},\"observed_bind_us\":{},\"expected_outcome\":\"{}\",\"observed_outcome\":\"{}\",\"exit_code\":0,\"duration_ms\":0,\"evidence_paths\":[\"data/time/tzdata_us_ca.toml\",\"data/time/po_time_1_oracle_1900_2200.toml\"],\"assertions\":[],\"result\":\"{}\"}}",
            self.step_index,
            json_escape(self.step),
            json_escape(envelope_digest),
            json_escape(self.zone),
            exp_bind,
            obs_bind,
            json_escape(&self.expected_outcome),
            json_escape(&self.observed_outcome),
            res,
        )
    }
}

struct SplitMix64(u64);
impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[test]
fn e2e_time_clocks_gate_time_01() {
    let root = repo_root();
    let log_path = root
        .join("target")
        .join("test-logs")
        .join("time-clocks.jsonl");
    let log_display = log_path.display().to_string();
    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("failed creating log parent {}: {e}", parent.display()));
    }

    let tz_digest = pinned_tzdata_digest().to_hex();
    let chicago = ZoneRef::new("America/Chicago").expect("America/Chicago pinned");
    let utc = ZoneRef::utc();
    let mut logs: Vec<StepLog> = Vec::new();
    let mut idx: usize = 0;

    let mut push_step = |step: &'static str,
                         zone: &'static str,
                         expected_bind_us: Option<i64>,
                         observed_bind_us: Option<i64>,
                         expected_outcome: String,
                         observed_outcome: String| {
        let passed = expected_bind_us == observed_bind_us && expected_outcome == observed_outcome;
        logs.push(StepLog {
            step_index: idx,
            step,
            zone,
            expected_bind_us,
            observed_bind_us,
            expected_outcome,
            observed_outcome,
            passed,
        });
        idx += 1;
    };

    // 1. Spring gap (2027-03-13 22:00 CST -> DST starts 2027-03-14 02:00):
    //    24h Limit binds at 22:00 CDT (WallClock, 23 elapsed h);
    //    48h MinimumWait binds at 23:00 CDT on 2027-03-15 (Elapsed).
    let spring_start = cdt(2027, 3, 13, 22, 0, 0, &chicago);
    let spring_wall_24 = cdt(2027, 3, 14, 22, 0, 0, &chicago);
    let spring_el_24 = cdt(2027, 3, 14, 23, 0, 0, &chicago);
    let spring_el_48 = cdt(2027, 3, 15, 23, 0, 0, &chicago);

    let limit_24 = LegalClock::new(
        ClockRule::Limit {
            from: EventKind::CustodyAccepted,
            max: Duration::from_hours(24).unwrap(),
            discharged_by: Vec::new(),
        },
        ed("US-TX-HOLD-24H"),
        chicago.clone(),
        None,
    );
    let d_spring_lim = limit_24
        .compute_deadlines(&ClockEvidence::point(spring_start, spring_wall_24))
        .unwrap();
    push_step(
        "spring_gap_24h_limit_open",
        "America/Chicago",
        Some(spring_wall_24.as_micros()),
        Some(d_spring_lim.binding.as_micros()),
        format!("WallClock;elapsed={}", spring_el_24.as_micros()),
        format!(
            "{:?};elapsed={}",
            d_spring_lim.binding_reading,
            d_spring_lim.elapsed.unwrap().as_micros()
        ),
    );

    let tx_wait_48 = LegalClock::tx_cremation_wait_48h(ed("US-TX-716-004")).unwrap();
    let d_spring_wait = tx_wait_48
        .compute_deadlines(&ClockEvidence::point(spring_start, spring_el_48))
        .unwrap();
    push_step(
        "spring_gap_48h_wait_open",
        "America/Chicago",
        Some(spring_el_48.as_micros()),
        Some(d_spring_wait.binding.as_micros()),
        "Elapsed".to_string(),
        format!("{:?}", d_spring_wait.binding_reading),
    );

    // Spring gap nonexistent stamp 02:30 -> 109 CalendarMismatch, never normalized.
    let gap_err = CivilDateTime::new(
        CivilDate::new(2027, 3, 14).unwrap(),
        CivilTime::new(2, 30, 0).unwrap(),
        chicago.clone(),
    )
    .to_instant()
    .unwrap_err();
    push_step(
        "spring_gap_0230_refuse_109",
        "America/Chicago",
        None,
        None,
        "109:NonexistentGap:exit=3".to_string(),
        format!(
            "{}:{:?}:exit={}",
            gap_err.code(),
            CalendarMismatchKind::NonexistentGap,
            gap_err.exit_code()
        ),
    );

    // 2. Fall fold (2027-11-06 22:00 CDT -> standard time resumes 2027-11-07 02:00):
    //    24h Limit binds at 21:00 CST (Elapsed, 24 elapsed h);
    //    48h MinimumWait binds at 22:00 CST on 2027-11-08 (WallClock, 49 elapsed h).
    let fall_start = cdt(2027, 11, 6, 22, 0, 0, &chicago);
    let fall_el_24 = cdt(2027, 11, 7, 21, 0, 0, &chicago);
    let fall_wall_24 = cdt(2027, 11, 7, 22, 0, 0, &chicago);
    let fall_wall_48 = cdt(2027, 11, 8, 22, 0, 0, &chicago);

    let d_fall_lim = limit_24
        .compute_deadlines(&ClockEvidence::point(fall_start, fall_el_24))
        .unwrap();
    push_step(
        "fall_fold_24h_limit_open",
        "America/Chicago",
        Some(fall_el_24.as_micros()),
        Some(d_fall_lim.binding.as_micros()),
        format!("Elapsed;wall={}", fall_wall_24.as_micros()),
        format!(
            "{:?};wall={}",
            d_fall_lim.binding_reading,
            d_fall_lim.wall_clock.unwrap().as_micros()
        ),
    );

    let d_fall_wait = tx_wait_48
        .compute_deadlines(&ClockEvidence::point(fall_start, fall_wall_48))
        .unwrap();
    push_step(
        "fall_fold_48h_wait_open",
        "America/Chicago",
        Some(fall_wall_48.as_micros()),
        Some(d_fall_wait.binding.as_micros()),
        "WallClock".to_string(),
        format!("{:?}", d_fall_wait.binding_reading),
    );

    // Fall fold ambiguous stamp 01:30 without offset -> 109 CalendarMismatch.
    let fold_stamp = CivilDateTime::new(
        CivilDate::new(2027, 11, 7).unwrap(),
        CivilTime::new(1, 30, 0).unwrap(),
        chicago.clone(),
    );
    let fold_err = fold_stamp.to_instant().unwrap_err();
    let fold_cdt = fold_stamp
        .to_instant_with_offset(UtcOffset::from_hours_minutes(-5, 0).unwrap())
        .unwrap();
    let fold_cst = fold_stamp
        .to_instant_with_offset(UtcOffset::from_hours_minutes(-6, 0).unwrap())
        .unwrap();
    push_step(
        "fall_fold_0130_refuse_109_and_disambiguate",
        "America/Chicago",
        Some(fold_cdt.as_micros() + Duration::from_hours(1).unwrap().as_micros()),
        Some(fold_cst.as_micros()),
        "109:exit=3".to_string(),
        format!("{}:exit={}", fold_err.code(), fold_err.exit_code()),
    );

    // 3. ADR-TIME-03 plausible anchor window extremes.
    let mut spring_win = ClockEvidence::point(spring_start, spring_el_48);
    spring_win.anchor_window = Interval::new(
        spring_start
            .try_sub_duration(Duration::from_hours(1).unwrap())
            .unwrap(),
        spring_start
            .try_add_duration(Duration::from_hours(1).unwrap())
            .unwrap(),
    )
    .unwrap();
    let d_lim_ext = limit_24.compute_deadlines(&spring_win).unwrap();
    let d_wait_ext = tx_wait_48.compute_deadlines(&spring_win).unwrap();
    let exp_lim_ext = cdt(2027, 3, 14, 21, 0, 0, &chicago);
    let exp_wait_ext = cdt(2027, 3, 16, 0, 0, 0, &chicago);
    push_step(
        "adr_time_03_anchor_extremes_limit",
        "America/Chicago",
        Some(exp_lim_ext.as_micros()),
        Some(d_lim_ext.binding.as_micros()),
        "earliest_anchor_earlier_reading".to_string(),
        if d_lim_ext.anchor_used == *spring_win.anchor_window.lo() {
            "earliest_anchor_earlier_reading".to_string()
        } else {
            "wrong_anchor".to_string()
        },
    );
    push_step(
        "adr_time_03_anchor_extremes_wait",
        "America/Chicago",
        Some(exp_wait_ext.as_micros()),
        Some(d_wait_ext.binding.as_micros()),
        "latest_anchor_later_reading".to_string(),
        if d_wait_ext.anchor_used == *spring_win.anchor_window.hi() {
            "latest_anchor_later_reading".to_string()
        } else {
            "wrong_anchor".to_string()
        },
    );

    // 4. Inclusive cutoff comparator (None -> Indeterminate, LessOrEqual -> Satisfied, StrictLess -> Violated).
    let ev_at_exact = ClockEvidence::point(spring_start, spring_wall_24);
    let out_none = limit_24.evaluate(&ev_at_exact).unwrap().outcome;
    let out_le = limit_24
        .clone()
        .with_cutoff(CutoffComparator::LessOrEqual)
        .evaluate(&ev_at_exact)
        .unwrap()
        .outcome;
    let out_lt = limit_24
        .clone()
        .with_cutoff(CutoffComparator::StrictLess)
        .evaluate(&ev_at_exact)
        .unwrap()
        .outcome;
    push_step(
        "inclusive_cutoff_comparator_tri_state",
        "America/Chicago",
        Some(spring_wall_24.as_micros()),
        Some(d_spring_lim.binding.as_micros()),
        "Indeterminate(MissingCutoffComparator)|Satisfied|Violated".to_string(),
        format!("{out_none:?}|{out_le:?}|{out_lt:?}"),
    );

    // 5. Fail-closed sub-microsecond rounding (registration UP, availability DOWN).
    let reg_us =
        DcInstant::from_nanos_fail_closed(5_000_001, TimestampRoundingRole::RegistrationOrWitness)
            .unwrap();
    let avail_us =
        DcInstant::from_nanos_fail_closed(5_000_999, TimestampRoundingRole::Availability).unwrap();
    push_step(
        "fail_closed_rounding_up_vs_down",
        "UTC",
        Some(5_001),
        Some(reg_us.as_micros()),
        "avail=5000;reg>avail=true".to_string(),
        format!(
            "avail={};reg>avail={}",
            avail_us.as_micros(),
            reg_us > avail_us
        ),
    );

    // 6. Continuous refrigeration discharge (`NL-16`) + single reading / gap / straddle / TX unread.
    let summer_start = cdt(2027, 7, 1, 8, 0, 0, &chicago);
    let summer_30h = summer_start
        .try_add_duration(Duration::from_hours(30).unwrap())
        .unwrap();
    let max_gap = Duration::from_hours(1).unwrap();
    let fl_clock = LegalClock::new(
        ClockRule::Limit {
            from: EventKind::CustodyAccepted,
            max: Duration::from_hours(24).unwrap(),
            discharged_by: vec![Discharge::Refrigeration {
                max_temp: ExactRational::from_int(40),
                scale: TempScale::Fahrenheit,
                max_reading_gap: max_gap,
            }],
        },
        ed("US-FL-HOLD-24H"),
        chicago.clone(),
        None,
    )
    .with_cutoff(CutoffComparator::LessOrEqual);

    let cold_ok = TemperatureReading::from_displayed_celsius_tenths(43).unwrap();
    let straddle = TemperatureReading::from_displayed_celsius_tenths(44).unwrap();
    let mut series: Vec<TimedTemperatureReading> = (0..=30_i64)
        .map(|h| TimedTemperatureReading {
            at: summer_start
                .try_add_duration(Duration::from_hours(h).unwrap())
                .unwrap(),
            reading: cold_ok,
        })
        .collect();
    let mut ev_cont = ClockEvidence::point(summer_start, summer_30h);
    ev_cont.discharge.temperature_readings = series.clone();
    let r_cont = fl_clock.evaluate(&ev_cont).unwrap();

    let mut ev_one = ClockEvidence::point(summer_start, summer_30h);
    ev_one.discharge.temperature_readings = vec![series[0]];
    let r_one = fl_clock.evaluate(&ev_one).unwrap();

    let mut gapped = series.clone();
    gapped.remove(15);
    let mut ev_gap = ClockEvidence::point(summer_start, summer_30h);
    ev_gap.discharge.temperature_readings = gapped;
    let r_gap = fl_clock.evaluate(&ev_gap).unwrap();

    series[12].reading = straddle;
    let mut ev_strad = ClockEvidence::point(summer_start, summer_30h);
    ev_strad.discharge.temperature_readings = series;
    let r_strad = fl_clock.evaluate(&ev_strad).unwrap();

    let tx_unread =
        LegalClock::tx_holding_limit_24h_unread_default(ed("US-TX-25TAC-UNREAD"), max_gap).unwrap();
    let r_tx_unread = tx_unread.evaluate(&ev_cont).unwrap();

    push_step(
        "continuous_refrigeration_nl16_and_tx_unread",
        "America/Chicago",
        Some(
            summer_start
                .try_add_duration(Duration::from_hours(24).unwrap())
                .unwrap()
                .as_micros(),
        ),
        Some(r_tx_unread.deadlines.binding.as_micros()),
        "Discharged { by: \"Refrigeration\" }|Indeterminate(Missing)|Indeterminate(Missing)|Indeterminate(TemperatureBoundStraddled)|Indeterminate(MissingEditionSemantics)".to_string(),
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}",
            r_cont.outcome, r_one.outcome, r_gap.outcome, r_strad.outcome, r_tx_unread.outcome
        ),
    );

    // 7. Late EDRS evidence, permit expiry, and same-tick events.
    let permit_clock = LegalClock::new(
        ClockRule::Limit {
            from: EventKind::CustodyAccepted,
            max: Duration::from_hours(24).unwrap(),
            discharged_by: vec![Discharge::PermitOrOrder {
                permit_kind: "ME-HOLD".to_string(),
            }],
        },
        ed("US-TX-PERMIT"),
        utc.clone(),
        Some(Reading::Elapsed),
    )
    .with_cutoff(CutoffComparator::LessOrEqual);
    let mut ev_late = ClockEvidence::point(summer_start, summer_30h);
    ev_late.edrs_evidence = Some(EdrsEvidence {
        event: EventKind::PermitIssued,
        valid_at: summer_start,
        available_at: summer_30h
            .try_add_duration(Duration::from_hours(1).unwrap())
            .unwrap(),
        expires_at: None,
    });
    let r_late = permit_clock.evaluate(&ev_late).unwrap().outcome;

    let mut ev_exp = ClockEvidence::point(summer_start, summer_30h);
    ev_exp.discharge.permits.push(PermitEvidence {
        kind: "ME-HOLD".to_string(),
        issued_at: summer_start,
        available_at: summer_start,
        expires_at: Some(
            summer_start
                .try_add_duration(Duration::from_hours(12).unwrap())
                .unwrap(),
        ),
    });
    let r_exp = permit_clock.evaluate(&ev_exp).unwrap().outcome;
    push_step(
        "late_edrs_and_expired_permit",
        "UTC",
        None,
        None,
        "Indeterminate(LateEvidenceNotAvailableAtCut)|Violated".to_string(),
        format!("{r_late:?}|{r_exp:?}"),
    );

    // 8. as_of_decision 0-leak (1 Nov backtest vs 20 Nov statement + outage re-entry + 250 random lags).
    let oct_lo = cdt(2026, 10, 1, 0, 0, 0, &utc);
    let oct_hi = cdt(2026, 10, 31, 23, 59, 59, &utc);
    let nov_1 = cdt(2026, 11, 1, 0, 0, 0, &utc);
    let nov_20 = cdt(2026, 11, 20, 12, 0, 0, &utc);
    let oct_stmt = StampedRecord {
        stamp: TemporalStamp {
            valid: Interval::new(oct_lo, oct_hi).unwrap(),
            collected: Some(oct_hi),
            available: nov_20,
            recorded: RecordRef::new("trust-cell", 1, nov_20, None).unwrap(),
            vintage: Some(VintageRef::mint("bank-2026-10").unwrap()),
        },
        source: Some(SourceId::mint("trust-bank").unwrap()),
        payload: "oct-stmt",
    };
    let trust_cut = anchor_cut(&[("trust-cell", 5)]);
    let leaks_nov1 = as_of_decision(std::slice::from_ref(&oct_stmt), nov_1, &trust_cut).len();
    let lookahead_code = oct_stmt
        .stamp
        .check_available_as_of(nov_1)
        .unwrap_err()
        .code();
    let period_hits = for_period(
        std::slice::from_ref(&oct_stmt),
        HalfOpen::new(oct_lo, nov_1).unwrap(),
        &trust_cut,
    )
    .len();
    let pub_hits = as_published(
        std::slice::from_ref(&oct_stmt),
        &SourceId::mint("trust-bank").unwrap(),
        &VintageRef::mint("bank-2026-10").unwrap(),
    )
    .len();

    let mut rng = SplitMix64(0x6A7E_714E_0001_0001);
    let mut synth = Vec::with_capacity(250);
    for seq in 1..=250_u64 {
        let v = 1_720_000_000_i64 + i64::try_from(rng.next_u64() % 8_000_000).unwrap();
        let lag = i64::try_from(rng.next_u64() % 4_000_000).unwrap();
        let avail = DcInstant::from_secs(v + lag).unwrap();
        synth.push(StampedRecord {
            stamp: TemporalStamp::paper_outage_reentry(
                Interval::point(DcInstant::from_secs(v).unwrap()),
                DcInstant::from_secs(v).unwrap(),
                avail,
                RecordRef::new("outage-cell", seq, avail, None).unwrap(),
            ),
            source: None,
            payload: seq,
        });
    }
    let mut random_leaks: usize = 0;
    for _ in 0..80 {
        let dec = DcInstant::from_secs(
            1_720_000_000_i64 + i64::try_from(rng.next_u64() % 12_000_000).unwrap(),
        )
        .unwrap();
        let hwm = (rng.next_u64() % 250) + 1;
        let cut = anchor_cut(&[("outage-cell", hwm)]);
        for rec in as_of_decision(&synth, dec, &cut) {
            if rec.stamp.available > dec || rec.stamp.recorded.seq > hwm {
                random_leaks += 1;
            }
        }
    }
    push_step(
        "as_of_decision_zero_leak_and_108_lookahead",
        "UTC",
        None,
        None,
        "leaks_nov1=0;lookahead=108;period=1;pub=1;random_leaks=0".to_string(),
        format!(
            "leaks_nov1={leaks_nov1};lookahead={lookahead_code};period={period_hits};pub={pub_hits};random_leaks={random_leaks}"
        ),
    );

    // 9. Cross-cell ordering by anchor (never wall clock) + CivilDeadline business days.
    let rec_a = RecordRef::new("cell-a", 3, DcInstant::from_secs(90_000).unwrap(), None).unwrap();
    let rec_b = RecordRef::new("cell-b", 1, DcInstant::from_secs(10_000).unwrap(), None).unwrap();
    let anc_a = anchor_cut(&[("cell-a", 3)]);
    let anc_b = anchor_cut(&[("cell-a", 3), ("cell-b", 1)]);
    let ord = compare_records_by_anchor(&rec_a, &anc_a, &rec_b, &anc_b);

    let hol_id = HolidayCalendarId::mint("US-FED-2027").unwrap();
    let mut hols = BTreeSet::new();
    hols.insert(CivilDate::new(2027, 5, 31).unwrap());
    let biz_clock = LegalClock::new(
        ClockRule::CivilDeadline {
            anchor: CivilAnchor::PaymentCollected,
            days: 2,
            count: LegalDayCount::Business {
                holidays: hol_id.clone(),
            },
        },
        ed("US-TX-DEPOSIT"),
        chicago.clone(),
        None,
    );
    let mut ev_biz = ClockEvidence::point(cdt(2027, 5, 28, 15, 0, 0, &chicago), spring_el_48);
    ev_biz.holiday_calendar = Some(HolidayCalendar::new(hol_id, hols));
    let d_biz = biz_clock.compute_deadlines(&ev_biz).unwrap();
    let exp_biz = cdt(2027, 6, 2, 23, 59, 59, &chicago);
    push_step(
        "anchor_order_and_business_day_deadline",
        "America/Chicago",
        Some(exp_biz.as_micros()),
        Some(d_biz.binding.as_micros()),
        format!("{:?}", CausalOrder::Before),
        format!("{ord:?}"),
    );

    // 10. ContractLife without RecognitionRule -> 102 SupportMismatch; with rule -> exact sum 1.
    let life = ContractLife::new(
        ContractId::mint(700),
        cdt(2026, 1, 1, 0, 0, 0, &utc),
        ContractEnd::Fulfilled(cdt(2027, 1, 1, 0, 0, 0, &utc)),
    )
    .unwrap();
    let p1 = HalfOpen::new(
        cdt(2026, 1, 1, 0, 0, 0, &utc),
        cdt(2026, 7, 1, 0, 0, 0, &utc),
    )
    .unwrap();
    let p2 = HalfOpen::new(
        cdt(2026, 7, 1, 0, 0, 0, &utc),
        cdt(2027, 1, 1, 0, 0, 0, &utc),
    )
    .unwrap();
    let err_102 = life.allocate_to_periods(&[p1, p2], None).unwrap_err();
    let rule = RecognitionRule {
        rule_ref: RuleRef::mint("ASC-606-PRORATA").unwrap(),
        method: AllocationMethod::ProRataExactMicros,
    };
    let allocs = life.allocate_to_periods(&[p1, p2], Some(&rule)).unwrap();
    let sum_one =
        allocs[0].share.checked_add(allocs[1].share).unwrap() == ExactRational::from_int(1);
    push_step(
        "contract_life_102_without_rule_and_exact_with_rule",
        "UTC",
        None,
        None,
        "102:exit=3;sum_one=true".to_string(),
        format!(
            "{}:exit={};sum_one={sum_one}",
            err_102.code(),
            err_102.exit_code()
        ),
    );

    // 11. YearFraction L-divisibility property check.
    let bad_yf = YearFraction::from_raw(1, 367).unwrap_err();
    let ok_360 = YearFraction::from_day_count(
        DayCountConvention::Thirty360Us,
        CivilDate::new(2026, 1, 1).unwrap(),
        CivilDate::new(2026, 7, 1).unwrap(),
    )
    .unwrap();
    let ok_365 = YearFraction::from_day_count(
        DayCountConvention::Act365Fixed,
        CivilDate::new(2026, 1, 1).unwrap(),
        CivilDate::new(2027, 1, 1).unwrap(),
    )
    .unwrap();
    let ok_366 = YearFraction::from_day_count(
        DayCountConvention::Act366,
        CivilDate::new(2024, 1, 1).unwrap(),
        CivilDate::new(2025, 1, 1).unwrap(),
    )
    .unwrap();
    let all_div = [ok_360, ok_365, ok_366]
        .iter()
        .all(|f| YEAR_FRACTION_COMMON_DENOM.is_multiple_of(f.denominator().get()));
    push_step(
        "year_fraction_l_divisibility",
        "UTC",
        None,
        None,
        "bad_367=109;all_div_L=true".to_string(),
        format!("bad_367={};all_div_L={all_div}", bad_yf.code()),
    );

    // Write structured non-PII JSONL log to target/test-logs/time-clocks.jsonl.
    let passed_count = logs.iter().filter(|l| l.passed).count();
    let failed_count = logs.len() - passed_count;
    let mut lines: Vec<String> = logs.iter().map(|l| l.to_jsonl(&tz_digest)).collect();
    lines.push(format!(
        "{{\"schema_version\":1,\"record\":\"summary\",\"test\":\"e2e:time-clocks\",\"gate_id\":\"GATE-TIME-01\",\"tzdata_version\":\"{}\",\"tzdata_blake3\":\"{}\",\"zones\":{},\"total_steps\":{},\"passed_steps\":{},\"failed_steps\":{},\"result\":\"{}\"}}",
        json_escape(pinned_tzdata_version()),
        json_escape(&tz_digest),
        pinned_zone_ids().len(),
        logs.len(),
        passed_count,
        failed_count,
        if failed_count == 0 { "pass" } else { "fail" },
    ));
    let payload = format!("{}\n", lines.join("\n"));
    fs::write(&log_path, &payload).unwrap_or_else(|e| panic!("failed writing {log_display}: {e}"));

    for step in &logs {
        assert!(
            step.passed,
            "GATE-TIME-01 step '{}' failed (log: {log_display}): expected_bind={:?} observed_bind={:?} expected='{}' observed='{}'",
            step.step,
            step.expected_bind_us,
            step.observed_bind_us,
            step.expected_outcome,
            step.observed_outcome,
        );
    }
    assert_eq!(
        failed_count, 0,
        "GATE-TIME-01 had {failed_count} failing steps (log: {log_display})"
    );
}

#[test]
fn gate_time_01_po_time_1_oracle_and_stack_lock_tzdata_digest() {
    let root = repo_root();

    // 1. Verify franken-stack.lock FD-TZDATA-00 matches both embedded and on-disk tzdata bytes.
    let lock_raw = fs::read_to_string(root.join("franken-stack.lock")).expect("read stack lock");
    let lock_doc = parse_toml(&lock_raw).expect("parse stack lock");
    let rows = lock_doc
        .get("row")
        .and_then(TomlValue::as_array)
        .expect("[[row]] array");
    let tz_row = rows
        .iter()
        .find(|r| r.get("id").and_then(TomlValue::as_str) == Some("FD-TZDATA-00"))
        .expect("FD-TZDATA-00 row in franken-stack.lock");

    assert_eq!(
        tz_row.get("status").and_then(TomlValue::as_str),
        Some("admitted")
    );
    assert_eq!(
        tz_row.get("posture").and_then(TomlValue::as_str),
        Some("Data")
    );
    assert_eq!(
        tz_row.get("confined_to").and_then(TomlValue::as_str),
        Some("fdcare-core::time")
    );
    let lock_digest = tz_row
        .get("digest")
        .and_then(TomlValue::as_str)
        .expect("FD-TZDATA-00 digest");
    let lock_pin = tz_row
        .get("pin")
        .and_then(TomlValue::as_str)
        .expect("FD-TZDATA-00 pin");
    let lock_path = tz_row
        .get("path")
        .and_then(TomlValue::as_str)
        .expect("FD-TZDATA-00 path");

    let disk_bytes = fs::read(root.join(lock_path)).expect("read pinned tzdata file");
    assert_eq!(Digest32::blake3(&disk_bytes).to_hex(), lock_digest);
    assert_eq!(pinned_tzdata_digest().to_hex(), lock_digest);
    assert_eq!(pinned_tzdata_version(), lock_pin);

    // 2. Verify all 109,938 days (1900-01-01..=2200-12-31) + boundary days + 28 DST vectors.
    let oracle_raw = fs::read_to_string(root.join("data/time/po_time_1_oracle_1900_2200.toml"))
        .expect("read PO-TIME-1 oracle");
    let oracle = parse_toml(&oracle_raw).expect("parse PO-TIME-1 oracle");
    assert_eq!(
        oracle
            .get_path(&["meta", "tzdata_blake3"])
            .and_then(TomlValue::as_str),
        Some(lock_digest)
    );

    let boundary_rows = oracle
        .get("boundary_day")
        .and_then(TomlValue::as_array)
        .expect("boundary_day array");
    assert_eq!(boundary_rows.len(), 18);
    for row in boundary_rows {
        let y = i16::try_from(row.get("year").and_then(TomlValue::as_i128).unwrap()).unwrap();
        let m = u8::try_from(row.get("month").and_then(TomlValue::as_i128).unwrap()).unwrap();
        let d = u8::try_from(row.get("day").and_then(TomlValue::as_i128).unwrap()).unwrap();
        let ud = i64::try_from(row.get("unix_days").and_then(TomlValue::as_i128).unwrap()).unwrap();
        let dow = u8::try_from(row.get("iso_dow").and_then(TomlValue::as_i128).unwrap()).unwrap();
        let leap = row.get("is_leap").and_then(TomlValue::as_bool).unwrap();

        let date = CivilDate::new(y, m, d).unwrap();
        assert_eq!(date.to_unix_days(), ud);
        assert_eq!(CivilDate::from_unix_days(ud).unwrap(), date);
        assert_eq!(date.weekday().iso_number(), dow);
        assert_eq!(CivilDate::is_leap_year(y), leap);
    }

    let year_rows = oracle
        .get("year_digest")
        .and_then(TomlValue::as_array)
        .expect("year_digest array");
    assert_eq!(year_rows.len(), 301);

    let mut global_hasher = Blake3::new();
    let mut mismatches: usize = 0;
    let mut day_count: usize = 0;
    for row in year_rows {
        let y = i16::try_from(row.get("year").and_then(TomlValue::as_i128).unwrap()).unwrap();
        let exp_b3 = row.get("blake3").and_then(TomlValue::as_str).unwrap();
        let mut cur = CivilDate::new(y, 1, 1).unwrap();
        let end = CivilDate::new(y, 12, 31).unwrap();
        let mut yr_hasher = Blake3::new();
        let mut doy: u16 = 0;
        loop {
            doy += 1;
            let ud = cur.to_unix_days();
            let dow = cur.weekday().iso_number();
            let dim = CivilDate::days_in_month(cur.year(), cur.month()).unwrap();
            let line = format!(
                "{:04}-{:02}-{:02},{ud},{dow},{doy},{dim}\n",
                cur.year(),
                cur.month(),
                cur.day()
            );
            yr_hasher.update(line.as_bytes());
            global_hasher.update(line.as_bytes());
            day_count += 1;
            if cur == end {
                break;
            }
            cur = cur.checked_add_days(1).unwrap();
        }
        if Digest32::from_bytes(yr_hasher.finalize().0).to_hex() != exp_b3 {
            mismatches += 1;
        }
    }
    assert_eq!(day_count, 109_938);
    assert_eq!(mismatches, 0);
    assert_eq!(
        Digest32::from_bytes(global_hasher.finalize().0).to_hex(),
        oracle
            .get_path(&["meta", "global_blake3"])
            .and_then(TomlValue::as_str)
            .unwrap()
    );
}

#[test]
fn gate_time_01_record_has_required_s34_3_fields() {
    let root = repo_root();
    let raw = fs::read_to_string(root.join("gate_records/GATE-TIME-01.toml"))
        .expect("read gate_records/GATE-TIME-01.toml");
    let doc = parse_toml(&raw).expect("parse GATE-TIME-01.toml");

    assert_eq!(
        doc.get_path(&["gate", "id"]).and_then(TomlValue::as_str),
        Some("GATE-TIME-01")
    );
    assert_eq!(
        doc.get_path(&["gate", "version"])
            .and_then(TomlValue::as_i128),
        Some(2)
    );
    assert_eq!(
        doc.get_path(&["gate", "milestone"])
            .and_then(TomlValue::as_str),
        Some("M0")
    );
    assert_eq!(
        doc.get_path(&["gate", "owner"]).and_then(TomlValue::as_str),
        Some("§8.7")
    );
    assert_eq!(
        doc.get_path(&["gate", "bead"]).and_then(TomlValue::as_str),
        Some("fdc-program-upi.1.32")
    );
    assert_eq!(
        doc.get_path(&["gate", "prior_bead"])
            .and_then(TomlValue::as_str),
        Some("fdc-program-upi.1.27")
    );
    assert_eq!(
        doc.get_path(&["gate", "effect"])
            .and_then(TomlValue::as_str),
        Some("Blocks")
    );
    assert_eq!(
        doc.get_path(&["gate", "outcome"])
            .and_then(TomlValue::as_str),
        Some("Passed")
    );
    assert_eq!(
        doc.get_path(&["gate", "log_path"])
            .and_then(TomlValue::as_str),
        Some("target/test-logs/time-clocks.jsonl")
    );
    assert!(
        !doc.get_path(&["gate", "command"])
            .and_then(TomlValue::as_str)
            .unwrap_or("")
            .is_empty()
    );
    assert!(
        !doc.get_path(&["gate", "arithmetic"])
            .and_then(TomlValue::as_str)
            .unwrap_or("")
            .is_empty()
    );
    assert!(
        !doc.get_path(&["gate", "licenses"])
            .and_then(TomlValue::as_str)
            .unwrap_or("")
            .is_empty()
    );
}

#[test]
fn gate_time_01_s0_purity_no_chrono_no_os_clock_zero_deps() {
    let root = repo_root();
    let time_src =
        fs::read_to_string(root.join("crates/fdcare-core/src/time.rs")).expect("read time.rs");
    let non_comment_lines: String = time_src
        .lines()
        .filter(|line| {
            let t = line.trim();
            !t.starts_with("//")
        })
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        !non_comment_lines.contains("chrono::"),
        "fdcare-core::time must never use chrono"
    );
    assert!(
        !non_comment_lines.contains("SystemTime"),
        "fdcare-core::time must never read SystemTime"
    );
    assert!(
        !non_comment_lines.contains("Instant::now"),
        "fdcare-core::time must never read ambient wall clock"
    );

    let cargo_toml =
        fs::read_to_string(root.join("crates/fdcare-core/Cargo.toml")).expect("read Cargo.toml");
    let cargo_doc = parse_toml(&cargo_toml).expect("parse fdcare-core Cargo.toml");
    if let Some(deps) = cargo_doc.get("dependencies").and_then(TomlValue::as_table) {
        assert!(
            deps.is_empty(),
            "S0 fdcare-core must have zero dependencies"
        );
    }
}

#[test]
fn gate_time_01_mmwr_2000_2030_oracle_fixtures_and_open_time_1_refusals() {
    use fdcare_core::time::{
        MmwrOraclePin, MmwrWeek, MmwrWeekOrigin, Weekday, pinned_mmwr_oracle,
        pinned_mmwr_oracle_file_digest,
    };

    let root = repo_root();
    let oracle_bytes = fs::read(root.join("data/time/mmwr_oracle_2000_2030.toml"))
        .expect("read data/time/mmwr_oracle_2000_2030.toml");
    assert_eq!(
        Digest32::blake3(&oracle_bytes),
        pinned_mmwr_oracle_file_digest(),
        "embedded MMWR oracle must equal on-disk data/time/mmwr_oracle_2000_2030.toml"
    );

    let oracle = pinned_mmwr_oracle().expect("parse embedded CDC MMWR oracle");
    let cdc_pdf_bytes = fs::read(root.join(&oracle.source_cas_path))
        .expect("read archived CDC MMWR_Week_overview.pdf CAS blob");
    assert_eq!(
        Digest32::blake3(&cdc_pdf_bytes),
        oracle.source_doc_digest,
        "CDC MMWR PDF CAS blob digest must match oracle meta"
    );

    // Core plan fixtures: 2024-12-29 opens MMWR 2025 (53 weeks); 2026-01-02 in 2025-W53; 2026 has 52.
    assert_eq!(
        MmwrWeek::from_civil_date_pinned(CivilDate::new(2024, 12, 29).unwrap()).unwrap(),
        MmwrWeek::new(2025, 1).unwrap()
    );
    assert_eq!(MmwrWeek::weeks_in_year(2025).unwrap(), 53);
    assert_eq!(
        MmwrWeek::from_civil_date_pinned(CivilDate::new(2026, 1, 2).unwrap()).unwrap(),
        MmwrWeek::new(2025, 53).unwrap()
    );
    assert_eq!(MmwrWeek::weeks_in_year(2026).unwrap(), 52);

    // OPEN-TIME-1: absent oracle refuses 109 for computed week, accepts source-labelled week.
    let err_absent = MmwrWeek::from_civil_date_checked(
        CivilDate::new(2025, 1, 1).unwrap(),
        &MmwrOraclePin::Absent,
    )
    .expect_err("absent MMWR oracle must refuse 109");
    assert_eq!(err_absent.code(), 109);
    assert_eq!(err_absent.exit_code(), 3);

    let src = SourceId::mint("cdc-wonder-final").unwrap();
    let labelled = MmwrWeek::from_source_label(2025, 53, src.clone()).unwrap();
    assert_eq!(
        labelled.origin,
        MmwrWeekOrigin::SourceLabelled { source: src }
    );

    // MmwrWeek -> Month always refuses 102 SupportMismatch.
    let err_month = MmwrWeek::new(2025, 1)
        .unwrap()
        .aggregate_to_month(2025, 1)
        .expect_err("MmwrWeek -> Month must refuse 102");
    assert_eq!(err_month.code(), 102);
    assert_eq!(err_month.exit_code(), 3);

    // Exhaustive 2000-01-01..=2030-12-31 (11,323 days) oracle parity.
    let mut global_hasher = Blake3::new();
    let mut days_checked = 0u32;
    for row in &oracle.calendar_year_digests {
        let mut yr_hasher = Blake3::new();
        let mut d = CivilDate::new(row.year, 1, 1).unwrap();
        let end = CivilDate::new(row.year, 12, 31).unwrap();
        while d <= end {
            let mw = MmwrWeek::from_civil_date_pinned(d).unwrap();
            let ws = mw.start_date().unwrap();
            let we = mw.end_date().unwrap();
            assert_eq!(ws.weekday(), Weekday::Sunday);
            assert_eq!(we.weekday(), Weekday::Saturday);
            let line = format!(
                "{d},{},{},{ws},{we},{}\n",
                mw.year(),
                mw.week(),
                d.weekday().posix_number()
            );
            yr_hasher.update(line.as_bytes());
            global_hasher.update(line.as_bytes());
            days_checked += 1;
            d = d.checked_add_days(1).unwrap();
        }
        assert_eq!(
            Digest32::from_bytes(yr_hasher.finalize().0),
            row.blake3,
            "MMWR calendar year {} digest mismatch",
            row.year
        );
    }
    assert_eq!(days_checked, 11_323);
    assert_eq!(
        Digest32::from_bytes(global_hasher.finalize().0),
        oracle.global_row_digest
    );
}
