//! Civil date/time values and tagged selections for picker presentations.
//!
//! Checked constructors and explicit selection validation operate on civil components,
//! not absolute instants. Public components and enum construction remain directly
//! accessible; callers must preserve validity or invoke the relevant checks. Picker
//! availability, input, mounting, locale and timezone policy remain external.

use crate::model::{
    date_value::{DateValue, days_in_month},
    time_value::TimeValue,
};

/// The five date/time selection shapes, without owning a widget or validating a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTimeMode {
    /// One calendar date.
    Date,

    /// One time of day without a date.
    Time,

    /// One civil date and time.
    DateTime,

    /// Two inclusive calendar-date endpoints.
    DateRange,

    /// A civil date/time interval with an exclusive end.
    DateTimeRange,
}

impl DateTimeMode {
    /// Returns `false` only for [`Self::Time`].
    pub fn has_date(self) -> bool {
        self != Self::Time
    }

    /// Returns whether the mode is Time, DateTime or DateTimeRange.
    pub fn has_time(self) -> bool {
        matches!(self, Self::Time | Self::DateTime | Self::DateTimeRange)
    }

    /// Returns whether the mode has two endpoints.
    pub fn is_range(self) -> bool {
        matches!(self, Self::DateRange | Self::DateTimeRange)
    }
}

/// A timezone-neutral civil date and time, not an absolute instant.
///
/// [`Self::new`] checks both components. The fields remain public, so direct literals
/// and later assignments require the caller to maintain or recheck validity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTimeValue {
    /// Civil calendar date; direct assignment is not validated.
    pub date: DateValue,

    /// Civil time of day; direct assignment is not validated.
    pub time: TimeValue,
}

impl DateTimeValue {
    /// Checks the date first, then hour, minute and optional seconds.
    ///
    /// # Errors
    /// Returns [`DateTimeSelectionError::InvalidDate`] for invalid calendar components,
    /// otherwise [`DateTimeSelectionError::InvalidTime`] when hour is not below 24,
    /// minute is not below 60 or a present second is not below 60.
    pub fn new(date: DateValue, time: TimeValue) -> Result<Self, DateTimeSelectionError> {
        validate_date(date)?;
        validate_time(time)?;
        Ok(Self { date, time })
    }

    // Range comparison treats absent seconds as zero; the value exposes no Ord implementation.
    fn key(self) -> (DateValue, u8, u8, u8) {
        (self.date, self.time.hour, self.time.minute, self.time.second.unwrap_or(0))
    }
}

/// Owned civil selection data tagged by its component/range shape.
///
/// Construction does not validate components or endpoint order. [`Self::validate`]
/// checks those facts explicitly, without consulting availability or a picker's mode
/// policy. Date ranges include both endpoints; date/time ranges use `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTimeSelection {
    /// One raw calendar date, with only a Start endpoint.
    Date(DateValue),

    /// One raw time of day, with only a Start endpoint.
    Time(TimeValue),

    /// One raw civil date/time value, with only a Start endpoint.
    DateTime(DateTimeValue),

    /// Two calendar endpoints, both included; validation permits equal dates.
    DateRange {
        /// Inclusive starting date, checked only on explicit validation.
        start: DateValue,

        /// Inclusive ending date, checked only on explicit validation.
        end: DateValue,
    },

    /// A civil interval `[start, end)` whose validated end must be strictly later.
    DateTimeRange {
        /// Included starting civil date/time.
        start: DateTimeValue,

        /// Excluded ending civil date/time; direct construction does not enforce ordering.
        end: DateTimeValue,
    },
}

/// Selects an endpoint of a civil selection, without asserting that it exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTimeEndpoint {
    /// The sole endpoint of a single value, or the start of a range.
    Start,

    /// The end of a range; single values have no such endpoint.
    End,
}

// Inclusive civil bounds are checked at construction; they own no selection or picker state.
#[derive(Clone, Copy)]
pub(crate) struct CivilDateBounds {
    pub(crate) min: DateValue,
    pub(crate) max: DateValue,
}

impl CivilDateBounds {
    pub(crate) fn new(min: DateValue, max: DateValue) -> Result<Self, DateTimeSelectionError> {
        validate_date(min)?;
        validate_date(max)?;

        // Component validity is established before checking bound order.
        if min > max {
            return Err(DateTimeSelectionError::InvalidDateBounds);
        }

        Ok(Self { min, max })
    }

    pub(crate) fn contains(self, date: DateValue) -> bool {
        self.min <= date && date <= self.max
    }

    pub(crate) fn month_allowed(self, year: i32, month: u8) -> bool {
        let Some(first) = DateValue::new(year, month, 1) else {
            return false;
        };

        let last = DateValue::new(year, month, days_in_month(year, month)).unwrap();
        first <= self.max && last >= self.min
    }

    pub(crate) fn view_date(self, date: DateValue) -> DateValue {
        date.clamp(self.min, self.max)
    }
}

/// Errors used by civil-value validation and its picker/state consumers.
///
/// Not every variant is produced by [`DateTimeSelection::validate`]; mode, availability,
/// step and bounds checks belong to their respective callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTimeSelectionError {
    /// Calendar components do not form a valid Gregorian date.
    InvalidDate,

    /// Hour, minute or present second is outside its accepted range.
    InvalidTime,

    /// A selection's shape does not match the required picker/state mode.
    ModeMismatch,

    /// The requested component/endpoint is absent from this selection.
    InvalidEndpoint,

    /// The endpoints violate the selection's inclusive or strict range ordering.
    InvalidRange,

    /// The owning availability check refuses the selection.
    Unavailable,

    /// A time availability check lacks an explicit date context.
    MissingDateContext,

    /// A range availability check lacks a complete interval policy.
    MissingRangePolicy,

    /// Selection increments do not fit the hour or minute column.
    InvalidStep,

    /// The minimum date follows the maximum date.
    InvalidDateBounds,

    /// A selection falls outside the caller's date bounds.
    OutsideDateBounds,
}

impl std::fmt::Display for DateTimeSelectionError {
    /// Writes the variant's existing fixed English diagnostic message.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidDate => "Invalid calendar date",
            Self::InvalidTime => "Invalid time of day",
            Self::ModeMismatch => "Selection does not match picker mode",
            Self::InvalidEndpoint => "This selection has no end boundary",
            Self::InvalidRange => "End must follow start",
            Self::Unavailable => "Selection is unavailable",
            Self::MissingDateContext => "Time availability requires an explicit date",
            Self::MissingRangePolicy => "Range availability requires a complete interval policy",
            Self::InvalidStep => "Selection increments must fit the hour or minute column",
            Self::InvalidDateBounds => "Minimum date must not follow maximum date",
            Self::OutsideDateBounds => "Selection is outside date bounds",
        })
    }
}

impl std::error::Error for DateTimeSelectionError {}

// Reconstruct raw public components rather than assuming a literal was checked.
fn validate_date(date: DateValue) -> Result<(), DateTimeSelectionError> {
    if DateValue::new(date.year, date.month, date.day) == Some(date) {
        Ok(())
    } else {
        Err(DateTimeSelectionError::InvalidDate)
    }
}

fn validate_time(time: TimeValue) -> Result<(), DateTimeSelectionError> {
    if time.hour < 24 && time.minute < 60 && time.second.is_none_or(|second| second < 60) {
        Ok(())
    } else {
        Err(DateTimeSelectionError::InvalidTime)
    }
}

impl DateTimeSelection {
    /// Returns the stored variant's mode without validating its components.
    pub fn mode(self) -> DateTimeMode {
        match self {
            Self::Date(_) => DateTimeMode::Date,
            Self::Time(_) => DateTimeMode::Time,
            Self::DateTime(_) => DateTimeMode::DateTime,
            Self::DateRange { .. } => DateTimeMode::DateRange,
            Self::DateTimeRange { .. } => DateTimeMode::DateTimeRange,
        }
    }

    /// Checks calendar/time components and the range convention for the stored variant.
    ///
    /// DateRange accepts `start <= end`. DateTimeRange requires a strictly later civil
    /// comparison key, treating absent seconds as zero. Single values validate their
    /// present components. No availability callback or picker-mode policy runs here.
    ///
    /// # Errors
    /// Returns [`DateTimeSelectionError::InvalidDate`],
    /// [`DateTimeSelectionError::InvalidTime`] or [`DateTimeSelectionError::InvalidRange`]
    /// according to the first failed component/order check.
    pub fn validate(self) -> Result<(), DateTimeSelectionError> {
        match self {
            Self::Date(date) => validate_date(date),
            Self::Time(time) => validate_time(time),
            Self::DateTime(value) => DateTimeValue::new(value.date, value.time).map(|_| ()),
            Self::DateRange { start, end } => {
                validate_date(start)?;
                validate_date(end)?;
                if start <= end { Ok(()) } else { Err(DateTimeSelectionError::InvalidRange) }
            }
            Self::DateTimeRange { start, end } => {
                DateTimeValue::new(start.date, start.time)?;
                DateTimeValue::new(end.date, end.time)?;
                if start.key() < end.key() { Ok(()) } else { Err(DateTimeSelectionError::InvalidRange) }
            }
        }
    }

    /// Copies the date component present at the requested endpoint.
    ///
    /// Single Date/DateTime values have only Start; both date-bearing ranges have Start
    /// and End. Returns `None` for structurally absent components, without validation.
    pub fn date(self, endpoint: DateTimeEndpoint) -> Option<DateValue> {
        match (self, endpoint) {
            (Self::Date(date), DateTimeEndpoint::Start) => Some(date),
            (Self::DateTime(value), DateTimeEndpoint::Start) => Some(value.date),
            (Self::DateRange { start, .. }, DateTimeEndpoint::Start) => Some(start),
            (Self::DateRange { end, .. }, DateTimeEndpoint::End) => Some(end),
            (Self::DateTimeRange { start, .. }, DateTimeEndpoint::Start) => Some(start.date),
            (Self::DateTimeRange { end, .. }, DateTimeEndpoint::End) => Some(end.date),
            _ => None,
        }
    }

    /// Copies the time component present at the requested endpoint.
    ///
    /// Single Time/DateTime values have only Start; DateTimeRange has both endpoints.
    /// Returns `None` for structurally absent components, without validation.
    pub fn time(self, endpoint: DateTimeEndpoint) -> Option<TimeValue> {
        match (self, endpoint) {
            (Self::Time(time), DateTimeEndpoint::Start) => Some(time),
            (Self::DateTime(value), DateTimeEndpoint::Start) => Some(value.time),
            (Self::DateTimeRange { start, .. }, DateTimeEndpoint::Start) => Some(start.time),
            (Self::DateTimeRange { end, .. }, DateTimeEndpoint::End) => Some(end.time),
            _ => None,
        }
    }

    // Replacement checks permit an intermediate reversed draft; full range validation is separate.
    pub(crate) fn with_date(self, endpoint: DateTimeEndpoint, date: DateValue) -> Result<Self, DateTimeSelectionError> {
        validate_date(date)?;

        Ok(match (self, endpoint) {
            (Self::Date(_), DateTimeEndpoint::Start) => Self::Date(date),
            (Self::DateTime(value), DateTimeEndpoint::Start) => Self::DateTime(DateTimeValue { date, ..value }),
            (Self::DateRange { end, .. }, DateTimeEndpoint::Start) => Self::DateRange { start: date, end },
            (Self::DateRange { start, .. }, DateTimeEndpoint::End) => Self::DateRange { start, end: date },
            (Self::DateTimeRange { start, end }, DateTimeEndpoint::Start) => Self::DateTimeRange {
                start: DateTimeValue { date, ..start },
                end,
            },
            (Self::DateTimeRange { start, end }, DateTimeEndpoint::End) => Self::DateTimeRange {
                start,
                end: DateTimeValue { date, ..end },
            },
            _ => return Err(DateTimeSelectionError::InvalidEndpoint),
        })
    }

    pub(crate) fn with_time(self, endpoint: DateTimeEndpoint, time: TimeValue) -> Result<Self, DateTimeSelectionError> {
        validate_time(time)?;

        Ok(match (self, endpoint) {
            (Self::Time(_), DateTimeEndpoint::Start) => Self::Time(time),
            (Self::DateTime(value), DateTimeEndpoint::Start) => Self::DateTime(DateTimeValue { time, ..value }),
            (Self::DateTimeRange { start, end }, DateTimeEndpoint::Start) => Self::DateTimeRange {
                start: DateTimeValue { time, ..start },
                end,
            },
            (Self::DateTimeRange { start, end }, DateTimeEndpoint::End) => Self::DateTimeRange {
                start,
                end: DateTimeValue { time, ..end },
            },
            _ => return Err(DateTimeSelectionError::InvalidEndpoint),
        })
    }
}

// Working edits remain separate from the last accepted committed selection.
pub(crate) struct DateTimeSelectionState {
    committed: DateTimeSelection,
    working:   DateTimeSelection,
}

impl DateTimeSelectionState {
    pub(crate) fn new(value: DateTimeSelection) -> Result<Self, DateTimeSelectionError> {
        value.validate()?;
        Ok(Self {
            committed: value,
            working:   value,
        })
    }

    pub(crate) fn committed(&self) -> DateTimeSelection {
        self.committed
    }

    pub(crate) fn working(&self) -> DateTimeSelection {
        self.working
    }

    pub(crate) fn set_working(&mut self, value: DateTimeSelection) -> Result<(), DateTimeSelectionError> {
        if self.committed.mode() != value.mode() {
            return Err(DateTimeSelectionError::ModeMismatch);
        }

        self.working = value;
        Ok(())
    }

    pub(crate) fn set_value(&mut self, value: DateTimeSelection) -> Result<(), DateTimeSelectionError> {
        value.validate()?;

        if self.committed.mode() != value.mode() {
            return Err(DateTimeSelectionError::ModeMismatch);
        }

        self.committed = value;
        self.working = value;

        Ok(())
    }

    pub(crate) fn commit(&mut self, is_available: impl FnOnce(DateTimeSelection) -> bool) -> Result<Option<DateTimeSelection>, DateTimeSelectionError> {
        self.working.validate()?;

        // Availability is consulted even when the working value is unchanged.
        if !is_available(self.working) {
            return Err(DateTimeSelectionError::Unavailable);
        }

        if self.committed == self.working {
            return Ok(None);
        }

        self.committed = self.working;

        Ok(Some(self.committed))
    }

    pub(crate) fn cancel(&mut self) {
        self.working = self.committed;
    }
}

// Calendar navigation changes only the viewed month, never a selected or committed value.
#[derive(Clone, Copy)]
pub(crate) struct CalendarView {
    pub(crate) year:      i32,
    pub(crate) month:     u8,
    pub(crate) first_dow: u8,
}

impl CalendarView {
    pub(crate) fn new(date: DateValue, first_dow: u8) -> Self {
        Self {
            year:      date.year,
            month:     date.month,
            first_dow: first_dow % 7,
        }
    }

    pub(crate) fn cells(self) -> [Option<DateValue>; 42] {
        let first = DateValue::new(self.year, self.month, 1);
        let Some(first) = first else {
            return [None; 42];
        };

        // Translate the weekday origin into the configured first-day column.
        let sunday_dow = (crate::model::time::day_of_week(first) + 1) % 7;
        let offset = (sunday_dow + 7 - self.first_dow) % 7;
        let count = days_in_month(self.year, self.month);

        std::array::from_fn(|index| {
            let day = index as i32 - offset as i32 + 1;
            if day > 0 && day <= count as i32 { DateValue::new(self.year, self.month, day as u8) } else { None }
        })
    }

    pub(crate) fn move_month(&mut self, delta: i32) {
        let total = self.year as i64 * 12 + self.month as i64 - 1 + delta as i64;
        let year = total.div_euclid(12);

        // Only a representable target year is written back to the view.
        if let Ok(year) = i32::try_from(year) {
            self.year = year;
            self.month = (total.rem_euclid(12) + 1) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(day: u8) -> DateValue {
        DateValue::new(2026, 10, day).unwrap()
    }
    fn value(day: u8, hour: u8, minute: u8) -> DateTimeValue {
        DateTimeValue::new(date(day), TimeValue::new(hour, minute, Some(17))).unwrap()
    }

    #[test]
    fn date_time_picker_values_preserve_all_modes_and_exact_times() {
        let selections = [
            DateTimeSelection::Date(date(10)),
            DateTimeSelection::Time(TimeValue::new(9, 7, Some(17))),
            DateTimeSelection::DateTime(value(10, 9, 7)),
            DateTimeSelection::DateRange {
                start: date(10),
                end:   date(10),
            },
            DateTimeSelection::DateTimeRange {
                start: value(10, 9, 7),
                end:   value(11, 10, 13),
            },
        ];
        for selection in selections {
            let mut state = DateTimeSelectionState::new(selection).unwrap();
            assert_eq!(state.working(), selection);
            assert_eq!(state.commit(|_| true), Ok(None));
            assert_eq!(state.committed(), selection);
        }
    }

    #[test]
    fn date_time_picker_range_never_swaps_or_commits_invalid_working_endpoints() {
        let initial = DateTimeSelection::DateTimeRange {
            start: value(10, 9, 7),
            end:   value(11, 10, 13),
        };
        let mut state = DateTimeSelectionState::new(initial).unwrap();
        let reversed = initial.with_date(DateTimeEndpoint::Start, date(12)).unwrap();
        state.set_working(reversed).unwrap();
        assert_eq!(state.working(), reversed);
        assert_eq!(state.commit(|_| true), Err(DateTimeSelectionError::InvalidRange));
        assert_eq!(state.committed(), initial);
        let repaired = reversed.with_date(DateTimeEndpoint::End, date(13)).unwrap();
        state.set_working(repaired).unwrap();
        assert_eq!(
            state.commit(|selection| {
                assert_eq!(selection, repaired);
                false
            }),
            Err(DateTimeSelectionError::Unavailable)
        );
        assert_eq!(state.committed(), initial);
        assert_eq!(state.commit(|_| true), Ok(Some(repaired)));
    }

    #[test]
    fn date_time_picker_cancel_is_explicit_and_component_edits_preserve_seconds() {
        let initial = DateTimeSelection::DateTime(value(10, 9, 7));
        let mut state = DateTimeSelectionState::new(initial).unwrap();
        let edited = initial.with_time(DateTimeEndpoint::Start, TimeValue::new(10, 7, Some(17))).unwrap();
        state.set_working(edited).unwrap();
        assert_eq!(state.committed(), initial);
        assert_eq!(state.working().time(DateTimeEndpoint::Start).unwrap().second, Some(17));
        state.cancel();
        assert_eq!(state.working(), initial);
    }

    #[test]
    fn date_time_picker_calendar_is_bounded_and_navigation_is_only_view_state() {
        let mut calendar = CalendarView::new(DateValue::new(2024, 2, 29).unwrap(), 1);
        let cells = calendar.cells();
        assert_eq!(cells.iter().flatten().count(), 29);
        assert_eq!(cells[3], DateValue::new(2024, 2, 1));
        calendar.move_month(12);
        assert_eq!((calendar.year, calendar.month), (2025, 2));
        assert_eq!(calendar.cells().iter().flatten().count(), 28);
        calendar.move_month(-14);
        assert_eq!((calendar.year, calendar.month), (2023, 12));
    }
}
