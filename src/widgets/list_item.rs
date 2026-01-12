// RFC-HAL-114 ListItem Widget
// Stage 2: Stateless item, selection/focus owned by parent List.
// Stage 3: Visual state query via closure.
// Stage 4: Dynamic index via set_index() for virtualization.

use crate::core::event::{Event, EventPhase, Modifiers, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::list_state::ListItemVisualState;

/// Stateless item within a List (INV-SEL1: Selection owned by parent List).
///
/// RFC-HAL-134 Phase 8: Widget Identity & State Stability
/// INV-ID-1: Logical identity is `index`, not slot/pointer/pool position.
/// INV-ID-2: State preserved IFF previous_logical_index == current_logical_index.
/// INV-ID-3: on_rebind() MUST be called when logical index changes.
pub struct ListItem {
    id: WidgetInternalId,
    index: usize,
    /// RFC-HAL-141: Layout-computed bounds for hit-testing.
    /// NOT authoritative geometry - WidgetNode owns that.
    /// Written: layout phase only. Read: event handlers.
    layout_bounds: Size,
    previous_height: f32,
    child: Option<NodeId>,
    on_click: Option<Box<dyn FnMut(usize, Modifiers)>>,
    on_height_change: Option<Box<dyn FnMut(usize, f32)>>,
    visual_state_provider: Option<Box<dyn Fn(usize) -> ListItemVisualState>>,
    // RFC-HAL-134 Phase 8: Track previous logical index for rebind detection.
    // INV-ID-2: Used to determine if state preservation is permitted.
    last_logical_index: Option<usize>,
}

impl ListItem {
    /// Create a new ListItem with the given index.
    pub fn new(index: usize) -> Self {
        Self {
            id: WidgetInternalId::new(),
            index,
            layout_bounds: Size::zero(),
            previous_height: 0.0,
            child: None,
            on_click: None,
            on_height_change: None,
            visual_state_provider: None,
            last_logical_index: None,
        }
    }

    /// Create a ListItem with a child content node.
    pub fn with_child(mut self, child: NodeId) -> Self {
        self.child = Some(child);
        self
    }

    /// Get the item index.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Set the item index (Stage 4: Virtualization).
    ///
    /// Called by parent List during layout to assign logical indices dynamically.
    /// In virtualized mode, widget indices are reassigned each layout pass.
    ///
    /// RFC-HAL-134 Phase 8: This method ONLY updates the index field.
    /// The parent List MUST call on_rebind() if the logical index changed.
    /// INV-ID-3: Silent reuse is forbidden — on_rebind() is mandatory on change.
    pub fn set_index(&mut self, index: usize) {
        self.index = index;
    }

    /// Get the last logical index this widget was bound to.
    ///
    /// RFC-HAL-134 Phase 8: Used by parent List to detect rebind need.
    /// INV-ID-2: If last_logical_index != Some(new_index), rebind is required.
    pub fn last_logical_index(&self) -> Option<usize> {
        self.last_logical_index
    }

    /// RFC-HAL-134 Phase 8: Mandatory rebind hook for widget reuse.
    ///
    /// INV-ID-3 — Mandatory Rebind on Index Change:
    ///   When a widget is reused for a different logical index, this method
    ///   MUST be invoked. No old state may survive.
    ///
    /// This method:
    /// - Clears ALL transient state:
    ///   - `previous_height`: height change detection (old item's measurement history)
    ///   - `bounds`: layout cache (old item's size)
    /// - Updates last_logical_index tracking
    /// - Does NOT clear callbacks (re-wired each layout by parent)
    ///
    /// INV-ID-2 — State Preservation Rule:
    ///   After on_rebind(), the widget behaves as if freshly created for this index.
    pub fn on_rebind(&mut self, new_logical_index: usize) {
        // INV-ID-3: Clear ALL transient state associated with old logical item.
        // previous_height relates to the OLD item's measurement history.
        // Preserving it would cause incorrect height-change detection.
        self.previous_height = 0.0;

        // bounds is the layout cache from the old item.
        // Preserving it could cause incorrect hit testing or painting.
        self.layout_bounds = Size::zero();

        // Update tracking for next rebind detection.
        self.last_logical_index = Some(new_logical_index);

        // Debug assertion: index should already be set by set_index()
        debug_assert!(
            self.index == new_logical_index,
            "INV-ID-3 VIOLATION: on_rebind({}) called but index is {}. \
             Parent must call set_index() before on_rebind().",
            new_logical_index,
            self.index
        );
    }

    /// Set the click callback (called by parent List).
    pub fn set_on_click<F>(&mut self, callback: F)
    where
        F: FnMut(usize, Modifiers) + 'static,
    {
        self.on_click = Some(Box::new(callback));
    }

    /// Set the click callback (builder pattern).
    pub fn on_click<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize, Modifiers) + 'static,
    {
        self.on_click = Some(Box::new(callback));
        self
    }

    /// Set the height change callback (variable-height mode).
    pub(crate) fn set_on_height_change<F>(&mut self, callback: F)
    where
        F: FnMut(usize, f32) + 'static,
    {
        self.on_height_change = Some(Box::new(callback));
    }

    // Stage 3: Visual State Query

    /// Set the visual state provider.
    pub fn set_visual_state_provider<F>(&mut self, provider: F)
    where
        F: Fn(usize) -> ListItemVisualState + 'static,
    {
        self.visual_state_provider = Some(Box::new(provider));
    }

    /// Set the visual state provider (builder pattern).
    pub fn with_visual_state_provider<F>(mut self, provider: F) -> Self
    where
        F: Fn(usize) -> ListItemVisualState + 'static,
    {
        self.visual_state_provider = Some(Box::new(provider));
        self
    }

    /// Query the current visual state for this item.
    pub fn visual_state(&self) -> ListItemVisualState {
        self.visual_state_provider
            .as_ref()
            .map(|provider| provider(self.index))
            .unwrap_or_default()
    }

    // =========================================================================
    // Test-only accessors for transient state verification
    // RFC-HAL-134 Phase 8: Used to verify on_rebind() clears transient state.
    // These are pub(crate) so internal tests (src/tests/) can access them.
    // =========================================================================

    /// Get the previous_height transient field (test-only).
    ///
    /// RFC-HAL-134 Phase 8: Used to verify on_rebind() clears height tracking.
    pub(crate) fn test_previous_height(&self) -> f32 {
        self.previous_height
    }

    /// Get the bounds transient field (test-only).
    ///
    /// RFC-HAL-134 Phase 8: Used to verify on_rebind() clears layout cache.
    pub(crate) fn test_bounds(&self) -> Size {
        self.layout_bounds
    }

    /// Set the previous_height transient field (test-only).
    ///
    /// RFC-HAL-134 Phase 8: Used to simulate measurement history for testing.
    pub(crate) fn test_set_previous_height(&mut self, height: f32) {
        self.previous_height = height;
    }

    /// Set the bounds transient field (test-only).
    ///
    /// RFC-HAL-134 Phase 8: Used to simulate layout cache for testing.
    pub(crate) fn test_set_bounds(&mut self, bounds: Size) {
        self.layout_bounds = bounds;
    }
}

impl WidgetDowncast for ListItem {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ListItem {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // Geometry precedence: theme token (if available) → constructor default
        // RFC-HAL-094 / RFC-HAL-096C
        let min_row_h = cx.theme.list_geom.row_height_min;

        let child = self.child.or_else(|| children.first().copied());

        let new_height = if let Some(child_id) = child {
            if let Some((mut child_widget, child_children, _)) = cx.tree.take_widget(child_id) {
                let result = child_widget.layout(cx, constraints, &child_children);
                let child_rect = RectF::new(0.0, 0.0, result.size.width, result.size.height);
                cx.tree.restore_widget(child_id, child_widget, child_rect);

                // DEBUG: Stamp layout epoch (ListItem bypasses layout_child, must stamp manually)
                #[cfg(debug_assertions)]
                if let Some(node) = cx.tree.node_mut(child_id) {
                    node.layout_epoch = crate::core::app::current_layout_epoch();
                }

                self.layout_bounds = result.size;
                result.size.height
            } else {
                let size = Size::new(constraints.min_width, constraints.min_height.max(min_row_h));
                self.layout_bounds = size;
                size.height
            }
        } else {
            let size = Size::new(constraints.min_width, constraints.min_height.max(min_row_h));
            self.layout_bounds = size;
            size.height
        };

        // Stage 0: Report height change for next frame's anchor resolution.
        if (new_height - self.previous_height).abs() > 0.01 && self.previous_height > 0.0 {
            if let Some(callback) = &mut self.on_height_change {
                callback(self.index, new_height);
            }
        }
        self.previous_height = new_height;

        LayoutResult::fit(self.layout_bounds)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down
                | PointerEventKind::DoubleClick
                | PointerEventKind::TripleClick => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    cx.capture_pointer(PointerButton::Primary);
                    true
                }
                PointerEventKind::Up => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    let (local_x, local_y) = pe.local_pos;
                    let inside = local_x >= 0.0
                        && local_x <= self.layout_bounds.width
                        && local_y >= 0.0
                        && local_y <= self.layout_bounds.height;
                    if inside {
                        if let Some(callback) = &mut self.on_click {
                            callback(self.index, pe.modifiers);
                        }
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        false
    }
}
