//! Civil time-of-day values and fixed formatting (Implemented SPEC-HAL-273).
//!
//! Display selection does not change the stored 24-hour civil components.
//! These values do not read a clock, convert time zones, use locale, or parse input.

// SPEC-HAL-334 §3.2: TimeValue — timezone-neutral civil time of day.
// Relocated verbatim from widgets/time_picker.rs. Semantics per SPEC-HAL-273.
// That relocation reference does not adopt Draft HAL-334 or HAL-273A.

/// Construction-time display selection, independent of stored civil components.
///
/// [`Self::H24`] is the default. [`Self::H12`] changes presentation while
/// [`TimeValue::hour`] remains a 24-hour civil component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeDisplayMode {
    /// 24-hour presentation (default).
    #[default]
    H24,

    /// 12-hour presentation with AM/PM, without changing the stored hour.
    H12,
}

/// Civil time-of-day components with a stored 24-hour hour.
///
/// This is a Copy/Clone value without interior mutability, but its public fields are
/// writable. Direct struct construction and field assignment bypass [`Self::new`];
/// the documented civil ranges are not automatic validation of raw fields.
///
/// Absent seconds (`None`) differ from present zero seconds (`Some(0)`). The
/// formatters read current fields without validating them, reading a clock,
/// converting zones, using locale, or parsing input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeValue {
    /// Intended civil hour range: `0..24`, with exclusive upper bound.
    pub hour: u8,

    /// Intended civil minute range: `0..60`, with exclusive upper bound.
    pub minute: u8,

    /// Intended second range: `0..60` if present, with exclusive upper bound.
    /// `None` omits seconds; `Some(0)` preserves a present zero component.
    pub second: Option<u8>,
}

impl TimeValue {
    /// Constructs components using debug assertions followed by upper caps.
    ///
    /// After the assertion stage, hour uses `min(23)` and minute/present second
    /// use `min(59)`. Seconds remain absent for `None`; components are not wrapped.
    ///
    /// # Panics
    ///
    /// With debug assertions enabled, hour at least 24 or minute/present second
    /// at least 60 triggers the existing assertion before any caps are applied.
    pub fn new(hour: u8, minute: u8, second: Option<u8>) -> Self {
        debug_assert!(hour < 24, "hour must be < 24, got {}", hour);
        debug_assert!(minute < 60, "minute must be < 60, got {}", minute);

        if let Some(s) = second {
            debug_assert!(s < 60, "second must be < 60, got {}", s);
        }

        Self {
            hour:   hour.min(23),
            minute: minute.min(59),
            second: second.map(|s| s.min(59)),
        }
    }

    /// Formats stored components with colons and minimum two-digit fields.
    ///
    /// Seconds appear only when present: `Some(0)` includes `00`, while `None`
    /// omits that component and its separator. Stored fields are not validated;
    /// this is fixed formatting, without clock, time-zone, locale, or parsing work.
    pub fn format_24h(&self) -> String {
        match self.second {
            Some(s) => format!("{:02}:{:02}:{:02}", self.hour, self.minute, s),
            None => format!("{:02}:{:02}", self.hour, self.minute),
        }
    }

    /// Formats stored fields with the current 12-hour mapping and fixed English AM/PM.
    ///
    /// The hour is not zero-padded; minutes and optional seconds use minimum
    /// two-digit fields separated by colons. Seconds appear only when present.
    /// Fields are not validated, and no clock, time-zone, locale, or parsing
    /// operation is performed.
    pub fn format_12h(&self) -> String {
        let (h, ampm) = if self.hour == 0 {
            (12, "AM")
        } else if self.hour < 12 {
            (self.hour, "AM")
        } else if self.hour == 12 {
            (12, "PM")
        } else {
            (self.hour - 12, "PM")
        };

        match self.second {
            Some(s) => format!("{}:{:02}:{:02} {}", h, self.minute, s, ampm),
            None => format!("{}:{:02} {}", h, self.minute, ampm),
        }
    }

    /// Returns the stored `hour < 12` comparison, without validation or a clock query.
    pub fn is_am(&self) -> bool {
        self.hour < 12
    }
}
