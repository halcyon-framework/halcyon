// RFC-HAL-114 List Widget
// Stage 2: Binds ListState reducer to real widget.
// Stage 3.1: Visual state provider wiring.
// Stage 4: Virtualization - logical item_count may exceed instantiated widgets.
// Stage 5: Scroll-driven visible range (scroll offset → visible_range).
// Stage 6: Focus auto-reveal (desired scroll offset computation, no side effects).
// Stage 7: Scroll application wiring (focus → scroll request callback).
// Stage 9: Spatial Layout Realization - vertical positioning at slot_index * item_height.
//
// ============================================================================
// VIRTUALIZATION RENDER & MOTION MODEL ENFORCEMENT
// ============================================================================
//
// List implements virtualization with STABLE COORDINATE SPACE.
// See scroll_state.rs for the full invariant set (INV-VIRT-SCROLL-*).
//
// KEY ENFORCEMENT POINTS IN layout():
//
// 1. Item positions are computed as ABSOLUTE CONTENT COORDINATES.
//    - child_y = widget_idx * item_height (virtualized mode)
//    - This positions items at their TRUE content-space location.
//    - INV-VIRT-SCROLL-4: Content space is stable and monotonic.
//
// 2. visible_range controls EXISTENCE, not position.
//    - Items outside visible_range are NOT instantiated (no widgets).
//    - Items inside visible_range are positioned at correct absolute offsets.
//    - INV-VIRT-SCROLL-2: Virtualization affects existence, not position.
//
// 3. content_size reports FULL LOGICAL SIZE.
//    - content_size = item_count * item_height (not just visible portion).
//    - ScrollArea uses this to compute correct scroll bounds.
//    - INV-VIRT-SCROLL-4: Scroll extent matches logical content.
//
// 4. No viewport-relative positioning.
//    - Items are NEVER positioned relative to viewport edges.
//    - Scroll transform is applied by ScrollArea, not List.
//    - FORBID-VIRT-4: No viewport-relative positioning for list items.
//
// VALIDATION CHECKLIST:
// - [ ] Fast scroll → items appear at correct absolute positions
// - [ ] Visible range changes → items don't jump or snap
// - [ ] content_size matches full list height
// - [ ] Disable virtualization → identical visual behavior

use crate::core::event::{
    Event, EventPhase, KeyCode, KeyEvent, Modifiers, PointerButton, PointerEventKind,
};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::scroll_state::{AnchorId, AnchorResolver, ScrollAnchor};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::list_state::{
    ListAction, ListItemVisualState, ListState, SelectionMode, reduce_list,
};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use crate::widgets::list_item::ListItem;

// ============================================================================
// Visual Snapshot (RFC-HAL-114 Stage 3.1)
// ============================================================================

/// Internal snapshot of visual state for closure capture.
/// Stored as Rc<RefCell<...>> to allow shared access without borrowing self.
struct ListVisualSnapshot {
    selected_indices: HashSet<usize>,
    focused_index: Option<usize>,
    list_has_focus: bool,
    disabled: bool,
}

impl ListVisualSnapshot {
    fn new() -> Self {
        Self {
            selected_indices: HashSet::new(),
            focused_index: None,
            list_has_focus: false,
            disabled: false,
        }
    }

    /// Derive visual state for an item index.
    fn item_visual_state(&self, index: usize) -> ListItemVisualState {
        ListItemVisualState {
            selected: self.selected_indices.contains(&index),
            focused: self.list_has_focus && self.focused_index == Some(index),
            disabled: self.disabled,
        }
    }
}

// ============================================================================
// List Widget (RFC-HAL-114 Stage 2)
// ============================================================================

/// List widget owning selection state.
///
/// Selection is List-owned, not ListItem-owned (INV-SEL1).
/// Input is mapped to semantic ListActions and processed through the reducer.
///
/// Stage 4: Virtualization - logical item_count may exceed instantiated widgets.
/// Only items in `visible_range` are laid out. Selection/focus operate on logical indices.
///
/// Stage 5: Scroll-driven visible range. When connected to a ScrollArea,
/// scroll offset updates visible_range via `update_visible_range_from_scroll()`.
pub struct List {
    id: WidgetInternalId,
    /// Core selection state (owned by List per INV-SEL1).
    state: ListState,
    /// Number of logical items in the list.
    item_count: usize,
    /// Range of logical indices currently visible/instantiated.
    /// Default: 0..item_count (all items visible).
    /// Stage 4: Only items in this range have widgets laid out.
    visible_range: Range<usize>,
    /// Callback invoked when selection changes.
    on_selection_changed: Option<Box<dyn FnMut(&HashSet<usize>)>>,
    /// Callback invoked when an item is activated (Enter).
    on_activate: Option<Box<dyn FnMut(usize)>>,
    /// Stage 7: Callback invoked when focus changes require scrolling.
    /// The callback receives the desired scroll_y offset.
    /// Called exactly once per focus change that requires scrolling.
    on_scroll_request: Option<Box<dyn FnMut(f32)>>,
    /// Cached bounds from layout.
    bounds: Size,
    /// Children (ListItem nodes).
    children: Vec<NodeId>,
    /// Whether the list widget itself has keyboard focus.
    focused: bool,
    /// Shared visual snapshot for closure capture (Stage 3.1).
    visual_snapshot: Rc<RefCell<ListVisualSnapshot>>,
    /// Stage 5: Uniform item height for visible_range computation.
    /// When set, enables scroll-driven virtualization.
    item_height: f32,
    /// Stage 5: Viewport height for visible_range computation.
    viewport_height: f32,
    /// Stage 9: Pending clicks from ListItem callbacks (index, modifiers).
    /// Processed at start of layout to route clicks back to List.
    pending_clicks: Rc<RefCell<Vec<(usize, Modifiers)>>>,
    /// Number of items to instantiate beyond visible range (overscan window).
    /// Prevents pop-in during fast scroll. Only applies in virtualized mode.
    overscan_items: usize,
}

impl List {
    /// Create a new List with the specified selection mode.
    pub fn new(selection_mode: SelectionMode) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state: ListState::new(selection_mode),
            item_count: 0,
            visible_range: 0..0, // Empty range until item_count is set
            on_selection_changed: None,
            on_activate: None,
            on_scroll_request: None,
            bounds: Size::zero(),
            children: Vec::new(),
            focused: false,
            visual_snapshot: Rc::new(RefCell::new(ListVisualSnapshot::new())),
            item_height: 0.0,
            viewport_height: 0.0,
            pending_clicks: Rc::new(RefCell::new(Vec::new())),
            overscan_items: 2,
        }
    }

    /// Sync the visual snapshot with current state.
    /// Must be called after any mutation to state, focused, or disabled.
    fn sync_visual_snapshot(&self) {
        let mut snapshot = self.visual_snapshot.borrow_mut();
        snapshot.selected_indices = self.state.selected_indices.clone();
        snapshot.focused_index = self.state.focused_index;
        snapshot.list_has_focus = self.focused;
        snapshot.disabled = self.state.disabled;
    }

    /// Set the number of logical items in the list.
    ///
    /// By default, visible_range is set to 0..count (all items visible).
    /// Use `set_visible_range()` after this to virtualize.
    pub fn set_item_count(&mut self, count: usize) {
        self.item_count = count;
        // Default: all items visible
        self.visible_range = 0..count;
    }

    /// Get the number of logical items.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Set the visible range (Stage 4: Virtualization).
    ///
    /// Only items in this range will have widgets laid out.
    /// The range is clamped to 0..item_count.
    /// Selection and focus operate on logical indices, independent of visible_range.
    pub fn set_visible_range(&mut self, range: Range<usize>) {
        // Clamp range to valid bounds
        let start = range.start.min(self.item_count);
        let end = range.end.min(self.item_count).max(start);
        self.visible_range = start..end;
    }

    /// Get the current visible range.
    pub fn visible_range(&self) -> Range<usize> {
        self.visible_range.clone()
    }

    /// Get the number of currently visible/instantiated items.
    pub fn visible_count(&self) -> usize {
        self.visible_range.len()
    }

    // ========================================================================
    // Scroll-Driven Visible Range (RFC-HAL-114 Stage 5)
    // ========================================================================

    /// Set the uniform item height for scroll-driven virtualization.
    ///
    /// All items are assumed to have this height. Variable heights are not supported.
    pub fn set_item_height(&mut self, height: f32) {
        self.item_height = height;
    }

    /// Get the configured item height.
    pub fn item_height(&self) -> f32 {
        self.item_height
    }

    /// Set the viewport height for visible_range computation.
    ///
    /// This is typically the ScrollArea's viewport height.
    pub fn set_viewport_height(&mut self, height: f32) {
        self.viewport_height = height;
    }

    /// Get the configured viewport height.
    pub fn viewport_height(&self) -> f32 {
        self.viewport_height
    }

    /// Update visible_range based on scroll offset.
    ///
    /// Formula:
    /// ```text
    /// first = floor(scroll_y / item_height)
    /// count = ceil(viewport_height / item_height) + 1
    /// visible_range = first .. first + count
    /// (clamped to 0..item_count)
    /// ```
    ///
    /// The +1 ensures partial items at the bottom are included.
    ///
    /// Returns true if visible_range changed (requires relayout).
    pub fn update_visible_range_from_scroll(&mut self, scroll_y: f32) -> bool {
        if self.item_height <= 0.0 || self.item_count == 0 {
            return false;
        }

        // Compute first visible item index
        let first = (scroll_y / self.item_height).floor() as usize;

        // Compute number of items that fit in viewport (+1 for partial at bottom)
        let count = (self.viewport_height / self.item_height).ceil() as usize + 1;

        // Build new range, clamped to valid bounds
        let start = first.min(self.item_count);
        let end = (first + count).min(self.item_count);
        let new_range = start..end;

        if new_range != self.visible_range {
            self.visible_range = new_range;
            true
        } else {
            false
        }
    }

    /// Check if a logical index is within the current visible range.
    pub fn is_in_visible_range(&self, index: usize) -> bool {
        self.visible_range.contains(&index)
    }

    /// Compute the scroll offset needed to make a logical index visible.
    ///
    /// Returns None if item_height is not set.
    /// Returns the scroll_y that would place the item at the top of the viewport.
    pub fn scroll_offset_for_index(&self, index: usize) -> Option<f32> {
        if self.item_height <= 0.0 {
            return None;
        }
        Some(index as f32 * self.item_height)
    }

    // ========================================================================
    // Focus Auto-Reveal (RFC-HAL-114 Stage 6)
    // ========================================================================
    //
    // INVARIANTS:
    // - Pure function: no mutation of any state.
    // - No scrolling side effects (only computes intent).
    // - Requires item_height > 0 && viewport_height > 0.
    // - Focus outside visible_range ⇒ returns scroll intent.
    // - Focus inside visible_range ⇒ returns None.
    // - Empty visible_range is treated as off-screen (above viewport).
    // - Focused index is clamped to valid bounds before computation.
    // ========================================================================

    /// Compute the desired scroll offset to reveal the focused item.
    ///
    /// Returns:
    /// - `None` if no focused item
    /// - `None` if item_count == 0
    /// - `None` if focused item is already within visible_range
    /// - `Some(scroll_y)` if focused item is outside visible_range
    ///
    /// When focused < visible_range.start (above viewport):
    ///   scroll_y = focus * item_height  (top-align)
    ///
    /// When focused >= visible_range.end (below viewport):
    ///   scroll_y = (focus + 1) * item_height - viewport_height
    ///
    /// Result is clamped to ≥ 0.
    ///
    /// This method is pure computation—no side effects, no mutations.
    pub fn desired_scroll_for_focus(&self) -> Option<f32> {
        // No focused item → None
        let raw_focus = self.state.focused_index?;

        // Empty list → None
        if self.item_count == 0 {
            return None;
        }

        // Invalid configuration → None
        if self.item_height <= 0.0 || self.viewport_height <= 0.0 {
            return None;
        }

        // Clamp focused index to valid bounds
        let focus = raw_focus.min(self.item_count.saturating_sub(1));

        // Focus already visible → None
        // Note: empty visible_range never contains any index, so focus is treated as off-screen.
        if self.visible_range.contains(&focus) {
            return None;
        }

        let ih = self.item_height;
        let vh = self.viewport_height;

        // Empty visible_range or focus < start: treat as above viewport (top-align).
        // Focus >= end: treat as below viewport (bottom-align).
        let scroll_y = if self.visible_range.is_empty() || focus < self.visible_range.start {
            // Focus is above viewport (or viewport is empty): top-align
            focus as f32 * ih
        } else {
            // Focus is below viewport: bottom-align (focus is last fully visible)
            (focus as f32 + 1.0) * ih - vh
        };

        // Clamp to ≥ 0
        Some(scroll_y.max(0.0))
    }

    /// Set disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.state.disabled = disabled;
        self.sync_visual_snapshot();
    }

    /// Check if the list is disabled.
    pub fn is_disabled(&self) -> bool {
        self.state.disabled
    }

    /// Check if an item at the given index is selected.
    pub fn is_selected(&self, index: usize) -> bool {
        self.state.selected_indices.contains(&index)
    }

    /// Check if an item at the given index has focus.
    pub fn is_focused(&self, index: usize) -> bool {
        self.state.focused_index == Some(index)
    }

    /// Get the currently focused index.
    pub fn focused_index(&self) -> Option<usize> {
        self.state.focused_index
    }

    /// Get the current selection.
    pub fn selection(&self) -> &HashSet<usize> {
        &self.state.selected_indices
    }

    /// Get the selection mode.
    pub fn selection_mode(&self) -> SelectionMode {
        self.state.selection_mode
    }

    // ========================================================================
    // Visual State Query (RFC-HAL-114 Stage 3)
    // ========================================================================

    /// Get the visual state for an item at the given index.
    ///
    /// Visual state is derived fresh each call (no caching).
    /// - `selected`: derived from selection
    /// - `focused`: true iff item is focused AND list has focus
    /// - `disabled`: list.disabled
    pub fn item_visual_state(&self, index: usize) -> ListItemVisualState {
        ListItemVisualState {
            selected: self.state.selected_indices.contains(&index),
            focused: self.focused && self.state.focused_index == Some(index),
            disabled: self.state.disabled,
        }
    }

    /// Check if the list widget currently has focus.
    pub fn has_focus(&self) -> bool {
        self.focused
    }

    /// Set the selection changed callback (builder pattern).
    pub fn on_selection_changed<F>(mut self, callback: F) -> Self
    where
        F: FnMut(&HashSet<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
        self
    }

    /// Set the selection changed callback (mutable).
    pub fn set_on_selection_changed<F>(&mut self, callback: F)
    where
        F: FnMut(&HashSet<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
    }

    /// Set the activate callback (builder pattern).
    pub fn on_activate<F>(mut self, callback: F) -> Self
    where
        F: FnMut(usize) + 'static,
    {
        self.on_activate = Some(Box::new(callback));
        self
    }

    /// Set the activate callback (mutable).
    pub fn set_on_activate<F>(&mut self, callback: F)
    where
        F: FnMut(usize) + 'static,
    {
        self.on_activate = Some(Box::new(callback));
    }

    // ========================================================================
    // Scroll Request (RFC-HAL-114 Stage 7)
    // ========================================================================

    /// Set the scroll request callback (builder pattern).
    ///
    /// Called when focus changes to an item outside the visible range.
    /// The callback receives the desired scroll_y offset to reveal the focused item.
    /// This enables one-way wiring: List computes intent, caller performs scrolling.
    pub fn on_scroll_request<F>(mut self, callback: F) -> Self
    where
        F: FnMut(f32) + 'static,
    {
        self.on_scroll_request = Some(Box::new(callback));
        self
    }

    /// Set the scroll request callback (mutable).
    ///
    /// Called when focus changes to an item outside the visible range.
    /// The callback receives the desired scroll_y offset to reveal the focused item.
    pub fn set_on_scroll_request<F>(&mut self, callback: F)
    where
        F: FnMut(f32) + 'static,
    {
        self.on_scroll_request = Some(Box::new(callback));
    }

    /// Get immutable reference to state (for testing).
    pub fn state(&self) -> &ListState {
        &self.state
    }

    // ========================================================================
    // Action Dispatch
    // ========================================================================

    /// Dispatch an action through the reducer and fire callbacks.
    fn dispatch(&mut self, action: ListAction) {
        // Stage 7: Capture focus before mutation for change detection.
        let focus_before = self.state.focused_index;

        let result = reduce_list(&mut self.state, action, self.item_count);

        // Sync visual snapshot after state mutation
        self.sync_visual_snapshot();

        // Fire selection changed callback
        if result.selection_changed {
            if let Some(callback) = &mut self.on_selection_changed {
                callback(&self.state.selected_indices);
            }
        }

        // Fire activate callback
        if result.activated {
            if let Some(index) = result.activated_index {
                if let Some(callback) = &mut self.on_activate {
                    callback(index);
                }
            }
        }

        // Stage 7: Fire scroll request callback ONLY on focus change.
        // Called exactly once per focus change that requires scrolling.
        let focus_after = self.state.focused_index;
        if focus_after != focus_before {
            if let Some(scroll_y) = self.desired_scroll_for_focus() {
                if let Some(callback) = &mut self.on_scroll_request {
                    callback(scroll_y);
                }
            }
        }
    }

    // ========================================================================
    // Input Mapping
    // ========================================================================

    /// Handle keyboard input and map to semantic actions.
    /// Public for testing.
    pub fn handle_keyboard(&mut self, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        let shift = event.modifiers.shift;
        let ctrl_or_cmd = event.modifiers.ctrl || event.modifiers.meta;

        let action = match event.key_code {
            KeyCode::Up => {
                if shift {
                    Some(ListAction::ExtendUp)
                } else {
                    Some(ListAction::FocusUp)
                }
            }
            KeyCode::Down => {
                if shift {
                    Some(ListAction::ExtendDown)
                } else {
                    Some(ListAction::FocusDown)
                }
            }
            KeyCode::Home => {
                if shift {
                    Some(ListAction::ExtendHome)
                } else {
                    Some(ListAction::FocusHome)
                }
            }
            KeyCode::End => {
                if shift {
                    Some(ListAction::ExtendEnd)
                } else {
                    Some(ListAction::FocusEnd)
                }
            }
            KeyCode::Space => Some(ListAction::ToggleFocused),
            KeyCode::Enter => Some(ListAction::Activate),
            KeyCode::Escape => Some(ListAction::ClearSelection),
            _ => None,
        };

        if let Some(action) = action {
            self.dispatch(action);
            true
        } else {
            false
        }
    }

    /// Handle a click on an item at the given index.
    pub fn handle_item_click(&mut self, index: usize, modifiers: Modifiers) {
        let action = if modifiers.shift {
            ListAction::ShiftClick { index }
        } else if modifiers.ctrl || modifiers.meta {
            ListAction::CtrlClick { index }
        } else {
            ListAction::Click { index }
        };
        self.dispatch(action);
    }

    /// Handle a click on empty space (below all items).
    pub fn handle_empty_space_click(&mut self) {
        self.dispatch(ListAction::ClickEmptySpace);
    }
}

impl WidgetDowncast for List {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for List {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        // Store children for later reference (widget pool)
        self.children = children.to_vec();

        // Stage 9: Process pending clicks from ListItem callbacks
        let clicks: Vec<_> = self.pending_clicks.borrow_mut().drain(..).collect();
        for (index, modifiers) in clicks {
            self.handle_item_click(index, modifiers);
        }

        // Stage 4: Virtualization
        // - item_count is the logical count (set separately)
        // - visible_range determines which logical indices are visible
        // - children are the widget pool (may be smaller than visible_range.len())
        //
        // If item_count not set explicitly, infer from children for backward compat
        if self.item_count == 0 && !children.is_empty() {
            self.item_count = children.len();
            self.visible_range = 0..children.len();
        }

        // Sync visual snapshot before wiring providers (Stage 3.1)
        self.sync_visual_snapshot();

        // Simple vertical stacking layout (no scrolling)
        let mut y = 0.0;
        let mut max_width = 0.0_f32;

        // Stage 4: Only layout children up to visible_range.len()
        // Each child[i] maps to logical index visible_range.start + i
        //
        // Overscan: Expand instantiation window to prevent pop-in during fast scroll.
        // Only applies in virtualized mode (item_height > 0).
        let (instantiate_start, instantiate_count) = if self.item_height > 0.0 {
            let start = self.visible_range.start.saturating_sub(self.overscan_items);
            let end = (self.visible_range.end + self.overscan_items).min(self.item_count);
            (start, end - start)
        } else {
            (self.visible_range.start, self.visible_range.len())
        };
        let layout_count = instantiate_count.min(children.len());

        for (widget_idx, &child) in children.iter().enumerate().take(layout_count) {
            if let Some((mut child_widget, child_children, _)) = cx.tree.take_widget(child) {
                // Stage 4: Assign logical index dynamically
                let logical_index = instantiate_start + widget_idx;

                if let Some(list_item) = child_widget.as_any_mut().downcast_mut::<ListItem>() {
                    // Set the logical index for this widget
                    list_item.set_index(logical_index);

                    // Stage 3.1: Wire visual state provider
                    let snapshot = Rc::clone(&self.visual_snapshot);
                    list_item.set_visual_state_provider(move |index| {
                        snapshot.borrow().item_visual_state(index)
                    });

                    // Stage 9: Wire click handler to route back to List via pending_clicks
                    let pending = Rc::clone(&self.pending_clicks);
                    list_item.set_on_click(move |index, modifiers| {
                        pending.borrow_mut().push((index, modifiers));
                    });
                }

                let child_constraints = Constraints {
                    min_width: constraints.min_width,
                    max_width: constraints.max_width,
                    min_height: 0.0,
                    max_height: f32::INFINITY,
                };
                let result = child_widget.layout(cx, child_constraints, &child_children);

                // Stage 9: Spatial Layout Realization
                // INV-VIRT-SCROLL-4 ENFORCEMENT: Items positioned at absolute content coordinates.
                // When item_height > 0 (virtualized mode), position at logical_index * item_height.
                // When item_height <= 0, fall back to accumulated height (non-virtualized lists).
                //
                // CRITICAL: child_y is the TRUE position in content space, NOT viewport-relative.
                // FORBID-VIRT-4: We NEVER offset by scroll position here.
                // Scroll transform is applied by ScrollArea's scroll_offset() during paint.
                let child_y = if self.item_height > 0.0 {
                    logical_index as f32 * self.item_height
                } else {
                    y
                };

                // INV-VIRT-OVERSCAN-1: Every instantiated child has logical_index within
                // [visible_range.start - overscan, visible_range.end + overscan).
                debug_assert!(
                    self.item_height <= 0.0
                        || (logical_index
                            >= self.visible_range.start.saturating_sub(self.overscan_items)
                            && logical_index
                                < (self.visible_range.end + self.overscan_items)
                                    .min(self.item_count)),
                    "INV-VIRT-OVERSCAN-1 VIOLATION: logical_index {} outside overscan window [{}, {})",
                    logical_index,
                    self.visible_range.start.saturating_sub(self.overscan_items),
                    (self.visible_range.end + self.overscan_items).min(self.item_count)
                );

                // INV-VIRT-OVERSCAN-2: Child Y position equals logical_index * item_height.
                debug_assert!(
                    self.item_height <= 0.0
                        || (child_y - logical_index as f32 * self.item_height).abs() < 0.01,
                    "INV-VIRT-OVERSCAN-2 VIOLATION: child_y ({}) != logical_index ({}) * item_height ({})",
                    child_y,
                    logical_index,
                    self.item_height
                );

                let child_rect = RectF::new(0.0, child_y, result.size.width, result.size.height);
                cx.tree.restore_widget(child, child_widget, child_rect);

                // Accumulate height for final size calculation
                if self.item_height > 0.0 {
                    y += self.item_height;
                } else {
                    y += result.size.height;
                }
                max_width = max_width.max(result.size.width);
            }
        }

        let width = max_width.clamp(constraints.min_width, constraints.max_width);
        let height = y.clamp(constraints.min_height, constraints.max_height);
        self.bounds = Size::new(width, height);

        // RFC-HAL-131A: For virtualized lists, content_size is the full logical size
        // (item_count * item_height), while size is the rendered visible portion.
        //
        // INV-VIRT-SCROLL-4 ENFORCEMENT: content_size = FULL LOGICAL SIZE.
        // This ensures ScrollArea computes correct max_scroll bounds.
        // Virtualization does NOT alter this mapping.
        let content_size = if self.item_height > 0.0 {
            Size::new(width, self.item_count as f32 * self.item_height)
        } else {
            self.bounds
        };

        // DEBUG ASSERTION: content_size must reflect logical item count.
        // If this fires, virtualization is computing size from visible items only (WRONG).
        debug_assert!(
            self.item_height <= 0.0
                || content_size.height >= self.item_count as f32 * self.item_height - 0.1,
            "INV-VIRT-SCROLL-4 VIOLATION: content_size.height ({}) < logical height ({})",
            content_size.height,
            self.item_count as f32 * self.item_height
        );

        LayoutResult::new(self.bounds, content_size)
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

        if self.state.disabled {
            return false;
        }

        match event {
            Event::Key(ke) => self.handle_keyboard(ke),
            Event::Pointer(pe) => {
                // Handle clicks on empty space (List itself, not items)
                match pe.kind {
                    PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                        // Check if click is below all items
                        let (_, local_y) = pe.local_pos;
                        if local_y >= self.bounds.height || self.item_count == 0 {
                            self.handle_empty_space_click();
                            return true;
                        }
                        false
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        !self.state.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        self.sync_visual_snapshot();
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.sync_visual_snapshot();
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.state.disabled
    }

    fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
        self.dispatch(ListAction::Activate);
    }

    /// RFC-HAL-131A: Return self as AnchorResolver when virtualization is enabled.
    fn as_anchor_resolver(&self) -> Option<&dyn AnchorResolver> {
        if self.item_height > 0.0 && self.item_count > 0 {
            Some(self)
        } else {
            None
        }
    }
}

// ============================================================================
// RFC-HAL-131A: AnchorResolver Implementation
// ============================================================================

impl AnchorResolver for List {
    /// Resolve anchor to logical position in content space.
    ///
    /// Anchor target_id.0 = item index.
    /// Returns Point(0.0, index * item_height + target_offset.y).
    /// Returns None if index >= item_count.
    fn resolve_anchor(&self, anchor: &ScrollAnchor) -> Option<Point> {
        let index = anchor.target_id.0 as usize;

        // Target no longer exists
        if index >= self.item_count {
            return None;
        }

        // Compute Y position: index * item_height + offset within item
        let y = index as f32 * self.item_height + anchor.target_offset.y;

        // X is always 0.0 for vertical list
        Some(Point::new(0.0, y))
    }

    /// Find nearest valid anchor when target is missing.
    ///
    /// Clamps to valid index range, preserving viewport_offset.
    fn find_nearest_anchor(&self, anchor: &ScrollAnchor) -> Option<ScrollAnchor> {
        if self.item_count == 0 {
            return None;
        }

        let index = anchor.target_id.0 as usize;

        // Clamp to valid range
        let clamped_index = index.min(self.item_count - 1);

        // If already valid, return None (caller should use resolve_anchor)
        if clamped_index == index {
            return None;
        }

        // Return new anchor with clamped index, preserving viewport_offset
        Some(ScrollAnchor::new(
            AnchorId::new(clamped_index as u64),
            anchor.target_offset,
            anchor.viewport_offset,
        ))
    }
}
