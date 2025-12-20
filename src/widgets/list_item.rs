// RFC-HAL-114 ListItem Widget
// Stage 2: Stateless item within a List. Selection/focus state owned by parent List.
// Stage 3: Visual State Query.
// Stage 4: Dynamic index via set_index() for virtualization.

use crate::core::event::{Event, EventPhase, Modifiers, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::list_state::ListItemVisualState;

// ============================================================================
// ListItem Widget (RFC-HAL-114 Stage 2)
// ============================================================================

/// Stateless item within a List.
///
/// Selection and focus state are owned by the parent List (INV-SEL1).
/// ListItem only stores its index and handles hit-testing.
/// Visual state is queried via closure (Stage 3), not stored.
pub struct ListItem {
    id: WidgetInternalId,
    /// Index of this item within the parent List.
    index: usize,
    /// Cached bounds from layout.
    bounds: Size,
    /// Child content node.
    child: Option<NodeId>,
    /// Callback to notify parent List of click.
    /// This is set by the List during tree construction.
    on_click: Option<Box<dyn FnMut(usize, Modifiers)>>,
    /// Callback to query visual state from parent List (Stage 3).
    /// Returns fresh visual state for this item's index.
    visual_state_provider: Option<Box<dyn Fn(usize) -> ListItemVisualState>>,
}

impl ListItem {
    /// Create a new ListItem with the given index.
    pub fn new(index: usize) -> Self {
        Self {
            id: WidgetInternalId::new(),
            index,
            bounds: Size::zero(),
            child: None,
            on_click: None,
            visual_state_provider: None,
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
    pub fn set_index(&mut self, index: usize) {
        self.index = index;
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

    // ========================================================================
    // Visual State Query (RFC-HAL-114 Stage 3)
    // ========================================================================

    /// Set the visual state provider (called by parent List).
    ///
    /// The provider returns fresh visual state for a given index.
    /// ListItem does NOT store the state; it queries on demand.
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
    ///
    /// Returns `ListItemVisualState::default()` if no provider is set.
    /// Visual state is always derived fresh (no caching).
    pub fn visual_state(&self) -> ListItemVisualState {
        self.visual_state_provider
            .as_ref()
            .map(|provider| provider(self.index))
            .unwrap_or_default()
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
        // Use first child if available, otherwise use children from parameter
        let child = self.child.or_else(|| children.first().copied());

        if let Some(child_id) = child {
            if let Some((mut child_widget, child_children, _)) = cx.tree.take_widget(child_id) {
                let result = child_widget.layout(cx, constraints, &child_children);
                let child_rect = RectF::new(0.0, 0.0, result.size.width, result.size.height);
                cx.tree.restore_widget(child_id, child_widget, child_rect);
                self.bounds = result.size;
                return LayoutResult::fit(self.bounds);
            }
        }

        // No child: use minimum size
        let size = Size::new(constraints.min_width, constraints.min_height.max(24.0));
        self.bounds = size;
        LayoutResult::fit(size)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // Stage 2: No paint rules. Children are painted by tree traversal.
    }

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
                    // Capture pointer for proper up detection
                    cx.capture_pointer(PointerButton::Primary);
                    true
                }
                PointerEventKind::Up => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    // Check if still inside bounds
                    let (local_x, local_y) = pe.local_pos;
                    let inside = local_x >= 0.0
                        && local_x <= self.bounds.width
                        && local_y >= 0.0
                        && local_y <= self.bounds.height;

                    if inside {
                        // Notify parent of click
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
        // ListItem itself is not focusable; focus is managed by parent List
        false
    }
}
