// =============================================================================
// RFC-HAL-164: TabularView — Root Abstraction
// =============================================================================
//
// TabularView is a FIRST-CLASS columnar structure with explicit geometry domains.
// It is NOT a List with columns. ListView, TableView, and TreeView are projections
// over TabularView, not extensions of List.
//
// RFC-HAL-164 INVARIANT-1: Column geometry resolved once per frame.
// RFC-HAL-164 INVARIANT-2: Header/Body/Footer must not compute column widths independently.
// RFC-HAL-164 INVARIANT-3: No projection may mutate column geometry during paint or input.
//
// This module provides foundation structure only - no visuals, no behaviors
// beyond what is explicitly mandated by the RFCs.
// =============================================================================

pub mod body;
pub mod cell_content;
pub mod column;
pub mod geometry;
pub mod guards;
pub mod header;
pub mod intents;
pub mod row;
pub mod separators;
pub mod sort;
pub mod tree;
pub mod tree_paint;

use guards::{ColumnModelGuard, FramePhaseGuard, RowModelGuard, SortProcessingGuard};
use sort::compute_sorted_order;

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

/// Active edit session state.
///
/// RFC-HAL-174: Tracks which cell is being edited and the focus state
/// prior to edit entry. Used to enforce exclusive edit authority and
/// restore focus on cancel.
#[derive(Debug, Clone)]
pub struct EditSession {
    editing_cell: CellId,
    pre_edit_focus: Option<CellId>,
}

impl EditSession {
    /// Get the cell currently being edited.
    pub fn editing_cell(&self) -> CellId {
        self.editing_cell
    }

    /// Get the focus state before edit began (restored on cancel).
    pub fn pre_edit_focus(&self) -> Option<CellId> {
        self.pre_edit_focus
    }
}

/// Cell focus state.
///
/// RFC-HAL-175: Stores focused cell and anchor for navigation/selection.
/// Only mutated via FocusIntent in handle_intent(). Sort and tree intents
/// must NOT mutate FocusState.
#[derive(Debug, Clone, Default)]
pub struct FocusState {
    /// Currently focused cell (None = no focus).
    focused: Option<CellId>,
    /// Anchor cell for range selection (None = no anchor).
    anchor: Option<CellId>,
    /// Version counter for change detection.
    version: u64,
}

impl FocusState {
    /// Create a new unfocused state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Get the currently focused cell.
    pub fn focused(&self) -> Option<CellId> {
        self.focused
    }

    /// Get the anchor cell (for range selection).
    pub fn anchor(&self) -> Option<CellId> {
        self.anchor
    }

    /// Get the version counter.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Check if a cell is focused.
    pub fn is_focused(&self) -> bool {
        self.focused.is_some()
    }
}

/// TabularView widget — root abstraction for columnar views.
///
/// RFC-HAL-164: TabularView is a structural coordinator, not a content container.
/// It defines column geometry, resolves horizontal extents, coordinates vertical
/// projection, and exposes stable identity hooks for projections.
///
/// It does NOT:
/// - own arbitrary child widgets
/// - perform rendering directly
/// - implement interaction semantics directly
pub struct TabularView {
    /// Widget internal ID.
    id: WidgetInternalId,

    /// Column model (owned exclusively by TabularView).
    column_model: ColumnModel,

    /// Resolved column geometry (frame-local, immutable after resolution).
    geometry_table: ColumnGeometryTable,

    /// Header domain (structural sibling of body).
    header: HeaderDomain,

    /// Body domain (scrollable region containing row projections).
    body: BodyDomain,

    /// Sort state (owned exclusively by TabularView).
    ///
    /// RFC-HAL-171 INVARIANT-SORT-1: Sort state owned exclusively here.
    sort_state: SortState,

    /// Row comparator for sorting.
    ///
    /// RFC-HAL-171 INVARIANT-SORT-6: If None or returns None, sorting is no-op.
    comparator: Option<Box<dyn RowComparator + Send + Sync>>,

    /// Deferred comparator change (RFC-HAL-174A).
    ///
    /// RFC-HAL-174A: Comparator changes are configuration, not intents.
    /// During active edit, set_comparator defers here instead of applying.
    /// Applied immediately when edit session ends (commit or cancel).
    pending_comparator: Option<Box<dyn RowComparator + Send + Sync>>,

    /// Tree projection state (RFC-HAL-172).
    ///
    /// RFC-HAL-172 INVARIANT-TREE-1: Tree behavior is a row-level projection.
    /// Produces visible_indices consumed by realization pipeline.
    tree_projection: TreeProjection,

    /// Cell focus state (RFC-HAL-175).
    ///
    /// RFC-HAL-175: Only mutated via FocusIntent in handle_intent().
    /// Sort and tree intents must not touch this.
    focus_state: FocusState,

    /// Active edit session (RFC-HAL-174).
    ///
    /// RFC-HAL-174: While active, navigation intents are blocked,
    /// sort/tree intents are rejected. Commit preserves focus,
    /// cancel restores pre-edit focus.
    edit_session: Option<EditSession>,

    /// Cached sorted row indices (recomputed when sort_state.is_dirty()).
    sorted_indices: Vec<usize>,

    /// Frame phase guard for invariant enforcement.
    frame_guard: FramePhaseGuard,

    /// Column model mutation guard.
    column_guard: ColumnModelGuard,

    /// Row realization guard.
    row_guard: RowModelGuard,

    /// Sort processing guard (RFC-HAL-171 identity stability).
    sort_guard: SortProcessingGuard,

    /// Pending intents emitted during the current frame.
    pending_intents: Vec<TabularIntent>,

    /// External intent handler callback.
    on_intent: Option<Box<dyn Fn(&TabularIntent) + Send + Sync>>,
}

impl TabularView {
    /// Create a new TabularView with default configuration.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            column_model: ColumnModel::new(),
            geometry_table: ColumnGeometryTable::new(),
            header: HeaderDomain::default(),
            body: BodyDomain::default(),
            sort_state: SortState::new(),
            comparator: None,
            pending_comparator: None,
            tree_projection: TreeProjection::new(),
            focus_state: FocusState::new(),
            edit_session: None,
            sorted_indices: Vec::new(),
            frame_guard: FramePhaseGuard::new(),
            column_guard: ColumnModelGuard::new(),
            row_guard: RowModelGuard::new(),
            sort_guard: SortProcessingGuard::new(),
            pending_intents: Vec::new(),
            on_intent: None,
        }
    }

    /// Create a TabularView with explicit columns.
    pub fn with_columns(columns: Vec<Column>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            column_model: ColumnModel::with_columns(columns),
            geometry_table: ColumnGeometryTable::new(),
            header: HeaderDomain::default(),
            body: BodyDomain::default(),
            sort_state: SortState::new(),
            comparator: None,
            pending_comparator: None,
            tree_projection: TreeProjection::new(),
            focus_state: FocusState::new(),
            edit_session: None,
            sorted_indices: Vec::new(),
            frame_guard: FramePhaseGuard::new(),
            column_guard: ColumnModelGuard::new(),
            row_guard: RowModelGuard::new(),
            sort_guard: SortProcessingGuard::new(),
            pending_intents: Vec::new(),
            on_intent: None,
        }
    }

    /// Set header height.
    pub fn with_header_height(mut self, height: f32) -> Self {
        self.header.set_height(height);
        self
    }

    /// Set row model.
    pub fn with_row_model(mut self, row_model: RowModel) -> Self {
        self.body = BodyDomain::with_row_model(row_model);
        self
    }

    /// Set intent handler callback.
    pub fn with_on_intent<F>(mut self, handler: F) -> Self
    where
        F: Fn(&TabularIntent) + Send + Sync + 'static,
    {
        self.on_intent = Some(Box::new(handler));
        self
    }

    /// Set row comparator for sorting.
    ///
    /// RFC-HAL-171: The comparator is called during sort order computation.
    /// If not set, sorting is a no-op (natural order preserved).
    pub fn with_comparator<C>(mut self, comparator: C) -> Self
    where
        C: RowComparator + Send + Sync + 'static,
    {
        self.comparator = Some(Box::new(comparator));
        self
    }

    // =========================================================================
    // Column Model Access (RFC-HAL-165)
    // =========================================================================

    /// Get immutable reference to column model.
    pub fn column_model(&self) -> &ColumnModel {
        &self.column_model
    }

    /// Add a column.
    ///
    /// RFC-HAL-165 INVARIANT-1: Column Model owned exclusively by TabularView.
    /// RFC-HAL-165: Structural mutation, increments version.
    pub fn add_column(&mut self, column: Column) {
        self.column_guard.assert_mutation_allowed();
        self.column_model.push(column);
    }

    /// Set column visibility.
    ///
    /// RFC-HAL-165: Visibility toggling triggers layout invalidation.
    pub fn set_column_visible(&mut self, id: ColumnId, visible: bool) -> bool {
        self.column_guard.assert_mutation_allowed();
        self.column_model.set_visible(id, visible)
    }

    /// Update column preferred width.
    ///
    /// RFC-HAL-165: Structural mutation, increments version.
    pub fn set_column_width(&mut self, id: ColumnId, width: f32) -> bool {
        self.column_guard.assert_mutation_allowed();
        self.column_model.set_preferred_width(id, width)
    }

    // =========================================================================
    // Geometry Access (RFC-HAL-168)
    // =========================================================================

    /// Get epoch-safe geometry view.
    ///
    /// RFC-HAL-168: All geometry reads go through this view, which enforces:
    /// - INVARIANT-6: Panics if geometry not resolved
    /// - INVARIANT-7: Panics (in debug) if geometry is stale
    ///
    /// This is the ONLY public method to access geometry. There is no raw
    /// &ColumnGeometryTable accessor.
    pub fn geometry_view(&self) -> GeometryView<'_> {
        GeometryView::new(&self.geometry_table, self.frame_guard.frame_epoch())
    }

    /// Get total content width.
    pub fn content_width(&self) -> f32 {
        if self.geometry_table.is_resolved() {
            self.geometry_table.total_width()
        } else {
            0.0
        }
    }

    /// Get total content height (header + body).
    pub fn content_height(&self) -> f32 {
        self.header.height() + self.body.content_height()
    }

    // =========================================================================
    // Row Model Access (RFC-HAL-167)
    // =========================================================================

    /// Get immutable reference to row model.
    pub fn row_model(&self) -> &RowModel {
        self.body.row_model()
    }

    /// Add a row.
    ///
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn add_row(&mut self, id: RowId) {
        self.sort_guard.assert_row_mutation_allowed();
        self.body.row_model_mut().push(id);
    }

    /// Add a row with specific height.
    ///
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn add_row_with_height(&mut self, id: RowId, height: f32) {
        self.sort_guard.assert_row_mutation_allowed();
        self.body.row_model_mut().push_with_height(id, height);
    }

    /// Clear all rows.
    ///
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn clear_rows(&mut self) {
        self.sort_guard.assert_row_mutation_allowed();
        self.body.row_model_mut().clear();
    }

    // =========================================================================
    // Domain Access
    // =========================================================================

    /// Get header domain reference.
    pub fn header(&self) -> &HeaderDomain {
        &self.header
    }

    /// Get body domain reference.
    pub fn body(&self) -> &BodyDomain {
        &self.body
    }

    // =========================================================================
    // Scroll Control (RFC-HAL-168)
    // =========================================================================

    /// Set horizontal scroll offset.
    ///
    /// RFC-HAL-168 INVARIANT-7/8: Scroll is a pure transform applied after resolution.
    pub fn set_scroll_x(&mut self, offset: f32) {
        self.header.set_scroll_x(offset);
        self.body.set_scroll_x(offset);
    }

    /// Set vertical scroll offset.
    pub fn set_scroll_y(&mut self, offset: f32) {
        self.body.set_scroll_y(offset);
    }

    /// Get horizontal scroll offset.
    pub fn scroll_x(&self) -> f32 {
        self.body.scroll_x()
    }

    /// Get vertical scroll offset.
    pub fn scroll_y(&self) -> f32 {
        self.body.scroll_y()
    }

    // =========================================================================
    // Sort State Access (RFC-HAL-171)
    // =========================================================================

    /// Get sort state (read-only).
    ///
    /// RFC-HAL-171 INVARIANT-SORT-1: Sort state is owned by TabularView.
    /// Header and Body may observe but not mutate.
    pub fn sort_state(&self) -> &SortState {
        &self.sort_state
    }

    /// Get sorted row indices (read-only).
    ///
    /// Returns the current realization order. Empty if no rows exist.
    pub fn sorted_indices(&self) -> &[usize] {
        &self.sorted_indices
    }

    /// Set row comparator.
    ///
    /// RFC-HAL-171: The comparator is called during sort order computation.
    /// RFC-HAL-174A: During active edit, the comparator change is deferred
    /// to `pending_comparator` and applied when the edit session ends.
    pub fn set_comparator<C>(&mut self, comparator: C)
    where
        C: RowComparator + Send + Sync + 'static,
    {
        debug_assert!(
            !self.is_editing(),
            "RFC-HAL-174: set_comparator forbidden during active edit session"
        );
        if self.is_editing() {
            self.pending_comparator = Some(Box::new(comparator));
            return;
        }
        self.comparator = Some(Box::new(comparator));
        // Mark sort as dirty to recompute with new comparator
        if self.sort_state.is_active() {
            self.sort_state
                .apply_intent(&intents::SortIntent::RequestSort {
                    column_id: self.sort_state.active_column().unwrap(),
                    direction: self.sort_state.direction(),
                });
        }
    }

    /// Clear row comparator.
    pub fn clear_comparator(&mut self) {
        self.comparator = None;
    }

    // =========================================================================
    // Tree Projection (RFC-HAL-172)
    // =========================================================================

    /// Get tree projection state (read-only).
    ///
    /// RFC-HAL-172 INVARIANT-TREE-1: Tree is a row-level projection.
    pub fn tree_projection(&self) -> &TreeProjection {
        &self.tree_projection
    }

    /// Set tree metadata for all rows.
    ///
    /// RFC-HAL-172 INVARIANT-TREE-5: Does NOT mutate RowModel.
    /// Length of `nodes` must match RowModel length.
    ///
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn set_tree_metadata(&mut self, nodes: Vec<tree::TreeNodeMeta>) {
        self.sort_guard.assert_row_mutation_allowed();
        self.tree_projection.set_metadata(nodes);
    }

    /// Clear tree metadata (deactivates tree projection).
    ///
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn clear_tree(&mut self) {
        self.sort_guard.assert_row_mutation_allowed();
        self.tree_projection.clear();
    }

    /// Expand a tree node (make its children visible).
    ///
    /// RFC-HAL-172 INVARIANT-TREE-4: Only affects realization indices.
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn tree_expand(&mut self, row_index: usize) {
        self.sort_guard.assert_row_mutation_allowed();
        self.tree_projection.expand(row_index);
    }

    /// Collapse a tree node (hide its children).
    ///
    /// RFC-HAL-172 INVARIANT-TREE-4: Only affects realization indices.
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn tree_collapse(&mut self, row_index: usize) {
        self.sort_guard.assert_row_mutation_allowed();
        self.tree_projection.collapse(row_index);
    }

    /// Toggle a tree node's expansion state.
    ///
    /// RFC-HAL-172 INVARIANT-TREE-4: Only affects realization indices.
    /// RFC-HAL-171 INVARIANT-SORT-4: Panics if called during sort processing.
    pub fn tree_toggle(&mut self, row_index: usize) {
        self.sort_guard.assert_row_mutation_allowed();
        self.tree_projection.toggle(row_index);
    }

    // =========================================================================
    // Focus State (RFC-HAL-175)
    // =========================================================================

    /// Get focus state (read-only).
    ///
    /// RFC-HAL-175: Focus state is only mutated via FocusIntent.
    pub fn focus_state(&self) -> &FocusState {
        &self.focus_state
    }

    // =========================================================================
    // Edit Session (RFC-HAL-174)
    // =========================================================================

    /// Get edit session state (read-only).
    ///
    /// RFC-HAL-174: Returns Some if an edit session is active.
    pub fn edit_session(&self) -> Option<&EditSession> {
        self.edit_session.as_ref()
    }

    /// Check if an edit session is active.
    ///
    /// RFC-HAL-174: While true, navigation is blocked and sort/tree intents
    /// are rejected.
    pub fn is_editing(&self) -> bool {
        self.edit_session.is_some()
    }

    // =========================================================================
    // Hit Testing (RFC-HAL-172)
    // =========================================================================

    /// Hit-test the body domain with tree-aware control zone detection.
    ///
    /// RFC-HAL-172: Returns `BodyHitResult::TreeControl` if the point hits
    /// the tree disclosure zone (first column, left side), otherwise returns
    /// `BodyHitResult::Cell` for regular cell hits.
    ///
    /// The caller should convert `TreeControl` results into `TreeIntent`
    /// and pass through `handle_intent`. Hit-test paths must NOT mutate
    /// tree state directly.
    pub fn body_hit_test(&self, x: f32, y: f32) -> Option<body::BodyHitResult> {
        let first_col_id = self.column_model.visible_columns().next().map(|c| c.id);
        if let Some(col_id) = first_col_id {
            self.body
                .hit_test_with_tree(x, y, &self.tree_projection, col_id, TREE_CONTROL_WIDTH)
        } else {
            self.body.hit_test(x, y).map(body::BodyHitResult::Cell)
        }
    }

    // =========================================================================
    // Intent Handling
    // =========================================================================
    //
    // INTENT AUTHORITY INVARIANTS (RFC-HAL-174):
    //
    // * Edit authority is exclusive: while editing, only Edit and Resize pass.
    // * Focus/Sort/Tree intents are rejected during active edit session.
    // * Queue guard (emit_intent): drops forbidden intents before queue entry.
    //   - Prevents accumulation and reordering in pending_intents.
    //   - Authority: queue-filtered only.
    // * Execution guard (handle_intent): rejects forbidden intents at processing.
    //   - debug_assert + release ignore for Focus/Sort/Tree during edit.
    //   - Authority: execution-filtered only.
    // * Both guards apply on the queue path (emit → process_pending → handle).
    //   Double-guarded by design: distinct failure modes.
    // * Intent sources (HeaderState, BodyDomain): pure constructors, no queueing.
    //   External caller feeds returned intents into handle_intent directly,
    //   or into emit_intent for deferred processing.
    // * emit_intent is the sole queue entry point. No public alternative exists.
    //
    // =========================================================================

    /// Take pending intents (clears the list).
    pub fn take_intents(&mut self) -> Vec<TabularIntent> {
        std::mem::take(&mut self.pending_intents)
    }

    /// Emit an intent into the pending queue (internal use).
    ///
    /// RFC-HAL-174: While an edit session is active, only Edit and Resize
    /// intents are accepted. Focus/Sort/Tree intents are dropped at the
    /// queue boundary to prevent accumulation and reordering.
    fn emit_intent(&mut self, intent: TabularIntent) {
        if self.is_editing() {
            match &intent {
                TabularIntent::Edit(_) | TabularIntent::Resize(_) => {}
                _ => return,
            }
        }
        if let Some(handler) = &self.on_intent {
            handler(&intent);
        }
        self.pending_intents.push(intent);
    }

    /// Process a resize intent from header interaction.
    fn handle_resize_intent(&mut self, intent: &intents::ResizeIntent) {
        match intent {
            intents::ResizeIntent::Commit {
                column_id,
                final_width,
            } => {
                // Apply the width change to the column model
                self.column_model
                    .set_preferred_width(*column_id, *final_width);
            }
            _ => {
                // Begin/Update/Cancel don't mutate geometry
            }
        }
    }

    /// Process a sort intent.
    ///
    /// RFC-HAL-171 INVARIANT-SORT-2: Sort changes happen ONLY via SortIntent.
    /// RFC-HAL-171 INVARIANT-SORT-5: May only be called in update/handle_intent path,
    /// not during paint/input phases.
    fn handle_sort_intent(&mut self, intent: &intents::SortIntent) {
        self.sort_state.apply_intent(intent);
    }

    /// Process a tree intent.
    ///
    /// RFC-HAL-172: Tree expansion/collapse via intent pipeline.
    /// INVARIANT-TREE-4: Only affects realization indices, not RowModel.
    fn handle_tree_intent(&mut self, intent: &intents::TreeIntent) {
        match intent {
            intents::TreeIntent::Toggle { row_index } => self.tree_projection.toggle(*row_index),
            intents::TreeIntent::Expand { row_index } => self.tree_projection.expand(*row_index),
            intents::TreeIntent::Collapse { row_index } => {
                self.tree_projection.collapse(*row_index)
            }
        }
    }

    /// Process a focus/navigation intent.
    ///
    /// RFC-HAL-175: FocusState is only mutated here.
    /// Sort and tree intents never call this path.
    fn handle_focus_intent(&mut self, intent: &intents::FocusIntent) {
        match intent {
            intents::FocusIntent::RequestFocus { row_id, column_id } => {
                let cell = row::CellId::new(*row_id, *column_id);
                self.focus_state.focused = Some(cell);
                self.focus_state.version += 1;
            }
            intents::FocusIntent::RequestClearFocus => {
                if self.focus_state.focused.is_some() {
                    self.focus_state.focused = None;
                    self.focus_state.anchor = None;
                    self.focus_state.version += 1;
                }
            }
            intents::FocusIntent::RequestNavigate { direction, .. } => {
                // Ensure tree visible indices are up-to-date for navigation
                if self.tree_projection.is_active() && self.tree_projection.is_dirty() {
                    self.tree_projection.compute_visible_indices();
                }
                if let Some(target) = self.resolve_navigation(*direction) {
                    self.focus_state.focused = Some(target);
                    self.focus_state.version += 1;
                }
            }
        }
    }

    /// Resolve navigation direction to a target cell.
    ///
    /// RFC-HAL-175: Uses effective row order (tree + sort aware) and
    /// visible columns. Clamps to bounds, never panics.
    /// If focus is None, defaults to top-left visible cell.
    fn resolve_navigation(&self, direction: intents::NavigationDirection) -> Option<row::CellId> {
        let row_order = self.effective_row_order();
        if row_order.is_empty() {
            return None;
        }

        let visible_cols: Vec<column::ColumnId> =
            self.column_model.visible_columns().map(|c| c.id).collect();
        if visible_cols.is_empty() {
            return None;
        }

        // Find current position in the effective ordering
        let (row_pos, col_pos) = match self.focus_state.focused {
            Some(cell_id) => {
                let rp = row_order
                    .iter()
                    .position(|&idx| self.body.row_model().get(idx) == Some(cell_id.row_id))
                    .unwrap_or(0);
                let cp = visible_cols
                    .iter()
                    .position(|&id| id == cell_id.column_id)
                    .unwrap_or(0);
                (rp, cp)
            }
            None => (0, 0), // Default: top-left visible cell
        };

        let last_row = row_order.len() - 1;
        let last_col = visible_cols.len() - 1;

        let (new_row, new_col) = match direction {
            intents::NavigationDirection::Up => (row_pos.saturating_sub(1), col_pos),
            intents::NavigationDirection::Down => ((row_pos + 1).min(last_row), col_pos),
            intents::NavigationDirection::Left => (row_pos, col_pos.saturating_sub(1)),
            intents::NavigationDirection::Right => (row_pos, (col_pos + 1).min(last_col)),
            intents::NavigationDirection::Home => (row_pos, 0),
            intents::NavigationDirection::End => (row_pos, last_col),
            intents::NavigationDirection::PageUp => {
                let page = self.page_size();
                (row_pos.saturating_sub(page), col_pos)
            }
            intents::NavigationDirection::PageDown => {
                let page = self.page_size();
                ((row_pos + page).min(last_row), col_pos)
            }
        };

        let target_row_idx = row_order[new_row];
        let target_row_id = self.body.row_model().get(target_row_idx)?;
        let target_col_id = visible_cols[new_col];

        Some(row::CellId::new(target_row_id, target_col_id))
    }

    /// Compute effective row order from tree + sort state.
    ///
    /// RFC-HAL-175: Navigation uses this ordering to determine next/previous rows.
    /// Tree active → use visible_indices; sort active → sort visible subset.
    fn effective_row_order(&self) -> Vec<usize> {
        if self.tree_projection.is_active() {
            let mut indices = self.tree_projection.visible_indices().to_vec();
            if self.sort_state.is_active() {
                self.sort_visible_indices(&mut indices);
            }
            indices
        } else if self.sort_state.is_active() {
            if let Some(ref comparator) = self.comparator {
                compute_sorted_order(
                    self.body.row_model().len(),
                    &self.sort_state,
                    comparator.as_ref(),
                )
            } else {
                (0..self.body.row_model().len()).collect()
            }
        } else {
            (0..self.body.row_model().len()).collect()
        }
    }

    /// Compute page size for PageUp/PageDown navigation.
    ///
    /// Uses viewport height and first row height as representative.
    fn page_size(&self) -> usize {
        let viewport_height = self.body.viewport().height;
        if viewport_height <= 0.0 {
            return 10; // Default when viewport not set
        }
        let row_height = if !self.body.row_model().is_empty() {
            self.body.row_model().height_at(0)
        } else {
            24.0
        };
        if row_height <= 0.0 {
            return 10;
        }
        (viewport_height / row_height).floor().max(1.0) as usize
    }

    /// Handle an intent from the pending queue.
    ///
    /// RFC-HAL-171/172/174: Called during update phase to process accumulated intents.
    /// RFC-HAL-174: While editing, only Edit and Resize intents are allowed.
    /// All Focus, Sort, and Tree intents are rejected (debug panic, release ignore).
    pub fn handle_intent(&mut self, intent: &TabularIntent) {
        match intent {
            TabularIntent::Resize(resize) => self.handle_resize_intent(resize),
            TabularIntent::Sort(sort) => {
                debug_assert!(
                    !self.is_editing(),
                    "RFC-HAL-174: SortIntent rejected during active edit session"
                );
                if !self.is_editing() {
                    self.handle_sort_intent(sort);
                }
            }
            TabularIntent::Tree(tree) => {
                debug_assert!(
                    !self.is_editing(),
                    "RFC-HAL-174: TreeIntent rejected during active edit session"
                );
                if !self.is_editing() {
                    self.handle_tree_intent(tree);
                }
            }
            TabularIntent::Focus(focus) => {
                debug_assert!(
                    !self.is_editing(),
                    "RFC-HAL-174: FocusIntent rejected during active edit session"
                );
                if !self.is_editing() {
                    self.handle_focus_intent(focus);
                }
            }
            TabularIntent::Edit(edit) => self.handle_edit_intent(edit),
        }
    }

    // -------------------------------------------------------------------------
    // EDIT SESSION INVARIANTS (RFC-HAL-174 + RFC-HAL-174A):
    //
    // * Comparator changes are configuration, not intents.
    //   They do NOT flow through handle_intent or emit_intent.
    // * During active edit, set_comparator defers to pending_comparator (RFC-HAL-174A).
    //   Sort state is never dirtied while is_editing() == true.
    // * On edit end (commit/cancel), apply_pending_comparator is called.
    //   This is the sole post-edit comparator application path.
    // * All comparator application funnels through exactly two paths:
    //   - set_comparator (normal, not editing)
    //   - apply_pending_comparator (post-edit only)
    // -------------------------------------------------------------------------

    /// Process an edit intent.
    ///
    /// RFC-HAL-174: Manages edit session lifecycle.
    /// BeginEdit: stores pre-edit focus, activates session. Nested begin is forbidden.
    /// CommitEdit: ends session, focus remains on edited cell. Target must match.
    /// CancelEdit: ends session, restores pre-edit focus. Target must match.
    fn handle_edit_intent(&mut self, intent: &intents::EditIntent) {
        match intent {
            intents::EditIntent::RequestBeginEdit { row_id, column_id } => {
                debug_assert!(
                    !self.is_editing(),
                    "RFC-HAL-174: nested RequestBeginEdit forbidden"
                );
                if self.is_editing() {
                    return;
                }
                let cell = row::CellId::new(*row_id, *column_id);
                self.edit_session = Some(EditSession {
                    editing_cell: cell,
                    pre_edit_focus: self.focus_state.focused,
                });
                // Focus moves to the edited cell
                self.focus_state.focused = Some(cell);
                self.focus_state.version += 1;
            }
            intents::EditIntent::RequestCommitEdit {
                row_id, column_id, ..
            } => {
                if let Some(ref session) = self.edit_session {
                    let target = row::CellId::new(*row_id, *column_id);
                    debug_assert!(
                        session.editing_cell == target,
                        "RFC-HAL-174: commit target mismatch (expected {:?}, got {:?})",
                        session.editing_cell,
                        target
                    );
                    if session.editing_cell != target {
                        return;
                    }
                    // Focus remains on the edited cell
                    let cell = session.editing_cell;
                    let focus_changed = self.focus_state.focused != Some(cell);
                    self.focus_state.focused = Some(cell);
                    if focus_changed {
                        self.focus_state.version += 1;
                    }
                    self.edit_session = None;
                    self.apply_pending_comparator();
                }
            }
            intents::EditIntent::RequestCancelEdit { row_id, column_id } => {
                if let Some(ref session) = self.edit_session {
                    let target = row::CellId::new(*row_id, *column_id);
                    debug_assert!(
                        session.editing_cell == target,
                        "RFC-HAL-174: cancel target mismatch (expected {:?}, got {:?})",
                        session.editing_cell,
                        target
                    );
                    if session.editing_cell != target {
                        return;
                    }
                    let pre_focus = session.pre_edit_focus;
                    let focus_changed = self.focus_state.focused != pre_focus;
                    self.focus_state.focused = pre_focus;
                    if focus_changed {
                        self.focus_state.version += 1;
                    }
                    self.edit_session = None;
                    self.apply_pending_comparator();
                }
            }
        }
    }

    /// Apply a deferred comparator change after edit session ends.
    ///
    /// RFC-HAL-174A: Sole post-edit application path for deferred comparators.
    /// Re-dirties sort state for the next layout recomputation.
    fn apply_pending_comparator(&mut self) {
        if let Some(comparator) = self.pending_comparator.take() {
            self.comparator = Some(comparator);
            if self.sort_state.is_active() {
                self.sort_state
                    .apply_intent(&intents::SortIntent::RequestSort {
                        column_id: self.sort_state.active_column().unwrap(),
                        direction: self.sort_state.direction(),
                    });
            }
        }
    }

    /// Process all pending intents.
    ///
    /// Called at the start of layout to apply any queued intent changes.
    fn process_pending_intents(&mut self) {
        // Take intents to avoid borrow issues
        let intents = std::mem::take(&mut self.pending_intents);
        for intent in &intents {
            self.handle_intent(intent);
        }
        // Put back for external consumption if needed
        self.pending_intents = intents;
    }

    /// Compute realization indices from tree projection and sort state.
    ///
    /// Pipeline: tree (filter) → sort (order) → realization.
    ///
    /// RFC-HAL-172 INVARIANT-TREE-4: Tree affects which rows are visible.
    /// RFC-HAL-171 INVARIANT-SORT-3: Sort affects order of visible rows.
    /// Neither mutates RowModel.
    fn compute_sorted_indices(&mut self) {
        let row_count = self.body.row_model().len();
        let tree_active = self.tree_projection.is_active();
        let tree_dirty = self.tree_projection.is_dirty();

        // Phase 1: Compute visible indices from tree state
        if tree_active && tree_dirty {
            self.tree_projection.compute_visible_indices();
        }

        // Determine base indices (tree-filtered or full range)
        let base_count = if tree_active {
            self.tree_projection.visible_indices().len()
        } else {
            row_count
        };

        // Phase 2: Apply sort ordering to visible set
        let needs_recompute =
            self.sort_state.is_dirty() || tree_dirty || self.sorted_indices.len() != base_count;

        if needs_recompute {
            if tree_active {
                // Start with tree-visible indices
                let mut indices = self.tree_projection.visible_indices().to_vec();
                // Sort the visible subset using RowModel indices for comparison
                self.sort_visible_indices(&mut indices);
                self.sorted_indices = indices;
            } else {
                // No tree: sort all rows (original behavior)
                if let Some(ref comparator) = self.comparator {
                    self.sorted_indices =
                        compute_sorted_order(row_count, &self.sort_state, comparator.as_ref());
                } else {
                    self.sorted_indices =
                        compute_sorted_order(row_count, &self.sort_state, &NullComparator);
                }
            }
            // RFC-HAL-171: Guard — computed indices must reference valid RowModel positions.
            // Sorting is logically read-only; invalid indices indicate corruption.
            debug_assert!(
                self.sorted_indices.iter().all(|&idx| idx < row_count),
                "RFC-HAL-171 INVARIANT-SORT-4 VIOLATION: compute_sorted_indices produced invalid index (row_count={})",
                row_count
            );
            self.sort_state.clear_dirty();
        }
    }

    /// Sort a set of row indices in-place using the current sort state.
    ///
    /// RFC-HAL-171: Applies sort ordering to an arbitrary index set.
    /// Used when tree projection filters rows before sort.
    fn sort_visible_indices(&self, indices: &mut Vec<usize>) {
        let (column_id, direction) =
            match (self.sort_state.active_column(), self.sort_state.direction()) {
                (Some(col), Some(dir)) => (col, dir),
                _ => return, // No active sort
            };

        if let Some(ref comparator) = self.comparator {
            indices.sort_by(|&a, &b| match comparator.compare_rows(a, b, column_id) {
                Some(ord) => match direction {
                    intents::SortDirection::Ascending => ord,
                    intents::SortDirection::Descending => ord.reverse(),
                },
                None => a.cmp(&b),
            });
        }
    }

    // =========================================================================
    // Layout Implementation
    // =========================================================================

    /// Resolve column geometry for the current frame.
    ///
    /// RFC-HAL-168: This is the SINGLE resolution point.
    /// Called exactly once per layout pass.
    fn resolve_geometry(&mut self, available_width: f32) {
        let epoch = self.frame_guard.frame_epoch();
        self.geometry_table
            .resolve(&self.column_model, available_width, epoch);
        self.frame_guard.mark_geometry_resolved();
    }
}

impl Default for TabularView {
    fn default() -> Self {
        Self::new()
    }
}

impl WidgetDowncast for TabularView {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TabularView {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // RFC-HAL-164: Begin new frame
        self.frame_guard.begin_frame();
        self.frame_guard.enter_layout();
        self.geometry_table.invalidate();

        // Process any pending intents (including sort intents)
        self.process_pending_intents();

        // RFC-HAL-171/172: Lock RowModel mutation when sort or tree is active.
        // INVARIANT-SORT-4: Row identity must be stable during sort → realization.
        // INVARIANT-TREE-4: Row identity must be stable during tree → realization.
        // When neither is active, RowModelGuard already protects the realization window.
        let projection_active = self.sort_state.is_active()
            || self.sort_state.is_dirty()
            || self.tree_projection.is_active()
            || self.tree_projection.is_dirty();
        if projection_active {
            self.sort_guard.begin_sort_processing();
        }

        // RFC-HAL-171: Compute sorted indices if needed
        self.compute_sorted_indices();

        // RFC-HAL-168: Resolve column geometry - single resolution point
        let available_width = constraints.max_width;
        self.resolve_geometry(available_width);

        // RFC-HAL-166: Project header cells from resolved geometry
        // RFC-HAL-168: Use GeometryView for epoch-safe access
        let epoch = self.frame_guard.frame_epoch();
        self.column_guard.lock();
        self.header
            .project(GeometryView::new(&self.geometry_table, epoch));
        self.column_guard.unlock();

        // RFC-HAL-167: Set body viewport and realize visible rows
        let header_height = self.header.height();
        let body_height = (constraints.max_height - header_height).max(0.0);
        let total_width = self.geometry_table.total_width();

        self.body
            .set_viewport(RectF::new(0.0, header_height, total_width, body_height));

        // RFC-HAL-171: Realize with sorted order
        self.row_guard.unlock();
        self.body.realize_viewport_sorted(
            GeometryView::new(&self.geometry_table, epoch),
            &self.sorted_indices,
        );

        // RFC-HAL-172: Apply tree indentation to first column cell content rects.
        // INVARIANT-TREE-3: Does not modify column geometry.
        if self.tree_projection.is_active() {
            if let Some(first_col) = self.column_model.visible_columns().next() {
                self.body.apply_tree_indentation(
                    &self.tree_projection,
                    first_col.id,
                    TREE_INDENT_STEP,
                );
            }
        }

        self.row_guard.lock();

        // RFC-HAL-171/172: End sort processing - unlocks RowModel mutation.
        // No early returns exist between begin and end in this code path.
        if projection_active {
            self.sort_guard.end_sort_processing();
        }
        // Safety net: assert guard is never stuck locked after layout completes
        debug_assert!(
            !self.sort_guard.is_sort_processing(),
            "RFC-HAL-171: SortProcessingGuard stuck in locked state after layout"
        );

        // Calculate final size
        let width = total_width.min(constraints.max_width);
        let height = (header_height + self.body.content_height()).min(constraints.max_height);
        let size = Size::new(width, height);

        // Content size may exceed viewport (scrollable)
        let content_size = Size::new(total_width, header_height + self.body.content_height());

        LayoutResult::new(size, content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // RFC-HAL-164: Paint phase - geometry is read-only

        // RFC-HAL-172: Paint tree guide lines for realized rows.
        // INVARIANT-TREE-2: No mutation of column model, geometry, or header.
        // INVARIANT-TREE-GUIDE-3: No alteration of any RectF / cell rect.
        if self.tree_projection.is_active()
            && !self.body.realized_rows().is_empty()
            && self.geometry_table.is_resolved()
        {
            if let Some(first_col) = self.geometry_table.columns().first() {
                let viewport_y = self.body.viewport().y;
                let guide_color = crate::core::paint::Color::from_linear(0.5, 0.5, 0.5, 0.4);
                tree_paint::emit_tree_guide_segments(
                    self.body.realized_rows(),
                    &self.tree_projection,
                    first_col.x_offset,
                    TREE_INDENT_STEP,
                    TREE_GUIDE_LINE_WIDTH,
                    viewport_y,
                    |segment| {
                        cx.scene.push_rect(
                            segment.rect,
                            guide_color,
                            crate::core::paint::LAYER_CONTENT,
                            None,
                        );
                    },
                );
            }
        }

        // RFC-HAL-170: Paint column separators.
        // INV-170-1: Derived from Column Geometry Table only.
        // INV-170-2: No persistent state; computed fresh each frame.
        // INV-170-3: Hard guard — columns() panics if geometry unresolved.
        // INV-170-4: Exactly visible_columns - 1 separators.
        {
            let columns = self.geometry_table.columns();
            let total_height = self.header.height() + self.body.content_height();
            let active_resize = self.header.resizing_column();
            separators::emit_column_separators(
                columns,
                total_height,
                active_resize,
                |segment, color| {
                    cx.scene.push_rect(
                        segment.rect,
                        color,
                        crate::core::paint::LAYER_CONTENT,
                        None,
                    );
                },
            );
        }

        let _ = rect;
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // RFC-HAL-164: Event phase - geometry is read-only
        self.frame_guard.enter_event();

        // Foundation pass: wire intent emission paths but don't implement resolution logic

        let _ = (cx, event, phase);
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "TabularView"
    }
}

// =============================================================================
// Re-exports for convenience
// =============================================================================

pub use body::{BodyDomain, BodyHitResult};
pub use cell_content::{CellContentProjection, project_from_cell};
pub use column::{Column, ColumnId, ColumnModel};
pub use geometry::{ColumnGeometryTable, ColumnSlot, GeometryView, ResolvedColumnGeometry};
pub use header::{HeaderCell, HeaderDomain, HeaderHitResult};
pub use intents::{
    EditIntent, EditPayload, FocusIntent, NavigationDirection, ResizeIntent, SortDirection,
    SortIntent, TabularIntent, TreeIntent,
};
pub use row::{CellId, CellProjection, RowId, RowModel, RowProjection, RowRealizationState};
pub use separators::{
    SEPARATOR_COLOR, SEPARATOR_HOVER_COLOR, SEPARATOR_WIDTH, SeparatorSegment,
    emit_column_separators,
};
pub use sort::{NullComparator, RowComparator, SortState};
pub use tree::{TreeNodeMeta, TreeProjection};
pub use tree_paint::{TreeGuideKind, TreeGuideSegment};

/// Tree indentation step in pixels per depth level.
///
/// RFC-HAL-172 INVARIANT-TREE-3: This is a content offset only.
/// Column geometry is invariant.
pub const TREE_INDENT_STEP: f32 = 16.0;

/// Tree control zone width in pixels.
///
/// RFC-HAL-172: The disclosure toggle affordance occupies this width
/// at the left side of the first column's indented cell rect.
pub const TREE_CONTROL_WIDTH: f32 = 16.0;

/// Tree guide line width in pixels.
///
/// RFC-HAL-172: Width of vertical/horizontal guide line segments.
pub const TREE_GUIDE_LINE_WIDTH: f32 = 1.0;

// =============================================================================
// Unit Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_view() -> (TabularView, Vec<column::ColumnId>, Vec<row::RowId>) {
        let mut view = TabularView::new();
        view.add_column(Column::new(100.0));
        view.add_column(Column::new(100.0));
        let col_a = view.column_model().columns()[0].id;
        let col_b = view.column_model().columns()[1].id;

        let r0 = row::RowId::new();
        let r1 = row::RowId::new();
        let r2 = row::RowId::new();
        view.add_row(r0);
        view.add_row(r1);
        view.add_row(r2);

        (view, vec![col_a, col_b], vec![r0, r1, r2])
    }

    // =========================================================================
    // RFC-HAL-174: emit_intent queue-boundary guard
    // =========================================================================

    #[test]
    fn test_queue_drops_focus_sort_tree_during_edit() {
        let (mut view, cols, rows) = setup_view();

        // Begin edit
        view.handle_intent(&TabularIntent::Edit(
            intents::EditIntent::RequestBeginEdit {
                row_id: rows[0],
                column_id: cols[0],
            },
        ));
        assert!(view.is_editing());

        // Enqueue Focus, Sort, Tree — all dropped
        view.emit_intent(TabularIntent::Focus(intents::FocusIntent::RequestFocus {
            row_id: rows[2],
            column_id: cols[1],
        }));
        view.emit_intent(TabularIntent::Focus(
            intents::FocusIntent::RequestNavigate {
                from: Some((rows[0], cols[0])),
                direction: intents::NavigationDirection::Down,
            },
        ));
        view.emit_intent(TabularIntent::Focus(
            intents::FocusIntent::RequestClearFocus,
        ));
        view.emit_intent(TabularIntent::Sort(intents::SortIntent::RequestSort {
            column_id: cols[0],
            direction: Some(intents::SortDirection::Ascending),
        }));
        view.emit_intent(TabularIntent::Tree(intents::TreeIntent::Toggle {
            row_index: 0,
        }));

        // Enqueue CommitEdit — accepted
        view.emit_intent(TabularIntent::Edit(
            intents::EditIntent::RequestCommitEdit {
                row_id: rows[0],
                column_id: cols[0],
                payload: intents::EditPayload::String("done".into()),
            },
        ));

        // Only CommitEdit in queue
        let pending = view.take_intents();
        assert_eq!(pending.len(), 1);
        assert!(matches!(
            pending[0],
            TabularIntent::Edit(intents::EditIntent::RequestCommitEdit { .. })
        ));

        // Process it
        view.handle_intent(&pending[0]);
        assert!(!view.is_editing());
        assert_eq!(view.focus_state().focused().unwrap().row_id, rows[0]);
        assert!(!view.sort_state().is_active());
    }

    #[test]
    fn test_queue_accepts_resize_during_edit() {
        let (mut view, cols, rows) = setup_view();

        view.handle_intent(&TabularIntent::Edit(
            intents::EditIntent::RequestBeginEdit {
                row_id: rows[0],
                column_id: cols[0],
            },
        ));

        view.emit_intent(TabularIntent::Resize(intents::ResizeIntent::Begin {
            column_id: cols[0],
            initial_width: 100.0,
        }));

        let pending = view.take_intents();
        assert_eq!(pending.len(), 1);
        assert!(matches!(pending[0], TabularIntent::Resize(_)));
    }

    #[test]
    fn test_queue_accepts_all_intents_when_not_editing() {
        let (mut view, cols, rows) = setup_view();
        assert!(!view.is_editing());

        view.emit_intent(TabularIntent::Focus(intents::FocusIntent::RequestFocus {
            row_id: rows[0],
            column_id: cols[0],
        }));
        view.emit_intent(TabularIntent::Sort(intents::SortIntent::RequestSort {
            column_id: cols[0],
            direction: Some(intents::SortDirection::Ascending),
        }));
        view.emit_intent(TabularIntent::Tree(intents::TreeIntent::Toggle {
            row_index: 0,
        }));
        view.emit_intent(TabularIntent::Edit(intents::EditIntent::RequestBeginEdit {
            row_id: rows[1],
            column_id: cols[1],
        }));

        let pending = view.take_intents();
        assert_eq!(pending.len(), 4);
    }

    #[test]
    fn test_queue_resumes_accepting_after_edit_ends() {
        let (mut view, cols, rows) = setup_view();

        view.handle_intent(&TabularIntent::Edit(
            intents::EditIntent::RequestBeginEdit {
                row_id: rows[0],
                column_id: cols[0],
            },
        ));

        // Dropped during edit
        view.emit_intent(TabularIntent::Sort(intents::SortIntent::RequestSort {
            column_id: cols[0],
            direction: Some(intents::SortDirection::Ascending),
        }));

        // End edit
        view.handle_intent(&TabularIntent::Edit(
            intents::EditIntent::RequestCommitEdit {
                row_id: rows[0],
                column_id: cols[0],
                payload: intents::EditPayload::None,
            },
        ));

        // Accepted after edit
        view.emit_intent(TabularIntent::Sort(intents::SortIntent::RequestSort {
            column_id: cols[1],
            direction: Some(intents::SortDirection::Descending),
        }));

        let pending = view.take_intents();
        assert_eq!(pending.len(), 1);
        assert!(matches!(pending[0], TabularIntent::Sort(_)));
    }
}
