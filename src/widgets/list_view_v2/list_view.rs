// =============================================================================
// RFC-HAL-187/188: ListView — Pure TabularSubstrate Consumer
// =============================================================================
//
// This is a SKELETON implementation proving the architecture.
// It demonstrates that a ListView can exist without owning any semantics.
//
// ## Currently Implemented (skeleton)
//
// - RowHost lifecycle: creates RowWidgetState entries during layout for realized rows
// - Invalidation → rebind wiring: marks rows for rebind on CellsInvalidated/PolicyInvalidated
// - Minimal intent forwarding: pointer down triggers SelectRow intent to substrate
// - Paint: alternating row backgrounds to prove projection works
//
// ## NOT Implemented (deferred)
//
// - Actual cell rendering (just backgrounds)
// - Keyboard navigation
// - Full event handling (only pointer down → select)
// - Row widget child management
// =============================================================================

use std::any::Any;
use std::cell::RefCell;
use std::marker::PhantomData;

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::column::Column;
use crate::widgets::tabular_view::data_adapter::{
    AdapterInvalidationResult, DataAdapter, DataSource, Extent, PolicyInvalidationScope,
};
use crate::widgets::tabular_view::intents::{SelectionIntent, TabularIntent};
use crate::widgets::tabular_view::row::RowId;

use super::row_host::RowHost;

// =============================================================================
// ListView Widget
// =============================================================================

/// ListView v2: Pure consumer over TabularSubstrate.
///
/// This widget is a structural container that:
/// - Owns and configures a TabularSubstrate
/// - Consumes substrate projections for rendering
/// - Manages RowHost lifecycle (creates RowWidgetState entries keyed by RowId)
/// - Forwards minimal intents to substrate (pointer down → SelectRow)
///
/// It does NOT:
/// - Own row identity, order, selection, focus, navigation, data, or permissions
/// - Store row indices between frames (INV-ROW-INDEX-EPHEMERAL)
/// - Assume contiguous, finite, or in-memory data
/// - Reorder, filter, or cache "visible rows"
/// - Render actual cell content (skeleton: just backgrounds)
/// - Handle keyboard navigation (deferred)
pub struct ListView<S: DataSource> {
    /// Widget internal ID.
    id: WidgetInternalId,

    /// Embedded TabularSubstrate (selection/focus/navigation authority).
    substrate: TabularSubstrate,

    /// Data adapter (RFC-HAL-188 integration seam).
    adapter: DataAdapter<S>,

    /// Row host (manages row widget lifecycle).
    /// RefCell for interior mutability in paint() which takes &self.
    row_host: RefCell<RowHost>,

    /// Layout bounds (cached from last layout).
    layout_bounds: Size,

    /// Viewport height (from constraints).
    viewport_height: f32,

    /// Scroll Y position (received from external scroll sync).
    scroll_y: f32,

    /// Item height (uniform for this skeleton).
    item_height: f32,

    /// PhantomData for DataSource type.
    _phantom: PhantomData<S>,
}

impl<S: DataSource> ListView<S> {
    /// Create a new ListView with a data source.
    ///
    /// The data source provides RFC-HAL-188 contract implementations.
    /// ListView does NOT interpret the data source's ordering logic.
    pub fn new(source: S) -> Self {
        let mut adapter = DataAdapter::new(source);

        // Fetch initial RowIds from data source.
        let row_ids = adapter.fetch_row_ids().to_vec();

        // Create substrate with single column (list is single-column).
        let mut substrate = TabularSubstrate::new();
        substrate.add_column(Column::new(200.0));

        // INV-TV-ROW-HEIGHT-CONSISTENCY: Set fixed row height BEFORE adding rows.
        let item_height = 24.0;
        substrate.set_fixed_row_height(item_height);

        // Populate substrate row model from data source.
        // INV-ROW-BASE-REPLACE: RowIds come from adapter, we don't invent them.
        for &row_id in &row_ids {
            substrate.add_row_with_height(row_id, item_height);
        }

        // INV-TV-ORDERING-PERMUTATION: Set identity ordering (data source owns order).
        // ListView v2 does NOT sort; it renders in data source order.
        substrate.set_sorted_indices((0..row_ids.len()).collect());

        Self {
            id: WidgetInternalId::new(),
            substrate,
            adapter,
            row_host: RefCell::new(RowHost::new()),
            layout_bounds: Size::zero(),
            viewport_height: 0.0,
            scroll_y: 0.0,
            item_height,
            _phantom: PhantomData,
        }
    }

    /// Get the TabularSubstrate (read-only).
    ///
    /// Consumers may query selection, focus, etc. from the substrate.
    pub fn substrate(&self) -> &TabularSubstrate {
        &self.substrate
    }

    /// Get mutable reference to TabularSubstrate.
    ///
    /// For forwarding intents and configuration.
    pub fn substrate_mut(&mut self) -> &mut TabularSubstrate {
        &mut self.substrate
    }

    /// Get the data adapter (read-only).
    pub fn adapter(&self) -> &DataAdapter<S> {
        &self.adapter
    }

    /// Get mutable reference to data adapter.
    pub fn adapter_mut(&mut self) -> &mut DataAdapter<S> {
        &mut self.adapter
    }

    /// Get row count (from adapter extent).
    pub fn row_count(&self) -> usize {
        match self.adapter.extent() {
            Extent::Exact(n) => n,
            _ => self.adapter.cached_row_ids().len(),
        }
    }

    /// Set item height.
    pub fn set_item_height(&mut self, height: f32) {
        self.item_height = height;
        self.substrate.set_fixed_row_height(height);
    }

    // =========================================================================
    // Invalidation Handling (RFC-HAL-188 §9)
    // =========================================================================

    /// Process invalidation events from the data adapter.
    ///
    /// This is the ONLY entry point for data layer changes to affect ListView v2.
    ///
    /// Invalidation handling:
    /// - BaseOrderReplaced: rebuild substrate row model + clear row_host
    /// - CellsInvalidated: mark affected rows for rebind (or all if no specific rows)
    /// - PolicyInvalidated: mark affected rows for rebind (capability changes affect presentation)
    /// - ExtentChanged: row count updated via adapter (no row_host action)
    ///
    /// INV-ROW-BASE-REPLACE: RowId sequence replacement triggers epoch bump
    /// and full row model rebuild. No index recovery logic.
    pub fn process_invalidation(&mut self) -> AdapterInvalidationResult {
        let result = self.adapter.process_invalidation();

        if result.base_order_replaced {
            // RFC-HAL-187 INV-ROW-BASE-REPLACE: Epoch bumps on base order change.
            // Rebuild substrate row model from adapter.
            self.rebuild_row_model_from_adapter();
        } else {
            // Handle incremental invalidations (only if not a full replace).
            let mut row_host = self.row_host.borrow_mut();

            if result.cells_invalidated {
                // Mark affected rows for rebind.
                if result.invalidated_rows.is_empty() {
                    // No specific rows provided → mark all.
                    row_host.mark_rebind_all();
                } else {
                    row_host.mark_rebind_many(&result.invalidated_rows);
                }
            }

            if result.policy_invalidated {
                // Capability changes can affect presentation → mark for rebind.
                match &result.policy_scope {
                    Some(PolicyInvalidationScope::All) => {
                        row_host.mark_rebind_all();
                    }
                    Some(PolicyInvalidationScope::Rows(rows)) => {
                        row_host.mark_rebind_many(rows);
                    }
                    Some(PolicyInvalidationScope::Columns(_)) => {
                        // Column-scoped: affects all rows with those columns.
                        // For single-column ListView v2, this is effectively all.
                        row_host.mark_rebind_all();
                    }
                    Some(PolicyInvalidationScope::Cells(cells)) => {
                        // Extract unique row IDs from cell list.
                        let rows: Vec<RowId> = cells.iter().map(|(row_id, _)| *row_id).collect();
                        row_host.mark_rebind_many(&rows);
                    }
                    None => {
                        // No scope provided → mark all.
                        row_host.mark_rebind_all();
                    }
                }
            }
        }

        result
    }

    /// Rebuild the substrate row model from the adapter's RowId sequence.
    ///
    /// Called on BaseOrderReplaced. This is the replace-only pattern:
    /// we don't diff or recover indices, we just replace the entire model.
    fn rebuild_row_model_from_adapter(&mut self) {
        // Clear existing rows in substrate.
        self.substrate.clear_rows();

        // Re-fetch and re-add all rows.
        let row_ids = self.adapter.cached_row_ids().to_vec();
        for row_id in &row_ids {
            self.substrate
                .add_row_with_height(*row_id, self.item_height);
        }

        // Reset sorted_indices to identity order.
        // ListView v2 does NOT sort; data source owns order.
        self.substrate
            .set_sorted_indices((0..row_ids.len()).collect());

        // Clear row host cache (rows will be recreated on next layout/paint).
        self.row_host.borrow_mut().clear();
    }

    // =========================================================================
    // Scroll Sync (INV-SCROLL-SYNC)
    // =========================================================================

    /// Update scroll position from external scroll area.
    ///
    /// ListView v2 does not own scroll state; it receives it from ScrollArea.
    pub fn set_scroll_y(&mut self, scroll_y: f32) {
        self.scroll_y = scroll_y;
        self.substrate.update_visible_range_from_scroll(scroll_y);
    }

    /// Get current scroll Y.
    pub fn scroll_y(&self) -> f32 {
        self.scroll_y
    }

    /// Get total content height.
    pub fn content_height(&self) -> f32 {
        self.substrate.content_height()
    }

    // =========================================================================
    // Row Access (RowId-based only)
    // =========================================================================

    /// Get the RowId sequence from the adapter.
    ///
    /// This is the ONLY way to enumerate rows. There is no index-based API.
    pub fn row_ids(&self) -> &[RowId] {
        self.adapter.cached_row_ids()
    }

    /// Check if a RowId exists in the current data.
    pub fn contains_row(&self, row_id: RowId) -> bool {
        self.adapter.cached_row_ids().contains(&row_id)
    }

    // =========================================================================
    // RowHost Access (for testing / debugging)
    // =========================================================================

    /// Get the number of row widgets currently in the host.
    ///
    /// Test-only: Allows verification that RowHost lifecycle is working.
    #[cfg(test)]
    pub fn debug_row_host_count(&self) -> usize {
        self.row_host.borrow().widget_count()
    }

    /// Realize rows into row_host (called during layout or manually for testing).
    ///
    /// This populates the RowHost with RowWidgetState entries for all realized rows.
    /// Called automatically in layout() but exposed for testing.
    pub fn realize_row_host(&self) {
        let mut row_host = self.row_host.borrow_mut();
        let realized_rows = self.substrate.body().realized_rows();

        for row_projection in realized_rows {
            let widget_state = row_host.get_or_create(row_projection.row_id);

            // If marked for rebind, complete it (no actual widget to rebind in skeleton).
            if widget_state.needs_rebind() {
                widget_state.rebind_complete();
            }
        }
    }

    // =========================================================================
    // Intent Forwarding
    // =========================================================================

    /// Get the first column ID (list is single-column).
    fn first_column_id(&self) -> Option<crate::widgets::tabular_view::column::ColumnId> {
        self.substrate
            .column_model()
            .visible_columns()
            .next()
            .map(|c| c.id)
    }
}

// =============================================================================
// WidgetDowncast Implementation
// =============================================================================

impl<S: DataSource + 'static> WidgetDowncast for ListView<S> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

// =============================================================================
// Widget Implementation
// =============================================================================

impl<S: DataSource + 'static> Widget for ListView<S> {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        self.layout_bounds = Size::new(available_width, available_height);
        self.viewport_height = available_height;

        // Configure substrate body viewport.
        let viewport = RectF::new(0.0, 0.0, available_width, available_height);
        self.substrate.set_body_viewport(viewport);

        // Prepare evaluation (resolve geometry, realize visible rows).
        self.substrate.prepare_evaluation(available_width);

        // Content height is determined by substrate (total row height).
        let content_height = self.substrate.content_height();

        // Layout result: viewport-sized, content may overflow.
        let size = Size::new(available_width, available_height.min(content_height));
        let content_size = Size::new(available_width, content_height);
        LayoutResult::new(size, content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Skeleton: Paint background.
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, 0, None);

        // Get realized rows from substrate projection.
        // INV-ROW-INDEX-EPHEMERAL: We iterate realized_rows, not a cached index list.
        let realized_rows = self.substrate.body().realized_rows();

        // RowHost lifecycle: get_or_create for each realized row, handle rebind.
        // This uses RefCell for interior mutability since paint() takes &self.
        {
            let mut row_host = self.row_host.borrow_mut();
            for row_projection in realized_rows {
                let widget_state = row_host.get_or_create(row_projection.row_id);

                // If marked for rebind, complete it (no actual child widgets in skeleton).
                if widget_state.needs_rebind() {
                    widget_state.rebind_complete();
                }
            }
        }

        // Re-borrow immutably for painting (realized_rows was consumed above).
        let realized_rows = self.substrate.body().realized_rows();

        // Paint rows in projection order (substrate determines order).
        // Skeleton: Just paint row backgrounds to prove projection works.
        for row_projection in realized_rows {
            let row_y = rect.y + row_projection.y_offset - self.scroll_y;
            let row_height = row_projection.height;
            let row_width = rect.width;

            // Only paint if in viewport.
            if row_y + row_height >= rect.y && row_y < rect.y + self.viewport_height {
                let row_rect = RectF::new(rect.x, row_y, row_width, row_height);

                // Alternating row colors for visibility.
                let color = if row_projection.row_index % 2 == 0 {
                    cx.theme.colors.surfaces.content
                } else {
                    cx.theme.colors.surfaces.level2
                };
                cx.scene.push_rect(row_rect, color, 0, None);
            }
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only handle events at target phase.
        if phase != EventPhase::Target {
            return false;
        }

        // Minimal intent forwarding: pointer down → SelectRow.
        if let Event::Pointer(pe) = event {
            if pe.kind == PointerEventKind::Down {
                // Hit test to find which row was clicked.
                let local_x = pe.local_pos.0;
                let local_y = pe.local_pos.1;

                // Use substrate body hit test (returns CellId with row_id).
                if let Some(hit_result) = self.substrate.body_hit_test(local_x, local_y) {
                    // Extract row_id from hit result.
                    let row_id = match hit_result {
                        crate::widgets::tabular_view::body::BodyHitResult::Cell(cell_id) => {
                            cell_id.row_id
                        }
                        crate::widgets::tabular_view::body::BodyHitResult::TreeControl {
                            row_index,
                        } => {
                            // Get RowId from row index via substrate.
                            // INV-ROW-INDEX-EPHEMERAL: row_index is frame-local, not stored.
                            if let Some(row_id) = self.substrate.row_model().get(row_index) {
                                row_id
                            } else {
                                return false;
                            }
                        }
                    };

                    // Forward SelectRow intent to substrate.
                    // ListView v2 does NOT implement selection logic; it only forwards.
                    let intent = TabularIntent::Selection(SelectionIntent::SelectRow { row_id });
                    self.substrate.handle_intent(&intent);

                    return true;
                }
            }
        }

        false
    }

    fn debug_type_name(&self) -> &'static str {
        "ListView"
    }
}
