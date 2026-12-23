//! Explicitly anchored context menus under HAL-217/HAL-223.
//!
//! [`ContextMenu`] hosts prepared overlay presentation and pointer interaction.
//! [`ContextMenuScreen`] supplies the ordinary modal Screen keyboard and deferred
//! chooser settlement; application action execution remains with its real owner.

use std::{cell::Cell, rc::Rc};

use crate::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        event::{Event, EventPhase, FusedInputEvent, KeyCode},
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size},
        overlay_root::DismissPolicy,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::{context_menu::ContextMenuHandle, menu_item::MenuItemId},
    runtime::actions::{ActionExposure, ActionProjection},
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::{label::Label, menu_surface::MenuSurfaceOverlay},
};

const POPUP_MIN_WIDTH: f32 = 160.0;

/// Thin context-menu widget around a caller-shared session.
///
/// Uses a 1×1 ordinary mount so overlay traversal remains reachable, not as the
/// menu's actual hit rectangle. Pointer interaction delegates to the prepared
/// overlay; this widget alone adds no keyboard navigation or Capture ownership.
pub struct ContextMenu {
    /// Stable retained widget identity.
    id: WidgetInternalId,

    /// Caller-shared anchor/session and intent state.
    controller: ContextMenuHandle,

    /// Prepared chain geometry and qualified pointer state.
    overlay: MenuSurfaceOverlay,

    /// Optional observation slot for current root/visible-chain bounds.
    popup_rect_sink: Option<Rc<Cell<RectF>>>,
}

impl ContextMenu {
    /// Prepares the exact anchor/viewport chain and publishes its current visible bounds.
    pub(crate) fn prepare_menu_surface(
        &self,
        text: &mut dyn crate::core::text_engine::TextEngine,
        theme: &crate::core::theme::Theme,
        owner: RectF,
        viewport: RectF,
    ) -> bool {
        let ctrl = self.controller.borrow();
        let anchor = ctrl.anchor().map_or((owner.x, owner.y), |anchor| anchor.origin());
        let changed = self.overlay.prepare(text, theme, ctrl.surface(), anchor, POPUP_MIN_WIDTH, owner, viewport);

        if let Some(sink) = &self.popup_rect_sink {
            sink.set(self.overlay.chain_bounds());
        }

        changed
    }

    /// Reports an open session with a current admitted popup projection.
    pub(crate) fn window_menu_open(&self) -> bool {
        self.overlay.window_popup_open(self.controller.borrow().surface())
    }

    /// Creates a host without opening, closing or replacing the supplied controller.
    pub fn new(controller: ContextMenuHandle) -> Self {
        Self {
            id: WidgetInternalId::new(),
            controller,
            overlay: MenuSurfaceOverlay::new(),
            popup_rect_sink: None,
        }
    }

    /// Attaches a shared logical popup-bounds observation slot.
    ///
    /// Layout writes the measured root rectangle, or zero when closed/unanchored.
    /// The existing finalized host preparation replaces it with visible chain bounds.
    /// The slot observes geometry; it does not prepare a popup or grant input ownership.
    pub fn with_popup_rect_sink(mut self, popup_rect_sink: Rc<Cell<RectF>>) -> Self {
        self.popup_rect_sink = Some(popup_rect_sink);
        self
    }

    /// Updates the optional root-bounds observation from current layout inputs.
    fn update_popup_rect(&self, cx: &mut LayoutContext<'_>) {
        let Some(sink) = &self.popup_rect_sink else {
            return;
        };

        let ctrl = self.controller.borrow();

        if !ctrl.is_open() {
            sink.set(RectF::zero());
            return;
        }

        let Some(anchor) = ctrl.anchor() else {
            sink.set(RectF::zero());
            return;
        };

        let rect = MenuSurfaceOverlay::compute_popup_rect(cx.text_engine, cx.theme, ctrl.surface(), anchor.origin(), POPUP_MIN_WIDTH);
        sink.set(rect);
    }
}

impl WidgetDowncast for ContextMenu {
    /// Exposes this concrete context-menu widget for immutable downcasting.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this concrete context-menu widget for mutable downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ContextMenu {
    /// Updates the optional bounds slot and retains a 1×1 traversal allocation.
    fn layout(&mut self, cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        self.update_popup_rect(cx);
        // Keep the overlay controller in paint traversal; fully collapsed
        // children are skipped before paint_overlay is called.
        LayoutResult::fit(Size::new(1.0, 1.0))
    }

    /// Paints no ordinary widget content.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    /// Paints an open, anchored session using the already prepared overlay projection.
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

        // Compatibility anchor arguments do not prepare geometry; Paint consumes
        // only the admitted projection and registers its actual overlay sidecars.
        self.overlay
            .paint(cx, ctrl.surface(), (anchor_x, anchor_y), POPUP_MIN_WIDTH, tree_widget_id, None, rect);
    }

    /// Delegates target-phase events for an open session to the shared overlay.
    ///
    /// Keyboard navigation is disabled in this widget adapter; the ordinary modal
    /// Screen supplies it. Supported outside pointer Down dismisses through the same
    /// overlay owner, and observed visual changes invalidate paint.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        if !self.controller.borrow().is_open() {
            return false;
        }

        // The modal Screen owns keyboard navigation; this adapter handles menu pointers.
        let mut ctrl = self.controller.borrow_mut();
        let (reply, changed) = self.overlay.handle_event_observed(cx, ctrl.surface_mut(), event, false);
        let consumed = reply.unwrap_or(false);

        if changed {
            cx.invalidate_paint();
        }

        consumed
    }

    /// Returns the retained context-menu widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Excludes the tiny ordinary mount from hit testing; overlay sidecars supply hits.
    fn hit_testable(&self) -> bool {
        false
    }
}

/// Modal Screen adapter for a context-menu session and its ordinary keyboard route.
///
/// Mounts [`ContextMenu`], exposes observed popup coverage, and settles selected
/// managed tokens by requesting modal close before queuing them to the action
/// owner. Drop dismisses a still-open session; a result already emitted by a
/// closed session is left for its consumer.
pub struct ContextMenuScreen {
    /// Shared controller retained for this modal adapter.
    controller: ContextMenuHandle,

    /// Latest popup geometry used for modal point coverage.
    popup_rect: Rc<Cell<RectF>>,

    /// Explicit rebuild flag consumed by the ordinary Screen lifecycle.
    needs_rebuild: bool,

    /// Empty legacy build return widget; the real host mounts separately.
    placeholder: Label,

    /// Actual mounted context-menu node for scoped paint invalidation.
    mounted_node: Option<NodeId>,

    /// Pending projection change to publish during ordinary flush.
    projection_dirty: bool,
}

impl ContextMenuScreen {
    /// Creates a modal adapter with empty bounds and a pending initial rebuild.
    ///
    /// It does not open the controller, push a modal, acquire focus or execute an action.
    pub fn new(controller: ContextMenuHandle) -> Self {
        Self {
            controller,
            popup_rect: Rc::new(Cell::new(RectF::zero())),
            needs_rebuild: true,
            placeholder: Label::new(""),
            mounted_node: None,
            projection_dirty: false,
        }
    }

    /// Applies an explicit interaction only while open and marks its projection dirty.
    fn update_menu_with<F>(&mut self, mutate: F) -> bool
    where
        F: FnOnce(&mut crate::model::context_menu::ContextMenuController),
    {
        let mut ctrl = self.controller.borrow_mut();
        if !ctrl.is_open() {
            return false;
        }

        mutate(&mut ctrl);
        self.projection_dirty = true;

        true
    }
}

impl Drop for ContextMenuScreen {
    /// Dismisses a still-open controller when this Screen is destroyed.
    fn drop(&mut self) {
        if self.controller.borrow().is_open() {
            self.controller.borrow_mut().dismiss();
        }
    }
}

impl Screen for ContextMenuScreen {
    /// Mounts the actual overlay host and retains its node plus bounds observation.
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let widget = ContextMenu::new(self.controller.clone()).with_popup_rect_sink(Rc::clone(&self.popup_rect));
        self.mounted_node = Some(cx.mount_child(Box::new(widget)));

        &mut self.placeholder
    }

    /// Requests an ordinary rebuild when the Screen is entered.
    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        self.needs_rebuild = true;
    }

    /// Handles menu navigation KeyDown and explicit Enter/Space selection.
    ///
    /// Escape remains unconsumed for the existing structural dismissal owner. Arrows
    /// change the delegated active path; successful selection settles close before
    /// managed-token queueing. This callback does not execute a command.
    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        let FusedInputEvent::KeyDown { key_code, .. } = event else {
            return false;
        };

        match key_code {
            KeyCode::Escape => false,
            KeyCode::Down => self.update_menu_with(|ctrl| ctrl.surface_mut().navigate_highlight(true)),
            KeyCode::Up => self.update_menu_with(|ctrl| ctrl.surface_mut().navigate_highlight(false)),
            KeyCode::Right => self.update_menu_with(|ctrl| ctrl.surface_mut().navigate_right()),
            KeyCode::Left => self.update_menu_with(|ctrl| ctrl.surface_mut().navigate_left()),
            KeyCode::Enter | KeyCode::Space => {
                let selected = self.update_menu_with(|ctrl| ctrl.surface_mut().select_highlighted());
                if selected && !self.controller.borrow().is_open() {
                    self.finish_selection(cx);
                }

                selected
            }
            _ => false,
        }
    }

    /// Uses the existing popup modal dismissal policy.
    fn dismiss_policy(&self) -> DismissPolicy {
        DismissPolicy::popup_default()
    }

    /// Tests the latest observed logical popup coverage, including prepared chain bounds.
    fn covers_point(&self, logical_pos: Point) -> bool {
        self.popup_rect.get().contains(logical_pos)
    }

    /// Publishes pending paint dirtiness and settles a closed chooser through ordinary flush.
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        // Publish only the mounted host's changed projection before settling close.
        if self.projection_dirty
            && let Some(node) = self.mounted_node
            && let Some(tree) = cx.tree.as_deref_mut()
        {
            tree.mark_paint_dirty(node);
            self.projection_dirty = false;
        }

        if !self.controller.borrow().is_open() {
            self.finish_selection(cx);
        }
    }

    /// Returns enrolled chooser exposures for the existing action publisher.
    fn action_chooser_bindings(&self) -> Vec<(MenuItemId, ActionExposure)> {
        self.controller.borrow().surface().action_bindings().to_vec()
    }

    /// Publishes current owner facts and records actual projection changes for flush.
    fn publish_action_chooser(&mut self, projections: Vec<(MenuItemId, Option<ActionProjection>)>) {
        self.projection_dirty |= self.controller.borrow_mut().surface_mut().publish_actions(projections);
    }

    /// Sets the local rebuild request flag without rebuilding immediately.
    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    /// Consumes the local rebuild request flag.
    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}

impl ContextMenuScreen {
    /// Consumes a managed result, requests modal close, then queues the qualified token.
    fn finish_selection(&self, cx: &mut ScreenContext<'_>) {
        let activation = self.controller.borrow_mut().surface_mut().take_action_activation();
        cx.nav_close_modal();

        if let Some(activation) = activation {
            cx.app.queue_action_activation(activation);
        }
    }
}
