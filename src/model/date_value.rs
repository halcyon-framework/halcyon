//! Gregorian civil dates and checked construction for date-picker values.
//!
//! [`DateValue::new`] validates components. Public fields also permit direct construction
//! and mutation, so callers must maintain valid dates when bypassing that constructor.
//! These values have no timezone, locale, availability or widget ownership.

/// A timezone-neutral civil date with directly accessible components.
///
/// [`Self::new`] checks Gregorian month/day validity over the full `i32` year range.
/// Direct literals and field assignments bypass those checks; callers must preserve
/// validity. Derived ordering compares year, then month, then day, without validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateValue {
    /// Raw signed civil year; the checked constructor accepts the full `i32` range.
    pub year:  i32,
    /// Month component; valid dates require `1..=12`.
    pub month: u8,
    /// Day component; valid dates require `1..=days_in_month(year, month)`.
    pub day:   u8,
}

/// Returns Gregorian leap-year divisibility for the supplied signed year.
///
/// Uses the four/century/four-century rule directly, without restricting the year range.
pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Returns the Gregorian month length for a year, or zero for a month outside `1..=12`.
///
/// February uses [`is_leap_year`]; this helper does not validate a complete date.
pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 => 31,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        3 => 31,
        4 => 30,
        5 => 31,
        6 => 30,
        7 => 31,
        8 => 31,
        9 => 30,
        10 => 31,
        11 => 30,
        12 => 31,
        _ => 0,
    }
}

impl DateValue {
    /// Constructs a checked Gregorian date, or returns `None` for invalid month/day.
    ///
    /// Checks month first, then the day against that month's length. No normalization,
    /// restricted year interval or external availability policy is applied.
    pub fn new(year: i32, month: u8, day: u8) -> Option<DateValue> {
        if month < 1 || month > 12 {
            return None;
        }

        // Check the day only after accepting the month.
        let max_day = days_in_month(year, month);
        if day < 1 || day > max_day {
            return None;
        }

        Some(DateValue { year, month, day })
    }

    /// Formats components with minimum-width year/month/day fields using the existing dash-separated format.
    ///
    /// The year uses width four and month/day width two. Wider or signed years retain
    /// ordinary numeric formatting; this method does not revalidate raw components.
    pub fn to_iso8601(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Parses exactly three dash-separated numeric parts, then calls [`Self::new`].
    ///
    /// Returns `None` on a part-count, numeric-parse or date-validation failure. Padding
    /// is not enforced. A leading minus in a negative year creates an extra split part,
    /// so this grammar does not round-trip every signed year accepted by construction.
    pub fn from_iso8601(s: &str) -> Option<DateValue> {
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() != 3 {
            return None;
        }

        let year: i32 = parts[0].parse().ok()?;
        let month: u8 = parts[1].parse().ok()?;
        let day: u8 = parts[2].parse().ok()?;

        DateValue::new(year, month, day)
    }

    /// Constructs the next calendar-day candidate from the current components.
    ///
    /// Callers should supply a valid date. Each candidate passes through [`Self::new`];
    /// invalid direct components follow the same branches without prior revalidation.
    /// Year rollover uses ordinary `i32` addition, not a checked `None` result at the limit.
    ///
    /// # Panics
    /// May panic on year overflow when integer overflow checks are enabled.
    pub fn succ(&self) -> Option<DateValue> {
        let max_day = days_in_month(self.year, self.month);
        if self.day < max_day {
            return DateValue::new(self.year, self.month, self.day + 1);
        }

        if self.month < 12 {
            return DateValue::new(self.year, self.month + 1, 1);
        }

        // Construct the year-boundary candidate after the within-year cases.
        DateValue::new(self.year + 1, 1, 1)
    }

    /// Constructs the previous calendar-day candidate from the current components.
    ///
    /// Callers should supply a valid date. Each candidate passes through [`Self::new`];
    /// invalid direct components follow the same branches without prior revalidation.
    /// Year rollback uses ordinary `i32` subtraction, not a checked `None` result at the limit.
    ///
    /// # Panics
    /// May panic on year overflow when integer overflow checks are enabled.
    pub fn pred(&self) -> Option<DateValue> {
        if self.day > 1 {
            return DateValue::new(self.year, self.month, self.day - 1);
        }

        if self.month > 1 {
            let prev_month = self.month - 1;
            let prev_day = days_in_month(self.year, prev_month);
            return DateValue::new(self.year, prev_month, prev_day);
        }

        // Otherwise construct the year-boundary candidate through the same validator.
        DateValue::new(self.year - 1, 12, 31)
    }
}

impl std::fmt::Display for DateValue {
    /// Writes the same component formatting returned by [`Self::to_iso8601`], without validation.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_iso8601())
    }
}
