//! Thin popup-menu widget host under HAL-216/HAL-223.
//!
//! The shared controller owns session intent and the prepared overlay owns menu
//! geometry. This widget adds no keyboard navigation or application action owner.

use crate::{
    core::{
        event::{Event, EventPhase, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::popup_menu::PopupMenuHandle,
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::menu_surface::MenuSurfaceOverlay,
};

const POPUP_MIN_WIDTH: f32 = 120.0;

/// Popup overlay host for an explicitly controlled menu session.
///
/// The ordinary allocation is zero. Actual menu visibility/input still depends
/// on the existing host's legal projection and overlay traversal; constructing
/// this widget does not itself prepare geometry or open the controller.
pub struct PopupMenu {
    /// Stable retained widget identity.
    id: WidgetInternalId,

    /// Caller-shared session and result coordinator.
    controller: PopupMenuHandle,

    /// Prepared geometry and qualified pointer state for this host.
    overlay: MenuSurfaceOverlay,
}

impl PopupMenu {
    /// Prepares geometry through the admitted host seam before immutable Paint.
    pub(crate) fn prepare_menu_surface(
        &self,
        text: &mut dyn crate::core::text_engine::TextEngine,
        theme: &crate::core::theme::Theme,
        owner: RectF,
        viewport: RectF,
    ) -> bool {
        self.overlay
            .prepare(text, theme, self.controller.borrow().surface(), (owner.x, owner.y), POPUP_MIN_WIDTH, owner, viewport)
    }

    /// Reports only a live session with a current nonempty prepared popup.
    pub(crate) fn window_menu_open(&self) -> bool {
        self.overlay.window_popup_open(self.controller.borrow().surface())
    }

    /// Creates a closed-projection host around the supplied shared controller.
    ///
    /// The controller's session state is not changed by construction.
    pub fn new(controller: PopupMenuHandle) -> Self {
        Self {
            id: WidgetInternalId::new(),
            controller,
            overlay: MenuSurfaceOverlay::new(),
        }
    }
}

impl WidgetDowncast for PopupMenu {
    /// Exposes this concrete popup for immutable widget downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this concrete popup for mutable widget downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for PopupMenu {
    /// Reports a zero-sized ordinary allocation; popup geometry is overlay-owned.
    fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(0.0, 0.0))
    }

    /// Paints no ordinary widget content.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    /// Paints the controller's open session from its already prepared overlay projection.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let ctrl = self.controller.borrow();
        if !ctrl.is_open() {
            return;
        }

        self.overlay
            .paint(cx, ctrl.surface(), (rect.x, rect.y), POPUP_MIN_WIDTH, tree_widget_id, Some(rect), rect);
    }

    /// Delegates target-phase events only while the controller is open.
    ///
    /// Nonprimary pointer Down is ignored. Other supported events use the shared
    /// overlay with keyboard navigation disabled; observed visual changes invalidate
    /// paint, and the ordinary routing owner retains input qualification.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if !self.controller.borrow().is_open() {
            return false;
        }

        match event {
            // PopupMenu ignores non-Primary pointer events entirely (returns false).
            Event::Pointer(pe) if pe.kind == PointerEventKind::Down && pe.button != Some(PointerButton::Primary) => false,
            _ => {
                let mut ctrl = self.controller.borrow_mut();
                let (reply, changed) = self.overlay.handle_event_observed(cx, ctrl.surface_mut(), event, false);
                let consumed = reply.unwrap_or(false);

                if changed {
                    cx.invalidate_paint();
                }

                consumed
            }
        }
    }

    /// Returns the retained popup-widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Excludes the zero-sized host from ordinary hit testing; overlay sidecars supply hits.
    fn hit_testable(&self) -> bool {
        false
    }
}
