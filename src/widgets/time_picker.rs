// RFC-HAL-273: TimePicker — Column-based time selection widget.
// Monolithic widget (no child composition). Renders hour:minute[:second] columns directly.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, LAYER_OVERLAY, TextBackgroundSpan};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Time of day value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeValue {
    pub hour: u8,           // 0..24
    pub minute: u8,         // 0..60
    pub second: Option<u8>, // 0..60, if present
}

impl TimeValue {
    pub fn new(hour: u8, minute: u8, second: Option<u8>) -> Self {
        debug_assert!(hour < 24, "hour must be < 24, got {}", hour);
        debug_assert!(minute < 60, "minute must be < 60, got {}", minute);
        if let Some(s) = second {
            debug_assert!(s < 60, "second must be < 60, got {}", s);
        }
        Self {
            hour: hour.min(23),
            minute: minute.min(59),
            second: second.map(|s| s.min(59)),
        }
    }

    pub fn format_24h(&self) -> String {
        match self.second {
            Some(s) => format!("{:02}:{:02}:{:02}", self.hour, self.minute, s),
            None => format!("{:02}:{:02}", self.hour, self.minute),
        }
    }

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

    pub fn is_am(&self) -> bool {
        self.hour < 12
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeDisplayMode {
    #[default]
    H24,
    H12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeColumn {
    Hour,
    Minute,
    Second,
    AmPm,
}

pub struct TimePicker {
    id: WidgetInternalId,
    /// Committed value.
    value: TimeValue,
    /// Working value (uncommitted, modified by user interaction).
    working: TimeValue,
    /// Display mode.
    display_mode: TimeDisplayMode,
    /// Whether to show the seconds column.
    show_seconds: bool,
    /// Which column has focus.
    focused_column: TimeColumn,
    /// Whether the widget has keyboard focus.
    focused: bool,
    /// Whether in embedded mode (inside a popup).
    embedded: bool,
    /// Callback fired on commit.
    on_commit: Option<Box<dyn FnMut(TimeValue)>>,
    /// Digit entry buffer for direct typing.
    digit_buffer: Option<u8>,
    /// Cached layout width for event handling.
    cached_width: Cell<f32>,
    /// Cached column geometry for column_at_x (EventContext has no theme).
    cached_column_width: Cell<f32>,
    cached_separator_width: Cell<f32>,
    cached_ampm_width: Cell<f32>,
}

impl TimePicker {
    pub fn new(value: TimeValue) -> Self {
        Self {
            id: WidgetInternalId::new(),
            value,
            working: value,
            display_mode: TimeDisplayMode::H24,
            show_seconds: false,
            focused_column: TimeColumn::Hour,
            focused: false,
            embedded: false,
            on_commit: None,
            digit_buffer: None,
            cached_width: Cell::new(0.0),
            cached_column_width: Cell::new(0.0),
            cached_separator_width: Cell::new(0.0),
            cached_ampm_width: Cell::new(0.0),
        }
    }

    pub fn with_display_mode(mut self, mode: TimeDisplayMode) -> Self {
        self.display_mode = mode;
        self
    }

    pub fn with_seconds(mut self, show: bool) -> Self {
        self.show_seconds = show;
        self
    }

    pub fn with_embedded(mut self, embedded: bool) -> Self {
        self.embedded = embedded;
        self
    }

    pub fn on_commit(mut self, f: impl FnMut(TimeValue) + 'static) -> Self {
        self.on_commit = Some(Box::new(f));
        self
    }

    pub fn value(&self) -> TimeValue {
        self.value
    }

    pub fn working(&self) -> TimeValue {
        self.working
    }

    pub fn set_value(&mut self, v: TimeValue) {
        self.value = v;
        self.working = v;
    }

    /// Base z-layer offset. When embedded in a popup overlay, uses LAYER_OVERLAY + 2
    /// to render above the backdrop (LAYER_OVERLAY) and popup background (LAYER_OVERLAY + 1).
    fn base_layer(&self) -> u32 {
        if self.embedded {
            LAYER_OVERLAY + 2
        } else {
            LAYER_CONTENT
        }
    }

    /// Returns the ordered list of active columns based on configuration.
    fn active_columns(&self) -> Vec<TimeColumn> {
        let mut cols = vec![TimeColumn::Hour, TimeColumn::Minute];
        if self.show_seconds {
            cols.push(TimeColumn::Second);
        }
        if self.display_mode == TimeDisplayMode::H12 {
            cols.push(TimeColumn::AmPm);
        }
        cols
    }

    /// Paint when used standalone (not in popup). Uses push_rect for backgrounds.
    fn paint_standalone(&self, cx: &mut PaintContext, rect: RectF) {
        let t = cx.theme;
        let geom = &t.geometry.time_picker;

        // 1. Background
        cx.scene
            .push_rect(rect, t.colors.surfaces.content, LAYER_CONTENT, None);

        // 2. Focused column highlight
        if self.focused {
            let highlight_rect = self.highlight_rect(rect, geom);
            cx.scene.push_rect(
                highlight_rect,
                t.colors.surfaces.level2,
                LAYER_CONTENT + 1,
                None,
            );
        }

        // 3-6. Text content
        self.paint_text_content(cx, rect, LAYER_CONTENT + 2);

        // 7. Border
        cx.scene
            .push_border_rect(rect, t.colors.borders.default, 1.0, LAYER_CONTENT + 3, None);
    }

    /// Paint when embedded in a popup overlay. ALL content goes through text pipeline
    /// because the overlay pass has no text rendering section.
    fn paint_embedded(&self, cx: &mut PaintContext, rect: RectF) {
        let t = cx.theme;
        let geom = &t.geometry.time_picker;
        let base = self.base_layer();
        let font_size = t.typography.font_size;

        // 1. Column highlight via TextBackgroundSpan (skip background — popup blocker provides it)
        if self.focused {
            let hr = self.highlight_rect(rect, geom);
            let dummy_run = cx.text_engine.shape(" ", font_size);
            cx.scene.push_text_with_backgrounds(
                &dummy_run,
                hr.x,
                hr.y,
                Color::TRANSPARENT,
                vec![TextBackgroundSpan {
                    x_offset: 0.0,
                    y_offset: 0.0,
                    width: hr.width,
                    height: hr.height,
                    color: t.colors.surfaces.level2,
                }],
                base + 1,
                None,
            );
        }

        // 2-5. Text content (already uses push_text_with_backgrounds)
        self.paint_text_content(cx, rect, base + 2);

        // No border when embedded — popup frame provides it
    }

    fn highlight_rect(&self, rect: RectF, geom: &crate::core::theme::TimePickerGeometry) -> RectF {
        match self.focused_column {
            TimeColumn::Hour => RectF::new(rect.x, rect.y, geom.column_width, rect.height),
            TimeColumn::Minute => RectF::new(
                rect.x + geom.column_width + geom.separator_width,
                rect.y,
                geom.column_width,
                rect.height,
            ),
            TimeColumn::Second => RectF::new(
                rect.x + geom.column_width * 2.0 + geom.separator_width * 2.0,
                rect.y,
                geom.column_width,
                rect.height,
            ),
            TimeColumn::AmPm => {
                let base_x = if self.show_seconds {
                    rect.x + geom.column_width * 3.0 + geom.separator_width * 2.0
                } else {
                    rect.x + geom.column_width * 2.0 + geom.separator_width
                };
                RectF::new(base_x, rect.y, geom.ampm_width, rect.height)
            }
        }
    }

    fn paint_text_content(&self, cx: &mut PaintContext, rect: RectF, text_z: u32) {
        let t = cx.theme;
        let geom = &t.geometry.time_picker;
        let font_size = t.typography.font_size;
        let metrics = cx.text_engine.font_metrics(font_size);
        let baseline_y = rect.y
            + compute_control_text_baseline_y(
                rect.height,
                metrics.ascent,
                metrics.descent,
                t.typography.baseline_offset,
            );
        let label_y = baseline_y - metrics.ascent;

        // Hour column text
        let hour_text = self.display_hour();
        let hour_run = cx.text_engine.shape(&hour_text, font_size);
        let hour_x = rect.x + (geom.column_width - hour_run.width) * 0.5;
        cx.scene.push_text_with_backgrounds(
            &hour_run,
            hour_x,
            label_y,
            t.colors.typography.primary,
            vec![],
            text_z,
            None,
        );

        // Colon separator (hour:minute)
        let colon_run = cx.text_engine.shape(":", font_size);
        let colon_x = rect.x + geom.column_width + (geom.separator_width - colon_run.width) * 0.5;
        cx.scene.push_text_with_backgrounds(
            &colon_run,
            colon_x,
            label_y,
            t.colors.typography.secondary,
            vec![],
            text_z,
            None,
        );

        // Minute column text
        let minute_text = self.display_minute();
        let minute_run = cx.text_engine.shape(&minute_text, font_size);
        let minute_x = rect.x
            + geom.column_width
            + geom.separator_width
            + (geom.column_width - minute_run.width) * 0.5;
        cx.scene.push_text_with_backgrounds(
            &minute_run,
            minute_x,
            label_y,
            t.colors.typography.primary,
            vec![],
            text_z,
            None,
        );

        // Track x offset after minute column
        let mut after_minute_x = rect.x + geom.column_width * 2.0 + geom.separator_width;

        // Second column (if enabled)
        if self.show_seconds {
            // Second colon separator
            let colon2_x = after_minute_x + (geom.separator_width - colon_run.width) * 0.5;
            cx.scene.push_text_with_backgrounds(
                &colon_run,
                colon2_x,
                label_y,
                t.colors.typography.secondary,
                vec![],
                text_z,
                None,
            );

            // Second column text
            let second_text = self.display_second();
            let second_run = cx.text_engine.shape(&second_text, font_size);
            let second_x = after_minute_x
                + geom.separator_width
                + (geom.column_width - second_run.width) * 0.5;
            cx.scene.push_text_with_backgrounds(
                &second_run,
                second_x,
                label_y,
                t.colors.typography.primary,
                vec![],
                text_z,
                None,
            );

            after_minute_x += geom.separator_width + geom.column_width;
        }

        // AM/PM text (if H12)
        if self.display_mode == TimeDisplayMode::H12 {
            let ampm_text = self.display_ampm();
            let ampm_run = cx.text_engine.shape(ampm_text, font_size);
            let ampm_x = after_minute_x + (geom.ampm_width - ampm_run.width) * 0.5;
            let ampm_color = if self.focused && self.focused_column == TimeColumn::AmPm {
                t.colors.typography.primary
            } else {
                t.colors.typography.secondary
            };
            cx.scene.push_text_with_backgrounds(
                &ampm_run,
                ampm_x,
                label_y,
                ampm_color,
                vec![],
                text_z,
                None,
            );
        }
    }

    fn commit(&mut self) {
        self.value = self.working;
        if let Some(ref mut cb) = self.on_commit {
            cb(self.value);
        }
    }

    /// Advance to next column. Returns false if already at last column.
    fn advance_column(&mut self) -> bool {
        let cols = self.active_columns();
        if let Some(idx) = cols.iter().position(|c| *c == self.focused_column) {
            if idx + 1 < cols.len() {
                self.focused_column = cols[idx + 1];
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    /// Retreat to previous column. Returns false if already at first column.
    fn retreat_column(&mut self) -> bool {
        let cols = self.active_columns();
        if let Some(idx) = cols.iter().position(|c| *c == self.focused_column) {
            if idx > 0 {
                self.focused_column = cols[idx - 1];
                true
            } else {
                false
            }
        } else {
            false
        }
    }

    fn increment_column(&mut self) {
        match self.focused_column {
            TimeColumn::Hour => {
                self.working.hour = if self.working.hour >= 23 {
                    0
                } else {
                    self.working.hour + 1
                };
            }
            TimeColumn::Minute => {
                self.working.minute = if self.working.minute >= 59 {
                    0
                } else {
                    self.working.minute + 1
                };
            }
            TimeColumn::Second => {
                let s = self.working.second.unwrap_or(0);
                self.working.second = Some(if s >= 59 { 0 } else { s + 1 });
            }
            TimeColumn::AmPm => {
                self.working.hour = (self.working.hour + 12) % 24;
            }
        }
    }

    fn decrement_column(&mut self) {
        match self.focused_column {
            TimeColumn::Hour => {
                self.working.hour = if self.working.hour == 0 {
                    23
                } else {
                    self.working.hour - 1
                };
            }
            TimeColumn::Minute => {
                self.working.minute = if self.working.minute == 0 {
                    59
                } else {
                    self.working.minute - 1
                };
            }
            TimeColumn::Second => {
                let s = self.working.second.unwrap_or(0);
                self.working.second = Some(if s == 0 { 59 } else { s - 1 });
            }
            TimeColumn::AmPm => {
                self.working.hour = (self.working.hour + 12) % 24;
            }
        }
    }

    fn apply_digit(&mut self, digit: u8) {
        if let Some(first) = self.digit_buffer {
            let value = first * 10 + digit;
            let valid = match self.focused_column {
                TimeColumn::Hour => {
                    if self.display_mode == TimeDisplayMode::H12 {
                        value >= 1 && value <= 12
                    } else {
                        value < 24
                    }
                }
                TimeColumn::Minute | TimeColumn::Second => value < 60,
                TimeColumn::AmPm => false,
            };
            if valid {
                match self.focused_column {
                    TimeColumn::Hour => {
                        if self.display_mode == TimeDisplayMode::H12 {
                            let is_pm = self.working.hour >= 12;
                            let mut h24 = value;
                            if value == 12 {
                                h24 = 0;
                            }
                            if is_pm {
                                h24 += 12;
                            }
                            self.working.hour = h24.min(23);
                        } else {
                            self.working.hour = value;
                        }
                    }
                    TimeColumn::Minute => self.working.minute = value,
                    TimeColumn::Second => {
                        self.working.second = Some(value);
                    }
                    TimeColumn::AmPm => {}
                }
                self.digit_buffer = None;
                // Auto-advance to next column (INV-273-D3)
                self.advance_column();
            }
            // else: second digit invalid — ignore it, keep first digit in buffer
        } else {
            // First digit — store in buffer
            // AmPm doesn't accept digits
            if self.focused_column == TimeColumn::AmPm {
                return;
            }
            self.digit_buffer = Some(digit);
        }
    }

    fn flush_digit_buffer(&mut self) {
        if let Some(digit) = self.digit_buffer.take() {
            match self.focused_column {
                TimeColumn::Hour => {
                    if self.display_mode == TimeDisplayMode::H12 {
                        let is_pm = self.working.hour >= 12;
                        let mut h24 = digit;
                        if is_pm {
                            h24 += 12;
                        }
                        self.working.hour = h24.min(23);
                    } else {
                        self.working.hour = digit;
                    }
                }
                TimeColumn::Minute => self.working.minute = digit,
                TimeColumn::Second => {
                    self.working.second = Some(digit);
                }
                TimeColumn::AmPm => {}
            }
            // NO auto-advance on single digit (INV-273-D5)
        }
    }

    fn display_hour(&self) -> String {
        match self.display_mode {
            TimeDisplayMode::H24 => format!("{:02}", self.working.hour),
            TimeDisplayMode::H12 => {
                let h = if self.working.hour == 0 {
                    12
                } else if self.working.hour > 12 {
                    self.working.hour - 12
                } else {
                    self.working.hour
                };
                format!("{:2}", h)
            }
        }
    }

    fn display_minute(&self) -> String {
        format!("{:02}", self.working.minute)
    }

    fn display_second(&self) -> String {
        format!("{:02}", self.working.second.unwrap_or(0))
    }

    fn display_ampm(&self) -> &'static str {
        if self.working.hour < 12 { "AM" } else { "PM" }
    }

    /// Determine which column a local x coordinate falls in, using cached geometry.
    fn column_at_x(&self, local_x: f32) -> Option<TimeColumn> {
        let cw = self.cached_column_width.get();
        let sw = self.cached_separator_width.get();
        let aw = self.cached_ampm_width.get();

        let mut x = 0.0;
        // Hour
        if local_x < x + cw {
            return Some(TimeColumn::Hour);
        }
        x += cw + sw;
        // Minute
        if local_x < x + cw {
            return Some(TimeColumn::Minute);
        }
        x += cw;
        // Second (if visible)
        if self.show_seconds {
            x += sw;
            if local_x < x + cw {
                return Some(TimeColumn::Second);
            }
            x += cw;
        }
        // AmPm (if H12)
        if self.display_mode == TimeDisplayMode::H12 {
            if local_x < x + aw {
                return Some(TimeColumn::AmPm);
            }
        }
        None
    }
}

impl WidgetDowncast for TimePicker {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TimePicker {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.time_picker;
        let mut w = geom.column_width * 2.0 + geom.separator_width;
        if self.show_seconds {
            w += geom.separator_width + geom.column_width;
        }
        if self.display_mode == TimeDisplayMode::H12 {
            w += geom.ampm_width;
        }
        let h = geom.column_height;
        self.cached_width.set(w);
        self.cached_column_width.set(geom.column_width);
        self.cached_separator_width.set(geom.separator_width);
        self.cached_ampm_width.set(geom.ampm_width);
        let width = w.max(constraints.min_width).min(constraints.max_width);
        let height = h.max(constraints.min_height).min(constraints.max_height);
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.embedded {
            self.paint_embedded(cx, rect);
        } else {
            self.paint_standalone(cx, rect);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let (lx, _ly) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Down => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if let Some(col) = self.column_at_x(lx) {
                            self.flush_digit_buffer();
                            self.focused_column = col;
                            true
                        } else {
                            false
                        }
                    }
                    PointerEventKind::Scroll { delta_y, .. } => {
                        if let Some(col) = self.column_at_x(lx) {
                            self.flush_digit_buffer();
                            let prev_col = self.focused_column;
                            self.focused_column = col;
                            if delta_y < 0.0 {
                                self.increment_column();
                            } else if delta_y > 0.0 {
                                self.decrement_column();
                            }
                            self.focused_column = prev_col;
                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down => {
                self.flush_digit_buffer();
                match ke.key_code {
                    KeyCode::Left => {
                        if !self.retreat_column() {
                            let cols = self.active_columns();
                            self.focused_column = *cols.last().unwrap();
                        }
                        true
                    }
                    KeyCode::Right => {
                        if !self.advance_column() {
                            let cols = self.active_columns();
                            self.focused_column = cols[0];
                        }
                        true
                    }
                    KeyCode::Tab => {
                        if ke.modifiers.shift {
                            if !self.retreat_column() {
                                return false; // don't consume — let Tab propagate to focus system
                            }
                        } else {
                            if !self.advance_column() {
                                return false; // don't consume — let Tab propagate
                            }
                        }
                        true
                    }
                    KeyCode::Up => {
                        self.increment_column();
                        true
                    }
                    KeyCode::Down => {
                        self.decrement_column();
                        true
                    }
                    KeyCode::Enter => {
                        self.commit();
                        true
                    }
                    KeyCode::Escape => {
                        self.working = self.value;
                        self.digit_buffer = None;
                        true
                    }
                    _ => false,
                }
            }
            Event::Text(te) => {
                // Digit typing
                if te.modifiers.ctrl || te.modifiers.alt || te.modifiers.meta {
                    return false;
                }
                if let Some(ch) = te.text.chars().next() {
                    if let Some(digit) = ch.to_digit(10) {
                        self.apply_digit(digit as u8);
                        return true;
                    } else {
                        // Non-digit key — flush buffer
                        self.flush_digit_buffer();
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        self.focused_column = TimeColumn::Hour;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.flush_digit_buffer();
    }

    fn wants_scroll(&self) -> bool {
        true
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "TimePicker"
    }
}
