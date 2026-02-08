// RFC-HAL-218: DropdownMenu Widget
// Action selector with integrated trigger + overlay popup.
// Trigger is button-like (label + caret). Popup uses paint_overlay + OverlayHitRegion.
// No value display, no selection memory. Emits action to external sink.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_CONTENT, LAYER_OVERLAY, TextBackgroundSpan};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::model::dropdown_menu::{ActionId, DropdownAction, DropdownMenuHandle};
use crate::utils::id::{TreeWidgetId, WidgetInternalId};

const TRIGGER_HEIGHT: f32 = 30.0;
const SEPARATOR_HEIGHT: f32 = 7.0;
const POPUP_MIN_WIDTH: f32 = 120.0;
const POPUP_TEXT_LAYER: u32 = LAYER_OVERLAY + 2;
const LAYER_FOCUS: u32 = 5;

pub struct DropdownMenu {
    id: WidgetInternalId,
    controller: DropdownMenuHandle,
    label: String,
    actions: Vec<DropdownAction>,
    disabled: bool,
    focused: bool,
    /// Highlighted row index (keyboard or pointer). Indexes into controller items.
    armed_index: Option<usize>,
    /// Cached trigger rect from paint (absolute coords) for open_menu().
    cached_trigger_rect: Cell<RectF>,
    /// Cached popup geometry for handle_event (no theme access there).
    cached_popup_width: Cell<f32>,
    cached_popup_height: Cell<f32>,
    cached_row_height: Cell<f32>,
    cached_padding_x: Cell<f32>,
}

impl DropdownMenu {
    pub fn new(controller: DropdownMenuHandle, label: &str) -> Self {
        Self {
            id: WidgetInternalId::new(),
            controller,
            label: label.to_string(),
            actions: Vec::new(),
            disabled: false,
            focused: false,
            armed_index: None,
            cached_trigger_rect: Cell::new(RectF::new(0.0, 0.0, 0.0, 0.0)),
            cached_popup_width: Cell::new(0.0),
            cached_popup_height: Cell::new(0.0),
            cached_row_height: Cell::new(20.0),
            cached_padding_x: Cell::new(6.0),
        }
    }

    pub fn set_actions(&mut self, actions: Vec<DropdownAction>) {
        self.actions = actions;
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    fn open_menu(&mut self) {
        let trigger_rect = self.cached_trigger_rect.get();
        let items: Vec<DropdownAction> = self.actions.clone();
        self.controller.borrow_mut().show(trigger_rect, items);
    }

    fn compute_popup_height(items: &[DropdownAction], row_height: f32) -> f32 {
        items
            .iter()
            .map(|item| match item {
                DropdownAction::Action { .. } => row_height,
                DropdownAction::Separator => SEPARATOR_HEIGHT,
            })
            .sum()
    }

    fn item_at_y(items: &[DropdownAction], y: f32, row_height: f32) -> Option<(usize, ActionId)> {
        let mut cursor = 0.0;
        for (i, item) in items.iter().enumerate() {
            let h = match item {
                DropdownAction::Action { .. } => row_height,
                DropdownAction::Separator => SEPARATOR_HEIGHT,
            };
            if y >= cursor && y < cursor + h {
                return match item {
                    DropdownAction::Action { id, .. } => Some((i, *id)),
                    DropdownAction::Separator => None,
                };
            }
            cursor += h;
        }
        None
    }

    fn navigate_armed(
        items: &[DropdownAction],
        current: Option<usize>,
        forward: bool,
    ) -> Option<usize> {
        let len = items.len();
        if len == 0 {
            return None;
        }
        let start = match current {
            Some(i) => {
                if forward {
                    (i + 1) % len
                } else {
                    (i + len - 1) % len
                }
            }
            None => {
                if forward {
                    0
                } else {
                    len - 1
                }
            }
        };
        for step in 0..len {
            let idx = if forward {
                (start + step) % len
            } else {
                (start + len - step) % len
            };
            if matches!(items[idx], DropdownAction::Action { .. }) {
                return Some(idx);
            }
        }
        None
    }
}

impl WidgetDowncast for DropdownMenu {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DropdownMenu {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            POPUP_MIN_WIDTH
        };
        LayoutResult::fit(Size::new(width, TRIGGER_HEIGHT))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Cache trigger rect for open_menu() and handle_event offset
        self.cached_trigger_rect.set(rect);

        let font_size = cx.theme.typography.font_size;
        let padding_x = cx.theme.list_geom.padding_x;
        let list_colors = &cx.theme.colors.list;

        // Trigger background
        cx.scene
            .push_rect(rect, list_colors.row_background, LAYER_CONTENT, None);

        // Trigger border
        cx.scene.push_border_rect(
            rect,
            cx.theme.colors.borders.default,
            1.0,
            LAYER_CONTENT,
            None,
        );

        // Label text
        let label_run = cx.text_engine.shape(&self.label, font_size);
        let label_x = rect.x + padding_x;
        let label_y = rect.y + (rect.height - label_run.height) / 2.0;
        cx.scene.push_text_with_backgrounds(
            &label_run,
            label_x,
            label_y,
            list_colors.text,
            vec![],
            LAYER_CONTENT + 1,
            None,
        );

        // Caret indicator
        let caret_run = cx.text_engine.shape("\u{25BE}", font_size);
        let caret_x = rect.x + rect.width - padding_x - caret_run.width;
        let caret_y = rect.y + (rect.height - caret_run.height) / 2.0;
        cx.scene.push_text_with_backgrounds(
            &caret_run,
            caret_x,
            caret_y,
            list_colors.text,
            vec![],
            LAYER_CONTENT + 1,
            None,
        );

        // Focus ring
        if self.focused {
            cx.scene.push_border_rect(
                rect,
                cx.theme.colors.borders.default,
                2.0,
                LAYER_FOCUS,
                None,
            );
        }
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let ctrl = self.controller.borrow();
        if !ctrl.is_open() {
            return;
        }
        let items = ctrl.items();
        if items.is_empty() {
            return;
        }

        let font_size = cx.theme.typography.font_size;
        let list_colors = &cx.theme.colors.list;
        let row_height = cx.theme.list_geom.row_height_min;
        let padding_x = cx.theme.list_geom.padding_x;

        // Cache geometry for handle_event
        self.cached_row_height.set(row_height);
        self.cached_padding_x.set(padding_x);

        // Compute popup dimensions
        let mut max_label_width: f32 = 0.0;
        for item in items {
            if let DropdownAction::Action { label, .. } = item {
                let (w, _) = cx.text_engine.measure(label, font_size);
                max_label_width = max_label_width.max(w);
            }
        }
        let popup_width = (max_label_width + padding_x * 2.0)
            .max(rect.width)
            .max(POPUP_MIN_WIDTH);
        let popup_height = Self::compute_popup_height(items, row_height);

        self.cached_popup_width.set(popup_width);
        self.cached_popup_height.set(popup_height);

        // Popup anchored below trigger
        let popup_rect = RectF {
            x: rect.x,
            y: rect.y + rect.height,
            width: popup_width,
            height: popup_height,
        };

        // Backdrop: full-window overlay so any click outside popup routes here for dismiss.
        // Registered BEFORE popup region — overlay regions checked in reverse order.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: RectF::new(0.0, 0.0, 100_000.0, 100_000.0),
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup region: clicks inside popup route here.
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: popup_rect,
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup border (push_border_rect — INV-BG-TEXT-COHERENCE safe)
        cx.scene.push_border_rect(
            popup_rect,
            cx.theme.colors.borders.default,
            1.0,
            LAYER_OVERLAY,
            None,
        );

        // Full popup background (TextBackgroundSpan — INV-BG-TEXT-COHERENCE safe)
        let bg_run = cx.text_engine.shape(" ", font_size);
        cx.scene.push_text_with_backgrounds(
            &bg_run,
            popup_rect.x,
            popup_rect.y,
            list_colors.row_background,
            vec![TextBackgroundSpan {
                x_offset: 0.0,
                y_offset: 0.0,
                width: popup_rect.width,
                height: popup_height,
                color: list_colors.row_background,
            }],
            POPUP_TEXT_LAYER - 1,
            None,
        );

        // Render items
        let mut cursor_y = popup_rect.y;
        for (i, item) in items.iter().enumerate() {
            match item {
                DropdownAction::Action { id: _, label } => {
                    let run = cx.text_engine.shape(label, font_size);
                    let text_x = popup_rect.x + padding_x;
                    let text_y = cursor_y + (row_height - run.height) / 2.0;

                    let bg_color = if self.armed_index == Some(i) {
                        list_colors.row_hover
                    } else {
                        list_colors.row_background
                    };

                    cx.scene.push_text_with_backgrounds(
                        &run,
                        text_x,
                        text_y,
                        list_colors.text,
                        vec![TextBackgroundSpan {
                            x_offset: -padding_x,
                            y_offset: -(text_y - cursor_y),
                            width: popup_rect.width,
                            height: row_height,
                            color: bg_color,
                        }],
                        POPUP_TEXT_LAYER,
                        None,
                    );
                    cursor_y += row_height;
                }
                DropdownAction::Separator => {
                    let line_y = cursor_y + (SEPARATOR_HEIGHT / 2.0).round();
                    cx.scene.push_rect(
                        RectF::new(popup_rect.x + 4.0, line_y, popup_rect.width - 8.0, 1.0),
                        cx.theme.colors.borders.default,
                        LAYER_OVERLAY + 1,
                        None,
                    );
                    cursor_y += SEPARATOR_HEIGHT;
                }
            }
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        if self.disabled {
            return false;
        }

        let is_open = self.controller.borrow().is_open();
        let row_height = self.cached_row_height.get();
        let popup_width = self.cached_popup_width.get();
        let popup_height = self.cached_popup_height.get();
        let trigger_height = self.cached_trigger_rect.get().height;

        match event {
            Event::Pointer(pe) if pe.kind == PointerEventKind::Down => {
                if !is_open {
                    // Trigger click: open popup
                    if pe.button == Some(PointerButton::Primary) {
                        self.open_menu();
                        return true;
                    }
                } else {
                    // Popup is open — event routed via overlay.
                    // local_pos is relative to widget absolute_paint_rect (trigger rect).
                    // Popup starts at trigger_height offset.
                    let popup_x = pe.local_pos.0;
                    let popup_y = pe.local_pos.1 - trigger_height;

                    let in_popup = popup_x >= 0.0
                        && popup_x < popup_width
                        && popup_y >= 0.0
                        && popup_y < popup_height;

                    if !in_popup {
                        // Any click outside popup → dismiss (INV-C3 equivalent)
                        self.controller.borrow_mut().dismiss();
                        self.armed_index = None;
                        return true;
                    }

                    // Inside popup: only Primary selects
                    if pe.button != Some(PointerButton::Primary) {
                        return true;
                    }

                    let hit = {
                        let ctrl = self.controller.borrow();
                        Self::item_at_y(ctrl.items(), popup_y, row_height)
                    };

                    if let Some((_idx, id)) = hit {
                        self.controller.borrow_mut().select(id);
                        self.armed_index = None;
                    }
                    return true;
                }
            }
            Event::Pointer(pe) if pe.kind == PointerEventKind::Move && is_open => {
                let popup_x = pe.local_pos.0;
                let popup_y = pe.local_pos.1 - trigger_height;

                let in_popup = popup_x >= 0.0
                    && popup_x < popup_width
                    && popup_y >= 0.0
                    && popup_y < popup_height;

                if in_popup {
                    let ctrl = self.controller.borrow();
                    let hit = Self::item_at_y(ctrl.items(), popup_y, row_height);
                    let new_armed = hit.map(|(idx, _)| idx);
                    if new_armed != self.armed_index {
                        self.armed_index = new_armed;
                    }
                } else {
                    self.armed_index = None;
                }
                return true;
            }
            Event::Key(ke) if ke.is_down => {
                if is_open {
                    match ke.key_code {
                        KeyCode::Escape => {
                            self.controller.borrow_mut().dismiss();
                            self.armed_index = None;
                            return true;
                        }
                        KeyCode::Down => {
                            let ctrl = self.controller.borrow();
                            self.armed_index =
                                Self::navigate_armed(ctrl.items(), self.armed_index, true);
                            return true;
                        }
                        KeyCode::Up => {
                            let ctrl = self.controller.borrow();
                            self.armed_index =
                                Self::navigate_armed(ctrl.items(), self.armed_index, false);
                            return true;
                        }
                        KeyCode::Enter | KeyCode::Space => {
                            if let Some(idx) = self.armed_index {
                                let id = {
                                    let ctrl = self.controller.borrow();
                                    match &ctrl.items()[idx] {
                                        DropdownAction::Action { id, .. } => Some(*id),
                                        _ => None,
                                    }
                                };
                                if let Some(id) = id {
                                    self.controller.borrow_mut().select(id);
                                    self.armed_index = None;
                                }
                            }
                            return true;
                        }
                        _ => {}
                    }
                } else {
                    // Popup closed: Enter/Space opens (belt-and-suspenders with on_keyboard_activate)
                    match ke.key_code {
                        KeyCode::Enter | KeyCode::Space => {
                            self.open_menu();
                            return true;
                        }
                        KeyCode::Down => {
                            self.open_menu();
                            return true;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        if self.controller.borrow().is_open() {
            self.controller.borrow_mut().dismiss();
            self.armed_index = None;
        }
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.disabled
    }

    fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
        if self.disabled {
            return;
        }
        if !self.controller.borrow().is_open() {
            self.open_menu();
        }
    }

    fn hit_testable(&self) -> bool {
        true
    }
}
