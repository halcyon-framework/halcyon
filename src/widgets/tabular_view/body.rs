// =============================================================================
// RFC-HAL-167: TabularView Body Domain
// =============================================================================
//
// INVARIANT-1: Body Domain is a sibling of Header Domain under TabularView.
// INVARIANT-2: Body Domain consumes resolved column geometry unchanged.
// INVARIANT-3: Row and cell identity are stable across scrolling, virtualization,
//              and column visibility changes.
// INVARIANT-4: Only the virtualization layer may decide which rows are realized.
// INVARIANT-5: Geometry for unrealized rows must never be queried.
// INVARIANT-6: Body interactions may emit intent directives but must not mutate
//              column geometry, scroll state, or selection state.
//
// =============================================================================
// RFC-HAL-172: Tree Indentation Model (structural constraint)
// =============================================================================
//
// INVARIANT-7: Tree indentation is NOT a column.
//              It is a row-local horizontal offset applied BEFORE column slots.
//
// This means:
// - Column geometry is invariant; tree depth does not affect column widths.
// - Header alignment remains intact regardless of tree depth.
// - Tree indentation is purely vertical (depth) + local horizontal (offset).
// - Indentation is computed per-row and applied as a transform, not structure.
//
// This must be locked in before any tree projection implementation.
// =============================================================================

use super::column::ColumnId;
use super::geometry::GeometryView;
use super::intents::{EditIntent, EditPayload, FocusIntent, NavigationDirection, TabularIntent};
use super::row::{CellId, CellProjection, RowId, RowModel, RowProjection};
use crate::core::math::RectF;

/// Body domain state.
///
/// RFC-HAL-167: The Body Domain is the scrollable structural region
/// containing row projections.
#[derive(Debug)]
pub struct BodyDomain {
    /// Row model (owns row data).
    row_model: RowModel,
    /// Currently realized rows (subset of all rows, determined by virtualization).
    realized_rows: Vec<RowProjection>,
    /// Currently realized cells.
    realized_cells: Vec<CellProjection>,
    /// Viewport rect (relative to TabularView origin).
    viewport: RectF,
    /// Vertical scroll offset.
    scroll_y: f32,
    /// Horizontal scroll offset.
    scroll_x: f32,
}

impl BodyDomain {
    /// Create a new body domain.
    pub fn new() -> Self {
        Self {
            row_model: RowModel::default(),
            realized_rows: Vec::new(),
            realized_cells: Vec::new(),
            viewport: RectF::zero(),
            scroll_y: 0.0,
            scroll_x: 0.0,
        }
    }

    /// Create with explicit row model.
    pub fn with_row_model(row_model: RowModel) -> Self {
        Self {
            row_model,
            realized_rows: Vec::new(),
            realized_cells: Vec::new(),
            viewport: RectF::zero(),
            scroll_y: 0.0,
            scroll_x: 0.0,
        }
    }

    /// Get row model reference.
    pub fn row_model(&self) -> &RowModel {
        &self.row_model
    }

    /// Get mutable row model reference.
    pub fn row_model_mut(&mut self) -> &mut RowModel {
        &mut self.row_model
    }

    /// Get the viewport rect.
    pub fn viewport(&self) -> RectF {
        self.viewport
    }

    /// Set the viewport rect (called during layout).
    pub fn set_viewport(&mut self, viewport: RectF) {
        self.viewport = viewport;
    }

    /// Get vertical scroll offset.
    pub fn scroll_y(&self) -> f32 {
        self.scroll_y
    }

    /// Set vertical scroll offset.
    pub fn set_scroll_y(&mut self, offset: f32) {
        self.scroll_y = offset;
    }

    /// Get horizontal scroll offset.
    pub fn scroll_x(&self) -> f32 {
        self.scroll_x
    }

    /// Set horizontal scroll offset.
    ///
    /// RFC-HAL-168 INVARIANT-7/8: Scroll offset applies after geometry resolution
    /// and must not modify column widths or offsets.
    pub fn set_scroll_x(&mut self, offset: f32) {
        self.scroll_x = offset;
    }

    /// Get total content height.
    pub fn content_height(&self) -> f32 {
        self.row_model.total_height()
    }

    /// Get realized rows.
    pub fn realized_rows(&self) -> &[RowProjection] {
        &self.realized_rows
    }

    /// Get realized cells.
    pub fn realized_cells(&self) -> &[CellProjection] {
        &self.realized_cells
    }

    /// Realize rows for the current viewport (natural order).
    ///
    /// RFC-HAL-167 INVARIANT-4: This is the virtualization entry point.
    /// Only this method (called by the virtualization layer) decides
    /// which rows are realized.
    /// RFC-HAL-168: Uses GeometryView for epoch-safe access via ColumnSlot.
    ///
    /// Note: For sorted realization, use `realize_viewport_sorted` instead.
    pub fn realize_viewport(&mut self, geometry: GeometryView<'_>) {
        // Natural order: 0..row_count
        let natural_order: Vec<usize> = (0..self.row_model.len()).collect();
        self.realize_viewport_sorted(geometry, &natural_order);
    }

    /// Realize rows for the current viewport with sorted order.
    ///
    /// RFC-HAL-171: Sorted realization uses the provided order while
    /// preserving stable RowId identity.
    ///
    /// INVARIANT-SORT-4: RowId is derived from the row's stable position
    /// in RowModel, not from its sorted position.
    ///
    /// # Arguments
    /// * `geometry` - Epoch-safe geometry view
    /// * `sorted_indices` - Row indices in realization order (sorted order)
    pub fn realize_viewport_sorted(
        &mut self,
        geometry: GeometryView<'_>,
        sorted_indices: &[usize],
    ) {
        self.realized_rows.clear();
        self.realized_cells.clear();

        if self.row_model.is_empty() || geometry.is_empty() || sorted_indices.is_empty() {
            return;
        }

        // Collect slots upfront to avoid borrowing issues
        let slots: Vec<_> = geometry.body_slots().collect();

        // Determine visible row range based on scroll offset and viewport height
        let viewport_top = self.scroll_y;
        let viewport_bottom = viewport_top + self.viewport.height;

        // For sorted order, we compute cumulative heights in sorted order
        // to find the first visible row in the sorted sequence.
        let mut cumulative_height = 0.0;
        let mut first_visible_sorted_idx = 0;

        for (sorted_idx, &row_index) in sorted_indices.iter().enumerate() {
            let row_height = self.row_model.height_at(row_index);
            if cumulative_height + row_height > viewport_top {
                first_visible_sorted_idx = sorted_idx;
                break;
            }
            cumulative_height += row_height;
        }

        // Realize rows starting from first visible in sorted order
        let mut y_offset = cumulative_height;
        for &row_index in sorted_indices.iter().skip(first_visible_sorted_idx) {
            if y_offset > viewport_bottom {
                break;
            }

            // INVARIANT-SORT-4: RowId comes from stable position in RowModel
            let row_id = self.row_model.get(row_index).unwrap();
            let row_height = self.row_model.height_at(row_index);

            // Add row projection
            // Note: row_index is the STABLE index, y_offset is the SORTED position
            self.realized_rows
                .push(RowProjection::new(row_id, row_index, y_offset, row_height));

            // Add cell projections for this row
            // RFC-HAL-167: Exactly one cell per visible column
            // RFC-HAL-168: Uses ColumnSlot, not raw geometry fields
            for slot in &slots {
                let cell_rect = RectF::new(
                    slot.x,
                    y_offset + self.viewport.y, // Offset by header height
                    slot.width,
                    row_height,
                );
                self.realized_cells
                    .push(CellProjection::new(row_id, slot.column_id, cell_rect));
            }

            y_offset += row_height;
        }
    }

    /// Compute total content height for sorted order.
    ///
    /// For fixed-height rows this is the same as natural order.
    /// For variable-height rows this sums heights in sorted order.
    pub fn content_height_sorted(&self, sorted_indices: &[usize]) -> f32 {
        sorted_indices
            .iter()
            .map(|&idx| self.row_model.height_at(idx))
            .sum()
    }

    /// Check if a row is currently realized.
    pub fn is_row_realized(&self, row_id: RowId) -> bool {
        self.realized_rows.iter().any(|r| r.row_id == row_id)
    }

    /// Get cell projection by cell ID.
    ///
    /// RFC-HAL-167 INVARIANT-5: Returns None for unrealized cells.
    pub fn get_cell(&self, row_id: RowId, column_id: ColumnId) -> Option<&CellProjection> {
        self.realized_cells
            .iter()
            .find(|c| c.row_id() == row_id && c.column_id() == column_id)
    }

    /// Hit-test a point against body cells.
    ///
    /// Point should be in TabularView coordinates.
    /// Returns cell ID if hit, None otherwise.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<CellId> {
        // Check if in body bounds
        if !self.viewport.contains_point(x, y) {
            return None;
        }

        // Apply scroll offsets for hit testing
        let local_x = x + self.scroll_x;
        let local_y = y - self.viewport.y + self.scroll_y;

        // Find row at y position
        let row_index = self.row_model.row_at_y(local_y)?;
        let row_id = self.row_model.get(row_index)?;

        // Find column at x position
        for cell in &self.realized_cells {
            if cell.row_id() == row_id && local_x >= cell.rect.left() && local_x < cell.rect.right()
            {
                return Some(cell.cell_id);
            }
        }

        None
    }

    /// Request to begin editing a cell.
    ///
    /// RFC-HAL-174 INVARIANT-4: Does not mutate data, selection, geometry, or focus.
    pub fn request_begin_edit(&self, row_id: RowId, column_id: ColumnId) -> TabularIntent {
        EditIntent::RequestBeginEdit { row_id, column_id }.into()
    }

    /// Request to commit an edit.
    ///
    /// RFC-HAL-174: TabularView does not interpret payloads.
    pub fn request_commit_edit(
        &self,
        row_id: RowId,
        column_id: ColumnId,
        payload: EditPayload,
    ) -> TabularIntent {
        EditIntent::RequestCommitEdit {
            row_id,
            column_id,
            payload,
        }
        .into()
    }

    /// Request to cancel an edit.
    pub fn request_cancel_edit(&self, row_id: RowId, column_id: ColumnId) -> TabularIntent {
        EditIntent::RequestCancelEdit { row_id, column_id }.into()
    }

    /// Request to focus a cell.
    ///
    /// RFC-HAL-175 INVARIANT-2: Projects focus into exactly one cell.
    pub fn request_focus(&self, row_id: RowId, column_id: ColumnId) -> TabularIntent {
        FocusIntent::RequestFocus { row_id, column_id }.into()
    }

    /// Request navigation in a direction.
    ///
    /// RFC-HAL-175: Emits intent with target coordinates, not widgets.
    pub fn request_navigate(
        &self,
        from: Option<(RowId, ColumnId)>,
        direction: NavigationDirection,
    ) -> TabularIntent {
        FocusIntent::RequestNavigate { from, direction }.into()
    }

    /// Request to clear focus.
    pub fn request_clear_focus(&self) -> TabularIntent {
        FocusIntent::RequestClearFocus.into()
    }
}

impl Default for BodyDomain {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::super::column::{Column, ColumnModel};
    use super::super::geometry::ColumnGeometryTable;
    use super::*;

    fn setup_geometry() -> ColumnGeometryTable {
        let mut model = ColumnModel::new();
        model.push(Column::new(100.0));
        model.push(Column::new(150.0));

        let mut table = ColumnGeometryTable::new();
        table.resolve(&model, 300.0, 1);
        table
    }

    fn setup_body() -> BodyDomain {
        let mut row_model = RowModel::with_fixed_height(30.0);
        for _ in 0..10 {
            row_model.push(RowId::new());
        }

        let mut body = BodyDomain::with_row_model(row_model);
        body.set_viewport(RectF::new(0.0, 24.0, 300.0, 100.0)); // 24px header
        body
    }

    #[test]
    fn test_body_realize_viewport() {
        let table = setup_geometry();
        let view = GeometryView::new(&table, 1);
        let mut body = setup_body();

        body.realize_viewport(view);

        // With 100px viewport and 30px rows, should realize ~4 rows
        assert!(body.realized_rows().len() >= 3);
        assert!(body.realized_rows().len() <= 5);

        // Each row should have 2 cells (2 columns)
        assert_eq!(body.realized_cells().len(), body.realized_rows().len() * 2);
    }

    #[test]
    fn test_body_realize_with_scroll() {
        let table = setup_geometry();
        let view = GeometryView::new(&table, 1);
        let mut body = setup_body();

        // Scroll down 60px (2 rows)
        body.set_scroll_y(60.0);
        body.realize_viewport(view);

        // First realized row should be at index 2
        assert_eq!(body.realized_rows()[0].row_index, 2);
    }

    #[test]
    fn test_body_hit_test() {
        let table = setup_geometry();
        let view = GeometryView::new(&table, 1);
        let mut body = setup_body();
        body.realize_viewport(view);

        // Hit first cell of first row
        let result = body.hit_test(50.0, 34.0); // 24px header + 10px into first row
        assert!(result.is_some());

        // Hit outside body
        let result = body.hit_test(50.0, 10.0); // In header area
        assert!(result.is_none());
    }

    #[test]
    fn test_intent_emission() {
        let body = BodyDomain::new();
        let row_id = RowId::new();
        let col_id = ColumnId::new();

        let intent = body.request_begin_edit(row_id, col_id);
        assert!(matches!(
            intent,
            TabularIntent::Edit(EditIntent::RequestBeginEdit { .. })
        ));

        let intent = body.request_focus(row_id, col_id);
        assert!(matches!(
            intent,
            TabularIntent::Focus(FocusIntent::RequestFocus { .. })
        ));
    }
}
