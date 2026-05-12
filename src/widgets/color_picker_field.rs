// SPEC-HAL-272: ColorPickerField — Trigger swatch + anchored popup for ColorPicker.
// Follows DatePickerField overlay pattern.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::paint::{Color, RoundedCorners, TextBackgroundSpan};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
use crate::widgets::color_picker::ColorPicker;
use crate::widgets::date_picker_field::PopupPlacement;

pub struct ColorPickerField {
    id: WidgetInternalId,
    picker: ColorPicker,
    popup_open: bool,
    focused: bool,
    hovered: bool,
    in_capture: bool,
    cached_trigger_rect: Cell<RectF>,
    placement: PopupPlacement,
    window_height: f32,
    cached_open_above: Cell<bool>,
    // Cached geometry from layout (EventContext has no theme access)
    cached_popup_w: f32,
    cached_popup_h: f32,
    cached_popup_pad: f32,
    cached_trigger_h: f32,
    /// Color snapshot when popup opened — used for Cancel/revert.
    pre_open_color: Color,
    /// OK button rect in popup-local coordinates (popup origin = 0,0).
    cached_ok_rect: Cell<RectF>,
    /// Cancel button rect in popup-local coordinates.
    cached_cancel_rect: Cell<RectF>,
}

impl ColorPickerField {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            picker: ColorPicker::new().with_embedded(true),
            popup_open: false,
            focused: false,
            hovered: false,
            in_capture: false,
            cached_trigger_rect: Cell::new(RectF::zero()),
            placement: PopupPlacement::Below,
            window_height: 0.0,
            cached_open_above: Cell::new(false),
            cached_popup_w: 0.0,
            cached_popup_h: 0.0,
            cached_popup_pad: 0.0,
            cached_trigger_h: 0.0,
            pre_open_color: Color::WHITE,
            cached_ok_rect: Cell::new(RectF::zero()),
            cached_cancel_rect: Cell::new(RectF::zero()),
        }
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.picker.set_color(color);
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

    pub fn color(&self) -> Color {
        self.picker.color()
    }

    pub fn hex_string(&self) -> String {
        self.picker.hex_string()
    }

    pub fn picker(&self) -> &ColorPicker {
        &self.picker
    }

    pub fn picker_mut(&mut self) -> &mut ColorPicker {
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
}

impl Default for ColorPickerField {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for ColorPickerField {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ColorPickerField {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let geom = &cx.theme.geometry.color_picker;
        let sv = geom.sv_size;
        let pad = geom.popup_padding;
        let picker_inner_h = sv + geom.strip_gap + geom.hue_strip_height;
        let button_bar_h = 28.0;
        let picker_constraints = Constraints {
            min_width: sv,
            max_width: sv,
            min_height: picker_inner_h,
            max_height: picker_inner_h,
        };
        self.picker.layout(cx, picker_constraints, &[]);

        // Cache geometry for handle_event (EventContext has no theme)
        self.cached_popup_w = sv + 2.0 * pad;
        self.cached_popup_h = picker_inner_h + button_bar_h + 2.0 * pad;
        self.cached_popup_pad = pad;
        self.cached_trigger_h = geom.swatch_height;

        let width = geom
            .swatch_width
            .max(constraints.min_width)
            .min(constraints.max_width);
        LayoutResult::fit(Size::new(width, geom.swatch_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.cached_trigger_rect.set(rect);
        let t = cx.theme;
        let geom = &t.geometry.color_picker;

        // Current color as fill
        let fill_color = self.picker.color();

        // Border
        let (border_color, border_width) = t.control_border(self.focused, self.in_capture, false);

        // Swatch fill
        cx.scene.push_rounded_rect(
            rect,
            fill_color,
            RoundedCorners::uniform(geom.swatch_radius),
            2,
            cx.scene_key,
        );

        // Border stroke
        cx.scene.push_border_rounded_rect(
            rect,
            border_color,
            border_width,
            RoundedCorners::uniform(geom.swatch_radius),
            3,
            None,
        );
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.popup_open {
            return;
        }

        let geom = &cx.theme.geometry.color_picker;
        let sv = geom.sv_size;
        let pad = geom.popup_padding;
        let popup_w = sv + 2.0 * pad;
        let picker_inner_h = sv + geom.strip_gap + geom.hue_strip_height;
        let button_bar_h = 28.0;
        let popup_inner_h = picker_inner_h + button_bar_h;
        let popup_h = popup_inner_h + 2.0 * pad;
        let trigger_h = geom.swatch_height;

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

        // Popup border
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
            let bg_color = cx.theme.colors.surfaces.content;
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
        let picker_rect = RectF::new(popup_rect.x + pad, popup_rect.y + pad, sv, picker_inner_h);

        // Delegate to picker's paint
        self.picker.paint(cx, picker_rect, &[]);

        // Button bar: OK (right) and Cancel (left of OK)
        use crate::core::paint::LAYER_OVERLAY;
        let bar_y = popup_rect.y + pad + sv + geom.strip_gap + geom.hue_strip_height + 4.0;
        let btn_h = 20.0;
        let btn_w = 50.0;
        let btn_gap = 6.0;

        // OK button — unified: background span + text in one call
        let ok_x = popup_rect.x + popup_w - pad - btn_w;
        let ok_rect = RectF::new(ok_x, bar_y, btn_w, btn_h);
        let ok_run = cx.text_engine.shape("OK", cx.theme.typography.font_size);
        let (ok_tw, _) = cx.text_engine.measure("OK", cx.theme.typography.font_size);
        let ok_text_x = ok_x + (btn_w - ok_tw) / 2.0;
        let ok_text_y = bar_y + (btn_h - ok_run.height) / 2.0;
        cx.scene.push_text_with_backgrounds(
            &ok_run,
            ok_text_x,
            ok_text_y,
            Color::WHITE,
            vec![TextBackgroundSpan {
                x_offset: ok_x - ok_text_x,
                y_offset: -(btn_h - ok_run.height) / 2.0,
                width: btn_w,
                height: btn_h,
                color: cx.theme.colors.accents.primary,
            }],
            LAYER_OVERLAY + 2,
            None,
        );

        // Cancel button — unified: background span + text in one call
        let cancel_x = ok_x - btn_gap - btn_w;
        let cancel_rect = RectF::new(cancel_x, bar_y, btn_w, btn_h);
        let cancel_run = cx
            .text_engine
            .shape("Cancel", cx.theme.typography.font_size);
        let (cancel_tw, _) = cx
            .text_engine
            .measure("Cancel", cx.theme.typography.font_size);
        let cancel_text_x = cancel_x + (btn_w - cancel_tw) / 2.0;
        let cancel_text_y = bar_y + (btn_h - cancel_run.height) / 2.0;
        cx.scene.push_text_with_backgrounds(
            &cancel_run,
            cancel_text_x,
            cancel_text_y,
            cx.theme.colors.typography.primary,
            vec![TextBackgroundSpan {
                x_offset: cancel_x - cancel_text_x,
                y_offset: -(btn_h - cancel_run.height) / 2.0,
                width: btn_w,
                height: btn_h,
                color: cx.theme.colors.surfaces.level1,
            }],
            LAYER_OVERLAY + 2,
            None,
        );

        // Cache button rects in popup-local coordinates for hit-testing.
        self.cached_ok_rect.set(RectF::new(
            ok_x - popup_rect.x,
            bar_y - popup_rect.y,
            btn_w,
            btn_h,
        ));
        self.cached_cancel_rect.set(RectF::new(
            cancel_x - popup_rect.x,
            bar_y - popup_rect.y,
            btn_w,
            btn_h,
        ));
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
                                // Popup-local coordinates for button hit test.
                                let popup_local_x = lx;
                                let popup_local_y = if self.cached_open_above.get() {
                                    ly + popup_h
                                } else {
                                    ly - trigger_h
                                };
                                let click = Point::new(popup_local_x, popup_local_y);

                                let ok_r = self.cached_ok_rect.get();
                                if ok_r.width > 0.0 && ok_r.contains(click) {
                                    // OK = commit (keep current color)
                                    self.popup_open = false;
                                    cx.release_keyboard_capture();
                                    return true;
                                }
                                let cancel_r = self.cached_cancel_rect.get();
                                if cancel_r.width > 0.0 && cancel_r.contains(click) {
                                    // Cancel = revert
                                    self.picker.set_color(self.pre_open_color);
                                    self.popup_open = false;
                                    cx.release_keyboard_capture();
                                    return true;
                                }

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
                                // Outside popup — Cancel: revert to pre-open color
                                self.picker.set_color(self.pre_open_color);
                                self.popup_open = false;
                                return true;
                            }
                        } else {
                            self.pre_open_color = self.picker.color();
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
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down && self.popup_open => {
                if ke.key_code == KeyCode::Escape {
                    // Cancel: revert to pre-open color
                    self.picker.set_color(self.pre_open_color);
                    self.popup_open = false;
                    cx.release_keyboard_capture();
                    return true;
                }
                false
            }
            Event::Key(ke) if ke.is_down => {
                if ke.key_code == KeyCode::Enter || ke.key_code == KeyCode::Space {
                    self.pre_open_color = self.picker.color();
                    self.popup_open = true;
                    cx.request_keyboard_capture();
                    return true;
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
        self.in_capture = true;
        self.popup_open = true;
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        self.in_capture = false;
        self.popup_open = false;
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "ColorPickerField"
    }
}
