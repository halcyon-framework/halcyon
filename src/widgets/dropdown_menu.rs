// RFC-HAL-218: DropdownMenu Widget
// Action selector with integrated trigger + overlay popup.
// Trigger is button-like (label + caret). Popup delegates to MenuSurface (RFC-HAL-223).
// No value display, no selection memory. Emits action to external sink.

use std::cell::Cell;

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::LAYER_CONTENT;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::dropdown_menu::DropdownMenuHandle;
use crate::model::menu_item::MenuItem;
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
use crate::widgets::menu_surface::MenuSurfaceOverlay;

const TRIGGER_HEIGHT: f32 = 30.0;
const POPUP_MIN_WIDTH: f32 = 120.0;
const LAYER_FOCUS: u32 = 5;

pub struct DropdownMenu {
    id: WidgetInternalId,
    controller: DropdownMenuHandle,
    label: String,
    actions: Vec<MenuItem>,
    disabled: bool,
    focused: bool,
    overlay: MenuSurfaceOverlay,
    /// Cached trigger rect from paint (absolute coords) for open_menu().
    cached_trigger_rect: Cell<RectF>,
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
            overlay: MenuSurfaceOverlay::new(),
            cached_trigger_rect: Cell::new(RectF::new(0.0, 0.0, 0.0, 0.0)),
        }
    }

    pub fn set_actions(&mut self, actions: Vec<MenuItem>) {
        self.actions = actions;
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    fn open_menu(&mut self) {
        let trigger_rect = self.cached_trigger_rect.get();
        let items: Vec<MenuItem> = self.actions.clone();
        self.controller.borrow_mut().show(trigger_rect, items);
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

        // Popup anchored below trigger. Min width includes trigger width.
        let min_width = rect.width.max(POPUP_MIN_WIDTH);
        self.overlay.paint(
            cx,
            ctrl.surface(),
            (rect.x, rect.y + rect.height),
            min_width,
            tree_widget_id,
            Some(rect),
            rect,
        );
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        if self.disabled {
            return false;
        }

        let is_open = self.controller.borrow().is_open();

        if is_open {
            // Popup open: delegate all events to overlay (with keyboard navigation enabled).
            let mut ctrl = self.controller.borrow_mut();
            if let Some(consumed) = self.overlay.handle_event(ctrl.surface_mut(), event, true) {
                return consumed;
            }
            // Event not handled by overlay — fall through.
        }

        // Popup closed (or event not handled by overlay): handle trigger interactions.
        match event {
            Event::Pointer(pe) if pe.kind == PointerEventKind::Down && !is_open => {
                if pe.button == Some(PointerButton::Primary) {
                    self.open_menu();
                    return true;
                }
            }
            Event::Key(ke) if ke.is_down && !is_open => match ke.key_code {
                KeyCode::Enter | KeyCode::Space | KeyCode::Down => {
                    self.open_menu();
                    return true;
                }
                _ => {}
            },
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
