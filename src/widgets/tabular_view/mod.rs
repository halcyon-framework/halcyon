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
pub mod column;
pub mod geometry;
pub mod guards;
pub mod header;
pub mod intents;
pub mod row;
pub mod sort;

use guards::{ColumnModelGuard, FramePhaseGuard, RowModelGuard};
use sort::compute_sorted_order;

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;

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

    /// Cached sorted row indices (recomputed when sort_state.is_dirty()).
    sorted_indices: Vec<usize>,

    /// Frame phase guard for invariant enforcement.
    frame_guard: FramePhaseGuard,

    /// Column model mutation guard.
    column_guard: ColumnModelGuard,

    /// Row realization guard.
    row_guard: RowModelGuard,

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
            sorted_indices: Vec::new(),
            frame_guard: FramePhaseGuard::new(),
            column_guard: ColumnModelGuard::new(),
            row_guard: RowModelGuard::new(),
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
            sorted_indices: Vec::new(),
            frame_guard: FramePhaseGuard::new(),
            column_guard: ColumnModelGuard::new(),
            row_guard: RowModelGuard::new(),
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
    pub fn add_row(&mut self, id: RowId) {
        self.body.row_model_mut().push(id);
    }

    /// Add a row with specific height.
    pub fn add_row_with_height(&mut self, id: RowId, height: f32) {
        self.body.row_model_mut().push_with_height(id, height);
    }

    /// Clear all rows.
    pub fn clear_rows(&mut self) {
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
    pub fn set_comparator<C>(&mut self, comparator: C)
    where
        C: RowComparator + Send + Sync + 'static,
    {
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
    // Intent Handling
    // =========================================================================

    /// Take pending intents (clears the list).
    pub fn take_intents(&mut self) -> Vec<TabularIntent> {
        std::mem::take(&mut self.pending_intents)
    }

    /// Emit an intent (internal use).
    fn emit_intent(&mut self, intent: TabularIntent) {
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

    /// Handle an intent from the pending queue.
    ///
    /// RFC-HAL-171: Called during update phase to process accumulated intents.
    pub fn handle_intent(&mut self, intent: &TabularIntent) {
        match intent {
            TabularIntent::Resize(resize) => self.handle_resize_intent(resize),
            TabularIntent::Sort(sort) => self.handle_sort_intent(sort),
            TabularIntent::Edit(_) | TabularIntent::Focus(_) => {
                // Edit and focus intents are forwarded to external handlers
                // TabularView does not resolve them directly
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

    /// Compute sorted row indices if needed.
    ///
    /// RFC-HAL-171 INVARIANT-SORT-3: Deterministic given same inputs.
    fn compute_sorted_indices(&mut self) {
        let row_count = self.body.row_model().len();

        // Always recompute if row count changed
        let needs_recompute = self.sort_state.is_dirty() || self.sorted_indices.len() != row_count;

        if needs_recompute {
            if let Some(ref comparator) = self.comparator {
                self.sorted_indices =
                    compute_sorted_order(row_count, &self.sort_state, comparator.as_ref());
            } else {
                // No comparator: use NullComparator (natural order)
                self.sorted_indices =
                    compute_sorted_order(row_count, &self.sort_state, &NullComparator);
            }
            self.sort_state.clear_dirty();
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
        self.row_guard.lock();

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
        // Foundation pass: no visuals, just structure verification

        // In a full implementation, this would:
        // 1. Paint header background
        // 2. Paint header cells with resolved geometry
        // 3. Paint body background
        // 4. Paint visible rows and cells
        // 5. Paint separators (RFC-HAL-170)

        // For now, paint a simple placeholder rect to verify structure
        let _ = (cx, rect);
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

pub use body::BodyDomain;
pub use column::{Column, ColumnId, ColumnModel};
pub use geometry::{ColumnGeometryTable, ColumnSlot, GeometryView, ResolvedColumnGeometry};
pub use header::{HeaderCell, HeaderDomain, HeaderHitResult};
pub use intents::{
    EditIntent, EditPayload, FocusIntent, NavigationDirection, ResizeIntent, SortDirection,
    SortIntent, TabularIntent,
};
pub use row::{CellId, CellProjection, RowId, RowModel, RowProjection, RowRealizationState};
pub use sort::{NullComparator, RowComparator, SortState};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tabular_view_creation() {
        let view = TabularView::new();
        assert!(view.column_model().is_empty());
        assert_eq!(view.header().height(), 24.0); // Default
    }

    #[test]
    fn test_tabular_view_with_columns() {
        let columns = vec![Column::new(100.0), Column::new(150.0), Column::new(200.0)];
        let view = TabularView::with_columns(columns);
        assert_eq!(view.column_model().len(), 3);
    }

    #[test]
    fn test_column_operations() {
        let mut view = TabularView::new();

        view.add_column(Column::new(100.0));
        view.add_column(Column::new(150.0));

        assert_eq!(view.column_model().len(), 2);

        let col_id = view.column_model().columns()[0].id;
        assert!(view.set_column_width(col_id, 120.0));
        assert_eq!(
            view.column_model().get(col_id).unwrap().preferred_width,
            120.0
        );
    }

    #[test]
    fn test_row_operations() {
        let mut view = TabularView::new();

        let row1 = RowId::new();
        let row2 = RowId::new();

        view.add_row(row1);
        view.add_row(row2);

        assert_eq!(view.row_model().len(), 2);
    }

    #[test]
    fn test_scroll_operations() {
        let mut view = TabularView::new();

        view.set_scroll_x(100.0);
        view.set_scroll_y(50.0);

        assert_eq!(view.scroll_x(), 100.0);
        assert_eq!(view.scroll_y(), 50.0);
    }

    // =========================================================================
    // Sort Tests (RFC-HAL-171)
    // =========================================================================

    #[test]
    fn test_sort_state_initial() {
        let view = TabularView::new();
        assert!(!view.sort_state().is_active());
        assert!(view.sort_state().active_column().is_none());
    }

    #[test]
    fn test_sort_toggle_direction_same_column() {
        let mut view = TabularView::new();
        view.add_column(Column::new(100.0));
        let col_id = view.column_model().columns()[0].id;

        // First sort: ascending
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col_id,
            direction: None,
        }));
        assert_eq!(view.sort_state().active_column(), Some(col_id));
        assert_eq!(
            view.sort_state().direction(),
            Some(SortDirection::Ascending)
        );

        // Second sort: toggle to descending
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col_id,
            direction: None,
        }));
        assert_eq!(
            view.sort_state().direction(),
            Some(SortDirection::Descending)
        );
    }

    #[test]
    fn test_sort_switch_column_resets_direction() {
        let mut view = TabularView::new();
        view.add_column(Column::new(100.0));
        view.add_column(Column::new(150.0));
        let col1 = view.column_model().columns()[0].id;
        let col2 = view.column_model().columns()[1].id;

        // Sort by col1 descending
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col1,
            direction: Some(SortDirection::Descending),
        }));
        assert_eq!(
            view.sort_state().direction(),
            Some(SortDirection::Descending)
        );

        // Switch to col2: resets to ascending
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col2,
            direction: None,
        }));
        assert_eq!(view.sort_state().active_column(), Some(col2));
        assert_eq!(
            view.sort_state().direction(),
            Some(SortDirection::Ascending)
        );
    }

    #[test]
    fn test_sort_realization_order_changes() {
        use std::cmp::Ordering;

        // Comparator that reverses natural order
        struct ReverseComparator;
        impl RowComparator for ReverseComparator {
            fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
                Some(b.cmp(&a))
            }
        }

        let mut view = TabularView::new().with_comparator(ReverseComparator);
        view.add_column(Column::new(100.0));
        let col_id = view.column_model().columns()[0].id;

        // Add rows
        for _ in 0..5 {
            view.add_row(RowId::new());
        }

        // Natural order before sort
        view.compute_sorted_indices();
        assert_eq!(view.sorted_indices(), &[0, 1, 2, 3, 4]);

        // Apply sort
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col_id,
            direction: None,
        }));
        view.compute_sorted_indices();

        // Order should be reversed
        assert_eq!(view.sorted_indices(), &[4, 3, 2, 1, 0]);
    }

    #[test]
    fn test_row_id_stability_after_sort() {
        use std::cmp::Ordering;

        struct ReverseComparator;
        impl RowComparator for ReverseComparator {
            fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
                Some(b.cmp(&a))
            }
        }

        let mut view = TabularView::new().with_comparator(ReverseComparator);
        view.add_column(Column::new(100.0));
        let col_id = view.column_model().columns()[0].id;

        // Add rows and capture their IDs
        let row_ids: Vec<RowId> = (0..3)
            .map(|_| {
                let id = RowId::new();
                view.add_row(id);
                id
            })
            .collect();

        // Before sort: row at index 0 has row_ids[0]
        assert_eq!(view.row_model().get(0), Some(row_ids[0]));
        assert_eq!(view.row_model().get(1), Some(row_ids[1]));
        assert_eq!(view.row_model().get(2), Some(row_ids[2]));

        // Apply sort
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col_id,
            direction: None,
        }));

        // After sort: row IDs are still the same at their original indices
        // (INVARIANT-SORT-4: RowId identity is not changed)
        assert_eq!(view.row_model().get(0), Some(row_ids[0]));
        assert_eq!(view.row_model().get(1), Some(row_ids[1]));
        assert_eq!(view.row_model().get(2), Some(row_ids[2]));

        // But sorted indices show the new order
        view.compute_sorted_indices();
        assert_eq!(view.sorted_indices(), &[2, 1, 0]);
    }

    #[test]
    fn test_sort_determinism() {
        use std::cmp::Ordering;

        struct DeterministicComparator;
        impl RowComparator for DeterministicComparator {
            fn compare_rows(&self, a: usize, b: usize, _col: ColumnId) -> Option<Ordering> {
                // Sort by index mod 3
                Some((a % 3).cmp(&(b % 3)))
            }
        }

        let mut view = TabularView::new().with_comparator(DeterministicComparator);
        view.add_column(Column::new(100.0));
        let col_id = view.column_model().columns()[0].id;

        for _ in 0..6 {
            view.add_row(RowId::new());
        }

        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col_id,
            direction: None,
        }));
        view.compute_sorted_indices();
        let order1 = view.sorted_indices().to_vec();

        // Force recomputation
        view.sort_state.apply_intent(&SortIntent::RequestSort {
            column_id: col_id,
            direction: Some(SortDirection::Ascending),
        });
        view.compute_sorted_indices();
        let order2 = view.sorted_indices().to_vec();

        assert_eq!(order1, order2);
    }

    #[test]
    fn test_sort_clear() {
        let mut view = TabularView::new();
        view.add_column(Column::new(100.0));
        let col_id = view.column_model().columns()[0].id;

        // Activate sort
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestSort {
            column_id: col_id,
            direction: None,
        }));
        assert!(view.sort_state().is_active());

        // Clear sort
        view.handle_intent(&TabularIntent::Sort(SortIntent::RequestClearSort {
            column_id: col_id,
        }));
        assert!(!view.sort_state().is_active());
    }
}
