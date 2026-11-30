//! Exact instants (`DcInstant`), proleptic Gregorian civil dates/times, pinned
//! US/CA IANA time zones, exact `YearFraction`, quad-temporal `TemporalStamp`
//! with anchor ordering, `LegalClock` evaluation (`ADR-TIME-03`, `NL-16`),
//! `ContractLife` period allocation, and CDC `MmwrWeek` (`OPEN-TIME-1`, `BD-030`)
//! (plan §8.5–§8.7; `BD-026`, `BD-030`, `GATE-TIME-01`).
//!
//! # Layer law (S0)
//!
//! Std-only, zero Cargo dependencies, `#![forbid(unsafe_code)]`, zero `#![feature(...)]`,
//! zero `chrono` types in any public API, zero OS timezone lookups, and checkable on
//! both `nightly-2026-08-31` (`FD-RUST-00`) and stable `1.100`.
//!
//! # `MmwrWeek` (`OPEN-TIME-1`, `BD-030`)
//!
//! `MmwrWeek` lives in [`mmwr`] (and is re-exported at the module root). Computed weeks
//! require a pinned CDC MMWR oracle table digest (`data/time/mmwr_oracle_2000_2030.toml`);
//! when [`MmwrOraclePin::Absent`] is active, only source-labelled MMWR weeks are accepted
//! and computed weeks refuse `109 CalendarMismatch`. `MmwrWeek -> Month` always refuses
//! `102 SupportMismatch`.
//!
//! # Invariants enforced here
//!
//! - **INV-TIME-1:** `DcInstant` arithmetic is exact and checked (never wraps); no
//!   floating-point time enters stamps, ordering, or digests; cross-cell ordering uses
//!   [`AnchorCut`] anchors, never wall clocks.
//! - **INV-TIME-2:** [`as_of_decision`] never returns a record with `available > t_dec`,
//!   even when `valid <= t_dec`; lookahead refuses `FDCARE-REF-108` (`AvailabilityLookahead`,
//!   exit `3`). Paper custody entries re-entered after an outage keep their original time
//!   in `collected` and entry time in `recorded`; clocks run on `valid`. Reporting lags
//!   schedule work and never fill `available`.
//! - **INV-TIME-3:** Legal clocks evaluate per decedent at one atomic evidence cut under
//!   every reading the edition leaves open (`Elapsed`, `WallClock`). A `Limit` binds at the
//!   EARLIER deadline from the EARLIEST plausible anchor; a `MinimumWait` binds at the LATER
//!   deadline from the LATEST plausible anchor (`ADR-TIME-03`). Missing edition semantics,
//!   missing cutoff comparators, or gapped refrigeration readings (`NL-16`) yield
//!   `ClockOutcome::Indeterminate` while preserving conservative scheduling deadlines.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::num::NonZeroU64;
use std::sync::OnceLock;

use crate::ids::{
    AnchorEntry, AnchorRef, ContractId, Digest32, EditionId, RuleRef, SourceId, VintageRef,
};
use crate::money::AsOfInstant;
use crate::registry::{TomlValue, parse_toml};
use crate::units::{BoundEval, BoundIndeterminate, ExactRational, TempScale, TemperatureReading};

// ============================================================================
// Constants & Pinned TZ Data (`FD-TZDATA-00`, zero OS timezone lookup)
// ============================================================================

/// Exact microseconds in one second.
pub const MICROS_PER_SECOND: i64 = 1_000_000;
/// Exact microseconds in one minute.
pub const MICROS_PER_MINUTE: i64 = 60 * MICROS_PER_SECOND;
/// Exact microseconds in one hour.
pub const MICROS_PER_HOUR: i64 = 60 * MICROS_PER_MINUTE;
/// Exact microseconds in one 24-hour day (`86_400_000_000`).
pub const MICROS_PER_DAY: i64 = 86_400 * MICROS_PER_SECOND;
/// Exact microseconds in one 24-hour day as `u64`.
const MICROS_PER_DAY_U64: u64 = 86_400_000_000;
/// Exact seconds in one 24-hour day.
pub const SECS_PER_DAY: i64 = 86_400;

/// Exact common denominator `L = lcm(360, 365, 366) * 86_400_000_000` (`ADR-TIME-01`).
///
/// `lcm(360, 365, 366) = 1_603_080`; `1_603_080 * 86_400_000_000 = 138_506_112_000_000_000`,
/// which is ~133x below `u64::MAX`. Every [`YearFraction`] denominator MUST divide `L`.
pub const YEAR_FRACTION_COMMON_DENOM: u64 = 138_506_112_000_000_000;

/// Embedded pinned IANA tzdata US & Canada transition/rule table (`FD-TZDATA-00`).
const PINNED_TZDATA_TOML: &str = include_str!("../../../data/time/tzdata_us_ca.toml");

/// Return the canonical BLAKE3 digest of the embedded pinned IANA tzdata table (`FD-TZDATA-00`).
#[must_use]
pub fn pinned_tzdata_digest() -> Digest32 {
    Digest32::blake3(PINNED_TZDATA_TOML.as_bytes())
}

/// Return the pinned IANA tzdata release version string embedded in S0 (`FD-TZDATA-00`).
#[must_use]
pub fn pinned_tzdata_version() -> &'static str {
    tz_database().map_or("unavailable", |db| db.iana_version.as_str())
}

/// Return all pinned IANA zone identifiers available in S0 (`FD-TZDATA-00`).
#[must_use]
pub fn pinned_zone_ids() -> Vec<&'static str> {
    tz_database().map_or_else(
        |_| Vec::new(),
        |db| db.zones.keys().map(String::as_str).collect(),
    )
}

// ============================================================================
// Refusals (`102 SupportMismatch`, `108 AvailabilityLookahead`, `109 CalendarMismatch`)
// ============================================================================

/// Specific cause of a `FDCARE-REF-109` (`CalendarMismatch`, exit `3`) refusal.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CalendarMismatchKind {
    /// Local wall-clock time falls inside a DST spring-forward gap (never existed).
    NonexistentGap,
    /// Local wall-clock time falls inside a DST fall-back fold with no explicit offset.
    AmbiguousFoldWithoutOffset,
    /// Supplied UTC offset is not valid for the given local wall-clock time and zone.
    InvalidOffsetForLocalTime,
    /// Zone identifier is not in the pinned `FD-TZDATA-00` database.
    UnknownZone,
    /// Proleptic Gregorian date components are invalid (e.g., `1900-02-29`).
    InvalidDate,
    /// Wall-clock time components are outside `00:00:00..=23:59:59`.
    InvalidTime,
    /// Interval lower bound exceeds upper bound.
    InvalidInterval,
    /// Checked integer arithmetic overflowed (never wraps).
    ArithmeticOverflow,
    /// `YearFraction` denominator does not divide `L = 138_506_112_000_000_000`.
    InvalidYearFractionDenominator,
    /// Holiday calendar missing or mismatched for a `LegalDayCount::Business` clock.
    HolidayCalendarMismatch,
    /// Negative or invalid duration where a non-negative duration is required.
    InvalidDuration,
    /// Invalid cell identifier or anchor structure.
    InvalidRecordOrAnchor,
    /// `OPEN-TIME-1`: computed MMWR week refused while the pinned CDC MMWR table digest is absent.
    MmwrOracleAbsent,
    /// Supplied CDC MMWR oracle digest does not match the pinned oracle table.
    MmwrOracleDigestMismatch,
    /// MMWR week number is outside `1..=weeks_in_year(year)`.
    InvalidMmwrWeek,
}

/// Typed domain-law refusal emitted by `fdcare-core::time` (plan §8.6; guard `G-TIME`).
///
/// Every variant carries its registered `FDCARE-REF-nnn` code (`102`, `108`, or `109`),
/// exit code `3`, guard name, and actionable fix hint matching `registries/refusals.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TimeRefusal {
    /// `FDCARE-REF-102` (`SupportMismatch`, exit `3`): incompatible temporal supports or
    /// `ContractLife` period allocation attempted without a registered recognition rule.
    SupportMismatch {
        left: String,
        right: String,
        detail: String,
    },
    /// `FDCARE-REF-108` (`AvailabilityLookahead`, exit `3`): record with `available > t_dec`
    /// offered to an as-of decision query, backtest, or cut (`INV-TIME-2`).
    AvailabilityLookahead {
        available: DcInstant,
        decision_time: DcInstant,
        record: Option<RecordRef>,
        detail: String,
    },
    /// `FDCARE-REF-109` (`CalendarMismatch`, exit `3`): nonexistent/ambiguous local stamp,
    /// unknown zone, invalid date/time/interval, non-divisor `YearFraction` denominator,
    /// holiday calendar mismatch, or checked arithmetic overflow.
    CalendarMismatch {
        zone: String,
        local_stamp: String,
        kind: CalendarMismatchKind,
        detail: String,
    },
}

impl TimeRefusal {
    /// Catalogue numeric refusal code (`102`, `108`, or `109`).
    #[must_use]
    pub const fn code(&self) -> u16 {
        match self {
            Self::SupportMismatch { .. } => 102,
            Self::AvailabilityLookahead { .. } => 108,
            Self::CalendarMismatch { .. } => 109,
        }
    }

    /// Canonical refusal name from `registries/refusals.toml`.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::SupportMismatch { .. } => "SupportMismatch",
            Self::AvailabilityLookahead { .. } => "AvailabilityLookahead",
            Self::CalendarMismatch { .. } => "CalendarMismatch",
        }
    }

    /// CLI exit code per plan §S10 and §8.6 (always `3` — domain-law refusal).
    #[must_use]
    pub const fn exit_code(&self) -> u8 {
        3
    }

    /// Guard family responsible for this refusal (`G-TIME`).
    #[must_use]
    pub const fn guard(&self) -> &'static str {
        "G-TIME"
    }

    /// Actionable fix hint matching `registries/refusals.toml`.
    #[must_use]
    pub fn fix(&self) -> String {
        match self {
            Self::SupportMismatch { left, right, .. } => {
                format!("fdcare support check {left} {right}")
            }
            Self::AvailabilityLookahead { .. } => "re-run --as-of".to_string(),
            Self::CalendarMismatch { .. } => "fdcare calendar show --site S".to_string(),
        }
    }
}

impl fmt::Display for TimeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FDCARE-REF-{} {} [{} exit={}]: ",
            self.code(),
            self.name(),
            self.guard(),
            self.exit_code()
        )?;
        match self {
            Self::SupportMismatch {
                left,
                right,
                detail,
            } => write!(
                f,
                "incompatible temporal supports {left} vs {right}: {detail} (fix: {})",
                self.fix()
            ),
            Self::AvailabilityLookahead {
                available,
                decision_time,
                detail,
                ..
            } => write!(
                f,
                "record available at {available} exceeds decision cut {decision_time}: {detail} (fix: {})",
                self.fix()
            ),
            Self::CalendarMismatch {
                zone,
                local_stamp,
                kind,
                detail,
            } => write!(
                f,
                "{kind:?} in zone '{zone}' at '{local_stamp}': {detail} (fix: {})",
                self.fix()
            ),
        }
    }
}

impl Error for TimeRefusal {}

fn overflow_err(op: &str) -> TimeRefusal {
    TimeRefusal::CalendarMismatch {
        zone: "UTC".to_string(),
        local_stamp: op.to_string(),
        kind: CalendarMismatchKind::ArithmeticOverflow,
        detail: format!("checked arithmetic overflow in {op}"),
    }
}

// ============================================================================
// DcInstant & Duration (exact i64 microseconds, checked arithmetic, never wraps)
// ============================================================================

/// Fail-closed rounding direction when ingesting finer-than-microsecond timestamps (§8.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TimestampRoundingRole {
    /// Time that must come first (e.g., registration, witness receipt): rounds **UP** (toward `+∞`).
    RegistrationOrWitness,
    /// Time that must follow or gates visibility (e.g., `available`): rounds **DOWN** (toward `-∞`).
    Availability,
}

/// Exact world or journaled microsecond timestamp (`i64` since `1970-01-01T00:00:00Z`; plan §8.5, §12.4).
///
/// Kernels never read a wall clock (`INV-CX-2`, `INV-TIME-1`); `DcInstant` intentionally
/// provides no `now()` or `SystemTime` constructor, and all arithmetic is checked (never wraps).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DcInstant(i64);

impl DcInstant {
    /// Unix epoch (`1970-01-01T00:00:00Z`).
    pub const EPOCH: Self = Self(0);

    /// Construct from exact signed microseconds since Unix epoch (`1970-01-01T00:00:00Z`).
    #[must_use]
    pub const fn from_micros(us: i64) -> Self {
        Self(us)
    }

    /// Construct from exact signed whole seconds since Unix epoch; refuses on `i64` overflow.
    pub fn from_secs(secs: i64) -> Result<Self, TimeRefusal> {
        secs.checked_mul(MICROS_PER_SECOND)
            .map(Self)
            .ok_or_else(|| overflow_err("DcInstant::from_secs"))
    }

    /// Ingest a nanosecond timestamp since Unix epoch with fail-closed rounding (§8.5):
    ///
    /// - [`TimestampRoundingRole::RegistrationOrWitness`] rounds **UP** (`ceil(ns / 1000)`).
    /// - [`TimestampRoundingRole::Availability`] rounds **DOWN** (`floor(ns / 1000)`).
    pub fn from_nanos_fail_closed(
        nanos: i128,
        role: TimestampRoundingRole,
    ) -> Result<Self, TimeRefusal> {
        let q = nanos.div_euclid(1_000);
        let r = nanos.rem_euclid(1_000);
        let rounded_us = match role {
            TimestampRoundingRole::Availability => q,
            TimestampRoundingRole::RegistrationOrWitness => {
                if r == 0 {
                    q
                } else {
                    q.checked_add(1)
                        .ok_or_else(|| overflow_err("DcInstant::from_nanos_fail_closed"))?
                }
            }
        };
        let us = i64::try_from(rounded_us)
            .map_err(|_| overflow_err("DcInstant::from_nanos_fail_closed i64 range"))?;
        Ok(Self(us))
    }

    /// Return exact signed microseconds since Unix epoch.
    #[must_use]
    pub const fn as_micros(self) -> i64 {
        self.0
    }

    /// Split into `(floor_utc_seconds, sub_second_micros_0_to_999999)`.
    #[must_use]
    pub const fn to_secs_and_subsec_micros(self) -> (i64, i64) {
        (
            self.0.div_euclid(MICROS_PER_SECOND),
            self.0.rem_euclid(MICROS_PER_SECOND),
        )
    }

    /// Checked addition of signed microseconds; returns `None` on overflow.
    #[must_use]
    pub const fn checked_add_micros(self, delta_us: i64) -> Option<Self> {
        match self.0.checked_add(delta_us) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }

    /// Checked subtraction returning signed microsecond delta; returns `None` on overflow.
    #[must_use]
    pub const fn checked_sub_micros(self, other: Self) -> Option<i64> {
        self.0.checked_sub(other.0)
    }

    /// Checked addition of signed microseconds; refuses `109` on overflow.
    pub fn try_add_micros(self, delta_us: i64) -> Result<Self, TimeRefusal> {
        self.checked_add_micros(delta_us)
            .ok_or_else(|| overflow_err("DcInstant::try_add_micros"))
    }

    /// Checked addition of an exact [`Duration`]; refuses `109` on overflow.
    pub fn try_add_duration(self, duration: Duration) -> Result<Self, TimeRefusal> {
        self.try_add_micros(duration.as_micros())
    }

    /// Checked subtraction of an exact [`Duration`]; refuses `109` on overflow.
    pub fn try_sub_duration(self, duration: Duration) -> Result<Self, TimeRefusal> {
        self.0
            .checked_sub(duration.as_micros())
            .map(Self)
            .ok_or_else(|| overflow_err("DcInstant::try_sub_duration"))
    }

    /// Checked signed duration difference `self - earlier`; refuses `109` on overflow.
    pub fn try_diff(self, earlier: Self) -> Result<Duration, TimeRefusal> {
        self.checked_sub_micros(earlier)
            .map(Duration::from_micros)
            .ok_or_else(|| overflow_err("DcInstant::try_diff"))
    }

    /// Convert this instant into a local [`CivilDateTime`] and [`UtcOffset`] in `zone`
    /// using only pinned `FD-TZDATA-00` transitions.
    pub fn to_civil_in_zone(
        self,
        zone: &ZoneRef,
    ) -> Result<(CivilDateTime, UtcOffset), TimeRefusal> {
        CivilDateTime::from_instant(self, zone.clone())
    }
}

impl fmt::Display for DcInstant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DcInstant({}us)", self.0)
    }
}

impl From<AsOfInstant> for DcInstant {
    fn from(value: AsOfInstant) -> Self {
        Self(value.as_micros())
    }
}

impl From<DcInstant> for AsOfInstant {
    fn from(value: DcInstant) -> Self {
        Self::from_micros(value.as_micros())
    }
}

/// Exact signed microsecond span (plan §8.5); checked arithmetic, never wraps, no `f64`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Duration(i64);

impl Duration {
    /// Zero duration.
    pub const ZERO: Self = Self(0);

    /// Construct from exact signed microseconds.
    #[must_use]
    pub const fn from_micros(us: i64) -> Self {
        Self(us)
    }

    /// Construct from exact signed seconds; refuses on overflow.
    pub fn from_secs(secs: i64) -> Result<Self, TimeRefusal> {
        secs.checked_mul(MICROS_PER_SECOND)
            .map(Self)
            .ok_or_else(|| overflow_err("Duration::from_secs"))
    }

    /// Construct from exact signed minutes; refuses on overflow.
    pub fn from_minutes(minutes: i64) -> Result<Self, TimeRefusal> {
        minutes
            .checked_mul(MICROS_PER_MINUTE)
            .map(Self)
            .ok_or_else(|| overflow_err("Duration::from_minutes"))
    }

    /// Construct from exact signed hours; refuses on overflow.
    pub fn from_hours(hours: i64) -> Result<Self, TimeRefusal> {
        hours
            .checked_mul(MICROS_PER_HOUR)
            .map(Self)
            .ok_or_else(|| overflow_err("Duration::from_hours"))
    }

    /// Construct from exact signed 24-hour days; refuses on overflow.
    pub fn from_days(days: i64) -> Result<Self, TimeRefusal> {
        days.checked_mul(MICROS_PER_DAY)
            .map(Self)
            .ok_or_else(|| overflow_err("Duration::from_days"))
    }

    /// Exact signed microsecond count.
    #[must_use]
    pub const fn as_micros(self) -> i64 {
        self.0
    }

    /// Returns `true` when this duration is negative.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Checked addition; refuses `109` on overflow.
    pub fn try_add(self, other: Self) -> Result<Self, TimeRefusal> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or_else(|| overflow_err("Duration::try_add"))
    }

    /// Checked subtraction; refuses `109` on overflow.
    pub fn try_sub(self, other: Self) -> Result<Self, TimeRefusal> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or_else(|| overflow_err("Duration::try_sub"))
    }
}

impl fmt::Display for Duration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Duration({}us)", self.0)
    }
}

// ============================================================================
// Intervals: Closed `[lo, hi]` and Half-Open `[lo, hi)` (§8.5)
// ============================================================================

/// Closed interval `[lo, hi]` with validated invariant `lo <= hi` (plan §8.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Interval<T> {
    lo: T,
    hi: T,
}

impl<T: Ord> Interval<T> {
    /// Construct a validated closed interval `[lo, hi]`; refuses `109` if `lo > hi`.
    pub fn new(lo: T, hi: T) -> Result<Self, TimeRefusal> {
        if lo > hi {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: "Interval::new".to_string(),
                kind: CalendarMismatchKind::InvalidInterval,
                detail: "closed interval requires lo <= hi".to_string(),
            });
        }
        Ok(Self { lo, hi })
    }

    /// Construct a single-point closed interval `[point, point]`.
    #[must_use]
    pub fn point(point: T) -> Self
    where
        T: Clone,
    {
        Self {
            lo: point.clone(),
            hi: point,
        }
    }

    /// Lower bound (inclusive).
    #[must_use]
    pub const fn lo(&self) -> &T {
        &self.lo
    }

    /// Upper bound (inclusive).
    #[must_use]
    pub const fn hi(&self) -> &T {
        &self.hi
    }

    /// Returns `true` iff `lo <= x <= hi`.
    #[must_use]
    pub fn contains(&self, x: &T) -> bool {
        &self.lo <= x && x <= &self.hi
    }

    /// Returns `true` iff two closed intervals share at least one point.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.lo <= other.hi && other.lo <= self.hi
    }
}

/// Half-open interval `[lo, hi)` with validated invariant `lo <= hi` (plan §8.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HalfOpen<T> {
    lo: T,
    hi: T,
}

impl<T: Ord> HalfOpen<T> {
    /// Construct a validated half-open interval `[lo, hi)`; refuses `109` if `lo > hi`.
    pub fn new(lo: T, hi: T) -> Result<Self, TimeRefusal> {
        if lo > hi {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: "HalfOpen::new".to_string(),
                kind: CalendarMismatchKind::InvalidInterval,
                detail: "half-open interval requires lo <= hi".to_string(),
            });
        }
        Ok(Self { lo, hi })
    }

    /// Lower bound (inclusive).
    #[must_use]
    pub const fn lo(&self) -> &T {
        &self.lo
    }

    /// Upper bound (exclusive).
    #[must_use]
    pub const fn hi(&self) -> &T {
        &self.hi
    }

    /// Returns `true` iff `lo == hi` (empty interval).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lo == self.hi
    }

    /// Returns `true` iff `lo <= x < hi`.
    #[must_use]
    pub fn contains(&self, x: &T) -> bool {
        &self.lo <= x && x < &self.hi
    }

    /// Returns `true` iff closed interval `[a, b]` shares at least one point with `[lo, hi)`.
    #[must_use]
    pub fn overlaps_closed(&self, closed: &Interval<T>) -> bool {
        !self.is_empty() && closed.lo < self.hi && closed.hi >= self.lo
    }

    /// Returns `true` iff two half-open intervals share at least one point.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        !self.is_empty() && !other.is_empty() && self.lo < other.hi && other.lo < self.hi
    }
}

// ============================================================================
// CivilDate & CivilTime (Proleptic Gregorian, no zone, no chrono)
// ============================================================================

/// ISO 8601 day of week (`1 = Monday` .. `7 = Sunday`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u8)]
pub enum Weekday {
    Monday = 1,
    Tuesday = 2,
    Wednesday = 3,
    Thursday = 4,
    Friday = 5,
    Saturday = 6,
    Sunday = 7,
}

impl Weekday {
    /// ISO 8601 weekday number (`1 = Monday` .. `7 = Sunday`).
    #[must_use]
    pub const fn iso_number(self) -> u8 {
        self as u8
    }

    /// POSIX weekday number (`0 = Sunday`, `1 = Monday` .. `6 = Saturday`).
    #[must_use]
    pub const fn posix_number(self) -> u8 {
        match self {
            Self::Sunday => 0,
            Self::Monday => 1,
            Self::Tuesday => 2,
            Self::Wednesday => 3,
            Self::Thursday => 4,
            Self::Friday => 5,
            Self::Saturday => 6,
        }
    }

    /// Returns `true` for Saturday or Sunday.
    #[must_use]
    pub const fn is_weekend(self) -> bool {
        matches!(self, Self::Saturday | Self::Sunday)
    }

    fn from_iso_number(n: u8) -> Option<Self> {
        match n {
            1 => Some(Self::Monday),
            2 => Some(Self::Tuesday),
            3 => Some(Self::Wednesday),
            4 => Some(Self::Thursday),
            5 => Some(Self::Friday),
            6 => Some(Self::Saturday),
            7 => Some(Self::Sunday),
            _ => None,
        }
    }
}

/// Proleptic Gregorian civil calendar date with no time zone (plan §8.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CivilDate {
    y: i16,
    m: u8,
    d: u8,
}

impl CivilDate {
    /// Returns `true` iff `y` is a proleptic Gregorian leap year.
    #[must_use]
    pub const fn is_leap_year(y: i16) -> bool {
        let ay = (y as i32).unsigned_abs();
        (ay.is_multiple_of(4) && !ay.is_multiple_of(100)) || ay.is_multiple_of(400)
    }

    /// Number of calendar days in `(y, m)` (`None` if `m` is outside `1..=12`).
    #[must_use]
    pub const fn days_in_month(y: i16, m: u8) -> Option<u8> {
        match m {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
            4 | 6 | 9 | 11 => Some(30),
            2 => Some(if Self::is_leap_year(y) { 29 } else { 28 }),
            _ => None,
        }
    }

    /// Number of calendar days in proleptic Gregorian year `y` (`365` or `366`).
    #[must_use]
    pub const fn days_in_year(y: i16) -> u16 {
        if Self::is_leap_year(y) { 366 } else { 365 }
    }

    /// Validate and construct a proleptic Gregorian `CivilDate`; refuses `109` if invalid.
    pub fn new(y: i16, m: u8, d: u8) -> Result<Self, TimeRefusal> {
        let Some(max_d) = Self::days_in_month(y, m) else {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: format!("{y:04}-{m:02}-{d:02}"),
                kind: CalendarMismatchKind::InvalidDate,
                detail: format!("month {m} outside 1..=12"),
            });
        };
        if !(1..=max_d).contains(&d) {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: format!("{y:04}-{m:02}-{d:02}"),
                kind: CalendarMismatchKind::InvalidDate,
                detail: format!("day {d} outside 1..={max_d} for {y:04}-{m:02}"),
            });
        }
        Ok(Self { y, m, d })
    }

    /// Calendar year (`i16`).
    #[must_use]
    pub const fn year(self) -> i16 {
        self.y
    }

    /// Calendar month (`1..=12`).
    #[must_use]
    pub const fn month(self) -> u8 {
        self.m
    }

    /// Calendar day of month (`1..=31`).
    #[must_use]
    pub const fn day(self) -> u8 {
        self.d
    }

    /// Exact signed days since `1970-01-01` (Howard Hinnant proleptic Gregorian algorithm).
    #[must_use]
    pub const fn to_unix_days(self) -> i64 {
        let mut y = self.y as i64;
        let m = self.m as i64;
        let d = self.d as i64;
        if m <= 2 {
            y -= 1;
        }
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let mp = if m > 2 { m - 3 } else { m + 9 };
        let doy = (153 * mp + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Convert signed Unix days since `1970-01-01` back into a proleptic Gregorian `CivilDate`.
    pub fn from_unix_days(unix_days: i64) -> Result<Self, TimeRefusal> {
        let z = unix_days
            .checked_add(719_468)
            .ok_or_else(|| overflow_err("CivilDate::from_unix_days"))?;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y_base = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y_base + 1 } else { y_base };

        let y_i16 =
            i16::try_from(y).map_err(|_| overflow_err("CivilDate year out of i16 range"))?;
        let m_u8 = u8::try_from(m).map_err(|_| overflow_err("CivilDate month"))?;
        let d_u8 = u8::try_from(d).map_err(|_| overflow_err("CivilDate day"))?;
        Self::new(y_i16, m_u8, d_u8)
    }

    /// Day of week (`Monday = 1 ..= Sunday = 7`).
    #[must_use]
    pub fn weekday(self) -> Weekday {
        let iso = (self.to_unix_days() + 3).rem_euclid(7) + 1;
        let iso_u8 = u8::try_from(iso).unwrap_or(1);
        Weekday::from_iso_number(iso_u8).unwrap_or(Weekday::Monday)
    }

    /// 1-based ordinal day of year (`1..=366`).
    #[must_use]
    pub fn day_of_year(self) -> u16 {
        let jan1 = Self {
            y: self.y,
            m: 1,
            d: 1,
        };
        let delta = self.to_unix_days() - jan1.to_unix_days() + 1;
        u16::try_from(delta).unwrap_or(1)
    }

    /// Last calendar day of `self`'s month.
    #[must_use]
    pub fn month_end(self) -> Self {
        let last = Self::days_in_month(self.y, self.m).unwrap_or(28);
        Self {
            y: self.y,
            m: self.m,
            d: last,
        }
    }

    /// Last calendar day of `self`'s year (`YYYY-12-31`).
    #[must_use]
    pub const fn year_end(self) -> Self {
        Self {
            y: self.y,
            m: 12,
            d: 31,
        }
    }

    /// Checked addition of signed calendar days.
    pub fn checked_add_days(self, delta_days: i64) -> Result<Self, TimeRefusal> {
        let next = self
            .to_unix_days()
            .checked_add(delta_days)
            .ok_or_else(|| overflow_err("CivilDate::checked_add_days"))?;
        Self::from_unix_days(next)
    }

    /// Exact signed day difference `self - other`.
    #[must_use]
    pub const fn days_since(self, other: Self) -> i64 {
        self.to_unix_days() - other.to_unix_days()
    }
}

impl fmt::Display for CivilDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }
}

/// Wall-clock time of day (`00:00:00..=23:59:59`, no zone; plan §8.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct CivilTime {
    h: u8,
    min: u8,
    s: u8,
}

impl CivilTime {
    /// Midnight `00:00:00`.
    pub const MIDNIGHT: Self = Self { h: 0, min: 0, s: 0 };
    /// End of civil day `23:59:59`.
    pub const END_OF_DAY: Self = Self {
        h: 23,
        min: 59,
        s: 59,
    };

    /// Validate and construct a `CivilTime`; refuses `109` if out of `00:00:00..=23:59:59`.
    pub fn new(h: u8, min: u8, s: u8) -> Result<Self, TimeRefusal> {
        if h > 23 || min > 59 || s > 59 {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: format!("{h:02}:{min:02}:{s:02}"),
                kind: CalendarMismatchKind::InvalidTime,
                detail: format!("time {h:02}:{min:02}:{s:02} outside 00:00:00..=23:59:59"),
            });
        }
        Ok(Self { h, min, s })
    }

    /// Construct from exact seconds since midnight (`0..86_400`).
    pub fn from_seconds_since_midnight(secs: i64) -> Result<Self, TimeRefusal> {
        if !(0..SECS_PER_DAY).contains(&secs) {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: format!("{secs}s"),
                kind: CalendarMismatchKind::InvalidTime,
                detail: format!("seconds since midnight {secs} outside 0..86400"),
            });
        }
        let h = u8::try_from(secs / 3600).map_err(|_| overflow_err("CivilTime hour"))?;
        let min = u8::try_from((secs % 3600) / 60).map_err(|_| overflow_err("CivilTime min"))?;
        let s = u8::try_from(secs % 60).map_err(|_| overflow_err("CivilTime sec"))?;
        Ok(Self { h, min, s })
    }

    /// Hour (`0..=23`).
    #[must_use]
    pub const fn hour(self) -> u8 {
        self.h
    }

    /// Minute (`0..=59`).
    #[must_use]
    pub const fn minute(self) -> u8 {
        self.min
    }

    /// Second (`0..=59`).
    #[must_use]
    pub const fn second(self) -> u8 {
        self.s
    }

    /// Whole seconds since local midnight (`0..=86_399`).
    #[must_use]
    pub const fn seconds_since_midnight(self) -> i64 {
        (self.h as i64) * 3600 + (self.min as i64) * 60 + (self.s as i64)
    }
}

impl fmt::Display for CivilTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.h, self.min, self.s)
    }
}

// ============================================================================
// Pinned IANA Time Zone Database (`FD-TZDATA-00`, zero OS timezone lookup)
// ============================================================================

/// Signed UTC offset in seconds (e.g., `-21_600` for CST `UTC-6`, `-18_000` for CDT `UTC-5`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct UtcOffset {
    seconds: i32,
}

impl UtcOffset {
    /// UTC (`+00:00`).
    pub const UTC: Self = Self { seconds: 0 };

    /// Validate and construct a UTC offset (`-18h..=+18h`).
    pub fn from_seconds(seconds: i32) -> Result<Self, TimeRefusal> {
        if !(-64_800..=64_800).contains(&seconds) {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: format!("{seconds}s"),
                kind: CalendarMismatchKind::InvalidOffsetForLocalTime,
                detail: format!("UTC offset {seconds}s outside [-64800, +64800]"),
            });
        }
        Ok(Self { seconds })
    }

    /// Construct from signed hours and minutes (e.g. `-6, 0` or `-3, -30`).
    pub fn from_hours_minutes(hours: i32, minutes: i32) -> Result<Self, TimeRefusal> {
        let secs = hours
            .checked_mul(3600)
            .and_then(|h| minutes.checked_mul(60).and_then(|m| h.checked_add(m)))
            .ok_or_else(|| overflow_err("UtcOffset::from_hours_minutes"))?;
        Self::from_seconds(secs)
    }

    /// Offset in signed seconds east of UTC.
    #[must_use]
    pub const fn as_seconds(self) -> i32 {
        self.seconds
    }
}

impl fmt::Display for UtcOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.seconds < 0 { '-' } else { '+' };
        let abs = self.seconds.unsigned_abs();
        let h = abs / 3600;
        let m = (abs % 3600) / 60;
        let s = abs % 60;
        if s == 0 {
            write!(f, "{sign}{h:02}:{m:02}")
        } else {
            write!(f, "{sign}{h:02}:{m:02}:{s:02}")
        }
    }
}

/// Validated reference to an IANA zone present in pinned `FD-TZDATA-00`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ZoneRef(String);

impl ZoneRef {
    /// Validate and construct a `ZoneRef` against the pinned `FD-TZDATA-00` database.
    ///
    /// Refuses `109 CalendarMismatch(UnknownZone)` if the zone is absent. Never queries the OS.
    pub fn new(iana_id: &str) -> Result<Self, TimeRefusal> {
        let trimmed = iana_id.trim();
        let db = tz_database()?;
        if !db.zones.contains_key(trimmed) {
            return Err(TimeRefusal::CalendarMismatch {
                zone: trimmed.to_string(),
                local_stamp: String::new(),
                kind: CalendarMismatchKind::UnknownZone,
                detail: format!("zone '{trimmed}' is not pinned in FD-TZDATA-00"),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Convenience constructor for `UTC`.
    #[must_use]
    pub fn utc() -> Self {
        Self("UTC".to_string())
    }

    /// Canonical IANA zone identifier string (e.g., `"America/Chicago"`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Resolve the active `(UtcOffset, is_dst, abbreviation)` at exact UTC instant `instant`.
    pub fn offset_at(
        &self,
        instant: DcInstant,
    ) -> Result<(UtcOffset, bool, &'static str), TimeRefusal> {
        let db = tz_database()?;
        let zone = db
            .zones
            .get(&self.0)
            .ok_or_else(|| TimeRefusal::CalendarMismatch {
                zone: self.0.clone(),
                local_stamp: instant.to_string(),
                kind: CalendarMismatchKind::UnknownZone,
                detail: format!("zone '{}' missing from FD-TZDATA-00", self.0),
            })?;
        let (utc_sec, _) = instant.to_secs_and_subsec_micros();
        let state = zone.state_at_utc(utc_sec)?;
        Ok((
            UtcOffset {
                seconds: state.offset_sec,
            },
            state.is_dst,
            state.abbr,
        ))
    }
}

impl fmt::Display for ZoneRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug)]
struct TzState {
    offset_sec: i32,
    is_dst: bool,
    abbr: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct TzTransition {
    at_utc_sec: i64,
    state: TzState,
}

#[derive(Clone, Copy, Debug)]
struct PosixMonthRule {
    month: u8,
    week: u8,
    posix_dow: u8,
    time_sec: i64,
}

#[derive(Clone, Debug)]
struct PosixDstSpec {
    has_dst: bool,
    std_state: TzState,
    dst_state: TzState,
    start: Option<PosixMonthRule>,
    end: Option<PosixMonthRule>,
}

#[derive(Clone, Debug)]
struct TzZoneData {
    initial: TzState,
    transitions: Vec<TzTransition>,
    posix: PosixDstSpec,
}

struct TzDatabase {
    iana_version: String,
    zones: BTreeMap<String, TzZoneData>,
}

fn tz_database() -> Result<&'static TzDatabase, TimeRefusal> {
    static DB: OnceLock<Result<TzDatabase, TimeRefusal>> = OnceLock::new();
    match DB.get_or_init(load_pinned_tzdata) {
        Ok(db) => Ok(db),
        Err(e) => Err(e.clone()),
    }
}

fn intern_abbr(abbr: &str) -> &'static str {
    match abbr {
        "UTC" => "UTC",
        "EST" => "EST",
        "EDT" => "EDT",
        "CST" => "CST",
        "CDT" => "CDT",
        "MST" => "MST",
        "MDT" => "MDT",
        "PST" => "PST",
        "PDT" => "PDT",
        "AKST" => "AKST",
        "AKDT" => "AKDT",
        "HST" => "HST",
        "HDT" => "HDT",
        "AST" => "AST",
        "ADT" => "ADT",
        "NST" => "NST",
        "NDT" => "NDT",
        "EWT" => "EWT",
        "EPT" => "EPT",
        "CWT" => "CWT",
        "CPT" => "CPT",
        "MWT" => "MWT",
        "MPT" => "MPT",
        "PWT" => "PWT",
        "PPT" => "PPT",
        "YST" => "YST",
        "YDT" => "YDT",
        "YWT" => "YWT",
        "YPT" => "YPT",
        "AHST" => "AHST",
        "AHDT" => "AHDT",
        "AWT" => "AWT",
        "APT" => "APT",
        "NWT" => "NWT",
        "NPT" => "NPT",
        "NDDT" => "NDDT",
        "LMT" => "LMT",
        "CAT" => "CAT",
        "CAWT" => "CAWT",
        "CAPT" => "CAPT",
        "HWT" => "HWT",
        "HPT" => "HPT",
        _ => "LOCAL",
    }
}

fn parse_posix_month_rule(spec: &str) -> Option<PosixMonthRule> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    let body = trimmed.strip_prefix('M')?;
    let (date_part, time_part) = match body.split_once('/') {
        Some((d, t)) => (d, Some(t)),
        None => (body, None),
    };
    let mut parts = date_part.split('.');
    let month: u8 = parts.next()?.parse().ok()?;
    let week: u8 = parts.next()?.parse().ok()?;
    let posix_dow: u8 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let time_sec = match time_part {
        None => 2 * 3600,
        Some(t) => {
            let mut tp = t.split(':');
            let h: i64 = tp.next()?.parse().ok()?;
            let m: i64 = tp.next().map_or(Ok(0), str::parse).ok()?;
            let s: i64 = tp.next().map_or(Ok(0), str::parse).ok()?;
            h * 3600 + m * 60 + s
        }
    };
    Some(PosixMonthRule {
        month,
        week,
        posix_dow,
        time_sec,
    })
}

fn eval_posix_month_rule_day(year: i16, rule: PosixMonthRule) -> Result<CivilDate, TimeRefusal> {
    let first = CivilDate::new(year, rule.month, 1)?;
    let first_posix = first.weekday().posix_number();
    let delta_to_first = (7 + rule.posix_dow - first_posix) % 7;
    let first_occ_day = 1 + delta_to_first;
    let dim = CivilDate::days_in_month(year, rule.month).unwrap_or(28);
    let day = if rule.week >= 5 {
        let mut d = first_occ_day;
        while d + 7 <= dim {
            d += 7;
        }
        d
    } else {
        first_occ_day + (rule.week.saturating_sub(1)) * 7
    };
    CivilDate::new(year, rule.month, day)
}

fn tzdata_corrupt(detail: impl Into<String>) -> TimeRefusal {
    TimeRefusal::CalendarMismatch {
        zone: "FD-TZDATA-00".to_string(),
        local_stamp: "data/time/tzdata_us_ca.toml".to_string(),
        kind: CalendarMismatchKind::UnknownZone,
        detail: detail.into(),
    }
}

fn load_pinned_tzdata() -> Result<TzDatabase, TimeRefusal> {
    let doc = parse_toml(PINNED_TZDATA_TOML)
        .map_err(|e| tzdata_corrupt(format!("failed to parse pinned FD-TZDATA-00: {e}")))?;
    let iana_version = doc
        .get_path(&["meta", "iana_version"])
        .and_then(TomlValue::as_str)
        .unwrap_or("unknown")
        .to_string();

    let mut zones = BTreeMap::new();
    let zone_rows = doc
        .get("zone")
        .and_then(TomlValue::as_array)
        .ok_or_else(|| tzdata_corrupt("pinned FD-TZDATA-00 missing [[zone]] array"))?;

    for row in zone_rows {
        let id = row
            .get("id")
            .and_then(TomlValue::as_str)
            .ok_or_else(|| tzdata_corrupt("zone missing id"))?
            .to_string();
        let initial_offset_sec = row
            .get("initial_offset_sec")
            .and_then(TomlValue::as_i128)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' invalid initial_offset_sec")))?;
        let initial_is_dst = row
            .get("initial_is_dst")
            .and_then(TomlValue::as_bool)
            .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' missing initial_is_dst")))?;
        let initial_abbr = intern_abbr(
            row.get("initial_abbr")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' missing initial_abbr")))?,
        );
        let posix_has_dst = row
            .get("posix_has_dst")
            .and_then(TomlValue::as_bool)
            .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' missing posix_has_dst")))?;
        let posix_std_offset_sec = row
            .get("posix_std_offset_sec")
            .and_then(TomlValue::as_i128)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' invalid posix_std_offset_sec")))?;
        let posix_std_abbr = intern_abbr(
            row.get("posix_std_abbr")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' missing posix_std_abbr")))?,
        );
        let posix_dst_offset_sec = row
            .get("posix_dst_offset_sec")
            .and_then(TomlValue::as_i128)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' invalid posix_dst_offset_sec")))?;
        let posix_dst_abbr = intern_abbr(
            row.get("posix_dst_abbr")
                .and_then(TomlValue::as_str)
                .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' missing posix_dst_abbr")))?,
        );
        let start_rule = row
            .get("posix_start_rule")
            .and_then(TomlValue::as_str)
            .and_then(parse_posix_month_rule);
        let end_rule = row
            .get("posix_end_rule")
            .and_then(TomlValue::as_str)
            .and_then(parse_posix_month_rule);

        let mut transitions = Vec::new();
        if let Some(arr) = row.get("transitions").and_then(TomlValue::as_array) {
            transitions.reserve(arr.len());
            for item in arr {
                let s = item
                    .as_str()
                    .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' non-string transition")))?;
                let mut parts = s.split(':');
                let at_utc_sec: i64 =
                    parts.next().and_then(|p| p.parse().ok()).ok_or_else(|| {
                        tzdata_corrupt(format!("zone '{id}' bad transition utc '{s}'"))
                    })?;
                let offset_sec: i32 =
                    parts.next().and_then(|p| p.parse().ok()).ok_or_else(|| {
                        tzdata_corrupt(format!("zone '{id}' bad transition off '{s}'"))
                    })?;
                let is_dst = parts
                    .next()
                    .ok_or_else(|| tzdata_corrupt(format!("zone '{id}' missing dst flag '{s}'")))?
                    == "1";
                let abbr =
                    intern_abbr(parts.next().ok_or_else(|| {
                        tzdata_corrupt(format!("zone '{id}' missing abbr '{s}'"))
                    })?);
                transitions.push(TzTransition {
                    at_utc_sec,
                    state: TzState {
                        offset_sec,
                        is_dst,
                        abbr,
                    },
                });
            }
        }

        zones.insert(
            id,
            TzZoneData {
                initial: TzState {
                    offset_sec: initial_offset_sec,
                    is_dst: initial_is_dst,
                    abbr: initial_abbr,
                },
                transitions,
                posix: PosixDstSpec {
                    has_dst: posix_has_dst,
                    std_state: TzState {
                        offset_sec: posix_std_offset_sec,
                        is_dst: false,
                        abbr: posix_std_abbr,
                    },
                    dst_state: TzState {
                        offset_sec: posix_dst_offset_sec,
                        is_dst: true,
                        abbr: posix_dst_abbr,
                    },
                    start: start_rule,
                    end: end_rule,
                },
            },
        );
    }

    Ok(TzDatabase {
        iana_version,
        zones,
    })
}

impl TzZoneData {
    fn posix_year_transitions(
        &self,
        year: i16,
    ) -> Result<Option<(TzTransition, TzTransition)>, TimeRefusal> {
        if !self.posix.has_dst {
            return Ok(None);
        }
        let (Some(start_rule), Some(end_rule)) = (self.posix.start, self.posix.end) else {
            return Ok(None);
        };
        let start_date = eval_posix_month_rule_day(year, start_rule)?;
        let start_utc = start_date
            .to_unix_days()
            .checked_mul(SECS_PER_DAY)
            .and_then(|d| d.checked_add(start_rule.time_sec))
            .and_then(|s| s.checked_sub(i64::from(self.posix.std_state.offset_sec)))
            .ok_or_else(|| overflow_err("posix spring transition"))?;

        let end_date = eval_posix_month_rule_day(year, end_rule)?;
        let end_utc = end_date
            .to_unix_days()
            .checked_mul(SECS_PER_DAY)
            .and_then(|d| d.checked_add(end_rule.time_sec))
            .and_then(|s| s.checked_sub(i64::from(self.posix.dst_state.offset_sec)))
            .ok_or_else(|| overflow_err("posix fall transition"))?;

        Ok(Some((
            TzTransition {
                at_utc_sec: start_utc,
                state: self.posix.dst_state,
            },
            TzTransition {
                at_utc_sec: end_utc,
                state: self.posix.std_state,
            },
        )))
    }

    fn state_at_utc(&self, utc_sec: i64) -> Result<TzState, TimeRefusal> {
        if let Some(last) = self.transitions.last() {
            if utc_sec < last.at_utc_sec || !self.posix.has_dst {
                let idx = self
                    .transitions
                    .partition_point(|tr| tr.at_utc_sec <= utc_sec);
                return Ok(if idx == 0 {
                    self.initial
                } else {
                    self.transitions[idx - 1].state
                });
            }
        } else if !self.posix.has_dst {
            return Ok(self.posix.std_state);
        }

        // Post-table POSIX evaluation (years after last explicit transition).
        let approx_days = utc_sec.div_euclid(SECS_PER_DAY);
        let approx_year = CivilDate::from_unix_days(approx_days)?.year();
        let mut pts: Vec<TzTransition> = Vec::with_capacity(6);
        for dy in -1_i16..=1_i16 {
            if let Some(y) = approx_year.checked_add(dy)
                && let Some((tr_a, tr_b)) = self.posix_year_transitions(y)?
            {
                pts.push(tr_a);
                pts.push(tr_b);
            }
        }
        pts.sort_by_key(|tr| tr.at_utc_sec);
        let idx = pts.partition_point(|tr| tr.at_utc_sec <= utc_sec);
        if idx == 0 {
            Ok(self.posix.std_state)
        } else {
            Ok(pts[idx - 1].state)
        }
    }

    fn transitions_near_utc(
        &self,
        lo_utc: i64,
        hi_utc: i64,
    ) -> Result<Vec<(i64, TzState, TzState)>, TimeRefusal> {
        let mut out = Vec::new();
        let start_idx = self
            .transitions
            .partition_point(|tr| tr.at_utc_sec < lo_utc);
        for (offset, tr) in self.transitions[start_idx..].iter().enumerate() {
            if tr.at_utc_sec > hi_utc {
                break;
            }
            let idx = start_idx + offset;
            let before = if idx == 0 {
                self.initial
            } else {
                self.transitions[idx - 1].state
            };
            out.push((tr.at_utc_sec, before, tr.state));
        }

        let last_explicit = self.transitions.last().map_or(i64::MIN, |tr| tr.at_utc_sec);
        if self.posix.has_dst && hi_utc >= last_explicit {
            let approx_year = CivilDate::from_unix_days(lo_utc.div_euclid(SECS_PER_DAY))?.year();
            for dy in -1_i16..=2_i16 {
                if let Some(y) = approx_year.checked_add(dy)
                    && let Some((spring, fall)) = self.posix_year_transitions(y)?
                {
                    if spring.at_utc_sec > last_explicit
                        && (lo_utc..=hi_utc).contains(&spring.at_utc_sec)
                    {
                        out.push((spring.at_utc_sec, self.posix.std_state, spring.state));
                    }
                    if fall.at_utc_sec > last_explicit
                        && (lo_utc..=hi_utc).contains(&fall.at_utc_sec)
                    {
                        out.push((fall.at_utc_sec, self.posix.dst_state, fall.state));
                    }
                }
            }
        }
        out.sort_by_key(|(utc, _, _)| *utc);
        Ok(out)
    }
}

// ============================================================================
// CivilDateTime & Strict Local Time Resolution (refuses 109 on gap or fold)
// ============================================================================

/// Outcome of resolving a local wall-clock [`CivilDateTime`] in a pinned IANA zone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LocalResolution {
    /// Local wall-clock time maps uniquely to one UTC instant and offset.
    Unique {
        instant: DcInstant,
        offset: UtcOffset,
    },
    /// Local wall-clock time occurs twice during a fall-back DST fold.
    AmbiguousFold {
        earlier: (DcInstant, UtcOffset),
        later: (DcInstant, UtcOffset),
    },
    /// Local wall-clock time never existed during a spring-forward DST gap.
    NonexistentGap {
        transition: DcInstant,
        before_offset: UtcOffset,
        after_offset: UtcOffset,
    },
}

/// Zoned civil date and wall-clock time (plan §8.5).
///
/// Resolving a nonexistent (spring-gap) or ambiguous (fall-fold without offset)
/// stamp via [`CivilDateTime::to_instant`] refuses `FDCARE-REF-109` (`CalendarMismatch`,
/// exit `3`) and NEVER silently normalizes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CivilDateTime {
    date: CivilDate,
    time: CivilTime,
    zone: ZoneRef,
}

impl CivilDateTime {
    /// Construct a `CivilDateTime` from validated components.
    #[must_use]
    pub fn new(date: CivilDate, time: CivilTime, zone: ZoneRef) -> Self {
        Self { date, time, zone }
    }

    /// Calendar date component.
    #[must_use]
    pub const fn date(&self) -> CivilDate {
        self.date
    }

    /// Wall-clock time component.
    #[must_use]
    pub const fn time(&self) -> CivilTime {
        self.time
    }

    /// Pinned IANA zone component.
    #[must_use]
    pub fn zone(&self) -> &ZoneRef {
        &self.zone
    }

    /// Convert an exact UTC [`DcInstant`] into its local [`CivilDateTime`] and active [`UtcOffset`]
    /// (discarding sub-second microseconds; call [`DcInstant::to_secs_and_subsec_micros`] if needed).
    pub fn from_instant(
        instant: DcInstant,
        zone: ZoneRef,
    ) -> Result<(Self, UtcOffset), TimeRefusal> {
        let (offset, _, _) = zone.offset_at(instant)?;
        let (utc_sec, _) = instant.to_secs_and_subsec_micros();
        let local_sec = utc_sec
            .checked_add(i64::from(offset.as_seconds()))
            .ok_or_else(|| overflow_err("CivilDateTime::from_instant"))?;
        let local_days = local_sec.div_euclid(SECS_PER_DAY);
        let tod_sec = local_sec.rem_euclid(SECS_PER_DAY);
        let date = CivilDate::from_unix_days(local_days)?;
        let time = CivilTime::from_seconds_since_midnight(tod_sec)?;
        Ok((Self { date, time, zone }, offset))
    }

    /// Inspect full DST resolution (`Unique`, `AmbiguousFold`, or `NonexistentGap`) using
    /// pinned `FD-TZDATA-00` transitions.
    pub fn resolve(&self) -> Result<LocalResolution, TimeRefusal> {
        let db = tz_database()?;
        let tz = db
            .zones
            .get(self.zone.as_str())
            .ok_or_else(|| TimeRefusal::CalendarMismatch {
                zone: self.zone.as_str().to_string(),
                local_stamp: self.to_string(),
                kind: CalendarMismatchKind::UnknownZone,
                detail: format!("zone '{}' missing from FD-TZDATA-00", self.zone),
            })?;

        let local_naive_sec = self
            .date
            .to_unix_days()
            .checked_mul(SECS_PER_DAY)
            .and_then(|d| d.checked_add(self.time.seconds_since_midnight()))
            .ok_or_else(|| overflow_err("CivilDateTime::resolve"))?;

        let lo_utc = local_naive_sec.saturating_sub(SECS_PER_DAY);
        let hi_utc = local_naive_sec.saturating_add(SECS_PER_DAY);

        let mut candidate_offsets: BTreeSet<i32> = BTreeSet::new();
        candidate_offsets.insert(tz.state_at_utc(lo_utc)?.offset_sec);
        candidate_offsets.insert(tz.state_at_utc(hi_utc)?.offset_sec);
        let near = tz.transitions_near_utc(lo_utc, hi_utc)?;
        for &(_, before, after) in &near {
            candidate_offsets.insert(before.offset_sec);
            candidate_offsets.insert(after.offset_sec);
        }

        let mut matches: Vec<(i64, i32)> = Vec::new();
        for off in candidate_offsets {
            let cand_utc = local_naive_sec
                .checked_sub(i64::from(off))
                .ok_or_else(|| overflow_err("CivilDateTime::resolve candidate"))?;
            if tz.state_at_utc(cand_utc)?.offset_sec == off {
                matches.push((cand_utc, off));
            }
        }
        matches.sort_by_key(|(utc, _)| *utc);
        matches.dedup();

        match matches.as_slice() {
            [(utc, off)] => Ok(LocalResolution::Unique {
                instant: DcInstant::from_secs(*utc)?,
                offset: UtcOffset { seconds: *off },
            }),
            [(u0, o0), (u1, o1), ..] => Ok(LocalResolution::AmbiguousFold {
                earlier: (DcInstant::from_secs(*u0)?, UtcOffset { seconds: *o0 }),
                later: (DcInstant::from_secs(*u1)?, UtcOffset { seconds: *o1 }),
            }),
            [] => {
                // Find the exact forward transition whose gap contains `local_naive_sec`.
                for &(tr_utc, before, after) in &near {
                    let local_before = tr_utc + i64::from(before.offset_sec);
                    let local_after = tr_utc + i64::from(after.offset_sec);
                    if local_before <= local_naive_sec && local_naive_sec < local_after {
                        return Ok(LocalResolution::NonexistentGap {
                            transition: DcInstant::from_secs(tr_utc)?,
                            before_offset: UtcOffset {
                                seconds: before.offset_sec,
                            },
                            after_offset: UtcOffset {
                                seconds: after.offset_sec,
                            },
                        });
                    }
                }
                let fallback_before = tz.state_at_utc(lo_utc)?;
                let fallback_after = tz.state_at_utc(hi_utc)?;
                Ok(LocalResolution::NonexistentGap {
                    transition: DcInstant::from_secs(
                        local_naive_sec - i64::from(fallback_before.offset_sec),
                    )?,
                    before_offset: UtcOffset {
                        seconds: fallback_before.offset_sec,
                    },
                    after_offset: UtcOffset {
                        seconds: fallback_after.offset_sec,
                    },
                })
            }
        }
    }

    /// Resolve a bare local stamp into a unique [`DcInstant`].
    ///
    /// Refuses `FDCARE-REF-109` (`CalendarMismatch`, exit `3`) on any nonexistent spring-gap
    /// stamp (e.g., `2027-03-14 02:30 America/Chicago`) or ambiguous fall-fold stamp without
    /// an explicit offset (e.g., `2027-11-07 01:30 America/Chicago`). Never normalizes.
    pub fn to_instant(&self) -> Result<DcInstant, TimeRefusal> {
        match self.resolve()? {
            LocalResolution::Unique { instant, .. } => Ok(instant),
            LocalResolution::NonexistentGap {
                before_offset,
                after_offset,
                ..
            } => Err(TimeRefusal::CalendarMismatch {
                zone: self.zone.as_str().to_string(),
                local_stamp: self.to_string(),
                kind: CalendarMismatchKind::NonexistentGap,
                detail: format!(
                    "local stamp {} does not exist in {} (DST spring gap {} -> {}); never normalized",
                    self, self.zone, before_offset, after_offset
                ),
            }),
            LocalResolution::AmbiguousFold { earlier, later } => {
                Err(TimeRefusal::CalendarMismatch {
                    zone: self.zone.as_str().to_string(),
                    local_stamp: self.to_string(),
                    kind: CalendarMismatchKind::AmbiguousFoldWithoutOffset,
                    detail: format!(
                        "local stamp {} is ambiguous in {} without explicit UTC offset (candidates {} and {})",
                        self, self.zone, earlier.1, later.1
                    ),
                })
            }
        }
    }

    /// Resolve a local stamp disambiguated by an explicit [`UtcOffset`].
    ///
    /// Succeeds for a fall-fold local time when `explicit_offset` matches either the earlier
    /// (DST) or later (standard) occurrence; still refuses `109` for a spring gap or wrong offset.
    pub fn to_instant_with_offset(
        &self,
        explicit_offset: UtcOffset,
    ) -> Result<DcInstant, TimeRefusal> {
        match self.resolve()? {
            LocalResolution::Unique { instant, offset } => {
                if offset == explicit_offset {
                    Ok(instant)
                } else {
                    Err(TimeRefusal::CalendarMismatch {
                        zone: self.zone.as_str().to_string(),
                        local_stamp: format!("{self} {explicit_offset}"),
                        kind: CalendarMismatchKind::InvalidOffsetForLocalTime,
                        detail: format!(
                            "explicit offset {explicit_offset} disagrees with zone offset {offset}"
                        ),
                    })
                }
            }
            LocalResolution::AmbiguousFold { earlier, later } => {
                if earlier.1 == explicit_offset {
                    Ok(earlier.0)
                } else if later.1 == explicit_offset {
                    Ok(later.0)
                } else {
                    Err(TimeRefusal::CalendarMismatch {
                        zone: self.zone.as_str().to_string(),
                        local_stamp: format!("{self} {explicit_offset}"),
                        kind: CalendarMismatchKind::InvalidOffsetForLocalTime,
                        detail: format!(
                            "explicit offset {explicit_offset} matches neither fold offset ({}, {})",
                            earlier.1, later.1
                        ),
                    })
                }
            }
            LocalResolution::NonexistentGap {
                before_offset,
                after_offset,
                ..
            } => Err(TimeRefusal::CalendarMismatch {
                zone: self.zone.as_str().to_string(),
                local_stamp: format!("{self} {explicit_offset}"),
                kind: CalendarMismatchKind::NonexistentGap,
                detail: format!(
                    "local stamp {} does not exist in {} (spring gap {} -> {}) even with offset",
                    self, self.zone, before_offset, after_offset
                ),
            }),
        }
    }
}

impl fmt::Display for CivilDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.date, self.time, self.zone)
    }
}

// ============================================================================
// YearFraction (`ADR-TIME-01`: denominator MUST divide L = 138_506_112_000_000_000)
// ============================================================================

/// Registered day-count conventions supported by [`YearFraction`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum DayCountConvention {
    /// US 30/360 (NASD/Bond Basis): denominator `360` (divides `L`).
    Thirty360Us,
    /// Actual/365 Fixed: denominator `365` (divides `L`).
    Act365Fixed,
    /// Actual/366: denominator `366` (divides `L`).
    Act366,
    /// Actual/Actual ISDA: non-leap days / 365 + leap days / 366 (common denominator `133_590`, divides `L`).
    ActActIsda,
}

/// Exact rational year fraction whose denominator MUST divide
/// `L = lcm(360, 365, 366) * 86_400_000_000 = 138_506_112_000_000_000` (`ADR-TIME-01`).
///
/// Any denominator not dividing `L` refuses at construction with `109 CalendarMismatch`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct YearFraction {
    num: i128,
    den: NonZeroU64,
}

const fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

impl YearFraction {
    /// Zero year fraction (`0 / 1`).
    pub const ZERO: Self = Self {
        num: 0,
        den: NonZeroU64::MIN,
    };

    /// Validate that `den` divides `L = YEAR_FRACTION_COMMON_DENOM` and construct a `YearFraction`.
    pub fn new(num: i128, den: NonZeroU64) -> Result<Self, TimeRefusal> {
        if !YEAR_FRACTION_COMMON_DENOM.is_multiple_of(den.get()) {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: format!("{num}/{}", den.get()),
                kind: CalendarMismatchKind::InvalidYearFractionDenominator,
                detail: format!(
                    "YearFraction denominator {} does not divide L = {YEAR_FRACTION_COMMON_DENOM}",
                    den.get()
                ),
            });
        }
        Ok(Self { num, den })
    }

    /// Construct from `(num, den: u64)` refusing `0` or any non-divisor of `L`.
    pub fn from_raw(num: i128, den: u64) -> Result<Self, TimeRefusal> {
        let nz = NonZeroU64::new(den).ok_or_else(|| TimeRefusal::CalendarMismatch {
            zone: "UTC".to_string(),
            local_stamp: format!("{num}/0"),
            kind: CalendarMismatchKind::InvalidYearFractionDenominator,
            detail: "YearFraction denominator cannot be zero".to_string(),
        })?;
        Self::new(num, nz)
    }

    /// Exact numerator.
    #[must_use]
    pub const fn numerator(self) -> i128 {
        self.num
    }

    /// Exact denominator (guaranteed to divide `L`).
    #[must_use]
    pub const fn denominator(self) -> NonZeroU64 {
        self.den
    }

    /// Scale this fraction's numerator to the universal common denominator `L`.
    pub fn to_common_numerator(self) -> Result<i128, TimeRefusal> {
        let factor = i128::from(YEAR_FRACTION_COMMON_DENOM / self.den);
        self.num
            .checked_mul(factor)
            .ok_or_else(|| overflow_err("YearFraction::to_common_numerator"))
    }

    /// Reduce `(num, den)` to lowest terms; the reduced denominator still strictly divides `L`.
    pub fn reduced(self) -> Result<Self, TimeRefusal> {
        if self.num == 0 {
            return Ok(Self::ZERO);
        }
        let g = gcd_u128(self.num.unsigned_abs(), u128::from(self.den.get()));
        let g_i128 = i128::try_from(g).map_err(|_| overflow_err("YearFraction::reduced"))?;
        let g_u64 = u64::try_from(g).map_err(|_| overflow_err("YearFraction::reduced"))?;
        let den = NonZeroU64::new(self.den.get() / g_u64)
            .ok_or_else(|| overflow_err("YearFraction::reduced den"))?;
        Self::new(self.num / g_i128, den)
    }

    fn align_for_binary_op(
        self,
        other: Self,
        site: &'static str,
    ) -> Result<(i128, i128, NonZeroU64), TimeRefusal> {
        let try_pair = |lhs: Self, rhs: Self| -> Option<(i128, i128, NonZeroU64)> {
            let d1 = lhs.den.get();
            let d2 = rhs.den.get();
            let g = gcd_u128(u128::from(d1), u128::from(d2)) as u64;
            let scale_a = d2 / g;
            let scale_b = d1 / g;
            let lcm = (d1 / g).checked_mul(d2).and_then(NonZeroU64::new)?;
            let a = lhs.num.checked_mul(i128::from(scale_a))?;
            let b = rhs.num.checked_mul(i128::from(scale_b))?;
            Some((a, b, lcm))
        };
        if let Some(aligned) = try_pair(self, other) {
            return Ok(aligned);
        }
        let lhs = self.reduced()?;
        let rhs = other.reduced()?;
        try_pair(lhs, rhs).ok_or_else(|| overflow_err(site))
    }

    /// Exact rational addition over the pairwise LCM denominator (strictly dividing `L`);
    /// refuses on `i128` overflow.
    pub fn try_add(self, other: Self) -> Result<Self, TimeRefusal> {
        let (a, b, den) = self.align_for_binary_op(other, "YearFraction::try_add")?;
        let sum = a
            .checked_add(b)
            .ok_or_else(|| overflow_err("YearFraction::try_add"))?;
        Self::new(sum, den)?.reduced()
    }

    /// Exact rational subtraction over the pairwise LCM denominator (strictly dividing `L`);
    /// refuses on `i128` overflow.
    pub fn try_sub(self, other: Self) -> Result<Self, TimeRefusal> {
        let (a, b, den) = self.align_for_binary_op(other, "YearFraction::try_sub")?;
        let diff = a
            .checked_sub(b)
            .ok_or_else(|| overflow_err("YearFraction::try_sub"))?;
        Self::new(diff, den)?.reduced()
    }

    /// Exact rational comparison via Euclidean quotient and `u128` remainder cross-multiplication
    /// (never spuriously overflows `i128` when scaling by `L`).
    pub fn exact_cmp(self, other: Self) -> Result<Ordering, TimeRefusal> {
        let d1 = i128::from(self.den.get());
        let d2 = i128::from(other.den.get());
        let q1 = self.num.div_euclid(d1);
        let q2 = other.num.div_euclid(d2);
        match q1.cmp(&q2) {
            Ordering::Equal => {
                // Both remainders satisfy 0 <= r < d <= L < 2^64, so r * d < 2^128 cannot overflow.
                let r1 = self.num.rem_euclid(d1) as u128;
                let r2 = other.num.rem_euclid(d2) as u128;
                let lhs = r1 * u128::from(other.den.get());
                let rhs = r2 * u128::from(self.den.get());
                Ok(lhs.cmp(&rhs))
            }
            ord => Ok(ord),
        }
    }

    /// Exact rational equality (`180/360 == 1/2`).
    pub fn exact_eq(self, other: Self) -> Result<bool, TimeRefusal> {
        Ok(self.exact_cmp(other)? == Ordering::Equal)
    }

    /// Convert to [`ExactRational`] from `fdcare-core::units` losslessly.
    pub fn to_exact_rational(self) -> Result<ExactRational, TimeRefusal> {
        ExactRational::new(self.num, i128::from(self.den.get())).map_err(|e| {
            TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: format!("{}/{}", self.num, self.den),
                kind: CalendarMismatchKind::ArithmeticOverflow,
                detail: format!("failed converting YearFraction to ExactRational: {e}"),
            }
        })
    }

    /// Compute an exact microsecond-resolution year fraction `delta_us / (year_days * 86_400_000_000)`
    /// for `year_days` in `{360, 365, 366}`.
    pub fn from_micros_over_year(delta_us: i64, year_days: u16) -> Result<Self, TimeRefusal> {
        let den = u64::from(year_days)
            .checked_mul(MICROS_PER_DAY_U64)
            .ok_or_else(|| overflow_err("YearFraction::from_micros_over_year"))?;
        Self::from_raw(i128::from(delta_us), den)
    }

    /// Compute an exact day-count `YearFraction` between `start` and `end` (`end >= start`).
    pub fn from_day_count(
        convention: DayCountConvention,
        start: CivilDate,
        end: CivilDate,
    ) -> Result<Self, TimeRefusal> {
        if end < start {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: format!("{start}..{end}"),
                kind: CalendarMismatchKind::InvalidInterval,
                detail: "YearFraction::from_day_count requires end >= start".to_string(),
            });
        }
        match convention {
            DayCountConvention::Thirty360Us => {
                let d1 = if start.day() == 31 { 30 } else { start.day() };
                let d2 = if end.day() == 31 && d1 >= 30 {
                    30
                } else {
                    end.day()
                };
                let days = 360_i128 * (i128::from(end.year()) - i128::from(start.year()))
                    + 30_i128 * (i128::from(end.month()) - i128::from(start.month()))
                    + (i128::from(d2) - i128::from(d1));
                Self::from_raw(days, 360)
            }
            DayCountConvention::Act365Fixed => {
                Self::from_raw(i128::from(end.days_since(start)), 365)
            }
            DayCountConvention::Act366 => Self::from_raw(i128::from(end.days_since(start)), 366),
            DayCountConvention::ActActIsda => {
                if start == end {
                    return Ok(Self::ZERO);
                }
                let mut non_leap_days: i128 = 0;
                let mut leap_days: i128 = 0;
                let mut cur_year = start.year();
                while cur_year <= end.year() {
                    let seg_start = if cur_year == start.year() {
                        start
                    } else {
                        CivilDate::new(cur_year, 1, 1)?
                    };
                    let seg_end = if cur_year == end.year() {
                        end
                    } else {
                        let next_y = cur_year
                            .checked_add(1)
                            .ok_or_else(|| overflow_err("ActActIsda year"))?;
                        CivilDate::new(next_y, 1, 1)?
                    };
                    let span = i128::from(seg_end.days_since(seg_start));
                    if CivilDate::is_leap_year(cur_year) {
                        leap_days += span;
                    } else {
                        non_leap_days += span;
                    }
                    if cur_year == end.year() {
                        break;
                    }
                    cur_year = cur_year
                        .checked_add(1)
                        .ok_or_else(|| overflow_err("ActActIsda year"))?;
                }
                // non_leap_days / 365 + leap_days / 366 = (366 * non_leap + 365 * leap) / 133_590
                let num = non_leap_days
                    .checked_mul(366)
                    .and_then(|a| leap_days.checked_mul(365).and_then(|b| a.checked_add(b)))
                    .ok_or_else(|| overflow_err("ActActIsda numerator"))?;
                Self::from_raw(num, 365 * 366)?.reduced()
            }
        }
    }
}

impl fmt::Display for YearFraction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den.get())
    }
}

// ============================================================================
// Quad-Temporal Stamps, Anchor Ordering, and Query Modes (`INV-TIME-1`, `INV-TIME-2`)
// ============================================================================

/// Ledger position of a recorded fact (`(cell_id, seq)` + time evidence; plan §8.5, §12.4).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct RecordRef {
    pub cell_id: String,
    pub seq: u64,
    pub recorded_at: DcInstant,
    pub anchor_ref: Option<AnchorRef>,
}

impl RecordRef {
    /// Validate and construct a `RecordRef` (non-empty `cell_id`, no ASCII control bytes).
    pub fn new(
        cell_id: &str,
        seq: u64,
        recorded_at: DcInstant,
        anchor_ref: Option<AnchorRef>,
    ) -> Result<Self, TimeRefusal> {
        let trimmed = cell_id.trim();
        if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F) {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: format!("cell={cell_id},seq={seq}"),
                kind: CalendarMismatchKind::InvalidRecordOrAnchor,
                detail: "RecordRef cell_id must be non-empty printable UTF-8".to_string(),
            });
        }
        Ok(Self {
            cell_id: trimmed.to_string(),
            seq,
            recorded_at,
            anchor_ref,
        })
    }
}

/// Dependency-closed ledger anchor cut mapping each cell to its high-water sequence number
/// alongside its canonical `FMT-ANCHOR-1` [`AnchorRef`] (`INV-TIME-1`, `INV-TIME-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AnchorCut {
    high_water_marks: BTreeMap<String, u64>,
    anchor_ref: AnchorRef,
}

impl AnchorCut {
    /// Build an `AnchorCut` from canonical [`AnchorEntry`] rows (refusing duplicate cells).
    pub fn from_entries(entries: &[AnchorEntry]) -> Result<Self, TimeRefusal> {
        let mut high_water_marks = BTreeMap::new();
        for entry in entries {
            if high_water_marks
                .insert(entry.cell_id.clone(), entry.seq)
                .is_some()
            {
                return Err(TimeRefusal::CalendarMismatch {
                    zone: "UTC".to_string(),
                    local_stamp: entry.cell_id.clone(),
                    kind: CalendarMismatchKind::InvalidRecordOrAnchor,
                    detail: format!("duplicate cell_id '{}' in AnchorCut", entry.cell_id),
                });
            }
        }
        let anchor_ref =
            AnchorRef::from_anchor_entries(entries).map_err(|e| TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: "AnchorCut::from_entries".to_string(),
                kind: CalendarMismatchKind::InvalidRecordOrAnchor,
                detail: format!("failed encoding FMT-ANCHOR-1: {e}"),
            })?;
        Ok(Self {
            high_water_marks,
            anchor_ref,
        })
    }

    /// Canonical BLAKE3 [`AnchorRef`] of this cut.
    #[must_use]
    pub const fn anchor_ref(&self) -> AnchorRef {
        self.anchor_ref
    }

    /// High-water sequence number for `cell_id`, if present in this cut.
    #[must_use]
    pub fn cell_hwm(&self, cell_id: &str) -> Option<u64> {
        self.high_water_marks.get(cell_id).copied()
    }

    /// Returns `true` iff `record` lies at or below this anchor cut (`record.seq <= hwm[cell]`).
    #[must_use]
    pub fn contains_record(&self, record: &RecordRef) -> bool {
        self.high_water_marks
            .get(&record.cell_id)
            .is_some_and(|&hwm| record.seq <= hwm)
    }

    /// Returns `true` iff every cell high-water mark in `other` is `<=` `self`'s mark.
    #[must_use]
    pub fn dominates(&self, other: &Self) -> bool {
        other.high_water_marks.iter().all(|(cell, &seq)| {
            self.high_water_marks
                .get(cell)
                .is_some_and(|&my_seq| seq <= my_seq)
        })
    }
}

/// Causal order between two ledger records derived strictly from cell sequence or anchors
/// (`INV-TIME-1` — NEVER from `recorded_at` wall clock).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CausalOrder {
    Before,
    Equal,
    After,
    Concurrent,
}

/// Order two records across the same or different cells strictly by sequence and anchors
/// (`INV-TIME-1`). Wall-clock `recorded_at` timestamps are NEVER consulted for ordering.
#[must_use]
pub fn compare_records_by_anchor(
    a: &RecordRef,
    a_anchor: &AnchorCut,
    b: &RecordRef,
    b_anchor: &AnchorCut,
) -> CausalOrder {
    if a.cell_id == b.cell_id {
        return match a.seq.cmp(&b.seq) {
            Ordering::Less => CausalOrder::Before,
            Ordering::Equal => CausalOrder::Equal,
            Ordering::Greater => CausalOrder::After,
        };
    }
    let a_in_b = b_anchor.contains_record(a);
    let b_in_a = a_anchor.contains_record(b);
    match (a_in_b, b_in_a) {
        (true, false) => CausalOrder::Before,
        (false, true) => CausalOrder::After,
        _ => CausalOrder::Concurrent,
    }
}

/// Quad-temporal plus vintage stamp carried on every world/research record (plan §8.5, `ADR-TIME-02`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TemporalStamp {
    /// When the custody, physical, or economic state actually held (clocks run on `valid`).
    pub valid: Interval<DcInstant>,
    /// When a tag scan, paper form, temperature sample, or statement was collected/dated.
    pub collected: Option<DcInstant>,
    /// When the record first became visible to a decision-maker (never filled from a lag estimate).
    pub available: DcInstant,
    /// Ledger recording position `(cell, seq)` + recording time evidence.
    pub recorded: RecordRef,
    /// Optional published release identifier (WONDER pull, StatCan cube, EX-99.1, CPI issue).
    pub vintage: Option<VintageRef>,
}

impl TemporalStamp {
    /// Verify `self.available <= decision_time`; refuses `FDCARE-REF-108` (`AvailabilityLookahead`,
    /// exit `3`, fix `"re-run --as-of"`) if `available > decision_time` (`INV-TIME-2`).
    pub fn check_available_as_of(&self, decision_time: DcInstant) -> Result<(), TimeRefusal> {
        if self.available > decision_time {
            return Err(TimeRefusal::AvailabilityLookahead {
                available: self.available,
                decision_time,
                record: Some(self.recorded.clone()),
                detail: format!(
                    "record ({}:{}) available at {} cannot enter decision cut at {}",
                    self.recorded.cell_id, self.recorded.seq, self.available, decision_time
                ),
            });
        }
        Ok(())
    }

    /// Construct a paper custody log entry re-entered after an outage (§8.5, X6):
    /// preserves original physical time in `valid` and `collected`, records the later
    /// entry instant in `recorded`, and sets explicit `available` (never guessed from a lag).
    pub fn paper_outage_reentry(
        valid: Interval<DcInstant>,
        paper_collected_at: DcInstant,
        available: DcInstant,
        recorded: RecordRef,
    ) -> Self {
        Self {
            valid,
            collected: Some(paper_collected_at),
            available,
            recorded,
            vintage: None,
        }
    }
}

/// A domain payload tagged with its [`TemporalStamp`] and optional [`SourceId`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StampedRecord<T> {
    pub stamp: TemporalStamp,
    pub source: Option<SourceId>,
    pub payload: T,
}

/// Query mode 1 (`INV-TIME-2`, `ADR-TIME-02`): return ONLY records with
/// `stamp.available <= decision_time` AND lying at or below `anchor`.
#[must_use]
pub fn as_of_decision<'a, T>(
    records: &'a [StampedRecord<T>],
    decision_time: DcInstant,
    anchor: &AnchorCut,
) -> Vec<&'a StampedRecord<T>> {
    records
        .iter()
        .filter(|rec| {
            rec.stamp.available <= decision_time && anchor.contains_record(&rec.stamp.recorded)
        })
        .collect()
}

/// Strict variant of [`as_of_decision`] that refuses `FDCARE-REF-108` (`AvailabilityLookahead`)
/// if ANY caller-supplied record in `records` violates `available <= decision_time`.
pub fn verify_as_of_decision_inputs<T>(
    records: &[StampedRecord<T>],
    decision_time: DcInstant,
    anchor: &AnchorCut,
) -> Result<(), TimeRefusal> {
    for rec in records {
        if anchor.contains_record(&rec.stamp.recorded) {
            rec.stamp.check_available_as_of(decision_time)?;
        }
    }
    Ok(())
}

/// Query mode 2 (`ADR-TIME-02`): return records whose `valid` interval overlaps `[t0, t1)`
/// and that lie at or below `anchor`.
#[must_use]
pub fn for_period<'a, T>(
    records: &'a [StampedRecord<T>],
    period: HalfOpen<DcInstant>,
    anchor: &AnchorCut,
) -> Vec<&'a StampedRecord<T>> {
    records
        .iter()
        .filter(|rec| {
            period.overlaps_closed(&rec.stamp.valid) && anchor.contains_record(&rec.stamp.recorded)
        })
        .collect()
}

/// Query mode 3 (`ADR-TIME-02`): return exactly the records belonging to `(source, vintage)`.
#[must_use]
pub fn as_published<'a, T>(
    records: &'a [StampedRecord<T>],
    source: &SourceId,
    vintage: &VintageRef,
) -> Vec<&'a StampedRecord<T>> {
    records
        .iter()
        .filter(|rec| {
            rec.source.as_ref() == Some(source) && rec.stamp.vintage.as_ref() == Some(vintage)
        })
        .collect()
}

/// Reporting lag metadata used strictly to schedule follow-up checks — NEVER to fabricate
/// `TemporalStamp.available` (plan §8.5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReportingLagSchedule {
    pub source: SourceId,
    pub typical_lag: Duration,
    pub conservative_lag: Duration,
}

/// Scheduling hint returned by [`ReportingLagSchedule`] (distinct from [`DcInstant`] so it
/// cannot silently populate `TemporalStamp.available`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScheduledPollTime {
    pub poll_at: DcInstant,
}

impl ReportingLagSchedule {
    /// Compute the next conservative poll time for scheduling work (never fills `available`).
    pub fn schedule_follow_up(
        &self,
        period_end: DcInstant,
    ) -> Result<ScheduledPollTime, TimeRefusal> {
        if self.typical_lag.is_negative() || self.conservative_lag.is_negative() {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: self.source.to_string(),
                kind: CalendarMismatchKind::InvalidDuration,
                detail: "reporting lag durations must be non-negative".to_string(),
            });
        }
        Ok(ScheduledPollTime {
            poll_at: period_end.try_add_duration(self.conservative_lag)?,
        })
    }
}

// ============================================================================
// Legal Clocks, Holiday Calendars, Continuous Discharge (`ADR-TIME-03`, `NL-16`)
// ============================================================================

/// Validated holiday calendar identifier (plan §8.5).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct HolidayCalendarId(String);

impl HolidayCalendarId {
    /// Validate and mint a non-empty holiday calendar slug.
    pub fn mint(raw: &str) -> Result<Self, TimeRefusal> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F) {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: raw.to_string(),
                kind: CalendarMismatchKind::HolidayCalendarMismatch,
                detail: "HolidayCalendarId must be non-empty printable text".to_string(),
            });
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Borrow the identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HolidayCalendarId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Registered holiday calendar for [`LegalDayCount::Business`] computation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HolidayCalendar {
    pub id: HolidayCalendarId,
    pub holidays: BTreeSet<CivilDate>,
}

impl HolidayCalendar {
    /// Create a holiday calendar with an explicit holiday date set.
    #[must_use]
    pub fn new(id: HolidayCalendarId, holidays: BTreeSet<CivilDate>) -> Self {
        Self { id, holidays }
    }

    /// Returns `true` iff `date` is a weekday (Mon–Fri) and not listed as a holiday.
    #[must_use]
    pub fn is_business_day(&self, date: CivilDate) -> bool {
        !date.weekday().is_weekend() && !self.holidays.contains(&date)
    }

    /// Advance `start` by `business_days` business days (skipping weekends and holidays).
    pub fn add_business_days(
        &self,
        start: CivilDate,
        business_days: u16,
    ) -> Result<CivilDate, TimeRefusal> {
        let mut cur = start;
        let mut remaining = business_days;
        while remaining > 0 {
            cur = cur.checked_add_days(1)?;
            if self.is_business_day(cur) {
                remaining -= 1;
            }
        }
        Ok(cur)
    }
}

/// Domain event anchoring a [`ClockRule`] (plan §8.5).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EventKind {
    CustodyAccepted,
    DeathOccurred,
    DeathReported,
    DispositionRequested,
    PermitIssued,
    PaymentCollected,
    Custom(String),
}

/// Civil anchor for a [`ClockRule::CivilDeadline`] (plan §8.5).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CivilAnchor {
    Event(EventKind),
    MonthEnd,
    PaymentCollected,
    YearEnd,
    Fixed { month: u8, day: u8 },
}

/// Day-counting method for a [`ClockRule::CivilDeadline`] (plan §8.5).
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LegalDayCount {
    Calendar,
    Business { holidays: HolidayCalendarId },
}

/// Reading under which a legal duration is measured across DST transitions (`ADR-TIME-03`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Reading {
    /// Exact elapsed SI microseconds (`anchor + duration`).
    Elapsed,
    /// Local civil wall-clock hours/days in the clock's zone (`same local time + days`).
    WallClock,
}

/// Registered cutoff comparator for events occurring at the exact deadline instant (§8.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum CutoffComparator {
    /// Strictly before / strictly after (`event < deadline` for Limit, `event > deadline` for MinimumWait).
    StrictLess,
    /// Inclusive (`event <= deadline` for Limit, `event >= deadline` for MinimumWait).
    LessOrEqual,
}

/// Provenance/readiness state of an edition's clock rule (see `planning/audits/tx-fetch-2026-11-29.md`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum EditionSemanticsStatus {
    /// Statute/regulation text read and verified for exact reading/cutoff/discharge semantics.
    ReadVerified,
    /// Primary statute read, secondary reading/cutoff details synthetic/assumed (e.g. TX §716.004 48h wait).
    ReadSyntheticAssumed,
    /// Regulation unread (e.g. TX 25 TAC §181.4 / 22 TAC holding clock): fail-closed default schedules work,
    /// hard compliance check remains `Indeterminate(MissingEditionSemantics)`.
    UnreadFailClosed,
}

/// Condition that discharges a [`ClockRule::Limit`] (plan §8.5, `NL-16`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Discharge {
    /// Continuous refrigeration at or below `max_temp` in `scale` with reading gaps `<= max_reading_gap`.
    Refrigeration {
        max_temp: ExactRational,
        scale: TempScale,
        max_reading_gap: Duration,
    },
    /// Formal embalming completed before the limit expires.
    Embalmed,
    /// Hermetically sealed casket in place before the limit expires.
    SealedCasket,
    /// Specific statutory permit or medical-examiner/court order active and unexpired at the cut.
    PermitOrOrder { permit_kind: String },
}

/// Typed statutory or contractual clock rule (plan §8.5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ClockRule {
    /// Upper time limit from `from` (e.g., 24 h unrefrigerated holding limit unless `<= 40 °F` or embalmed).
    Limit {
        from: EventKind,
        max: Duration,
        discharged_by: Vec<Discharge>,
    },
    /// Mandatory minimum waiting period from `from` (e.g., 48 h cremation wait, §24).
    MinimumWait { from: EventKind, min: Duration },
    /// Civil calendar or business-day deadline (e.g., "30 days after month end").
    CivilDeadline {
        anchor: CivilAnchor,
        days: u16,
        count: LegalDayCount,
    },
}

/// A registered legal clock bound to a law-pack edition, pinned zone, reading posture, and cutoff (§8.5).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LegalClock {
    pub rule: ClockRule,
    pub edition: EditionId,
    pub zone: ZoneRef,
    pub reading: Option<Reading>,
    pub cutoff: Option<CutoffComparator>,
    pub semantics_status: EditionSemanticsStatus,
}

impl LegalClock {
    /// Construct a `LegalClock` with explicit rule, edition, zone, and optional fixed reading.
    #[must_use]
    pub fn new(
        rule: ClockRule,
        edition: EditionId,
        zone: ZoneRef,
        reading: Option<Reading>,
    ) -> Self {
        Self {
            rule,
            edition,
            zone,
            reading,
            cutoff: None,
            semantics_status: EditionSemanticsStatus::ReadVerified,
        }
    }

    /// Attach a registered cutoff comparator for exact-boundary events.
    #[must_use]
    pub const fn with_cutoff(mut self, cutoff: CutoffComparator) -> Self {
        self.cutoff = Some(cutoff);
        self
    }

    /// Set the edition's audit semantics status (`ReadVerified`, `ReadSyntheticAssumed`, `UnreadFailClosed`).
    #[must_use]
    pub const fn with_semantics_status(mut self, status: EditionSemanticsStatus) -> Self {
        self.semantics_status = status;
        self
    }

    /// TX audit preset (`planning/audits/tx-fetch-2026-11-29.md`): Tex. H&S Code §716.004
    /// 48 h cremation waiting period (`ReadSyntheticAssumed`, `America/Chicago`, both readings open).
    pub fn tx_cremation_wait_48h(edition: EditionId) -> Result<Self, TimeRefusal> {
        Ok(Self {
            rule: ClockRule::MinimumWait {
                from: EventKind::DeathOccurred,
                min: Duration::from_hours(48)?,
            },
            edition,
            zone: ZoneRef::new("America/Chicago")?,
            reading: None,
            cutoff: None,
            semantics_status: EditionSemanticsStatus::ReadSyntheticAssumed,
        })
    }

    /// TX audit preset (`planning/audits/tx-fetch-2026-11-29.md`): 25 TAC §181.4 / 22 TAC holding clock
    /// (`UnreadFailClosed`, fail-closed 24 h default unless refrigerated `<= 40 °F` continuously or embalmed).
    pub fn tx_holding_limit_24h_unread_default(
        edition: EditionId,
        max_reading_gap: Duration,
    ) -> Result<Self, TimeRefusal> {
        Ok(Self {
            rule: ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24)?,
                discharged_by: vec![
                    Discharge::Refrigeration {
                        max_temp: ExactRational::from_int(40),
                        scale: TempScale::Fahrenheit,
                        max_reading_gap,
                    },
                    Discharge::Embalmed,
                ],
            },
            edition,
            zone: ZoneRef::new("America/Chicago")?,
            reading: None,
            cutoff: None,
            semantics_status: EditionSemanticsStatus::UnreadFailClosed,
        })
    }
}

/// A timestamped temperature reading reusing `fdcare-core::units::TemperatureReading` (`NL-16`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TimedTemperatureReading {
    pub at: DcInstant,
    pub reading: TemperatureReading,
}

/// Permit, order, or EDRS authorization record with explicit availability and optional expiry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PermitEvidence {
    pub kind: String,
    pub issued_at: DcInstant,
    pub available_at: DcInstant,
    pub expires_at: Option<DcInstant>,
}

/// Optional late-arriving EDRS evidence tracked at an atomic evidence cut (`INV-TIME-2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EdrsEvidence {
    pub event: EventKind,
    pub valid_at: DcInstant,
    pub available_at: DcInstant,
    pub expires_at: Option<DcInstant>,
}

/// Staged discharge evidence evaluated at one atomic cut (`INV-TIME-3`, `NL-16`).
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct DischargeEvidence {
    pub temperature_readings: Vec<TimedTemperatureReading>,
    pub embalmed_at: Option<DcInstant>,
    pub sealed_casket_at: Option<DcInstant>,
    pub permits: Vec<PermitEvidence>,
}

/// Atomic evidence bundle for evaluating one [`LegalClock`] per decedent (`INV-TIME-3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClockEvidence {
    /// Plausible anchor window `[earliest, latest]` (`ADR-TIME-03`).
    pub anchor_window: Interval<DcInstant>,
    /// Atomic cut / evaluation instant.
    pub eval_at: DcInstant,
    /// Staged discharge evidence (temperature series, embalming, sealed casket, permits).
    pub discharge: DischargeEvidence,
    /// Optional EDRS record evidence (for late-arrival and expiry checks).
    pub edrs_evidence: Option<EdrsEvidence>,
    /// Required when evaluating a [`ClockRule::CivilDeadline`] with [`LegalDayCount::Business`].
    pub holiday_calendar: Option<HolidayCalendar>,
}

impl ClockEvidence {
    /// Construct a minimal evidence cut for a point anchor `[anchor, anchor]` at `eval_at`.
    #[must_use]
    pub fn point(anchor: DcInstant, eval_at: DcInstant) -> Self {
        Self {
            anchor_window: Interval::point(anchor),
            eval_at,
            discharge: DischargeEvidence::default(),
            edrs_evidence: None,
            holiday_calendar: None,
        }
    }
}

/// Computed per-reading and binding deadlines under `ADR-TIME-03`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BoundDeadlines {
    /// Deadline computed under [`Reading::Elapsed`], if open/selected.
    pub elapsed: Option<DcInstant>,
    /// Deadline computed under [`Reading::WallClock`], if open/selected.
    pub wall_clock: Option<DcInstant>,
    /// Fail-closed binding deadline that schedules work (`ADR-TIME-03`).
    pub binding: DcInstant,
    /// Reading that produced `binding`.
    pub binding_reading: Reading,
    /// Anchor extreme used (`lo` for `Limit`, `hi` for `MinimumWait`).
    pub anchor_used: DcInstant,
    /// `true` iff the wall-clock target fell inside a spring-forward DST gap.
    pub wall_clock_hit_gap: bool,
}

/// Reason a hard clock or discharge check cannot resolve deterministically (`INV-TIME-3`, `NL-16`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum IndeterminateReason {
    /// Missing or gapped continuous evidence (e.g., single cold reading or gap `> max_reading_gap`).
    Missing,
    /// Edition rule semantics are `UnreadFailClosed` (conservative deadline still schedules work).
    MissingEditionSemantics,
    /// Event occurred at exact deadline instant and the edition registered no `CutoffComparator`.
    MissingCutoffComparator,
    /// A temperature reading interval straddles the exact statutory bound (`NL-16`).
    TemperatureBoundStraddled,
    /// Wall-clock deadline landed inside a spring-forward DST gap.
    WallClockHitSpringGap,
    /// Required EDRS/permit evidence arrived after `eval_at` (`available_at > eval_at`).
    LateEvidenceNotAvailableAtCut,
}

/// Outcome of checking continuous refrigeration or other discharge conditions (`NL-16`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DischargeStatus {
    /// No discharge condition was satisfied or claimed.
    NotClaimed,
    /// Discharge validly holds over the entire required interval.
    Active { by: String },
    /// Discharge failed (e.g., warm reading `> bound` or expired permit).
    Failed { detail: String },
    /// Discharge evidence is incomplete, gapped, late, or straddles the temperature bound.
    Indeterminate(IndeterminateReason),
}

/// Tri-state (plus discharge) outcome of evaluating a [`LegalClock`] at one atomic cut.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ClockOutcome {
    /// Within `Limit` / `CivilDeadline`, or `MinimumWait` elapsed.
    Satisfied,
    /// Exceeded `Limit` / `CivilDeadline`, or `MinimumWait` not yet elapsed.
    Violated,
    /// `Limit` validly discharged by continuous refrigeration, embalming, sealed casket, or permit.
    Discharged { by: String },
    /// Hard check cannot resolve; `evaluation.deadlines.binding` continues scheduling work.
    Indeterminate(IndeterminateReason),
}

/// Complete audit output of evaluating a [`LegalClock`] (`INV-TIME-3`, `ADR-TIME-03`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ClockEvaluation {
    pub edition: EditionId,
    pub zone: ZoneRef,
    pub deadlines: BoundDeadlines,
    pub discharge_status: DischargeStatus,
    pub outcome: ClockOutcome,
}

/// Add a non-negative `duration` in local civil wall-clock time within `zone`.
///
/// Whole 24-hour blocks advance the local calendar date while preserving local time-of-day
/// (so `2027-03-13 22:00 CST + 24h` = `2027-03-14 22:00 CDT` = 23 elapsed hours;
/// `2027-11-06 22:00 CDT + 24h` = `2027-11-07 22:00 CST` = 25 elapsed hours).
fn add_wall_clock_duration(
    anchor: DcInstant,
    duration: Duration,
    zone: &ZoneRef,
    prefer_earlier_on_fold: bool,
) -> Result<(DcInstant, bool), TimeRefusal> {
    if duration.is_negative() {
        return Err(TimeRefusal::CalendarMismatch {
            zone: zone.as_str().to_string(),
            local_stamp: duration.to_string(),
            kind: CalendarMismatchKind::InvalidDuration,
            detail: "legal clock duration must be non-negative".to_string(),
        });
    }
    let (offset, _, _) = zone.offset_at(anchor)?;
    let (utc_sec, sub_sec_us) = anchor.to_secs_and_subsec_micros();
    let local_sec = utc_sec
        .checked_add(i64::from(offset.as_seconds()))
        .ok_or_else(|| overflow_err("add_wall_clock_duration local_sec"))?;
    let local_days = local_sec.div_euclid(SECS_PER_DAY);
    let local_tod_sec = local_sec.rem_euclid(SECS_PER_DAY);

    let dur_us = duration.as_micros();
    let whole_days = dur_us / MICROS_PER_DAY;
    let rem_us = dur_us % MICROS_PER_DAY;

    let total_tod_us = local_tod_sec
        .checked_mul(MICROS_PER_SECOND)
        .and_then(|s| s.checked_add(sub_sec_us))
        .and_then(|s| s.checked_add(rem_us))
        .ok_or_else(|| overflow_err("add_wall_clock_duration tod_us"))?;

    let carry_days = total_tod_us / MICROS_PER_DAY;
    let final_tod_us = total_tod_us % MICROS_PER_DAY;
    let final_tod_sec = final_tod_us / MICROS_PER_SECOND;
    let final_sub_sec_us = final_tod_us % MICROS_PER_SECOND;

    let target_days = local_days
        .checked_add(whole_days)
        .and_then(|d| d.checked_add(carry_days))
        .ok_or_else(|| overflow_err("add_wall_clock_duration target_days"))?;
    let target_date = CivilDate::from_unix_days(target_days)?;
    let target_time = CivilTime::from_seconds_since_midnight(final_tod_sec)?;
    let cdt = CivilDateTime::new(target_date, target_time, zone.clone());

    match cdt.resolve()? {
        LocalResolution::Unique { instant, .. } => {
            Ok((instant.try_add_micros(final_sub_sec_us)?, false))
        }
        LocalResolution::AmbiguousFold { earlier, later } => {
            let chosen = if prefer_earlier_on_fold {
                earlier.0
            } else {
                later.0
            };
            Ok((chosen.try_add_micros(final_sub_sec_us)?, false))
        }
        LocalResolution::NonexistentGap { transition, .. } => Ok((transition, true)),
    }
}

/// Evaluate continuous temperature readings over `[interval_start, interval_end]` (`NL-16`).
///
/// Refrigeration holds ONLY when:
/// 1. Readings cover the entire interval (`first.at - interval_start <= max_gap`, every
///    consecutive gap `r[i+1].at - r[i].at <= max_gap`, and `interval_end - last.at <= max_gap`),
///    with at least 2 readings whenever `interval_end - interval_start > max_gap`.
/// 2. Every reading evaluates strictly `BoundEval::Satisfied` against `(max_temp, scale)`.
///
/// A single cold reading (when the span exceeds `max_gap`), empty series, or any gap
/// `> max_gap` yields [`DischargeStatus::Indeterminate(IndeterminateReason::Missing)`].
pub fn evaluate_continuous_refrigeration(
    readings: &[TimedTemperatureReading],
    interval_start: DcInstant,
    interval_end: DcInstant,
    max_temp: ExactRational,
    scale: TempScale,
    max_reading_gap: Duration,
) -> Result<DischargeStatus, TimeRefusal> {
    if max_reading_gap.is_negative() || max_reading_gap.as_micros() == 0 {
        return Err(TimeRefusal::CalendarMismatch {
            zone: "UTC".to_string(),
            local_stamp: max_reading_gap.to_string(),
            kind: CalendarMismatchKind::InvalidDuration,
            detail: "max_reading_gap must be strictly positive".to_string(),
        });
    }
    if interval_end < interval_start {
        return Err(TimeRefusal::CalendarMismatch {
            zone: "UTC".to_string(),
            local_stamp: format!("{interval_start}..{interval_end}"),
            kind: CalendarMismatchKind::InvalidInterval,
            detail: "refrigeration evaluation interval_end < interval_start".to_string(),
        });
    }
    if readings.is_empty() {
        return Ok(DischargeStatus::Indeterminate(IndeterminateReason::Missing));
    }

    let mut relevant: Vec<TimedTemperatureReading> = readings
        .iter()
        .copied()
        .filter(|r| r.at >= interval_start && r.at <= interval_end)
        .collect();
    if relevant.is_empty() {
        return Ok(DischargeStatus::Indeterminate(IndeterminateReason::Missing));
    }
    relevant.sort_by_key(|r| r.at);

    // Check every reading against the exact statutory temperature bound (NL-16).
    // Scan the entire series before returning MissingEvidence so an earlier missing reading
    // can never mask a proven warm violation (`BoundEval::Violated`) later in the series.
    let mut saw_straddle = false;
    let mut saw_missing = false;
    for sample in &relevant {
        let eval = sample
            .reading
            .evaluate_max_bound(max_temp, scale)
            .map_err(|e| TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: sample.at.to_string(),
                kind: CalendarMismatchKind::ArithmeticOverflow,
                detail: format!("temperature bound evaluation failed: {e}"),
            })?;
        match eval {
            BoundEval::Satisfied => {}
            BoundEval::Violated => {
                return Ok(DischargeStatus::Failed {
                    detail: format!(
                        "temperature reading at {} exceeded statutory bound <= {} {:?}",
                        sample.at, max_temp, scale
                    ),
                });
            }
            BoundEval::Indeterminate(BoundIndeterminate::BoundStraddled { .. }) => {
                saw_straddle = true;
            }
            BoundEval::Indeterminate(BoundIndeterminate::MissingEvidence) => {
                saw_missing = true;
            }
        }
    }

    if saw_missing {
        return Ok(DischargeStatus::Indeterminate(IndeterminateReason::Missing));
    }

    // Check full continuity coverage across [interval_start, interval_end].
    let max_gap_us = max_reading_gap.as_micros();
    let total_span_us = interval_end.try_diff(interval_start)?.as_micros();

    // A single cold reading cannot establish continuous refrigeration over an interval > max_gap
    // (nor can any leading, interior, or trailing gap > max_gap).
    let first_gap = relevant[0].at.try_diff(interval_start)?.as_micros();
    if first_gap > max_gap_us {
        return Ok(DischargeStatus::Indeterminate(IndeterminateReason::Missing));
    }
    for pair in relevant.windows(2) {
        let gap = pair[1].at.try_diff(pair[0].at)?.as_micros();
        if gap > max_gap_us {
            return Ok(DischargeStatus::Indeterminate(IndeterminateReason::Missing));
        }
    }
    let last_at = relevant.last().map_or(interval_start, |sample| sample.at);
    let trailing_gap = interval_end.try_diff(last_at)?.as_micros();
    if trailing_gap > max_gap_us {
        return Ok(DischargeStatus::Indeterminate(IndeterminateReason::Missing));
    }
    if relevant.len() == 1 && total_span_us > 0 {
        return Ok(DischargeStatus::Indeterminate(IndeterminateReason::Missing));
    }

    if saw_straddle {
        return Ok(DischargeStatus::Indeterminate(
            IndeterminateReason::TemperatureBoundStraddled,
        ));
    }

    Ok(DischargeStatus::Active {
        by: "Refrigeration".to_string(),
    })
}

fn eval_cutoff_limit(
    eval_at: DcInstant,
    binding: DcInstant,
    cutoff: Option<CutoffComparator>,
) -> ClockOutcome {
    match eval_at.cmp(&binding) {
        Ordering::Less => ClockOutcome::Satisfied,
        Ordering::Greater => ClockOutcome::Violated,
        Ordering::Equal => match cutoff {
            Some(CutoffComparator::LessOrEqual) => ClockOutcome::Satisfied,
            Some(CutoffComparator::StrictLess) => ClockOutcome::Violated,
            None => ClockOutcome::Indeterminate(IndeterminateReason::MissingCutoffComparator),
        },
    }
}

fn eval_cutoff_minimum_wait(
    eval_at: DcInstant,
    binding: DcInstant,
    cutoff: Option<CutoffComparator>,
) -> ClockOutcome {
    match eval_at.cmp(&binding) {
        Ordering::Greater => ClockOutcome::Satisfied,
        Ordering::Less => ClockOutcome::Violated,
        Ordering::Equal => match cutoff {
            Some(CutoffComparator::LessOrEqual) => ClockOutcome::Satisfied,
            Some(CutoffComparator::StrictLess) => ClockOutcome::Violated,
            None => ClockOutcome::Indeterminate(IndeterminateReason::MissingCutoffComparator),
        },
    }
}

impl LegalClock {
    /// Compute the `ADR-TIME-03` binding deadlines for this clock given `evidence`.
    pub fn compute_deadlines(
        &self,
        evidence: &ClockEvidence,
    ) -> Result<BoundDeadlines, TimeRefusal> {
        match &self.rule {
            ClockRule::Limit { max, .. } => {
                if max.is_negative() {
                    return Err(TimeRefusal::CalendarMismatch {
                        zone: self.zone.as_str().to_string(),
                        local_stamp: max.to_string(),
                        kind: CalendarMismatchKind::InvalidDuration,
                        detail: "Limit max duration must be non-negative".to_string(),
                    });
                }
                // ADR-TIME-03: Limit measured from EARLIEST plausible anchor, binds at EARLIER reading.
                let anchor_used = *evidence.anchor_window.lo();
                match self.reading {
                    Some(Reading::Elapsed) => {
                        let elapsed = anchor_used.try_add_duration(*max)?;
                        Ok(BoundDeadlines {
                            elapsed: Some(elapsed),
                            wall_clock: None,
                            binding: elapsed,
                            binding_reading: Reading::Elapsed,
                            anchor_used,
                            wall_clock_hit_gap: false,
                        })
                    }
                    Some(Reading::WallClock) => {
                        let (wall, hit_gap) =
                            add_wall_clock_duration(anchor_used, *max, &self.zone, true)?;
                        Ok(BoundDeadlines {
                            elapsed: None,
                            wall_clock: Some(wall),
                            binding: wall,
                            binding_reading: Reading::WallClock,
                            anchor_used,
                            wall_clock_hit_gap: hit_gap,
                        })
                    }
                    None => {
                        let elapsed = anchor_used.try_add_duration(*max)?;
                        let (wall, hit_gap) =
                            add_wall_clock_duration(anchor_used, *max, &self.zone, true)?;
                        let (binding, binding_reading) = if wall < elapsed {
                            (wall, Reading::WallClock)
                        } else {
                            (elapsed, Reading::Elapsed)
                        };
                        Ok(BoundDeadlines {
                            elapsed: Some(elapsed),
                            wall_clock: Some(wall),
                            binding,
                            binding_reading,
                            anchor_used,
                            wall_clock_hit_gap: hit_gap,
                        })
                    }
                }
            }
            ClockRule::MinimumWait { min, .. } => {
                if min.is_negative() {
                    return Err(TimeRefusal::CalendarMismatch {
                        zone: self.zone.as_str().to_string(),
                        local_stamp: min.to_string(),
                        kind: CalendarMismatchKind::InvalidDuration,
                        detail: "MinimumWait duration must be non-negative".to_string(),
                    });
                }
                // ADR-TIME-03: MinimumWait measured from LATEST plausible anchor, binds at LATER reading.
                let anchor_used = *evidence.anchor_window.hi();
                match self.reading {
                    Some(Reading::Elapsed) => {
                        let elapsed = anchor_used.try_add_duration(*min)?;
                        Ok(BoundDeadlines {
                            elapsed: Some(elapsed),
                            wall_clock: None,
                            binding: elapsed,
                            binding_reading: Reading::Elapsed,
                            anchor_used,
                            wall_clock_hit_gap: false,
                        })
                    }
                    Some(Reading::WallClock) => {
                        let (wall, hit_gap) =
                            add_wall_clock_duration(anchor_used, *min, &self.zone, false)?;
                        Ok(BoundDeadlines {
                            elapsed: None,
                            wall_clock: Some(wall),
                            binding: wall,
                            binding_reading: Reading::WallClock,
                            anchor_used,
                            wall_clock_hit_gap: hit_gap,
                        })
                    }
                    None => {
                        let elapsed = anchor_used.try_add_duration(*min)?;
                        let (wall, hit_gap) =
                            add_wall_clock_duration(anchor_used, *min, &self.zone, false)?;
                        let (binding, binding_reading) = if wall > elapsed {
                            (wall, Reading::WallClock)
                        } else {
                            (elapsed, Reading::Elapsed)
                        };
                        Ok(BoundDeadlines {
                            elapsed: Some(elapsed),
                            wall_clock: Some(wall),
                            binding,
                            binding_reading,
                            anchor_used,
                            wall_clock_hit_gap: hit_gap,
                        })
                    }
                }
            }
            ClockRule::CivilDeadline {
                anchor,
                days,
                count,
            } => {
                let anchor_used = *evidence.anchor_window.lo();
                let (anchor_cdt, _) = CivilDateTime::from_instant(anchor_used, self.zone.clone())?;
                let base_date = match anchor {
                    CivilAnchor::Event(_) | CivilAnchor::PaymentCollected => anchor_cdt.date(),
                    CivilAnchor::MonthEnd => anchor_cdt.date().month_end(),
                    CivilAnchor::YearEnd => anchor_cdt.date().year_end(),
                    CivilAnchor::Fixed { month, day } => {
                        CivilDate::new(anchor_cdt.date().year(), *month, *day)?
                    }
                };
                let target_date = match count {
                    LegalDayCount::Calendar => base_date.checked_add_days(i64::from(*days))?,
                    LegalDayCount::Business { holidays } => {
                        let cal = evidence.holiday_calendar.as_ref().ok_or_else(|| {
                            TimeRefusal::CalendarMismatch {
                                zone: self.zone.as_str().to_string(),
                                local_stamp: base_date.to_string(),
                                kind: CalendarMismatchKind::HolidayCalendarMismatch,
                                detail: format!(
                                    "missing HolidayCalendar '{}' for Business day count",
                                    holidays
                                ),
                            }
                        })?;
                        if &cal.id != holidays {
                            return Err(TimeRefusal::CalendarMismatch {
                                zone: self.zone.as_str().to_string(),
                                local_stamp: base_date.to_string(),
                                kind: CalendarMismatchKind::HolidayCalendarMismatch,
                                detail: format!(
                                    "supplied HolidayCalendar '{}' does not match required '{}'",
                                    cal.id, holidays
                                ),
                            });
                        }
                        cal.add_business_days(base_date, *days)?
                    }
                };
                let end_of_day =
                    CivilDateTime::new(target_date, CivilTime::END_OF_DAY, self.zone.clone());
                let (binding, hit_gap) = match end_of_day.resolve()? {
                    LocalResolution::Unique { instant, .. } => (instant, false),
                    LocalResolution::AmbiguousFold { earlier, .. } => (earlier.0, false),
                    LocalResolution::NonexistentGap { transition, .. } => (transition, true),
                };
                Ok(BoundDeadlines {
                    elapsed: None,
                    wall_clock: Some(binding),
                    binding,
                    binding_reading: Reading::WallClock,
                    anchor_used,
                    wall_clock_hit_gap: hit_gap,
                })
            }
        }
    }

    /// Evaluate staged discharge conditions for a `Limit` rule at `evidence.eval_at`.
    fn evaluate_discharges(
        &self,
        discharged_by: &[Discharge],
        deadlines: &BoundDeadlines,
        evidence: &ClockEvidence,
    ) -> Result<DischargeStatus, TimeRefusal> {
        let mut indeterminate: Option<IndeterminateReason> = None;
        let mut failed_detail: Option<String> = None;

        for discharge in discharged_by {
            match discharge {
                Discharge::Embalmed => {
                    if let Some(emb_at) = evidence.discharge.embalmed_at
                        && emb_at <= evidence.eval_at
                    {
                        match emb_at.cmp(&deadlines.binding) {
                            Ordering::Less => {
                                return Ok(DischargeStatus::Active {
                                    by: "Embalmed".to_string(),
                                });
                            }
                            Ordering::Equal => match self.cutoff {
                                Some(CutoffComparator::LessOrEqual) => {
                                    return Ok(DischargeStatus::Active {
                                        by: "Embalmed".to_string(),
                                    });
                                }
                                Some(CutoffComparator::StrictLess) => {
                                    failed_detail = Some(
                                        "embalming at exact StrictLess deadline does not discharge"
                                            .to_string(),
                                    );
                                }
                                None => {
                                    indeterminate =
                                        Some(IndeterminateReason::MissingCutoffComparator);
                                }
                            },
                            Ordering::Greater => {}
                        }
                    }
                }
                Discharge::SealedCasket => {
                    if let Some(sealed_at) = evidence.discharge.sealed_casket_at
                        && sealed_at <= evidence.eval_at
                    {
                        match sealed_at.cmp(&deadlines.binding) {
                            Ordering::Less => {
                                return Ok(DischargeStatus::Active {
                                    by: "SealedCasket".to_string(),
                                });
                            }
                            Ordering::Equal => match self.cutoff {
                                Some(CutoffComparator::LessOrEqual) => {
                                    return Ok(DischargeStatus::Active {
                                        by: "SealedCasket".to_string(),
                                    });
                                }
                                Some(CutoffComparator::StrictLess) => {
                                    failed_detail = Some(
                                        "sealed casket at exact StrictLess deadline does not discharge"
                                            .to_string(),
                                    );
                                }
                                None => {
                                    indeterminate =
                                        Some(IndeterminateReason::MissingCutoffComparator);
                                }
                            },
                            Ordering::Greater => {}
                        }
                    }
                }
                Discharge::PermitOrOrder { permit_kind } => {
                    for permit in &evidence.discharge.permits {
                        if &permit.kind != permit_kind {
                            continue;
                        }
                        if permit.available_at > evidence.eval_at {
                            indeterminate =
                                Some(IndeterminateReason::LateEvidenceNotAvailableAtCut);
                            continue;
                        }
                        if permit.issued_at > evidence.eval_at {
                            continue;
                        }
                        if let Some(exp) = permit.expires_at {
                            let expired = match evidence.eval_at.cmp(&exp) {
                                Ordering::Greater => true,
                                Ordering::Less => false,
                                Ordering::Equal => match self.cutoff {
                                    Some(CutoffComparator::LessOrEqual) => false,
                                    Some(CutoffComparator::StrictLess) => true,
                                    None => {
                                        indeterminate =
                                            Some(IndeterminateReason::MissingCutoffComparator);
                                        continue;
                                    }
                                },
                            };
                            if expired {
                                failed_detail =
                                    Some(format!("permit '{}' expired at {}", permit.kind, exp));
                                continue;
                            }
                        }
                        return Ok(DischargeStatus::Active {
                            by: format!("PermitOrOrder({permit_kind})"),
                        });
                    }
                }
                Discharge::Refrigeration {
                    max_temp,
                    scale,
                    max_reading_gap,
                } => {
                    if !evidence.discharge.temperature_readings.is_empty()
                        && evidence.eval_at >= deadlines.anchor_used
                    {
                        let status = evaluate_continuous_refrigeration(
                            &evidence.discharge.temperature_readings,
                            deadlines.anchor_used,
                            evidence.eval_at,
                            *max_temp,
                            *scale,
                            *max_reading_gap,
                        )?;
                        match status {
                            DischargeStatus::Active { by } => {
                                return Ok(DischargeStatus::Active { by });
                            }
                            DischargeStatus::Indeterminate(reason) => {
                                indeterminate = Some(reason);
                            }
                            DischargeStatus::Failed { detail } => {
                                failed_detail = Some(detail);
                            }
                            DischargeStatus::NotClaimed => {}
                        }
                    }
                }
            }
        }

        if let Some(reason) = indeterminate {
            Ok(DischargeStatus::Indeterminate(reason))
        } else if let Some(detail) = failed_detail {
            Ok(DischargeStatus::Failed { detail })
        } else {
            Ok(DischargeStatus::NotClaimed)
        }
    }

    /// Evaluate this legal clock at one atomic evidence cut (`INV-TIME-3`, `ADR-TIME-03`, `NL-16`).
    pub fn evaluate(&self, evidence: &ClockEvidence) -> Result<ClockEvaluation, TimeRefusal> {
        let deadlines = self.compute_deadlines(evidence)?;

        // Check EDRS evidence visibility & expiry at the cut (`INV-TIME-2`).
        if let Some(edrs) = &evidence.edrs_evidence {
            if edrs.available_at > evidence.eval_at {
                return Ok(ClockEvaluation {
                    edition: self.edition.clone(),
                    zone: self.zone.clone(),
                    deadlines,
                    discharge_status: DischargeStatus::Indeterminate(
                        IndeterminateReason::LateEvidenceNotAvailableAtCut,
                    ),
                    outcome: ClockOutcome::Indeterminate(
                        IndeterminateReason::LateEvidenceNotAvailableAtCut,
                    ),
                });
            }
            if let Some(exp) = edrs.expires_at {
                match evidence.eval_at.cmp(&exp) {
                    Ordering::Greater => {
                        return Ok(ClockEvaluation {
                            edition: self.edition.clone(),
                            zone: self.zone.clone(),
                            deadlines,
                            discharge_status: DischargeStatus::Failed {
                                detail: format!("EDRS evidence expired at {exp}"),
                            },
                            outcome: ClockOutcome::Violated,
                        });
                    }
                    Ordering::Equal => match self.cutoff {
                        Some(CutoffComparator::StrictLess) => {
                            return Ok(ClockEvaluation {
                                edition: self.edition.clone(),
                                zone: self.zone.clone(),
                                deadlines,
                                discharge_status: DischargeStatus::Failed {
                                    detail: format!(
                                        "EDRS evidence reached StrictLess expiry at {exp}"
                                    ),
                                },
                                outcome: ClockOutcome::Violated,
                            });
                        }
                        None => {
                            return Ok(ClockEvaluation {
                                edition: self.edition.clone(),
                                zone: self.zone.clone(),
                                deadlines,
                                discharge_status: DischargeStatus::Indeterminate(
                                    IndeterminateReason::MissingCutoffComparator,
                                ),
                                outcome: ClockOutcome::Indeterminate(
                                    IndeterminateReason::MissingCutoffComparator,
                                ),
                            });
                        }
                        Some(CutoffComparator::LessOrEqual) => {}
                    },
                    Ordering::Less => {}
                }
            }
        }

        let discharge_status = match &self.rule {
            ClockRule::Limit { discharged_by, .. } => {
                self.evaluate_discharges(discharged_by, &deadlines, evidence)?
            }
            ClockRule::MinimumWait { .. } | ClockRule::CivilDeadline { .. } => {
                DischargeStatus::NotClaimed
            }
        };

        // Missing edition semantics leave the hard check `Indeterminate` while preserving
        // conservative `deadlines.binding` for scheduling (`INV-TIME-3`, TX audit).
        if self.semantics_status == EditionSemanticsStatus::UnreadFailClosed {
            return Ok(ClockEvaluation {
                edition: self.edition.clone(),
                zone: self.zone.clone(),
                deadlines,
                discharge_status,
                outcome: ClockOutcome::Indeterminate(IndeterminateReason::MissingEditionSemantics),
            });
        }

        if deadlines.wall_clock_hit_gap && deadlines.binding_reading == Reading::WallClock {
            return Ok(ClockEvaluation {
                edition: self.edition.clone(),
                zone: self.zone.clone(),
                deadlines,
                discharge_status,
                outcome: ClockOutcome::Indeterminate(IndeterminateReason::WallClockHitSpringGap),
            });
        }

        let outcome = match &self.rule {
            ClockRule::Limit { .. } => match &discharge_status {
                DischargeStatus::Active { by } => ClockOutcome::Discharged { by: by.clone() },
                DischargeStatus::Indeterminate(reason) => {
                    if evidence.eval_at >= deadlines.binding {
                        ClockOutcome::Indeterminate(*reason)
                    } else {
                        eval_cutoff_limit(evidence.eval_at, deadlines.binding, self.cutoff)
                    }
                }
                DischargeStatus::NotClaimed | DischargeStatus::Failed { .. } => {
                    eval_cutoff_limit(evidence.eval_at, deadlines.binding, self.cutoff)
                }
            },
            ClockRule::MinimumWait { .. } => {
                eval_cutoff_minimum_wait(evidence.eval_at, deadlines.binding, self.cutoff)
            }
            ClockRule::CivilDeadline { .. } => {
                eval_cutoff_limit(evidence.eval_at, deadlines.binding, self.cutoff)
            }
        };

        Ok(ClockEvaluation {
            edition: self.edition.clone(),
            zone: self.zone.clone(),
            deadlines,
            discharge_status,
            outcome,
        })
    }
}

// ============================================================================
// ContractLife & Period Allocation (`102 SupportMismatch` without recognition rule)
// ============================================================================

/// Terminal state of a preneed or at-need [`ContractLife`] (plan §8.5).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ContractEnd {
    Open,
    Fulfilled(DcInstant),
    Cancelled(DcInstant),
    Transferred(DcInstant),
}

impl ContractEnd {
    /// Terminal instant if the contract has ended.
    #[must_use]
    pub const fn terminal_instant(self) -> Option<DcInstant> {
        match self {
            Self::Open => None,
            Self::Fulfilled(t) | Self::Cancelled(t) | Self::Transferred(t) => Some(t),
        }
    }
}

/// Registered recognition/allocation method for mapping [`ContractLife`] onto calendar periods (§8.5, §25).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AllocationMethod {
    /// Allocate proportionally to overlapping exact microseconds across `[from, terminal)`.
    ProRataExactMicros,
    /// Recognize `100%` in the period containing the `Fulfilled` instant.
    PointInTimeAtFulfillment,
}

/// Registered contract-life recognition rule required before allocating onto calendar periods.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecognitionRule {
    pub rule_ref: RuleRef,
    pub method: AllocationMethod,
}

/// Exact rational share of a [`ContractLife`] allocated to one reporting period.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PeriodAllocation {
    pub period: HalfOpen<DcInstant>,
    pub share: ExactRational,
}

/// Lifetime of a preneed or at-need contract from sale to terminal event (plan §8.5).
///
/// Allocating a `ContractLife` onto calendar periods without a registered [`RecognitionRule`]
/// refuses `FDCARE-REF-102` (`SupportMismatch`, exit `3`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ContractLife {
    pub contract: ContractId,
    pub from: DcInstant,
    pub to: ContractEnd,
}

impl ContractLife {
    /// Validate and construct a `ContractLife` (terminal end must be `>= from`).
    pub fn new(
        contract: ContractId,
        from: DcInstant,
        to: ContractEnd,
    ) -> Result<Self, TimeRefusal> {
        if let Some(end_at) = to.terminal_instant()
            && end_at < from
        {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: format!("{from}..{end_at}"),
                kind: CalendarMismatchKind::InvalidInterval,
                detail: "ContractLife terminal instant precedes contract start".to_string(),
            });
        }
        Ok(Self { contract, from, to })
    }

    /// Allocate this contract life across calendar `periods` using an explicit [`RecognitionRule`].
    ///
    /// Refuses `FDCARE-REF-102` (`SupportMismatch`, exit `3`) if `rule` is `None` or if
    /// `ProRataExactMicros` is applied to an `Open` contract with no terminal end.
    pub fn allocate_to_periods(
        &self,
        periods: &[HalfOpen<DcInstant>],
        rule: Option<&RecognitionRule>,
    ) -> Result<Vec<PeriodAllocation>, TimeRefusal> {
        let Some(rule) = rule else {
            return Err(TimeRefusal::SupportMismatch {
                left: format!("ContractLife({})", self.contract),
                right: format!("CalendarPeriods(n={})", periods.len()),
                detail: "ContractLife cannot be allocated to calendar periods without a registered RecognitionRule"
                    .to_string(),
            });
        };

        if let Some(end_at) = self.to.terminal_instant()
            && end_at < self.from
        {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "UTC".to_string(),
                local_stamp: format!("{}..{end_at}", self.from),
                kind: CalendarMismatchKind::InvalidInterval,
                detail: "ContractLife terminal instant precedes contract start".to_string(),
            });
        }

        let mut out = Vec::with_capacity(periods.len());
        match rule.method {
            AllocationMethod::PointInTimeAtFulfillment => {
                let fulfilled_at = match self.to {
                    ContractEnd::Fulfilled(t) => Some(t),
                    ContractEnd::Open | ContractEnd::Cancelled(_) | ContractEnd::Transferred(_) => {
                        None
                    }
                };
                for &period in periods {
                    let share = if fulfilled_at.is_some_and(|t| period.contains(&t)) {
                        ExactRational::from_int(1)
                    } else {
                        ExactRational::from_int(0)
                    };
                    out.push(PeriodAllocation { period, share });
                }
                Ok(out)
            }
            AllocationMethod::ProRataExactMicros => {
                let Some(end_at) = self.to.terminal_instant() else {
                    return Err(TimeRefusal::SupportMismatch {
                        left: format!("ContractLife({}:Open)", self.contract),
                        right: format!("RecognitionRule({})", rule.rule_ref),
                        detail: "ProRataExactMicros requires a closed terminal contract end"
                            .to_string(),
                    });
                };
                let total_us = end_at.try_diff(self.from)?.as_micros();
                if total_us <= 0 {
                    return Err(TimeRefusal::SupportMismatch {
                        left: format!("ContractLife({})", self.contract),
                        right: format!("RecognitionRule({})", rule.rule_ref),
                        detail: "ProRataExactMicros requires strictly positive contract duration"
                            .to_string(),
                    });
                }
                for &period in periods {
                    let ov_lo = (*period.lo()).max(self.from);
                    let ov_hi = (*period.hi()).min(end_at);
                    let share = if ov_hi > ov_lo {
                        let ov_us = ov_hi.try_diff(ov_lo)?.as_micros();
                        ExactRational::new(i128::from(ov_us), i128::from(total_us)).map_err(
                            |e| TimeRefusal::CalendarMismatch {
                                zone: "UTC".to_string(),
                                local_stamp: format!("{ov_us}/{total_us}"),
                                kind: CalendarMismatchKind::ArithmeticOverflow,
                                detail: format!("ExactRational overflow in ContractLife: {e}"),
                            },
                        )?
                    } else {
                        ExactRational::from_int(0)
                    };
                    out.push(PeriodAllocation { period, share });
                }
                Ok(out)
            }
        }
    }
}

// ============================================================================
// CDC MMWR Epidemiological Weeks (`OPEN-TIME-1`, `BD-030`, `GATE-TIME-01`)
// ============================================================================

/// CDC MMWR epidemiological week calendar (`Sunday–Saturday`; week 1 has `>= 4` days
/// in the calendar year; `OPEN-TIME-1`, `BD-030`, `GATE-TIME-01`).
///
/// - Computed weeks require a pinned CDC MMWR table digest (`data/time/mmwr_oracle_2000_2030.toml`).
/// - When [`MmwrOraclePin::Absent`] is passed (simulating `OPEN-TIME-1` open), only
///   source-labelled MMWR weeks (`MmwrWeek::from_source_label`) are accepted; any computed
///   week refuses `FDCARE-REF-109` (`CalendarMismatch(MmwrOracleAbsent)`, exit `3`).
/// - Weeks never aggregate to calendar months: [`MmwrWeek::aggregate_to_month`] always
///   refuses `FDCARE-REF-102` (`SupportMismatch`, exit `3`).
pub mod mmwr {
    use std::fmt;
    use std::sync::OnceLock;

    use super::{CalendarMismatchKind, CivilDate, Interval, TimeRefusal};
    use crate::ids::{Digest32, SourceId};
    use crate::registry::{TomlValue, parse_toml};

    /// Embedded independently-derived CDC MMWR week oracle (`2000-01-01..=2030-12-31`).
    pub const PINNED_MMWR_ORACLE_TOML: &str =
        include_str!("../../../data/time/mmwr_oracle_2000_2030.toml");

    /// CDC MMWR epidemiological week (`year: i16`, `week: u8`, Sunday–Saturday; plan §8.5).
    ///
    /// Week 1 is the first Sunday–Saturday week with at least 4 days in the calendar year
    /// (equivalently, the Sunday–Saturday week containing January 4 / the first Wednesday).
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
    pub struct MmwrWeek {
        pub year: i16,
        pub week: u8,
    }

    /// Provenance of an [`MmwrWeek`] under `OPEN-TIME-1`.
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub enum MmwrWeekOrigin {
        /// Carried verbatim from an upstream source label (e.g. CDC WONDER); accepted
        /// even while `OPEN-TIME-1` is open (`MmwrOraclePin::Absent`).
        SourceLabelled { source: SourceId },
        /// Computed from a [`CivilDate`] against a digest-verified CDC MMWR oracle pin.
        Computed {
            oracle_file_digest: Digest32,
            global_row_digest: Digest32,
        },
    }

    /// An [`MmwrWeek`] paired with its provenance (`SourceLabelled` or `Computed`).
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct LabelledMmwrWeek {
        pub mmwr: MmwrWeek,
        pub origin: MmwrWeekOrigin,
    }

    /// `OPEN-TIME-1` oracle pin governing whether computed MMWR weeks are admitted.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum MmwrOraclePin {
        /// CDC MMWR table digest not recorded: only source-labelled MMWR weeks are
        /// accepted; any computed week refuses `FDCARE-REF-109`.
        Absent,
        /// Pinned CDC MMWR table digest recorded and verified against the embedded oracle.
        Pinned {
            table_file_digest: Digest32,
            global_row_digest: Digest32,
            source_doc_digest: Digest32,
            min_year: i16,
            max_year: i16,
        },
    }

    /// One explicit fixture row from `data/time/mmwr_oracle_2000_2030.toml`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct MmwrFixtureRow {
        pub date: CivilDate,
        pub mmwr: MmwrWeek,
        pub week_start: CivilDate,
        pub week_end: CivilDate,
        pub sun0_dow: u8,
    }

    /// One MMWR-year summary row from `data/time/mmwr_oracle_2000_2030.toml`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct MmwrYearRow {
        pub year: i16,
        pub week1_start: CivilDate,
        pub last_week_end: CivilDate,
        pub weeks: u8,
    }

    /// Per-calendar-year canonical BLAKE3 digest row from `data/time/mmwr_oracle_2000_2030.toml`.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct MmwrCalendarYearDigest {
        pub year: i16,
        pub days: u16,
        pub blake3: Digest32,
    }

    /// Parsed CDC MMWR oracle table (`data/time/mmwr_oracle_2000_2030.toml`).
    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct MmwrOracleTable {
        pub oracle_id: String,
        pub source_url: String,
        pub source_cas_path: String,
        pub source_doc_digest: Digest32,
        pub as_of: String,
        pub total_days: u32,
        pub global_row_digest: Digest32,
        pub table_file_digest: Digest32,
        pub fixtures: Vec<MmwrFixtureRow>,
        pub mmwr_years: Vec<MmwrYearRow>,
        pub calendar_year_digests: Vec<MmwrCalendarYearDigest>,
    }

    impl MmwrOracleTable {
        /// Return the [`MmwrOraclePin::Pinned`] handle for this parsed oracle table.
        #[must_use]
        pub fn as_pin(&self) -> MmwrOraclePin {
            let min_year = self.calendar_year_digests.first().map_or(2000, |r| r.year);
            let max_year = self.calendar_year_digests.last().map_or(2030, |r| r.year);
            MmwrOraclePin::Pinned {
                table_file_digest: self.table_file_digest,
                global_row_digest: self.global_row_digest,
                source_doc_digest: self.source_doc_digest,
                min_year,
                max_year,
            }
        }
    }

    /// Return the BLAKE3 digest of the embedded `data/time/mmwr_oracle_2000_2030.toml` bytes.
    #[must_use]
    pub fn pinned_mmwr_oracle_file_digest() -> Digest32 {
        Digest32::blake3(PINNED_MMWR_ORACLE_TOML.as_bytes())
    }

    /// Return the parsed embedded CDC MMWR oracle table (`data/time/mmwr_oracle_2000_2030.toml`).
    pub fn pinned_mmwr_oracle() -> Result<&'static MmwrOracleTable, TimeRefusal> {
        static ORACLE: OnceLock<Result<MmwrOracleTable, TimeRefusal>> = OnceLock::new();
        ORACLE
            .get_or_init(|| parse_mmwr_oracle_toml(PINNED_MMWR_ORACLE_TOML))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Return the active pinned [`MmwrOraclePin`] backed by `data/time/mmwr_oracle_2000_2030.toml`.
    pub fn pinned_mmwr_oracle_pin() -> Result<MmwrOraclePin, TimeRefusal> {
        Ok(pinned_mmwr_oracle()?.as_pin())
    }

    impl MmwrWeek {
        /// Validate and construct an [`MmwrWeek`] (`1 <= week <= weeks_in_year(year)`).
        ///
        /// Refuses `FDCARE-REF-109` (`CalendarMismatch(InvalidMmwrWeek)`) if `week` is `0`
        /// or exceeds the number of MMWR weeks (`52` or `53`) in `year`.
        pub fn new(year: i16, week: u8) -> Result<Self, TimeRefusal> {
            let max_w = Self::weeks_in_year(year)?;
            if !(1..=max_w).contains(&week) {
                return Err(TimeRefusal::CalendarMismatch {
                    zone: "NONE".to_string(),
                    local_stamp: format!("{year:04}-W{week:02}"),
                    kind: CalendarMismatchKind::InvalidMmwrWeek,
                    detail: format!(
                        "MMWR week {week} outside valid range 1..={max_w} for year {year}"
                    ),
                });
            }
            Ok(Self { year, week })
        }

        /// MMWR epidemiological year (`i16`).
        #[must_use]
        pub const fn year(self) -> i16 {
            self.year
        }

        /// MMWR week number within `self.year` (`1..=52` or `1..=53`).
        #[must_use]
        pub const fn week(self) -> u8 {
            self.week
        }

        /// Sunday start date of MMWR week 1 of `mmwr_year` (pure civil calendar, zero OS tz).
        ///
        /// CDC rule: Week 1 is the first Sunday–Saturday week with `>= 4` days in the
        /// calendar year (equivalently, if Jan 1 is Sun/Mon/Tue/Wed, that week's Sunday;
        /// if Jan 1 is Thu/Fri/Sat, the following Sunday).
        pub fn week1_start(mmwr_year: i16) -> Result<CivilDate, TimeRefusal> {
            let jan1 = CivilDate::new(mmwr_year, 1, 1)?;
            let sun0 = jan1.weekday().posix_number(); // Sun=0, Mon=1, Tue=2, Wed=3, Thu=4, Fri=5, Sat=6
            let offset_days = if sun0 <= 3 {
                -i64::from(sun0)
            } else {
                i64::from(7 - sun0)
            };
            jan1.checked_add_days(offset_days)
        }

        /// Number of MMWR weeks in `mmwr_year` (always `52` or `53`).
        pub fn weeks_in_year(mmwr_year: i16) -> Result<u8, TimeRefusal> {
            let next_year =
                mmwr_year
                    .checked_add(1)
                    .ok_or_else(|| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: format!("{mmwr_year}"),
                        kind: CalendarMismatchKind::ArithmeticOverflow,
                        detail: "MMWR year + 1 overflowed i16".to_string(),
                    })?;
            let start_curr = Self::week1_start(mmwr_year)?;
            let start_next = Self::week1_start(next_year)?;
            let days = start_next.days_since(start_curr);
            let weeks = days / 7;
            if days % 7 != 0 || (weeks != 52 && weeks != 53) {
                return Err(TimeRefusal::CalendarMismatch {
                    zone: "NONE".to_string(),
                    local_stamp: format!("{mmwr_year}"),
                    kind: CalendarMismatchKind::InvalidMmwrWeek,
                    detail: format!("unexpected MMWR year length {days} days for year {mmwr_year}"),
                });
            }
            u8::try_from(weeks).map_err(|_| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: format!("{mmwr_year}"),
                kind: CalendarMismatchKind::ArithmeticOverflow,
                detail: "MMWR weeks_in_year conversion overflow".to_string(),
            })
        }

        /// Sunday start date of this MMWR week (`self.start_date().weekday() == Weekday::Sunday`).
        pub fn start_date(self) -> Result<CivilDate, TimeRefusal> {
            let validated = Self::new(self.year, self.week)?;
            let w1 = Self::week1_start(validated.year)?;
            w1.checked_add_days(i64::from(validated.week - 1) * 7)
        }

        /// Saturday end date of this MMWR week (`self.end_date().weekday() == Weekday::Saturday`).
        pub fn end_date(self) -> Result<CivilDate, TimeRefusal> {
            self.start_date()?.checked_add_days(6)
        }

        /// Closed 7-day Sunday–Saturday [`Interval<CivilDate>`] spanned by this MMWR week.
        pub fn date_range(self) -> Result<Interval<CivilDate>, TimeRefusal> {
            let lo = self.start_date()?;
            let hi = lo.checked_add_days(6)?;
            Interval::new(lo, hi)
        }

        /// Accept a source-labelled MMWR week (e.g., from a CDC WONDER export).
        ///
        /// Admitted even when [`MmwrOraclePin::Absent`] is in force (`OPEN-TIME-1` default).
        /// Still validates week range (`1..=52` or `1..=53`), refusing `109` on invalid week.
        pub fn from_source_label(
            year: i16,
            week: u8,
            source: SourceId,
        ) -> Result<LabelledMmwrWeek, TimeRefusal> {
            let mmwr = Self::new(year, week)?;
            Ok(LabelledMmwrWeek {
                mmwr,
                origin: MmwrWeekOrigin::SourceLabelled { source },
            })
        }

        /// Compute an [`MmwrWeek`] from a [`CivilDate`] gated by an [`MmwrOraclePin`] (`OPEN-TIME-1`).
        ///
        /// - Refuses `FDCARE-REF-109` (`CalendarMismatch(MmwrOracleAbsent)`, exit `3`) when
        ///   `pin` is [`MmwrOraclePin::Absent`].
        /// - Refuses `FDCARE-REF-109` (`CalendarMismatch(MmwrOracleDigestMismatch)`, exit `3`)
        ///   when `pin` carries a digest that does not match the pinned CDC MMWR oracle table.
        pub fn from_civil_date_checked(
            date: CivilDate,
            pin: &MmwrOraclePin,
        ) -> Result<LabelledMmwrWeek, TimeRefusal> {
            let (table_file_digest, global_row_digest, source_doc_digest) = match *pin {
                MmwrOraclePin::Absent => {
                    return Err(TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: date.to_string(),
                        kind: CalendarMismatchKind::MmwrOracleAbsent,
                        detail: "MMWR oracle absent: computed weeks refuse 109 (OPEN-TIME-1; only source-labelled MMWR weeks are accepted until CDC table digest is recorded)"
                            .to_string(),
                    });
                }
                MmwrOraclePin::Pinned {
                    table_file_digest,
                    global_row_digest,
                    source_doc_digest,
                    ..
                } => (table_file_digest, global_row_digest, source_doc_digest),
            };

            let oracle = pinned_mmwr_oracle()?;
            if table_file_digest != oracle.table_file_digest
                || global_row_digest != oracle.global_row_digest
                || source_doc_digest != oracle.source_doc_digest
            {
                return Err(TimeRefusal::CalendarMismatch {
                    zone: "NONE".to_string(),
                    local_stamp: date.to_string(),
                    kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                    detail: format!(
                        "MMWR oracle pin digest mismatch (expected file={}, global={}, doc={})",
                        oracle.table_file_digest.to_hex(),
                        oracle.global_row_digest.to_hex(),
                        oracle.source_doc_digest.to_hex()
                    ),
                });
            }

            let mmwr = compute_mmwr_from_civil_date(date)?;
            Ok(LabelledMmwrWeek {
                mmwr,
                origin: MmwrWeekOrigin::Computed {
                    oracle_file_digest: table_file_digest,
                    global_row_digest,
                },
            })
        }

        /// Compute an [`MmwrWeek`] from a [`CivilDate`] using the pinned CDC MMWR oracle table.
        pub fn from_civil_date_pinned(date: CivilDate) -> Result<Self, TimeRefusal> {
            let pin = pinned_mmwr_oracle_pin()?;
            Ok(Self::from_civil_date_checked(date, &pin)?.mmwr)
        }

        /// Attempt to aggregate an [`MmwrWeek`] into a calendar month.
        ///
        /// **Always refuses `FDCARE-REF-102` (`SupportMismatch`, exit `3`)** because
        /// `MmwrWeek -> Month` is `"Never"` in the support lattice (§8.5, §9.4).
        pub fn aggregate_to_month(
            self,
            target_year: i16,
            target_month: u8,
        ) -> Result<Interval<CivilDate>, TimeRefusal> {
            Err(TimeRefusal::SupportMismatch {
                left: format!("MmwrWeek({self})"),
                right: format!("CalendarMonth({target_year:04}-{target_month:02})"),
                detail: "MMWR weeks never aggregate to calendar months; MmwrWeek -> Month is Never in the support lattice"
                    .to_string(),
            })
        }
    }

    impl fmt::Display for MmwrWeek {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{:04}-W{:02}", self.year, self.week)
        }
    }

    /// Pure civil-calendar MMWR conversion (private: external callers must pass through
    /// [`MmwrWeek::from_civil_date_checked`] or [`MmwrWeek::from_civil_date_pinned`] so
    /// `OPEN-TIME-1` cannot be bypassed).
    fn compute_mmwr_from_civil_date(date: CivilDate) -> Result<MmwrWeek, TimeRefusal> {
        let cal_year = date.year();
        let next_year = cal_year
            .checked_add(1)
            .ok_or_else(|| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: date.to_string(),
                kind: CalendarMismatchKind::ArithmeticOverflow,
                detail: "MMWR next calendar year overflow".to_string(),
            })?;
        let prev_year = cal_year
            .checked_sub(1)
            .ok_or_else(|| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: date.to_string(),
                kind: CalendarMismatchKind::ArithmeticOverflow,
                detail: "MMWR previous calendar year underflow".to_string(),
            })?;

        let w1_next = MmwrWeek::week1_start(next_year)?;
        let w1_curr = MmwrWeek::week1_start(cal_year)?;

        let (mmwr_year, w1) = if date >= w1_next {
            (next_year, w1_next)
        } else if date < w1_curr {
            (prev_year, MmwrWeek::week1_start(prev_year)?)
        } else {
            (cal_year, w1_curr)
        };

        let delta_days = date.days_since(w1);
        let week_num =
            u8::try_from(delta_days / 7 + 1).map_err(|_| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: date.to_string(),
                kind: CalendarMismatchKind::InvalidMmwrWeek,
                detail: format!("computed MMWR week out of u8 range for {date}"),
            })?;
        MmwrWeek::new(mmwr_year, week_num)
    }

    fn parse_iso_date(raw: &str) -> Result<CivilDate, TimeRefusal> {
        let parts: Vec<&str> = raw.trim().split('-').collect();
        if parts.len() != 3 {
            return Err(TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: raw.to_string(),
                kind: CalendarMismatchKind::InvalidDate,
                detail: "expected YYYY-MM-DD in MMWR oracle".to_string(),
            });
        }
        let y: i16 = parts[0]
            .parse()
            .map_err(|_| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: raw.to_string(),
                kind: CalendarMismatchKind::InvalidDate,
                detail: "invalid year in MMWR oracle date".to_string(),
            })?;
        let m: u8 = parts[1]
            .parse()
            .map_err(|_| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: raw.to_string(),
                kind: CalendarMismatchKind::InvalidDate,
                detail: "invalid month in MMWR oracle date".to_string(),
            })?;
        let d: u8 = parts[2]
            .parse()
            .map_err(|_| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: raw.to_string(),
                kind: CalendarMismatchKind::InvalidDate,
                detail: "invalid day in MMWR oracle date".to_string(),
            })?;
        CivilDate::new(y, m, d)
    }

    /// Parse a pinned CDC MMWR oracle TOML table (`data/time/mmwr_oracle_2000_2030.toml`).
    pub fn parse_mmwr_oracle_toml(raw: &str) -> Result<MmwrOracleTable, TimeRefusal> {
        let table_file_digest = Digest32::blake3(raw.as_bytes());
        let doc = parse_toml(raw).map_err(|e| TimeRefusal::CalendarMismatch {
            zone: "NONE".to_string(),
            local_stamp: "mmwr_oracle".to_string(),
            kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
            detail: format!("failed to parse MMWR oracle TOML: {e}"),
        })?;
        let meta = doc
            .get("meta")
            .and_then(TomlValue::as_table)
            .ok_or_else(|| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: "mmwr_oracle".to_string(),
                kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                detail: "MMWR oracle missing [meta] table".to_string(),
            })?;

        let meta_str = |key: &str| -> Result<String, TimeRefusal> {
            meta.get(key)
                .and_then(TomlValue::as_str)
                .map(str::to_owned)
                .ok_or_else(|| TimeRefusal::CalendarMismatch {
                    zone: "NONE".to_string(),
                    local_stamp: key.to_string(),
                    kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                    detail: format!("MMWR oracle [meta] missing '{key}'"),
                })
        };

        let oracle_id = meta_str("oracle_id")?;
        let source_url = meta_str("source_url")?;
        let source_cas_path = meta_str("source_cas_path")?;
        let as_of = meta_str("as_of")?;
        let source_doc_digest =
            Digest32::from_hex(&meta_str("source_doc_blake3")?).map_err(|e| {
                TimeRefusal::CalendarMismatch {
                    zone: "NONE".to_string(),
                    local_stamp: "source_doc_blake3".to_string(),
                    kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                    detail: format!("invalid source_doc_blake3: {e}"),
                }
            })?;
        let global_row_digest = Digest32::from_hex(&meta_str("global_blake3")?).map_err(|e| {
            TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: "global_blake3".to_string(),
                kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                detail: format!("invalid global_blake3: {e}"),
            }
        })?;
        let total_days = meta
            .get("total_days")
            .and_then(TomlValue::as_i128)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| TimeRefusal::CalendarMismatch {
                zone: "NONE".to_string(),
                local_stamp: "total_days".to_string(),
                kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                detail: "MMWR oracle [meta] missing valid integer total_days".to_string(),
            })?;

        let mut fixtures = Vec::new();
        if let Some(arr) = doc.get("fixture").and_then(TomlValue::as_array) {
            for item in arr {
                let Some(tbl) = item.as_table() else {
                    continue;
                };
                let date_str = tbl.get("date").and_then(TomlValue::as_str).unwrap_or("");
                let ws_str = tbl
                    .get("week_start")
                    .and_then(TomlValue::as_str)
                    .unwrap_or("");
                let we_str = tbl
                    .get("week_end")
                    .and_then(TomlValue::as_str)
                    .unwrap_or("");
                let my = tbl
                    .get("mmwr_year")
                    .and_then(TomlValue::as_i128)
                    .and_then(|v| i16::try_from(v).ok())
                    .ok_or_else(|| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: date_str.to_string(),
                        kind: CalendarMismatchKind::InvalidMmwrWeek,
                        detail: "fixture missing mmwr_year".to_string(),
                    })?;
                let mw = tbl
                    .get("mmwr_week")
                    .and_then(TomlValue::as_i128)
                    .and_then(|v| u8::try_from(v).ok())
                    .ok_or_else(|| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: date_str.to_string(),
                        kind: CalendarMismatchKind::InvalidMmwrWeek,
                        detail: "fixture missing mmwr_week".to_string(),
                    })?;
                let sun0_dow = tbl
                    .get("sun0_dow")
                    .and_then(TomlValue::as_i128)
                    .and_then(|v| u8::try_from(v).ok())
                    .unwrap_or(0);
                fixtures.push(MmwrFixtureRow {
                    date: parse_iso_date(date_str)?,
                    mmwr: MmwrWeek::new(my, mw)?,
                    week_start: parse_iso_date(ws_str)?,
                    week_end: parse_iso_date(we_str)?,
                    sun0_dow,
                });
            }
        }

        let mut mmwr_years = Vec::new();
        if let Some(arr) = doc.get("mmwr_year").and_then(TomlValue::as_array) {
            for item in arr {
                let Some(tbl) = item.as_table() else {
                    continue;
                };
                let year = tbl
                    .get("year")
                    .and_then(TomlValue::as_i128)
                    .and_then(|v| i16::try_from(v).ok())
                    .ok_or_else(|| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: "mmwr_year".to_string(),
                        kind: CalendarMismatchKind::InvalidMmwrWeek,
                        detail: "mmwr_year missing year".to_string(),
                    })?;
                let w1_str = tbl
                    .get("week1_start")
                    .and_then(TomlValue::as_str)
                    .unwrap_or("");
                let end_str = tbl
                    .get("last_week_end")
                    .and_then(TomlValue::as_str)
                    .unwrap_or("");
                let weeks = tbl
                    .get("weeks")
                    .and_then(TomlValue::as_i128)
                    .and_then(|v| u8::try_from(v).ok())
                    .ok_or_else(|| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: format!("{year}"),
                        kind: CalendarMismatchKind::InvalidMmwrWeek,
                        detail: "mmwr_year missing weeks".to_string(),
                    })?;
                mmwr_years.push(MmwrYearRow {
                    year,
                    week1_start: parse_iso_date(w1_str)?,
                    last_week_end: parse_iso_date(end_str)?,
                    weeks,
                });
            }
        }

        let mut calendar_year_digests = Vec::new();
        if let Some(arr) = doc
            .get("calendar_year_digest")
            .and_then(TomlValue::as_array)
        {
            for item in arr {
                let Some(tbl) = item.as_table() else {
                    continue;
                };
                let year = tbl
                    .get("year")
                    .and_then(TomlValue::as_i128)
                    .and_then(|v| i16::try_from(v).ok())
                    .ok_or_else(|| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: "calendar_year_digest".to_string(),
                        kind: CalendarMismatchKind::InvalidMmwrWeek,
                        detail: "calendar_year_digest missing year".to_string(),
                    })?;
                let days = tbl
                    .get("days")
                    .and_then(TomlValue::as_i128)
                    .and_then(|v| u16::try_from(v).ok())
                    .ok_or_else(|| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: format!("{year}"),
                        kind: CalendarMismatchKind::InvalidMmwrWeek,
                        detail: "calendar_year_digest missing days".to_string(),
                    })?;
                let b3_hex = tbl.get("blake3").and_then(TomlValue::as_str).unwrap_or("");
                let blake3 =
                    Digest32::from_hex(b3_hex).map_err(|e| TimeRefusal::CalendarMismatch {
                        zone: "NONE".to_string(),
                        local_stamp: format!("{year}"),
                        kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                        detail: format!("invalid blake3 for year {year}: {e}"),
                    })?;
                calendar_year_digests.push(MmwrCalendarYearDigest { year, days, blake3 });
            }
        }

        Ok(MmwrOracleTable {
            oracle_id,
            source_url,
            source_cas_path,
            source_doc_digest,
            as_of,
            total_days,
            global_row_digest,
            table_file_digest,
            fixtures,
            mmwr_years,
            calendar_year_digests,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::super::Weekday;
        use super::*;
        use crate::lift::hash::Blake3;
        use crate::units::{EntitySupport, SpatialSupport, SupportDescriptor, TemporalSupport};

        #[test]
        fn mmwr_plan_fixtures_2025_and_2026_exact() {
            // 2024-12-29 opens MMWR 2025, which has 53 weeks.
            assert_eq!(
                MmwrWeek::week1_start(2025).expect("2025 week1"),
                CivilDate::new(2024, 12, 29).expect("date")
            );
            assert_eq!(MmwrWeek::weeks_in_year(2025).expect("2025 weeks"), 53);
            let w_open =
                MmwrWeek::from_civil_date_pinned(CivilDate::new(2024, 12, 29).expect("date"))
                    .expect("mmwr");
            assert_eq!(w_open, MmwrWeek::new(2025, 1).expect("2025-W01"));
            assert_eq!(
                w_open.start_date().expect("start").weekday(),
                Weekday::Sunday
            );
            assert_eq!(w_open.end_date().expect("end").weekday(), Weekday::Saturday);
            assert_eq!(
                w_open.end_date().expect("end"),
                CivilDate::new(2025, 1, 4).expect("date")
            );

            // 2026-01-02 falls in 2025 week 53.
            let w_jan2 =
                MmwrWeek::from_civil_date_pinned(CivilDate::new(2026, 1, 2).expect("date"))
                    .expect("mmwr");
            assert_eq!(w_jan2, MmwrWeek::new(2025, 53).expect("2025-W53"));
            assert_eq!(
                w_jan2.start_date().expect("start"),
                CivilDate::new(2025, 12, 28).expect("date")
            );
            assert_eq!(
                w_jan2.end_date().expect("end"),
                CivilDate::new(2026, 1, 3).expect("date")
            );

            // MMWR 2026 opens 2026-01-04 and has 52 weeks.
            assert_eq!(
                MmwrWeek::week1_start(2026).expect("2026 week1"),
                CivilDate::new(2026, 1, 4).expect("date")
            );
            assert_eq!(MmwrWeek::weeks_in_year(2026).expect("2026 weeks"), 52);
            assert!(MmwrWeek::new(2026, 53).is_err());
            let w_2026 =
                MmwrWeek::from_civil_date_pinned(CivilDate::new(2026, 1, 4).expect("date"))
                    .expect("mmwr");
            assert_eq!(w_2026, MmwrWeek::new(2026, 1).expect("2026-W01"));
        }

        #[test]
        fn mmwr_computed_refuses_109_when_oracle_absent_and_source_label_accepted() {
            let d = CivilDate::new(2025, 1, 1).expect("date");
            // OPEN-TIME-1 open (oracle absent): computed week refuses 109.
            let err = MmwrWeek::from_civil_date_checked(d, &MmwrOraclePin::Absent)
                .expect_err("absent MMWR oracle must refuse 109");
            assert_eq!(err.code(), 109);
            assert_eq!(err.exit_code(), 3);
            assert!(
                matches!(
                    err,
                    TimeRefusal::CalendarMismatch {
                        kind: CalendarMismatchKind::MmwrOracleAbsent,
                        ..
                    }
                ),
                "expected MmwrOracleAbsent, got {err:?}"
            );

            // Source-labelled MMWR week is STILL accepted without an oracle!
            let src = SourceId::mint("cdc-wonder-provisional").expect("source");
            let labelled =
                MmwrWeek::from_source_label(2025, 53, src.clone()).expect("source-labelled");
            assert_eq!(labelled.mmwr, MmwrWeek::new(2025, 53).expect("2025-W53"));
            assert_eq!(
                labelled.origin,
                MmwrWeekOrigin::SourceLabelled { source: src }
            );

            // Tampered oracle digest refuses 109 (MmwrOracleDigestMismatch).
            let bad_pin = MmwrOraclePin::Pinned {
                table_file_digest: Digest32::blake3(b"tampered-mmwr-table"),
                global_row_digest: Digest32::blake3(b"tampered-global"),
                source_doc_digest: Digest32::blake3(b"tampered-doc"),
                min_year: 2000,
                max_year: 2030,
            };
            let err_bad = MmwrWeek::from_civil_date_checked(d, &bad_pin)
                .expect_err("tampered oracle pin must refuse 109");
            assert_eq!(err_bad.code(), 109);
            assert!(matches!(
                err_bad,
                TimeRefusal::CalendarMismatch {
                    kind: CalendarMismatchKind::MmwrOracleDigestMismatch,
                    ..
                }
            ));
        }

        #[test]
        fn mmwr_to_month_refuses_102_support_mismatch() {
            let w = MmwrWeek::new(2025, 1).expect("2025-W01");
            let err = w
                .aggregate_to_month(2025, 1)
                .expect_err("MmwrWeek -> Month must refuse 102");
            assert_eq!(err.code(), 102);
            assert_eq!(err.exit_code(), 3);
            assert!(matches!(err, TimeRefusal::SupportMismatch { .. }));

            // Also verify support descriptor lattice refuses 102.
            let sup_w = SupportDescriptor {
                spatial: SpatialSupport::State("TX".to_string()),
                entity: EntitySupport::Company("US".to_string()),
                temporal: TemporalSupport::MmwrWeek {
                    year: w.year(),
                    week: w.week(),
                },
            };
            let sup_m = SupportDescriptor {
                spatial: SpatialSupport::State("TX".to_string()),
                entity: EntitySupport::Company("US".to_string()),
                temporal: TemporalSupport::CalendarMonth {
                    year: 2025,
                    month: 1,
                },
            };
            let u_err = sup_w
                .check_compatible(&sup_m)
                .expect_err("support lattice must refuse MmwrWeek -> Month");
            assert_eq!(u_err.code(), 102);
            assert_eq!(u_err.exit_code(), 3);
        }

        #[test]
        fn mmwr_2000_through_2030_matches_pinned_cdc_oracle_all_11323_days() {
            let oracle = pinned_mmwr_oracle().expect("parse pinned MMWR oracle");
            assert_eq!(oracle.total_days, 11_323);
            assert_eq!(oracle.mmwr_years.len(), 31);
            assert_eq!(oracle.calendar_year_digests.len(), 31);

            for fix in &oracle.fixtures {
                let got = MmwrWeek::from_civil_date_pinned(fix.date).expect("pinned mmwr");
                assert_eq!(got, fix.mmwr, "fixture mismatch on {}", fix.date);
                assert_eq!(got.start_date().expect("start"), fix.week_start);
                assert_eq!(got.end_date().expect("end"), fix.week_end);
                assert_eq!(fix.date.weekday().posix_number(), fix.sun0_dow);
            }

            for yr in &oracle.mmwr_years {
                assert_eq!(MmwrWeek::week1_start(yr.year).expect("w1"), yr.week1_start);
                assert_eq!(MmwrWeek::weeks_in_year(yr.year).expect("wks"), yr.weeks);
                let last_w = MmwrWeek::new(yr.year, yr.weeks).expect("last week");
                assert_eq!(last_w.end_date().expect("end"), yr.last_week_end);
            }

            let mut global_hasher = Blake3::new();
            let mut total_days = 0u32;
            for cal_row in &oracle.calendar_year_digests {
                let mut year_hasher = Blake3::new();
                let mut d = CivilDate::new(cal_row.year, 1, 1).expect("jan 1");
                let end = CivilDate::new(cal_row.year, 12, 31).expect("dec 31");
                let mut day_count = 0u16;
                while d <= end {
                    let mw = MmwrWeek::from_civil_date_pinned(d).expect("mmwr");
                    let ws = mw.start_date().expect("start");
                    let we = mw.end_date().expect("end");
                    let line = format!(
                        "{d},{},{},{ws},{we},{}\n",
                        mw.year(),
                        mw.week(),
                        d.weekday().posix_number()
                    );
                    year_hasher.update(line.as_bytes());
                    global_hasher.update(line.as_bytes());
                    day_count += 1;
                    total_days += 1;
                    d = d.checked_add_days(1).expect("next day");
                }
                assert_eq!(
                    day_count, cal_row.days,
                    "day count mismatch in {}",
                    cal_row.year
                );
                let year_digest = Digest32::from_bytes(year_hasher.finalize().0);
                assert_eq!(
                    year_digest, cal_row.blake3,
                    "MMWR oracle digest mismatch in calendar year {}",
                    cal_row.year
                );
            }
            assert_eq!(total_days, oracle.total_days);
            let global_digest = Digest32::from_bytes(global_hasher.finalize().0);
            assert_eq!(global_digest, oracle.global_row_digest);
        }

        #[test]
        fn mmwr_year_boundary_and_sunday_saturday_properties() {
            let mut d = CivilDate::new(2000, 1, 1).expect("start");
            let end = CivilDate::new(2030, 12, 31).expect("end");
            let mut prev = MmwrWeek::from_civil_date_pinned(d).expect("first");
            let mut prev_dow = d.weekday().posix_number();

            while d <= end {
                let cur = MmwrWeek::from_civil_date_pinned(d).expect("mmwr");
                let range = cur.date_range().expect("range");
                assert_eq!(range.lo().weekday(), Weekday::Sunday);
                assert_eq!(range.hi().weekday(), Weekday::Saturday);
                assert_eq!(range.hi().days_since(*range.lo()), 6);
                assert!(range.contains(&d));
                assert_eq!(
                    MmwrWeek::from_civil_date_pinned(*range.lo()).expect("lo"),
                    cur
                );
                assert_eq!(
                    MmwrWeek::from_civil_date_pinned(*range.hi()).expect("hi"),
                    cur
                );

                let dow = d.weekday().posix_number();
                if d > CivilDate::new(2000, 1, 1).expect("start") {
                    if dow == 0 {
                        // Sunday always advances to the exact next MMWR week (or next year week 1).
                        assert_eq!(prev_dow, 6);
                        let expected_next =
                            if prev.week() < MmwrWeek::weeks_in_year(prev.year()).expect("wks") {
                                MmwrWeek::new(prev.year(), prev.week() + 1).expect("next week")
                            } else {
                                MmwrWeek::new(prev.year() + 1, 1).expect("next year w1")
                            };
                        assert_eq!(cur, expected_next, "Sunday transition mismatch on {d}");
                    } else {
                        assert_eq!(cur, prev, "non-Sunday day {d} must stay in same MMWR week");
                    }
                }
                prev = cur;
                prev_dow = dow;
                d = d.checked_add_days(1).expect("next day");
            }
        }
    }
}

pub use mmwr::{
    LabelledMmwrWeek, MmwrCalendarYearDigest, MmwrFixtureRow, MmwrOraclePin, MmwrOracleTable,
    MmwrWeek, MmwrWeekOrigin, MmwrYearRow, PINNED_MMWR_ORACLE_TOML, parse_mmwr_oracle_toml,
    pinned_mmwr_oracle, pinned_mmwr_oracle_file_digest, pinned_mmwr_oracle_pin,
};

// ============================================================================
// Unit Tests (`unit:fdcare-core::time`)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lift::hash::Blake3;
    use std::path::Path;

    fn ed(slug: &str) -> EditionId {
        EditionId::mint(slug).expect("valid edition id")
    }

    fn src(slug: &str) -> SourceId {
        SourceId::mint(slug).expect("valid source id")
    }

    fn vint(slug: &str) -> VintageRef {
        VintageRef::mint(slug).expect("valid vintage ref")
    }

    fn chicago() -> ZoneRef {
        ZoneRef::new("America/Chicago").expect("America/Chicago pinned")
    }

    fn cdt(y: i16, m: u8, d: u8, h: u8, min: u8, s: u8, zone: &ZoneRef) -> DcInstant {
        CivilDateTime::new(
            CivilDate::new(y, m, d).expect("valid date"),
            CivilTime::new(h, min, s).expect("valid time"),
            zone.clone(),
        )
        .to_instant()
        .expect("unique local time")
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

    /// Deterministic SplitMix64 PRNG for repeatable property tests (zero external deps).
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
    fn spring_gap_24h_limit_and_48h_wait_both_readings_and_adr_time_03_extremes() {
        let z = chicago();
        // Custody begins 2027-03-13 22:00 America/Chicago (CST, UTC-6); DST starts 2027-03-14 02:00.
        let start = cdt(2027, 3, 13, 22, 0, 0, &z);
        let wall_24 = cdt(2027, 3, 14, 22, 0, 0, &z);
        let elapsed_24 = cdt(2027, 3, 14, 23, 0, 0, &z);
        assert_eq!(
            wall_24.try_diff(start).unwrap(),
            Duration::from_hours(23).unwrap()
        );
        assert_eq!(
            elapsed_24.try_diff(start).unwrap(),
            Duration::from_hours(24).unwrap()
        );

        // Open reading: 24h Limit binds at EARLIER = 22:00 CDT (WallClock, 23 elapsed hours).
        let limit_open = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: Vec::new(),
            },
            ed("US-TX-2027"),
            z.clone(),
            None,
        );
        let ev = limit_open
            .evaluate(&ClockEvidence::point(start, wall_24))
            .unwrap();
        assert_eq!(ev.deadlines.elapsed, Some(elapsed_24));
        assert_eq!(ev.deadlines.wall_clock, Some(wall_24));
        assert_eq!(ev.deadlines.binding, wall_24);
        assert_eq!(ev.deadlines.binding_reading, Reading::WallClock);
        // No cutoff registered -> exact boundary is Indeterminate.
        assert_eq!(
            ev.outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::MissingCutoffComparator)
        );

        // Explicit Elapsed reading -> 23:00 CDT.
        let limit_elapsed = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: Vec::new(),
            },
            ed("US-TX-2027"),
            z.clone(),
            Some(Reading::Elapsed),
        );
        let d_el = limit_elapsed
            .compute_deadlines(&ClockEvidence::point(start, wall_24))
            .unwrap();
        assert_eq!(d_el.binding, elapsed_24);
        assert_eq!(d_el.binding_reading, Reading::Elapsed);

        // Explicit WallClock reading -> 22:00 CDT.
        let limit_wall = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: Vec::new(),
            },
            ed("US-TX-2027"),
            z.clone(),
            Some(Reading::WallClock),
        );
        let d_wl = limit_wall
            .compute_deadlines(&ClockEvidence::point(start, wall_24))
            .unwrap();
        assert_eq!(d_wl.binding, wall_24);
        assert_eq!(d_wl.binding_reading, Reading::WallClock);

        // 48h MinimumWait: WallClock = 2027-03-15 22:00 CDT, Elapsed = 2027-03-15 23:00 CDT.
        // Open reading binds at LATER = 23:00 CDT on 2027-03-15 (Elapsed).
        let wall_48 = cdt(2027, 3, 15, 22, 0, 0, &z);
        let elapsed_48 = cdt(2027, 3, 15, 23, 0, 0, &z);
        let wait_open = LegalClock::tx_cremation_wait_48h(ed("US-TX-716-004")).unwrap();
        let d_wait = wait_open
            .compute_deadlines(&ClockEvidence::point(start, wall_48))
            .unwrap();
        assert_eq!(d_wait.wall_clock, Some(wall_48));
        assert_eq!(d_wait.elapsed, Some(elapsed_48));
        assert_eq!(d_wait.binding, elapsed_48);
        assert_eq!(d_wait.binding_reading, Reading::Elapsed);

        // ADR-TIME-03 anchor extremes: plausible window [start - 1h, start + 1h].
        let earliest = start
            .try_sub_duration(Duration::from_hours(1).unwrap())
            .unwrap();
        let latest = start
            .try_add_duration(Duration::from_hours(1).unwrap())
            .unwrap();
        let mut window_ev = ClockEvidence::point(start, elapsed_48);
        window_ev.anchor_window = Interval::new(earliest, latest).unwrap();

        let lim_ext = limit_open.compute_deadlines(&window_ev).unwrap();
        assert_eq!(lim_ext.anchor_used, earliest);
        assert_eq!(lim_ext.binding, cdt(2027, 3, 14, 21, 0, 0, &z));

        let wait_ext = wait_open.compute_deadlines(&window_ev).unwrap();
        assert_eq!(wait_ext.anchor_used, latest);
        assert_eq!(wait_ext.binding, cdt(2027, 3, 16, 0, 0, 0, &z));
    }

    #[test]
    fn spring_gap_0230_refuses_109_never_normalized() {
        let z = chicago();
        let gap_stamp = CivilDateTime::new(
            CivilDate::new(2027, 3, 14).unwrap(),
            CivilTime::new(2, 30, 0).unwrap(),
            z,
        );
        let err = gap_stamp
            .to_instant()
            .expect_err("02:30 in spring gap must refuse");
        assert_eq!(err.code(), 109);
        assert_eq!(err.exit_code(), 3);
        assert_eq!(err.name(), "CalendarMismatch");
        assert!(matches!(
            err,
            TimeRefusal::CalendarMismatch {
                kind: CalendarMismatchKind::NonexistentGap,
                ..
            }
        ));
        // Even with an explicit offset, a nonexistent gap stamp refuses 109.
        let err_off = gap_stamp
            .to_instant_with_offset(UtcOffset::from_hours_minutes(-6, 0).unwrap())
            .expect_err("gap with offset still nonexistent");
        assert_eq!(err_off.code(), 109);
    }

    #[test]
    fn fall_fold_24h_limit_and_48h_wait_both_readings_and_adr_time_03_extremes() {
        let z = chicago();
        // Custody begins 2027-11-06 22:00 CDT (UTC-5); standard time resumes 2027-11-07 02:00.
        let start = cdt(2027, 11, 6, 22, 0, 0, &z);
        let elapsed_24 = cdt(2027, 11, 7, 21, 0, 0, &z);
        let wall_24 = cdt(2027, 11, 7, 22, 0, 0, &z);
        assert_eq!(
            elapsed_24.try_diff(start).unwrap(),
            Duration::from_hours(24).unwrap()
        );
        assert_eq!(
            wall_24.try_diff(start).unwrap(),
            Duration::from_hours(25).unwrap()
        );

        // 24h Limit binds at EARLIER = 21:00 CST (Elapsed, 24 elapsed hours).
        let limit_open = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: Vec::new(),
            },
            ed("US-TX-2027"),
            z.clone(),
            None,
        );
        let d_lim = limit_open
            .compute_deadlines(&ClockEvidence::point(start, elapsed_24))
            .unwrap();
        assert_eq!(d_lim.elapsed, Some(elapsed_24));
        assert_eq!(d_lim.wall_clock, Some(wall_24));
        assert_eq!(d_lim.binding, elapsed_24);
        assert_eq!(d_lim.binding_reading, Reading::Elapsed);

        // 48h MinimumWait binds at LATER = 22:00 CST on 2027-11-08 (WallClock, 49 elapsed hours).
        let elapsed_48 = cdt(2027, 11, 8, 21, 0, 0, &z);
        let wall_48 = cdt(2027, 11, 8, 22, 0, 0, &z);
        let wait_open = LegalClock::tx_cremation_wait_48h(ed("US-TX-716-004")).unwrap();
        let d_wait = wait_open
            .compute_deadlines(&ClockEvidence::point(start, elapsed_48))
            .unwrap();
        assert_eq!(d_wait.elapsed, Some(elapsed_48));
        assert_eq!(d_wait.wall_clock, Some(wall_48));
        assert_eq!(d_wait.binding, wall_48);
        assert_eq!(d_wait.binding_reading, Reading::WallClock);

        // ADR-TIME-03 anchor extremes: plausible window [start - 30m, start + 30m].
        let earliest = start
            .try_sub_duration(Duration::from_minutes(30).unwrap())
            .unwrap();
        let latest = start
            .try_add_duration(Duration::from_minutes(30).unwrap())
            .unwrap();
        let mut window_ev = ClockEvidence::point(start, wall_48);
        window_ev.anchor_window = Interval::new(earliest, latest).unwrap();

        let lim_ext = limit_open.compute_deadlines(&window_ev).unwrap();
        assert_eq!(lim_ext.anchor_used, earliest);
        assert_eq!(lim_ext.binding, cdt(2027, 11, 7, 20, 30, 0, &z));

        let wait_ext = wait_open.compute_deadlines(&window_ev).unwrap();
        assert_eq!(wait_ext.anchor_used, latest);
        assert_eq!(wait_ext.binding, cdt(2027, 11, 8, 22, 30, 0, &z));
    }

    #[test]
    fn fall_fold_0130_without_offset_refuses_109_and_explicit_offset_disambiguates() {
        let z = chicago();
        let fold_stamp = CivilDateTime::new(
            CivilDate::new(2027, 11, 7).unwrap(),
            CivilTime::new(1, 30, 0).unwrap(),
            z,
        );
        let err = fold_stamp
            .to_instant()
            .expect_err("01:30 in fall fold without offset must refuse");
        assert_eq!(err.code(), 109);
        assert_eq!(err.exit_code(), 3);
        assert!(matches!(
            err,
            TimeRefusal::CalendarMismatch {
                kind: CalendarMismatchKind::AmbiguousFoldWithoutOffset,
                ..
            }
        ));

        let t_cdt = fold_stamp
            .to_instant_with_offset(UtcOffset::from_hours_minutes(-5, 0).unwrap())
            .expect("CDT offset valid");
        let t_cst = fold_stamp
            .to_instant_with_offset(UtcOffset::from_hours_minutes(-6, 0).unwrap())
            .expect("CST offset valid");
        assert_eq!(
            t_cst.try_diff(t_cdt).unwrap(),
            Duration::from_hours(1).unwrap()
        );

        // Bogus offset (-4h) refuses 109.
        let bad = fold_stamp
            .to_instant_with_offset(UtcOffset::from_hours_minutes(-4, 0).unwrap())
            .expect_err("wrong offset must refuse");
        assert_eq!(bad.code(), 109);
    }

    #[test]
    fn inclusive_cutoff_comparator_and_indeterminate_without_one() {
        let z = ZoneRef::utc();
        let start = DcInstant::from_secs(1_700_000_000).unwrap();
        let deadline = start
            .try_add_duration(Duration::from_hours(24).unwrap())
            .unwrap();
        let ev = ClockEvidence::point(start, deadline);

        // Limit at exact deadline instant
        let lim_none = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: Vec::new(),
            },
            ed("ED-1"),
            z.clone(),
            Some(Reading::Elapsed),
        );
        assert_eq!(
            lim_none.evaluate(&ev).unwrap().outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::MissingCutoffComparator)
        );
        assert_eq!(
            lim_none
                .clone()
                .with_cutoff(CutoffComparator::LessOrEqual)
                .evaluate(&ev)
                .unwrap()
                .outcome,
            ClockOutcome::Satisfied
        );
        assert_eq!(
            lim_none
                .with_cutoff(CutoffComparator::StrictLess)
                .evaluate(&ev)
                .unwrap()
                .outcome,
            ClockOutcome::Violated
        );

        // MinimumWait at exact deadline instant
        let wait_none = LegalClock::new(
            ClockRule::MinimumWait {
                from: EventKind::DeathOccurred,
                min: Duration::from_hours(24).unwrap(),
            },
            ed("ED-1"),
            z,
            Some(Reading::Elapsed),
        );
        assert_eq!(
            wait_none.evaluate(&ev).unwrap().outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::MissingCutoffComparator)
        );
        assert_eq!(
            wait_none
                .clone()
                .with_cutoff(CutoffComparator::LessOrEqual)
                .evaluate(&ev)
                .unwrap()
                .outcome,
            ClockOutcome::Satisfied
        );
        assert_eq!(
            wait_none
                .with_cutoff(CutoffComparator::StrictLess)
                .evaluate(&ev)
                .unwrap()
                .outcome,
            ClockOutcome::Violated
        );
    }

    #[test]
    fn fail_closed_sub_microsecond_rounding_direction() {
        // Positive fractional nanos: registration rounds UP, availability rounds DOWN.
        let reg_pos = DcInstant::from_nanos_fail_closed(
            1_000_001,
            TimestampRoundingRole::RegistrationOrWitness,
        )
        .unwrap();
        let avail_pos =
            DcInstant::from_nanos_fail_closed(1_000_999, TimestampRoundingRole::Availability)
                .unwrap();
        assert_eq!(reg_pos.as_micros(), 1_001);
        assert_eq!(avail_pos.as_micros(), 1_000);
        // Fail-closed invariant: reg was 1_000_001 ns < avail 1_000_999 ns (within same µs),
        // yet after rounding reg (1001 µs) > avail (1000 µs) so sub-µs noise cannot pass a gate.
        assert!(reg_pos > avail_pos);

        // Exact microsecond boundaries do not shift.
        assert_eq!(
            DcInstant::from_nanos_fail_closed(5_000, TimestampRoundingRole::RegistrationOrWitness)
                .unwrap()
                .as_micros(),
            5
        );
        assert_eq!(
            DcInstant::from_nanos_fail_closed(5_000, TimestampRoundingRole::Availability)
                .unwrap()
                .as_micros(),
            5
        );

        // Negative pre-1970 timestamps respect ceil vs floor strictly.
        assert_eq!(
            DcInstant::from_nanos_fail_closed(-1, TimestampRoundingRole::RegistrationOrWitness)
                .unwrap()
                .as_micros(),
            0
        );
        assert_eq!(
            DcInstant::from_nanos_fail_closed(-1, TimestampRoundingRole::Availability)
                .unwrap()
                .as_micros(),
            -1
        );
        assert_eq!(
            DcInstant::from_nanos_fail_closed(-1_001, TimestampRoundingRole::RegistrationOrWitness)
                .unwrap()
                .as_micros(),
            -1
        );
        assert_eq!(
            DcInstant::from_nanos_fail_closed(-1_001, TimestampRoundingRole::Availability)
                .unwrap()
                .as_micros(),
            -2
        );
    }

    #[test]
    fn checked_arithmetic_overflow_refuses_never_wraps() {
        let max = DcInstant::from_micros(i64::MAX);
        assert!(max.checked_add_micros(1).is_none());
        assert_eq!(max.try_add_micros(1).unwrap_err().code(), 109);

        let min = DcInstant::from_micros(i64::MIN);
        assert_eq!(min.try_diff(max).unwrap_err().code(), 109);
        assert_eq!(DcInstant::from_secs(i64::MAX).unwrap_err().code(), 109);
        assert_eq!(Duration::from_days(i64::MAX).unwrap_err().code(), 109);
        assert_eq!(
            Duration::from_micros(i64::MAX)
                .try_add(Duration::from_micros(1))
                .unwrap_err()
                .code(),
            109
        );

        let huge = YearFraction::from_raw(i128::MAX, 1).unwrap();
        assert_eq!(huge.to_common_numerator().unwrap_err().code(), 109);
    }

    #[test]
    fn civil_date_1900_2200_matches_pinned_po_time_1_oracle_zero_mismatches() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let oracle_raw =
            std::fs::read_to_string(root.join("data/time/po_time_1_oracle_1900_2200.toml"))
                .expect("read PO-TIME-1 oracle");
        let doc = parse_toml(&oracle_raw).expect("parse PO-TIME-1 oracle");

        let expected_tz_b3 = doc
            .get_path(&["meta", "tzdata_blake3"])
            .and_then(TomlValue::as_str)
            .expect("meta.tzdata_blake3");
        assert_eq!(pinned_tzdata_digest().to_hex(), expected_tz_b3);

        let expected_global_b3 = doc
            .get_path(&["meta", "global_blake3"])
            .and_then(TomlValue::as_str)
            .expect("meta.global_blake3");
        let year_rows = doc
            .get("year_digest")
            .and_then(TomlValue::as_array)
            .expect("year_digest array");
        assert_eq!(year_rows.len(), 301);

        let mut global_hasher = Blake3::new();
        let mut total_days: usize = 0;

        for row in year_rows {
            let year =
                i16::try_from(row.get("year").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let exp_leap = row.get("is_leap").and_then(TomlValue::as_bool).unwrap();
            let exp_days =
                u16::try_from(row.get("days").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let exp_j1 = i64::try_from(
                row.get("jan1_unix_days")
                    .and_then(TomlValue::as_i128)
                    .unwrap(),
            )
            .unwrap();
            let exp_j1_dow = u8::try_from(
                row.get("jan1_iso_dow")
                    .and_then(TomlValue::as_i128)
                    .unwrap(),
            )
            .unwrap();
            let exp_d31 = i64::try_from(
                row.get("dec31_unix_days")
                    .and_then(TomlValue::as_i128)
                    .unwrap(),
            )
            .unwrap();
            let exp_b3 = row.get("blake3").and_then(TomlValue::as_str).unwrap();

            assert_eq!(CivilDate::is_leap_year(year), exp_leap, "year {year} leap");
            assert_eq!(CivilDate::days_in_year(year), exp_days, "year {year} days");

            let jan1 = CivilDate::new(year, 1, 1).unwrap();
            let dec31 = CivilDate::new(year, 12, 31).unwrap();
            assert_eq!(jan1.to_unix_days(), exp_j1, "year {year} jan1");
            assert_eq!(jan1.weekday().iso_number(), exp_j1_dow, "year {year} dow");
            assert_eq!(dec31.to_unix_days(), exp_d31, "year {year} dec31");

            let mut year_hasher = Blake3::new();
            let mut cur = jan1;
            let mut doy: u16 = 0;
            loop {
                doy += 1;
                let ud = cur.to_unix_days();
                assert_eq!(CivilDate::from_unix_days(ud).unwrap(), cur);
                let iso_dow = cur.weekday().iso_number();
                let dim = CivilDate::days_in_month(cur.year(), cur.month()).unwrap();
                assert_eq!(cur.day_of_year(), doy);
                let line = format!(
                    "{:04}-{:02}-{:02},{ud},{iso_dow},{doy},{dim}\n",
                    cur.year(),
                    cur.month(),
                    cur.day()
                );
                year_hasher.update(line.as_bytes());
                global_hasher.update(line.as_bytes());
                total_days += 1;
                if cur == dec31 {
                    break;
                }
                cur = cur.checked_add_days(1).unwrap();
            }
            let year_hex = Digest32::from_bytes(year_hasher.finalize().0).to_hex();
            assert_eq!(year_hex, exp_b3, "year {year} BLAKE3 mismatch");
        }

        assert_eq!(total_days, 109_938);
        assert_eq!(
            Digest32::from_bytes(global_hasher.finalize().0).to_hex(),
            expected_global_b3
        );

        // Verify century non-leap dates refuse 109, while 2000-02-29 succeeds.
        assert_eq!(CivilDate::new(1900, 2, 29).unwrap_err().code(), 109);
        assert_eq!(CivilDate::new(2100, 2, 29).unwrap_err().code(), 109);
        assert_eq!(CivilDate::new(2200, 2, 29).unwrap_err().code(), 109);
        assert!(CivilDate::new(2000, 2, 29).is_ok());

        // Verify all zoneinfo DST vectors from PO-TIME-1.
        let dst_rows = doc
            .get("dst_vector")
            .and_then(TomlValue::as_array)
            .expect("dst_vector array");
        assert!(dst_rows.len() >= 20);
        for row in dst_rows {
            let label = row.get("label").and_then(TomlValue::as_str).unwrap();
            let z = ZoneRef::new(row.get("zone").and_then(TomlValue::as_str).unwrap()).unwrap();
            let y = i16::try_from(row.get("year").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let m = u8::try_from(row.get("month").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let d = u8::try_from(row.get("day").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let h = u8::try_from(row.get("hour").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let min =
                u8::try_from(row.get("minute").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let sec =
                u8::try_from(row.get("second").and_then(TomlValue::as_i128).unwrap()).unwrap();
            let kind = row.get("kind").and_then(TomlValue::as_str).unwrap();

            let stamp = CivilDateTime::new(
                CivilDate::new(y, m, d).unwrap(),
                CivilTime::new(h, min, sec).unwrap(),
                z.clone(),
            );
            match kind {
                "gap" => {
                    let err = stamp.to_instant().expect_err(label);
                    assert_eq!(err.code(), 109, "{label}");
                }
                "fold" => {
                    let err = stamp.to_instant().expect_err(label);
                    assert_eq!(err.code(), 109, "{label}");
                    let off =
                        i32::try_from(row.get("offset_sec").and_then(TomlValue::as_i128).unwrap())
                            .unwrap();
                    let utc_us =
                        i64::try_from(row.get("utc_us").and_then(TomlValue::as_i128).unwrap())
                            .unwrap();
                    let resolved = stamp
                        .to_instant_with_offset(UtcOffset::from_seconds(off).unwrap())
                        .expect(label);
                    assert_eq!(resolved.as_micros(), utc_us, "{label}");
                }
                "unique" => {
                    let off =
                        i32::try_from(row.get("offset_sec").and_then(TomlValue::as_i128).unwrap())
                            .unwrap();
                    let utc_us =
                        i64::try_from(row.get("utc_us").and_then(TomlValue::as_i128).unwrap())
                            .unwrap();
                    let resolved = stamp.to_instant().expect(label);
                    assert_eq!(resolved.as_micros(), utc_us, "{label}");
                    let (rt, rt_off) = CivilDateTime::from_instant(resolved, z).unwrap();
                    assert_eq!(rt, stamp, "{label} round-trip");
                    assert_eq!(rt_off.as_seconds(), off, "{label} offset");
                }
                other => panic!("unexpected vector kind {other}"),
            }
        }
    }

    #[test]
    fn year_fraction_l_divisibility_and_random_day_count_property() {
        // Non-divisors of L must refuse 109 at construction.
        for bad_den in [0_u64, 7, 11, 13, 17, 361, 364, 367, 1_000_003] {
            let err = YearFraction::from_raw(1, bad_den).expect_err("non-divisor must refuse");
            assert_eq!(err.code(), 109);
            assert!(matches!(
                err,
                TimeRefusal::CalendarMismatch {
                    kind: CalendarMismatchKind::InvalidYearFractionDenominator,
                    ..
                }
            ));
        }

        // Exact constant check: lcm(360, 365, 366) * 86_400_000_000.
        assert_eq!(
            YEAR_FRACTION_COMMON_DENOM,
            1_603_080_u64 * 86_400_000_000_u64
        );

        let mut rng = SplitMix64(0xFDC0_2600_714E_0001);
        let base_day = CivilDate::new(1900, 1, 1).unwrap().to_unix_days();
        for _ in 0..500 {
            let d1_off = i64::try_from(rng.next_u64() % 100_000).unwrap();
            let span = i64::try_from(rng.next_u64() % 3_650).unwrap();
            let mid_span =
                i64::try_from(rng.next_u64() % (u64::try_from(span + 1).unwrap())).unwrap();
            let a = CivilDate::from_unix_days(base_day + d1_off).unwrap();
            let b = CivilDate::from_unix_days(base_day + d1_off + mid_span).unwrap();
            let c = CivilDate::from_unix_days(base_day + d1_off + span).unwrap();

            for conv in [
                DayCountConvention::Thirty360Us,
                DayCountConvention::Act365Fixed,
                DayCountConvention::Act366,
                DayCountConvention::ActActIsda,
            ] {
                let f_ac = YearFraction::from_day_count(conv, a, c).unwrap();
                assert!(YEAR_FRACTION_COMMON_DENOM.is_multiple_of(f_ac.denominator().get()));

                if conv != DayCountConvention::Thirty360Us {
                    // Exact additivity over [a, b] + [b, c] == [a, c].
                    let f_ab = YearFraction::from_day_count(conv, a, b).unwrap();
                    let f_bc = YearFraction::from_day_count(conv, b, c).unwrap();
                    let sum = f_ab.try_add(f_bc).unwrap();
                    assert!(sum.exact_eq(f_ac).unwrap());
                    assert!(sum.try_sub(f_bc).unwrap().exact_eq(f_ab).unwrap());
                }
            }

            // Microsecond-resolution fractions for 360, 365, 366 all divide L.
            let us_span = i64::try_from(rng.next_u64() % 86_400_000_000).unwrap();
            for yd in [360_u16, 365, 366] {
                let yf = YearFraction::from_micros_over_year(us_span, yd).unwrap();
                assert!(YEAR_FRACTION_COMMON_DENOM.is_multiple_of(yf.denominator().get()));
            }
        }
    }

    #[test]
    fn continuous_refrigeration_discharge_gaps_single_reading_straddle_and_tx_unread() {
        let z = chicago();
        let start = cdt(2027, 6, 1, 8, 0, 0, &z);
        let at_30h = start
            .try_add_duration(Duration::from_hours(30).unwrap())
            .unwrap();
        let max_gap = Duration::from_hours(1).unwrap();

        let clock = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: vec![
                    Discharge::Refrigeration {
                        max_temp: ExactRational::from_int(40),
                        scale: TempScale::Fahrenheit,
                        max_reading_gap: max_gap,
                    },
                    Discharge::Embalmed,
                ],
            },
            ed("US-FL-2027"),
            z.clone(),
            None,
        )
        .with_cutoff(CutoffComparator::LessOrEqual);

        let cold_ok = TemperatureReading::from_displayed_celsius_tenths(43).unwrap(); // [4.25, 4.35)C <= 40F
        let straddle = TemperatureReading::from_displayed_celsius_tenths(44).unwrap(); // [4.35, 4.45)C straddles 40F
        let warm = TemperatureReading::from_displayed_celsius_tenths(45).unwrap(); // [4.45, 4.55)C > 40F

        // 1. Continuous hourly cold readings cover [0h, 30h] -> Discharged.
        let mut continuous = Vec::new();
        for h in 0..=30_i64 {
            continuous.push(TimedTemperatureReading {
                at: start
                    .try_add_duration(Duration::from_hours(h).unwrap())
                    .unwrap(),
                reading: cold_ok,
            });
        }
        let mut ev_ok = ClockEvidence::point(start, at_30h);
        ev_ok.discharge.temperature_readings = continuous.clone();
        assert_eq!(
            clock.evaluate(&ev_ok).unwrap().outcome,
            ClockOutcome::Discharged {
                by: "Refrigeration".to_string()
            }
        );

        // 2. Single cold reading -> Indeterminate(Missing).
        let mut ev_single = ClockEvidence::point(start, at_30h);
        ev_single.discharge.temperature_readings = vec![TimedTemperatureReading {
            at: start,
            reading: cold_ok,
        }];
        assert_eq!(
            clock.evaluate(&ev_single).unwrap().outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::Missing)
        );

        // 3. Continuity gap > 1h (remove hour 12) -> Indeterminate(Missing).
        let mut gapped = continuous.clone();
        gapped.remove(12);
        let mut ev_gap = ClockEvidence::point(start, at_30h);
        ev_gap.discharge.temperature_readings = gapped;
        assert_eq!(
            clock.evaluate(&ev_gap).unwrap().outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::Missing)
        );

        // 4. Straddling reading ("4.4 C" vs 40 F, NL-16) -> Indeterminate(TemperatureBoundStraddled).
        let mut straddled = continuous.clone();
        straddled[10].reading = straddle;
        let mut ev_straddle = ClockEvidence::point(start, at_30h);
        ev_straddle.discharge.temperature_readings = straddled;
        assert_eq!(
            clock.evaluate(&ev_straddle).unwrap().outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::TemperatureBoundStraddled)
        );

        // 5. Warm reading ("4.5 C" > 40 F) -> refrigeration failed -> past 24h is Violated.
        let mut warmed = continuous;
        warmed[10].reading = warm;
        let mut ev_warm = ClockEvidence::point(start, at_30h);
        ev_warm.discharge.temperature_readings = warmed;
        assert_eq!(
            clock.evaluate(&ev_warm).unwrap().outcome,
            ClockOutcome::Violated
        );

        // 6. TX unread holding clock preset: hard check is Indeterminate(MissingEditionSemantics)
        //    while conservative 24h deadline still schedules work.
        let tx_unread =
            LegalClock::tx_holding_limit_24h_unread_default(ed("US-TX-25TAC-UNREAD"), max_gap)
                .unwrap();
        let tx_eval = tx_unread.evaluate(&ev_ok).unwrap();
        assert_eq!(
            tx_eval.outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::MissingEditionSemantics)
        );
        assert_eq!(
            tx_eval.deadlines.binding,
            start
                .try_add_duration(Duration::from_hours(24).unwrap())
                .unwrap()
        );
    }

    #[test]
    fn late_edrs_evidence_expiry_and_same_tick_events() {
        let z = ZoneRef::utc();
        let start = DcInstant::from_secs(1_750_000_000).unwrap();
        let eval_at = start
            .try_add_duration(Duration::from_hours(30).unwrap())
            .unwrap();
        let deadline = start
            .try_add_duration(Duration::from_hours(24).unwrap())
            .unwrap();

        let clock = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: vec![Discharge::PermitOrOrder {
                    permit_kind: "ME-HOLD".to_string(),
                }],
            },
            ed("US-TX-2027"),
            z,
            Some(Reading::Elapsed),
        )
        .with_cutoff(CutoffComparator::LessOrEqual);

        // Late EDRS evidence (available AFTER eval_at) -> Indeterminate(LateEvidenceNotAvailableAtCut).
        let mut ev_late = ClockEvidence::point(start, eval_at);
        ev_late.edrs_evidence = Some(EdrsEvidence {
            event: EventKind::PermitIssued,
            valid_at: start
                .try_add_duration(Duration::from_hours(12).unwrap())
                .unwrap(),
            available_at: eval_at
                .try_add_duration(Duration::from_hours(2).unwrap())
                .unwrap(),
            expires_at: None,
        });
        assert_eq!(
            clock.evaluate(&ev_late).unwrap().outcome,
            ClockOutcome::Indeterminate(IndeterminateReason::LateEvidenceNotAvailableAtCut)
        );

        // Expired permit -> does not discharge -> Violated.
        let mut ev_exp = ClockEvidence::point(start, eval_at);
        ev_exp.discharge.permits.push(PermitEvidence {
            kind: "ME-HOLD".to_string(),
            issued_at: start,
            available_at: start,
            expires_at: Some(
                start
                    .try_add_duration(Duration::from_hours(20).unwrap())
                    .unwrap(),
            ),
        });
        assert_eq!(
            clock.evaluate(&ev_exp).unwrap().outcome,
            ClockOutcome::Violated
        );

        // Same-tick event at exact expiry instant: LessOrEqual discharges, StrictLess fails.
        let mut ev_same_tick = ClockEvidence::point(start, deadline);
        ev_same_tick.discharge.permits.push(PermitEvidence {
            kind: "ME-HOLD".to_string(),
            issued_at: start,
            available_at: start,
            expires_at: Some(deadline),
        });
        assert_eq!(
            clock.evaluate(&ev_same_tick).unwrap().outcome,
            ClockOutcome::Discharged {
                by: "PermitOrOrder(ME-HOLD)".to_string()
            }
        );
        let strict_clock = clock.with_cutoff(CutoffComparator::StrictLess);
        assert_eq!(
            strict_clock.evaluate(&ev_same_tick).unwrap().outcome,
            ClockOutcome::Violated
        );
    }

    #[test]
    fn as_of_decision_zero_leak_property_and_outage_reentry_fixture() {
        let z = ZoneRef::utc();
        // Fixture 1 (§8.5): 1 Nov backtest of October deposit alert cannot see October statement received 20 Nov.
        let oct_lo = cdt(2026, 10, 1, 0, 0, 0, &z);
        let oct_hi = cdt(2026, 10, 31, 23, 59, 59, &z);
        let nov_1 = cdt(2026, 11, 1, 0, 0, 0, &z);
        let nov_20 = cdt(2026, 11, 20, 12, 0, 0, &z);

        let oct_stmt = StampedRecord {
            stamp: TemporalStamp {
                valid: Interval::new(oct_lo, oct_hi).unwrap(),
                collected: Some(oct_hi),
                available: nov_20,
                recorded: RecordRef::new("trust-cell", 1, nov_20, None).unwrap(),
                vintage: Some(vint("stmt-2026-10")),
            },
            source: Some(src("bank-statement")),
            payload: "october-trust-statement",
        };
        let cut = anchor_cut(&[("trust-cell", 10)]);
        assert!(as_of_decision(std::slice::from_ref(&oct_stmt), nov_1, &cut).is_empty());
        let err = oct_stmt
            .stamp
            .check_available_as_of(nov_1)
            .expect_err("lookahead must refuse 108");
        assert_eq!(err.code(), 108);
        assert_eq!(err.exit_code(), 3);
        assert_eq!(err.fix(), "re-run --as-of");
        assert_eq!(
            as_of_decision(std::slice::from_ref(&oct_stmt), nov_20, &cut).len(),
            1
        );

        // `for_period` groups by `valid`, `as_published` filters by (source, vintage).
        let oct_window = HalfOpen::new(oct_lo, nov_1).unwrap();
        assert_eq!(
            for_period(std::slice::from_ref(&oct_stmt), oct_window, &cut).len(),
            1
        );
        assert_eq!(
            as_published(
                std::slice::from_ref(&oct_stmt),
                &src("bank-statement"),
                &vint("stmt-2026-10")
            )
            .len(),
            1
        );
        assert!(
            as_published(
                std::slice::from_ref(&oct_stmt),
                &src("bank-statement"),
                &vint("stmt-2026-11")
            )
            .is_empty()
        );

        // Fixture 2 (§8.5 X6): paper custody log re-entered after outage preserves `collected`,
        // puts entry time in `recorded`, and runs clocks on `valid`.
        let physical_intake = cdt(2026, 10, 15, 9, 0, 0, &z);
        let outage_reentry = cdt(2026, 10, 15, 18, 0, 0, &z);
        let paper_stamp = TemporalStamp::paper_outage_reentry(
            Interval::point(physical_intake),
            physical_intake,
            outage_reentry,
            RecordRef::new("custody-cell", 4, outage_reentry, None).unwrap(),
        );
        assert_eq!(paper_stamp.collected, Some(physical_intake));
        assert_eq!(paper_stamp.recorded.recorded_at, outage_reentry);
        assert_eq!(*paper_stamp.valid.lo(), physical_intake);
        let cut_paper = anchor_cut(&[("custody-cell", 4)]);
        let paper_rec = StampedRecord {
            stamp: paper_stamp,
            source: None,
            payload: "paper-custody",
        };
        // Invisible at 12:00 (during outage), visible at 18:00 (when entered); clock runs on valid 09:00!
        assert!(
            as_of_decision(
                std::slice::from_ref(&paper_rec),
                cdt(2026, 10, 15, 12, 0, 0, &z),
                &cut_paper
            )
            .is_empty()
        );
        assert_eq!(
            as_of_decision(std::slice::from_ref(&paper_rec), outage_reentry, &cut_paper).len(),
            1
        );

        // Property test: 300 random synthetic lag scenarios -> 0 availability leaks!
        let mut rng = SplitMix64(0xFDC0_2600_A50F_0002);
        let mut records = Vec::with_capacity(300);
        for seq in 1..=300_u64 {
            let valid_sec = 1_700_000_000_i64 + i64::try_from(rng.next_u64() % 10_000_000).unwrap();
            let lag_sec = i64::try_from(rng.next_u64() % 5_000_000).unwrap();
            let valid = Interval::point(DcInstant::from_secs(valid_sec).unwrap());
            let avail = DcInstant::from_secs(valid_sec + lag_sec).unwrap();
            let rec_at = DcInstant::from_secs(valid_sec + lag_sec + 60).unwrap();
            records.push(StampedRecord {
                stamp: TemporalStamp {
                    valid,
                    collected: Some(DcInstant::from_secs(valid_sec).unwrap()),
                    available: avail,
                    recorded: RecordRef::new("sim-cell", seq, rec_at, None).unwrap(),
                    vintage: None,
                },
                source: None,
                payload: seq,
            });
        }
        for _ in 0..100 {
            let dec_sec = 1_700_000_000_i64 + i64::try_from(rng.next_u64() % 15_000_000).unwrap();
            let dec = DcInstant::from_secs(dec_sec).unwrap();
            let hwm = (rng.next_u64() % 300) + 1;
            let cut_rand = anchor_cut(&[("sim-cell", hwm)]);
            let visible = as_of_decision(&records, dec, &cut_rand);
            for rec in &visible {
                assert!(rec.stamp.available <= dec, "availability leak!");
                assert!(rec.stamp.recorded.seq <= hwm, "anchor leak!");
            }
            let expected_count = records
                .iter()
                .filter(|r| r.stamp.available <= dec && r.stamp.recorded.seq <= hwm)
                .count();
            assert_eq!(visible.len(), expected_count);
        }
    }

    #[test]
    fn cross_cell_stamp_ordering_uses_anchor_never_wall_clock() {
        // Cell A has a skewed LATER wall-clock timestamp (t = 9000s) than Cell B (t = 1000s),
        // yet B's anchor includes A's seq 5 while A's anchor does NOT include B's seq 2.
        let rec_a =
            RecordRef::new("cell-a", 5, DcInstant::from_secs(9_000).unwrap(), None).unwrap();
        let rec_b =
            RecordRef::new("cell-b", 2, DcInstant::from_secs(1_000).unwrap(), None).unwrap();

        let anchor_a = anchor_cut(&[("cell-a", 5)]);
        let anchor_b = anchor_cut(&[("cell-a", 5), ("cell-b", 2)]);

        assert_eq!(
            compare_records_by_anchor(&rec_a, &anchor_a, &rec_b, &anchor_b),
            CausalOrder::Before
        );
        assert_eq!(
            compare_records_by_anchor(&rec_b, &anchor_b, &rec_a, &anchor_a),
            CausalOrder::After
        );
        assert!(anchor_b.dominates(&anchor_a));
        assert!(!anchor_a.dominates(&anchor_b));

        // Disjoint anchors across cells are Concurrent regardless of recorded_at timestamps.
        let anchor_b_only = anchor_cut(&[("cell-b", 2)]);
        assert_eq!(
            compare_records_by_anchor(&rec_a, &anchor_a, &rec_b, &anchor_b_only),
            CausalOrder::Concurrent
        );

        // Within the same cell, seq strictly governs even if recorded_at went backwards.
        let a1 = RecordRef::new("cell-a", 1, DcInstant::from_secs(9_999).unwrap(), None).unwrap();
        let a2 = RecordRef::new("cell-a", 2, DcInstant::from_secs(1).unwrap(), None).unwrap();
        assert_eq!(
            compare_records_by_anchor(&a1, &anchor_a, &a2, &anchor_a),
            CausalOrder::Before
        );
    }

    #[test]
    fn civil_deadline_calendar_and_business_days_with_holidays() {
        let z = chicago();
        // MonthEnd + 30 Calendar days from Jan 15, 2027 -> Jan 31 + 30 = Mar 2, 2027 23:59:59.
        let anchor = cdt(2027, 1, 15, 10, 0, 0, &z);
        let cal_clock = LegalClock::new(
            ClockRule::CivilDeadline {
                anchor: CivilAnchor::MonthEnd,
                days: 30,
                count: LegalDayCount::Calendar,
            },
            ed("US-TX-TRUST"),
            z.clone(),
            None,
        );
        let d_cal = cal_clock
            .compute_deadlines(&ClockEvidence::point(anchor, anchor))
            .unwrap();
        assert_eq!(d_cal.binding, cdt(2027, 3, 2, 23, 59, 59, &z));

        // Business days skipping weekend + Memorial Day (2027-05-31):
        // Fri 2027-05-28 + 2 business days -> skips Sat 29, Sun 30, Mon 31 (holiday) -> Wed 2027-06-02.
        let hol_id = HolidayCalendarId::mint("US-FED-2027").unwrap();
        let mut holidays = BTreeSet::new();
        holidays.insert(CivilDate::new(2027, 5, 31).unwrap());
        let cal = HolidayCalendar::new(hol_id.clone(), holidays);

        let biz_clock = LegalClock::new(
            ClockRule::CivilDeadline {
                anchor: CivilAnchor::PaymentCollected,
                days: 2,
                count: LegalDayCount::Business { holidays: hol_id },
            },
            ed("US-TX-TRUST"),
            z.clone(),
            None,
        );
        let fri = cdt(2027, 5, 28, 14, 0, 0, &z);
        // Missing holiday calendar refuses 109.
        assert_eq!(
            biz_clock
                .compute_deadlines(&ClockEvidence::point(fri, fri))
                .unwrap_err()
                .code(),
            109
        );
        let mut ev_biz = ClockEvidence::point(fri, fri);
        ev_biz.holiday_calendar = Some(cal);
        let d_biz = biz_clock.compute_deadlines(&ev_biz).unwrap();
        assert_eq!(d_biz.binding, cdt(2027, 6, 2, 23, 59, 59, &z));
    }

    #[test]
    fn contract_life_allocation_requires_recognition_rule_102() {
        let z = ZoneRef::utc();
        let start = cdt(2026, 1, 1, 0, 0, 0, &z);
        let mid = cdt(2026, 7, 1, 0, 0, 0, &z);
        let end = cdt(2027, 1, 1, 0, 0, 0, &z);
        let p1 = HalfOpen::new(start, mid).unwrap();
        let p2 = HalfOpen::new(mid, end).unwrap();

        let life =
            ContractLife::new(ContractId::mint(42), start, ContractEnd::Fulfilled(end)).unwrap();

        // Without RecognitionRule -> refuses 102 SupportMismatch (exit 3).
        let err = life
            .allocate_to_periods(&[p1, p2], None)
            .expect_err("contract life without recognition rule must refuse 102");
        assert_eq!(err.code(), 102);
        assert_eq!(err.exit_code(), 3);
        assert_eq!(err.name(), "SupportMismatch");

        // With ProRataExactMicros -> exact rational shares summing to 1 (181/365 + 184/365 = 1).
        let rule = RecognitionRule {
            rule_ref: RuleRef::mint("ASC-606-PRORATA").unwrap(),
            method: AllocationMethod::ProRataExactMicros,
        };
        let allocs = life.allocate_to_periods(&[p1, p2], Some(&rule)).unwrap();
        assert_eq!(allocs.len(), 2);
        let total = allocs[0].share.checked_add(allocs[1].share).unwrap();
        assert_eq!(total, ExactRational::from_int(1));
        assert_eq!(allocs[0].share, ExactRational::new(181, 365).unwrap());
        assert_eq!(allocs[1].share, ExactRational::new(184, 365).unwrap());
    }

    #[test]
    fn dc_instant_as_of_instant_roundtrip_and_lag_schedule_never_fills_available() {
        let t = DcInstant::from_micros(1_804_996_800_123_456);
        let as_of: AsOfInstant = t.into();
        let back: DcInstant = as_of.into();
        assert_eq!(back, t);

        let lag = ReportingLagSchedule {
            source: src("tx-crematory-annual"),
            typical_lag: Duration::from_days(30).unwrap(),
            conservative_lag: Duration::from_days(60).unwrap(),
        };
        let poll = lag.schedule_follow_up(t).unwrap();
        assert_eq!(
            poll.poll_at.try_diff(t).unwrap(),
            Duration::from_days(60).unwrap()
        );
    }

    #[test]
    fn year_fraction_binary_ops_use_pairwise_lcm_and_exact_cmp_never_overflows() {
        // Previously, scaling unconditionally to L = 138_506_112_000_000_000 overflowed i128
        // on 10^24 / 365 + 1 / 365 even though pairwise lcm(365, 365) = 365 fits easily.
        let big = YearFraction::from_raw(10_i128.pow(24), 365).unwrap();
        let one = YearFraction::from_raw(1, 365).unwrap();
        let sum = big.try_add(one).unwrap();
        assert_eq!(sum.numerator(), 10_i128.pow(24) + 1);
        assert_eq!(sum.denominator().get(), 365);

        let diff = sum.try_sub(one).unwrap();
        assert!(diff.exact_eq(big).unwrap());

        // Cross-denominator comparison near i128::MAX and i128::MIN never overflows.
        let k = 10_i128.pow(30);
        let a = YearFraction::from_raw(365 * k + 1, 365).unwrap();
        let b = YearFraction::from_raw(366 * k + 1, 366).unwrap();
        assert_eq!(a.exact_cmp(b).unwrap(), Ordering::Greater);

        let neg_half = YearFraction::from_raw(-1, 2).unwrap();
        let neg_third = YearFraction::from_raw(-1, 3).unwrap();
        assert_eq!(neg_half.exact_cmp(neg_third).unwrap(), Ordering::Less);

        let min_whole = YearFraction::from_raw(i128::MIN, 1).unwrap();
        let min_half = YearFraction::from_raw(i128::MIN, 2).unwrap();
        assert_eq!(min_whole.exact_cmp(min_half).unwrap(), Ordering::Less);
    }

    #[test]
    fn legal_clock_before_anchor_with_temperature_readings_does_not_error() {
        let z = ZoneRef::utc();
        let anchor = cdt(2027, 6, 1, 12, 0, 0, &z);
        let before_anchor = cdt(2027, 6, 1, 11, 0, 0, &z);
        let clock = LegalClock::new(
            ClockRule::Limit {
                from: EventKind::CustodyAccepted,
                max: Duration::from_hours(24).unwrap(),
                discharged_by: vec![Discharge::Refrigeration {
                    max_temp: ExactRational::from_int(40),
                    scale: TempScale::Fahrenheit,
                    max_reading_gap: Duration::from_hours(1).unwrap(),
                }],
            },
            ed("US-FL-2027"),
            z,
            None,
        )
        .with_cutoff(CutoffComparator::LessOrEqual);

        let mut ev = ClockEvidence::point(anchor, before_anchor);
        ev.discharge.temperature_readings = vec![TimedTemperatureReading {
            at: before_anchor,
            reading: TemperatureReading::from_displayed_celsius_tenths(43).unwrap(),
        }];

        // Previously errored with CalendarMismatch(InvalidInterval) when readings were present
        // and eval_at < anchor_used, even though empty readings returned Ok(Satisfied).
        let res = clock.evaluate(&ev).unwrap();
        assert_eq!(res.outcome, ClockOutcome::Satisfied);
        assert_eq!(res.discharge_status, DischargeStatus::NotClaimed);
    }

    #[test]
    fn contract_life_point_in_time_allocation_rejects_terminal_before_start() {
        let z = ZoneRef::utc();
        let start = cdt(2026, 7, 1, 0, 0, 0, &z);
        let earlier = cdt(2026, 1, 15, 0, 0, 0, &z);
        let p1 = HalfOpen::new(cdt(2026, 1, 1, 0, 0, 0, &z), start).unwrap();

        // Struct literal bypassing ContractLife::new with Fulfilled(earlier < from).
        let invalid_life = ContractLife {
            contract: ContractId::mint(77),
            from: start,
            to: ContractEnd::Fulfilled(earlier),
        };
        let rule = RecognitionRule {
            rule_ref: RuleRef::mint("ASC-606-PIT").unwrap(),
            method: AllocationMethod::PointInTimeAtFulfillment,
        };
        let err = invalid_life
            .allocate_to_periods(&[p1], Some(&rule))
            .expect_err("PointInTimeAtFulfillment must refuse terminal < start");
        assert_eq!(err.code(), 109);
    }
}
