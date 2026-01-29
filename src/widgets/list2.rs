// =============================================================================
// List2: TabularView-backed List Widget
// =============================================================================
//
// List2 is a real Widget that mirrors List v1's interaction logic structure
// while using TabularView as the selection/focus authority.
//
// Architecture:
// - TabularView owns selection/focus state (single source of truth)
// - List2 owns transient interaction state (drag, hover, pressed, range session)
// - List2 translates interactions into TabularView intents
// - Range union uses SetSelection intent (one batch operation)
//
// Event handling mirrors List v1:
// - Same capture/target phase logic
// - Same drag start/move/end state machine
// - Same activation suppression during drag
// =============================================================================

use std::any::Any;
use std::collections::HashSet;
use std::ops::Range;

use crate::core::event::{Event, EventPhase, KeyEvent, PointerButton, PointerEventKind};
use crate::core::input_projection::{InputProjectionProvider, LogicalItemId, ProjectedAction};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::ordered_selection::{SelectionInteractionModel, SelectionMode};
use crate::core::paint::Color;
use crate::core::scroll_state::{AnchorId, AnchorResolver, ScrollAnchor};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::column::Column;
use crate::widgets::tabular_view::intents::{FocusIntent, SelectionIntent, TabularIntent};
use crate::widgets::tabular_view::row::RowId;

// =============================================================================
// List2 Widget
// =============================================================================

/// List2: TabularView-backed list widget with List v1 interaction semantics.
pub struct List2 {
    id: WidgetInternalId,

    /// Embedded TabularView (selection/focus authority).
    tabular: TabularSubstrate,

    /// Row IDs for index-to-RowId mapping.
    row_ids: Vec<RowId>,

    /// Selection mode.
    selection_mode: SelectionMode,

    /// Interaction model (immediate vs transactional).
    interaction_model: SelectionInteractionModel,

    /// Item count.
    item_count: usize,

    /// Uniform item height.
    item_height: f32,

    /// Use theme row height token.
    /// When true, item_height is resolved from cx.theme.list_geom.row_height at layout.
    /// Set to false when set_item_height() is called (explicit user override).
    /// RFC-HAL-094/RFC-HAL-096C: Row height must be token-driven, not hardcoded.
    use_theme_row_height: bool,

    /// Visible range (for virtualization).
    visible_range: Range<usize>,

    /// Layout bounds.
    layout_bounds: Size,

    /// Viewport height (cached from constraints).
    viewport_height: f32,

    /// Scroll Y position.
    scroll_y: f32,

    /// Requested scroll Y for focus reveal.
    /// Set by navigation handlers, consumed by post_layout_resolve_scroll_anchors.
    requested_scroll_y: Option<f32>,

    /// Widget has focus.
    focused: bool,

    /// Disabled state.
    disabled: bool,

    /// Zebra striping enabled (alternating row colors).
    /// Default: true (matches List v1 default).
    zebra_enabled: bool,

    // =========================================================================
    // Transient Interaction State (List2-owned, NOT authoritative)
    // =========================================================================
    /// Hovered item index.
    hovered_index: Option<usize>,

    /// Pressed item index.
    pressed_index: Option<usize>,

    // =========================================================================
    // RFC-HAL-135: Drag Selection State
    // =========================================================================
    /// Drag selection active.
    drag_active: bool,

    /// Drag anchor index.
    drag_anchor: Option<usize>,

    /// Last index during drag.
    drag_last_index: Option<usize>,

    /// Whether drag extended selection (for activation suppression).
    drag_did_extend: bool,

    /// Ctrl+click already handled in capture phase.
    ctrl_click_handled_index: Option<usize>,

    // =========================================================================
    // Range Session State (for base ∪ range computation)
    // =========================================================================
    /// Range session active.
    range_session_active: bool,

    /// Snapshot of selection at range session start.
    range_base_snapshot: Vec<RowId>,

    /// Range anchor RowId.
    range_anchor: Option<RowId>,

    // =========================================================================
    // Transactional Mode State
    // =========================================================================
    /// Transaction active.
    transaction_active: bool,

    /// Committed selection snapshot.
    committed_selection: Vec<RowId>,

    // =========================================================================
    // Callbacks
    // =========================================================================
    /// Selection changed callback.
    on_selection_changed: Option<Box<dyn FnMut(&HashSet<usize>)>>,

    /// Activation callback.
    on_activate: Option<Box<dyn FnMut(usize)>>,
}

impl List2 {
    /// Create a new List2 with the specified selection mode.
    pub fn new(selection_mode: SelectionMode) -> Self {
        Self::new_with_config(selection_mode, 0, 24.0)
    }

    /// Create with configuration.
    fn new_with_config(selection_mode: SelectionMode, item_count: usize, item_height: f32) -> Self {
        let mut tabular = TabularSubstrate::new();

        // Single column for list.
        tabular.add_column(Column::new(200.0));

        // Forward selection mode to TabularSubstrate (authoritative).
        tabular.set_selection_mode(selection_mode);

        // INV-TV-ROW-HEIGHT-CONSISTENCY: Set fixed row height BEFORE adding rows.
        // This ensures RowModel uses the correct height for all rows.
        tabular.set_fixed_row_height(item_height);

        // Create row IDs.
        let row_ids: Vec<RowId> = (0..item_count).map(|_| RowId::new()).collect();
        for &id in &row_ids {
            tabular.add_row_with_height(id, item_height);
        }

        // INV-LIST2-ROW-ORDERING: List2 owns row ordering for its embedded TabularView.
        // TabularView requires non-empty sorted_indices for virtualization to work.
        // List2 uses natural order (identity mapping) since it doesn't support sorting.
        tabular.set_sorted_indices((0..item_count).collect());

        Self {
            id: WidgetInternalId::new(),
            tabular,
            row_ids,
            selection_mode,
            interaction_model: SelectionInteractionModel::Immediate,
            item_count,
            item_height,
            use_theme_row_height: true,
            visible_range: 0..item_count,
            layout_bounds: Size::zero(),
            viewport_height: 0.0,
            scroll_y: 0.0,
            requested_scroll_y: None,
            focused: false,
            disabled: false,
            zebra_enabled: true,
            hovered_index: None,
            pressed_index: None,
            drag_active: false,
            drag_anchor: None,
            drag_last_index: None,
            drag_did_extend: false,
            ctrl_click_handled_index: None,
            range_session_active: false,
            range_base_snapshot: Vec::new(),
            range_anchor: None,
            transaction_active: false,
            committed_selection: Vec::new(),
            on_selection_changed: None,
            on_activate: None,
        }
    }

    // =========================================================================
    // Configuration
    // =========================================================================

    /// Set item count.
    pub fn set_item_count(&mut self, count: usize) {
        let current = self.row_ids.len();
        if count > current {
            for _ in current..count {
                let id = RowId::new();
                self.row_ids.push(id);
                self.tabular.add_row_with_height(id, self.item_height);
            }
        } else if count < current {
            self.row_ids.truncate(count);
            self.tabular.clear_rows();
            for &id in &self.row_ids {
                self.tabular.add_row_with_height(id, self.item_height);
            }
        }
        self.item_count = count;
        self.visible_range = 0..count;

        // INV-LIST2-ROW-ORDERING: Update sorted_indices after row count change.
        // Must happen after rows are added/removed, before scroll-based realization.
        self.tabular.set_sorted_indices((0..count).collect());
    }

    /// Get item count.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Set item height.
    ///
    /// **INV-TV-ROW-HEIGHT-CONSISTENCY**: Updates both List2's cached item_height
    /// and TabularView's RowModel to ensure paint and hit-test use the same geometry.
    ///
    /// **RFC-HAL-094/096C**: Explicit call disables theme-driven row height.
    /// After calling this, List2 uses the specified height instead of theme token.
    pub fn set_item_height(&mut self, height: f32) {
        // Explicit override disables theme-driven row height.
        self.use_theme_row_height = false;
        self.item_height = height;
        // INV-TV-ROW-HEIGHT-CONSISTENCY: Set fixed row height BEFORE rebuilding rows.
        // This ensures RowModel uses the correct height for all rows.
        self.tabular.set_fixed_row_height(height);
        // Rebuild TabularView rows with new height to maintain geometry consistency.
        self.tabular.clear_rows();
        for &id in &self.row_ids {
            self.tabular.add_row_with_height(id, height);
        }

        // INV-LIST2-ROW-ORDERING: Rebuild sorted_indices after row rebuild.
        self.tabular
            .set_sorted_indices((0..self.item_count).collect());
    }

    /// Get item height.
    pub fn item_height(&self) -> f32 {
        self.item_height
    }

    /// Set scroll Y position.
    ///
    /// **INV-SCROLL-SINGLE-SOURCE**: Forwards scroll to TabularView.
    /// TabularView is the authority for scroll state during hit-testing.
    /// List2 maintains a local copy for backward compatibility only.
    pub fn set_scroll_y(&mut self, scroll_y: f32) {
        self.scroll_y = scroll_y;
        // INV-SCROLL-SINGLE-SOURCE: Forward to TabularView.
        self.tabular.set_scroll_y(scroll_y);
    }

    /// Get scroll Y position.
    pub fn scroll_y(&self) -> f32 {
        // Return TabularView's scroll_y as the authoritative value.
        self.tabular.scroll_y()
    }

    /// Take the requested scroll Y for focus reveal.
    ///
    /// Called by post_layout_resolve_scroll_anchors to consume scroll requests.
    /// Returns None if no scroll request is pending.
    pub fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.requested_scroll_y.take()
    }

    /// Check if there's a pending scroll request.
    pub fn has_requested_scroll(&self) -> bool {
        self.requested_scroll_y.is_some()
    }

    /// Update visible range from external scroll offset (scroll sync entry point).
    ///
    /// Called by the engine's scroll sync mechanism to propagate ScrollArea's
    /// scroll offset to List2's embedded TabularView.
    ///
    /// Returns true if the visible range changed (caller should mark layout dirty).
    pub fn update_visible_range_from_scroll(&mut self, scroll_y: f32) -> bool {
        self.scroll_y = scroll_y;
        self.tabular.update_visible_range_from_scroll(scroll_y)
    }

    /// Set selection mode.
    ///
    /// Forwards to TabularSubstrate (authoritative). Local field kept for
    /// temporary compatibility during migration.
    pub fn set_selection_mode(&mut self, mode: SelectionMode) {
        self.selection_mode = mode;
        self.tabular.set_selection_mode(mode);
    }

    /// Get selection mode.
    ///
    /// Reads from TabularSubstrate (authoritative).
    pub fn selection_mode(&self) -> SelectionMode {
        self.tabular.selection_mode()
    }

    /// Set interaction model.
    ///
    /// Forwards to TabularSubstrate (authoritative). Local field kept for
    /// temporary compatibility during migration.
    pub fn set_interaction_model(&mut self, model: SelectionInteractionModel) {
        self.interaction_model = model;
        self.tabular.set_interaction_model(model);
    }

    /// Get interaction model.
    ///
    /// Reads from TabularSubstrate (authoritative).
    pub fn interaction_model(&self) -> SelectionInteractionModel {
        self.tabular.interaction_model()
    }

    /// Check if transactional mode.
    ///
    /// Reads from TabularSubstrate (authoritative).
    pub fn is_transactional(&self) -> bool {
        self.tabular.is_transactional()
    }

    /// Set disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    /// Check if disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Set selection changed callback.
    pub fn set_on_selection_changed<F>(&mut self, callback: F)
    where
        F: FnMut(&HashSet<usize>) + 'static,
    {
        self.on_selection_changed = Some(Box::new(callback));
    }

    /// Set activation callback.
    pub fn set_on_activate<F>(&mut self, callback: F)
    where
        F: FnMut(usize) + 'static,
    {
        self.on_activate = Some(Box::new(callback));
    }

    // =========================================================================
    // TabularView Access
    // =========================================================================

    /// Get read-only access to TabularView.
    pub fn tabular_view(&self) -> &TabularSubstrate {
        &self.tabular
    }

    /// Get mutable access to TabularView.
    pub fn tabular_view_mut(&mut self) -> &mut TabularSubstrate {
        &mut self.tabular
    }

    // =========================================================================
    // Index/RowId Conversion
    // =========================================================================

    fn index_to_row_id(&self, index: usize) -> Option<RowId> {
        self.row_ids.get(index).copied()
    }

    fn row_id_to_index(&self, row_id: RowId) -> Option<usize> {
        self.row_ids.iter().position(|&id| id == row_id)
    }

    // =========================================================================
    // Selection State Accessors
    // =========================================================================

    /// Check if an item is selected.
    pub fn is_selected(&self, index: usize) -> bool {
        self.index_to_row_id(index)
            .map(|id| self.tabular.selection_state().is_selected(id))
            .unwrap_or(false)
    }

    /// Get current selection as indices.
    pub fn selection(&self) -> HashSet<usize> {
        self.tabular
            .selection_state()
            .selected_rows()
            .iter()
            .filter_map(|&id| self.row_id_to_index(id))
            .collect()
    }

    /// Check if any selection exists.
    pub fn has_selection(&self) -> bool {
        self.tabular.selection_state().has_selection()
    }

    /// Get selection count.
    pub fn selection_count(&self) -> usize {
        self.tabular.selection_state().count()
    }

    /// Get persistent anchor index.
    pub fn persistent_anchor(&self) -> Option<usize> {
        self.tabular
            .selection_state()
            .anchor()
            .and_then(|id| self.row_id_to_index(id))
    }

    // =========================================================================
    // Focus State Accessors
    // =========================================================================

    /// Check if an item is focused.
    pub fn is_focused(&self, index: usize) -> bool {
        self.index_to_row_id(index)
            .map(|id| {
                self.tabular
                    .focus_state()
                    .focused()
                    .map(|c| c.row_id == id)
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    }

    /// Get focused index.
    pub fn focused_index(&self) -> Option<usize> {
        self.tabular
            .focus_state()
            .focused()
            .and_then(|c| self.row_id_to_index(c.row_id))
    }

    /// Check if list has focus.
    pub fn has_focus(&self) -> bool {
        self.focused
    }

    // =========================================================================
    // Transactional API
    // =========================================================================

    /// Begin transaction.
    pub fn begin_transaction(&mut self) -> bool {
        if self.transaction_active {
            return false;
        }
        self.transaction_active = true;
        self.committed_selection = self.tabular.selection_state().selected_rows().to_vec();
        true
    }

    /// Check if transaction active.
    pub fn is_transaction_active(&self) -> bool {
        self.transaction_active
    }

    /// Commit transaction.
    pub fn commit_transaction(&mut self) -> Option<HashSet<usize>> {
        if !self.transaction_active {
            return None;
        }
        self.transaction_active = false;
        self.committed_selection = self.tabular.selection_state().selected_rows().to_vec();
        Some(self.selection())
    }

    /// Cancel transaction.
    pub fn cancel_transaction(&mut self) -> bool {
        if !self.transaction_active {
            return false;
        }
        self.transaction_active = false;
        // Restore committed selection.
        let rows = self.committed_selection.clone();
        let anchor = rows.first().copied();
        self.tabular
            .handle_intent(&TabularIntent::Selection(SelectionIntent::SetSelection {
                rows,
                anchor,
            }));
        true
    }

    /// Get working selection.
    pub fn working_selection(&self) -> HashSet<usize> {
        self.selection()
    }

    /// Get committed selection.
    pub fn committed_selection(&self) -> HashSet<usize> {
        self.committed_selection
            .iter()
            .filter_map(|&id| self.row_id_to_index(id))
            .collect()
    }

    // =========================================================================
    // Drag State Accessors
    // =========================================================================

    /// Get drag anchor index.
    pub fn drag_anchor_index(&self) -> Option<usize> {
        self.drag_anchor
    }

    /// Check if drag active.
    pub fn is_drag_active(&self) -> bool {
        self.drag_active
    }

    // =========================================================================
    // Selection Operations (via TabularView intents)
    // =========================================================================

    /// Clear all selection.
    fn clear_selection(&mut self) {
        self.tabular
            .handle_intent(&TabularIntent::Selection(SelectionIntent::ClearSelection));
        self.end_range_session();
    }

    /// Select a single row (List v1: Click action).
    fn action_click(&mut self, index: usize) {
        self.end_range_session();
        if let Some(row_id) = self.index_to_row_id(index) {
            self.tabular
                .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
                    row_id,
                }));
            self.set_focus(index);
            self.fire_selection_changed();
        }
    }

    /// Toggle selection (List v1: CtrlClick action).
    fn action_ctrl_click(&mut self, index: usize) {
        self.end_range_session();
        if let Some(row_id) = self.index_to_row_id(index) {
            self.tabular
                .handle_intent(&TabularIntent::Selection(SelectionIntent::ToggleRow {
                    row_id,
                }));
            self.set_focus(index);
            self.fire_selection_changed();
        }
    }

    /// Shift+click range (List v1: ShiftClick action).
    fn action_shift_click(&mut self, index: usize) {
        if self.selection_mode() == SelectionMode::Single {
            self.action_click(index);
            return;
        }

        // Determine anchor.
        let anchor = self
            .persistent_anchor()
            .or_else(|| self.focused_index())
            .or_else(|| self.first_selected_index())
            .unwrap_or(index);

        // End existing session, start fresh.
        self.end_range_session();
        self.begin_range_session(anchor);

        // Apply range session.
        self.apply_range_session(index);
        self.set_focus(index);
        self.fire_selection_changed();
    }

    /// Drag selection (List v1: DragSelect action).
    fn action_drag_select(&mut self, anchor: usize, index: usize) {
        if self.selection_mode() != SelectionMode::Multi {
            return;
        }

        // Start session if not active or anchor changed.
        let anchor_id = self.index_to_row_id(anchor);
        let is_new_drag = !self.range_session_active || self.range_anchor != anchor_id;
        if is_new_drag {
            self.begin_range_session(anchor);
        }

        self.apply_range_session(index);
        self.set_focus(index);
        self.fire_selection_changed();
    }

    /// End drag (List v1: DragEnd action).
    fn action_drag_end(&mut self) {
        self.end_range_session();
        // In transactional mode, clear anchor.
        if self.is_transactional() && self.transaction_active {
            // Clear anchor via SetSelection with same rows but no anchor.
            let rows = self.tabular.selection_state().selected_rows().to_vec();
            self.tabular
                .handle_intent(&TabularIntent::Selection(SelectionIntent::SetSelection {
                    rows,
                    anchor: None,
                }));
        }
    }

    /// Focus to index (List v1: FocusTo action).
    fn action_focus_to(&mut self, index: usize) {
        self.end_range_session();
        self.set_focus(index);
    }

    /// Toggle focused (List v1: ToggleFocused action).
    fn action_toggle_focused(&mut self) {
        if self.selection_mode() == SelectionMode::None {
            return;
        }
        if let Some(idx) = self.focused_index() {
            if let Some(row_id) = self.index_to_row_id(idx) {
                if self.selection_mode() == SelectionMode::Multi {
                    self.tabular.handle_intent(&TabularIntent::Selection(
                        SelectionIntent::ToggleRow { row_id },
                    ));
                } else {
                    self.tabular.handle_intent(&TabularIntent::Selection(
                        SelectionIntent::SelectRow { row_id },
                    ));
                }
                self.fire_selection_changed();
            }
        }
    }

    /// Activate (List v1: Activate action).
    fn action_activate(&mut self) {
        if let Some(idx) = self.focused_index() {
            if let Some(callback) = &mut self.on_activate {
                callback(idx);
            }
        }
    }

    /// Click empty space (List v1: ClickEmptySpace action).
    fn action_click_empty_space(&mut self) {
        if self.is_transactional() {
            return;
        }
        self.clear_selection();
        self.fire_selection_changed();
    }

    // =========================================================================
    // Focus Operations
    // =========================================================================

    fn column_id(&self) -> crate::widgets::tabular_view::column::ColumnId {
        self.tabular.column_model().columns()[0].id
    }

    fn set_focus(&mut self, index: usize) {
        if let Some(row_id) = self.index_to_row_id(index) {
            let col_id = self.column_id();
            self.tabular
                .handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
                    row_id,
                    column_id: col_id,
                }));

            // Request scroll to reveal the focused row.
            // List2 uses natural order, so index == visual position.
            if let Some(scroll_y) = self.tabular.compute_scroll_to_reveal_index(index) {
                self.requested_scroll_y = Some(scroll_y);
            }
        }
    }

    // =========================================================================
    // Range Session Management
    // =========================================================================

    fn begin_range_session(&mut self, anchor_index: usize) {
        if let Some(anchor_id) = self.index_to_row_id(anchor_index) {
            self.range_session_active = true;
            self.range_base_snapshot = self.tabular.selection_state().selected_rows().to_vec();
            self.range_anchor = Some(anchor_id);
        }
    }

    fn end_range_session(&mut self) {
        self.range_session_active = false;
        self.range_base_snapshot.clear();
        self.range_anchor = None;
    }

    /// Apply range session: compute base ∪ range and set selection via SetSelection.
    fn apply_range_session(&mut self, end_index: usize) {
        let anchor_id = match self.range_anchor {
            Some(id) => id,
            None => return,
        };

        let end_id = match self.index_to_row_id(end_index) {
            Some(id) => id,
            None => return,
        };

        // Compute range [anchor..end].
        let range_rows = self.compute_row_range(anchor_id, end_id);

        // Compute union: base ∪ range using HashSet for O(n) instead of O(n²).
        let mut union_set: HashSet<RowId> = self.range_base_snapshot.iter().copied().collect();
        for row_id in &range_rows {
            union_set.insert(*row_id);
        }
        let union: Vec<RowId> = union_set.into_iter().collect();

        // Set selection via single SetSelection intent.
        self.tabular
            .handle_intent(&TabularIntent::Selection(SelectionIntent::SetSelection {
                rows: union,
                anchor: self.range_anchor,
            }));
    }

    fn compute_row_range(&self, anchor: RowId, target: RowId) -> Vec<RowId> {
        let anchor_idx = self.row_id_to_index(anchor);
        let target_idx = self.row_id_to_index(target);

        match (anchor_idx, target_idx) {
            (Some(a), Some(t)) => {
                let (start, end) = if a <= t { (a, t) } else { (t, a) };
                (start..=end)
                    .filter_map(|i| self.index_to_row_id(i))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn first_selected_index(&self) -> Option<usize> {
        self.tabular
            .selection_state()
            .selected_rows()
            .iter()
            .filter_map(|&id| self.row_id_to_index(id))
            .min()
    }

    // =========================================================================
    // Range Selection Teardown
    // =========================================================================

    /// Finalize range selection and clean up drag state.
    /// INV-RANGE-TEARDOWN-1: Single-authority teardown.
    fn finalize_range_selection(&mut self) {
        if !self.drag_active && !self.range_session_active {
            return;
        }

        self.drag_active = false;
        self.drag_anchor = None;
        self.drag_last_index = None;
        self.drag_did_extend = false;

        self.action_drag_end();
    }

    // =========================================================================
    // Callback Firing
    // =========================================================================

    fn fire_selection_changed(&mut self) {
        let selection = self.selection();
        if let Some(callback) = &mut self.on_selection_changed {
            callback(&selection);
        }
    }

    // =========================================================================
    // Hit Testing
    // =========================================================================

    /// Hit-test to find the row index at a given viewport-local Y coordinate.
    ///
    /// **INV-ROW-GEOM-SINGLE-SOURCE**: Delegates to TabularView for row geometry.
    /// List2 does NOT compute row indices from `item_height`. TabularView is the
    /// single source of truth for row heights, offsets, and scroll state.
    ///
    /// # Arguments
    /// * `viewport_y` - Y coordinate relative to the List2 widget's viewport top.
    ///   Computed as `global_pos.y - rect.y`. TabularView adds scroll internally.
    fn hit_test_item(&self, viewport_y: f32) -> Option<usize> {
        // INV-ROW-GEOM-SINGLE-SOURCE: Delegate to TabularView.
        // TabularView.hit_test_row_id_viewport_y adds scroll_y to convert to content space.
        let row_id = self.tabular.hit_test_row_id_viewport_y(viewport_y)?;

        // Convert RowId back to index via our row_ids mapping
        self.row_id_to_index(row_id)
    }

    // =========================================================================
    // Keyboard Handling
    // =========================================================================

    fn handle_keyboard(&mut self, event: &KeyEvent) -> bool {
        use crate::core::event::KeyCode;

        if !event.is_down {
            return false;
        }

        // Lock interaction model on first user input affecting selection/focus.
        self.tabular.lock_interaction_model();

        let shift = event.modifiers.shift;
        let ctrl_or_cmd = event.modifiers.ctrl || event.modifiers.meta;
        let is_transactional = self.is_transactional();

        match event.key_code {
            KeyCode::Up => {
                self.handle_nav_up(shift, ctrl_or_cmd, is_transactional);
                true
            }
            KeyCode::Down => {
                self.handle_nav_down(shift, ctrl_or_cmd, is_transactional);
                true
            }
            KeyCode::Home => {
                self.handle_nav_home(shift, ctrl_or_cmd, is_transactional);
                true
            }
            KeyCode::End => {
                self.handle_nav_end(shift, ctrl_or_cmd, is_transactional);
                true
            }
            KeyCode::PageUp => {
                let page = self.page_size();
                self.handle_nav_page_up(page, shift, ctrl_or_cmd, is_transactional);
                true
            }
            KeyCode::PageDown => {
                let page = self.page_size();
                self.handle_nav_page_down(page, shift, ctrl_or_cmd, is_transactional);
                true
            }
            KeyCode::Space => {
                self.action_toggle_focused();
                true
            }
            KeyCode::Enter => {
                self.action_activate();
                true
            }
            KeyCode::Escape => {
                if is_transactional && self.transaction_active {
                    self.cancel_transaction();
                    return true;
                }
                if self.has_selection() {
                    self.clear_selection();
                    self.fire_selection_changed();
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn page_size(&self) -> usize {
        if self.item_height > 0.0 && self.viewport_height > 0.0 {
            (self.viewport_height / self.item_height).floor() as usize
        } else {
            10
        }
        .max(1)
    }

    // Navigation handlers (mirror List v1 structure)

    fn handle_nav_up(&mut self, shift: bool, ctrl: bool, txn: bool) {
        if shift {
            self.handle_extend_direction(-1);
        } else if ctrl || txn {
            self.handle_move_focus_direction(-1);
        } else {
            self.handle_focus_direction(-1);
        }
    }

    fn handle_nav_down(&mut self, shift: bool, ctrl: bool, txn: bool) {
        if shift {
            self.handle_extend_direction(1);
        } else if ctrl || txn {
            self.handle_move_focus_direction(1);
        } else {
            self.handle_focus_direction(1);
        }
    }

    fn handle_nav_home(&mut self, shift: bool, ctrl: bool, txn: bool) {
        if shift {
            self.handle_extend_to(0);
        } else if ctrl || txn {
            self.handle_move_focus_to(0);
        } else {
            self.handle_focus_to(0);
        }
    }

    fn handle_nav_end(&mut self, shift: bool, ctrl: bool, txn: bool) {
        let last = self.item_count.saturating_sub(1);
        if shift {
            self.handle_extend_to(last);
        } else if ctrl || txn {
            self.handle_move_focus_to(last);
        } else {
            self.handle_focus_to(last);
        }
    }

    fn handle_nav_page_up(&mut self, page: usize, shift: bool, ctrl: bool, txn: bool) {
        let current = self
            .focused_index()
            .unwrap_or(self.item_count.saturating_sub(1));
        let target = current.saturating_sub(page);
        if shift {
            self.handle_extend_to(target);
        } else if ctrl || txn {
            self.handle_move_focus_to(target);
        } else {
            self.handle_focus_to(target);
        }
    }

    fn handle_nav_page_down(&mut self, page: usize, shift: bool, ctrl: bool, txn: bool) {
        let current = self.focused_index().unwrap_or(0);
        let last = self.item_count.saturating_sub(1);
        let target = (current + page).min(last);
        if shift {
            self.handle_extend_to(target);
        } else if ctrl || txn {
            self.handle_move_focus_to(target);
        } else {
            self.handle_focus_to(target);
        }
    }

    fn handle_focus_direction(&mut self, delta: isize) {
        self.end_range_session();
        let new_focus = self.compute_new_focus(delta);
        self.set_focus(new_focus);
        // Immediate mode: update selection.
        if !self.is_transactional() && self.selection_mode() != SelectionMode::None {
            if let Some(row_id) = self.index_to_row_id(new_focus) {
                self.tabular
                    .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
                        row_id,
                    }));
                self.fire_selection_changed();
            }
        }
    }

    fn handle_move_focus_direction(&mut self, delta: isize) {
        self.end_range_session();
        let new_focus = self.compute_new_focus(delta);
        self.set_focus(new_focus);
    }

    fn handle_focus_to(&mut self, target: usize) {
        self.end_range_session();
        let target = target.min(self.item_count.saturating_sub(1));
        self.set_focus(target);
        if !self.is_transactional() && self.selection_mode() != SelectionMode::None {
            if let Some(row_id) = self.index_to_row_id(target) {
                self.tabular
                    .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
                        row_id,
                    }));
                self.fire_selection_changed();
            }
        }
    }

    fn handle_move_focus_to(&mut self, target: usize) {
        self.end_range_session();
        let target = target.min(self.item_count.saturating_sub(1));
        self.set_focus(target);
    }

    fn handle_extend_direction(&mut self, delta: isize) {
        if self.selection_mode() != SelectionMode::Multi || self.item_count == 0 {
            self.handle_focus_direction(delta);
            return;
        }

        let anchor = self
            .persistent_anchor()
            .or_else(|| self.focused_index())
            .unwrap_or(0);
        if !self.range_session_active {
            self.begin_range_session(anchor);
        }

        let new_focus = self.compute_new_focus(delta);
        self.set_focus(new_focus);
        self.apply_range_session(new_focus);
        self.fire_selection_changed();
    }

    fn handle_extend_to(&mut self, target: usize) {
        if self.selection_mode() != SelectionMode::Multi || self.item_count == 0 {
            self.handle_focus_to(target);
            return;
        }

        let anchor = self
            .persistent_anchor()
            .or_else(|| self.focused_index())
            .unwrap_or(0);
        if !self.range_session_active {
            self.begin_range_session(anchor);
        }

        let target = target.min(self.item_count.saturating_sub(1));
        self.set_focus(target);
        self.apply_range_session(target);
        self.fire_selection_changed();
    }

    fn compute_new_focus(&self, delta: isize) -> usize {
        let last = self.item_count.saturating_sub(1);
        match self.focused_index() {
            Some(idx) => {
                if delta < 0 {
                    idx.saturating_sub((-delta) as usize)
                } else {
                    (idx + delta as usize).min(last)
                }
            }
            None => {
                if delta < 0 {
                    last
                } else {
                    0
                }
            }
        }
    }
}

// =============================================================================
// Widget Implementation
// =============================================================================

impl WidgetDowncast for List2 {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for List2 {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // =====================================================================
        // RFC-HAL-094/096C: Theme-driven row height synchronization.
        // Row height comes from geometry token, not hardcoded constants.
        // =====================================================================
        if self.use_theme_row_height {
            let theme_row_height = cx.theme.list_geom.row_height;
            if (self.item_height - theme_row_height).abs() > 0.001 {
                // Sync internal state to theme token.
                self.item_height = theme_row_height;
                self.tabular.set_fixed_row_height(theme_row_height);
                // Rebuild TabularView rows with theme height.
                self.tabular.clear_rows();
                for &id in &self.row_ids {
                    self.tabular.add_row_with_height(id, theme_row_height);
                }
                self.tabular
                    .set_sorted_indices((0..self.item_count).collect());
            }
        }

        // INV-LIST2-VIEWPORT-SIZED-WIDGET: Cache viewport height from constraints.
        // This is the authoritative viewport size for realization.
        if constraints.max_height.is_finite() && constraints.max_height > 0.0 {
            self.viewport_height = constraints.max_height;
        }

        let width = constraints.max_width;
        let content_height = self.item_count as f32 * self.item_height;

        // INV-LIST2-VIEWPORT-SIZED: layout_bounds = viewport size.
        // ScrollArea uses content_size (not layout_bounds) for scroll extent.
        // List2 is viewport-sized; ScrollArea owns scroll transform.
        self.layout_bounds = Size::new(width, self.viewport_height);

        // INV-REALIZATION-DRIVEN-BY-SCROLLAREA: Set viewport for realization.
        // Realization is driven by scroll sync (update_visible_range_from_scroll).
        // Do NOT use content_height as fallback - that kills virtualization.
        self.tabular
            .set_body_viewport(RectF::new(0.0, 0.0, width, self.viewport_height));

        // Trigger row realization for the current viewport.
        // prepare_frame guards geometry resolution (won't re-resolve if already done).
        // Realization updates realized_rows() for paint.
        self.tabular.prepare_frame(width);

        // layout_bounds = viewport height, content_size = full content height.
        // ScrollArea uses content_size for scroll extent calculation.
        LayoutResult::new(self.layout_bounds, Size::new(width, content_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Paint background at content rect. ScrollArea clips to viewport.
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, 0, None);

        // Paint realized rows.
        // INV-SCROLL-SINGLE-SOURCE: Do NOT subtract scroll_y here.
        // ScrollArea's ScrollNode already applies -scroll_y to all primitives.
        // Subtracting here would double-apply scroll.
        let selection_state = self.tabular.selection_state();
        let focus_state = self.tabular.focus_state();
        let list_colors = &cx.theme.colors.list;

        // Pressed state darken factor (matches List v1 VirtualizedSlot).
        const PRESSED_DARKEN: f32 = 0.70;
        // Selection indicator stripe width (matches List v1).
        const SELECTION_INDICATOR_WIDTH: f32 = 2.0;

        for row_proj in self.tabular.body().realized_rows() {
            let row_y = rect.y + row_proj.y_offset;
            let row_rect = RectF::new(rect.x, row_y, rect.width, row_proj.height);

            // Determine row state for styling.
            let is_selected = selection_state.is_selected(row_proj.row_id);
            let is_hovered = Some(row_proj.row_index) == self.hovered_index;
            let is_pressed = Some(row_proj.row_index) == self.pressed_index;
            let is_focused = focus_state
                .focused()
                .map(|c| c.row_id == row_proj.row_id)
                .unwrap_or(false);

            // ===================================================================
            // Background color priority (matches List v1 VirtualizedSlot):
            //   1. selected+active → row_selected
            //   2. selected+inactive → row_selected_inactive
            //   3. hovered → row_hover
            //   4. zebra alt (odd index) → row_background_alt
            //   5. default → row_background
            //   6. pressed → darken modifier on top
            // ===================================================================
            let base_color = if is_selected {
                if self.focused {
                    list_colors.row_selected
                } else {
                    list_colors.row_selected_inactive
                }
            } else if is_hovered {
                list_colors.row_hover
            } else if self.zebra_enabled && row_proj.row_index % 2 == 1 {
                list_colors.row_background_alt
            } else {
                list_colors.row_background
            };

            // Apply pressed modifier (darken, multiplicative).
            let row_bg = if is_pressed {
                Color::from_linear(
                    base_color.r * PRESSED_DARKEN,
                    base_color.g * PRESSED_DARKEN,
                    base_color.b * PRESSED_DARKEN,
                    base_color.a,
                )
            } else {
                base_color
            };

            cx.scene.push_rect(row_rect, row_bg, 0, None);

            // Paint focus outline (always visible if item is focused, regardless of list focus).
            // Matches List v1: "Always show focused item outline, even when List doesn't have keyboard focus."
            if is_focused {
                cx.scene
                    .push_border_rect(row_rect, cx.theme.colors.borders.focus, 1.0, 1, None);
            }

            // Paint selection indicator stripe (left edge, active selection only).
            // Active selection = selected AND list has keyboard focus.
            if is_selected && self.focused {
                let stripe_rect =
                    RectF::new(rect.x, row_y, SELECTION_INDICATOR_WIDTH, row_proj.height);
                cx.scene
                    .push_rect(stripe_rect, list_colors.selection_indicator, 1, None);
            }

            // INV-PAINT-CONTENT-EXISTS: Paint deterministic per-row content.
            // This ensures rows are visually distinguishable and verifies hit-test correctness.
            let text_color = if is_selected {
                list_colors.text_selected
            } else {
                list_colors.text
            };
            let padding_x = cx.theme.list_geom.padding_x;
            let text_x = rect.x + padding_x;
            let item_text = format!("Item {}", row_proj.row_index);
            let font_size = cx.theme.typography.font_size;
            let run = cx.text_engine.shape(&item_text, font_size);
            // Vertically center the text in the row using the run's height.
            let text_y = row_y + (row_proj.height - run.height) / 2.0;
            cx.text_engine
                .draw(&run, text_x, text_y, text_color, cx.scene);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if self.disabled {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };

                // Compute viewport-local Y coordinate.
                // rect.y is the widget's layout position (does NOT include scroll offset).
                // hit_test_item() will add scroll internally via TabularView.
                let viewport_local_y = pe.global_pos.1 - rect.y;

                match pe.kind {
                    // =========================================================
                    // Move: Hover tracking + Drag selection
                    // =========================================================
                    PointerEventKind::Move => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            let hit_index = self.hit_test_item(viewport_local_y);

                            // Drag selection.
                            if self.drag_active {
                                if let (Some(anchor), Some(current)) = (self.drag_anchor, hit_index)
                                {
                                    if self.drag_last_index != hit_index {
                                        self.action_drag_select(anchor, current);
                                        if Some(anchor) != hit_index {
                                            self.drag_did_extend = true;
                                        }
                                        self.drag_last_index = hit_index;
                                    }
                                }
                            }

                            if self.hovered_index != hit_index {
                                self.hovered_index = hit_index;
                            }
                        }
                        false
                    }

                    // =========================================================
                    // Down: Pressed tracking + Drag start
                    // =========================================================
                    PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Capture {
                            // Lock interaction model on first user input affecting selection/focus.
                            self.tabular.lock_interaction_model();

                            let hit_index = self.hit_test_item(viewport_local_y);
                            self.pressed_index = hit_index;

                            if let Some(idx) = hit_index {
                                let is_ctrl_or_cmd = pe.modifiers.ctrl || pe.modifiers.meta;
                                let is_shift = pe.modifiers.shift;

                                if is_ctrl_or_cmd {
                                    self.action_ctrl_click(idx);
                                    self.ctrl_click_handled_index = Some(idx);
                                } else if is_shift {
                                    // Start drag session.
                                    self.drag_active = true;
                                    self.drag_anchor = Some(idx);
                                    self.drag_last_index = Some(idx);
                                    self.drag_did_extend = false;
                                } else if self.is_transactional() {
                                    self.action_focus_to(idx);
                                } else {
                                    self.action_click(idx);
                                }
                            } else {
                                self.finalize_range_selection();
                            }

                            if self.hovered_index != hit_index {
                                self.hovered_index = hit_index;
                            }
                        }
                        false
                    }

                    // =========================================================
                    // Up: Drag end + Activation
                    // =========================================================
                    PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            if self.drag_active {
                                let did_extend = self.drag_did_extend;
                                let anchor_idx = self.drag_anchor;

                                // Clear drag state.
                                self.pressed_index = None;
                                self.drag_active = false;
                                self.drag_anchor = None;
                                self.drag_last_index = None;
                                self.drag_did_extend = false;

                                if !did_extend {
                                    // Shift+Click (no drag).
                                    if let Some(idx) = anchor_idx {
                                        self.action_shift_click(idx);
                                    }
                                } else {
                                    self.action_drag_end();
                                }

                                // Shift gestures never activate.
                                return true;
                            }
                        }

                        // Empty space click.
                        if phase == EventPhase::Target {
                            if viewport_local_y >= self.layout_bounds.height || self.item_count == 0
                            {
                                self.action_click_empty_space();
                                return true;
                            }
                        }
                        false
                    }

                    _ => false,
                }
            }

            Event::Key(ke) if phase == EventPhase::Target => self.handle_keyboard(ke),

            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        self.pressed_index = None;
        self.finalize_range_selection();
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.disabled
    }

    fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
        self.action_activate();
    }

    fn handle_projected_action(
        &mut self,
        _cx: &mut EventContext,
        _logical_id: LogicalItemId,
        logical_index: usize,
        action: ProjectedAction,
    ) -> bool {
        if self.disabled || logical_index >= self.item_count {
            return false;
        }

        // Lock interaction model on first user input affecting selection/focus.
        self.tabular.lock_interaction_model();

        match action {
            ProjectedAction::Select { shift, ctrl_or_cmd } => {
                self.pressed_index = Some(logical_index);
                self.hovered_index = Some(logical_index);

                if ctrl_or_cmd {
                    if self.ctrl_click_handled_index == Some(logical_index) {
                        self.ctrl_click_handled_index = None;
                    } else {
                        self.action_ctrl_click(logical_index);
                    }
                } else if shift {
                    self.drag_active = true;
                    self.drag_anchor = Some(logical_index);
                    self.drag_last_index = Some(logical_index);
                    self.drag_did_extend = false;
                } else if self.is_transactional() {
                    self.action_focus_to(logical_index);
                } else {
                    self.action_click(logical_index);
                }
                true
            }
            ProjectedAction::Focus => {
                self.action_focus_to(logical_index);
                true
            }
            ProjectedAction::Activate => {
                self.action_click(logical_index);
                self.action_activate();
                true
            }
        }
    }

    fn as_anchor_resolver(&self) -> Option<&dyn AnchorResolver> {
        if self.item_count > 0 {
            Some(self)
        } else {
            None
        }
    }

    fn as_input_projection_provider(&self) -> Option<&dyn InputProjectionProvider> {
        if self.item_count > 0 {
            Some(self)
        } else {
            None
        }
    }
}

impl AnchorResolver for List2 {
    fn resolve_anchor(&self, anchor: &ScrollAnchor) -> Option<Point> {
        let index = anchor.target_id.0 as usize;
        if index >= self.item_count || self.item_height <= 0.0 {
            return None;
        }
        let y = index as f32 * self.item_height + anchor.target_offset.y;
        Some(Point::new(0.0, y))
    }

    fn find_nearest_anchor(&self, anchor: &ScrollAnchor) -> Option<ScrollAnchor> {
        if self.item_count == 0 {
            return None;
        }
        let index = anchor.target_id.0 as usize;
        let clamped = index.min(self.item_count - 1);
        if clamped == index {
            return None;
        }
        Some(ScrollAnchor::new(
            AnchorId::new(clamped as u64),
            anchor.target_offset,
            anchor.viewport_offset,
        ))
    }
}

impl InputProjectionProvider for List2 {
    fn logical_item_count(&self) -> usize {
        self.item_count
    }

    fn logical_item_bounds(&self, index: usize) -> Option<RectF> {
        if index >= self.item_count || self.item_height <= 0.0 {
            return None;
        }
        let y = index as f32 * self.item_height;
        Some(RectF::new(
            0.0,
            y,
            self.layout_bounds.width,
            self.item_height,
        ))
    }

    fn logical_item_id(&self, index: usize) -> Option<LogicalItemId> {
        if index < self.item_count {
            Some(LogicalItemId::new(index as u64 + 1))
        } else {
            None
        }
    }

    fn realized_widget_for_item(&self, _index: usize) -> Option<crate::utils::id::TreeWidgetId> {
        // List2 delegates to TabularView; no direct realized widgets.
        None
    }

    fn realized_range(&self) -> Range<usize> {
        // All items are conceptually realized (TabularView handles virtualization).
        self.visible_range.clone()
    }

    fn content_width(&self) -> f32 {
        self.layout_bounds.width
    }
}
