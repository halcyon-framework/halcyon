//! Microsecond timestamps, half-open ranges and fixed-offset civil projection.
//!
//! These values retain raw public representations. Integer conversions use ordinary
//! arithmetic, not checked or saturating operations; callers must supply valid civil
//! components and representable intermediate values where required. Civil projection
//! discards sub-second precision and supplies no named timezone, DST, locale or clock
//! service.

use crate::model::{date_value::DateValue, time_value::TimeValue};

/// Number of microseconds in one second.
pub const MICROS_PER_SECOND: i64 = 1_000_000;
/// Number of microseconds in one fixed 60-second minute.
pub const MICROS_PER_MINUTE: i64 = 60 * MICROS_PER_SECOND;
/// Number of microseconds in one fixed 60-minute hour.
pub const MICROS_PER_HOUR: i64 = 60 * MICROS_PER_MINUTE;
/// Number of microseconds in one fixed 24-hour duration, independent of civil-day transitions.
pub const MICROS_PER_DAY: i64 = 24 * MICROS_PER_HOUR;

// SPEC-HAL-334 INV-334-1 (draft) represents absolute time in signed epoch microseconds.
/// A raw signed count of microseconds since the UNIX epoch in UTC.
///
/// Negative values precede the epoch; derived Default is zero, the epoch itself.
/// The representation is not a clock source or a validation mechanism.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Timestamp(
    /// Raw signed microseconds since the UNIX epoch, without construction checks.
    pub i64,
);

impl Timestamp {
    /// Multiplies signed seconds by [`MICROS_PER_SECOND`] using ordinary `i64` arithmetic.
    ///
    /// The conversion is neither checked nor saturating; callers must keep the product
    /// representable.
    ///
    /// # Panics
    /// May panic on multiplication overflow when integer overflow checks are enabled.
    pub fn from_secs(secs: i64) -> Self {
        Self(secs * MICROS_PER_SECOND)
    }

    /// Multiplies signed milliseconds by 1000 using ordinary `i64` arithmetic.
    ///
    /// The conversion is neither checked nor saturating.
    ///
    /// # Panics
    /// May panic on multiplication overflow when integer overflow checks are enabled.
    pub fn from_millis(ms: i64) -> Self {
        Self(ms * 1_000)
    }

    /// Casts microseconds to `f64` and divides by the microseconds-per-second constant.
    ///
    /// Large values can lose precision; this does not promise an exact integer round trip.
    pub fn as_secs_f64(self) -> f64 {
        self.0 as f64 / MICROS_PER_SECOND as f64
    }
}

/// A raw absolute range with the intended half-open convention `[start, end)`.
///
/// Ordered endpoints are a caller obligation when using public fields/literals.
/// [`Self::new`] has a debug assertion and release-path clamp, rather than a universal
/// validation guarantee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeRange {
    /// Inclusive starting timestamp; direct assignment is unchecked.
    pub start: Timestamp,
    /// Exclusive ending timestamp, conventionally not before start; direct assignment is unchecked.
    pub end:   Timestamp,
}

impl TimeRange {
    /// Debug-asserts `start <= end`, then stores start and clamps a reversed end to start.
    ///
    /// When debug assertions are enabled, a reversed input panics before the clamp. When
    /// they are disabled, the same reversed input becomes an equal-endpoint range. Direct
    /// public construction bypasses this method.
    ///
    /// # Panics
    /// Panics for reversed endpoints when debug assertions are enabled.
    pub fn new(start: Timestamp, end: Timestamp) -> Self {
        debug_assert!(start <= end, "TimeRange requires start <= end");
        Self {
            start,
            end: if end < start { start } else { end },
        }
    }

    /// Returns ordinary `i64` subtraction of start microseconds from end microseconds.
    ///
    /// Raw reversed endpoints can produce a negative duration. No normalization or saturation
    /// is performed.
    ///
    /// # Panics
    /// May panic on subtraction overflow when integer overflow checks are enabled.
    pub fn duration_us(self) -> i64 {
        self.end.0 - self.start.0
    }

    /// Tests endpoint equality only; reversed raw endpoints are not classified as empty.
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Tests the exact half-open predicate `start <= ts && ts < end`.
    pub fn contains(self, ts: Timestamp) -> bool {
        self.start <= ts && ts < self.end
    }

    /// Tests only `self.start < other.end && other.start < self.end`.
    ///
    /// There is no preliminary emptiness check: an empty range strictly inside another can
    /// return true. Equality between opposing endpoints fails the strict comparisons. Use
    /// [`Self::intersect`] when a strictly positive intersection is required.
    pub fn intersects(self, other: TimeRange) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// Returns the maximum start and minimum end only when they form a strictly positive extent.
    ///
    /// Returns `None` for touching or empty intersections, unlike the predicate-only behavior
    /// of [`Self::intersects`].
    pub fn intersect(self, other: TimeRange) -> Option<TimeRange> {
        let s = self.start.max(other.start);
        let e = self.end.min(other.end);
        if s < e { Some(TimeRange { start: s, end: e }) } else { None }
    }
}

/// A raw fixed UTC offset in minutes; derived Default is zero offset.
///
/// It is not a named timezone, DST/tzdb rule set, locale policy, clock or leap-second service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimeFrame {
    /// Signed fixed offset added for civil projection; no offset-range validation is performed.
    pub utc_offset_minutes: i32,
}

// Gregorian day arithmetic on raw civil fields; no DateValue constructor is called.
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]

    // Count March-based months and days within the resolved 400-year era.
    let mp = (month as i64 + 9) % 12; // [0, 11]
    let doy = (153 * mp + 2) / 5 + day as i64 - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]

    era * 146_097 + doe - 719_468
}

// Reconstruct Gregorian components from a day count using era and March-based month arithmetic.
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]

    // Resolve the year within the era and its residual day count.
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]

    // Recover month/day, then account for January and February in the civil year.
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u8;
    let year = (y + if month <= 2 { 1 } else { 0 }) as i32;

    (year, month, day)
}

/// Computes days since 1970-01-01 using the existing proleptic-Gregorian formula.
///
/// Raw components are passed directly; this does not call [`DateValue::new`] or validate
/// month/day. Callers must supply a valid civil date for calendar meaning.
pub fn epoch_days(date: DateValue) -> i64 {
    days_from_civil(date.year, date.month, date.day)
}

/// Computes weekday as Monday zero through Sunday six using Euclidean remainder.
///
/// Uses the raw civil-date conversion without validating components; callers own date
/// validity. No locale-specific first-day policy is applied.
pub fn day_of_week(date: DateValue) -> u8 {
    let days = days_from_civil(date.year, date.month, date.day);
    ((days + 3).rem_euclid(7)) as u8
}

/// Projects microseconds into civil date/time after adding the frame's fixed offset.
///
/// Uses Euclidean day/remainder arithmetic, constructs raw components and always supplies
/// `Some(second)`. Sub-second microseconds are discarded. No civil constructor validation
/// or timezone/DST lookup runs here; callers must keep the offset shift representable.
/// This is not an exact inverse for sub-second timestamps.
///
/// # Panics
/// May panic on integer overflow when overflow checks are enabled.
pub fn to_civil(ts: Timestamp, frame: TimeFrame) -> (DateValue, TimeValue) {
    // SPEC-HAL-334 INV-334-5 (draft) takes the civil offset from the caller.
    let shifted = ts.0 + frame.utc_offset_minutes as i64 * MICROS_PER_MINUTE;
    let days = shifted.div_euclid(MICROS_PER_DAY);
    let us_of_day = shifted.rem_euclid(MICROS_PER_DAY);

    let (year, month, day) = civil_from_days(days);
    // Build the projected components directly, without invoking the checked date constructor.
    let date = DateValue { year, month, day };

    let secs = us_of_day / MICROS_PER_SECOND;
    let time = TimeValue {
        hour:   (secs / 3600) as u8,
        minute: ((secs % 3600) / 60) as u8,
        second: Some((secs % 60) as u8),
    };

    (date, time)
}

/// Combines raw civil components and subtracts the frame's fixed offset.
///
/// An absent second is treated as zero. No date, time or offset validation is performed;
/// callers must supply valid components and representable `i64` intermediates/results.
/// The result has whole-second precision and cannot recover microseconds discarded by
/// [`to_civil`]. Arithmetic is ordinary rather than checked or saturating.
///
/// # Panics
/// May panic on integer overflow when overflow checks are enabled.
pub fn from_civil(date: DateValue, time: TimeValue, frame: TimeFrame) -> Timestamp {
    let days = days_from_civil(date.year, date.month, date.day);
    let secs = time.hour as i64 * 3600 + time.minute as i64 * 60 + time.second.unwrap_or(0) as i64;
    Timestamp(days * MICROS_PER_DAY + secs * MICROS_PER_SECOND - frame.utc_offset_minutes as i64 * MICROS_PER_MINUTE)
}
