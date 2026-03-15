// RFC-HAL-272: ColorPickerField — Trigger swatch + anchored popup for ColorPicker.
// Follows DatePickerField overlay pattern.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::Color;
use crate::core::style::{BorderStyle, DecorationStack, DecorationState};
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

impl ColorPickerField {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            picker: ColorPicker::new().with_embedded(true),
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
        let popup_inner_h = sv + geom.strip_gap + geom.hue_strip_height;
        let picker_constraints = Constraints {
            min_width: sv,
            max_width: sv,
            min_height: popup_inner_h,
            max_height: popup_inner_h,
        };
        self.picker.layout(cx, picker_constraints, &[]);

        // Cache geometry for handle_event (EventContext has no theme)
        self.cached_popup_w = sv + 2.0 * pad;
        self.cached_popup_h = popup_inner_h + 2.0 * pad;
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
        let border_color = if self.focused {
            t.colors.borders.focus
        } else {
            t.colors.borders.default
        };

        // Swatch rect with border — same DecorationStack pattern as DatePickerField
        let stack = DecorationStack::background(fill_color, geom.swatch_radius).with_border(
            BorderStyle::new(t.borders.b1, border_color, geom.swatch_radius),
        );
        let deco_state = DecorationState {
            focused: false,
            focus_t: 0.0,
            hover_t: 0.0,
            draw_hover: false,
        };
        stack.paint(cx.scene, rect, deco_state, 0);
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.popup_open {
            return;
        }

        let geom = &cx.theme.geometry.color_picker;
        let sv = geom.sv_size;
        let pad = geom.popup_padding;
        let popup_w = sv + 2.0 * pad;
        let popup_inner_h = sv + geom.strip_gap + geom.hue_strip_height;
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
        let picker_rect = RectF::new(popup_rect.x + pad, popup_rect.y + pad, sv, popup_inner_h);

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
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down && self.popup_open => {
                if ke.key_code == KeyCode::Escape {
                    self.popup_open = false;
                    cx.release_keyboard_capture();
                    return true;
                }
                false
            }
            Event::Key(ke) if ke.is_down => {
                if ke.key_code == KeyCode::Enter || ke.key_code == KeyCode::Space {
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
        self.popup_open = true;
    }

    fn on_capture_leave(&mut self, _cx: &mut EventContext) {
        self.popup_open = false;
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "ColorPickerField"
    }
}
