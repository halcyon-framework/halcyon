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

use guards::{ColumnModelGuard, FramePhaseGuard, RowModelGuard};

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

        self.row_guard.unlock();
        self.body
            .realize_viewport(GeometryView::new(&self.geometry_table, epoch));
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
}
