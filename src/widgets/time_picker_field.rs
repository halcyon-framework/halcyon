// RFC-HAL-273: TimePickerField — Trigger surface + anchored popup for TimePicker.
// Follows ColorPickerField/DatePickerField overlay pattern.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::LAYER_CONTENT;
use crate::core::style::{BorderStyle, DecorationStack, DecorationState};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
use crate::widgets::date_picker_field::PopupPlacement;
use crate::widgets::time_picker::{TimeDisplayMode, TimePicker, TimeValue};

pub struct TimePickerField {
    id: WidgetInternalId,
    picker: TimePicker,
    display_mode: TimeDisplayMode,
    popup_open: bool,
    focused: bool,
    hovered: bool,
    cached_trigger_rect: Cell<RectF>,
    placement: PopupPlacement,
    window_height: f32,
    cached_open_above: Cell<bool>,
    // Cached geometry from layout (EventContext has no theme access)
    cached_popup_w: f32,
    cached_popup_h: f32,
    cached_popup_pad: f32,
    cached_trigger_h: f32,
}

impl TimePickerField {
    pub fn new(value: TimeValue) -> Self {
        Self {
            id: WidgetInternalId::new(),
            picker: TimePicker::new(value).with_embedded(true),
            display_mode: TimeDisplayMode::H24,
            popup_open: false,
            focused: false,
            hovered: false,
            cached_trigger_rect: Cell::new(RectF::zero()),
            placement: PopupPlacement::Below,
            window_height: 0.0,
            cached_open_above: Cell::new(false),
            cached_popup_w: 0.0,
            cached_popup_h: 0.0,
            cached_popup_pad: 0.0,
            cached_trigger_h: 0.0,
        }
    }

    pub fn with_display_mode(mut self, mode: TimeDisplayMode) -> Self {
        self.display_mode = mode;
        self.picker = self.picker.with_display_mode(mode);
        self
    }

    pub fn with_placement(mut self, placement: PopupPlacement) -> Self {
        self.placement = placement;
        self
    }

    pub fn with_window_height(mut self, h: f32) -> Self {
        self.window_height = h;
        self
    }

    pub fn value(&self) -> TimeValue {
        self.picker.value()
    }

    pub fn picker(&self) -> &TimePicker {
        &self.picker
    }

    pub fn picker_mut(&mut self) -> &mut TimePicker {
        &mut self.picker
    }

    fn resolve_open_above(&self, trigger_abs_rect: RectF, popup_h: f32) -> bool {
        match self.placement {
            PopupPlacement::Below => false,
            PopupPlacement::Above => true,
            PopupPlacement::Auto => {
                if self.window_height <= 0.0 {
                    return false;
                }
                let space_below =
                    self.window_height - (trigger_abs_rect.y + trigger_abs_rect.height);
                let space_above = trigger_abs_rect.y;
                space_below < popup_h && space_above >= popup_h
            }
        }
    }

    fn format_display(&self) -> String {
        let v = self.picker.value();
        match self.display_mode {
            TimeDisplayMode::H24 => v.format_24h(),
            TimeDisplayMode::H12 => v.format_12h(),
        }
    }
}

impl WidgetDowncast for TimePickerField {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TimePickerField {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.time_picker;
        let mut picker_w = geom.column_width * 2.0 + geom.separator_width;
        if self.display_mode == TimeDisplayMode::H12 {
            picker_w += geom.ampm_width;
        }
        let picker_h = geom.column_height;
        let pad = geom.popup_padding;

        // Layout the embedded picker
        let picker_constraints = Constraints {
            min_width: picker_w,
            max_width: picker_w,
            min_height: picker_h,
            max_height: picker_h,
        };
        self.picker.layout(cx, picker_constraints, &[]);

        // Cache popup geometry for event handling
        self.cached_popup_w = picker_w + 2.0 * pad;
        self.cached_popup_h = picker_h + 2.0 * pad;
        self.cached_popup_pad = pad;
        self.cached_trigger_h = geom.field_height;

        let width = picker_w
            .max(constraints.min_width)
            .min(constraints.max_width);
        LayoutResult::fit(Size::new(width, geom.field_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.cached_trigger_rect.set(rect);
        let t = cx.theme;
        let radius = t.geometry.time_picker.radius;

        // Border color: focus when popup open, default otherwise
        let border_color = if self.focused {
            t.colors.borders.focus
        } else {
            t.colors.borders.default
        };

        // Background + border
        let stack = DecorationStack::background(t.colors.surfaces.content, radius)
            .with_border(BorderStyle::new(t.borders.b1, border_color, radius));
        let deco_state = DecorationState {
            focused: false,
            focus_t: 0.0,
            hover_t: 0.0,
            draw_hover: false,
        };
        stack.paint(cx.scene, rect, deco_state, 0);

        // Label — formatted time text
        let label = self.format_display();
        let font_size = t.typography.font_size;
        let padding_x = t.geometry.time_picker.field_padding_x;
        let metrics = cx.text_engine.font_metrics(font_size);
        let baseline_y = rect.y
            + compute_control_text_baseline_y(
                rect.height,
                metrics.ascent,
                metrics.descent,
                t.typography.baseline_offset,
            );
        let label_y = baseline_y - metrics.ascent;
        let label_run = cx.text_engine.shape(&label, font_size);
        let label_x = rect.x + padding_x;
        cx.scene.push_text_with_backgrounds(
            &label_run,
            label_x,
            label_y,
            t.colors.typography.primary,
            vec![],
            LAYER_CONTENT + 1,
            None,
        );
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.popup_open {
            return;
        }

        let geom = &cx.theme.geometry.time_picker;
        let mut picker_w = geom.column_width * 2.0 + geom.separator_width;
        if self.display_mode == TimeDisplayMode::H12 {
            picker_w += geom.ampm_width;
        }
        let picker_h = geom.column_height;
        let pad = geom.popup_padding;
        let popup_w = picker_w + 2.0 * pad;
        let popup_h = picker_h + 2.0 * pad;
        let trigger_h = geom.field_height;

        let open_above = self.resolve_open_above(rect, popup_h);
        self.cached_open_above.set(open_above);
        let popup_rect = if open_above {
            RectF::new(rect.x, rect.y - popup_h, popup_w, popup_h)
        } else {
            RectF::new(rect.x, rect.y + trigger_h, popup_w, popup_h)
        };

        // Full-window backdrop for click-away dismissal
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: RectF::new(0.0, 0.0, 100_000.0, 100_000.0),
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup region
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: popup_rect,
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup border (push_border_rect at LAYER_OVERLAY — renders in overlay pass before text)
        {
            use crate::core::paint::LAYER_OVERLAY;
            cx.scene.push_border_rect(
                popup_rect,
                cx.theme.colors.borders.default,
                1.0,
                LAYER_OVERLAY,
                None,
            );
        }

        // Popup background — MUST be text pipeline (overlay pass has no text rendering)
        {
            use crate::core::paint::{LAYER_OVERLAY, TextBackgroundSpan};
            let bg_color = cx.theme.colors.surfaces.level2;
            let bg_run = cx.text_engine.shape(" ", cx.theme.typography.font_size);
            cx.scene.push_text_with_backgrounds(
                &bg_run,
                popup_rect.x,
                popup_rect.y,
                bg_color,
                vec![TextBackgroundSpan {
                    x_offset: 0.0,
                    y_offset: 0.0,
                    width: popup_w,
                    height: popup_h,
                    color: bg_color,
                }],
                LAYER_OVERLAY + 1,
                None,
            );
        }

        // Picker content rect (inset by popup_padding)
        let picker_rect = RectF::new(popup_rect.x + pad, popup_rect.y + pad, picker_w, picker_h);

        // Delegate to picker's paint
        self.picker.paint(cx, picker_rect, &[]);
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        let popup_w = self.cached_popup_w;
        let popup_h = self.cached_popup_h;
        let pad = self.cached_popup_pad;
        let trigger_h = self.cached_trigger_h;

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Move => {
                        if self.popup_open {
                            let in_popup = if self.cached_open_above.get() {
                                ly < 0.0 && ly > -popup_h && lx >= 0.0 && lx < popup_w
                            } else {
                                ly > trigger_h
                                    && ly < trigger_h + popup_h
                                    && lx >= 0.0
                                    && lx < popup_w
                            };
                            if in_popup {
                                let translated_y = if self.cached_open_above.get() {
                                    ly + popup_h - pad
                                } else {
                                    ly - trigger_h - pad
                                };
                                let mut translated = pe.clone();
                                translated.local_pos = (lx - pad, translated_y);
                                return self.picker.handle_event(
                                    cx,
                                    &Event::Pointer(translated),
                                    EventPhase::Target,
                                );
                            }
                        }
                        self.hovered = ly >= 0.0 && ly < trigger_h;
                        true
                    }
                    PointerEventKind::Down
                    | PointerEventKind::DoubleClick
                    | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if self.popup_open {
                            let in_popup = if self.cached_open_above.get() {
                                ly < 0.0 && ly > -popup_h && lx >= 0.0 && lx < popup_w
                            } else {
                                ly > trigger_h
                                    && ly < trigger_h + popup_h
                                    && lx >= 0.0
                                    && lx < popup_w
                            };
                            if in_popup {
                                let translated_y = if self.cached_open_above.get() {
                                    ly + popup_h - pad
                                } else {
                                    ly - trigger_h - pad
                                };
                                let mut translated = pe.clone();
                                translated.local_pos = (lx - pad, translated_y);
                                return self.picker.handle_event(
                                    cx,
                                    &Event::Pointer(translated),
                                    EventPhase::Target,
                                );
                            } else {
                                // Outside popup — dismiss (backdrop click)
                                self.popup_open = false;
                                self.picker.set_value(self.picker.value()); // reset working
                                return true;
                            }
                        } else {
                            self.popup_open = true;
                            cx.request_keyboard_capture();
                            return true;
                        }
                    }
                    PointerEventKind::Up => {
                        if self.popup_open {
                            let in_popup = if self.cached_open_above.get() {
                                ly < 0.0 && ly > -popup_h && lx >= 0.0 && lx < popup_w
                            } else {
                                ly > trigger_h
                                    && ly < trigger_h + popup_h
                                    && lx >= 0.0
                                    && lx < popup_w
                            };
                            if in_popup {
                                let translated_y = if self.cached_open_above.get() {
                                    ly + popup_h - pad
                                } else {
                                    ly - trigger_h - pad
                                };
                                let mut translated = pe.clone();
                                translated.local_pos = (lx - pad, translated_y);
                                return self.picker.handle_event(
                                    cx,
                                    &Event::Pointer(translated),
                                    EventPhase::Target,
                                );
                            }
                        }
                        false
                    }
                    PointerEventKind::Scroll { .. } => {
                        if self.popup_open {
                            let in_popup = if self.cached_open_above.get() {
                                ly < 0.0 && ly > -popup_h && lx >= 0.0 && lx < popup_w
                            } else {
                                ly > trigger_h
                                    && ly < trigger_h + popup_h
                                    && lx >= 0.0
                                    && lx < popup_w
                            };
                            if in_popup {
                                let translated_y = if self.cached_open_above.get() {
                                    ly + popup_h - pad
                                } else {
                                    ly - trigger_h - pad
                                };
                                let mut translated = pe.clone();
                                translated.local_pos = (lx - pad, translated_y);
                                return self.picker.handle_event(
                                    cx,
                                    &Event::Pointer(translated),
                                    EventPhase::Target,
                                );
                            }
                        }
                        false
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down && self.popup_open => {
                if ke.key_code == KeyCode::Escape {
                    self.popup_open = false;
                    self.picker.set_value(self.picker.value()); // reset working to committed
                    cx.release_keyboard_capture();
                    return true;
                }
                if ke.key_code == KeyCode::Enter {
                    // Forward to picker for commit
                    let prev_value = self.picker.value();
                    self.picker.handle_event(cx, event, EventPhase::Target);
                    let new_value = self.picker.value();
                    // If picker committed (value changed), close popup
                    if new_value != prev_value || ke.key_code == KeyCode::Enter {
                        self.popup_open = false;
                        cx.release_keyboard_capture();
                    }
                    return true;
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
            Event::Text(te) if self.popup_open => {
                // Forward text events (digit typing) to picker
                self.picker.handle_event(cx, event, EventPhase::Target)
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

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
    }

    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        self.popup_open = true;
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        self.popup_open = false;
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "TimePickerField"
    }
}
