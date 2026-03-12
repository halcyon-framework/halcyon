// DatePickerField — Trigger surface + anchored popup for DatePickerWidget.
// Follows ComboBox/DropdownMenu overlay pattern.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::LAYER_CONTENT;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::model::date_value::DateValue;
use crate::model::form_binder::ChangeWriter;
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
use crate::widgets::date_picker::{
    DATEPICKER_H, DATEPICKER_W, DateMark, DatePickerState, DatePickerWidget, DatePolicy,
};
use crate::widgets::trigger_chrome::{
    TriggerChromeAdornments, TriggerChromeFlags, paint_trigger_chrome,
};

const TRIGGER_HEIGHT: f32 = 30.0;

pub struct DatePickerField {
    id: WidgetInternalId,
    picker: DatePickerWidget,
    popup_open: bool,
    focused: bool,
    hovered: bool,
    placeholder: String,
    cached_trigger_rect: Cell<RectF>,
}

impl DatePickerField {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            picker: DatePickerWidget::new(None, None, None, 0).with_embedded(true),
            popup_open: false,
            focused: false,
            hovered: false,
            placeholder: String::new(),
            cached_trigger_rect: Cell::new(RectF::zero()),
        }
    }

    pub fn with_today(mut self, today: DateValue) -> Self {
        self.picker = self.picker.with_today(today);
        self
    }

    pub fn with_state(mut self, state: DatePickerState) -> Self {
        *self.picker.state_mut() = state;
        self
    }

    pub fn with_policy(mut self, policy: DatePolicy) -> Self {
        self.picker = self.picker.with_policy(policy);
        self
    }

    pub fn with_marks(mut self, marks: Vec<DateMark>) -> Self {
        self.picker = self.picker.with_marks(marks);
        self
    }

    pub fn with_binding(mut self, key: &str, writer: ChangeWriter) -> Self {
        self.picker = self.picker.with_binding(key, writer);
        self
    }

    pub fn with_placeholder(mut self, s: &str) -> Self {
        self.placeholder = s.to_string();
        self
    }

    pub fn state(&self) -> &DatePickerState {
        self.picker.state()
    }

    pub fn state_mut(&mut self) -> &mut DatePickerState {
        self.picker.state_mut()
    }
}

impl WidgetDowncast for DatePickerField {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DatePickerField {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Run picker layout so cell_rects are populated for paint_overlay
        let picker_constraints = Constraints {
            min_width: DATEPICKER_W,
            max_width: DATEPICKER_W,
            min_height: DATEPICKER_H,
            max_height: DATEPICKER_H,
        };
        self.picker.layout(cx, picker_constraints, &[]);

        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            DATEPICKER_W
        };
        LayoutResult::fit(Size::new(width, TRIGGER_HEIGHT))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.cached_trigger_rect.set(rect);

        let label = if self.popup_open {
            String::new()
        } else {
            self.picker
                .state()
                .selected()
                .map(|d| d.to_iso8601())
                .unwrap_or_else(|| self.placeholder.clone())
        };

        paint_trigger_chrome(
            cx,
            rect,
            &label,
            &TriggerChromeFlags {
                enabled: true,
                hovered: self.hovered,
                pressed: false,
                focused: self.focused,
                open: self.popup_open,
            },
            &TriggerChromeAdornments { caret: true },
        );

        // Icon placeholder: small rounded rect on the right side of trigger
        let icon_size = 12.0;
        let icon_margin = 8.0;
        let caret_space = 20.0; // leave room for caret
        let icon_x = rect.x + rect.width - icon_margin - caret_space - icon_size;
        let icon_y = rect.y + (rect.height - icon_size) * 0.5;
        let icon_rect = RectF::new(icon_x, icon_y, icon_size, icon_size);
        cx.scene.push_rect(
            icon_rect,
            cx.theme.colors.typography.muted,
            LAYER_CONTENT + 1,
            None,
        );
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.popup_open {
            return;
        }

        let popup_rect = RectF::new(rect.x, rect.y + rect.height, DATEPICKER_W, DATEPICKER_H);

        // Full-window backdrop for click-away dismissal (registered first, checked last)
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: RectF::new(0.0, 0.0, 100_000.0, 100_000.0),
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup region (registered second, checked first)
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: popup_rect,
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Run picker layout so cell_rects are populated for the popup rect
        // (picker.paint relies on layout having been called)
        // Note: layout is called on &mut self but paint_overlay is &self,
        // so we rely on layout having been called during the layout pass.

        // Delegate to picker's paint
        self.picker.paint(cx, popup_rect, &[]);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Move => {
                        if self.popup_open && ly > TRIGGER_HEIGHT {
                            // Inside popup — forward to picker with translated coords
                            let mut translated = pe.clone();
                            translated.local_pos = (lx, ly - TRIGGER_HEIGHT);
                            let consumed = self.picker.handle_event(
                                cx,
                                &Event::Pointer(translated),
                                EventPhase::Target,
                            );
                            return consumed;
                        }
                        self.hovered = ly >= 0.0 && ly < TRIGGER_HEIGHT;
                        true
                    }
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if self.popup_open {
                            if ly > TRIGGER_HEIGHT
                                && ly < TRIGGER_HEIGHT + DATEPICKER_H
                                && lx >= 0.0
                                && lx < DATEPICKER_W
                            {
                                // Inside popup — forward to picker with translated coords
                                let mut translated = pe.clone();
                                translated.local_pos = (lx, ly - TRIGGER_HEIGHT);
                                let consumed = self.picker.handle_event(
                                    cx,
                                    &Event::Pointer(translated),
                                    EventPhase::Target,
                                );
                                // Drain dirty flag but do NOT close popup on click
                                self.picker.state_mut().take_changed();
                                return consumed;
                            } else {
                                // Outside popup — dismiss (backdrop click)
                                self.popup_open = false;
                                return true;
                            }
                        } else {
                            self.popup_open = true;
                            cx.request_keyboard_capture();
                            return true;
                        }
                    }
                    PointerEventKind::Up => {
                        if self.popup_open && ly > TRIGGER_HEIGHT {
                            let mut translated = pe.clone();
                            translated.local_pos = (lx, ly - TRIGGER_HEIGHT);
                            return self.picker.handle_event(
                                cx,
                                &Event::Pointer(translated),
                                EventPhase::Target,
                            );
                        }
                        false
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down && self.popup_open => {
                if ke.key_code == KeyCode::Escape {
                    self.popup_open = false;
                    cx.release_keyboard_capture();
                    return true;
                }
                if ke.key_code == KeyCode::Enter {
                    // If year-jump buffer is active, forward to picker (partial commit).
                    // Otherwise treat Enter as field commit — close popup.
                    let consumed = self.picker.handle_event(cx, event, EventPhase::Target);
                    self.picker.state_mut().take_changed(); // drain
                    if !self.picker.is_year_jump_active() {
                        self.popup_open = false;
                        cx.release_keyboard_capture();
                    }
                    return consumed || true;
                }
                // All other keys: forward to picker
                self.picker.handle_event(cx, event, EventPhase::Target)
            }
            Event::Key(ke) if ke.is_down => {
                if ke.key_code == KeyCode::Enter || ke.key_code == KeyCode::Space {
                    self.popup_open = true;
                    cx.request_keyboard_capture();
                    return true;
                }
                false
            }
            Event::Text(_) if self.popup_open => {
                let consumed = self.picker.handle_event(cx, event, EventPhase::Target);
                self.picker.state_mut().take_changed(); // drain, do not close
                consumed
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

    fn capture_eligible(&self) -> bool {
        true
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        self.focused = true;
        self.picker.on_focus(cx);
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.focused = false;
        self.picker.on_blur(cx);
    }

    fn on_capture_enter(&mut self, cx: &mut EventContext) {
        self.picker.on_capture_enter(cx);
    }

    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.popup_open = false;
        self.picker.on_capture_leave(cx);
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "DatePickerField"
    }
}
