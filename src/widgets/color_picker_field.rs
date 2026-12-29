//! SPEC-HAL-272 color-swatch field with an owned instrument and anchored popup.
//!
//! [`ColorPickerField`] exposes the current preview and retains the rollback
//! baseline. Its existing OK press commits through a callback; ordinary guarded
//! cancellation restores the baseline. Framework focus, capture and qualified
//! window-popup composition remain with their existing owners.

use std::cell::Cell;

use crate::{
    core::{
        event::{CancellationReason, Event, EventPhase, KeyCode, PointerButton, PointerEventKind, PointerId},
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size, snap_to_physical},
        paint::{Color, LAYER_OVERLAY, RoundedCorners},
        popup::compute_popup_rect,
        theme::{ControlChromeState, InsetSurfaceRecipe},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, OverlayHitRegion},
    },
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::color_picker::ColorPicker,
};

/// A color-swatch trigger owning its existing [`ColorPicker`] popup instrument.
///
/// [`Self::color`] and [`Self::hex_string`] report the current preview, including
/// uncommitted drags. Opening captures that preview as the rollback baseline;
/// [`Self::set_color`] replaces both preview and baseline even while open. The
/// field has no separate committed-value latch.
///
/// The existing primary-pointer OK press closes the popup, ends the drag, requests
/// keyboard-capture release and notifies the commit callback. Drag release alone
/// does not commit. Guarded ordinary cancellation restores the baseline and
/// notifies once; availability retirement restores it silently. Mounted availability
/// changes use [`WidgetTree::request_widget_enabled`](crate::core::widget_tree::WidgetTree::request_widget_enabled).
/// The owned instrument and popup retain this field's existing closed composition.
pub struct ColorPickerField {
    /// Stable identity of the field and its existing popup owner.
    id: WidgetInternalId,

    /// Owned HSV instrument used by this field's closed popup composition.
    picker: ColorPicker,

    /// Current local availability; mounted changes come through the ordinary owner.
    enabled: bool,

    /// Logical popup-open state guarding commit and cancellation settlement.
    popup_open: bool,

    /// Local focus observation, separate from framework focus authority.
    focused: bool,

    /// Stored trigger-hover observation from ordinary routed pointer input.
    hovered: bool,

    /// Current footer hover: `Some(true)` for OK, `Some(false)` for Cancel.
    hovered_operation: Option<bool>,

    /// Local Capture-entry state; requests and settlement belong to the framework.
    in_capture: bool,

    /// Most recently painted trigger allocation.
    cached_trigger_rect: Cell<RectF>,

    /// Most recently resolved popup placement direction.
    cached_open_above: Cell<bool>,

    /// Paint-published popup-origin offset in trigger-local coordinates for input.
    cached_popup_offset: Cell<(f32, f32)>,

    /// Layout-cached popup width in logical pixels.
    cached_popup_w: f32,

    /// Layout-cached popup height in logical pixels.
    cached_popup_h: f32,

    /// Layout-cached padding used to translate input to the owned instrument.
    cached_popup_pad: f32,

    /// Layout-cached trigger height used by existing pointer handling.
    cached_trigger_h: f32,

    /// Natural bounded swatch size for qualified integrated-cell painting.
    cell_swatch_size: Size,

    /// Rollback baseline captured on opening or replaced by field set_color; initially white.
    pre_open_color: Color,

    /// Paint-published OK rectangle in popup-local coordinates.
    cached_ok_rect: Cell<RectF>,

    /// Paint-published Cancel rectangle in popup-local coordinates.
    cached_cancel_rect: Cell<RectF>,

    /// Current explicit OK callback, invoked with the instrument's opaque preview.
    on_committed: Option<Box<dyn Fn(Color)>>,

    /// Ordinary guarded cancellation callback, after rollback; absent on silent retirement.
    on_cancelled: Option<Box<dyn Fn()>>,
}

impl ColorPickerField {
    /// Expose local availability and hover facts to qualified cell-editor painting.
    pub(crate) fn cell_editor_visual_facts(&self) -> crate::core::appearance::CellEditorVisualFacts {
        crate::core::appearance::CellEditorVisualFacts {
            disabled: !self.enabled,
            hovered:  self.hovered,
        }
    }

    /// Construct an enabled, closed field with [`ColorPicker`]'s red preview.
    ///
    /// The first opening captures the current preview for rollback. Popup/input caches
    /// start empty, no callbacks are installed, and construction grants no framework
    /// focus or capture.
    pub fn new() -> Self {
        Self {
            id:                  WidgetInternalId::new(),
            picker:              ColorPicker::new().with_embedded(true),
            enabled:             true,
            popup_open:          false,
            focused:             false,
            hovered:             false,
            hovered_operation:   None,
            in_capture:          false,
            cached_trigger_rect: Cell::new(RectF::zero()),
            cached_open_above:   Cell::new(false),
            cached_popup_offset: Cell::new((0.0, 0.0)),
            cached_popup_w:      0.0,
            cached_popup_h:      0.0,
            cached_popup_pad:    0.0,
            cached_trigger_h:    0.0,
            cell_swatch_size:    Size::zero(),
            pre_open_color:      Color::WHITE,
            cached_ok_rect:      Cell::new(RectF::zero()),
            cached_cancel_rect:  Cell::new(RectF::zero()),
            on_committed:        None,
            on_cancelled:        None,
        }
    }

    /// Project an initial preview and rollback baseline through [`Self::set_color`].
    ///
    /// Alpha is ignored by the instrument's RGB-to-HSV conversion.
    pub fn with_color(mut self, color: Color) -> Self {
        self.set_color(color);
        self
    }

    /// Set construction-time availability without running mounted retirement policy.
    ///
    /// For mounted changes use
    /// [`WidgetTree::request_widget_enabled`](crate::core::widget_tree::WidgetTree::request_widget_enabled)
    /// so the existing input and popup owners settle availability.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Return the currently stored local availability.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Offer a window-popup contribution only while the field is enabled and open.
    pub(crate) fn window_popup_open(&self) -> bool {
        self.enabled && self.popup_open
    }

    /// Project a preview and replace the Cancel/availability rollback baseline.
    ///
    /// Applies even while open. The instrument converts linear RGB through sRGB to
    /// HSV and ignores alpha, so reading back returns an opaque color. This does not
    /// close the popup, end a drag or invoke either callback. A mounted caller reports
    /// the retained paint effect through the ordinary checked widget-update owner.
    pub fn set_color(&mut self, color: Color) {
        self.pre_open_color = color;
        self.picker.set_color(color);
    }

    /// Apply local availability and silently retire popup transients on disable.
    pub(crate) fn apply_availability_policy(&mut self, enabled: bool) {
        // Disable restores this field's preview baseline without cancellation notification.
        if !enabled {
            self.retire_popup();
            self.focused = false;
            self.hovered = false;
            self.in_capture = false;
        }

        self.enabled = enabled;
    }

    /// Close at most one popup, restoring its baseline and ending any instrument drag.
    ///
    /// This owner primitive never notifies; callers choose ordinary cancellation or
    /// silent availability retirement.
    fn retire_popup(&mut self) -> bool {
        self.hovered_operation = None;
        let was_open = std::mem::take(&mut self.popup_open);

        // A closed popup must not reapply a previous rollback baseline.
        if was_open {
            self.picker.set_color(self.pre_open_color);
        }

        self.picker.end_drag();

        was_open
    }

    /// Notify ordinary cancellation only when this call actually retired an open popup.
    fn cancel_popup(&mut self) {
        if self.retire_popup() {
            if let Some(callback) = self.on_cancelled.as_ref() {
                callback();
            }
        }
    }

    /// Paint the existing snapped inset plate without changing its layout or hit bounds.
    fn paint_plate(cx: &mut PaintContext, rect: RectF, radius: f32, recipe: &InsetSurfaceRecipe, z: u32) {
        let scale = cx.scale_factor;
        let x = snap_to_physical(rect.x, scale);
        let y = snap_to_physical(rect.y, scale);
        let bounds = RectF::new(x, y, (snap_to_physical(rect.right(), scale) - x).max(0.0), (snap_to_physical(rect.bottom(), scale) - y).max(0.0));

        // Positive snapped bounds are required before painting this plate.
        let extent = bounds.width.min(bounds.height);
        if extent <= 0.0 {
            return;
        }

        let radius = radius.min(extent * 0.5);
        cx.scene.push_rounded_rect(bounds, recipe.edge, RoundedCorners::uniform(radius), z, None);

        for (index, gradient) in [&recipe.inner_edge, &recipe.face].into_iter().enumerate() {
            let inset = cx.one_px() * (index as f32 + 1.0);
            if extent > 2.0 * inset {
                cx.scene
                    .push_gradient_rect(bounds.expand(-inset), (radius - inset).max(0.0), gradient, z + index as u32 + 1, None);
            }
        }
    }

    /// Read the owned instrument's current opaque preview, including uncommitted changes.
    pub fn color(&self) -> Color {
        self.picker.color()
    }

    /// Format the current preview as uppercase `#RRGGBB`, without consuming a commit.
    pub fn hex_string(&self) -> String {
        self.picker.hex_string()
    }

    /// Borrow this field's existing owned instrument for preview inspection.
    pub fn picker(&self) -> &ColorPicker {
        &self.picker
    }

    /// Borrow the existing instrument for direct preview configuration.
    ///
    /// Changes through this borrow do not update the field's rollback baseline or
    /// invoke callbacks. Use [`Self::set_color`] when projecting a new baseline.
    /// Mounted callers retain responsibility for ordinary checked-update invalidation.
    pub fn picker_mut(&mut self) -> &mut ColorPicker {
        &mut self.picker
    }

    /// Replace the callback invoked by the existing primary-pointer OK press.
    ///
    /// Receives the current opaque preview after logical popup closure and drag end,
    /// and after requesting keyboard-capture release. It does not wait for framework
    /// capture settlement. Each actual OK activation can notify even if the color is
    /// unchanged; drag release and programmatic projection do not invoke it.
    pub fn set_on_committed<F: Fn(Color) + 'static>(&mut self, f: F) {
        self.on_committed = Some(Box::new(f));
    }

    /// Replace the guarded ordinary popup-cancellation callback.
    ///
    /// Cancel, outside dismissal, Escape or ordinary Capture leave restores the latest
    /// opening/programmatic baseline and ends the drag before notifying. A later
    /// close of the already closed popup does not notify again. Availability retirement
    /// uses the same restoration silently; blur alone only updates the focus flag.
    pub fn set_on_cancelled<F: Fn() + 'static>(&mut self, f: F) {
        self.on_cancelled = Some(Box::new(f));
    }
}

impl Default for ColorPickerField {
    /// Construct the same enabled, closed red-preview field as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for ColorPickerField {
    /// Expose this concrete field for ordinary immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Expose this concrete field for ordinary checked mutable downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ColorPickerField {
    /// Lay out the owned instrument at theme size and cache popup/input dimensions.
    ///
    /// Constrain the trigger to the supplied bounds while retaining the natural bounded
    /// swatch size for qualified integrated-cell painting.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let geom = &cx.theme.geometry.color_picker;
        let sv = geom.sv_size;
        let pad = geom.popup_padding;
        let picker_inner_h = sv + geom.strip_gap + geom.hue_strip_height;
        let button_bar_h = 28.0;
        let picker_constraints = Constraints {
            min_width:  sv,
            max_width:  sv,
            min_height: picker_inner_h,
            max_height: picker_inner_h,
        };

        self.picker.layout(cx, picker_constraints, &[]);

        // Cache geometry for handle_event (EventContext has no theme)
        self.cached_popup_w = sv + 2.0 * pad;
        self.cached_popup_h = picker_inner_h + button_bar_h + 2.0 * pad;
        self.cached_popup_pad = pad;
        self.cell_swatch_size = Size::new(geom.swatch_width.min(constraints.max_width).max(0.0), geom.swatch_height.min(constraints.max_height).max(0.0));

        let width = geom.swatch_width.max(constraints.min_width).min(constraints.max_width);
        let height = geom.swatch_height.max(constraints.min_height).min(constraints.max_height);
        self.cached_trigger_h = height;

        LayoutResult::fit(Size::new(width, height))
    }

    /// Paint the current preview swatch with qualified field or integrated-cell chrome.
    ///
    /// The integrated path centers its natural swatch and retains the cell's exterior
    /// owner. The standalone path uses current framework focus/capture facts.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.cached_trigger_rect.set(rect);

        let t = cx.theme;
        let geom = &t.geometry.color_picker;
        let disabled = (!self.enabled).then(|| t.input_chrome(crate::core::theme::ControlChromeState::Disabled).chrome);

        // Qualified cell presentation retains its existing exterior-chrome owner.
        if cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::CellIntegrated {
            cx.scene.push_rect(rect, t.colors.surfaces.content, 2, cx.scene_key);
            let mark = RectF::new(
                rect.x + (rect.width - self.cell_swatch_size.width) * 0.5,
                rect.y + (rect.height - self.cell_swatch_size.height) * 0.5,
                self.cell_swatch_size.width,
                self.cell_swatch_size.height,
            );
            cx.scene
                .push_rounded_rect(mark, self.picker.color(), RoundedCorners::uniform(geom.swatch_radius), 2, cx.scene_key);
            let border = disabled.map_or(t.colors.borders.default, |chrome| chrome.border_color);
            cx.scene
                .push_border_rounded_rect(mark, border, cx.one_px(), RoundedCorners::uniform(geom.swatch_radius), 3, None);

            return;
        }

        // Current color as fill
        let fill_color = self.picker.color();

        // Border
        let material = t.color_picker_popup_recipe().is_some();
        let state = if !self.enabled {
            ControlChromeState::Disabled
        } else if cx.has_capture() {
            ControlChromeState::Captured
        } else if cx.has_focus_cue() {
            ControlChromeState::Focused
        } else {
            ControlChromeState::Idle
        };

        let (border_color, border_width) = disabled.map_or_else(
            || {
                if material {
                    let chrome = t.ordinary_input_chrome(state).chrome;
                    (chrome.border_color, chrome.border_width)
                } else {
                    t.control_border(cx.has_focus_cue(), cx.has_capture(), false)
                }
            },
            |chrome| (chrome.border_color, chrome.border_width),
        );

        if let Some((offset, blur, color)) = t.control_contact_shadow().filter(|_| material) {
            cx.paint_drop_shadow_spread(rect, geom.swatch_radius, offset, 0.0, blur, color, 1);
        }

        // Swatch fill
        cx.scene
            .push_rounded_rect(rect, fill_color, RoundedCorners::uniform(geom.swatch_radius), 2, cx.scene_key);

        // Border stroke
        cx.scene.push_border_rounded_rect(
            rect,
            border_color,
            if material && matches!(state, ControlChromeState::Idle | ControlChromeState::Disabled) {
                cx.one_px()
            } else if material && t.is_dark() && t.ordinary_control_focus() {
                crate::widgets::text_field::graphite_input_edge(cx, rect.width.min(rect.height))
            } else if material {
                (border_width * cx.scale_factor).round().max(1.0) / cx.scale_factor
            } else {
                border_width
            },
            RoundedCorners::uniform(geom.swatch_radius),
            3,
            None,
        );
    }

    /// Paint an enabled open popup and publish its actual overlay hit region.
    ///
    /// Resolve viewport placement, retain the input offset and footer rectangles,
    /// and paint the owned instrument and OK/Cancel footer under the existing clips.
    /// The window-popup owner retains composition and input authority.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.enabled || !self.popup_open {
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
        let (viewport_w, viewport_h) = cx.viewport_size();
        let (popup_rect, open_above) = compute_popup_rect(rect, popup_w, popup_h, viewport_w, viewport_h);

        self.cached_open_above.set(open_above);
        self.cached_popup_offset.set((popup_rect.x - rect.x, popup_rect.y - rect.y));

        // Popup region
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect:       popup_rect,
            owner_abs_rect: rect,
            widget_id:      tree_widget_id,
        });

        let material = cx.theme.color_picker_popup_recipe();
        let radius = if material.is_some() { 4.0_f32.min(popup_w.min(popup_h) * 0.5) } else { 0.0 };
        let pixel = cx.one_px();

        cx.scene.begin_clip(RectF::new(0.0, 0.0, viewport_w, viewport_h), None);
        if let Some(recipe) = material.as_ref() {
            if let Some((offset, blur, color)) = cx.theme.control_contact_shadow() {
                cx.paint_drop_shadow_spread(popup_rect, radius, offset, 0.0, blur, color, LAYER_OVERLAY);
            }
            Self::paint_plate(cx, popup_rect, radius, &recipe.surface, LAYER_OVERLAY + 1);
        } else {
            cx.scene.push_rect(popup_rect, cx.theme.colors.surfaces.content, LAYER_OVERLAY + 1, None);
            cx.scene
                .push_border_rect(popup_rect, cx.theme.colors.borders.default, pixel, LAYER_OVERLAY + 2, None);
        }

        // All content is inside the real shell. No rectangular text background
        // can cover its lower rim or rounded corners.
        let inset = if material.is_some() { 2.0 * pixel } else { pixel };
        let face = popup_rect.expand(-inset);
        cx.scene.begin_clip(face, Some(RoundedCorners::uniform((radius - inset).max(0.0))));
        if let Some(recipe) = material.as_ref() {
            let footer_y = popup_rect.y + pad + picker_inner_h;
            let footer = RectF::new(popup_rect.x, footer_y, popup_w, popup_rect.bottom() - footer_y);
            cx.scene.push_gradient_rect(footer, 0.0, &recipe.footer, LAYER_OVERLAY + 4, None);
        }

        // Picker content rect (inset by popup_padding)
        let picker_rect = RectF::new(popup_rect.x + pad, popup_rect.y + pad, sv, picker_inner_h);

        // Delegate to picker's paint
        self.picker.paint(cx, picker_rect, &[]);

        // Button bar: OK (right) and Cancel (left of OK)
        let bar_y = popup_rect.y + pad + sv + geom.strip_gap + geom.hue_strip_height + 4.0;
        let btn_h = 20.0;
        let btn_w = 50.0;
        let btn_gap = 6.0;

        let ok_x = popup_rect.x + popup_w - pad - btn_w;
        let cancel_x = ok_x - btn_gap - btn_w;

        for (label, apply, x) in [("Cancel", false, cancel_x), ("OK", true, ok_x)] {
            let cell = RectF::new(x, bar_y, btn_w, btn_h);
            let text_color = if material.is_some() {
                let state = if self.hovered_operation == Some(apply) {
                    ControlChromeState::Hovered
                } else {
                    ControlChromeState::Idle
                };
                let operation = cx.theme.date_time_popup_operation_recipe(apply, state);
                Self::paint_plate(cx, cell, 3.0, &operation, LAYER_OVERLAY + 5);
                cx.theme.colors.typography.primary
            } else {
                let fill = if apply { cx.theme.colors.accents.primary } else { cx.theme.colors.surfaces.level1 };
                cx.scene.push_rect(cell, fill, LAYER_OVERLAY + 5, None);
                if apply { Color::WHITE } else { cx.theme.colors.typography.primary }
            };

            let run = cx.theme.ui_body(cx.theme.typography.font_size).shape(cx.text_engine, label);
            cx.scene.push_text_with_backgrounds(
                &run,
                cell.x + (cell.width - run.width) * 0.5,
                cell.y + (cell.height - run.height) * 0.5,
                text_color,
                Vec::new(),
                LAYER_OVERLAY + 8,
                None,
            );
        }

        cx.scene.end_clip(); // Shell content.
        cx.scene.end_clip(); // Actual viewport, including the contact shadow.

        // Cache button rects in popup-local coordinates for hit-testing.
        self.cached_ok_rect.set(RectF::new(ok_x - popup_rect.x, bar_y - popup_rect.y, btn_w, btn_h));
        self.cached_cancel_rect
            .set(RectF::new(cancel_x - popup_rect.x, bar_y - popup_rect.y, btn_w, btn_h));
    }

    /// Settle an open nonmodal popup before ordinary outside-press routing.
    ///
    /// Returns false if closed. Otherwise rolls back and notifies once through the
    /// existing cancellation guard, without creating a commit or target event.
    fn dismiss_nonmodal_popup_on_outside_press(&mut self) -> bool {
        if !self.popup_open {
            return false;
        }

        self.cancel_popup();
        true
    }

    /// Handle enabled Target-phase field input using cached popup geometry.
    ///
    /// Primary presses open or use the existing OK/Cancel hit paths; OK commits on
    /// press. Pointer movement/release delegates to the owned instrument as currently
    /// routed. Escape cancels an open popup; Enter/Space can open a closed one. Keyboard
    /// capture changes are requested through the framework, not settled locally.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Availability and the original Target phase gate all field input.
        if !self.enabled || phase != EventPhase::Target {
            return false;
        }

        let popup_w = self.cached_popup_w;
        let popup_h = self.cached_popup_h;
        let pad = self.cached_popup_pad;
        let trigger_h = self.cached_trigger_h;
        let (off_x, off_y) = self.cached_popup_offset.get();

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Move => {
                        if self.popup_open {
                            let popup_local_x = lx - off_x;
                            let popup_local_y = ly - off_y;
                            let in_popup = popup_local_x >= 0.0 && popup_local_x < popup_w && popup_local_y >= 0.0 && popup_local_y < popup_h;
                            let point = Point::new(popup_local_x, popup_local_y);
                            let hovered = if in_popup && self.cached_ok_rect.get().contains(point) {
                                Some(true)
                            } else if in_popup && self.cached_cancel_rect.get().contains(point) {
                                Some(false)
                            } else {
                                None
                            };

                            if self.hovered_operation != hovered {
                                self.hovered_operation = hovered;
                                cx.invalidate_paint();
                            }

                            if in_popup {
                                let mut translated = pe.clone();
                                translated.local_pos = (popup_local_x - pad, popup_local_y - pad);
                                return self.picker.handle_event(cx, &Event::Pointer(translated), EventPhase::Target);
                            }
                        }

                        self.hovered = ly >= 0.0 && ly < trigger_h;
                        true
                    }
                    PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }

                        if self.popup_open {
                            let popup_local_x = lx - off_x;
                            let popup_local_y = ly - off_y;
                            let in_popup = popup_local_x >= 0.0 && popup_local_x < popup_w && popup_local_y >= 0.0 && popup_local_y < popup_h;
                            if in_popup {
                                let click = Point::new(popup_local_x, popup_local_y);

                                // Published footer operations take precedence over instrument input.
                                let ok_r = self.cached_ok_rect.get();
                                if ok_r.width > 0.0 && ok_r.contains(click) {
                                    // OK = commit (keep current color)
                                    self.popup_open = false;
                                    self.hovered_operation = None;
                                    self.picker.end_drag();

                                    // Request framework release before notifying the accepted preview.
                                    cx.release_keyboard_capture();
                                    let committed = self.picker.color();
                                    if let Some(cb) = self.on_committed.as_ref() {
                                        cb(committed);
                                    }

                                    return true;
                                }

                                // Cancel restores through the same guarded owner as ordinary dismissal.
                                let cancel_r = self.cached_cancel_rect.get();
                                if cancel_r.width > 0.0 && cancel_r.contains(click) {
                                    self.cancel_popup();
                                    cx.release_keyboard_capture();
                                    return true;
                                }

                                let mut translated = pe.clone();
                                translated.local_pos = (popup_local_x - pad, popup_local_y - pad);
                                return self.picker.handle_event(cx, &Event::Pointer(translated), EventPhase::Target);
                            } else {
                                self.cancel_popup();
                                cx.release_keyboard_capture();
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
                            let popup_local_x = lx - off_x;
                            let popup_local_y = ly - off_y;
                            let in_popup = popup_local_x >= 0.0 && popup_local_x < popup_w && popup_local_y >= 0.0 && popup_local_y < popup_h;
                            if in_popup {
                                let mut translated = pe.clone();
                                translated.local_pos = (popup_local_x - pad, popup_local_y - pad);
                                return self.picker.handle_event(cx, &Event::Pointer(translated), EventPhase::Target);
                            }
                        }
                        false
                    }
                    _ => false,
                }
            }
            Event::Key(ke) if ke.is_down && self.popup_open => {
                if ke.key_code == KeyCode::Escape {
                    self.cancel_popup();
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

    /// Return the stable identity of this field.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Admit ordinary focus participation only while locally enabled.
    fn focusable(&self) -> bool {
        self.enabled
    }

    /// Admit ordinary keyboard capture only while locally enabled.
    fn capture_eligible(&self) -> bool {
        self.enabled
    }

    /// Record local focus without opening or committing.
    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    /// Clear local focus without committing or independently dismissing the popup.
    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
    }

    /// Enter local Capture state and open, capturing a baseline only if previously closed.
    fn on_capture_enter(&mut self, _cx: &mut EventContext) {
        // Capture entry cannot open an unavailable field.
        if !self.enabled {
            return;
        }

        if !self.popup_open {
            self.pre_open_color = self.picker.color();
        }

        self.in_capture = true;
        self.popup_open = true;
    }

    /// Leave local Capture and select ordinary cancellation or silent availability retirement.
    ///
    /// The popup-open guard prevents later teardown from repeating a notification or
    /// undoing an accepted OK.
    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.in_capture = false;
        self.hovered_operation = None;

        if cx.is_availability_transition() {
            // The router delivers Capture leave before publishing disabled.
            self.retire_popup();
        } else {
            self.cancel_popup();
        }
    }

    /// End the instrument drag on pointer-capture cancellation without committing.
    fn on_pointer_capture_cancel(&mut self, _: &mut EventContext, _: PointerId, _: CancellationReason) {
        self.picker.end_drag();
    }

    /// Keep the field on the ordinary hit-test path; availability still gates input.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Name the field in existing widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "ColorPickerField"
    }
}
