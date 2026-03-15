// RFC-HAL-273: TimePicker — Column-based time selection widget.
// Monolithic widget (no child composition). Renders hour:minute columns directly.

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
    pub hour: u8,   // 0..24
    pub minute: u8, // 0..60
}

impl TimeValue {
    pub fn new(hour: u8, minute: u8) -> Self {
        debug_assert!(hour < 24, "hour must be < 24, got {}", hour);
        debug_assert!(minute < 60, "minute must be < 60, got {}", minute);
        Self {
            hour: hour.min(23),
            minute: minute.min(59),
        }
    }

    pub fn format_24h(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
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
        format!("{}:{:02} {}", h, self.minute, ampm)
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
}

impl TimePicker {
    pub fn new(value: TimeValue) -> Self {
        Self {
            id: WidgetInternalId::new(),
            value,
            working: value,
            display_mode: TimeDisplayMode::H24,
            focused_column: TimeColumn::Hour,
            focused: false,
            embedded: false,
            on_commit: None,
            digit_buffer: None,
            cached_width: Cell::new(0.0),
        }
    }

    pub fn with_display_mode(mut self, mode: TimeDisplayMode) -> Self {
        self.display_mode = mode;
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
            TimeColumn::AmPm => RectF::new(
                rect.x + geom.column_width * 2.0 + geom.separator_width,
                rect.y,
                geom.ampm_width,
                rect.height,
            ),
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

        // Colon separator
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

        // AM/PM text (if H12)
        if self.display_mode == TimeDisplayMode::H12 {
            let ampm_text = self.display_ampm();
            let ampm_run = cx.text_engine.shape(ampm_text, font_size);
            let ampm_x = rect.x
                + geom.column_width * 2.0
                + geom.separator_width
                + (geom.ampm_width - ampm_run.width) * 0.5;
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

    fn advance_column(&mut self) {
        self.focused_column = match self.focused_column {
            TimeColumn::Hour => TimeColumn::Minute,
            TimeColumn::Minute => {
                if self.display_mode == TimeDisplayMode::H12 {
                    TimeColumn::AmPm
                } else {
                    TimeColumn::Hour
                }
            }
            TimeColumn::AmPm => TimeColumn::Hour,
        };
    }

    fn retreat_column(&mut self) {
        self.focused_column = match self.focused_column {
            TimeColumn::Hour => {
                if self.display_mode == TimeDisplayMode::H12 {
                    TimeColumn::AmPm
                } else {
                    TimeColumn::Minute
                }
            }
            TimeColumn::Minute => TimeColumn::Hour,
            TimeColumn::AmPm => TimeColumn::Minute,
        };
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
            TimeColumn::AmPm => {
                // Toggle AM/PM: flip 12 hours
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
            TimeColumn::AmPm => {
                self.working.hour = (self.working.hour + 12) % 24;
            }
        }
    }

    fn apply_digit(&mut self, digit: u8) {
        if let Some(first) = self.digit_buffer.take() {
            let combined = first * 10 + digit;
            match self.focused_column {
                TimeColumn::Hour => {
                    if combined < 24 {
                        self.working.hour = combined;
                        self.advance_column();
                    }
                    // else ignore second digit
                }
                TimeColumn::Minute => {
                    if combined < 60 {
                        self.working.minute = combined;
                        self.advance_column();
                    }
                }
                TimeColumn::AmPm => {}
            }
        } else {
            self.digit_buffer = Some(digit);
        }
    }

    fn flush_digit_buffer(&mut self) {
        if let Some(d) = self.digit_buffer.take() {
            match self.focused_column {
                TimeColumn::Hour => {
                    if d < 24 {
                        self.working.hour = d;
                    }
                }
                TimeColumn::Minute => {
                    if d < 60 {
                        self.working.minute = d;
                    }
                }
                TimeColumn::AmPm => {}
            }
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

    fn display_ampm(&self) -> &'static str {
        if self.working.hour < 12 { "AM" } else { "PM" }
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
        if self.display_mode == TimeDisplayMode::H12 {
            w += geom.ampm_width;
        }
        let h = geom.column_height;
        self.cached_width.set(w);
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
                        // Click on a column → set focused_column
                        // We don't have theme access in EventContext, so use cached width to estimate columns.
                        // Approximate: total_width / num_columns
                        let total_w = self.cached_width.get();
                        if total_w <= 0.0 {
                            return false;
                        }
                        let num_cols = if self.display_mode == TimeDisplayMode::H12 {
                            3.0
                        } else {
                            2.0
                        };
                        let col_w = total_w / num_cols;
                        let col_idx = (lx / col_w) as usize;
                        self.focused_column = match col_idx {
                            0 => TimeColumn::Hour,
                            1 => TimeColumn::Minute,
                            _ => {
                                if self.display_mode == TimeDisplayMode::H12 {
                                    TimeColumn::AmPm
                                } else {
                                    TimeColumn::Minute
                                }
                            }
                        };
                        self.flush_digit_buffer();
                        true
                    }
                    PointerEventKind::Scroll { delta_y, .. } => {
                        // Scroll adjusts column under cursor
                        let total_w = self.cached_width.get();
                        if total_w <= 0.0 {
                            return false;
                        }
                        let num_cols = if self.display_mode == TimeDisplayMode::H12 {
                            3.0
                        } else {
                            2.0
                        };
                        let col_w = total_w / num_cols;
                        let col_idx = (lx / col_w) as usize;
                        let prev_col = self.focused_column;
                        self.focused_column = match col_idx {
                            0 => TimeColumn::Hour,
                            1 => TimeColumn::Minute,
                            _ => {
                                if self.display_mode == TimeDisplayMode::H12 {
                                    TimeColumn::AmPm
                                } else {
                                    TimeColumn::Minute
                                }
                            }
                        };
                        if delta_y < 0.0 {
                            self.increment_column();
                        } else if delta_y > 0.0 {
                            self.decrement_column();
                        }
                        self.focused_column = prev_col;
                        true
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down => {
                self.flush_digit_buffer();
                match ke.key_code {
                    KeyCode::Left => {
                        self.retreat_column();
                        true
                    }
                    KeyCode::Right => {
                        self.advance_column();
                        true
                    }
                    KeyCode::Tab => {
                        if ke.modifiers.shift {
                            self.retreat_column();
                        } else {
                            self.advance_column();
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
