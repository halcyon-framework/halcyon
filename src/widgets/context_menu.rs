// SPEC-HAL-217: ContextMenu Overlay Widget
// Thin delegation to MenuSurface (SPEC-HAL-223).
// Anchored to explicit position. No local hover state, keyboard logic, or dismissal rules.

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::context_menu::ContextMenuHandle;
use crate::utils::id::{TreeWidgetId, WidgetInternalId};
use crate::widgets::menu_surface::MenuSurfaceOverlay;

const POPUP_MIN_WIDTH: f32 = 160.0;

pub struct ContextMenu {
    id: WidgetInternalId,
    controller: ContextMenuHandle,
    overlay: MenuSurfaceOverlay,
}

impl ContextMenu {
    pub fn new(controller: ContextMenuHandle) -> Self {
        Self {
            id: WidgetInternalId::new(),
            controller,
            overlay: MenuSurfaceOverlay::new(),
        }
    }
}

impl WidgetDowncast for ContextMenu {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ContextMenu {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // Keep the overlay controller in paint traversal; fully collapsed
        // children are skipped before paint_overlay is called.
        LayoutResult::fit(Size::new(1.0, 1.0))
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let ctrl = self.controller.borrow();
        if !ctrl.is_open() {
            return;
        }
        let anchor = match ctrl.anchor() {
            Some(a) => a,
            None => return,
        };
        let (anchor_x, anchor_y) = anchor.origin();

        // ContextMenu uses popup_rect as owner_abs_rect (None → overlay computes from popup).
        // Widget rect passed for coordinate offset computation.
        self.overlay.paint(
            cx,
            ctrl.surface(),
            (anchor_x, anchor_y),
            POPUP_MIN_WIDTH,
            tree_widget_id,
            None,
            rect,
        );
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        if !self.controller.borrow().is_open() {
            return false;
        }

        // ContextMenu routes all events (any button dismisses outside popup).
        let mut ctrl = self.controller.borrow_mut();
        let previous_highlight = ctrl.surface().highlighted_index();
        let consumed = self
            .overlay
            .handle_event(ctrl.surface_mut(), event, false)
            .unwrap_or(false);
        if consumed || previous_highlight != ctrl.surface().highlighted_index() {
            cx.invalidate_layout();
        }
        consumed
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}
