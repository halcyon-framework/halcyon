//! Trigger and anchored calendar popup for the HAL238 DatePicker family.
//!
//! [`DatePickerField`] owns an embedded [`DatePickerWidget`] and cached popup
//! placement under the existing HAL236 overlay owner. [`DateFieldCommitMode`]
//! controls pointer-close behavior; it does not create a model transaction.
//! The application consumes binding output, while HAL176/framework routing
//! retain Focus, Capture and delivery of the original outside press.

use std::cell::Cell;

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        icon::IconId,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::{Color, RoundedCorners},
        popup::compute_popup_rect,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, OverlayHitRegion},
    },
    model::{date_value::DateValue, form_binder::ChangeWriter},
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::date_picker::{DATEPICKER_H, DATEPICKER_W, DateMark, DatePickerState, DatePickerWidget, DatePolicy},
};

/// Pointer-selection popup-close policy for DatePickerField.
///
/// The two button-bearing modes still update the inner selection and may emit
/// binding values before the popup closes. Keyboard-close paths are separate;
/// button-mode cancellation uses the field's saved selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFieldCommitMode {
    /// Default mode: closes after a forwarded pointer event yields a pending change.
    /// No OK/Cancel button row is shown.
    CommitOnClick,

    /// Shows OK/Cancel; closes on a DoubleClick only when a pending change is drained.
    /// An ordinary pointer selection can update state/output while the popup stays open.
    CommitOnDoubleClick,

    /// Shows OK/Cancel and leaves the popup open after pointer date selection.
    /// Explicit buttons, keyboard and outside-dismissal paths retain their existing effects.
    ExplicitCommit,
}

/// Retained date trigger with an owned embedded calendar and nonmodal popup.
///
/// The closed caption is the selected ISO date or placeholder; it is empty while
/// open. Pointer selection can publish binding output before closure in every mode.
/// Button-mode cancellation restores the saved selection through
/// [`DatePickerState::set_selected`], including its view update for a present date.
/// It does not retract writer output or restore cursor/dirty state. That snapshot
/// is captured by pointer opening, not refreshed by every keyboard/Capture entry.
/// Configuration and raw state mutation do not schedule layout or paint.
pub struct DatePickerField {
    /// Stable internal identity for the field, distinct from its embedded calendar.
    id: WidgetInternalId,

    /// Owned embedded calendar state, binding, input and rendering.
    picker: DatePickerWidget,

    /// Logical popup visibility, independent of the selected date.
    popup_open: bool,

    /// Local Focus observation forwarded to the embedded calendar.
    focused: bool,

    /// Local trigger-hover observation from pointer motion.
    hovered: bool,

    /// Local framework Capture observation.
    in_capture: bool,

    /// Owned closed-field caption used when no date is selected.
    placeholder: String,

    /// Last painted absolute trigger rectangle.
    cached_trigger_rect: Cell<RectF>,

    /// Last viewport-aware popup placement direction.
    cached_open_above: Cell<bool>,

    /// Last painted popup origin minus trigger origin, used to translate routed pointer positions.
    cached_popup_offset: Cell<(f32, f32)>,

    /// Pointer-close policy and whether the popup shows OK/Cancel controls.
    commit_mode: DateFieldCommitMode,

    /// Selected-date snapshot captured on pointer opening for local button-mode cancellation.
    pre_open_date: Option<DateValue>,

    /// Last painted OK hit rectangle in popup-local coordinates.
    cached_ok_rect: Cell<RectF>,

    /// Last painted Cancel hit rectangle in popup-local coordinates.
    cached_cancel_rect: Cell<RectF>,

    /// Theme trigger height cached by layout for pointer handling.
    cached_trigger_height: Cell<f32>,
}

impl DatePickerField {
    /// Creates an empty, closed field with CommitOnClick and an empty placeholder.
    ///
    /// The embedded calendar has no selection/range bounds and uses Sunday first.
    /// Focus, hover and Capture observations start false; no binding, policy, marks
    /// or today marker are installed. No system date is queried.
    pub fn new() -> Self {
        Self {
            id:                    WidgetInternalId::new(),
            picker:                DatePickerWidget::new(None, None, None, 0).with_embedded(true),
            popup_open:            false,
            focused:               false,
            hovered:               false,
            in_capture:            false,
            placeholder:           String::new(),
            cached_trigger_rect:   Cell::new(RectF::zero()),
            cached_open_above:     Cell::new(false),
            cached_popup_offset:   Cell::new((0.0, 0.0)),
            commit_mode:           DateFieldCommitMode::CommitOnClick,
            pre_open_date:         None,
            cached_ok_rect:        Cell::new(RectF::zero()),
            cached_cancel_rect:    Cell::new(RectF::zero()),
            cached_trigger_height: Cell::new(24.0),
        }
    }

    /// Replaces the pointer-close policy and its button-row choice without opening or committing.
    pub fn with_commit_mode(mut self, mode: DateFieldCommitMode) -> Self {
        self.commit_mode = mode;
        self
    }

    /// Stores the supplied today marker and navigation target on the embedded calendar.
    pub fn with_today(mut self, today: DateValue) -> Self {
        self.picker = self.picker.with_today(today);
        self
    }

    /// Replaces the embedded calendar state wholesale, including its cursor, bounds and dirty latch.
    /// This does not validate state, emit a value or alter popup visibility.
    pub fn with_state(mut self, state: DatePickerState) -> Self {
        *self.picker.state_mut() = state;
        self
    }

    /// Replaces the embedded calendar's highlight/exclusion policy without changing selection.
    pub fn with_policy(mut self, policy: DatePolicy) -> Self {
        self.picker = self.picker.with_policy(policy);
        self
    }

    /// Replaces the embedded calendar's owned static date annotations.
    pub fn with_marks(mut self, marks: Vec<DateMark>) -> Self {
        self.picker = self.picker.with_marks(marks);
        self
    }

    /// Configures the embedded calendar's HAL207 ISO-text/empty-text output binding.
    /// Configuration emits nothing; the application owns consuming later writer output.
    pub fn with_binding(mut self, key: &str, writer: ChangeWriter) -> Self {
        self.picker = self.picker.with_binding(key, writer);
        self
    }

    /// Copies the caption shown when the field is closed and no date is selected.
    pub fn with_placeholder(mut self, s: &str) -> Self {
        self.placeholder = s.to_string();
        self
    }

    /// Borrows the embedded calendar state without consuming its pending change.
    pub fn state(&self) -> &DatePickerState {
        self.picker.state()
    }

    /// Borrows the actual embedded calendar state for caller-owned mutation.
    /// Raw state operations bypass widget policy and automatic binding/invalidation;
    /// callers retain those responsibilities for a mounted field.
    pub fn state_mut(&mut self) -> &mut DatePickerState {
        self.picker.state_mut()
    }

    /// Reports whether the pointer-close mode adds the existing OK/Cancel row.
    fn shows_buttons(&self) -> bool {
        self.commit_mode != DateFieldCommitMode::CommitOnClick
    }

    /// Returns the fixed calendar height plus the existing button-row allowance when needed.
    fn popup_height(&self) -> f32 {
        if self.shows_buttons() { DATEPICKER_H + 32.0 } else { DATEPICKER_H }
    }

    /// Closes the popup after set_selected restores the saved date in button-bearing modes.
    /// Its view update remains; the pointer-opening baseline does not retract bindings
    /// or restore cursor/dirty.
    fn cancel_popup(&mut self) {
        if self.shows_buttons() {
            self.picker.state_mut().set_selected(self.pre_open_date);
        }

        self.popup_open = false;
    }

    /// Applies local popup cancellation and requests framework keyboard-Capture release.
    fn cancel_and_close(&mut self, cx: &mut EventContext) {
        self.cancel_popup();
        cx.release_keyboard_capture();
    }

    /// Closes the popup and requests keyboard-Capture release without committing another date.
    fn commit_and_close(&mut self, cx: &mut EventContext) {
        self.popup_open = false;
        cx.release_keyboard_capture();
    }
}

impl WidgetDowncast for DatePickerField {
    /// Exposes this field for immutable concrete-type inspection.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this field for a scoped mutable downcast.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DatePickerField {
    /// Lays out the embedded fixed calendar and reports a theme-height trigger.
    /// Trigger width respects the parent width bounds; popup geometry remains separate.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        // Run picker layout so cell_rects are populated for paint_overlay
        let picker_constraints = Constraints {
            min_width:  DATEPICKER_W,
            max_width:  DATEPICKER_W,
            min_height: DATEPICKER_H,
            max_height: DATEPICKER_H,
        };

        self.picker.layout(cx, picker_constraints, &[]);

        let width = DATEPICKER_W.min(constraints.max_width).max(constraints.min_width);
        let height = cx.theme.geometry.text_field.height;
        self.cached_trigger_height.set(height);

        LayoutResult::fit(Size::new(width, height))
    }

    /// Paints input chrome, the closed ISO/placeholder caption and calendar affordances.
    /// Caches the trigger rectangle; an open popup suppresses the caption.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        self.cached_trigger_rect.set(rect);

        let t = cx.theme;
        let radius = t.geometry.combo_box.radius;

        use crate::core::{paint::LAYER_CONTENT, theme::ControlChromeState};

        let state = if cx.has_capture() {
            ControlChromeState::Captured
        } else if cx.has_focus_cue() {
            ControlChromeState::Focused
        } else {
            ControlChromeState::Idle
        };
        let style = t.ordinary_input_chrome(state);
        let emphasized = cx.has_focus_cue() || cx.has_capture();
        let standalone = cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::Standalone;
        // SPEC-HAL-012 REQ-012-GRAPHITE-COVERAGE. Qualify the current stock
        // palette without replacing a product's well or exterior.
        let defaults = t.stock_material_colors();
        let recipe =
            (standalone && !self.popup_open && t.colors.surfaces.content == defaults.surfaces.content && t.colors.borders.default == defaults.borders.default)
                .then(|| t.input_surface_recipe(&style))
                .flatten();

        if let Some(recipe) = &recipe {
            crate::widgets::text_field::paint_input_surface_impl(cx, rect, &style, emphasized, Some(radius), true, Some(recipe));
        } else {
            let (border, width) = t.control_border(cx.has_focus_cue(), cx.has_capture(), false);
            let border = if standalone && emphasized { style.chrome.focus_color } else { border };
            cx.scene
                .push_rounded_rect(rect, t.colors.surfaces.content, RoundedCorners::uniform(radius), LAYER_CONTENT, cx.scene_key);
            cx.scene
                .push_border_rounded_rect(rect, border, width, RoundedCorners::uniform(radius), LAYER_CONTENT + 1, None);
        }

        let content_layer = LAYER_CONTENT + if recipe.is_some() { 4 } else { 1 };
        let indicator_layer = LAYER_CONTENT + 4 * u32::from(recipe.is_some());

        // Label
        let label = if self.popup_open {
            String::new()
        } else {
            self.picker
                .state()
                .selected()
                .map(|d| d.to_iso8601())
                .unwrap_or_else(|| self.placeholder.clone())
        };
        let font_size = t.typography.font_size;
        let padding_x = t.list_geom.padding_x;
        let font = if self.picker.state().selected().is_some() { t.ui_value(font_size) } else { t.ui_body(font_size) };
        let label_run = font.shape(cx.text_engine, &label);
        let label_x = rect.x + padding_x;
        let label_y = rect.y + (rect.height - label_run.height) / 2.0;
        let label_color = if self.picker.state().selected().is_some() && !self.popup_open {
            t.colors.list.text
        } else {
            t.colors.typography.muted
        };
        cx.scene
            .push_text_with_backgrounds(&label_run, label_x, label_y, label_color, vec![], content_layer, None);

        // Affordance indicator — same bar pattern as ComboBox
        let aw = t.geometry.combo_box.affordance_width;
        let aff_rect = RectF::new(rect.x + rect.width - aw, rect.y, aw, rect.height);
        let indicator_color = t.colors.typography.primary;
        let bar_width = (aw * 0.45).round();
        let bar_height = 1.5;
        let bar_x = aff_rect.x + (aff_rect.width - bar_width) / 2.0;
        let bar_radius = crate::core::paint::RoundedCorners::uniform(0.5);

        if self.popup_open {
            // Open: single bar
            let bar_y = aff_rect.y + (aff_rect.height - bar_height) / 2.0;
            cx.scene
                .push_rounded_rect(RectF::new(bar_x, bar_y, bar_width, bar_height), indicator_color, bar_radius, indicator_layer, None);
        } else {
            // Closed: two bars
            let gap = 3.0;
            let total_h = bar_height * 2.0 + gap;
            let top_y = aff_rect.y + (aff_rect.height - total_h) / 2.0;
            cx.scene
                .push_rounded_rect(RectF::new(bar_x, top_y, bar_width, bar_height), indicator_color, bar_radius, indicator_layer, None);
            cx.scene
                .push_rounded_rect(RectF::new(bar_x, top_y + bar_height + gap, bar_width, bar_height), indicator_color, bar_radius, indicator_layer, None);
        }

        // Calendar icon — left of affordance zone
        let icon_size = 14.0;
        let icon_margin = 6.0;
        let icon_x = aff_rect.x - icon_margin - icon_size;
        let icon_y = rect.y + (rect.height - icon_size) / 2.0;

        if let Some(def) = cx.icon_registry.get_for_size(IconId::CALENDAR, icon_size) {
            cx.scene.push_icon(def, icon_x, icon_y, icon_size, t.colors.typography.secondary, content_layer);
        }
    }

    /// Places an open calendar against the viewport, registers its actual hit region and paints it.
    /// Caches pointer offsets and optional button hit rectangles; the field supplies
    /// surface chrome/text blocking around the embedded calendar.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.popup_open {
            return;
        }

        let popup_h = self.popup_height();
        let (viewport_w, viewport_h) = cx.viewport_size();
        let (popup_rect, open_above) = compute_popup_rect(rect, DATEPICKER_W, popup_h, viewport_w, viewport_h);
        self.cached_open_above.set(open_above);
        self.cached_popup_offset.set((popup_rect.x - rect.x, popup_rect.y - rect.y));

        // Popup region
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect:       popup_rect,
            owner_abs_rect: rect,
            widget_id:      tree_widget_id,
        });

        use crate::core::paint::{LAYER_OVERLAY, TextBackgroundSpan};
        if cx.theme.desktop_menu() && cx.theme.colors.surfaces.content == cx.theme.stock_material_colors().surfaces.content {
            cx.scene.push_rect(popup_rect, cx.theme.menu_surface(), LAYER_OVERLAY, None);
            cx.scene
                .push_border_rect(popup_rect, cx.theme.menu_edge(), cx.one_px(), LAYER_OVERLAY + 1, None);
        } else {
            cx.scene.push_border_rect(popup_rect, cx.theme.colors.borders.default, 1.0, LAYER_OVERLAY, None);
            // The authored and Light branch retains its existing blocker in the
            // same order as the embedded calendar's caption pass.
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
                    width:    DATEPICKER_W,
                    height:   popup_h,
                    color:    bg_color,
                }],
                LAYER_OVERLAY + 1,
                None,
            );
        }

        // Delegate to picker's paint
        self.picker.paint(cx, popup_rect, &[]);

        if self.shows_buttons() {
            use crate::core::paint::LAYER_OVERLAY;
            let bar_y = popup_rect.y + DATEPICKER_H + 4.0;
            let btn_h = 20.0;
            let btn_w = 50.0;
            let btn_gap = 6.0;
            let pad = 8.0;

            // OK button (right-aligned)
            let ok_x = popup_rect.x + DATEPICKER_W - pad - btn_w;
            let ok_rect = RectF::new(ok_x, bar_y, btn_w, btn_h);
            cx.scene
                .push_rounded_rect(ok_rect, cx.theme.colors.accents.primary, RoundedCorners::uniform(3.0), LAYER_OVERLAY + 2, None);

            let font = cx.theme.ui_value(cx.theme.typography.font_size);
            let ok_run = font.shape(cx.text_engine, "OK");
            let ok_tw = ok_run.width;
            cx.scene
                .push_text_with_backgrounds(&ok_run, ok_x + (btn_w - ok_tw) / 2.0, bar_y + 3.0, Color::WHITE, vec![], LAYER_OVERLAY + 3, None);

            // Cancel button (left of OK)
            let cancel_x = ok_x - btn_gap - btn_w;
            let cancel_rect = RectF::new(cancel_x, bar_y, btn_w, btn_h);
            cx.scene
                .push_rounded_rect(cancel_rect, cx.theme.colors.surfaces.level1, RoundedCorners::uniform(3.0), LAYER_OVERLAY + 2, None);

            let cancel_run = font.shape(cx.text_engine, "Cancel");
            let cancel_tw = cancel_run.width;
            cx.scene.push_text_with_backgrounds(
                &cancel_run,
                cancel_x + (btn_w - cancel_tw) / 2.0,
                bar_y + 3.0,
                cx.theme.colors.typography.primary,
                vec![],
                LAYER_OVERLAY + 3,
                None,
            );

            // Cache rects in popup-local coordinates
            self.cached_ok_rect.set(RectF::new(ok_x - popup_rect.x, bar_y - popup_rect.y, btn_w, btn_h));
            self.cached_cancel_rect
                .set(RectF::new(cancel_x - popup_rect.x, bar_y - popup_rect.y, btn_w, btn_h));
        }
    }

    /// Settles an open popup's existing local cancellation and reports whether it was open.
    /// This notification does not consume/forward the original press, request Capture
    /// release or settle embedded lifecycle; those remain with existing engine owners.
    fn dismiss_nonmodal_popup_on_outside_press(&mut self) -> bool {
        if !self.popup_open {
            return false;
        }

        self.cancel_popup();

        true
    }

    /// Handles qualified target-phase trigger/popup input and delegates calendar events.
    /// Pointer opening snapshots selection; calendar changes are drained before mode-based
    /// closure. Enter/i forwarding and text forwarding retain their separate drain/close
    /// paths. Capture requests are requests, not direct framework authority changes.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        let popup_h = self.popup_height();
        let trigger_h = self.cached_trigger_height.get();
        let (off_x, off_y) = self.cached_popup_offset.get();

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;

                match pe.kind {
                    PointerEventKind::Move => {
                        if self.popup_open {
                            let popup_local_x = lx - off_x;
                            let popup_local_y = ly - off_y;
                            let in_popup = popup_local_x >= 0.0 && popup_local_x < DATEPICKER_W && popup_local_y >= 0.0 && popup_local_y < popup_h;

                            if in_popup {
                                let mut translated = pe.clone();
                                translated.local_pos = (popup_local_x, popup_local_y);
                                let consumed = self.picker.handle_event(cx, &Event::Pointer(translated), EventPhase::Target);
                                return consumed;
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
                            let in_popup = popup_local_x >= 0.0 && popup_local_x < DATEPICKER_W && popup_local_y >= 0.0 && popup_local_y < popup_h;

                            if in_popup {
                                if self.shows_buttons() {
                                    let ok_r = self.cached_ok_rect.get();
                                    if ok_r.width > 0.0
                                        && popup_local_x >= ok_r.x
                                        && popup_local_x <= ok_r.x + ok_r.width
                                        && popup_local_y >= ok_r.y
                                        && popup_local_y <= ok_r.y + ok_r.height
                                    {
                                        self.commit_and_close(cx);
                                        return true;
                                    }

                                    // Cancel uses its own last-painted popup-local control rectangle.
                                    let cancel_r = self.cached_cancel_rect.get();
                                    if cancel_r.width > 0.0
                                        && popup_local_x >= cancel_r.x
                                        && popup_local_x <= cancel_r.x + cancel_r.width
                                        && popup_local_y >= cancel_r.y
                                        && popup_local_y <= cancel_r.y + cancel_r.height
                                    {
                                        self.cancel_and_close(cx);
                                        return true;
                                    }
                                }

                                let mut translated = pe.clone();
                                translated.local_pos = (popup_local_x, popup_local_y);
                                let consumed = self.picker.handle_event(cx, &Event::Pointer(translated), EventPhase::Target);
                                let changed = self.picker.state_mut().take_changed().is_some();

                                match self.commit_mode {
                                    DateFieldCommitMode::CommitOnClick => {
                                        if changed {
                                            self.popup_open = false;
                                            cx.release_keyboard_capture();
                                        }
                                    }
                                    DateFieldCommitMode::CommitOnDoubleClick => {
                                        // Single click selects but doesn't close.
                                        // DoubleClick on a date cell closes.
                                        if changed && pe.kind == PointerEventKind::DoubleClick {
                                            self.popup_open = false;
                                            cx.release_keyboard_capture();
                                        }
                                    }
                                    DateFieldCommitMode::ExplicitCommit => {
                                        // Selection updates live, popup stays open.
                                        // User closes via Escape, Enter, or outside click.
                                    }
                                }

                                return consumed;
                            } else {
                                // Outside popup — dismiss (backdrop click)
                                self.cancel_and_close(cx);
                                return true;
                            }
                        } else {
                            self.pre_open_date = self.picker.state().selected();
                            self.popup_open = true;
                            cx.request_keyboard_capture();
                            return true;
                        }
                    }
                    PointerEventKind::Up => {
                        if self.popup_open {
                            let popup_local_x = lx - off_x;
                            let popup_local_y = ly - off_y;
                            let in_popup = popup_local_x >= 0.0 && popup_local_x < DATEPICKER_W && popup_local_y >= 0.0 && popup_local_y < popup_h;

                            if in_popup {
                                let mut translated = pe.clone();
                                translated.local_pos = (popup_local_x, popup_local_y);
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
                    self.cancel_and_close(cx);
                    return true;
                }

                // Calendar forwarding/draining precedes keyboard closure, independently of pointer policy.
                if ke.key_code == KeyCode::Enter || matches!(ke.key_code, KeyCode::Character('i')) {
                    let consumed = self.picker.handle_event(cx, event, EventPhase::Target);
                    self.picker.state_mut().take_changed(); // drain

                    // This is the post-forward buffer state, not the pre-event state.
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
            Event::Text(te) if self.popup_open => {
                let consumed = self.picker.handle_event(cx, event, EventPhase::Target);
                self.picker.state_mut().take_changed(); // drain, do not close
                consumed
            }
            _ => false,
        }
    }

    /// Returns the field's stable internal identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Declares this field eligible for ordinary framework Focus.
    fn focusable(&self) -> bool {
        true
    }

    /// Declares this field eligible for framework keyboard Capture.
    fn capture_eligible(&self) -> bool {
        true
    }

    /// Records Focus and delegates the Focus notification to the embedded calendar.
    fn on_focus(&mut self, cx: &mut EventContext) {
        self.focused = true;
        self.picker.on_focus(cx);
    }

    /// Clears local Focus and delegates blur without directly changing popup visibility.
    fn on_blur(&mut self, cx: &mut EventContext) {
        self.focused = false;
        self.picker.on_blur(cx);
    }

    /// Records actual Capture entry, opens the popup and notifies the embedded calendar.
    /// This path does not refresh the pointer-opening selection snapshot.
    fn on_capture_enter(&mut self, cx: &mut EventContext) {
        self.in_capture = true;
        self.popup_open = true;
        self.picker.on_capture_enter(cx);
    }

    /// Clears local Capture, closes the popup and notifies the embedded calendar.
    /// This lifecycle path does not perform button-mode selection restoration.
    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.in_capture = false;
        self.popup_open = false;
        self.picker.on_capture_leave(cx);
    }

    /// Participates in ordinary trigger hit testing and the registered popup region.
    fn hit_testable(&self) -> bool {
        true
    }

    /// Returns the stable diagnostic field type name.
    fn debug_type_name(&self) -> &'static str {
        "DatePickerField"
    }
}
